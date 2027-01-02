//! The background price refresh, sourcing smoothing, price indices and inflation expectations.

use super::*;

/// P324, the monthly gain of expected inflation while a currency falls freely: Hungary, 1921 to 1925, fitted with this rule by
/// Moffatt and Salies (2003), Table 1, with a standard error of 0.02 (ADR 1208).
pub const GAIN_OF_A_FREE_FALL: f64 = 0.17;
/// P325, the inflation of a year above which a currency falls freely (Ilzetzki, Reinhart and Rogoff 2019; ADR 1232).
pub const FREE_FALL: f64 = 0.4;

// Share the tick's exact arithmetic with snapshot validation. The state is
// `ln p~^-(theta + 1)`, the origin's quantity weight per unit (ADR 0633), which closes `rho` of its gap to the posted price's
// in logs, as a crossing's weight does (RFC 0645).
pub(super) fn next_smoothed_price<T: Real>(p: T, theta: f64, rho: f64, held: Option<T>) -> T {
    let now = T::cst(-(theta + 1.0)) * p.ln();
    let Some(held) = held else {
        return now;
    };
    if rho >= 1.0 {
        return now;
    }
    let blended = held + T::cst(rho) * (now - held);
    if (blended.value() - now.value()).abs() < 1e-12 {
        now
    } else {
        blended
    }
}

// The price whose `-theta` power is the held quantity weight times the posted price, so the
// spending weight follows the price at once (ADR 0633).
pub(super) fn sourcing_weight_price<T: Real>(p: T, theta: f64, smooth: T) -> T {
    if smooth.value() == -(theta + 1.0) * libm::log(p.value()) {
        p
    } else {
        (-(smooth + p.ln()) / T::cst(theta)).exp()
    }
}

/// P351, the part of the inflation of the past that people expect to go on under `section.anchored_expectations`; for the rest they
/// expect the central bank's target: what forecasts of China's inflation a year ahead did, 2005 to 2012 (Mehrotra and Yetman 2018,
/// table 2; RFC 0707).
pub const PAST_INFLATION: f64 = 0.36;

/// The smoothed weight of a country that has had no seller of the good.
pub(super) const NO_SELLER_YET: f64 = f64::MIN;

/// What all sellers of a good in a country come to for a buyer who chooses among them, `(sum_o p_o^-theta)^(-1 / theta)` over its
/// active markets, by country and good; `None` for a local good and where nobody sells. `rate` turns each province's prices into
/// the numeraire, empty for one currency.
pub(super) fn country_prices<T: Real>(
    markets: &Markets<T>,
    rate: &[f64],
    theta: &[f64],
    (nc, ng): (usize, usize),
    country: impl Fn(usize) -> usize,
) -> Vec<Option<T>> {
    let sellers = || {
        (markets.price.iter().zip(&markets.active).enumerate())
            .filter(|(cell, (p, on))| cell % ng < theta.len() && **on && p.value() > 0.0)
            .map(|(cell, (&p, _))| {
                let (i, g) = (cell / ng, cell % ng);
                (country(i) * ng + g, rate.get(i).map_or(p, |&e| p * e))
            })
    };
    let mut least: Vec<Option<T>> = vec![None; nc * ng];
    for (at, p) in sellers() {
        least[at] = Some(least[at].map_or(p, |x| x.min(p)));
    }
    let mut sum = vec![T::cst(0.0); nc * ng];
    for (at, p) in sellers() {
        let least = least[at].expect("set above");
        sum[at] += ((p / least).ln() * -theta[at % ng]).exp();
    }
    (least.iter().zip(&sum).enumerate())
        .map(|(at, (least, sum))| least.map(|p| p * (sum.ln() * (-1.0 / theta[at % ng])).exp()))
        .collect()
}

impl<T: Real + Send + Sync> EconWorld<T> {
    /// Whether the pipeline holds the government buyers of ADR 0910, one per province numbered
    /// after the pops and enterprises, opened at the first `final_demand` purchase.
    pub fn government_buyers(&self) -> bool {
        self.pipeline.n_buyers() > self.inputs.n_pops() + self.inputs.n_enterprises()
    }

