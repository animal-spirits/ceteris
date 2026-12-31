//! Ledger accounts, gain scales and the index layout of the kernel and the ledger.

use super::*;

/// Ledger accounts, opened at load in field order and ID order within each field, so the
/// layout follows from the inputs alone. Pops, enterprises and transit accounts are narrow
/// (`i64`); markets, gateways, the pools and the mint, which aggregate them, are wide (`i128`,
/// ADR 0106).
#[derive(Clone, Debug, PartialEq)]
pub struct Accounts {
    /// Per pop: money balance (spent at E3, refilled by wages, dividends and rebates).
    pub pop: Vec<AccountId>,
    /// Per enterprise: input stocks (goods) and signed cash flow (money).
    pub enterprise: Vec<AccountId>,
    /// Per province: every good's market inventory and the market's cash flow.
    pub market: Vec<AccountId>,
    /// Per gateway: international payments pass through and net to zero every tick.
    pub gateway: Vec<AccountId>,
    /// Goods in flight, one account per traded good, indexed by good (traded goods are the
    /// first goods), mirroring the pipeline.
    pub transit: Vec<AccountId>,
    /// Per country: tariff revenue for pops by population.
    pub rebate: Vec<AccountId>,
    /// Per country: the profit pool of E4, the cash flow of its enterprises and province
    /// markets, paid to its pops by population (national ownership); empty between ticks.
    pub dividend: Vec<AccountId>,
    /// Issues the initial money; holds minus all money ever minted.
    pub mint: AccountId,
    /// The world transfer account of ADR 0100: takes the paying countries' transfers and pays
    /// the receiving countries', ending every tick at zero. Opened only where S22 is on and
    /// some transfer share is nonzero, after the mint, so a world without transfers keeps its
    /// ledger.
    pub transfer: Option<AccountId>,
    /// The world dividend account of ADR 0310: takes the foreign-owned part of each payout and
    /// pays it to the owners' profit pools, ending every tick at zero. Opened only where some
    /// foreign-owned share is nonzero, after the transfer account, so a world without foreign
    /// owners keeps its ledger.
    pub foreign: Option<AccountId>,
    /// Per country: the government account of the fiscal system (ADR 0359), opened in every
    /// world after the foreign account; zero and untouched with the fiscal system off, negative
    /// by the debt when it borrows (ADR 0363).
    pub government: Vec<AccountId>,
}

/// A factor on each gain of the price rule ([`EconWorld::scale_price_gains`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GainScale {
    /// The stock-flow rule's kappa1_cell.
    pub flow: f64,
    /// kappa2_cell of both rules.
    pub stock: f64,
    /// The money-anchored rule's a_o on traded cells.
    pub origin_traded: f64,
    /// The money-anchored rule's a_o on local cells.
    pub origin_local: f64,
    /// The money-anchored rule's kappa_b.
    pub good_level: f64,
    /// The money-anchored rule's kappa_m as run.
    pub nominal: f64,
}

impl GainScale {
    /// Every gain scaled by `k`.
    pub fn all(k: f64) -> GainScale {
        GainScale {
            flow: k,
            stock: k,
            origin_traded: k,
            origin_local: k,
            good_level: k,
            nominal: k,
        }
    }
}

