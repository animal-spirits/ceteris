//! E3 demand: buyer prices and the spending of pops and enterprises.

use super::*;

/// The buyer price of every province and good, on the scale of the price index: on each energy
/// good, price plus wedge `p + t` over what buyers paid at the base, `p0 + t0`, times the base
/// price `p0` (ADR 1001), so it is `p + t` where the base had no wedge, and base purchases hold
/// at base prices and wedges. The wedges are those of the province's country (system 233, ADRs
/// 0278, 0640). `None` while the energy policy is off, when the buyer price is the price index.
pub(crate) fn buyer_index<T: Real>(w: &EconWorld<T>) -> Option<Vec<T>> {
    let p = w.energy.as_ref()?;
    let (inp, ng) = (&*w.inputs, w.inputs.n_goods());
    let mut v = w.price_index.clone();
    for i in 0..inp.n_provinces() {
        let wedges = &p.countries[inp.country_of(i)];
        // one good can stand for two energy goods, so its wedges add up first
        let mut on = [(0, 0); crate::energy_policy::N_ENERGY_GOODS];
        for (j, &g) in p.goods.iter().enumerate() {
            let first = p.goods.iter().position(|&x| x == g).expect("itself");
            on[first].0 += wedges.wedge[j];
            on[first].1 += wedges.base[j];
        }
        for (&g, (wedge, base)) in p.goods.iter().zip(on) {
            let q = &mut v[i * ng + g];
            *q += T::cst(to_numeraire_wide(wedge));
            let p0 = inp.provinces.base_price[i][g];
            if base != 0 && p0.is_finite() {
                *q = *q * T::cst(p0 / (p0 + to_numeraire_wide(base)));
            }
        }
    }
    Some(v)
}