    /// Begins E3's price refresh on the thread pool, from the posted prices and active markets,
    /// which nothing changes between T1 and E3 (T4 reprices), so it overlaps T1 to E2;
    /// [`EconWorld::refresh_price_index`] then takes its result, the same as computing it
    /// there. It writes a new index and lead: E1 still reads last tick's index.
    pub fn start_refresh(&mut self)
    where
        T: 'static,
    {
        let basket = self.held_basket();
        let sc = &mut self.scratch;
        // one begun and never taken (systems run singly) is dropped: prices may have moved
        if let Some(stale) = sc.refresh.0.take() {
            let parts = Refresh::wait(&stale).expect("background price refresh failed");
            (sc.sourced, sc.columns) = (parts.sourced, parts.columns);
        }
        let slot = Arc::new(Mutex::new(None));
        sc.refresh = Refresh(Some(Arc::clone(&slot)));
        let mut parts = RefreshParts {
            sourced: std::mem::take(&mut sc.sourced),
            columns: std::mem::take(&mut sc.columns),
            index: self.price_index.clone(),
            lead: sc.lead.clone(),
        };
        let (kernel, layout) = (Arc::clone(&self.kernel), Arc::clone(&self.layout));
        let (price, active) = (self.markets.price.clone(), self.markets.active.clone());
        let weight_price = self.weight_price.clone();
        let rate = crate::systems::province_rates(&self.currencies, &self.inputs);
        rayon::spawn(move || {
            // A detached Rayon panic would abort the process. Publish the failure so
            // the caller can unwind as it would for a synchronous refresh.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _span = timing::span("e3.refresh_early", timing::NONE);
                delivered_prices(
                    false,
                    &kernel,
                    &basket,
                    &price,
                    &weight_price,
                    &active,
                    &layout.gamma,
                    &rate,
                    &mut parts.sourced,
                    &mut parts.columns,
                    &mut parts.index,
                    &mut parts.lead,
                );
                parts
            }))
            .map_err(|panic| {
                panic
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| panic.downcast_ref::<&str>().copied())
                    .unwrap_or("non-string panic")
                    .to_owned()
            });
            *slot.lock().expect("refresh lock") = Some(result);
        });
    }

    /// Blends each country's [`country_prices`], in the numeraire at the month's exchange rates, into its smoothed quantity weight
    /// (P53, ADRs 0633, 1295), so sourcing across borders answers a move of an exchange rate as slowly as one of a price, and
    /// refreshes the prices the origin shares read. A class at rho 1, a country without a seller and a price within 1e-12 of its
    /// smoothed value read the posted price.
    pub(super) fn advance_smoothing(&mut self) {
        let (ng, nc) = (self.inputs.n_goods(), self.inputs.n_countries());
        let rate = crate::systems::province_rates(&self.currencies, &self.inputs);
        let country = |i: usize| self.inputs.country_of(i);
        let theta: Vec<f64> = (0..self.inputs.goods.traded)
            .map(|g| self.kernel.theta(g))
            .collect();
        let index = country_prices(&self.markets, &rate, &theta, (nc, ng), country);
        if self.smooth.len() != nc * ng {
            self.smooth = vec![T::cst(NO_SELLER_YET); nc * ng];
        }
        // by how much a country's sellers weigh as if they were dearer than they are
        let mut dearer = vec![T::cst(1.0); nc * ng];
        for (at, p) in index.into_iter().enumerate() {
            let (g, Some(p)) = (at % ng, p) else {
                continue;
            };
            let held = Some(self.smooth[at]).filter(|x| x.value() != NO_SELLER_YET);
            self.smooth[at] = next_smoothed_price(p, theta[g], self.trade.rho_of(g), held);
            let weight = sourcing_weight_price(p, theta[g], self.smooth[at]);
            if weight.value() != p.value() {
                dearer[at] = weight / p;
            }
        }
        self.weight_price.clear();
        let price = self.markets.price.iter().enumerate();
        self.weight_price
            .extend(price.map(|(cell, &p)| p * dearer[country(cell / ng) * ng + cell % ng]));
    }

    /// E0: under partial adjustment (S12), moves the lagged crossings toward the target
    /// kernel by their classes' rates (P53, `Kernel::adjust_toward`). Instant adjustment
    /// has nothing to do.
    pub fn advance_kernel(&mut self) {
        if !self.trade.partial_adjustment() {
            self.smooth.clear();
            self.weight_price.clear();
            return;
        }
        self.advance_smoothing();
        let trade = &self.trade;
        Arc::make_mut(&mut self.kernel).adjust_toward(&self.target, |g| trade.rho_of(g));
    }

    /// [`Kernel::held_basket`] of the lagged kernel, made anew once either kernel has changed.
    pub(crate) fn held_basket(&mut self) -> Arc<Kernel> {
        let of = (self.kernel.id(), self.target.id());
        if let Some((held, basket)) = &self.scratch.basket
            && *held == of
        {
            return Arc::clone(basket);
        }
        let basket = (self.kernel.held_basket(&self.target))
            .map_or_else(|| Arc::clone(&self.kernel), Arc::new);
        self.scratch.basket = Some((of, Arc::clone(&basket)));
        basket
    }

    /// Recomputes [`EconWorld::price_index`] and `Scratch::lead` at the current prices. For a
    /// traded good, every destination spends one unit, sourced over the origin weights
    /// (`ceteris_trade::source`) and dispatched in full: q_d = Gamma_d P_d (ADR 0200), and the
    /// lead is the mean arrival slot of the units arriving.
    pub fn refresh_price_index(&mut self) {
        let _span = timing::span("e3.price_refresh", timing::NONE);
        let basket = self.held_basket();
        let sc = &mut self.scratch;
        if let Some(slot) = sc.refresh.0.take() {
            let parts = Refresh::wait(&slot).expect("background price refresh failed");
            (sc.sourced, sc.columns) = (parts.sourced, parts.columns);
            (self.price_index, sc.lead) = (parts.index, parts.lead);
            return;
        }
        delivered_prices(
            false,
            &self.kernel,
            &basket,
            &self.markets.price,
            &self.weight_price,
            &self.markets.active,
            &self.layout.gamma,
            &crate::systems::province_rates(&self.currencies, &self.inputs),
            &mut sc.sourced,
            &mut sc.columns,
            &mut self.price_index,
            &mut sc.lead,
        );
    }
}