/// Static structure derived at load from the inputs and parameters: never in snapshots,
/// shared between a world and its restored copies.
#[derive(Clone, Debug)]
pub struct Layout {
    pub accounts: Accounts,
    /// CSR offsets of pops by province.
    pub pop_offsets: Vec<u32>,
    /// CSR offsets of enterprises by province.
    pub ent_offsets: Vec<u32>,
    /// Effective labour supply L^s per province.
    pub labour_supply: Vec<f64>,
    /// Pop's share N_k / N_c of its country's rebate (national ownership, owner 2026-10-25):
    /// its population over its country's pops' population.
    pub ownership: Vec<f64>,
    /// Pop's share of its country's profit pool: `ownership`, or by wealth (ADR 0104,
    /// [`EconInputs::pop_dividend_shares`]).
    pub dividend: Vec<f64>,
    /// Input coefficients each enterprise runs on (S09): its own putty-clay coefficients
    /// `EntData::coef`, or its 2000 column `EntData::column` under fixed Leontief.
    pub coef: Rows<f64>,
    /// Value-added coefficient a_VA per enterprise, `EntData::a_va`.
    pub a_va: Vec<f64>,
    /// Pops of each country in ID order, for the tariff rebate.
    pub country_pops: Vec<Vec<u32>>,
    /// Provinces of each country, in order.
    pub country_provinces: Vec<Vec<u32>>,
    /// Consecutive countries, and the run of provinces that is theirs and nobody else's: [`country_blocks`].
    pub country_blocks: Vec<(Range<usize>, Range<usize>)>,
    /// Weights of the world price index, [`price_index_weights`].
    pub index_weights: Vec<f64>,
    /// What each cell bought at the base prices, [`basket`]: the weights of a country's prices.
    pub basket: Vec<f64>,
    /// Frictionless wage floor of each province at base consumer prices, z w0 / P0
    /// ([`wage_floors`]).
    pub wage_floor: Vec<f64>,
    /// PIGL weights per country: the calibrated ones (`Countries::pigl`), else inverted at
    /// load over its pops at the data state's prices ([`household_preferences`]).
    pub pigl: Vec<PiglWeights>,
    /// Within-pop log income dispersion of every pop of a country, which its weights carry
    /// (ADR 0094).
    pub sigma_income: Vec<f64>,
    /// Retained loss each enterprise keeps before the write-off (ADR 0112), minor units: M
    /// months of its base sales VA0 / a_VA (the calibrated steady-state sales value).
    pub ent_loss_cap: Vec<i64>,
    /// Selection constant per traded good and province, `ProvinceData::gamma` good by good.
    pub gamma: Vec<Vec<f64>>,
    /// Price gain kappa1_cell of each market (ADR 0263), [`price_gains`].
    pub price_gain: Vec<f64>,
    /// Inventory gain kappa2_cell of each market, [`inventory_gains`].
    pub inventory_gain: Vec<f64>,
    /// The money-anchored rule's cap on a_o of each market, [`anchor_gain_caps`].
    pub anchor_gain_cap: Vec<f64>,
    /// The money-anchored rule's cap on kappa_b of each good, [`good_gain_caps`].
    pub good_gain_cap: Vec<f64>,
    /// kappa_m of the money-anchored rule as run, [`nominal_gain`]; 0 without the rule.
    pub nominal_gain: f64,
    /// The storage switch's policy of each market, [`re_cells`]; `None` with the switch off.
    pub re_cells: Option<Vec<Option<CellPolicy>>>,
}

/// The countries in blocks of at least [`BLOCK_PROVINCES`] of the `n` provinces, but the last, which one task can pay on its own: one
/// block where the provinces do not come country by country.
fn country_blocks(provinces: &[Vec<u32>], n: usize) -> Vec<(Range<usize>, Range<usize>)> {
    const BLOCK_PROVINCES: usize = 64;
    if !provinces.iter().flatten().copied().eq(0..n as u32) {
        return vec![(0..provinces.len(), 0..n)];
    }
    let (mut blocks, mut first, mut from, mut to) = (Vec::new(), 0, 0, 0);
    for (c, own) in provinces.iter().enumerate() {
        to += own.len();
        if to - from >= BLOCK_PROVINCES || c + 1 == provinces.len() {
            blocks.push((first..c + 1, from..to));
            (first, from) = (c + 1, to);
        }
    }
    blocks
}