/// E3: refreshes the buyer prices at the current prices, then posts demand on top of the
/// local goods drawn at E2, which count as demand at their province markets. Households
/// spend their whole money balance with PIGL across categories and CES within them
/// (`Layout::pop_demand`, ADR 0021) at the buyer price q_d of traded goods (ADR 0200) and the
/// posted price of local goods. Enterprises order up to an inventory
/// position (stock plus goods on order) of `(1 + COVER + L) coef_k Y_plan,k` of each input k:
/// orders `(target - stock_k - on_order_k)`, at least zero, where L is the expected months in
/// transit of the input to the province (0 for local goods), so where L = 0 this is a fixed
/// two-month rule. Y_plan,k is VA(L_notional) / a_VA, the output E1's employment without the
/// input cap would give, for a traded input whose cap cut the enterprise's labour at E1
/// (`Scratch::short`), and VA(L) / a_VA at this tick's employment for every other input
/// (effective demand, Benassy 1975; owner decision 2026-10-30T22:43Z, ADR 0266). With `section.contract_shares` on, what a
/// scarce local good would have added to this month's output is kept for the full cost rule ([`unserved`]). Owner
/// decisions, 2026-10-24: planning on realized output Y, which a short input caps, let one
/// shortage cut the next order and the next output; a fixed target that counts goods on order
/// cannot hold a month in transit. Traded orders are spending, units times q_d, so the units
/// ordered are the units that arrive; local orders are units at the province market. With
/// capital on, each enterprise's target adds its pipeline's goods need n_k at full progress
/// ([`crate::investment::Capital::need`]), `(1 + COVER + L) n_k` of a traded good and one month's
/// `n_k` of a local one (RFC 0601), which system 234 draws from the stock; pops then keep their fixed investment share unspent (`Layout::pop_demand_at`).
pub fn demand<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let one_off = pay_one_offs(w);
    w.refresh_price_index();
    w.scratch.gov_spend = government_purchases(w);
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let n_pops = inp.n_pops();
    let zero = T::cst(0.0);
    let r = rho(w.seeds.param::<T>("econ.sigma_fl", w.params.sigma_fl));
    // with capital on, enterprises buy the investment goods (system 234), not pops
    let firms_invest = w.capital.is_some();
    // households choose at the buyer price, market price plus the energy wedge (system 233)
    let buyer_index = buyer_index(w);
    let taken: Vec<[f64; 2]> = (0..inp.n_countries())
        .map(|c| w.fiscal.as_ref().map_or([0.0; 2], |g| g.taken(c)))
        .collect();
    let taken = |k: usize| taken[inp.country_of(inp.pops.province[k] as usize)];
    // the money households hold in 2000 beyond a month's spending (RFC 0634)
    if let Some(c) = w.consumption.as_mut().filter(|c| !c.started) {
        for k in 0..n_pops {
            let kept = lay.kept(inp, k, firms_invest, taken(k));
            let held = c.open(k, w.ledger.money(acc.pop[k]), kept);
            let country = inp.country_of(inp.pops.province[k] as usize);
            let mint = (w.currencies.as_ref()).map_or(acc.mint, |x| x.mint_of(country));
            w.ledger
                .transfer(crate::world::MINT, mint, acc.pop[k], held);
        }
    }
    // the part of it that households spend while money is dear (RFC 0653)
    let part: Option<Vec<f64>> = match (&mut w.dear_money, &w.monetary) {
        (Some(d), Some(m)) => Some(
            (0..inp.n_countries())
                .map(|c| d.step(c, crate::fx::pull(m, c)))
                .collect(),
        ),
        _ => None,
    };
    // the consumption rule's spending per pop (RFC 0480); off, each pop spends its balance
    let budget: Option<Vec<f64>> = w.consumption.as_mut().map(|c| {
        let ledger = &w.ledger;
        let income = |k: usize| {
            (
                ledger.money(acc.pop[k]),
                one_off.as_ref().map_or(0, |o| o[k]),
            )
        };
        let b = c.step(income, |k, mut spend| {
            if let Some(part) = &part {
                let country = inp.country_of(inp.pops.province[k] as usize);
                let money = to_numeraire(ledger.money(acc.pop[k]));
                spend = (spend * part[country]).min(money.max(0.0));
            }
            lay.spend_in_full(inp, k, spend, firms_invest, taken(k))
        });
        c.started = true;
        b
    });
    let sc = &mut w.scratch;
    let (ledger, params, index) = (&w.ledger, &w.params, &w.price_index);
    let (balance_t, goods_t) = (w.balance_t.as_ref(), w.goods_t.as_ref());
    let money_of = |a| BalanceTangents::held(balance_t, a, to_numeraire(ledger.money(a)));
    let row = |i: usize| &index[i * ng..(i + 1) * ng];
    let buyer = buyer_index.as_deref().unwrap_or(index);
    let buyer_row = |i: usize| &buyer[i * ng..(i + 1) * ng];
    // the price-only part of PIGL once per province, for all its pops
    let at: Vec<PiglAt<T>> = (0..inp.n_provinces())
        .into_par_iter()
        .map(|i| lay.pigl_at(inp, params, i, buyer_row(i)))
        .collect();
    sc.pop_demand
        .par_chunks_mut(ng)
        .zip(sc.pop_spend.par_chunks_mut(ng))
        .enumerate()
        .for_each(|(k, (x, spend))| {
            let i = inp.pops.province[k] as usize;
            let prices = row(i);
            lay.pop_demand_at(
                inp,
                k,
                &at[i],
                buyer_row(i),
                match &budget {
                    Some(b) => T::cst(b[k]),
                    None => money_of(acc.pop[k]),
                },
                firms_invest,
                taken(k),
                w.people.population[k],
                x,
            );
            for g in 0..ng {
                spend[g] = if g < nt && x[g].value() > 0.0 {
                    x[g] * prices[g]
                } else {
                    zero
                };
            }
        });
    let (pipeline, lead) = (&w.pipeline, &sc.lead);
    let hours = &sc.hours;
    let (short, notional, drift, kfac) = (&sc.short, &sc.notional, &sc.drift, &sc.cap);
    let employment = &w.employment;
    let capital = w.capital.as_ref();
    let gradual = w.gradual_refill;
    let work_due: Vec<f64> = (sc.ent_order.par_chunks_mut(ng))
        .zip(sc.ent_spend.par_chunks_mut(ng))
        .enumerate()
        .map_init(Vec::new, |need: &mut Vec<f64>, (e, (orders, spend))| {
            let ent = &inp.enterprises;
            let i = ent.province[e] as usize;
            let (prices, s_l, (a, l0)) = (row(i), inp.ent_s_l(e), tech(inp, drift, kfac, e));
            let a = at_hours(a, hours.get(inp.country_of(i)).copied().unwrap_or(1.0), s_l);
            let (a, va0, l0, s_l) = (T::cst(a), T::cst(ent.va0[e]), T::cst(l0), T::cst(s_l));
            let output = |l: T| value_added(a, va0, l0, s_l, r, l) / lay.a_va[e];
            let capacity = output(employment[e]);
            let free = if short[e] != 0 {
                output(notional[e])
            } else {
                capacity
            };
            let due = capital.map_or(0.0, |c| {
                need.resize(ng, 0.0);
                c.need(e, need);
                (need.iter().zip(prices))
                    .map(|(n, p)| (n, p.value()))
                    .filter(|(_, p)| p.is_finite())
                    .map(|(n, p)| n * p)
                    .sum()
            });
            for k in 0..ng {
                let a = lay.coef[e][k];
                let n = need.get(k).copied().unwrap_or(0.0);
                let order = if a > 0.0 || n > 0.0 {
                    let account = acc.enterprise[e];
                    let held = GoodsTangents::held(goods_t, account, k, ledger.goods(account, k));
                    let on_order = pipeline.on_order(n_pops + e, k);
                    let target = T::cst(1.0 + COVER) + lead[i * ng + k];
                    let plan = if k < nt && short[e] & 1 << k != 0 {
                        free
                    } else {
                        capacity
                    };
                    let gap = target * a * plan - held - on_order;
                    let refill = if gradual && k >= nt && gap.value() > 0.0 {
                        gap * T::cst(LOCAL_REFILL)
                    } else {
                        gap
                    };
                    let work = if n > 0.0 {
                        // a local good cannot be stocked for the work of later months
                        T::cst(n) * if k < nt { target } else { T::cst(1.0) }
                    } else {
                        zero
                    };
                    (refill + work).max(zero)
                } else {
                    zero
                };
                orders[k] = order;
                spend[k] = if k < nt && order.value() > 0.0 && prices[k].is_finite() {
                    order * prices[k]
                } else {
                    zero
                };
            }
            due
        })
        .collect();
    sc.work_due = if capital.is_some() {
        work_due
    } else {
        Vec::new()
    };
    // local goods: demand at the province market, in pop then enterprise order, then the
    // government's purchase in units at the posted price (ADR 0910)
    w.markets.demand.copy_from_slice(&sc.drawn);
    let prices = &w.markets.price;
    (w.markets.demand.par_chunks_mut(ng).enumerate())
        .with_min_len(64)
        .for_each(|(i, demand)| {
            for (g, demand) in demand.iter_mut().enumerate().skip(nt) {
                for k in lay.pops(i) {
                    *demand += sc.pop_demand[k * ng + g];
                }
                for e in lay.enterprises(i) {
                    *demand += sc.ent_order[e * ng + g];
                }
                let cell = i * ng + g;
                if let Some(&v) = sc.gov_spend.get(cell) {
                    *demand += government_units(v, prices[cell]);
                }
            }
        });
    if w.contract_shares {
        unserved(w);
    }
    w.renew_basket();
}