impl<T: Real> EconWorld<T> {
    /// The holding of `good` at `a`: the ledger's value, with its tangents in a gradient run
    /// (ADR 0479).
    pub fn held(&self, a: AccountId, good: usize) -> T {
        GoodsTangents::held(self.goods_t.as_ref(), a, good, self.ledger.goods(a, good))
    }

    /// The money balance of `a` in numeraire, read through the money shadow.
    pub fn money(&self, a: AccountId) -> T {
        BalanceTangents::held(
            self.balance_t.as_ref(),
            a,
            to_numeraire(self.ledger.money(a)),
        )
    }

    /// This tick's income paid to pop `k` in numeraire, with its tangents.
    pub fn income_paid(&self, k: usize) -> T {
        let v = to_numeraire(self.scratch.income_paid[k]);
        match self.scratch.income_t.get(k) {
            Some(&t) => T::cst(v) + t,
            None => T::cst(v),
        }
    }

    /// Zeroes this tick's income paid to each pop, and its tangents.
    pub fn clear_income(&mut self) {
        self.scratch.income_paid.fill(0);
        self.scratch.income_t.fill(T::cst(0.0));
    }

    /// The start of a tick, before system 201: the flows the ledger tracks (wages, dividends,
    /// rebates), the ledger's tick, this tick's income and the flow record. The release world's
    /// `State::begin_tick` and [`crate::systems::gradient_tick`] both run it.
    pub fn open_tick(&mut self) {
        // the pops hold the first accounts, and only their income is read
        self.ledger
            .track(&[WAGE, DIVIDEND, REBATE], self.inputs.n_pops());
        if let Some(from) = self.scratch.money_scaled.take() {
            // a money_scale edit's postings at this tick's boundary are this tick's (ADR 0909)
            self.ledger.begin_tick_carrying(MONEY_SCALE, from);
        } else {
            self.ledger.begin_tick();
        }
        self.clear_income();
        self.scratch.fiscal = FiscalTick::default();
        if self.fiscal.is_some() {
            self.scratch.fiscal.opening = (self.layout.accounts.government.iter())
                .map(|&a| self.ledger.money_wide(a))
                .collect();
        }
        self.scratch.flows.advance();
    }

    /// What the enterprises made this month net of what they used for it: output at `price`, by province and good, less its inputs at the
    /// buyers' prices `paid` (RFC 0728). With both fixed it is real value added. A good that `paid` has no price for counts for nothing.
    pub fn net_output(&self, price: &[f64], paid: &[f64]) -> f64 {
        let (ent, ng) = (&self.inputs.enterprises, self.inputs.n_goods());
        let made = |(e, y): (usize, &T)| {
            let of = ent.province[e] as usize * ng;
            let used: f64 = (self.layout.coef[e].iter().zip(&paid[of..of + ng]))
                .filter(|(a, p)| **a > 0.0 && p.is_finite())
                .map(|(a, p)| a * p)
                .sum();
            y.value() * (price[of + usize::from(ent.good[e])] - used)
        };
        self.output.iter().enumerate().map(made).sum()
    }