impl Layout {
    /// The layout of `inp` under `params` and `trade`, over the accounts opened at load.
    pub fn build(
        inp: &EconInputs,
        params: &EconParams,
        trade: &TradeParams,
        accounts: Accounts,
    ) -> Layout {
        let (np, n_pops, n_ent) = (inp.n_provinces(), inp.n_pops(), inp.n_enterprises());
        let mut country_provinces = vec![Vec::new(); inp.n_countries()];
        for i in 0..inp.n_provinces() {
            country_provinces[inp.country_of(i)].push(i as u32);
        }
        let mut country_pops = vec![Vec::new(); inp.n_countries()];
        for k in 0..n_pops {
            country_pops[inp.country_of(inp.pops.province[k] as usize)].push(k as u32);
        }
        let country_blocks = country_blocks(&country_provinces, np);
        let (pigl, sigma_income) = household_preferences(inp, params);
        let coef = match params.technology {
            Technology::PuttyClay => inp.enterprises.coef.clone(),
            Technology::FixedLeontief => inp.enterprises.column.clone(),
        };
        let (_, country_people) = pop_people(inp);
        let re = re_cells(inp, trade);
        let ownership = (0..n_pops)
            .map(|k| {
                let c = inp.country_of(inp.pops.province[k] as usize);
                inp.pops.population[k] / country_people[c]
            })
            .collect();
        // an infinite M turns the write-off off
        let cap = |v: f64| {
            let months = params.write_off_months;
            if months.is_finite() {
                to_minor(months * v)
            } else {
                i64::MAX
            }
        };
        Layout {
            ent_loss_cap: (0..n_ent)
                .map(|e| cap(inp.enterprises.va0[e] / inp.enterprises.a_va[e]))
                .collect(),
            wage_floor: wage_floors(inp, params),
            index_weights: price_index_weights(inp, params),
            basket: basket(inp, params),
            pigl,
            sigma_income,
            accounts,
            pop_offsets: offsets(&inp.pops.province, np),
            ent_offsets: offsets(&inp.enterprises.province, np),
            labour_supply: inp.labour_supply(&params.edu_eff),
            ownership,
            dividend: inp.pop_dividend_shares(),
            country_pops,
            country_provinces,
            country_blocks,
            a_va: inp.enterprises.a_va.clone(),
            coef,
            gamma: gamma_columns(&inp.provinces.gamma, &inp.goods),
            price_gain: price_gains(inp, params, trade, re.as_deref()),
            inventory_gain: inventory_gains(inp, params, trade, re.as_deref()),
            anchor_gain_cap: anchor_gain_caps(inp, params, trade, re.as_deref()),
            good_gain_cap: good_gain_caps(inp, params, trade, re.as_deref()),
            nominal_gain: nominal_gain(inp, params, trade, re.as_deref()),
            re_cells: re,
        }
    }

    pub fn pops(&self, i: usize) -> Range<usize> {
        self.pop_offsets[i] as usize..self.pop_offsets[i + 1] as usize
    }

    pub fn enterprises(&self, i: usize) -> Range<usize> {
        self.ent_offsets[i] as usize..self.ent_offsets[i + 1] as usize
    }

    /// Pop `k`'s demand at buyer prices `price` from its money balance `money`: PIGL at its
    /// mean spending per person, money / population, over its country's lognormal income
    /// (ADR 0021). Nothing without money.
    pub fn pop_demand(
        &self,
        inp: &EconInputs,
        params: &EconParams,
        k: usize,
        price: &[f64],
        money: f64,
        out: &mut [f64],
    ) {
        out.fill(0.0);
        if money <= 0.0 {
            return;
        }
        let c = inp.country_of(inp.pops.province[k] as usize);
        let people = inp.pops.population[k];
        let w = &self.pigl[c];
        // households spend their share by PIGL, government and investment theirs at fixed
        // shares (ADR 0099); without the split the household share is exactly 1
        let household = if w.gov.is_empty() {
            money
        } else {
            w.household_share() * money
        };
        pigl(
            w,
            price,
            household / people,
            self.sigma_income[c],
            params,
            out,
        );
        for x in out.iter_mut() {
            *x *= people;
        }
        if !w.gov.is_empty() {
            fixed_shares(&w.gov, price, money, out);
            fixed_shares(&w.inv, price, money, out);
        }
    }