/// The units of each local good that enterprises would have used this month, and could not get (`Scratch::unserved`, per market;
/// RFC 0667): for an enterprise whose output the good held back, coef_k times what its output would be at the employment that
/// only its traded inputs cap (`Scratch::served`), less its output at this month's employment. A local good cannot be kept, so
/// they are no order for later. The full cost rule counts them among the orders that a market could not fill.
fn unserved<T: Real>(w: &mut EconWorld<T>) {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let r = rho(w.seeds.param::<T>("econ.sigma_fl", w.params.sigma_fl));
    let (sc, zero) = (&mut w.scratch, T::cst(0.0));
    sc.unserved.clear();
    sc.unserved.resize(ng * inp.n_provinces(), zero);
    for e in (0..inp.n_enterprises()).filter(|&e| sc.short[e] >> nt != 0) {
        let ent = &inp.enterprises;
        let (a, l0) = tech(inp, &sc.drift, &sc.cap, e);
        let output = |l: T| {
            let va = value_added(
                T::cst(a),
                T::cst(ent.va0[e]),
                T::cst(l0),
                T::cst(inp.ent_s_l(e)),
                r,
                l,
            );
            va / lay.a_va[e]
        };
        let missed = (output(sc.served[e]) - output(w.employment[e])).max(zero);
        for k in (nt..ng).filter(|k| sc.short[e] >> k & 1 == 1) {
            sc.unserved[ent.province[e] as usize * ng + k] += missed * T::cst(lay.coef[e][k]);
        }
    }
}

/// The units of a local good a government purchase of value `v` buys at the posted price `p`
/// (ADR 0910): none where the price is not finite and positive.
pub(super) fn government_units<T: Real>(v: T, p: T) -> T {
    if v.value() > 0.0 && p.value() > 0.0 && p.is_finite() {
        v / p
    } else {
        T::cst(0.0)
    }
}