    /// The world price index I over buyer prices ([`EconWorld::price_index`]) with the base
    /// consumption weights of [`price_index_weights`]. Cells whose buyer price is infinite (no
    /// reachable origin) are left out.
    pub fn world_price_index(&self) -> T {
        let (mut num, mut den) = (T::cst(0.0), 0.0);
        let ng = self.inputs.n_goods();
        let cells = self.layout.index_weights.chunks_exact(ng);
        for (i, (weights, prices)) in cells.zip(self.price_index.chunks_exact(ng)).enumerate() {
            // buyer prices are local; the world index is in the numeraire (RFC 0366, D5)
            let e = T::cst(self.currencies.as_ref().map_or(1.0, |cur| {
                cur.e[cur.of_country[self.inputs.country_of(i)] as usize]
            }));
            for (&a, &p) in weights.iter().zip(prices).filter(|(_, p)| p.is_finite()) {
                num += T::cst(a) * p * e;
                den += a;
            }
        }
        num / T::cst(den)
    }

    /// Per currency area, the 12.2 index over its countries' cells (RFC 0398, ADR 0484): buyer
    /// prices in the area's own currency with the base consumption of
    /// [`basket`], cells whose buyer price is infinite left out; NaN for an area
    /// with no such cell, which has no observation this tick.
    pub fn area_price_index(&self) -> Vec<f64>
    where
        T: Send + Sync,
    {
        let cur = self.currencies.as_ref().expect("areas need currencies");
        self.price_levels(&self.provinces_by(&cur.of_country, cur.e.len()))
    }

    /// The provinces of each of `n` groups of countries, `group` giving each country's, in order.
    pub(crate) fn provinces_by(&self, group: &[u32], n: usize) -> Vec<Vec<u32>> {
        let mut provinces = vec![Vec::new(); n];
        for i in 0..self.inputs.n_provinces() {
            provinces[group[self.inputs.country_of(i)] as usize].push(i as u32);
        }
        provinces
    }

    /// What the base consumption ([`basket`]) of each group of `provinces` costs, a unit, over its cells with a finite price; NaN without
    /// one. While sectors grow apart the basket is renewed as people come to buy other things (ADR 1300).
    pub(crate) fn price_levels(&self, provinces: &[Vec<u32>]) -> Vec<f64>
    where
        T: Send + Sync,
    {
        let ng = self.inputs.n_goods();
        let (base, basket) = (&self.layout.basket, self.basket());
        (provinces.par_iter())
            .map(|own| {
                let (mut num, mut den) = (0.0, 0.0);
                for &i in own {
                    let row = i as usize * ng..(i as usize + 1) * ng;
                    let prices = &self.price_index[row.clone()];
                    let cells = basket[row.clone()].iter().zip(&base[row]).zip(prices);
                    for ((&a, &unit), &p) in cells.filter(|(_, p)| p.is_finite()) {
                        num += a * p.value();
                        den += unit;
                    }
                }
                num / den
            })
            .collect()
    }

    /// Per currency area, the area whose expected inflation it takes (ADR 0485): its own when
    /// its bank floats, the anchor's when its bank pegs to or follows a country of another area,
    /// followed through chains of pegs. A peg on its own area or a cycle of pegs has no anchor in
    /// the model and floats.
    pub(crate) fn area_anchors(&self) -> Vec<usize> {
        let cur = self.currencies.as_ref().expect("areas need currencies");
        let n = cur.e.len();
        let bank = cur.bank_country();
        let direct: Vec<usize> = (0..n)
            .map(|a| {
                if cur.retired[a] {
                    return a;
                }
                match self.monetary.as_ref().map(|p| p.banks[bank[a]].regime) {
                    Some(
                        crate::monetary::Regime::HardPeg { anchor, .. }
                        | crate::monetary::Regime::Follower { anchor },
                    ) => cur.of_country[anchor] as usize,
                    _ => a,
                }
            })
            .collect();
        (0..n)
            .map(|a| {
                let mut r = a;
                for _ in 0..n {
                    if direct[r] == r {
                        return r;
                    }
                    r = direct[r];
                }
                a
            })
            .collect()
    }

    /// Expected inflation of the price and wage rules in province `i`: its currency area's with
    /// the currencies layer on (ADR 0484), the world's otherwise.
    pub fn expected_inflation_at(&self, i: usize) -> T {
        match &self.currencies {
            Some(cur) => {
                T::cst(cur.expected_inflation[cur.of_country[self.inputs.country_of(i)] as usize])
            }
            None => self.expected_inflation,
        }
    }