    /// The price-only part of PIGL demand for the pops of province `i` at `price`
    /// ([`Layout::pop_demand_at`]).
    pub fn pigl_at<T: Real>(
        &self,
        inp: &EconInputs,
        params: &EconParams,
        i: usize,
        price: &[T],
    ) -> PiglAt<T> {
        let knobs = PiglKnobs::of(params).cst();
        PiglAt::with(&self.pigl[inp.country_of(i)], price, knobs)
    }

    /// What [`Layout::pop_demand_at`] must be given for pop `k` to spend `spend` in all. With
    /// `firms_invest` the pop keeps its investment share of what it is given, so the consumption
    /// rule's spending is grossed up by that share: the rule's saving is the pop's only saving
    /// (RFC 0480 D4). `taken` as in [`Layout::pop_demand_at`].
    pub fn spend_in_full(
        &self,
        inp: &EconInputs,
        k: usize,
        spend: f64,
        firms_invest: bool,
        taken: [f64; 2],
    ) -> f64 {
        spend / (1.0 - self.kept(inp, k, firms_invest, taken))
    }

    /// The part of what pop `k` is given that it keeps with `firms_invest`: its investment share. `taken` as above.
    pub fn kept(&self, inp: &EconInputs, k: usize, firms_invest: bool, taken: [f64; 2]) -> f64 {
        let w = &self.pigl[inp.country_of(inp.pops.province[k] as usize)];
        if firms_invest && !w.gov.is_empty() {
            (1.0 - taken[1]) * w.inv.iter().sum::<f64>() / w.own_share(taken)
        } else {
            0.0
        }
    }

    /// [`Layout::pop_demand`] from its province's [`Layout::pigl_at`] at the same prices. With
    /// `firms_invest` (capital on, system 234) the pop keeps its fixed investment share of the
    /// balance unspent. `people` is the pop's heads ([`crate::people::People`]). `taken` are the
    /// parts of the government and investment shares its government buys itself (RFCs 0587,
    /// 0588): the pop's other shares keep their proportions over what is left.
    #[allow(clippy::too_many_arguments)]
    pub fn pop_demand_at<T: Real>(
        &self,
        inp: &EconInputs,
        k: usize,
        at: &PiglAt<T>,
        price: &[T],
        money: T,
        firms_invest: bool,
        taken: [f64; 2],
        people: f64,
        out: &mut [T],
    ) {
        out.fill(T::cst(0.0));
        if money.value() <= 0.0 {
            return;
        }
        let c = inp.country_of(inp.pops.province[k] as usize);
        let w = &self.pigl[c];
        // the final demand of which the pop's money is what the government leaves to it
        let money = if taken != [0.0; 2] {
            money / T::cst(w.own_share(taken))
        } else {
            money
        };
        let household = if w.gov.is_empty() {
            money
        } else {
            money * w.household_share()
        };
        let sigma = T::cst(self.sigma_income[c]);
        at.demand(w, price, household / people, sigma, out);
        for x in out.iter_mut() {
            *x = *x * people;
        }
        if !w.gov.is_empty() {
            fixed_shares(&w.gov, price, money * (1.0 - taken[0]), out);
            // with enterprises buying the investment goods, the pop keeps that share: the
            // saving that their retained earnings, and so its smaller dividends, finance
            if !firms_invest {
                fixed_shares(&w.inv, price, money * (1.0 - taken[1]), out);
            }
        }
    }
}

fn offsets(rows: &[u32], n: usize) -> Vec<u32> {
    let mut off = vec![0u32; n + 1];
    for &r in rows {
        off[r as usize + 1] += 1;
    }
    for i in 0..n {
        off[i + 1] += off[i];
    }
    off
}

/// Selection constants of the traded goods, one column over provinces per good.
fn gamma_columns(gamma: &Rows<f64>, goods: &Goods) -> Vec<Vec<f64>> {
    goods
        .traded_goods()
        .map(|g| gamma.iter().map(|row| row[g]).collect())
        .collect()
}