/// Splits a standing purchase of `total` minor units, at least 0, over a country's provinces
/// in proportion to their `population` (RFC 0553 D3): the largest remainder of
/// [`ceteris_core::apportion::largest_remainder`], ties to the first province, so the parts
/// add up to `total`. Without a positive population the last province takes it all, as
/// [`split`] gives it.
pub(super) fn province_split(
    total: i64,
    population: impl ExactSizeIterator<Item = f64>,
    out: &mut Vec<i64>,
) {
    let total = u64::try_from(total).expect("a standing purchase is at least 0");
    let mut weights: Vec<f64> = population.collect();
    let sum: f64 = weights.iter().sum();
    if sum.is_nan() || sum <= 0.0 {
        weights.fill(0.0);
        if let Some(last) = weights.last_mut() {
            *last = 1.0;
        }
    }
    let mut parts = vec![0u64; weights.len()];
    if !parts.is_empty() {
        ceteris_core::apportion::largest_remainder(total, &weights, &mut parts);
    }
    out.clear();
    out.extend(
        parts
            .into_iter()
            .map(|p| i64::try_from(p).expect("a part within its total")),
    );
}

/// This tick's government purchases (ADR 0910), [`crate::world::Scratch::gov_spend`]: each
/// country's standing amount of each good split over its provinces by population (largest
/// remainder, parts adding up to the amount, as ONE_OFF), and what each government set aside
/// for its consumption and its investment (RFCs 0587, 0588) split over its provinces by
/// [`Purchases::per_head`] times their people and there over the goods of that share of final demand, chosen at the price index,
/// as an energy tax is money the government owes itself; in value, empty while no government buys.
///
/// [`Purchases::per_head`]: crate::fiscal::Purchases::per_head
fn government_purchases<T: Real + Send + Sync>(w: &EconWorld<T>) -> Vec<T> {
    let Some(g) = w.fiscal.as_ref().filter(|g| g.buys()) else {
        return Vec::new();
    };
    let inp = &*w.inputs;
    let (ng, np) = (inp.n_goods(), inp.n_provinces());
    let mut out = vec![T::cst(0.0); np * ng];
    let blocks = &w.layout.country_blocks;
    let runs = split_runs(&mut out, blocks.iter().map(|(_, r)| r.len() * ng));
    blocks
        .par_iter()
        .zip(runs)
        .for_each(|((countries, run), out)| {
            for c in countries.clone() {
                country_purchases(w, g, c, run.start, out);
            }
        });
    out
}

/// What the government of country `c` buys, added to `out`, whose first row is province `first`'s.
fn country_purchases<T: Real>(
    w: &EconWorld<T>,
    g: &Government,
    c: usize,
    first: usize,
    out: &mut [T],
) {
    let inp = &*w.inputs;
    let ng = inp.n_goods();
    let provinces: Vec<usize> = (w.layout.country_provinces[c].iter())
        .map(|&i| i as usize)
        .collect();
    let mut parts = Vec::new();
    for good in 0..ng {
        let total = g.final_demand.get(c * ng + good).copied().unwrap_or(0);
        if total == 0 {
            continue;
        }
        let population = provinces.iter().map(|&i| inp.provinces.population[i]);
        province_split(total, population, &mut parts);
        for (&i, &part) in provinces.iter().zip(&parts) {
            out[(i - first) * ng + good] = T::cst(to_numeraire(part));
        }
    }
    let Some(p) = &g.purchases else { return };
    let mut weight = vec![0.0; provinces.len()];
    for (&i, x) in provinces.iter().zip(&mut weight) {
        let people = w.layout.pops(i).map(|k| w.people.population[k]);
        *x = p.per_head[i] * people.sum::<f64>();
    }
    let all: f64 = weight.iter().sum();
    if all <= 0.0 {
        return;
    }
    let mut units = vec![T::cst(0.0); ng];
    for (shares, &aside) in w.layout.pigl[c].bundles().into_iter().zip(&p.reserve[c]) {
        if aside == 0 {
            continue;
        }
        // the final demand of which the amount is the share
        let demand = to_numeraire_wide(aside) / shares.iter().sum::<f64>();
        for (&i, x) in provinces.iter().zip(&weight) {
            let prices = &w.price_index[i * ng..(i + 1) * ng];
            let row = (i - first) * ng..(i - first + 1) * ng;
            units.fill(T::cst(0.0));
            fixed_shares(shares, prices, T::cst(demand * (x / all)), &mut units);
            for ((out, &q), &price) in out[row].iter_mut().zip(&units).zip(prices) {
                if q.value() > 0.0 {
                    *out += q * price;
                }
            }
        }
    }
}