    /// Whether the currency of area `a` falls freely: its prices rose by more than [`FREE_FALL`] over the last twelve months, as
    /// its central bank reads them, not counting under `section.anchored_expectations` the month in which they rose most (RFC 0707). Never
    /// without central banks, which keep the year's prices.
    pub fn falls_freely(&self, a: usize) -> bool {
        let (Some(policy), Some(cur)) = (&self.monetary, &self.currencies) else {
            return false;
        };
        let c = cur.bank_country()[a];
        let once = if self.anchored_expectations {
            policy.largest_rise(c)
        } else {
            0.0
        };
        policy.inflation(c) - once > libm::log(1.0 + FREE_FALL)
    }

    /// The adaptive expectation of ADR 0019, after T4: pi^e <- pi^e + g (ln(I_t / I_{t-1}) -
    /// pi^e), I_t the world price index at this tick's buyer prices (refreshed at E3, so the
    /// inflation observed is that of the last repricing). With the currencies layer on, each
    /// area updates its own on its own index ([`EconWorld::area_price_index`]): a floating area
    /// at the gain g (P45), at [`GAIN_OF_A_FREE_FALL`] while it falls freely, a pegged or following area to its anchor's pi^e after the anchor's
    /// update (RFC 0398, ADRs 0484, 0485). Every area's I is kept, so a regime change keeps
    /// pi^e and switches only the rule.
    pub fn update_expectation(&mut self)
    where
        T: Send + Sync,
    {
        let area = || self.currencies.as_ref().map(|_| self.area_price_index());
        let (level, index) = rayon::join(|| self.world_price_index(), area);
        let inflation = (level / self.price_level).ln();
        self.expected_inflation +=
            T::cst(self.trade.expectation_gain) * (inflation - self.expected_inflation);
        self.price_level = level;
        let Some(index) = index else {
            return;
        };
        let anchor = self.area_anchors();
        let free: Vec<bool> = (0..index.len()).map(|a| self.falls_freely(a)).collect();
        let cur = self.currencies.as_mut().expect("checked");
        let pi = &mut cur.expected_inflation;
        // an area with no observation keeps its pi^e and its last index (#1300 review); a
        // retired currency has no area (ADR 0674)
        for a in (0..index.len()).filter(|&a| anchor[a] == a && !cur.retired[a]) {
            if index[a].is_finite() {
                let gain = if free[a] {
                    GAIN_OF_A_FREE_FALL
                } else {
                    self.trade.expectation_gain
                };
                let inflation = libm::log(index[a] / cur.price_level[a]);
                // prices are counted from the bank's target, so what doesn't follow past inflation is 0
                let share = if self.anchored_expectations && !free[a] {
                    PAST_INFLATION
                } else {
                    1.0
                };
                pi[a] += gain * (share * inflation - pi[a]);
            }
        }
        let floats = pi.clone();
        if cur.fx.is_some() && free.contains(&true) {
            let inflation: Vec<f64> = (index.iter().zip(&cur.price_level))
                .map(|(now, last)| {
                    if now.is_finite() {
                        libm::log(now / last)
                    } else {
                        0.0
                    }
                })
                .collect();
            crate::fx::follow_prices(cur, &inflation, &free);
        }
        let pi = &mut cur.expected_inflation;
        for (a, (p, &r)) in pi.iter_mut().zip(&anchor).enumerate() {
            if !cur.retired[a] {
                *p = floats[r];
            }
        }
        keep_observed(&mut cur.price_level, &index);
    }

    /// Sets the last index of every expectation to the index at the current prices: the
    /// world's and, with the currencies layer on, each observed area's.
    pub fn rebase_price_level(&mut self)
    where
        T: Send + Sync,
    {
        self.price_level = self.world_price_index();
        let index = self.currencies.as_ref().map(|_| self.area_price_index());
        if let (Some(cur), Some(index)) = (self.currencies.as_mut(), index) {
            for (a, &i) in index.iter().enumerate() {
                cur.retake_level(a, i);
            }
        }
    }
}

/// Each area's last index set to `index` where the area was observed (a finite index).
pub(super) fn keep_observed(level: &mut [f64], index: &[f64]) {
    for (l, &i) in level.iter_mut().zip(index) {
        if i.is_finite() {
            *l = i;
        }
    }
}
