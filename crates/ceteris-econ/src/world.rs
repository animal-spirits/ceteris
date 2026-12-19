//! The P2 world: static inputs, the built kernel and both parameter sets outside snapshots,
//! and the dynamic state that snapshots carry (`specs/econ/SPEC.md`, State components;
//! `specs/trade/SPEC.md`, State components).

use std::borrow::Cow;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use rayon::prelude::*;

use ceteris_core::event::EventLog;
use ceteris_core::invariant::{Violation, overflow};
use ceteris_core::ledger::{
    AccountId, Entry, Flow, GOODS_TOLERANCE, GoodColumn, Ledger, PostScratch,
};
use ceteris_core::real::{BalanceTangents, GoodsTangents, Real, Seeds};
use ceteris_core::reduce::fixed_sum;
use ceteris_core::rng::Seed;
use ceteris_core::rows::Rows;
use ceteris_core::sim::{Sim, State};
use ceteris_core::snapshot::{DecodeError, Decoder, Encode, Encoder, Hash, state_hash};
use ceteris_core::timing;
use ceteris_trade::source::{INTERMEDIATE, Sticky, arrivals, dispatch, source_weighted};
use ceteris_trade::{
    CellPolicy, Goods, Kernel, Markets, Network, Pipeline, PriceAnchor, Rationing, ReLoop,
    ReMarkets, ReStorage, Sourced, TradeParams, cell_policies,
};

use crate::block;
use crate::calibration::Steady;
use crate::demand::{
    PiglAt, PiglKnobs, PiglWeights, PopAt, fixed_shares, invert_pigl_pops, pigl, within_sigma,
};
use crate::disease::{Coverage, Disease};
use crate::flows::FlowWindow;
use crate::inputs::{EconInputs, MarketElasticity, network_digest};
use crate::migration::Migration;
use crate::params::{EconParams, Pigl, Technology, Transfers};
use crate::pop::{Cohorts, Demography};
use crate::settlement::Settlement;
use crate::wagegrid::WageGrid;

/// Buyers per block of the good-major spending arrays (`Scratch::pop_spend_t`).
pub(crate) const SPEND_BLOCK: usize = 512;

/// Minor units per numeraire unit: 1 minor unit = 1e-4 numeraire.
pub const MINOR_PER_UNIT: f64 = 1e4;

/// Relative slack of the labour bounds (spec Invariants, Labour).
const LABOUR_TOLERANCE: f64 = 1e-12;
/// Relative tolerance of input use against coef_k Y (spec Invariants, Leontief).
const LEONTIEF_TOLERANCE: f64 = 1e-12;
/// What a user of a local good may miss of coef_k Y beyond [`LEONTIEF_TOLERANCE`], relative to
/// the larger of its coef_k Y and what was available (spec Invariants, Leontief): where the
/// chain's passes stop short, a good is short by at most [`crate::local::FIT`] of its flows,
/// U - R <= FIT (U + R), so R / U >= (1 - FIT) / (1 + FIT), and a user drawing pro rata misses
/// (n - b)(1 - R / U) <= 2 FIT / (1 + FIT) (n - b) < 2 FIT of its need n.
const CHAIN_STOP_TOLERANCE: f64 = 2.0 * crate::local::FIT;
/// What a user of a local good may miss beyond that, relative to the units of the good drawn at
/// its province market this tick, D (spec Invariants, Leontief): the users draw from the market
/// account one after the other, each draw rounding its balance by at most eps / 2 of what the
/// market held, M: with the split's sums up to 2 (n + 1) roundings for n goods, (n + 1) eps M
/// in all, which the user at which the market runs dry absorbs. The draws bind only where the market
/// ends empty, so M is D plus those roundings, M <= D / (1 - (n + 1) eps) < 2 D.
fn market_drain_tolerance(n_goods: usize) -> f64 {
    2.0 * (n_goods as f64 + 1.0) * f64::EPSILON
}
/// Relative tolerance of dispatched units against origin sales (trade SPEC Invariants,
/// Dispatch mass).
const DISPATCH_TOLERANCE: f64 = 1e-12;

/// How far an origin cell's dispatched units `sent` may lie from its sales `sold` (trade SPEC,
/// Invariants, Dispatch mass): [`DISPATCH_TOLERANCE`] of the larger, the `rounding` of products
/// below the normal range that the kernel carries for the cell, and 2^-1022 for results below
/// that range.
fn dispatch_tolerance(sent: f64, sold: f64, rounding: f64) -> f64 {
    DISPATCH_TOLERANCE * sent.abs().max(sold.abs()) + rounding + f64::MIN_POSITIVE
}

pub const WAGE: Flow = Flow(1);
pub const SALE: Flow = Flow(2);
pub const PURCHASE: Flow = Flow(3);
pub const TRADE: Flow = Flow(4);
pub const TARIFF: Flow = Flow(5);
pub const DIVIDEND: Flow = Flow(6);
pub const REBATE: Flow = Flow(7);
pub const MINT: Flow = Flow(8);
pub const WRITE_OFF: Flow = Flow(9);
pub const TRANSFER: Flow = Flow(10);
pub const FOREIGN_DIVIDEND: Flow = Flow(11);
/// Fiscal Flows (ADR 0360): taxes to, transfers and interest from the government account.
pub const TAX: Flow = Flow(12);
pub const GOV_TRANSFER: Flow = Flow(13);
pub const GOV_INTEREST: Flow = Flow(14);
/// A central bank's foreign reserves (RFC 0454): endowed from the numeraire mint, and moved
/// between a reserve account and the numeraire's financier when a peg is defended.
pub const RESERVES: Flow = Flow(15);
/// A one-off transfer from a government account to its pops, paid by the `one_off.<country>`
/// edit (RFC 0481); expected income leaves it out (ADR 0711).
pub const ONE_OFF: Flow = Flow(16);

/// A numeraire amount as ledger minor units, rounded half to even. A non-finite amount or one
/// beyond `i64` halts the tick ([`overflow`], ADR 0214).
pub fn to_minor(value: f64) -> i64 {
    let minor = (value * MINOR_PER_UNIT).round_ties_even();
    if minor.is_nan() || minor.abs() >= i64::MAX as f64 {
        overflow(format!("payment {value} does not fit the ledger"));
    }
    minor as i64
}

pub fn to_numeraire(minor: i64) -> f64 {
    to_numeraire_wide(i128::from(minor))
}

/// [`to_numeraire`] of a wide balance or of a sum of balances.
pub fn to_numeraire_wide(minor: i128) -> f64 {
    minor as f64 / MINOR_PER_UNIT
}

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
    /// Weights of the world price index, [`price_index_weights`].
    pub index_weights: Vec<f64>,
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

impl Layout {
    /// The layout of `inp` under `params` and `trade`, over the accounts opened at load.
    pub fn build(
        inp: &EconInputs,
        params: &EconParams,
        trade: &TradeParams,
        accounts: Accounts,
    ) -> Layout {
        let (np, n_pops, n_ent) = (inp.n_provinces(), inp.n_pops(), inp.n_enterprises());
        let mut country_pops = vec![Vec::new(); inp.n_countries()];
        for k in 0..n_pops {
            country_pops[inp.country_of(inp.pops.province[k] as usize)].push(k as u32);
        }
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
            pigl,
            sigma_income,
            accounts,
            pop_offsets: offsets(&inp.pops.province, np),
            ent_offsets: offsets(&inp.enterprises.province, np),
            labour_supply: inp.labour_supply(&params.edu_eff),
            ownership,
            dividend: inp.pop_dividend_shares(),
            country_pops,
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
    /// (RFC 0480 D4).
    pub fn spend_in_full(&self, inp: &EconInputs, k: usize, spend: f64, firms_invest: bool) -> f64 {
        let w = &self.pigl[inp.country_of(inp.pops.province[k] as usize)];
        if firms_invest && !w.gov.is_empty() {
            spend / (1.0 - w.inv.iter().sum::<f64>())
        } else {
            spend
        }
    }

    /// [`Layout::pop_demand`] from its province's [`Layout::pigl_at`] at the same prices. With
    /// `firms_invest` (capital on, system 234) the pop keeps its fixed investment share of the
    /// balance unspent.
    #[allow(clippy::too_many_arguments)]
    pub fn pop_demand_at<T: Real>(
        &self,
        inp: &EconInputs,
        k: usize,
        at: &PiglAt<T>,
        price: &[T],
        money: T,
        firms_invest: bool,
        out: &mut [T],
    ) {
        out.fill(T::cst(0.0));
        if money.value() <= 0.0 {
            return;
        }
        let c = inp.country_of(inp.pops.province[k] as usize);
        let people = inp.pops.population[k];
        let w = &self.pigl[c];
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
            fixed_shares(&w.gov, price, money, out);
            // with enterprises buying the investment goods, the pop keeps that share: the
            // saving that their retained earnings, and so its smaller dividends, finance
            if !firms_invest {
                fixed_shares(&w.inv, price, money, out);
            }
        }
    }
}

/// Per-tick evidence and buffers of the systems. Written within a tick before it is read,
/// so it is not part of snapshots; a restored world starts with it zeroed.
#[derive(Clone, Debug)]
pub struct Scratch<T: Real = f64> {
    /// Channel recording and shutdown ([`crate::channels`]); configuration, not state.
    pub channels: crate::channels::Channels,
    /// Output Y of each enterprise at E2.
    pub produced: Vec<T>,
    /// Inputs available before use (stock, plus for a local good the units drawn from this
    /// tick's output) and the quantity used at E2, `[enterprise * ng + k]`.
    pub input_before: Vec<T>,
    pub input_used: Vec<T>,
    /// Units of each local good an enterprise draws from this tick's output in the same-tick
    /// chain (`crate::local`), `[enterprise * ng + k]`; the rest of its use comes from
    /// its stock.
    pub from_output: Vec<T>,
    /// Units of local output drawn by intermediate users at E2 per province market,
    /// `[province * ng + g]` (0 for traded goods): part of the market's demand and sales.
    pub drawn: Vec<T>,
    /// Under system 233, each enterprise's units of a local energy good drawn at E2, as
    /// (account, good, units) in province then enterprise order, and where each province ends.
    pub energy_drawn: Vec<(AccountId, usize, f64)>,
    /// End of each province's draws in `energy_drawn`.
    pub energy_drawn_ends: Vec<u32>,
    /// Passes of the same-tick chain per province at E2 (`local::fills`).
    pub chain_iterations: Vec<u32>,
    /// Whether the same-tick chain of a province met a fall its stall rule could not resolve
    /// (`local::Fills::stalled`): a diagnostic.
    pub chain_stalled: Vec<bool>,
    /// Units dispatched at T2b by each origin market, home purchases included,
    /// `[province * ng + g]`: the filled orders, equal to the market's sales.
    pub dispatched: Vec<T>,
    /// Notional demand per pop and input orders per enterprise in units, by good.
    pub pop_demand: Vec<T>,
    pub ent_order: Vec<T>,
    /// Spending on traded goods at the delivered price index, per pop and per enterprise,
    /// by good (0 for local goods).
    pub pop_spend: Vec<T>,
    pub ent_spend: Vec<T>,
    /// `pop_spend` and `ent_spend` regrouped by blocks of `SPEND_BLOCK` buyers, good-major
    /// inside a block (`[block][good][buyer % SPEND_BLOCK]`), so one good's buyers read
    /// sequentially in T2b; filled by `dispatch_gather`.
    pub pop_spend_t: Vec<T>,
    pub ent_spend_t: Vec<T>,
    /// Spending by class `[intermediate, household]` per destination cell, the sums of
    /// `ent_spend` and `pop_spend` over the province in ID order, given to `source` at T2.
    pub class_spend: Vec<[T; 2]>,
    /// Wages, dividends and rebates paid to each pop this tick, minor units.
    pub income_paid: Vec<i64>,
    /// The tangents of `income_paid` in a gradient run (numeraire, value 0; ADR 0473); empty
    /// in release.
    pub income_t: Vec<T>,
    /// Fill ratios `[intermediate, household]` per origin cell written by `Markets::clear`.
    pub fill: Vec<[T; 2]>,
    /// Local output perished per cell at T3.
    pub spoiled: Vec<T>,
    /// Pipeline arrivals at T1, `[g * n_buyers + buyer]` (pops, then enterprises).
    pub due: Vec<T>,
    /// Sourcing of each traded good: at unit spending from the price refresh of E3, then
    /// from T2 to its dispatch at T2b.
    pub sourced: Vec<Sourced<T>>,
    /// Per traded good, its columns for `sourced`.
    pub columns: Vec<Columns<T>>,
    /// Per traded good, the money legs of its dispatch at T2b.
    pub payments: Vec<Payments<T>>,
    /// Working space of `Ledger::post` at T2b.
    pub post: PostScratch,
    /// Whether T2b journals every leg (detail) or one netted entry per buyer and network leg
    /// (RFC 0316). Balances and hashes are the same.
    pub detail: bool,
    /// T2b's netted entries, and the sums over goods they come from.
    pub netted: Vec<Entry>,
    pub buyer_tot: Vec<i64>,
    pub edge_tot: Vec<i64>,
    /// The price refresh of E3 when [`EconWorld::start_refresh`] began it early.
    pub refresh: Refresh<T>,
    /// Per traded good, its ledger column while T2b moves its goods; per local good at T3.
    pub stock: Vec<GoodColumn>,
    /// Per local good, its T3 clearing ([`LocalClear`]), and every local purchase in posting
    /// order.
    pub local: Vec<LocalClear<T>>,
    pub local_entries: Vec<Entry>,
    /// Expected months in transit of each traded good to each destination, the arrival
    /// slots weighted by the units arriving per unit of spending (home 0, domestic 1, a
    /// crossing 1 + lag); 0 for local goods. `[province * ng + g]`, refreshed with
    /// [`EconWorld::price_index`].
    pub lead: Vec<T>,
    /// Country-pair flows of the last 12 ticks, for the run export.
    pub flows: FlowWindow,
    /// Per traded good, this tick's T2b: goods it created less goods it destroyed (selection
    /// at home purchases and in transit, the melt), the same due from `dispatch`
    /// (`Sourced::selected - Sourced::lost`), and its shipped plus delivered units, the scale of
    /// the selection invariant.
    pub dispatch_made: Vec<T>,
    pub dispatch_due: Vec<T>,
    pub dispatch_scale: Vec<T>,
    /// Per enterprise, the traded inputs whose cap cut its labour target at E1, a bit per good
    /// (`systems::scarcest_inputs`), and the employment E1 would have allocated on targets
    /// without the input cap (its employment where no cap binds in its province); E3 orders
    /// those inputs on the output at that employment (ADR 0266).
    pub short: Vec<u64>,
    pub notional: Vec<T>,
    /// Per country, this tick's multipliers of A and of L0 from the initial drift
    /// (`systems::drift`, ADR 0103), set at E0; 1 until then.
    pub drift: Vec<[f64; 2]>,
    /// Per enterprise, this tick's capital factor on A (`Capital::factor`, set at E0); empty
    /// with capital off.
    pub cap: Vec<f64>,
}

impl Scratch {
    fn new(nc: usize, np: usize, n_pops: usize, n_ent: usize, goods: &Goods) -> Self {
        let (ng, n_traded) = (goods.n(), goods.traded);
        Self {
            channels: Default::default(),
            produced: vec![0.0; n_ent],
            input_before: vec![0.0; n_ent * ng],
            input_used: vec![0.0; n_ent * ng],
            from_output: vec![0.0; n_ent * ng],
            drawn: vec![0.0; np * ng],
            energy_drawn: Vec::new(),
            energy_drawn_ends: Vec::new(),
            chain_iterations: vec![0; np],
            chain_stalled: vec![false; np],
            dispatched: vec![0.0; np * ng],
            pop_demand: vec![0.0; n_pops * ng],
            ent_order: vec![0.0; n_ent * ng],
            pop_spend: vec![0.0; n_pops * ng],
            ent_spend: vec![0.0; n_ent * ng],
            pop_spend_t: vec![0.0; n_pops.div_ceil(SPEND_BLOCK) * SPEND_BLOCK * ng],
            ent_spend_t: vec![0.0; n_ent.div_ceil(SPEND_BLOCK) * SPEND_BLOCK * ng],
            class_spend: vec![[0.0; 2]; np * ng],
            income_paid: vec![0; n_pops],
            income_t: Vec::new(),
            fill: vec![[1.0; 2]; np * ng],
            spoiled: vec![0.0; np * ng],
            due: vec![0.0; (n_pops + n_ent) * ng],
            sourced: (0..n_traded).map(|_| Sourced::new()).collect(),
            columns: vec![Columns::default(); n_traded],
            payments: vec![Payments::default(); n_traded],
            post: PostScratch::default(),
            detail: false,
            netted: Vec::new(),
            buyer_tot: Vec::new(),
            edge_tot: Vec::new(),
            stock: Vec::new(),
            refresh: Refresh::default(),
            local: Vec::new(),
            local_entries: Vec::new(),
            lead: vec![0.0; np * ng],
            flows: FlowWindow::new(nc, np, ng, n_traded),
            dispatch_made: vec![0.0; n_traded],
            dispatch_due: vec![0.0; n_traded],
            dispatch_scale: vec![0.0; n_traded],
            short: vec![0; n_ent],
            notional: vec![0.0; n_ent],
            drift: vec![[1.0; 2]; nc],
            cap: Vec::new(),
        }
    }
}

impl Scratch<f64> {
    /// This scratch with its quantities lifted to constants of `U` (see [`EconWorld::lift`]).
    fn lift<U: Real>(&self) -> Scratch<U> {
        // a running refresh holds the sourcing and columns, read from prices fixed at its start
        assert!(
            self.refresh.0.is_none(),
            "lift a world with no price refresh running (take it with refresh_price_index)"
        );
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect();
        let c2 = |v: &[[f64; 2]]| v.iter().map(|&[a, b]| [U::cst(a), U::cst(b)]).collect();
        Scratch {
            channels: self.channels.clone(),
            produced: c(&self.produced),
            input_before: c(&self.input_before),
            input_used: c(&self.input_used),
            from_output: c(&self.from_output),
            drawn: c(&self.drawn),
            energy_drawn: self.energy_drawn.clone(),
            energy_drawn_ends: self.energy_drawn_ends.clone(),
            chain_iterations: self.chain_iterations.clone(),
            chain_stalled: self.chain_stalled.clone(),
            dispatched: c(&self.dispatched),
            pop_demand: c(&self.pop_demand),
            ent_order: c(&self.ent_order),
            pop_spend: c(&self.pop_spend),
            ent_spend: c(&self.ent_spend),
            pop_spend_t: c(&self.pop_spend_t),
            ent_spend_t: c(&self.ent_spend_t),
            class_spend: c2(&self.class_spend),
            income_paid: self.income_paid.clone(),
            income_t: vec![U::cst(0.0); self.income_paid.len()],
            fill: c2(&self.fill),
            spoiled: c(&self.spoiled),
            due: c(&self.due),
            sourced: (0..self.sourced.len()).map(|_| Sourced::new()).collect(),
            columns: self.columns.iter().map(Columns::lift).collect(),
            payments: (0..self.payments.len())
                .map(|_| Payments::default())
                .collect(),
            post: self.post.clone(),
            detail: self.detail,
            netted: self.netted.clone(),
            buyer_tot: self.buyer_tot.clone(),
            edge_tot: self.edge_tot.clone(),
            refresh: Refresh::default(),
            stock: self.stock.clone(),
            local: Vec::new(),
            local_entries: self.local_entries.clone(),
            lead: c(&self.lead),
            flows: self.flows.clone(),
            dispatch_made: c(&self.dispatch_made),
            dispatch_due: c(&self.dispatch_due),
            dispatch_scale: c(&self.dispatch_scale),
            short: self.short.clone(),
            notional: c(&self.notional),
            drift: self.drift.clone(),
            cap: self.cap.clone(),
        }
    }
}

/// One traded good's columns over provinces, gathered from the `[province * ng + g]`
/// arrays so that each good's sourcing and dispatch run on their own: posted prices, active
/// origins, spending by class, fill ratios, and the buyer price and lead of the price refresh.
#[derive(Clone, Debug, Default)]
pub struct Columns<T: Real = f64> {
    pub price: Vec<T>,
    /// The prices of the origin shares under sticky sourcing (S12), empty when instant.
    pub weight_price: Vec<T>,
    pub active: Vec<bool>,
    pub spend: Vec<[T; 2]>,
    /// The spending in the numeraire, as the kernel reads it; empty without the currency layer.
    pub spend_num: Vec<[T; 2]>,
    pub fill: Vec<[T; 2]>,
    pub index: Vec<T>,
    pub lead: Vec<T>,
}

impl<T: Real> Columns<T> {
    /// Posted prices and active origins of good `g` of `n_goods`.
    pub fn gather(&mut self, price: &[T], active: &[bool], g: usize, n_goods: usize) {
        let cells = (0..price.len() / n_goods).map(|o| o * n_goods + g);
        self.price.clear();
        self.price.extend(cells.clone().map(|c| price[c]));
        self.active.clear();
        self.active.extend(cells.map(|c| active[c]));
    }

    /// Converts the gathered prices, and the smoothed ones, from each origin's currency to the
    /// numeraire at the provinces' rates `rate`; nothing for empty `rate`.
    pub fn prices_to_numeraire(&mut self, rate: &[f64]) {
        for (p, &e) in self.price.iter_mut().zip(rate) {
            *p = *p * e;
        }
        for (p, &e) in self.weight_price.iter_mut().zip(rate) {
            *p = *p * e;
        }
    }

    /// Sets the spending in the numeraire, from each destination's currency; empty without
    /// the currency layer (`rate` empty).
    pub fn spend_to_numeraire(&mut self, rate: &[f64]) {
        self.spend_num.clear();
        self.spend_num.extend(
            self.spend
                .iter()
                .zip(rate)
                .map(|(s, &e)| [s[0] * e, s[1] * e]),
        );
    }

    /// The smoothed prices of good `g`, or none for an empty `weight`.
    pub fn gather_weight(&mut self, weight: &[T], g: usize, n_goods: usize) {
        self.weight_price.clear();
        self.weight_price
            .extend(weight.iter().skip(g).step_by(n_goods));
    }
}

impl Columns {
    /// These columns as constants of `U`.
    fn lift<U: Real>(&self) -> Columns<U> {
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect();
        let c2 = |v: &[[f64; 2]]| v.iter().map(|x| x.map(U::cst)).collect();
        Columns {
            price: c(&self.price),
            weight_price: c(&self.weight_price),
            active: self.active.clone(),
            spend: c2(&self.spend),
            spend_num: c2(&self.spend_num),
            fill: c2(&self.fill),
            index: c(&self.index),
            lead: c(&self.lead),
        }
    }
}

/// A tangent posting of a parallel task (E2's provinces, T2b's and T3's goods), applied to the
/// shadows (ADRs 0473, 0479) after every task, in task order.
#[derive(Clone, Debug)]
pub(crate) enum Post<T> {
    /// Money from, to, amount in numeraire.
    Money(AccountId, AccountId, T),
    Ship(AccountId, AccountId, usize, T),
    Create(AccountId, usize, T),
    Destroy(AccountId, usize, T),
    /// Income paid to pop k, numeraire.
    Income(usize, T),
}

impl<T: Real> Post<T> {
    pub(crate) fn apply(self, w: &mut EconWorld<T>) {
        let (money, goods) = (w.balance_t.as_mut(), w.goods_t.as_mut());
        match self {
            Post::Money(from, to, x) => {
                if let Some(m) = money {
                    m.transfer(from, to, x);
                }
            }
            Post::Ship(from, to, g, x) => {
                if let Some(s) = goods {
                    s.ship(from, to, g, x);
                }
            }
            Post::Create(a, g, x) => {
                if let Some(s) = goods {
                    s.create(a, g, x);
                }
            }
            Post::Destroy(a, g, x) => {
                if let Some(s) = goods {
                    s.destroy(a, g, x);
                }
            }
            Post::Income(k, x) => w.scratch.income_t[k] += x.tangent(),
        }
    }
}

/// One traded good's dispatch to its buyers and its money legs at T2b, computed in the
/// good's task and applied afterwards (`systems::buyer_orders`, `systems::trade_legs`): each
/// buyer's order in province and buyer order, with the end of each province's orders, and the
/// ledger entries, the buyers' payments then the legs. `buyers`, `at_gateway`,
/// `from_gateway` and `parts` are working space.
#[derive(Clone, Debug, Default)]
pub struct Payments<T: Real = f64> {
    pub orders: Vec<Order<T>>,
    pub order_ends: Vec<u32>,
    pub entries: Vec<Entry>,
    /// Netted mode: the good's rounded payment per buyer index (pops, then enterprises) and per
    /// network leg in the fixed leg order, zero where none; `topo` names the legs of the first
    /// good ([`Payments::entries`] holds the same amounts one by one in detail mode).
    pub buyer_amt: Vec<i64>,
    pub edge_amt: Vec<i64>,
    pub topo: Vec<(Flow, AccountId, AccountId)>,
    pub buyers: Vec<Buyer<T>>,
    pub at_gateway: Vec<i64>,
    pub from_gateway: Vec<i64>,
    pub parts: Vec<i64>,
    /// T2b's pipeline shipments of the good, (slot, buyer, units) in order, applied after
    /// the per-good tasks, and the goods its selection created.
    pub pushes: Vec<ceteris_trade::pipeline::Push<T>>,
    pub made: T,
    /// The good's tangent postings in a gradient run, applied after every good in good order.
    pub(crate) posts: Vec<Post<T>>,
}

/// What a price refresh reads and writes: the traded goods' sourcing and columns, and the
/// index and lead it fills.
#[derive(Clone, Debug)]
struct RefreshParts<T: Real> {
    sourced: Vec<Sourced<T>>,
    columns: Vec<Columns<T>>,
    index: Vec<T>,
    lead: Vec<T>,
}

type RefreshResult<T> = Result<RefreshParts<T>, String>;
type RefreshSlot<T> = Mutex<Option<RefreshResult<T>>>;

/// A price refresh running on the thread pool (`EconWorld::start_refresh`), its parts handed
/// back when it finishes; empty when none runs. A clone waits for it and copies its result.
pub struct Refresh<T: Real = f64>(Option<Arc<RefreshSlot<T>>>);

impl<T: Real> Default for Refresh<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: Real> Refresh<T> {
    /// Waits for the refresh, helping the pool meanwhile, and takes its parts.
    fn wait(slot: &RefreshSlot<T>) -> RefreshResult<T> {
        loop {
            if let Some(parts) = slot.lock().expect("refresh lock").take() {
                return parts;
            }
            // a worker thread runs pending jobs here, the refresh among them
            if rayon::yield_now().is_none() {
                std::thread::yield_now();
            }
        }
    }
}

impl<T: Real> Clone for Refresh<T> {
    fn clone(&self) -> Self {
        match &self.0 {
            None => Self(None),
            Some(slot) => {
                let parts = Self::wait(slot);
                *slot.lock().expect("refresh lock") = Some(parts.clone());
                Self(Some(Arc::new(Mutex::new(Some(parts)))))
            }
        }
    }
}

impl<T: Real> std::fmt::Debug for Refresh<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Refresh(running)"
        } else {
            "Refresh"
        })
    }
}

/// One local good's T3 clearing: its buyers in the province at hand (account, allocation,
/// whether it consumes), its purchases, and where each province's end in them; for an energy
/// good under system 233, the units each buyer took (`bought`, ends in `bought_ends`).
#[derive(Clone, Debug, Default)]
pub struct LocalClear<T: Real = f64> {
    pub buyers: Vec<(AccountId, T, bool)>,
    pub entries: Vec<Entry>,
    pub ends: Vec<u32>,
    /// Under system 233, the units each buyer took of a local energy good at clearing, as
    /// (account, units) in province then buyer order.
    pub bought: Vec<(AccountId, f64)>,
    /// End of each province's purchases in `bought`.
    pub bought_ends: Vec<u32>,
}

/// One buyer of a traded good at its destination: ledger account, pipeline index, class
/// and spending.
#[derive(Clone, Debug)]
pub struct Buyer<T: Real = f64> {
    pub account: AccountId,
    pub index: usize,
    pub class: usize,
    pub spend: T,
}

/// One buyer's share of a good's dispatch: units it may take home now (at most what the
/// market holds), units due in each pipeline slot 1 to 4, and whether it consumes them.
#[derive(Clone, Debug)]
pub struct Order<T: Real = f64> {
    pub account: AccountId,
    pub buyer: usize,
    pub household: bool,
    /// Delivered units bought at home, and the origin units shipped for them (ADR 0200).
    pub home: T,
    pub home_shipped: T,
    pub slots: [T; 4],
}

/// The P2 world. Static parts (inputs, kernel, parameters, layout) are read-only; the
/// public fields are the dynamic state that snapshots carry.
#[derive(Clone, Debug)]
pub struct EconWorld<T: Real = f64> {
    pub(crate) inputs: Arc<EconInputs>,
    /// The kernel sourcing and dispatch run on: the target kernel (same `Arc`) under instant
    /// adjustment, else its crossings lagged behind the target (S12, ADR 0027). Its crossing k
    /// are dynamic state when lagged.
    pub(crate) kernel: Arc<Kernel>,
    /// The kernel of the network, tariffs and parameters now in force; under S12 the price
    /// index and buyer price read it (ADR 0634).
    pub(crate) target: Arc<Kernel>,
    /// Smoothed origin quantity weights of the short-run adjustment (S12, ADRs 0027, 0633),
    /// state: per cell `[province * ng + g]` of the traded goods the log
    /// `-(theta + 1) ln p~` with `p~^-(theta + 1)` the blend
    /// `(1 - rho) p~^-(theta + 1) + rho p^-(theta + 1)` of the posted prices. Empty under
    /// instant adjustment, and until the first tick.
    pub(crate) smooth: Vec<T>,
    /// The price whose `-theta` power is `p~^-(theta + 1) p` (the held quantity weight at the
    /// posted price), as the origin shares read it, with the posted price where `p~` is `p`;
    /// empty when `smooth` is. Derived, not state.
    pub(crate) weight_price: Vec<T>,
    pub(crate) params: EconParams,
    pub(crate) trade: TradeParams,
    pub(crate) layout: Arc<Layout>,
    digest: Hash,
    /// [`EconInputs::base_digest`] and the [`network_digest`] of the inputs' network, which
    /// open the encoding.
    base_digest: Hash,
    network_digest: Hash,
    /// Every network this run has had, by digest, so a restore can return to one; shared
    /// with restored copies and not state.
    networks: Arc<Vec<(Hash, Arc<Network>)>>,
    pub ledger: Ledger,
    /// Tangents of the ledger's money balances (ADR 0473) and goods holdings (ADR 0479) in a
    /// gradient run; `None` in release runs, whose ledger values carry none. Not state.
    pub balance_t: Option<BalanceTangents<T>>,
    /// The goods holdings' tangents, alongside `balance_t`.
    pub goods_t: Option<GoodsTangents<T>>,
    /// The parameters a gradient run differentiates by (ADR 0474); empty in release runs. Not
    /// state.
    pub seeds: Seeds,
    /// Prices (origin markets of traded goods, province markets of local goods), merchant
    /// inventories, last D, Q and sales.
    pub markets: Markets<T>,
    /// Goods paid for and in flight per buyer: pops `0..n_pops`, then enterprises.
    pub pipeline: Pipeline<T>,
    /// Buyer prices `[province * ng + g]`: q_d = Gamma_d P_d of each traded good (ADR
    /// 0200), the numeraire a buyer at d pays per arriving unit, tariffs included (infinite
    /// where no active origin is reachable), and the posted price of each local good.
    /// Refreshed at E3 from the prices of the moment, read by E1 of the next tick.
    pub price_index: Vec<T>,
    /// Wage w per province, numeraire per effective labour unit.
    pub wage: Vec<T>,
    /// Ticks at which the wage step clip c_max_wage (P191) bound, per province, since the start of
    /// the run; a Walrasian wage (frictionless) has no step and never counts.
    pub wage_clip_ticks: Vec<u32>,
    /// Expected inflation pi^e of the price and wage rules (ADR 0019), log points per month:
    /// the adaptive expectation of the world price index, updated after T4. With the currencies
    /// layer on, the rules read their area's instead ([`EconWorld::expected_inflation_at`]).
    pub expected_inflation: T,
    /// World price index I at the last update of `expected_inflation`.
    pub price_level: T,
    /// I0 and M0 of the money anchor (ADR 0338): the world price index and the money issued by
    /// the mint at the first repricing; `None` until then and with the anchor off.
    pub anchor_base: Option<(f64, f64)>,
    /// Employment L per enterprise, effective labour units.
    pub employment: Vec<T>,
    /// Employed persons per pop.
    pub employed: Vec<T>,
    /// Income last tick per pop, numeraire.
    pub income: Vec<T>,
    /// Output, sales and profit last tick per enterprise.
    pub output: Vec<T>,
    pub sales: Vec<T>,
    pub profit: Vec<T>,
    /// E3 package (ADR 0343): units an enterprise has consigned to its market and not been paid
    /// for; empty-valued (all 0) unless `PriceAnchor::e3`.
    pub consigned: Vec<T>,
    /// E3 package: the chained anchor index (buyer prices, cells bought, level) of the last
    /// repricing; `None` until the first.
    pub anchor_chain: Option<AnchorChain>,
    /// Population on the monthly clock (P4, system 220): the mechanisms and the cohort cells.
    /// `None` is the status quo; the snapshot then has no population section.
    pub pop: Option<(Demography, Cohorts)>,
    /// Internal migration and admissions (P4 D1/D2, system 227); needs `pop`. `None` is off and
    /// adds nothing to the snapshot.
    pub migration: Option<Migration>,
    /// Settlement classes per province (P4 D3, system 229); needs `migration`. `None` is off and
    /// adds nothing to the snapshot.
    pub settlement: Option<Settlement>,
    /// Wages per (province, sector, skill) beside `wage` (P4 C1/C2, system 225). `None` is off
    /// and adds nothing to the snapshot; its section is tagged and last.
    pub wage_grid: Option<WageGrid>,
    /// Central banks of system 230; `None` is off.
    pub monetary: Option<crate::monetary::Policy>,
    /// Government accounts of system 232; `None` is off. Its section is tagged and after the
    /// monetary one.
    pub fiscal: Option<crate::fiscal::Government>,
    /// Energy wedges of system 233; `None` is off. Its section is tagged and after the fiscal one.
    pub energy: Option<crate::energy_policy::EnergyPolicy>,
    /// State energy cells paid to the government account in `distribute`; `None` is off. Its
    /// section is tagged and after the energy one.
    pub state_cells: Option<crate::state_cells::StateCells>,
    /// Capital pipelines of system 234; `None` is off. Its section is tagged and after the state
    /// cells one.
    pub capital: Option<crate::investment::Capital>,
    /// Currencies of the external-balance closure (ADR 0228, RFC 0366); `None` is off. Its
    /// section is tagged and after the capital one.
    pub currencies: Option<crate::currency::Currencies>,
    /// The consumption rule of 8.6 (RFC 0480); `None` is off, the spend-all point. Its section
    /// is tagged and after the currencies one.
    pub consumption: Option<crate::consumption::Consumption>,
    /// Endemic disease and its coverage levers per province (P4 B2); needs `pop`. Prevalence adds
    /// excess deaths in the demography step. `None` is off and adds nothing to the snapshot.
    pub disease: Option<(Disease, Coverage)>,
    /// The inputs' `Countries::pigl` before the first demand-shift edit (ADR 0422), so a
    /// restore to a snapshot from before the edit returns to it; `None` while no such edit was
    /// made. While `Some`, the snapshot carries every country's within-category weights in a
    /// tagged section after the currencies one.
    demand_base: Option<Option<Vec<PiglWeights>>>,
    /// The event log of spec 4.1 (RFC 0509): each discrete decision a system takes, in the order
    /// taken. Today system 230's regime switches. Its section is tagged and closes the snapshot,
    /// written while [`EconWorld::logging`] or once the log holds an event.
    pub(crate) events: EventLog,
    /// The first province whose head count the last demography or migration step changed by
    /// other than its births less deaths plus arrivals less departures, with the excess; `None`
    /// while conservation holds. Not state.
    pub(crate) pop_drift: Option<(usize, i64)>,
    /// Not state: see [`Scratch`].
    pub scratch: Scratch<T>,
}

/// State of the chained anchor index of the E3 package (trade SPEC, Money-anchored rule).
#[derive(Clone, Debug, PartialEq)]
pub struct AnchorChain {
    pub price: Vec<f64>,
    pub bought: Vec<bool>,
    pub level: f64,
}

/// BLAKE3 over the inputs digest and both parameter sets except the write-off threshold P148
/// and the price clip P03c (RFC 0371), which the snapshot header carries after the digest:
/// everything else a snapshot leaves out.
pub fn static_digest(inputs: &EconInputs, params: &EconParams, trade: &TradeParams) -> Hash {
    // destructured so a new parameter cannot be left out of the digest
    let EconParams {
        sigma_demand,
        pigl,
        sigma_fl,
        kappa_w,
        delta_w,
        eta,
        edu_eff,
        frictionless,
        rationing,
        technology,
        // fires only on retained losses, which the steady states that calibration and the
        // reference solutions describe do not have; the snapshot header carries it
        write_off_months: _,
        transfers,
        drift,
        drift_half_life,
        critical_inputs,
    } = params;
    let TradeParams {
        // the inputs' goods (`EconWorld::new`), in their digest
        goods: _,
        theta,
        theta_scale,
        coverage,
        kappa1,
        gain_share,
        kappa2,
        // binds only off a steady state, so calibrations do not depend on it; the snapshot
        // header carries it
        c_max: _,
        c_max_wage,
        expectation_gain,
        border_nu,
        time_cost,
        // reaches the kernel only through Network.route_taus, in the inputs digest
        theta_r: _,
        // groups goods for kernel sharing; the dynamics read theta alone
        theta_class: _,
        // reach the kernel only through Network.bulk, in the inputs digest; Kernel::build
        // refuses values other than the ones the network was built with
        bulk_sea: _,
        bulk_port: _,
        rho,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
        storage_gain,
        anchor,
        re_storage,
    } = trade;
    let mut e = Encoder::default();
    inputs.digest().iter().for_each(|&b| e.u8(b));
    e.f64s(&[*sigma_demand, *sigma_fl, *kappa_w, *delta_w, *eta]);
    let Pigl {
        sigma_b,
        phi,
        gamma,
        theta: pigl_theta,
        eps,
    } = pigl;
    e.f64s(&[*sigma_b, *phi, *gamma, *eps]);
    e.f64s(pigl_theta);
    e.f64s(edu_eff);
    e.u8(u8::from(*frictionless));
    e.u8(*rationing as u8);
    // with one vintage both settings read the same coefficients and run identically
    if !inputs.one_vintage() {
        e.u8(*technology as u8);
    }
    // without transfer shares all three settings run identically
    if inputs.has_transfers() {
        e.u8(*transfers as u8);
    }
    // without drifts both settings and every half-life run identically
    if inputs.has_drift() {
        e.u8(u8::from(*drift));
        if *drift {
            e.f64(*drift_half_life);
        }
    }
    // without binding weights only the Leontief setting loads
    if inputs.has_phi() {
        e.u8(u8::from(*critical_inputs));
    }
    e.f64s(theta);
    e.f64(*theta_scale);
    // the wage clip holds the slot the one clip of prices and wages held before RFC 0371, so
    // calibrated packs and fit caches keep their digests
    e.f64s(&[*kappa1, *kappa2, *c_max_wage, *expectation_gain]);
    // reaches the dynamics only through the calibration's market elasticities
    if inputs.market_elasticity.is_some() {
        e.f64(*gain_share);
    }
    e.f64s(border_nu);
    e.f64s(coverage);
    e.f64s(time_cost);
    e.f64s(storage_loss);
    e.f64s(storage_cost);
    e.f64s(speculation);
    e.f64s(convenience);
    e.f64(*storage_gain);
    // off, the status quo's digest
    if let Some(a) = anchor {
        let gains = [a.kappa_r_traded, a.kappa_r_local, a.kappa_b, a.kappa_m];
        // a fifth entry marks the E3 package, so worlds without it keep their bytes
        if a.e3 {
            e.f64s(&[gains[0], gains[1], gains[2], gains[3], 1.0]);
        } else {
            e.f64s(&gains);
        }
    }
    // instant adjustment is the same dynamics at any class rate
    if trade.partial_adjustment() {
        e.f64s(rho);
    }
    // off, the status quo's digest
    if let Some(re) = re_storage {
        encode_re_storage(&mut e, re);
    }
    state_hash(&e.into_bytes())
}

/// [`static_digest`] of `inputs` under the structural subset of the parameters, the rest at
/// their defaults: the parameters a steady state (calibrated or solved) depends on, `sigma_demand`,
/// the PIGL parameters, `sigma_fl`, `edu_eff`, `theta`, `theta_scale`, `coverage`, `border_nu`,
/// `time_cost` and `storage_loss` (output replaces spoilage at a steady state, ADR 0091), and the
/// other storage parameters `storage_cost`, `speculation`, `convenience` and `storage_gain`,
/// which leave the steady state but enter the calibration's block map and market elasticities
/// (ADRs 0091, 0267): a run under other storage parameters would keep stale price-gain limits.
/// The adjustment speeds and the frictionless and rationing switches are free.
/// Drops the calibrated steady state and market elasticities of `inputs` when they were built
/// under other structural parameters than `params` and `trade`, so a world over them starts from
/// the data state instead of failing [`EconWorld::new`]'s guard. Returns whether it dropped them.
/// For interactive starts only; runs keep the guard.
pub fn drop_stale_calibration(
    inputs: &mut EconInputs,
    params: &EconParams,
    trade: &TradeParams,
) -> bool {
    let calibrated = inputs.steady.is_some() || inputs.market_elasticity.is_some();
    let stale = calibrated
        && structural_digest(inputs, params, trade)
            != structural_digest(inputs, &EconParams::default(), &inputs.trade_params());
    if stale {
        inputs.steady = None;
        inputs.market_elasticity = None;
    }
    stale
}

pub fn structural_digest(inputs: &EconInputs, params: &EconParams, trade: &TradeParams) -> Hash {
    static_digest(
        inputs,
        &EconParams {
            sigma_demand: params.sigma_demand,
            pigl: params.pigl.clone(),
            sigma_fl: params.sigma_fl,
            edu_eff: params.edu_eff,
            transfers: params.transfers.calibrated(),
            ..EconParams::default()
        },
        &TradeParams {
            goods: trade.goods.clone(),
            theta: trade.theta.clone(),
            theta_scale: trade.theta_scale,
            coverage: trade.coverage.clone(),
            border_nu: trade.border_nu.clone(),
            time_cost: trade.time_cost.clone(),
            storage_loss: trade.storage_loss.clone(),
            storage_cost: trade.storage_cost.clone(),
            speculation: trade.speculation.clone(),
            convenience: trade.convenience.clone(),
            storage_gain: trade.storage_gain,
            // the block limits are computed under the storage switch (RFC 0419 D7)
            re_storage: trade.re_storage.clone(),
            ..TradeParams::default()
        },
    )
}

/// The market elasticities a run under `params` and `trade` reads (ADRs 0596, 0597): the
/// calibration's, with each block limit the run reads measured at its own parameters, from the
/// calibration's block map, where those differ from the calibration's ([`block::Point`]): the
/// limit of kappa_cell always, the anchored rule's limit of a_o under that rule, and the stock
/// limit of the run's rule where kappa2 is above 0 (at kappa2 0 every cell's kappa2_cell is 0
/// whatever the limit). Each is measured once per parameter set in a process
/// ([`block::BlockMap::measured`]). Elasticities without a block map (built by hand) keep their
/// limits as given; `None` uncalibrated. Panics where a block has no stable gain scale at the
/// run's parameters ([`try_run_elasticity`]).
pub fn run_elasticity<'a>(
    inp: &'a EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> Option<Cow<'a, MarketElasticity>> {
    try_run_elasticity(inp, params, trade, re).unwrap_or_else(|e| panic!("{e}"))
}

/// A block whose limits at a run's parameters are an error (RFC 0448): no stable gain scale, or
/// unstable at a scale the measurement does not check. The run is rejected and no limit of it
/// is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockError {
    /// The limits that failed: `price`, `anchored nominal` or `anchored`.
    pub block: &'static str,
    /// The measurement's error.
    pub detail: String,
}

impl std::fmt::Display for BlockError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "the {} block limits at this run's parameters (ADR 0596): {}; the run is outside \
             every stable gain scale of its blocks",
            self.block, self.detail
        )
    }
}

impl std::error::Error for BlockError {}

/// [`run_elasticity`], returning the block whose limits fail at the run's parameters instead of
/// panicking.
///
/// # Errors
///
/// A block with no stable gain scale at `params` and `trade` ([`BlockError`]).
pub fn try_run_elasticity<'a>(
    inp: &'a EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> Result<Option<Cow<'a, MarketElasticity>>, BlockError> {
    use block::{Limit, Point};
    let Some(m) = inp.market_elasticity.as_ref() else {
        return Ok(None);
    };
    let Some(map) = &m.blocks else {
        return Ok(Some(Cow::Borrowed(m)));
    };
    let point = Point::of(params, trade);
    let anchored = trade.anchor.is_some();
    let needed: Vec<Limit> = [
        Some(Limit::Price),
        anchored.then_some(Limit::Nominal),
        anchored.then_some(Limit::Anchored),
        (trade.kappa2 > 0.0).then_some(Limit::Stock(anchored)),
    ]
    .into_iter()
    .flatten()
    .filter(|&c| !point.is_calibrated(c))
    .collect();
    if needed.is_empty() {
        return Ok(Some(Cow::Borrowed(m)));
    }
    let mode = usize::from(params.frictionless);
    let terms = block_terms(inp, m, params, trade, re);
    let fail = |block: &'static str| move |detail: String| BlockError { block, detail };
    // the anchor's gains do not reach the stock-flow rule's limits
    let price_point = Point {
        anchor: None,
        ..point
    };
    let price =
        |maps: &[block::Map]| block::limits(maps, &terms, params, trade).map_err(fail("price"));
    // kappa_b at its cap as the calibration measures it, summed good-major
    let good_gain = || -> Vec<f64> {
        let a = trade.anchor.expect("the money-anchored rule");
        let s = inp.steady.as_ref().expect("a calibrated steady state");
        let (n_p, n_g) = (terms.n_p, terms.n_g());
        let value: Vec<f64> = (0..n_p * n_g)
            .map(|j| {
                let i = (j % n_p) * n_g + j / n_p;
                s.price[i] * 0.5 * (s.supply[i] + s.demand[i])
            })
            .collect();
        block::anchored_good_gains(&terms, &value, trade.gain_share, a.kappa_b)
    };
    // the joint scan at P177 and kappa_b at its cap: L^a_cell then K^b_cell (ADR 0841)
    let anchored_limit = |maps: &[block::Map]| {
        let a = trade.anchor.expect("the money-anchored rule");
        block::anchored_limits(maps, &terms, params, trade, &a, &good_gain())
            .map(|l| [l.own, l.good].concat())
            .map_err(fail("anchored"))
    };
    let joint = || -> Result<(Vec<f64>, Vec<f64>), BlockError> {
        let mut own = if point.is_calibrated(Limit::Anchored) {
            [m.anchored_limit[mode].clone(), m.good_limit[mode].clone()].concat()
        } else {
            map.try_measured(Limit::Anchored, point, anchored_limit)?
        };
        let good = own.split_off(own.len() / 2);
        Ok((own, good))
    };
    // kappa_b of each good as run: its cap, capped again at its block limits
    let run_good = |good: &[f64]| block::run_good_gains(&good_gain(), good, trade.gain_share);
    let nominal_limit = |maps: &[block::Map]| {
        let a = trade.anchor.expect("the money-anchored rule");
        let (own, good) = joint()?;
        block::nominal_limits(maps, &terms, params, trade, &a, &run_good(&good), &own)
            .map_err(fail("anchored nominal"))
    };
    // the anchor at kappa_m as run, which the anchored stock limits are measured at
    let run_anchor = || {
        let a = trade.anchor.expect("the money-anchored rule");
        let limit = if point.is_calibrated(Limit::Nominal) {
            m.nominal_limit[mode].clone()
        } else {
            map.try_measured(Limit::Nominal, point, nominal_limit)?
        };
        Ok(ceteris_trade::PriceAnchor {
            kappa_m: block::nominal_gain(&limit, trade.gain_share, a.kappa_m),
            ..a
        })
    };
    let mut out = m.clone();
    for &component in &needed {
        match component {
            Limit::Price => out.limit[mode] = map.try_measured(component, price_point, price)?,
            Limit::Nominal => {
                out.nominal_limit[mode] = map.try_measured(component, point, nominal_limit)?;
            }
            Limit::Anchored => {
                (out.anchored_limit[mode], out.good_limit[mode]) = joint()?;
            }
            Limit::Stock(false) => {
                let limit = if price_point.is_calibrated(Limit::Price) {
                    m.limit[mode].clone()
                } else {
                    map.try_measured(Limit::Price, price_point, price)?
                };
                out.stock[0][mode] = map.measured(component, price_point, |maps| {
                    block::stock_limits(maps, &terms, params, trade, &limit, None)
                });
            }
            Limit::Stock(true) => {
                let (limit, good) = joint()?;
                let a = run_anchor()?;
                out.stock[1][mode] = map.measured(component, point, |maps| {
                    let gains = run_good(&good);
                    block::stock_limits(maps, &terms, params, trade, &limit, Some((&a, &gains)))
                });
            }
        }
    }
    Ok(Some(Cow::Owned(out)))
}

/// Measures the block limits a world under `params` and `trade` reads ([`try_run_elasticity`],
/// under the storage policies [`re_cells`] gives it), so that building it cannot fail on them.
///
/// # Errors
///
/// A block with no stable gain scale at `params` and `trade` ([`BlockError`]).
pub fn check_run_limits(
    inp: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
) -> Result<(), BlockError> {
    let re = re_cells(inp, trade);
    try_run_elasticity(inp, params, trade, re.as_deref()).map(|_| ())
}

/// The per-cell terms of the block limits of a run (ADR 0596): J of each cell at the run's eta
/// and storage loops ([`MarketElasticity::j`]), the calibration's E and eps, and the coverage
/// of each good with the stock term, cells (P, G) good-major as the block map indexes them.
pub fn block_terms(
    inp: &EconInputs,
    m: &MarketElasticity,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> block::Terms {
    let (np, ng) = (inp.n_provinces(), inp.n_goods());
    let at = |j: usize| (j % np) * ng + j / np;
    let traded: Vec<bool> = (0..ng).map(|g| inp.goods.is_traded(g)).collect();
    block::Terms {
        n_p: np,
        j: (0..np * ng)
            .map(|j| m.j(at(j), params.eta, trade, cell_loop(trade, re, at(j))))
            .collect(),
        demand: (0..np * ng).map(|j| m.demand[at(j)]).collect(),
        supply: (0..np * ng).map(|j| m.supply[at(j)]).collect(),
        cover: (0..ng)
            .map(|g| {
                if traded[g] && trade.coverage[g] > 0.0 && !trade.stores(g) {
                    trade.coverage[g]
                } else {
                    0.0
                }
            })
            .collect(),
        traded,
    }
}

/// kappa1_cell of every cell (ADRs 0263, 0267; trade SPEC, Per-market gain and Block gain):
/// kappa1 capped at the share P03d of the cell's J2 limit, J from the calibration's market
/// elasticities at the run's employment speed eta (P41), under the storage switch at each
/// stored cell's policy `re` ([`re_cells`]), and at the share P03d of its coupled block's limit
/// gain ([`MarketElasticity::price_gain`]); kappa1 in every cell of inputs without a
/// calibration.
pub fn price_gains(
    inp: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> Vec<f64> {
    assert_eq!(re.is_some(), trade.re_storage.is_some());
    let ng = inp.n_goods();
    let n = inp.n_provinces() * ng;
    match run_elasticity(inp, params, trade, re) {
        Some(m) => (0..n)
            .map(|i| m.price_gain(i, params, trade, cell_loop(trade, re, i)))
            .collect(),
        None => vec![trade.kappa1; n],
    }
}

/// kappa2_cell of every cell (trade SPEC, Per-market inventory gain): kappa2 capped at the share
/// P03d of the cell's kappa2 limit at its price gain, kappa1_cell ([`price_gains`]) or under
/// the money-anchored rule its origin gain a_o at its cap ([`anchor_gain_caps`], ADR 0573), and
/// of its block's stock limit (ADR 0574), E and eps from the calibration's market elasticities
/// at the run's eta ([`MarketElasticity::inventory_gain`]); kappa2 in every cell of inputs
/// without a calibration, as kappa1 is.
pub fn inventory_gains(
    inp: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> Vec<f64> {
    assert_eq!(re.is_some(), trade.re_storage.is_some());
    let (ng, traded) = (inp.n_goods(), inp.goods.traded);
    let n = inp.n_provinces() * ng;
    match run_elasticity(inp, params, trade, re) {
        Some(m) => (0..n)
            .map(|i| {
                let lp = cell_loop(trade, re, i);
                let k1 = match &trade.anchor {
                    None => m.price_gain(i, params, trade, lp),
                    Some(a) => {
                        let g = i % ng;
                        let raw = if g < traded {
                            a.kappa_r_traded / (trade.theta[g] + 1.0)
                        } else {
                            a.kappa_r_local
                        };
                        raw.min(m.gain_cap(i, params, trade, lp))
                    }
                };
                m.inventory_gain(i, k1, trade.anchor.is_some(), params, trade)
            })
            .collect(),
        None => vec![trade.kappa2; n],
    }
}

/// The money-anchored rule's cap on a_o of every cell (ADR 0562,
/// [`MarketElasticity::gain_cap`]): the share P03d of its J2 limit and of its block's limit
/// gain, as kappa1_cell; infinite in every cell of inputs without a calibration.
pub fn anchor_gain_caps(
    inp: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> Vec<f64> {
    let n = inp.n_provinces() * inp.n_goods();
    match run_elasticity(inp, params, trade, re) {
        Some(m) => (0..n)
            .map(|i| m.gain_cap(i, params, trade, cell_loop(trade, re, i)))
            .collect(),
        None => vec![f64::INFINITY; n],
    }
}

/// kappa_m of the money-anchored rule in a run (#1052, [`MarketElasticity::nominal_gain`]): P177
/// capped at the share P03d of its block limit; P177 in inputs without a calibration, 0 without
/// the rule.
pub fn nominal_gain(
    inp: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> f64 {
    let Some(a) = trade.anchor else {
        return 0.0;
    };
    match run_elasticity(inp, params, trade, re) {
        Some(m) => m.nominal_gain(params, trade),
        None => a.kappa_m,
    }
}

/// The money-anchored rule's cap on kappa_b of every good (ADRs 0563, 0841): the share P03d of
/// the J2 limit 2 / J_g of the good-level loop, J_g the mean J of the good's markets weighted by
/// p (Q + D) / 2 at the calibrated steady state, as lbar_g weights them, and of the smallest
/// block limit K^b_cell of the good's cells in the run's mode
/// ([`MarketElasticity::good_limit`]); infinite in every good of inputs without a calibration.
pub fn good_gain_caps(
    inp: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
) -> Vec<f64> {
    let ng = inp.n_goods();
    let (Some(_), Some(s)) = (&inp.market_elasticity, &inp.steady) else {
        return vec![f64::INFINITY; ng];
    };
    let m = run_elasticity(inp, params, trade, re).expect("a calibration");
    let (mut num, mut den) = (vec![0.0; ng], vec![0.0; ng]);
    for i in 0..inp.n_provinces() * ng {
        let v = s.price[i] * 0.5 * (s.supply[i] + s.demand[i]);
        if v > 0.0 {
            let j = m.j(i, params.eta, trade, cell_loop(trade, re, i));
            num[i % ng] += v * j;
            den[i % ng] += v;
        }
    }
    let cap: Vec<f64> = num
        .iter()
        .zip(&den)
        .map(|(&n, &d)| {
            if n > 0.0 {
                2.0 * trade.gain_share * d / n
            } else {
                f64::INFINITY
            }
        })
        .collect();
    block::run_good_gains(
        &cap,
        &m.good_limit[usize::from(params.frictionless)],
        trade.gain_share,
    )
}

/// The storage switch's policy of every cell (RFC 0419; ADR 0537): [`cell_policies`] at the
/// calibration's demand elasticities over the active cells; `None` with the switch off. Panics
/// where the switch cannot hold a market, or on inputs without a calibration.
pub fn re_cells(inp: &EconInputs, trade: &TradeParams) -> Option<Vec<Option<CellPolicy>>> {
    trade.re_storage.as_ref()?;
    let elasticity = &inp
        .market_elasticity
        .as_ref()
        .expect(
            "the storage switch reads the calibration's market elasticities (ADR 0535); start \
             from calibrated inputs",
        )
        .demand;
    Some(cell_policies(trade, &active_cells(inp), elasticity).unwrap_or_else(|e| panic!("{e}")))
}

/// The storage loop of cell `i` under the switch ([`TradeParams::re_loop`]), `None` off it or
/// at a cell the switch does not store.
fn cell_loop(trade: &TradeParams, re: Option<&[Option<CellPolicy>]>, i: usize) -> Option<ReLoop> {
    let c = re?[i].as_ref()?;
    Some(trade.re_loop(i % trade.goods.n(), c.steady))
}

/// Which (province, good) cells have a market, `[province * ng + g]`. A traded good's
/// market is the origin market of the province's output: active where an enterprise of the
/// province produces the good with positive capacity (A VA0 > 0). A local good's market is
/// the province market: active where anyone in the province buys it (final demand in the
/// province's country, or an enterprise of the province using it as an input under either S09
/// setting). Fixed by the inputs for the whole run.
pub fn active_cells(inp: &EconInputs) -> Vec<bool> {
    let (ng, nt) = (inp.n_goods(), inp.goods.traded);
    let mut active = vec![false; inp.n_provinces() * ng];
    for i in 0..inp.n_provinces() {
        let omega = &inp.countries.omega[inp.country_of(i)];
        for g in nt..ng {
            active[i * ng + g] = omega[g] > 0.0;
        }
    }
    let ent = &inp.enterprises;
    for e in 0..inp.n_enterprises() {
        let i = ent.province[e] as usize;
        let sector = usize::from(ent.good[e]);
        if sector < nt && ent.a[e] * ent.va0[e] > 0.0 {
            active[i * ng + sector] = true;
        }
        for k in nt..ng {
            if inp.coef(e, k) > 0.0 || inp.a(inp.country_of(i), k, sector) > 0.0 {
                active[i * ng + k] = true;
            }
        }
    }
    active
}

/// Population of each province's pops and of each country's pops.
fn pop_people(inp: &EconInputs) -> (Vec<f64>, Vec<f64>) {
    let (mut province, mut country) = (vec![0.0; inp.n_provinces()], vec![0.0; inp.n_countries()]);
    for k in 0..inp.n_pops() {
        let i = inp.pops.province[k] as usize;
        province[i] += inp.pops.population[k];
        country[inp.country_of(i)] += inp.pops.population[k];
    }
    (province, country)
}

/// The profit pool of each country at the base point: sum (1 - f) (1 - s_L) VA0 over its
/// enterprises, plus its owner share of every host's foreign-owned sum f (1 - s_L) VA0 (ADR 0310).
fn base_profit_pool(inp: &EconInputs) -> Vec<f64> {
    let nc = inp.n_countries();
    let (mut pool, mut abroad) = (vec![0.0; nc], vec![0.0; nc]);
    for e in 0..inp.n_enterprises() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        let profit = (1.0 - inp.ent_s_l(e)) * inp.enterprises.va0[e];
        let f = inp.ent_foreign(e);
        pool[c] += (1.0 - f) * profit;
        abroad[c] += f * profit;
    }
    inp.pay_abroad(&abroad, &mut pool);
    pool
}

/// Household income per province at the base point, rebates aside: wages w0 (1 - u*) L^s
/// plus its pops' dividend shares of their country's profit pool sum (1 - s_L) VA0 (national
/// ownership; by population, or by wealth, ADR 0104). As
/// `ceteris_reference::io::Inputs::base_income`.
pub fn base_income(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let supply = inp.labour_supply(&params.edu_eff);
    let pool = base_profit_pool(inp);
    // by population as N_i / N_c, the order of the hashes before ADR 0104
    let share = if inp.pops.dividend.is_empty() {
        let (people, country_people) = pop_people(inp);
        (0..inp.n_provinces())
            .map(|i| {
                let n = country_people[inp.country_of(i)];
                if n > 0.0 { people[i] / n } else { 0.0 }
            })
            .collect()
    } else {
        let mut share = vec![0.0; inp.n_provinces()];
        for (k, &d) in inp.pops.dividend.iter().enumerate() {
            share[inp.pops.province[k] as usize] += d;
        }
        share
    };
    (0..inp.n_provinces())
        .map(|i| {
            let c = inp.country_of(i);
            let u = inp.countries.u_star[c];
            inp.provinces.w0[i] * (1.0 - u) * supply[i] + share[i] * pool[c]
        })
        .collect()
}

/// Base spending per person of each country: its provinces' [`base_income`] over its pops'
/// population, 0 for a country without people. As `ceteris_reference::io::Inputs::base_spend`.
pub fn base_spend(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let nc = inp.n_countries();
    let (mut spend, mut people) = (vec![0.0; nc], vec![0.0; nc]);
    for (i, income) in base_income(inp, params).into_iter().enumerate() {
        spend[inp.country_of(i)] += income;
    }
    for k in 0..inp.n_pops() {
        people[inp.country_of(inp.pops.province[k] as usize)] += inp.pops.population[k];
    }
    // a country without people (an uninhabited territory keeps a gateway) spends nothing
    spend
        .iter()
        .zip(&people)
        .map(|(s, &n)| if n > 0.0 { s / n } else { 0.0 })
        .collect()
}

/// Base income per person of each pop, rebates aside (ADR 0094): w0 (1 - u*) times its
/// effective labour, plus its dividend share of its country's base profit pool, over its
/// population; 0 without people. As `ceteris_reference::io::Inputs::pop_base_income`.
pub fn pop_base_income(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let pool = base_profit_pool(inp);
    let dividend = inp.pop_dividend_shares();
    (0..inp.n_pops())
        .map(|k| {
            let i = inp.pops.province[k] as usize;
            let c = inp.country_of(i);
            let n = inp.pops.population[k];
            if n > 0.0 {
                let effective =
                    params.edu_eff[usize::from(inp.pops.edu[k])] * inp.pops.labour_force[k];
                let wage = inp.provinces.w0[i] * (1.0 - inp.countries.u_star[c]) * effective;
                (wage + dividend[k] * pool[c]) / n
            } else {
                0.0
            }
        })
        .collect()
}

/// Per country, the calibrated PIGL weights (`Countries::pigl`) or else the weights inverted
/// jointly over its pops at the data state's prices (1 for traded goods, p_c for local goods,
/// ADR 0098), each at its [`pop_base_income`] and weighted by its base
/// spending (ADR 0094), and the within-pop log income dispersion every pop of the country uses,
/// which the weights carry. Panics where a country's shares cannot be inverted
/// (`invert_pigl_pops`).
pub fn household_preferences(
    inp: &EconInputs,
    params: &EconParams,
) -> (Vec<PiglWeights>, Vec<f64>) {
    let ng = inp.n_goods();
    let weights = match &inp.countries.pigl {
        Some(w) => w.clone(),
        None => {
            let income = pop_base_income(inp, params);
            let mut pops = vec![Vec::new(); inp.n_countries()];
            for k in 0..inp.n_pops() {
                pops[inp.country_of(inp.pops.province[k] as usize)].push(k);
            }
            pops.iter()
                .enumerate()
                .map(|(c, members)| {
                    let people: Vec<(f64, f64)> = members
                        .iter()
                        .map(|&k| (inp.pops.population[k], income[k]))
                        .collect();
                    let sigma = within_sigma(inp.countries.gini[c], &people);
                    let split = Split::of(inp, c);
                    let at: Vec<PopAt> = members
                        .iter()
                        .zip(&people)
                        .map(|(&k, &(n, m))| PopAt {
                            price: (0..ng)
                                .map(|g| inp.data_state_price(inp.pops.province[k] as usize, g))
                                .collect(),
                            income: split.household * m,
                            spend: n * split.household * m,
                        })
                        .collect();
                    let mut w =
                        invert_pigl_pops(&split.omega, &inp.goods.category, &at, sigma, params);
                    (w.gov, w.inv) = (split.gov, split.inv);
                    w
                })
                .collect()
        }
    };
    let sigma = weights.iter().map(|w| w.sigma).collect();
    (weights, sigma)
}

/// A country's final demand split over its demanders at the data (ADR 0099): households' part
/// of the final demand shares, the spending shares of government and investment (their parts
/// over all final demand, empty without the split) and the households' share of spending.
struct Split {
    omega: Vec<f64>,
    gov: Vec<f64>,
    inv: Vec<f64>,
    household: f64,
}

impl Split {
    fn of(inp: &EconInputs, c: usize) -> Split {
        let (omega, cs) = (&inp.countries.omega[c], &inp.countries);
        if cs.gov.is_empty() {
            return Split {
                omega: omega.to_vec(),
                gov: Vec::new(),
                inv: Vec::new(),
                household: 1.0,
            };
        }
        let total: f64 = omega.iter().sum();
        let (gov, inv) = (&cs.gov[c], &cs.inv[c]);
        let hh: Vec<f64> = (0..omega.len())
            .map(|g| (omega[g] - gov[g] - inv[g]).max(0.0))
            .collect();
        let gov: Vec<f64> = gov.iter().map(|x| x / total).collect();
        let inv: Vec<f64> = inv.iter().map(|x| x / total).collect();
        Split {
            // as `PiglWeights::household_share`, so the run spends what was inverted
            household: 1.0 - gov.iter().sum::<f64>() - inv.iter().sum::<f64>(),
            omega: hh,
            gov,
            inv,
        }
    }
}

/// Each province's frictionless wage floor at base consumer prices, z w0 / P0 (ADRs 0567,
/// 0568): z [`crate::systems::NON_EMPLOYMENT_VALUE`], P0 the province's row of
/// [`price_index_weights`] over its base delivered prices, unreachable goods left out, as
/// `ceteris_reference::model::Model::ln_floor`.
pub fn wage_floors(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let weights = price_index_weights(inp, params);
    let ng = inp.n_goods();
    inp.provinces
        .base_price
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let a = &weights[i * ng..(i + 1) * ng];
            let (num, den) = a
                .iter()
                .zip(q)
                .filter(|(_, q)| q.is_finite())
                .fold((0.0, 0.0), |(n, d), (a, q)| (n + a * q, d + a));
            crate::systems::NON_EMPLOYMENT_VALUE * inp.provinces.w0[i] * den / num
        })
        .collect()
}

/// Base household consumption quantities at prices 1, the weights of the world price index
/// over buyer prices: each country's final demand shares times the province's
/// [`base_income`], `[province * ng + g]`. The same weights as
/// `ceteris_reference::io::Inputs::index_weights`, so V1 normalizes run and reference alike.
pub fn price_index_weights(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let ng = inp.n_goods();
    let base = base_income(inp, params);
    let mut out = vec![0.0; inp.n_provinces() * ng];
    for i in 0..inp.n_provinces() {
        let c = inp.country_of(i);
        let income = base[i];
        let omega = &inp.countries.omega[c];
        let total: f64 = omega.iter().sum();
        for g in 0..ng {
            out[i * ng + g] = omega[g] / total * income;
        }
    }
    out
}

/// Whether a world of `inp` under `params` pays transfers (ADR 0100): S22 on and some share
/// nonzero.
pub fn transfers_on(inp: &EconInputs, params: &EconParams) -> bool {
    params.transfers != Transfers::Off && inp.has_transfers()
}

fn open_n(ledger: &mut Ledger, n: usize) -> Vec<AccountId> {
    (0..n).map(|_| ledger.open()).collect()
}

fn open_wide_n(ledger: &mut Ledger, n: usize) -> Vec<AccountId> {
    (0..n).map(|_| ledger.open_wide()).collect()
}

/// Creates `change` of `good` in `account`, or destroys `-change` of it.
pub(crate) fn adjust_stock(ledger: &mut Ledger, account: AccountId, good: usize, change: f64) {
    if change >= 0.0 {
        ledger.create(account, good, change);
    } else {
        ledger.destroy(account, good, -change);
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

/// Buyer prices of every cell, `[province * ng + g]`, with origins posting `price` on
/// `active` markets: a traded good's buyer price q_d = Gamma_d P_d (ADR 0200; `gamma` one
/// column per traded good; infinite where no active origin is reachable) and the expected
/// months in transit (`lead`, the arrival slots of `source` and `dispatch` of one unit at every
/// destination, weighted by the units arriving); a local good's posted price, lead 0.
/// `sourced` holds one sourcing per traded good, left at the unit spending: T2 sources the
/// same good at the same prices on it again, and `source` then reuses the origin access.
/// Traded goods run in parallel, each on its own `sourced` and `columns` entry. Without
/// `full`, the unit dispatch computes only the arrivals ([`arrivals`]), all that the index and
/// the lead read; with it, every output of `dispatch`. Under the currency layer `rate` holds
/// each province's rate: origin prices enter the kernel at their rate and a destination's
/// buyer price leaves it at one over its own, as at T2 (econ SPEC, Currencies); empty, prices
/// pass as posted.
#[allow(clippy::too_many_arguments)]
fn delivered_prices<T: Real + Send + Sync>(
    full: bool,
    kernel: &Kernel,
    target: &Kernel,
    price: &[T],
    weight_price: &[T],
    active: &[bool],
    gamma: &[Vec<f64>],
    rate: &[f64],
    sourced: &mut [Sourced<T>],
    columns: &mut [Columns<T>],
    index: &mut [T],
    lead: &mut [T],
) {
    let ng = kernel.n_goods();
    let np = price.len() / ng;
    // `sourced[g]` and `columns[g]` belong to good g, so the traded goods must come first
    let n_traded = sourced.len();
    assert!(
        columns.len() == n_traded
            && (0..ng).all(|g| kernel.try_good(g).is_some() == (g < n_traded)),
        "traded goods must be goods 0 to {n_traded}"
    );
    let (zero, one) = (T::cst(0.0), T::cst(1.0));
    let (spend, fill) = (vec![[one, zero]; np], vec![[one; 2]; np]);
    sourced
        .par_iter_mut()
        .zip(columns.par_iter_mut())
        .enumerate()
        .for_each(|(g, (unit, col))| {
            col.gather(price, active, g, ng);
            col.gather_weight(weight_price, g, ng);
            col.prices_to_numeraire(rate);
            let sticky = (!weight_price.is_empty()).then_some(Sticky {
                weight_price: &col.weight_price[..],
                target,
            });
            source_weighted(
                kernel,
                g,
                &col.price,
                sticky,
                &col.active,
                &gamma[g],
                &spend,
                unit,
            );
            if full {
                dispatch(kernel, g, &col.price, &fill, unit);
            } else {
                arrivals(kernel, g, unit);
            }
            col.index.clone_from(&unit.buyer_price);
            for (q, &e) in col.index.iter_mut().zip(rate) {
                *q = *q / e;
            }
            col.lead.clear();
            for d in 0..np {
                let slots = unit.arrive.iter().map(|a| a[d][INTERMEDIATE]);
                let units: T = slots.clone().sum();
                let weighted: T = slots.enumerate().map(|(s, x)| x * s as f64).sum();
                col.lead.push(if units.value() > 0.0 {
                    weighted / units
                } else {
                    zero
                });
            }
        });
    for d in 0..np {
        for g in 0..ng {
            let cell = d * ng + g;
            (index[cell], lead[cell]) = match columns.get(g) {
                Some(col) => (col.index[d], col.lead[d]),
                None => (price[cell], zero),
            };
        }
    }
}

/// Base delivered prices and selection constants per province, in the data state (every price
/// 1, the traded markets of [`active_cells`], which do not depend on input coefficients) over
/// the kernel of `inp`'s network under `trade`. The base price of a traded good is the
/// delivered unit price of the physical arrivals, 1 / alpha_d with alpha_d the units that
/// survive the losses per unit of spending (infinite where no active origin is reachable), and
/// Gamma = (1 / alpha_d) / P_d (ADR 0200; 1 where unreachable), so that the buyer price of tick
/// 0, Gamma P_d, is the base price. Local goods: the country's price level p_c (ADR 0098) and 1.
pub fn base_delivered_prices(inp: &EconInputs, trade: &TradeParams) -> (Rows<f64>, Rows<f64>) {
    let (ng, nt) = (inp.n_goods(), inp.goods.traded);
    let kernel = Kernel::build(&inp.network, &inp.weight, &inp.wedges, trade);
    let np = inp.n_provinces();
    let ent = &inp.enterprises;
    let mut active = vec![false; np * ng];
    for e in 0..inp.n_enterprises() {
        let g = usize::from(ent.good[e]);
        if g < nt && ent.a[e] * ent.va0[e] > 0.0 {
            active[ent.province[e] as usize * ng + g] = true;
        }
    }
    let (mut index, mut lead) = (vec![0.0; np * ng], vec![0.0; np * ng]);
    let price = vec![1.0; np * ng];
    let n_traded = inp.goods.traded;
    let mut sourced: Vec<Sourced> = (0..n_traded).map(|_| Sourced::new()).collect();
    let mut columns = vec![Columns::default(); n_traded];
    let ones = vec![vec![1.0; np]; n_traded];
    delivered_prices(
        true,
        &kernel,
        &kernel,
        &price,
        &[],
        &active,
        &ones,
        &[],
        &mut sourced,
        &mut columns,
        &mut index,
        &mut lead,
    );
    let (mut base, mut gamma) = (Rows::filled(np, ng, 1.0), Rows::filled(np, ng, 1.0));
    for d in 0..np {
        for g in nt..ng {
            base[d][g] = inp.data_state_price(d, g);
        }
    }
    for (g, unit) in sourced.iter().enumerate() {
        for d in 0..np {
            let alpha: f64 = unit.survived.iter().map(|s| s[d]).sum();
            let ces = unit.price_index[d];
            if alpha > 0.0 {
                base[d][g] = 1.0 / alpha;
                gamma[d][g] = base[d][g] / ces;
            } else {
                base[d][g] = f64::INFINITY;
            }
        }
    }
    (base, gamma)
}

/// Relative rounding of market holdings that the transit accounts carry (`EconWorld::end_tick`).
const TRANSIT_ROUNDING: f64 = 1e-12;

impl EconWorld {
    /// Builds the kernel, opens the accounts and seeds the initial state: the calibrated
    /// steady state of `EconInputs::steady` (ADR 0089, [`EconWorld::start_steady`]) when the
    /// inputs carry one, else the 2000 data state: prices 1 (p_c for local goods, ADR 0098),
    /// base wages w0 and employment L0 from the inputs, unemployment at the natural rate u*,
    /// input stocks at E3's order-up-to level, (1 + COVER + L_k) months of base use (base
    /// output Y0 = A VA0 / a_VA, L_k the lead at those prices), origin inventories at
    /// coverage times own base output (see [`EconWorld::stock_base_output`]), nothing in
    /// flight, and one month of base
    /// dividends (the pop's population share of its country's profit pool, `(1 - s_L) VA0`
    /// per enterprise) minted to each pop: tick 0 wages are paid at E2, so tick 0 spending is
    /// one month of base income. Panics on invalid inputs or a base point other than base
    /// employment = (1 - u*) L^s under `params.edu_eff`, on a storage loss without speculation
    /// ([`TradeParams::check_storage`]), and on a calibrated start under structural
    /// parameters other than the defaults with the calibrated border friction
    /// ([`structural_digest`], [`EconInputs::trade_params`]).
    /// Block limits that fail at `params` and `trade` panic here; [`EconWorld::try_new`] returns
    /// them.
    pub fn new(inputs: Arc<EconInputs>, params: EconParams, trade: TradeParams) -> EconWorld {
        let kernel = Arc::new(Kernel::build(
            &inputs.network,
            &inputs.weight,
            &inputs.wedges,
            &trade,
        ));
        inputs.validate();
        trade.check_storage().unwrap_or_else(|e| panic!("{e}"));
        assert!(
            !params.critical_inputs || inputs.has_phi(),
            "S24 critical inputs needs binding weights phi in the inputs (ADR 0577)"
        );
        let inp = &*inputs;
        let (np, nc) = (inp.n_provinces(), inp.n_countries());
        let (n_pops, n_ent) = (inp.n_pops(), inp.n_enterprises());
        let target = Arc::clone(&kernel);
        let digest = static_digest(inp, &params, &trade);
        let (base_digest, network) = (inp.base_digest(), network_digest(&inp.network));
        let networks = Arc::new(vec![(network, Arc::new(inp.network.clone()))]);

        assert_eq!(
            trade.goods, inp.goods,
            "the trade parameters are for other goods than the inputs"
        );
        let (ng, n_traded) = (inp.n_goods(), inp.goods.traded);
        let mut ledger = Ledger::new(ng);
        let accounts = Accounts {
            pop: open_n(&mut ledger, n_pops),
            enterprise: open_n(&mut ledger, n_ent),
            market: open_wide_n(&mut ledger, np),
            gateway: open_wide_n(&mut ledger, inp.network.n_gateways()),
            transit: open_n(&mut ledger, n_traded),
            rebate: open_wide_n(&mut ledger, nc),
            dividend: open_wide_n(&mut ledger, nc),
            mint: ledger.open_wide(),
            transfer: transfers_on(inp, &params).then(|| ledger.open_wide()),
            foreign: inp.has_foreign().then(|| ledger.open_wide()),
            government: open_wide_n(&mut ledger, nc),
        };

        let edu_eff = |k: usize| params.edu_eff[usize::from(inp.pops.edu[k])];
        let layout = Layout::build(inp, &params, &trade, accounts);
        let employed: Vec<f64> = (0..n_pops)
            .map(|k| {
                let i = inp.pops.province[k] as usize;
                (1.0 - inp.countries.u_star[inp.country_of(i)]) * inp.pops.labour_force[k]
            })
            .collect();
        for i in 0..np {
            let l0: f64 = layout.enterprises(i).map(|e| inp.enterprises.l0[e]).sum();
            let u = inp.countries.u_star[inp.country_of(i)];
            let base = (1.0 - u) * layout.labour_supply[i];
            assert!(
                (l0 / base - 1.0).abs() <= LABOUR_TOLERANCE,
                "province {i}: base employment {l0} is not (1 - u*) L^s = {base}; \
                 fill the base point with these education efficiencies"
            );
            let effective: f64 = layout.pops(i).map(|k| edu_eff(k) * employed[k]).sum();
            assert!(effective > 0.0, "province {i} has no employed labour");
        }

        let mut markets = Markets::new(np, &inp.goods);
        markets.active = active_cells(inp);

        let mut w = EconWorld {
            wage: inp.provinces.w0.clone(),
            wage_clip_ticks: vec![0; np],
            expected_inflation: 0.0,
            price_level: 0.0,
            anchor_base: None,
            employment: inp.enterprises.l0.clone(),
            employed,
            income: vec![0.0; n_pops],
            output: vec![0.0; n_ent],
            sales: vec![0.0; n_ent],
            profit: vec![0.0; n_ent],
            consigned: vec![0.0; n_ent],
            anchor_chain: None,
            pop: None,
            migration: None,
            settlement: None,
            wage_grid: None,
            monetary: None,
            fiscal: None,
            energy: None,
            state_cells: None,
            capital: None,
            currencies: None,
            consumption: None,
            disease: None,
            demand_base: None,
            events: EventLog::default(),
            pop_drift: None,
            scratch: Scratch::new(nc, np, n_pops, n_ent, &inp.goods),
            ledger,
            balance_t: None,
            goods_t: None,
            seeds: Seeds::default(),
            markets,
            pipeline: Pipeline::new(n_pops + n_ent, ng),
            price_index: vec![0.0; np * ng],
            inputs,
            kernel,
            target,
            smooth: Vec::new(),
            weight_price: Vec::new(),
            params,
            trade,
            layout: Arc::new(layout),
            digest,
            base_digest,
            network_digest: network,
            networks,
        };
        match w.inputs.steady.clone() {
            Some(steady) => {
                assert_eq!(
                    structural_digest(&w.inputs, &w.params, &w.trade),
                    structural_digest(&w.inputs, &EconParams::default(), &w.inputs.trade_params()),
                    "the calibrated steady state was built under the default structural \
                     parameters and the calibrated border friction (`EconInputs::trade_params`); \
                     start from the data state (`--data-state`) or recalibrate"
                );
                w.start_steady(&steady)
            }
            None => {
                if w.inputs.market_elasticity.is_some() {
                    assert_eq!(
                        structural_digest(&w.inputs, &w.params, &w.trade),
                        structural_digest(
                            &w.inputs,
                            &EconParams::default(),
                            &w.inputs.trade_params()
                        ),
                        "the market elasticities were computed under the default structural \
                         parameters and the calibrated border friction \
                         (`EconInputs::trade_params`), so their price gains (ADR 0263) would be \
                         stale; recalibrate, or start inputs without a calibration"
                    );
                }
                w.start_data_state()
            }
        }
        if let Some(cells) = &w.layout.re_cells {
            w.markets.enable_re_storage(cells.clone());
        }
        w
    }

    /// [`EconWorld::new`], returning the block whose limits fail at `params` and `trade`
    /// ([`check_run_limits`]) instead of panicking; the other panics of `new` stand.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the run's parameters ([`BlockError`]).
    pub fn try_new(
        inputs: Arc<EconInputs>,
        params: EconParams,
        trade: TradeParams,
    ) -> Result<EconWorld, BlockError> {
        check_run_limits(&inputs, &params, &trade)?;
        Ok(Self::new(inputs, params, trade))
    }

    /// Switches population on: `cohorts` in province order, evolving under `demography` at
    /// system 220.
    pub fn with_population(mut self, demography: Demography, cohorts: Cohorts) -> EconWorld {
        assert_eq!(
            cohorts.n_provinces(),
            self.inputs.n_provinces(),
            "one cohort block per province"
        );
        self.pop = Some((demography, cohorts));
        self
    }

    /// Switches migration (system 227) on; requires population.
    pub fn with_migration(mut self, migration: Migration) -> EconWorld {
        let np = self.inputs.n_provinces();
        assert!(self.pop.is_some(), "migration needs population");
        assert_eq!(migration.v.len(), np, "one value per province");
        assert_eq!(migration.accounts.len(), self.inputs.n_countries());
        self.migration = Some(migration);
        self
    }

    /// Switches endemic disease on, with `coverage` per province held until edited; requires
    /// population, whose snapshot section it follows.
    pub fn with_disease(mut self, disease: Disease, coverage: Coverage) -> EconWorld {
        let n = self.inputs.n_provinces();
        assert!(self.pop.is_some(), "disease needs population");
        assert_eq!(disease.n_provinces(), n);
        assert_eq!(coverage.len(), n);
        self.disease = Some((disease, coverage));
        self
    }

    /// Switches settlement classes (system 229) on; requires population and migration, whose
    /// snapshot section it follows.
    pub fn with_settlement(mut self, settlement: Settlement) -> EconWorld {
        assert!(self.migration.is_some(), "settlement needs migration");
        assert_eq!(settlement.n_provinces(), self.inputs.n_provinces());
        assert_eq!(settlement.income.len(), self.inputs.n_countries());
        self.settlement = Some(settlement);
        self
    }

    /// Switches the wage grid (system 225) on; it needs no other section.
    pub fn with_wage_grid(mut self, grid: WageGrid) -> EconWorld {
        assert_eq!(grid.n_provinces(), self.inputs.n_provinces());
        self.wage_grid = Some(grid);
        self
    }

    /// Switches monetary policy (system 230) on, one bank per country.
    pub fn with_monetary(mut self, policy: crate::monetary::Policy) -> EconWorld {
        assert_eq!(policy.banks.len(), self.inputs.n_countries());
        self.monetary = Some(policy);
        self
    }

    /// Whether a section that writes the event log is on (RFC 0509): today the monetary
    /// section with its regime hazards. The snapshot carries the log while this holds.
    pub fn logging(&self) -> bool {
        self.monetary.as_ref().is_some_and(|m| m.hazards.is_some())
    }

    /// The event log (spec 4.1): every discrete decision of the run so far, in the order taken.
    pub fn events(&self) -> &EventLog {
        &self.events
    }

    /// Switches the energy wedges (system 233) on, one set per country. Needs the fiscal system:
    /// excise and subsidy post to the government account, which is untouched while fiscal is off
    /// (ADR 0359, #630).
    pub fn with_energy_policy(mut self, policy: crate::energy_policy::EnergyPolicy) -> EconWorld {
        assert!(
            self.fiscal.is_some(),
            "energy policy needs the fiscal system on first (ADR 0359)"
        );
        assert_eq!(policy.countries.len(), self.inputs.n_countries());
        assert!(policy.goods.iter().all(|&g| g < self.inputs.n_goods()));
        self.energy = Some(policy);
        self
    }

    /// Switches the state energy cells on: each enterprise's state share of its payout goes to
    /// its country's government account. Needs the fiscal system, as the energy wedges do.
    pub fn with_state_cells(mut self, cells: crate::state_cells::StateCells) -> EconWorld {
        assert!(
            self.fiscal.is_some(),
            "state cells need the fiscal system on first (ADR 0359)"
        );
        assert_eq!(cells.share.len(), self.inputs.n_enterprises());
        self.state_cells = Some(cells);
        self
    }

    /// Switches the capital pipelines (system 234) on, one per enterprise.
    pub fn with_capital(mut self, capital: crate::investment::Capital) -> EconWorld {
        assert_eq!(capital.pipelines.len(), self.inputs.n_enterprises());
        self.capital = Some(capital);
        self
    }

    /// The orders of capital switched on now, in money at this tick's prices, and their goods
    /// per unit (#534). Each country invests what its pops would spend at the fixed investment
    /// shares this tick, `I_c = sum_g inv_cg M_c` with `M_c` its pops' money and the wages they
    /// are paid at E2 at the current wage and employment; each of its
    /// enterprises orders the part of `I_c` its gross operating surplus `(1 - s_L) VA0` is of
    /// the country's, at the mix `inv_cg / sum inv_c` over the buyer price at its province
    /// (shares of goods without a finite price spread over the rest), so one unit of capital
    /// costs one unit of money at switch-on.
    pub fn capital_orders(&mut self) -> (Vec<f64>, Vec<Vec<f64>>) {
        self.refresh_price_index();
        let (inp, lay) = (&*self.inputs, &*self.layout);
        let (nc, ng) = (inp.n_countries(), inp.n_goods());
        // pops spend at E3 their balance and this tick's wages, paid at E2 at the current wage
        // and employment
        let mut money = vec![0.0; nc];
        for (k, &a) in lay.accounts.pop.iter().enumerate() {
            money[inp.country_of(inp.pops.province[k] as usize)] +=
                to_numeraire(self.ledger.money(a));
        }
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            money[inp.country_of(i)] += self.wage[i] * self.employment[e];
        }
        let surplus = |e: usize| (1.0 - inp.ent_s_l(e)) * inp.enterprises.va0[e];
        let mut pool = vec![0.0; nc];
        for e in 0..inp.n_enterprises() {
            pool[inp.country_of(inp.enterprises.province[e] as usize)] += surplus(e);
        }
        (0..inp.n_enterprises())
            .map(|e| {
                let i = inp.enterprises.province[e] as usize;
                let c = inp.country_of(i);
                let inv = &lay.pigl[c].inv;
                let price = &self.price_index[i * ng..(i + 1) * ng];
                let reach = |g: usize| inv[g] > 0.0 && price[g].is_finite() && price[g] > 0.0;
                let reached: f64 = (0..inv.len()).filter(|&g| reach(g)).map(|g| inv[g]).sum();
                if reached <= 0.0 || pool[c] <= 0.0 {
                    return (0.0, vec![0.0; ng]);
                }
                let total: f64 = inv.iter().sum();
                let order = total * money[c] * surplus(e) / pool[c];
                let mix = (0..ng)
                    .map(|g| {
                        if reach(g) {
                            inv[g] / reached / price[g]
                        } else {
                            0.0
                        }
                    })
                    .collect();
                (order.max(0.0), mix)
            })
            .unzip()
    }

    /// Switches capital on now (#534) with one asset class: [`EconWorld::capital_orders`] from
    /// the steady state of ADR 0204 they sustain, with `stages` Erlang stages of mean total time
    /// `mean_time` months, depreciation `delta` a month and a permit lag of `permit_lag` months.
    pub fn open_capital(&mut self, stages: usize, mean_time: f64, delta: f64, permit_lag: usize) {
        let (order, mix) = self.capital_orders();
        self.capital = Some(crate::investment::Capital::steady_state(
            order,
            mix,
            &[crate::investment::Schedule {
                stages,
                mean_time,
                delta,
                permit_lag,
            }],
        ));
    }

    /// Switches capital on now (#534) with one pipeline per enterprise and asset class, each
    /// class its goods and schedule (ADR 0204): each enterprise's
    /// [`EconWorld::capital_orders`] order is split over the classes by the cost of their goods
    /// in its mix at switch-on prices, each class's mix rescaled so a unit still costs a unit.
    /// Panics unless every good is in exactly one class.
    pub fn open_capital_classes(&mut self, classes: &[(Vec<usize>, crate::investment::Schedule)]) {
        let (order, mix) = self.capital_orders();
        let (inp, ng) = (&*self.inputs, self.inputs.n_goods());
        let mut class_of = vec![usize::MAX; ng];
        for (a, (goods, _)) in classes.iter().enumerate() {
            for &g in goods {
                assert_eq!(class_of[g], usize::MAX, "good {g} in two asset classes");
                class_of[g] = a;
            }
        }
        assert!(
            class_of.iter().all(|&a| a != usize::MAX),
            "a good in no asset class"
        );
        let n = classes.len();
        let (mut orders, mut mixes) = (Vec::with_capacity(order.len() * n), Vec::new());
        for (e, (&o, m)) in order.iter().zip(&mix).enumerate() {
            let i = inp.enterprises.province[e] as usize;
            let price = &self.price_index[i * ng..(i + 1) * ng];
            for a in 0..n {
                let cost: f64 = (0..ng)
                    .filter(|&g| class_of[g] == a && m[g] > 0.0)
                    .map(|g| m[g] * price[g])
                    .sum();
                let part = (0..ng)
                    .map(|g| {
                        if class_of[g] == a && cost > 0.0 {
                            m[g] / cost
                        } else {
                            0.0
                        }
                    })
                    .collect();
                orders.push(if cost > 0.0 { o * cost } else { 0.0 });
                mixes.push(part);
            }
        }
        let schedules: Vec<_> = classes.iter().map(|(_, s)| *s).collect();
        self.capital = Some(crate::investment::Capital::steady_state(
            orders, mixes, &schedules,
        ));
    }

    /// Switches the 7.4 order rule on over capital switched on (RFC 0477): the orders now are
    /// its references O0, at each class's depreciation and the expectation gain P45.
    pub fn open_investment_rule(&mut self) {
        let inp = &*self.inputs;
        let country = (0..inp.n_enterprises())
            .map(|e| inp.country_of(inp.enterprises.province[e] as usize) as u32)
            .collect();
        let gain = self.trade.expectation_gain;
        let c = self.capital.as_mut().expect("capital on");
        let delta: Vec<f64> = c.pipelines[..c.classes].iter().map(|p| p.delta()).collect();
        c.rule = Some(crate::investment_rule::OrderRule::new(
            c.order.clone(),
            country,
            inp.n_countries(),
            &delta,
            gain,
        ));
    }

    /// Switches the government accounts (system 232) on, one per country.
    pub fn with_fiscal(mut self, government: crate::fiscal::Government) -> EconWorld {
        assert_eq!(government.fiscal.len(), self.inputs.n_countries());
        let unit = |x: f64| (0.0..=1.0).contains(&x);
        for f in &government.fiscal {
            assert!(unit(f.compliance), "fiscal compliance outside [0, 1]");
            for x in &f.instruments {
                assert!(
                    unit(x.rate) && unit(x.informality) && unit(x.capacity),
                    "fiscal rate, informality or capacity outside [0, 1]"
                );
            }
        }
        self.fiscal = Some(government);
        self
    }

    /// Switches the currency layer on (ADR 0228, RFC 0366): `of_country` is each country's
    /// currency index, dense from 0, shared by union members. Every rate stays 1 and nothing
    /// real changes; the currency accounts open after every existing one.
    pub fn with_currencies(mut self, of_country: Vec<u32>) -> EconWorld {
        self.open_currencies(of_country);
        self
    }

    /// [`EconWorld::with_currencies`] in place, for `section.currencies` (ADR 0527).
    pub(crate) fn open_currencies(&mut self, of_country: Vec<u32>) {
        let inp = Arc::clone(&self.inputs);
        assert_eq!(of_country.len(), inp.n_countries());
        let mut gdp = vec![0.0; inp.n_countries()];
        for e in 0..inp.n_enterprises() {
            gdp[inp.country_of(inp.enterprises.province[e] as usize)] += inp.enterprises.va0[e];
        }
        let countries = self.countries_of_holders();
        self.currencies = Some(crate::currency::Currencies::open(
            &mut self.ledger,
            &self.layout.accounts,
            of_country,
            &gdp,
            &inp.network.gateway_country,
            &countries,
        ));
        self.rebase_price_level();
    }

    /// The country of each pop, enterprise and province.
    fn countries_of_holders(&self) -> crate::currency::CountryOf {
        let inp = &self.inputs;
        crate::currency::CountryOf {
            pop: (0..inp.n_pops())
                .map(|k| inp.country_of(inp.pops.province[k] as usize))
                .collect(),
            enterprise: (0..inp.n_enterprises())
                .map(|e| inp.country_of(inp.enterprises.province[e] as usize))
                .collect(),
            province: (0..inp.n_provinces()).map(|i| inp.country_of(i)).collect(),
        }
    }

    /// Per ledger account, the country that owns it, for an entry's conversion.
    fn entry_owners(&self) -> Vec<Option<usize>> {
        let holders = self.countries_of_holders();
        crate::currency::account_countries(
            self.ledger.n_accounts(),
            &self.layout.accounts,
            &self.inputs.network.gateway_country,
            &holders,
        )
    }

    /// Whether `country`'s entry into `host`'s currency converts within range (RFC 0482): both
    /// rates finite and positive, every converted balance within its account's kind and every
    /// mint and receiving account within its own, and the restated integer amounts within their
    /// types ([`Self::local_amounts_fit`]). A refused entry changes nothing. Needs the currency
    /// layer and two different currencies.
    pub fn union_entry_fits(&self, country: usize, host: usize) -> bool {
        let cur = self.currencies.as_ref().expect("an entry needs currencies");
        let (x, u) = (
            cur.of_country[country] as usize,
            cur.of_country[host] as usize,
        );
        let (ex, eu) = (cur.e[x], cur.e[u]);
        if !(ex.is_finite() && ex > 0.0 && eu.is_finite() && eu > 0.0) {
            return false;
        }
        if ex != eu && !self.local_amounts_fit(country, ex, eu) {
            return false;
        }
        let l = &self.ledger;
        let fits = |a: AccountId, v: Option<i128>| {
            v.is_some_and(|v| l.is_wide(a) || i64::try_from(v).is_ok())
        };
        let (mut out_x, mut in_u) = (Some(0i128), Some(0i128));
        for (a, _) in (self.entry_owners().iter().enumerate()).filter(|(_, o)| **o == Some(country))
        {
            let a = AccountId(a as u32);
            let b = l.money_wide(a);
            let got = cur.convert_wide(x, u, b);
            if !fits(a, got) {
                return false;
            }
            out_x = out_x.and_then(|s| s.checked_add(b));
            in_u = in_u.and_then(|s| s.checked_add(got?));
        }
        let mint_x = out_x.and_then(|s| l.money_wide(cur.mint[x]).checked_add(s));
        let mint_u = in_u.and_then(|s| l.money_wide(cur.mint[u]).checked_sub(s));
        if !fits(cur.mint[x], mint_x) || !fits(cur.mint[u], mint_u) {
            return false;
        }
        let retires = cur.of_country.iter().filter(|&&c| c as usize == x).count() == 1;
        if retires {
            let q = l.money_wide(cur.financier[x]);
            let got = cur.convert_wide(x, u, q);
            let fin = got.and_then(|g| l.money_wide(cur.financier[u]).checked_add(g));
            let mint = got.and_then(|g| mint_u?.checked_sub(g));
            let into = if u as u32 == cur.numeraire {
                cur.financier[u]
            } else {
                cur.reserve[u]
            };
            let reserve = l.money_wide(cur.reserve[x]);
            let base = if into == cur.financier[u] {
                fin
            } else {
                Some(l.money_wide(into))
            };
            let gains = base.and_then(|b| b.checked_add(reserve));
            if !fits(cur.financier[u], fin) || !fits(cur.mint[u], mint) || !fits(into, gains) {
                return false;
            }
        }
        true
    }

    /// Country `country` enters the currency of country `host` at this tick boundary (RFC
    /// 0472, ADRs 0673 to 0676): at a cross rate r = e_X / e_U other than 1, every level in its
    /// local unit is first restated at r (RFC 0482, ADRs 0712 and 0713); its accounts convert
    /// onto the host's currency U
    /// ([`crate::currency::Currencies::enter`]); its central bank leaves policy and follows U's
    /// bank, or the root of U's bank's follower chain. Its old regime and neutral-rate filter pass
    /// to its heir, the next bank of X if X carries on and U's bank if X retires, when the heir
    /// anchored on it; every other bank that pegged to or followed it re-points to the heir. The
    /// last index of U, and of the
    /// entrant's old currency X if it carries on, and U's money anchor I0 and M0 are re-taken
    /// at the current prices on the new membership. Needs the currency layer; the caller
    /// checks the countries ([`crate::edit`]) and the conversions ([`Self::union_entry_fits`]).
    pub fn enter_union(&mut self, country: usize, host: usize) {
        use crate::monetary::Regime;
        let owner = self.entry_owners();
        let cur = self.currencies.as_ref().expect("an entry needs currencies");
        let (from, to) = (cur.of_country[country], cur.of_country[host]);
        let (ex, eu) = (cur.e[from as usize], cur.e[to as usize]);
        if ex != eu {
            self.restate_local(country, ex, eu);
        }
        let cur = self.currencies.as_mut().expect("checked");
        let (x, retired) = cur.enter(&mut self.ledger, &owner, country, host);
        let u = cur.of_country[country] as usize;
        let bank_u = cur.bank[u] as usize;
        let heir = if retired {
            bank_u
        } else {
            cur.bank[x] as usize
        };
        if let Some(policy) = &mut self.monetary {
            let inherits = matches!(
                policy.banks[heir].regime,
                Regime::Follower { anchor } | Regime::HardPeg { anchor, .. } if anchor == country
            );
            if inherits && !policy.hlw.is_empty() {
                policy.hlw.swap(country, heir);
            }
            let banks = &mut policy.banks;
            let prior = banks[country].regime;
            for (k, b) in banks.iter_mut().enumerate() {
                b.regime = match b.regime {
                    _ if k == country => continue,
                    _ if k == heir && inherits => prior,
                    Regime::Follower { anchor } if anchor == country => {
                        Regime::Follower { anchor: heir }
                    }
                    Regime::HardPeg {
                        anchor,
                        fallback,
                        defence_premium,
                    } if anchor == country => Regime::HardPeg {
                        anchor: heir,
                        fallback,
                        defence_premium,
                    },
                    r => r,
                };
            }
            let mut anchor = bank_u;
            for _ in 0..banks.len() {
                match banks[anchor].regime {
                    Regime::Follower { anchor: a } if a != country => anchor = a,
                    _ => break,
                }
            }
            banks[country].regime = Regime::Follower { anchor };
        }
        let moved: Vec<usize> = std::iter::once(u).chain((!retired).then_some(x)).collect();
        let index = self.area_price_index();
        let cur = self.currencies.as_mut().expect("checked");
        for &a in &moved {
            if index[a].is_finite() {
                cur.price_level[a] = index[a];
            }
        }
        crate::systems::retake_money_anchor(self, &moved);
    }

    /// Endows country `country`'s central bank with `amount` minor units of numeraire money as
    /// foreign reserves, issued by the numeraire's mint into its currency's reserve account
    /// under [`RESERVES`] (RFC 0454). Needs the currency layer; the numeraire holds none of its
    /// own, and a union's members share their anchor's account.
    pub fn with_reserves(mut self, country: usize, amount: i64) -> EconWorld {
        self.endow_reserves(country, amount);
        self
    }

    /// [`EconWorld::with_reserves`] in place, before the first tick and before a
    /// [`crate::sfc::LedgerView`] is made: the view reads a tick's flows from its journal, which
    /// each tick clears at its start, so an endowment between ticks would not close its
    /// matrices.
    pub fn endow_reserves(&mut self, country: usize, amount: i64) {
        let cur = self.currencies.as_ref().expect("reserves need currencies");
        let c = cur.of_country[country];
        assert_ne!(
            c, cur.numeraire,
            "the numeraire holds no reserves of its own"
        );
        assert!(amount >= 0, "reserves are an asset");
        let (from, to) = (cur.mint[cur.numeraire as usize], cur.reserve[c as usize]);
        self.ledger.transfer(RESERVES, from, to, amount);
    }

    /// Switches the exchange-rate rule of system 231 on (ADR 0228, ADRs 0403 to 0407): `gamma`
    /// is P184, `half_life` P185 in months. Needs the currency layer. P184 is scaled each tick
    /// by Y_c(t), the area's annual potential output at posted prices
    /// ([`crate::fx::nominal_output`], RFC 0498); at the data state that is 12 times the monthly
    /// value added of the currency's countries.
    pub fn with_fx(mut self, gamma: f64, half_life: f64) -> EconWorld {
        if let Err(c) = self.open_fx(gamma, half_life) {
            panic!("currency {c} has no output");
        }
        self
    }

    /// [`EconWorld::with_fx`] in place, for `section.fx` (ADR 0527). A currency whose countries
    /// have no value added has no Y_c to scale P184 by, and is refused by its index.
    pub(crate) fn open_fx(&mut self, gamma: f64, half_life: f64) -> Result<(), u32> {
        assert!(
            gamma >= 0.0 && half_life > 0.0,
            "fx parameters out of range"
        );
        assert!(self.currencies.is_some(), "with_fx needs currencies");
        let y = crate::fx::nominal_output(self);
        let cur = self.currencies.as_mut().expect("checked");
        if let Some(c) = (0..y.len()).find(|&c| !cur.retired[c] && !crate::fx::is_scale(y[c])) {
            return Err(c as u32);
        }
        cur.fx = Some(crate::currency::Fx {
            gamma,
            decay: 1.0 - libm::exp2(-1.0 / half_life),
        });
        Ok(())
    }

    /// The 2000 data state of [`EconWorld::new`] on a world fresh from its accounts.
    fn start_data_state(&mut self) {
        let ng = self.inputs.n_goods();
        let (inp, lay) = (Arc::clone(&self.inputs), Arc::clone(&self.layout));
        let (inp, lay) = (&*inp, &*lay);
        let accounts = &lay.accounts;
        // one month of base dividends, minted: the national profit pool now, wages at E2
        let pool = base_profit_pool(inp);
        for k in 0..inp.n_pops() {
            let i = inp.pops.province[k] as usize;
            let dividends = lay.dividend[k] * pool[inp.country_of(i)];
            self.ledger
                .transfer(MINT, accounts.mint, accounts.pop[k], to_minor(dividends));
        }
        // local goods at the country's price level p_c (ADR 0098), traded goods at 1
        for i in 0..inp.n_provinces() {
            for g in inp.goods.traded..ng {
                self.markets.price[i * ng + g] = inp.data_state_price(i, g);
            }
        }
        self.refresh_price_index();
        // input stocks at E3's order-up-to level, (1 + COVER + L_k) months of base use with
        // L_k the lead at these prices (0 for local goods) and Y0 = A VA0 / a_VA, nothing in
        // flight: the inventory position of the steady state (RFC 0513)
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / lay.a_va[e];
            for k in 0..ng {
                let target = 1.0 + crate::systems::COVER + self.scratch.lead[i * ng + k];
                let q = target * lay.coef[e][k] * y0;
                if q > 0.0 {
                    self.ledger.create(accounts.enterprise[e], k, q);
                }
            }
        }
        self.rebase_price_level();
        self.stock_base_output();
    }

    /// The calibrated steady state at the start of a tick (ADR 0089, stage 5), on a world
    /// fresh from its accounts: posted prices, the last D, Q and sales, merchant and input
    /// stocks, the goods in flight, each pop's money and last income, each enterprise's last
    /// output, sales and profit; wages w0, employment L0 and unemployment u* as in the data
    /// state; buyer prices refreshed at the posted prices, pi^e = 0.
    fn start_steady(&mut self, s: &Steady) {
        let (ng, nt) = (self.inputs.n_goods(), self.inputs.goods.traded);
        let (inp, lay) = (Arc::clone(&self.inputs), Arc::clone(&self.layout));
        let (inp, lay) = (&*inp, &*lay);
        let acc = &lay.accounts;
        let m = &mut self.markets;
        m.price.copy_from_slice(&s.price);
        m.supply.copy_from_slice(&s.supply);
        m.demand.copy_from_slice(&s.demand);
        m.demand_int.copy_from_slice(&s.demand_int);
        m.demand_hh.copy_from_slice(&s.demand_hh);
        m.sales.copy_from_slice(&s.sales);
        for (cell, &stock) in s.inventory.iter().enumerate() {
            let held = if m.active[cell] && cell % ng < nt {
                stock
            } else {
                0.0
            };
            m.inventory[cell] = held;
            if held > 0.0 {
                self.ledger.create(acc.market[cell / ng], cell % ng, held);
            }
        }
        for e in 0..inp.n_enterprises() {
            for (k, &stock) in s.stock[e].iter().enumerate() {
                if stock > 0.0 {
                    self.ledger.create(acc.enterprise[e], k, stock);
                }
            }
        }
        let mut in_flight = vec![0.0; inp.n_goods()];
        for &(buyer, g, ahead, units) in &s.pipeline {
            let g = usize::from(g);
            self.pipeline
                .push(usize::from(ahead), buyer as usize, g, units);
            in_flight[g] += units;
        }
        for (g, &units) in in_flight.iter().enumerate() {
            if units > 0.0 {
                self.ledger.create(acc.transit[g], g, units);
            }
        }
        for k in 0..inp.n_pops() {
            self.ledger
                .transfer(MINT, acc.mint, acc.pop[k], to_minor(s.money[k]));
        }
        self.income.copy_from_slice(&s.income);
        self.output.copy_from_slice(&s.output);
        self.sales.copy_from_slice(&s.ent_sales);
        self.profit.copy_from_slice(&s.profit);
        self.refresh_price_index();
        self.rebase_price_level();
    }

    /// Moves a world at the start of a tick off its state, for V1 from a perturbed steady
    /// state (ADR 0089, Tests): every active posted price, every wage, and every positive
    /// input stock and merchant stock times its own factor 1 + size (2u - 1), u uniform from
    /// one Philox stream of `seed`, drawn in that order (cells, provinces, enterprise by
    /// good, cells). Stocks are created or destroyed in the ledger; buyer prices and the price
    /// level follow the new prices, pi^e is kept. Returns the factors in drawing order.
    pub fn perturb(&mut self, seed: u64, size: f64) -> Vec<f64> {
        let ng = self.inputs.n_goods();
        use ceteris_core::entity::{EntityId, Kind};
        use ceteris_core::schedule::SystemId;
        let mut stream = Seed(seed).stream(0, SystemId::OFF_TICK, Kind(0), EntityId(0));
        let mut factors = Vec::new();
        let mut draw = || {
            let f = 1.0 + size * (2.0 * stream.uniform() - 1.0);
            factors.push(f);
            f
        };
        let lay = Arc::clone(&self.layout);
        let acc = &lay.accounts;
        for c in 0..self.markets.price.len() {
            if self.markets.active[c] {
                self.markets.price[c] *= draw();
            }
        }
        for w in &mut self.wage {
            *w *= draw();
        }
        for &account in &acc.enterprise {
            for k in 0..ng {
                let held = self.ledger.goods(account, k);
                if held > 0.0 {
                    adjust_stock(&mut self.ledger, account, k, held * (draw() - 1.0));
                }
            }
        }
        for c in 0..self.markets.inventory.len() {
            let held = self.markets.inventory[c];
            if held > 0.0 {
                let change = held * (draw() - 1.0);
                self.markets.inventory[c] += change;
                adjust_stock(&mut self.ledger, acc.market[c / ng], c % ng, change);
            }
        }
        self.refresh_price_index();
        self.rebase_price_level();
        factors
    }

    /// Money issued by the mint, numeraire units (the M of the money anchor, ADR 0338).
    pub fn money_issued(&self) -> f64 {
        -to_numeraire_wide(self.ledger.money_wide(self.layout.accounts.mint))
    }

    /// Origin inventories of the data state at coverage times the origin's own base output
    /// of the good, s_g Y0 with Y0 = A VA0 / a_VA, at every active traded cell; local goods
    /// hold none.
    fn stock_base_output(&mut self) {
        let (inp, lay) = (Arc::clone(&self.inputs), Arc::clone(&self.layout));
        let (inp, lay) = (&*inp, &*lay);
        let ng = inp.n_goods();
        for e in 0..inp.n_enterprises() {
            let (o, g) = (
                inp.enterprises.province[e] as usize,
                usize::from(inp.enterprises.good[e]),
            );
            let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / lay.a_va[e];
            let stock = self.trade.coverage[g] * y0;
            if inp.goods.is_traded(g) && self.markets.active[o * ng + g] && stock > 0.0 {
                self.markets.inventory[o * ng + g] += stock;
                self.ledger.create(lay.accounts.market[o], g, stock);
            }
        }
    }

    /// Sets every crossing's transit lag to `lag` months (`Kernel::set_crossing_lags`), on
    /// a world with nothing in flight. Lags only time deliveries, so steady states stay;
    /// for nesting tests and stability studies. The lags are not in the static digest:
    /// snapshots restore only through this world, which shares its kernel.
    pub fn set_crossing_lags(&mut self, lag: u8) {
        let empty = (0..self.inputs.n_goods()).all(|g| self.pipeline.in_flight(g) == 0.0);
        assert!(
            empty,
            "crossing lags change only on a world with nothing in flight"
        );
        Arc::make_mut(&mut self.target).set_crossing_lags(lag);
        if self.trade.partial_adjustment() {
            Arc::make_mut(&mut self.kernel).set_crossing_lags(lag);
        } else {
            self.kernel = Arc::clone(&self.target);
        }
    }

    /// Replaces the trade network (system T0 of the trade SPEC: the kernel follows the graph
    /// version), for example after a chokepoint closes: the inputs `Arc` gets a copy of the
    /// inputs with `network`, the kernel is rebuilt from it and the static digest follows.
    /// Called between ticks; the buyer prices of the last E3 stand until the next E3 sources
    /// over the new kernel, and goods already in flight arrive as scheduled, so the same
    /// network leaves the run unchanged. The network must keep the provinces and gateways,
    /// whose accounts are open. The price gains stay those of the calibration (ADR 0263, As
    /// built), as the coefficients and Gamma do: J needs the calibrated spending, which a run
    /// does not have. Snapshots name the network by its digest; the run keeps every network
    /// it has had, so a restore returns to the one its snapshot names. Crossing lags set by
    /// [`EconWorld::set_crossing_lags`] do not carry over to the new kernel.
    pub fn set_network(&mut self, network: Network) {
        let old = &self.inputs.network;
        assert!(
            network.province_country == old.province_country
                && network.gateway_country == old.gateway_country,
            "a new network must keep the provinces and gateways"
        );
        let digest = network_digest(&network);
        if !self.networks.iter().any(|(d, _)| *d == digest) {
            Arc::make_mut(&mut self.networks).push((digest, Arc::new(network.clone())));
        }
        let mut inputs = (*self.inputs).clone();
        inputs.network = network;
        self.configure(
            Arc::new(inputs),
            digest,
            self.params.clone(),
            self.trade.clone(),
        );
    }

    /// Replaces the applied tariffs between ticks, an ex-post policy edit: the kernel is
    /// rebuilt as in [`EconWorld::set_network`] and the digest follows.
    pub fn set_wedges(&mut self, wedges: ceteris_trade::network::Wedges) {
        let mut inputs = (*self.inputs).clone();
        inputs.wedges = wedges;
        self.configure(
            Arc::new(inputs),
            self.network_digest,
            self.params.clone(),
            self.trade.clone(),
        );
    }

    /// Replaces every country's household PIGL weights between ticks, a demand-shift edit (ADR
    /// 0422): they become the inputs' calibrated weights (`Countries::pigl`), so a later
    /// parameter edit rebuilds the layout from them, and the layout is rebuilt now.
    pub fn set_household_weights(&mut self, weights: Vec<PiglWeights>) {
        if self.demand_base.is_none() {
            self.demand_base = Some(self.inputs.countries.pigl.clone());
        }
        self.put_household_weights(Some(weights));
    }

    fn put_household_weights(&mut self, weights: Option<Vec<PiglWeights>>) {
        let mut inputs = (*self.inputs).clone();
        inputs.countries.pigl = weights;
        let inputs = Arc::new(inputs);
        let accounts = self.layout.accounts.clone();
        self.layout = Arc::new(Layout::build(&inputs, &self.params, &self.trade, accounts));
        self.configure(
            inputs,
            self.network_digest,
            self.params.clone(),
            self.trade.clone(),
        );
    }

    /// Sets the merchant stock of `good` at `province`'s market between ticks, an inventory
    /// edit (ADR 0423); the units added or removed are created or destroyed in the ledger, so
    /// the goods identity closes.
    pub fn set_stock(&mut self, province: usize, good: usize, stock: f64) {
        let cell = province * self.inputs.n_goods() + good;
        let change = stock - self.markets.inventory[cell];
        self.markets.inventory[cell] = stock;
        let account = self.layout.accounts.market[province];
        adjust_stock(&mut self.ledger, account, good, change);
    }

    /// Replaces the economic parameters between ticks, an ex-post intervention: the layout
    /// is rebuilt under them and the dynamic state stands. A structural change (see
    /// [`structural_digest`]) moves a calibrated world off its steady state, the PIGL
    /// parameters too, since the calibrated weights were inverted at the defaults.
    pub fn set_params(&mut self, params: EconParams) {
        self.configure(
            Arc::clone(&self.inputs),
            self.network_digest,
            params,
            self.trade.clone(),
        );
    }

    /// [`EconWorld::set_params`], returning the block whose limits fail under `params` instead of
    /// panicking; the world is unchanged then.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the new parameters ([`BlockError`]).
    pub fn try_set_params(&mut self, params: EconParams) -> Result<(), BlockError> {
        check_run_limits(&self.inputs, &params, &self.trade)?;
        self.set_params(params);
        Ok(())
    }

    /// Scales each gain of the price rule as the run applies it by its factor in `k` (#1193):
    /// the rule's parameter and its cap by the same factor, nothing measured again, so a gain
    /// min(p, c) runs at k min(p, c) and every gain `k` leaves at 1 is held. The radius
    /// diagnostic's term shares, ablations and tick-length check step this world; a run edits
    /// its parameters with [`EconWorld::set_trade_params`], which measures the caps again.
    pub fn scale_price_gains(&mut self, k: &GainScale) {
        // a factor of 0 zeros the gain where its cap is infinite
        let times = |x: f64, f: f64| if f == 0.0 { 0.0 } else { x * f };
        let lay = Arc::make_mut(&mut self.layout);
        for g in &mut lay.price_gain {
            *g = times(*g, k.flow);
        }
        for g in &mut lay.inventory_gain {
            *g = times(*g, k.stock);
        }
        for (i, g) in lay.anchor_gain_cap.iter_mut().enumerate() {
            let f = if self.markets.is_traded(i) {
                k.origin_traded
            } else {
                k.origin_local
            };
            *g = times(*g, f);
        }
        for g in &mut lay.good_gain_cap {
            *g = times(*g, k.good_level);
        }
        lay.nominal_gain = times(lay.nominal_gain, k.nominal);
        let t = &mut self.trade;
        t.kappa1 = times(t.kappa1, k.flow);
        t.kappa2 = times(t.kappa2, k.stock);
        if let Some(a) = &mut t.anchor {
            a.kappa_r_traded = times(a.kappa_r_traded, k.origin_traded);
            a.kappa_r_local = times(a.kappa_r_local, k.origin_local);
            a.kappa_b = times(a.kappa_b, k.good_level);
            a.kappa_m = times(a.kappa_m, k.nominal);
        }
    }

    /// Replaces the trade parameters between ticks, an ex-post intervention as
    /// [`EconWorld::set_params`]; the kernel is rebuilt under them. Panics on parameters for
    /// other goods or an invalid storage set ([`TradeParams::check_storage`]).
    pub fn set_trade_params(&mut self, trade: TradeParams) {
        assert_eq!(
            trade.goods, self.inputs.goods,
            "the trade parameters are for other goods than the inputs"
        );
        trade.check_storage().unwrap_or_else(|e| panic!("{e}"));
        self.configure(
            Arc::clone(&self.inputs),
            self.network_digest,
            self.params.clone(),
            trade,
        );
    }

    /// [`EconWorld::set_trade_params`], returning the block whose limits fail under `trade`
    /// instead of panicking; the world is unchanged then. The other panics of
    /// `set_trade_params` stand.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the new parameters ([`BlockError`]).
    pub fn try_set_trade_params(&mut self, trade: TradeParams) -> Result<(), BlockError> {
        check_run_limits(&self.inputs, &self.params, &trade)?;
        self.set_trade_params(trade);
        Ok(())
    }

    /// [`EconWorld::set_params`] and [`EconWorld::set_trade_params`] together, the limits checked
    /// at both new parameter sets at once: neither is applied where they fail.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the new parameters ([`BlockError`]).
    pub fn try_set_all_params(
        &mut self,
        params: EconParams,
        trade: TradeParams,
    ) -> Result<(), BlockError> {
        check_run_limits(&self.inputs, &params, &trade)?;
        if params != self.params {
            self.set_params(params);
        }
        if trade != self.trade {
            self.set_trade_params(trade);
        }
        Ok(())
    }

    /// Moves the world's static parts to `inputs` (its network named by `network`) under
    /// `params` and `trade`, rebuilding the kernel and the layout where they change.
    fn configure(
        &mut self,
        inputs: Arc<EconInputs>,
        network: Hash,
        params: EconParams,
        trade: TradeParams,
    ) {
        let kernel_held = network == self.network_digest
            && trade == self.trade
            && self
                .scratch
                .channels
                .is_shut(crate::channels::Channel::TradeShares);
        if !kernel_held
            && (network != self.network_digest
                || trade != self.trade
                || !Arc::ptr_eq(&inputs, &self.inputs))
        {
            let target = Arc::new(Kernel::build(
                &inputs.network,
                &inputs.weight,
                &inputs.wedges,
                &trade,
            ));
            // a tariff edit leaves the lagged crossings behind their new target; any other
            // change starts the kernel at its target
            if trade.partial_adjustment() && trade == self.trade && self.kernel.same_legs(&target) {
                Arc::make_mut(&mut self.kernel).adjust_toward(&target, |_| 0.0);
            } else {
                self.kernel = Arc::clone(&target);
            }
            self.target = target;
        }
        let mut accounts = self.layout.accounts.clone();
        if accounts.transfer.is_none() && transfers_on(&inputs, &params) {
            accounts.transfer = Some(self.ledger.open_wide());
        }
        if accounts.foreign.is_none() && inputs.has_foreign() {
            accounts.foreign = Some(self.ledger.open_wide());
        }
        if params != self.params || trade != self.trade || accounts != self.layout.accounts {
            self.layout = Arc::new(Layout::build(&inputs, &params, &trade, accounts));
        }
        self.digest = static_digest(&inputs, &params, &trade);
        self.network_digest = network;
        self.inputs = inputs;
        self.params = params;
        self.trade = trade;
    }

    /// [`EconWorld::sim`] on [`EconWorld::try_new`].
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the run's parameters ([`BlockError`]).
    pub fn try_sim(
        inputs: Arc<EconInputs>,
        params: EconParams,
        trade: TradeParams,
    ) -> Result<Sim<EconWorld>, BlockError> {
        Self::try_sim_seeded(inputs, params, trade, crate::systems::SEED)
    }

    /// [`EconWorld::try_sim`] whose systems draw from `seed`'s streams: an ensemble member's or
    /// a workbench branch's (RFC 0517).
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the run's parameters ([`BlockError`]).
    pub fn try_sim_seeded(
        inputs: Arc<EconInputs>,
        params: EconParams,
        trade: TradeParams,
        seed: Seed,
    ) -> Result<Sim<EconWorld>, BlockError> {
        Ok(Sim::new(
            EconWorld::try_new(inputs, params, trade)?,
            crate::systems::schedule(),
            seed,
        ))
    }

    /// A run of this world from the data state on the P2 schedule.
    pub fn sim(inputs: Arc<EconInputs>, params: EconParams, trade: TradeParams) -> Sim<EconWorld> {
        Sim::new(
            EconWorld::new(inputs, params, trade),
            crate::systems::schedule(),
            crate::systems::SEED,
        )
    }

    pub fn inputs(&self) -> &EconInputs {
        &self.inputs
    }

    pub fn kernel(&self) -> &Kernel {
        &self.kernel
    }

    pub fn params(&self) -> &EconParams {
        &self.params
    }

    pub fn trade(&self) -> &TradeParams {
        &self.trade
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// [`static_digest`] of this world.
    pub fn digest(&self) -> Hash {
        self.digest
    }
}

fn encode_hash(e: &mut Encoder, h: &Hash) {
    h.iter().for_each(|&b| e.u8(b));
}

fn decode_hash(d: &mut Decoder) -> Result<Hash, DecodeError> {
    let mut h = [0u8; 32];
    for b in &mut h {
        *b = d.u8()?;
    }
    Ok(h)
}

/// `params` as snapshots carry them; S09 only where the inputs have more than one vintage, S22
/// only where they have transfer shares, S23 and P153 only where they have drifts and S24 only
/// where they have binding weights, as in [`static_digest`], since without them every setting
/// runs identically.
fn encode_params(
    e: &mut Encoder,
    params: &EconParams,
    one_vintage: bool,
    transfers_on: bool,
    has_drift: bool,
    has_phi: bool,
) {
    // destructured so a new parameter cannot be left out of snapshots
    let EconParams {
        sigma_demand,
        pigl,
        sigma_fl,
        kappa_w,
        delta_w,
        eta,
        edu_eff,
        frictionless,
        rationing,
        technology,
        write_off_months,
        transfers,
        drift,
        drift_half_life,
        critical_inputs,
    } = params;
    let Pigl {
        sigma_b,
        phi,
        gamma,
        theta,
        eps,
    } = pigl;
    e.f64s(&[*sigma_demand, *sigma_fl, *kappa_w, *delta_w, *eta]);
    e.f64s(&[*sigma_b, *phi, *gamma, *eps]);
    e.f64s(theta);
    e.f64s(edu_eff);
    e.bools(&[*frictionless]);
    e.u8(*rationing as u8);
    if !one_vintage {
        e.u8(*technology as u8);
    }
    e.f64(*write_off_months);
    if transfers_on {
        e.u8(*transfers as u8);
    }
    if has_drift {
        e.bools(&[*drift]);
        e.f64(*drift_half_life);
    }
    if has_phi {
        e.bools(&[*critical_inputs]);
    }
}

fn decode_array<const N: usize>(d: &mut Decoder, what: &str) -> Result<[f64; N], DecodeError> {
    let v = d.f64s()?;
    let n = v.len();
    v.try_into()
        .map_err(|_| DecodeError(format!("{what}: {n} entries, want {N}")))
}

/// Decodes [`encode_params`]; with one vintage S09 is `technology`, without transfer shares S22
/// is `transfers`, without drifts S23 and P153 are `drift` and without binding weights S24 is
/// `critical`, the restoring world's.
fn decode_params(
    d: &mut Decoder,
    (one_vintage, technology): (bool, Technology),
    (transfers_on, transfers): (bool, Transfers),
    (has_drift, drift): (bool, (bool, f64)),
    (has_phi, critical): (bool, bool),
) -> Result<EconParams, DecodeError> {
    let [sigma_demand, sigma_fl, kappa_w, delta_w, eta] = decode_array(d, "econ parameters")?;
    let [sigma_b, phi, gamma, eps] = decode_array(d, "PIGL parameters")?;
    let theta = decode_array(d, "PIGL theta")?;
    let edu_eff = decode_array(d, "education efficiencies")?;
    let [frictionless] = decode_array_bool(d)?;
    let rationing = match d.u8()? {
        0 => Rationing::Priority,
        1 => Rationing::Proportional,
        2 => Rationing::Mixed,
        b => return Err(DecodeError(format!("rationing {b}"))),
    };
    let technology = if one_vintage {
        technology
    } else {
        match d.u8()? {
            0 => Technology::PuttyClay,
            1 => Technology::FixedLeontief,
            b => return Err(DecodeError(format!("technology {b}"))),
        }
    };
    Ok(EconParams {
        sigma_demand,
        pigl: Pigl {
            sigma_b,
            phi,
            gamma,
            theta,
            eps,
        },
        sigma_fl,
        kappa_w,
        delta_w,
        eta,
        edu_eff,
        frictionless,
        rationing,
        technology,
        write_off_months: d.f64()?,
        transfers: if transfers_on {
            match d.u8()? {
                0 => Transfers::Off,
                1 => Transfers::FixedShares,
                2 => Transfers::ObservedPath,
                b => return Err(DecodeError(format!("transfers {b}"))),
            }
        } else {
            transfers
        },
        drift: if has_drift {
            let [on] = decode_array_bool(d)?;
            on
        } else {
            drift.0
        },
        drift_half_life: if has_drift { d.f64()? } else { drift.1 },
        critical_inputs: if has_phi {
            let [on] = decode_array_bool(d)?;
            on
        } else {
            critical
        },
    })
}

fn decode_array_bool(d: &mut Decoder) -> Result<[bool; 1], DecodeError> {
    let v = d.bools()?;
    let n = v.len();
    v.try_into()
        .map_err(|_| DecodeError(format!("switch: {n} entries, want 1")))
}

fn encode_trade(e: &mut Encoder, trade: &TradeParams) {
    // destructured so a new parameter cannot be left out of snapshots
    let TradeParams {
        // the inputs' goods
        goods: _,
        theta,
        theta_class,
        theta_scale,
        coverage,
        kappa1,
        gain_share,
        kappa2,
        c_max,
        c_max_wage,
        expectation_gain,
        border_nu,
        time_cost,
        theta_r,
        bulk_sea,
        bulk_port,
        rho,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
        storage_gain,
        anchor,
        re_storage,
    } = trade;
    e.f64s(theta);
    e.count(theta_class.len());
    theta_class.iter().for_each(|&c| e.u8(c));
    e.f64s(&[
        *theta_scale,
        *kappa1,
        *gain_share,
        *kappa2,
        // RFC 0371: the wage clip in the slot of the one clip of prices and wages, the price
        // clip of every good in the storable clip's, so a world at the defaults keeps its bytes
        *c_max_wage,
        *c_max,
        *expectation_gain,
        *theta_r,
        *storage_gain,
    ]);
    for column in [
        coverage,
        border_nu,
        time_cost,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
    ] {
        e.f64s(column);
    }
    e.f64s(bulk_sea);
    e.f64s(bulk_port);
    e.f64s(rho);
    // the snapshot is restored into a world with the same setting, so off writes nothing
    if let Some(a) = anchor {
        let gains = [a.kappa_r_traded, a.kappa_r_local, a.kappa_b, a.kappa_m];
        // a fifth entry marks the E3 package, so worlds without it keep their bytes
        if a.e3 {
            e.f64s(&[gains[0], gains[1], gains[2], gains[3], 1.0]);
        } else {
            e.f64s(&gains);
        }
    }
    // likewise the storage switch (ADR 0542)
    if let Some(re) = re_storage {
        encode_re_storage(e, re);
    }
}

fn encode_re_storage(e: &mut Encoder, re: &ReStorage) {
    let ReStorage { sigma, normal_gain } = re;
    e.f64s(sigma);
    e.f64(*normal_gain);
}

/// `anchored` and `re_storage` are the restoring world's settings, which the snapshot has.
fn decode_trade(
    d: &mut Decoder,
    goods: &Goods,
    anchored: bool,
    re_storage: bool,
) -> Result<TradeParams, DecodeError> {
    let theta = d.f64s()?;
    let theta_class = (0..d.count()?).map(|_| d.u8()).collect::<Result<_, _>>()?;
    let [
        theta_scale,
        kappa1,
        gain_share,
        kappa2,
        c_max_wage,
        c_max,
        expectation_gain,
        theta_r,
        storage_gain,
    ] = decode_array(d, "trade parameters")?;
    let mut columns = Vec::with_capacity(7);
    for _ in 0..7 {
        columns.push(d.f64s()?);
    }
    let [
        coverage,
        border_nu,
        time_cost,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
    ]: [Vec<f64>; 7] = columns.try_into().expect("seven columns");
    let trade = TradeParams {
        goods: goods.clone(),
        theta,
        theta_class,
        theta_scale,
        coverage,
        kappa1,
        gain_share,
        kappa2,
        c_max,
        c_max_wage,
        expectation_gain,
        border_nu,
        time_cost,
        theta_r,
        bulk_sea: decode_array(d, "bulk sea rates")?,
        bulk_port: decode_array(d, "bulk port rates")?,
        rho: decode_array(d, "short-run adjustment rates")?,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
        storage_gain,
        anchor: if anchored {
            let (gains, e3) = match *d.f64s()?.as_slice() {
                [a, b, c, m] => ([a, b, c, m], false),
                [a, b, c, m, _] => ([a, b, c, m], true),
                _ => return Err(DecodeError("price anchor".into())),
            };
            let [kappa_r_traded, kappa_r_local, kappa_b, kappa_m] = gains;
            Some(PriceAnchor {
                kappa_r_traded,
                kappa_r_local,
                kappa_b,
                kappa_m,
                e3,
            })
        } else {
            None
        },
        re_storage: if re_storage {
            Some(ReStorage {
                sigma: d.f64s()?,
                normal_gain: d.f64()?,
            })
        } else {
            None
        },
    };
    trade.check_goods().map_err(DecodeError)?;
    if let Some(class) = trade.rho.iter().position(|&r| !(r > 0.0 && r <= 1.0)) {
        return Err(DecodeError(format!(
            "invalid short-run adjustment rate for class {class}"
        )));
    }
    if let Some(g) = trade.theta_class[..goods.traded]
        .iter()
        .position(|&class| usize::from(class) >= trade.rho.len())
    {
        return Err(DecodeError(format!(
            "invalid trade elasticity class for good {g}"
        )));
    }
    Ok(trade)
}

// Share the tick's exact arithmetic with snapshot validation. The state is
// `ln p~^-(theta + 1)`, the origin's quantity weight per unit (ADR 0633), blended in levels.
fn next_smoothed_price<T: Real>(p: T, theta: f64, rho: f64, held: Option<T>) -> T {
    let now = T::cst(-(theta + 1.0)) * p.ln();
    let Some(held) = held else {
        return now;
    };
    if rho >= 1.0 {
        return now;
    }
    let (a, b) = (
        T::cst(libm::log(1.0 - rho)) + held,
        T::cst(libm::log(rho)) + now,
    );
    let top = a.max(b);
    let blended = top + ((a - top).exp() + (b - top).exp()).ln();
    if (blended.value() - now.value()).abs() < 1e-12 {
        now
    } else {
        blended
    }
}

// The price whose `-theta` power is the held quantity weight times the posted price, so the
// spending weight follows the price at once (ADR 0633).
fn sourcing_weight_price<T: Real>(p: T, theta: f64, smooth: T) -> T {
    if smooth.value() == -(theta + 1.0) * libm::log(p.value()) {
        p
    } else {
        (-(smooth + p.ln()) / T::cst(theta)).exp()
    }
}

fn validate_sourcing_state(
    markets: &Markets,
    trade: &TradeParams,
    smooth: &[f64],
) -> Result<(), DecodeError> {
    let ng = trade.goods.n();
    let partial = trade.partial_adjustment();
    if !partial || !smooth.is_empty() {
        let len = if partial { markets.price.len() } else { 0 };
        expect_len("smoothed prices", smooth.len(), len)?;
    }
    if smooth.iter().any(|p| !p.is_finite()) {
        return Err(DecodeError("nonfinite smoothed price".into()));
    }
    for (cell, (&price, &active)) in markets.price.iter().zip(&markets.active).enumerate() {
        let g = cell % ng;
        if !active || !trade.goods.is_traded(g) {
            continue;
        }
        if !(price.is_finite() && price > 0.0) {
            return Err(DecodeError(format!(
                "invalid active traded market price at cell {cell}"
            )));
        }
        if partial {
            let theta = trade.theta[g] * trade.theta_scale;
            if !(theta.is_finite() && theta > 0.0) {
                return Err(DecodeError(format!(
                    "invalid trade elasticity for good {g}"
                )));
            }
            let next =
                next_smoothed_price(price, theta, trade.rho_of(g), smooth.get(cell).copied());
            let weight = sourcing_weight_price(price, theta, next);
            if !(next.is_finite() && weight.is_finite() && weight > 0.0) {
                return Err(DecodeError(format!(
                    "invalid smoothed price at cell {cell}"
                )));
            }
        }
    }
    Ok(())
}

impl<T: Real + Send + Sync> EconWorld<T> {
    /// Begins E3's price refresh on the thread pool, from the posted prices and active markets,
    /// which nothing changes between T1 and E3 (T4 reprices), so it overlaps T1 to E2;
    /// [`EconWorld::refresh_price_index`] then takes its result, the same as computing it
    /// there. It writes a new index and lead: E1 still reads last tick's index.
    pub fn start_refresh(&mut self)
    where
        T: 'static,
    {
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
        let target = Arc::clone(&self.target);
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
                    &target,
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

    /// Blends the posted prices into the smoothed origin quantity weights (P53, ADR 0633) and
    /// refreshes the prices the origin shares read. A class at rho 1, an inactive market and a price within 1e-12
    /// of its smoothed value read the posted price.
    fn advance_smoothing(&mut self) {
        let (ng, nt) = (self.inputs.n_goods(), self.inputs.goods.traded);
        let cells = self.markets.price.len();
        let fresh = self.smooth.len() != cells;
        if fresh {
            self.smooth = vec![T::cst(0.0); cells];
        }
        for cell in 0..cells {
            let g = cell % ng;
            let p = self.markets.price[cell];
            if g >= nt || p.value() <= 0.0 || !self.markets.active[cell] {
                continue;
            }
            let (theta, rho) = (self.kernel.theta(g), self.trade.rho_of(g));
            let held = (!fresh).then_some(self.smooth[cell]);
            self.smooth[cell] = next_smoothed_price(p, theta, rho, held);
        }
        self.refresh_weight_prices();
    }

    /// `p~` of every cell from [`EconWorld::smooth`]; the posted price where it equals the
    /// current one in logs, for local goods and for inactive markets.
    pub(crate) fn refresh_weight_prices(&mut self) {
        let (ng, nt) = (self.inputs.n_goods(), self.inputs.goods.traded);
        self.weight_price.clear();
        self.weight_price.extend((0..self.smooth.len()).map(|cell| {
            let g = cell % ng;
            let p = self.markets.price[cell];
            if g >= nt || p.value() <= 0.0 || !self.markets.active[cell] {
                return p;
            }
            sourcing_weight_price(p, self.kernel.theta(g), self.smooth[cell])
        }));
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

    /// Recomputes [`EconWorld::price_index`] and `Scratch::lead` at the current prices. For a
    /// traded good, every destination spends one unit, sourced over the origin weights
    /// (`ceteris_trade::source`) and dispatched in full: q_d = Gamma_d P_d (ADR 0200), and the
    /// lead is the mean arrival slot of the units arriving.
    pub fn refresh_price_index(&mut self) {
        let _span = timing::span("e3.price_refresh", timing::NONE);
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
            &self.target,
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

    /// The world price index I over buyer prices ([`EconWorld::price_index`]) with the base
    /// consumption weights of [`price_index_weights`]. Cells whose buyer price is infinite (no
    /// reachable origin) are left out.
    pub fn world_price_index(&self) -> T {
        let (mut num, mut den) = (T::cst(0.0), 0.0);
        let ng = self.inputs.n_goods();
        for (c, (&a, &p)) in self
            .layout
            .index_weights
            .iter()
            .zip(&self.price_index)
            .enumerate()
        {
            if p.is_finite() {
                // buyer prices are local; the world index is in the numeraire (RFC 0366, D5)
                let e = self.currencies.as_ref().map_or(1.0, |cur| {
                    cur.e[cur.of_country[self.inputs.country_of(c / ng)] as usize]
                });
                num += T::cst(a) * p * T::cst(e);
                den += a;
            }
        }
        num / T::cst(den)
    }

    /// Per currency area, the 12.2 index over its countries' cells (RFC 0398, ADR 0484): buyer
    /// prices in the area's own currency with the base consumption weights of
    /// [`price_index_weights`], cells whose buyer price is infinite left out; NaN for an area
    /// with no such cell, which has no observation this tick.
    pub fn area_price_index(&self) -> Vec<f64> {
        let cur = self.currencies.as_ref().expect("areas need currencies");
        let ng = self.inputs.n_goods();
        let n = cur.e.len();
        let (mut num, mut den) = (vec![0.0; n], vec![0.0; n]);
        for (c, (&a, &p)) in self
            .layout
            .index_weights
            .iter()
            .zip(&self.price_index)
            .enumerate()
        {
            if p.is_finite() {
                let k = cur.of_country[self.inputs.country_of(c / ng)] as usize;
                num[k] += a * p.value();
                den[k] += a;
            }
        }
        num.iter().zip(&den).map(|(n, d)| n / d).collect()
    }

    /// Per currency area, the area whose expected inflation it takes (ADR 0485): its own when
    /// its bank floats, the anchor's when its bank pegs to or follows a country of another area,
    /// followed through chains of pegs. A peg on its own area or a cycle of pegs has no anchor in
    /// the model and floats.
    fn area_anchors(&self) -> Vec<usize> {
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

    /// The adaptive expectation of ADR 0019, after T4: pi^e <- pi^e + g (ln(I_t / I_{t-1}) -
    /// pi^e), I_t the world price index at this tick's buyer prices (refreshed at E3, so the
    /// inflation observed is that of the last repricing). With the currencies layer on, each
    /// area updates its own on its own index ([`EconWorld::area_price_index`]): a floating area
    /// at the gain g (P45), a pegged or following area to its anchor's pi^e after the anchor's
    /// update (RFC 0398, ADRs 0484, 0485). Every area's I is kept, so a regime change keeps
    /// pi^e and switches only the rule.
    pub fn update_expectation(&mut self) {
        let level = self.world_price_index();
        let inflation = (level / self.price_level).ln();
        self.expected_inflation +=
            T::cst(self.trade.expectation_gain) * (inflation - self.expected_inflation);
        self.price_level = level;
        if self.currencies.is_none() {
            return;
        }
        let (index, anchor, g) = (
            self.area_price_index(),
            self.area_anchors(),
            self.trade.expectation_gain,
        );
        let cur = self.currencies.as_mut().expect("checked");
        let pi = &mut cur.expected_inflation;
        // an area with no observation keeps its pi^e and its last index (#1300 review); a
        // retired currency has no area (ADR 0674)
        for a in (0..index.len()).filter(|&a| anchor[a] == a && !cur.retired[a]) {
            if index[a].is_finite() {
                let inflation = libm::log(index[a] / cur.price_level[a]);
                pi[a] += g * (inflation - pi[a]);
            }
        }
        let floats = pi.clone();
        for (a, (p, &r)) in pi.iter_mut().zip(&anchor).enumerate() {
            if !cur.retired[a] {
                *p = floats[r];
            }
        }
        keep_observed(&mut cur.price_level, &index);
    }

    /// Sets the last index of every expectation to the index at the current prices: the
    /// world's and, with the currencies layer on, each observed area's.
    pub fn rebase_price_level(&mut self) {
        self.price_level = self.world_price_index();
        let index = self.currencies.as_ref().map(|_| self.area_price_index());
        if let (Some(cur), Some(index)) = (self.currencies.as_mut(), index) {
            keep_observed(&mut cur.price_level, &index);
        }
    }
}

/// Each area's last index set to `index` where the area was observed (a finite index).
fn keep_observed(level: &mut [f64], index: &[f64]) {
    for (l, &i) in level.iter_mut().zip(index) {
        if i.is_finite() {
            *l = i;
        }
    }
}

impl EconWorld<f64> {
    /// This world as the start of a gradient run in `U` (ADR 0475): every float of its state
    /// a constant, both tangent shadows empty (ADR 0473, ADR 0479). The mechanisms whose state
    /// stays `f64` must be off; a world with one on panics, naming them.
    pub fn lift<U: Real>(&self) -> EconWorld<U> {
        let on: Vec<&str> = [
            ("demography", self.pop.is_some()),
            ("migration", self.migration.is_some()),
            ("settlement", self.settlement.is_some()),
            ("wage grid", self.wage_grid.is_some()),
            ("monetary policy", self.monetary.is_some()),
            ("fiscal policy", self.fiscal.is_some()),
            ("energy policy", self.energy.is_some()),
            ("state cells", self.state_cells.is_some()),
            ("capital", self.capital.is_some()),
            ("currencies", self.currencies.is_some()),
            ("consumption", self.consumption.is_some()),
            ("disease", self.disease.is_some()),
            ("price anchor", self.trade.anchor.is_some()),
            ("partial adjustment", self.trade.partial_adjustment()),
        ]
        .into_iter()
        .filter_map(|(name, on)| on.then_some(name))
        .collect();
        assert!(
            on.is_empty(),
            "a gradient run has no tangents through: {on:?}"
        );
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect();
        let n_accounts = self.ledger.n_accounts();
        EconWorld {
            inputs: Arc::clone(&self.inputs),
            kernel: Arc::clone(&self.kernel),
            target: Arc::clone(&self.target),
            smooth: c(&self.smooth),
            weight_price: c(&self.weight_price),
            params: self.params.clone(),
            trade: self.trade.clone(),
            layout: Arc::clone(&self.layout),
            digest: self.digest,
            base_digest: self.base_digest,
            network_digest: self.network_digest,
            networks: Arc::clone(&self.networks),
            ledger: self.ledger.clone(),
            balance_t: Some(BalanceTangents::new(n_accounts)),
            goods_t: Some(GoodsTangents::new(n_accounts, self.inputs.n_goods())),
            seeds: Seeds::default(),
            markets: self.markets.lift(),
            pipeline: self.pipeline.lift(),
            price_index: c(&self.price_index),
            wage: c(&self.wage),
            wage_clip_ticks: self.wage_clip_ticks.clone(),
            expected_inflation: U::cst(self.expected_inflation),
            price_level: U::cst(self.price_level),
            anchor_base: self.anchor_base,
            employment: c(&self.employment),
            employed: c(&self.employed),
            income: c(&self.income),
            output: c(&self.output),
            sales: c(&self.sales),
            profit: c(&self.profit),
            consigned: c(&self.consigned),
            anchor_chain: None,
            pop: None,
            migration: None,
            settlement: None,
            wage_grid: None,
            monetary: None,
            fiscal: None,
            energy: None,
            state_cells: None,
            capital: None,
            currencies: None,
            consumption: None,
            disease: None,
            demand_base: self.demand_base.clone(),
            events: self.events.clone(),
            pop_drift: self.pop_drift,
            scratch: self.scratch.lift(),
        }
    }
}

impl Encode for EconWorld {
    /// The inputs' digest without the network, the network's digest, the applied tariffs
    /// (edits change them mid-run) and both parameter sets, then the dynamic state.
    fn encode(&self, e: &mut Encoder) {
        encode_hash(e, &self.base_digest);
        encode_hash(e, &self.network_digest);
        let tariff: Vec<u32> = self
            .inputs
            .wedges
            .tariff
            .iter()
            .chain(&self.inputs.wedges.ntb)
            .map(|t| t.to_bits())
            .collect();
        e.u32s(&tariff);
        encode_params(
            e,
            &self.params,
            self.inputs.one_vintage(),
            self.inputs.has_transfers(),
            self.inputs.has_drift(),
            self.inputs.has_phi(),
        );
        encode_trade(e, &self.trade);
        self.ledger.encode(e);
        self.markets.encode(e);
        // Q_bar, written only under the storage switch (ADR 0538)
        if let Some(re) = &self.markets.re {
            e.f64s(&re.normal);
        }
        self.pipeline.encode(e);
        for column in [
            &self.wage,
            &self.employment,
            &self.employed,
            &self.income,
            &self.output,
            &self.sales,
            &self.profit,
            &self.price_index,
        ] {
            e.f64s(column);
        }
        e.f64s(&[self.expected_inflation, self.price_level]);
        if self.trade.anchor.is_some() {
            match self.anchor_base {
                Some((i0, m0)) => e.f64s(&[i0, m0]),
                None => e.f64s(&[]),
            }
        }
        if self.trade.anchor.is_some_and(|a| a.e3) {
            e.f64s(&self.consigned);
            match &self.anchor_chain {
                Some(c) => {
                    e.f64s(&c.price);
                    e.bools(&c.bought);
                    e.f64s(&[c.level]);
                }
                None => {
                    e.f64s(&[]);
                    e.bools(&[]);
                    e.f64s(&[]);
                }
            }
        }
        e.u32s(&self.wage_clip_ticks);
        // the lagged crossings are state; under instant adjustment there are none
        if self.trade.partial_adjustment() {
            e.f64s(&self.kernel.crossing_k());
        } else {
            e.f64s(&[]);
        }
        e.f64s(&self.smooth);
        if let Some((demography, cohorts)) = &self.pop {
            demography.encode(cohorts, e);
            if let Some((dis, cov)) = &self.disease {
                dis.encode(cov, e);
            }
            if let Some(m) = &self.migration {
                m.encode(e);
                if let Some(s) = &self.settlement {
                    s.encode(e);
                }
            }
        }
        if let Some(g) = &self.wage_grid {
            g.encode(e);
        }
        if let Some(m) = &self.monetary {
            m.encode(e);
        }
        if let Some(g) = &self.fiscal {
            g.encode(e);
        }
        if let Some(p) = &self.energy {
            p.encode(e);
        }
        if let Some(c) = &self.state_cells {
            c.encode(e);
        }
        if let Some(c) = &self.capital {
            c.encode(e);
        }
        if let Some(c) = &self.currencies {
            c.encode(e);
        }
        if let Some(c) = &self.consumption {
            c.encode(e);
        }
        if self.demand_base.is_some() {
            e.u32(DEMAND_TAG);
            for w in &self.layout.pigl {
                e.f64s(&w.within);
            }
        }
        // last, and only with a logging section on or an event logged, so the bytes of a run
        // with every logging section off are those it had before the log (RFC 0509)
        if self.logging() || !self.events.events().is_empty() {
            crate::events::encode(&self.events, e);
        }
    }
}

/// Tag of the household-weights section a snapshot carries after a demand-shift edit (ADR 0422).
const DEMAND_TAG: u32 = 0x3A6E_6F06;

fn demand_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(DEMAND_TAG as usize)
}

fn monetary_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::monetary::SNAPSHOT_TAG as usize)
}

/// Whether one of the tagged sections that close the snapshot comes next.
fn tagged_next(d: &Decoder) -> bool {
    wage_grid_next(d)
        || monetary_next(d)
        || fiscal_next(d)
        || energy_next(d)
        || state_cells_next(d)
        || capital_next(d)
        || currencies_next(d)
        || consumption_next(d)
        || demand_next(d)
        || crate::events::next(d)
}

fn consumption_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::consumption::SNAPSHOT_TAG as usize)
}

fn currencies_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::currency::SNAPSHOT_TAG as usize)
}

fn fiscal_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::fiscal::SNAPSHOT_TAG as usize)
}

fn energy_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::energy_policy::SNAPSHOT_TAG as usize)
}

fn state_cells_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::state_cells::SNAPSHOT_TAG as usize)
}

fn capital_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::investment::SNAPSHOT_TAG as usize)
}

fn wage_grid_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::wagegrid::SNAPSHOT_TAG as usize)
}

fn expect_len(what: &str, got: usize, want: usize) -> Result<(), DecodeError> {
    if got == want {
        Ok(())
    } else {
        Err(DecodeError(format!(
            "{what}: {got} entries, world has {want}"
        )))
    }
}

impl State for EconWorld {
    fn begin_tick(&mut self) {
        self.ledger.track(&[WAGE, DIVIDEND, REBATE]);
        self.ledger.begin_tick();
        self.clear_income();
        self.scratch.flows.advance();
    }

    /// Invariants that hold on any world, in order: ledger (money, goods sign, goods
    /// identity), money per currency with the currency layer on (RFC 0366, exact), population, labour bounds, price bounds (every price and wage), inventory
    /// (S >= 0, and held by the market account to 1e-9 of the turnover S + Q + D), transit
    /// (pipeline and transit accounts agree to 1e-9, plus 1e-12 of the good's market turnover),
    /// selection (what T2b created less what it destroyed is its selection term less its melt,
    /// 1e-9 of its shipped and delivered units plus the transit rounding; ADR 0200), gateway
    /// clearing (money exact, goods 1e-9), and over this tick's evidence in
    /// [`Scratch`]: Leontief (inputs used = coef_k Y, 1e-12 relative to the larger of
    /// coef_k Y and what was available: the stock, and this tick's draws of a local good; a
    /// local good also [`CHAIN_STOP_TOLERANCE`] of the same and [`MARKET_DRAIN_TOLERANCE`] of
    /// its province's draws),
    /// dispatch mass (units dispatched = origin sales, 1e-12 of the larger plus the rounding below
    /// the normal range the kernel carries, [`dispatch_tolerance`])
    /// and income (wages, dividends and rebates credited to each pop in the journal equal
    /// its recorded income, exact in minor units); the world transfer account at zero
    /// (ADR 0100, exact); and with the fiscal system on, each government account and its bonds
    /// at minus the debt and the balance sheet's rows closed (#630, exact).
    fn end_tick(&self, tick: u32) -> Result<(), Violation> {
        let (ng, nt) = (self.inputs.n_goods(), self.inputs.goods.traded);
        let span = timing::span("end.ledger", timing::NONE);
        self.ledger.check(tick)?;
        if let Some(c) = &self.currencies
            && let Some((k, sum)) = c
                .balances(&self.ledger)
                .into_iter()
                .enumerate()
                .find(|&(_, sum)| sum != 0)
        {
            let detail = format!("currency {k}: balances sum to {sum}");
            return Err(Violation::new(tick, "currency money", detail));
        }
        drop(span);
        let span = timing::span("end.columns", timing::NONE);
        let (inp, lay) = (&*self.inputs, &*self.layout);
        let fail = |invariant, detail| Err(Violation::new(tick, invariant, detail));

        if let Some((p, excess)) = self.pop_drift {
            let detail = format!(
                "province {p}: {excess} persons beyond births less deaths and net migration"
            );
            return fail("cohort conservation", detail);
        }

        // pops and enterprises are fixed tables; their populations live in the immutable
        // inputs, so only the dynamic columns can drift
        let pops = [self.employed.len(), self.income.len()];
        let ents = [
            self.employment.len(),
            self.output.len(),
            self.sales.len(),
            self.profit.len(),
        ];
        if pops.iter().any(|&n| n != inp.n_pops()) || ents.iter().any(|&n| n != inp.n_enterprises())
        {
            return fail(
                "population",
                format!("pop columns {pops:?}, enterprise columns {ents:?}"),
            );
        }

        for k in 0..inp.n_pops() {
            let (e, lf) = (self.employed[k], inp.pops.labour_force[k]);
            if !(e >= 0.0 && e <= lf * (1.0 + LABOUR_TOLERANCE)) {
                return fail(
                    "labour",
                    format!("pop {k} employs {e} of labour force {lf}"),
                );
            }
        }
        for i in 0..inp.n_provinces() {
            let l = &self.employment[lay.enterprises(i)];
            if let Some(x) = l.iter().find(|x| !(x.is_finite() && **x >= 0.0)) {
                return fail("labour", format!("province {i}: enterprise employment {x}"));
            }
            let (total, supply) = (fixed_sum(l), lay.labour_supply[i]);
            if total > supply * (1.0 + LABOUR_TOLERANCE) {
                return fail(
                    "labour",
                    format!("province {i}: employment {total} of supply {supply}"),
                );
            }
        }

        drop(span);
        let span = timing::span("end.bounds", timing::NONE);
        let bad = |x: &f64| !(x.is_finite() && *x > 0.0);
        if let Some(cell) = self.markets.price.iter().position(bad) {
            let detail = format!("cell {cell} price {}", self.markets.price[cell]);
            return fail("price bounds", detail);
        }
        if let Some(i) = self.wage.iter().position(bad) {
            return fail(
                "price bounds",
                format!("province {i} wage {}", self.wage[i]),
            );
        }

        drop(span);
        let span = timing::span("end.inventory", timing::NONE);
        for (i, &account) in lay.accounts.market.iter().enumerate() {
            for g in 0..ng {
                let cell = i * ng + g;
                let s = self.markets.inventory[cell];
                let held = self.ledger.goods(account, g);
                // both sides are sums of the order of the turnover, so their rounding is too
                let turnover = s + self.markets.supply[cell] + self.markets.demand[cell];
                if s.is_nan()
                    || s < 0.0
                    || (held - s).abs() > GOODS_TOLERANCE * turnover.max(held).max(1.0)
                {
                    let detail = format!("province {i} good {g}: stock {s}, market holds {held}");
                    return fail("inventory", detail);
                }
            }
        }
        drop(span);
        let span = timing::span("end.transit", timing::NONE);
        let in_flight = self.pipeline.in_flight_cached();
        for (g, &account) in lay.accounts.transit.iter().enumerate() {
            let (flight, held) = (in_flight[g], self.ledger.goods(account, g));
            // the account is filled with differences of market holdings, so it carries their
            // rounding, a few ulps of each market's turnover: shipments far below a market's
            // stock can vanish from it
            let turnover: f64 = (0..lay.accounts.market.len())
                .map(|i| i * ng + g)
                .map(|c| {
                    self.markets.inventory[c] + self.markets.supply[c] + self.markets.demand[c]
                })
                .sum();
            let rounding = TRANSIT_ROUNDING * turnover;
            if (held - flight).abs() > GOODS_TOLERANCE * flight.max(held).max(1.0) + rounding {
                return fail(
                    "transit",
                    format!("good {g}: pipeline {flight}, account {held}"),
                );
            }
            // ADR 0200: what T2b created less what it destroyed is its selection less its melt
            let sc = &self.scratch;
            let (made, due) = (sc.dispatch_made[g], sc.dispatch_due[g]);
            let gap = (made - due).abs();
            if gap.is_nan() || gap > GOODS_TOLERANCE * sc.dispatch_scale[g].max(1.0) + rounding {
                return fail(
                    "selection",
                    format!("good {g}: dispatch made {made}, selection less melt {due}"),
                );
            }
        }
        drop(span);
        let span = timing::span("end.gateway", timing::NONE);
        if let Some(a) = lay
            .accounts
            .gateway
            .iter()
            .find(|&&a| self.ledger.money_wide(a) != 0)
        {
            let detail = format!("gateway account {a:?} holds {}", self.ledger.money_wide(*a));
            return fail("gateway clearing", detail);
        }
        for &a in &lay.accounts.gateway {
            if let Some(g) = (0..ng).find(|&g| self.ledger.goods(a, g).abs() > GOODS_TOLERANCE) {
                let detail = format!(
                    "gateway account {a:?} holds {} of good {g}",
                    self.ledger.goods(a, g)
                );
                return fail("gateway clearing", detail);
            }
        }
        if let Some(a) = lay.accounts.transfer
            && self.ledger.money_wide(a) != 0
        {
            let detail = format!("world transfer account holds {}", self.ledger.money_wide(a));
            return fail("transfers", detail);
        }
        if let Some(a) = lay.accounts.foreign
            && self.ledger.money_wide(a) != 0
        {
            let detail = format!("world dividend account holds {}", self.ledger.money_wide(a));
            return fail("foreign dividends", detail);
        }
        // the debt is minus the government account (RFC 0454): only fiscal flows move it
        let mut government = vec![false; self.ledger.n_accounts()];
        for a in &lay.accounts.government {
            government[a.0 as usize] = true;
        }
        let fiscal = [TAX, GOV_TRANSFER, GOV_INTEREST, ONE_OFF, DIVIDEND, MINT];
        let touches = |a: AccountId| government[a.0 as usize];
        if let Some(x) = self
            .ledger
            .journal()
            .iter()
            .find(|x| (touches(x.from) || touches(x.to)) && !fiscal.contains(&x.flow))
        {
            let detail = format!(
                "flow {} moves a government account by {}",
                x.flow.0, x.amount
            );
            return fail("budget", detail);
        }

        drop(span);
        let span = timing::span("end.leontief", timing::NONE);
        let sc = &self.scratch;
        // the first failing enterprise in index order, as the serial scan reports it
        let leontief = (0..inp.n_enterprises())
            .into_par_iter()
            .find_map_first(|e| {
                let province = inp.enterprises.province[e] as usize;
                for k in 0..ng {
                    let traded = k < nt;
                    let (used, before) = (sc.input_used[e * ng + k], sc.input_before[e * ng + k]);
                    // under S24 an input with phi < 1 may run out: used = min(coef_k Y, M_k),
                    // traded (ADR 0578) or local (ADR 0579, #1024)
                    let want = lay.coef[e][k] * sc.produced[e];
                    let want = if self.params.critical_inputs {
                        want.min(before)
                    } else {
                        want
                    };
                    let gap = (used - want).abs();
                    let tolerance = if traded {
                        LEONTIEF_TOLERANCE * want.max(before)
                    } else {
                        (LEONTIEF_TOLERANCE + CHAIN_STOP_TOLERANCE) * want.max(before)
                            + market_drain_tolerance(ng) * sc.drawn[province * ng + k]
                    };
                    if gap.is_nan() || gap > tolerance {
                        return Some(format!(
                            "enterprise {e} used {used} of good {k}, a Y = {want}"
                        ));
                    }
                }
                None
            });
        if let Some(detail) = leontief {
            return fail("leontief", detail);
        }

        drop(span);
        let span = timing::span("end.dispatch", timing::NONE);
        let traded: Vec<usize> = (0..nt).collect();
        let m = &self.markets;
        for (cell, (&sent, &sold)) in sc.dispatched.iter().zip(&m.sales).enumerate() {
            let (o, g) = (cell / ng, cell % ng);
            let Ok(t) = traded.binary_search(&g) else {
                continue;
            };
            // products below the normal range round absolutely: what the kernel carries for
            // them, and a subnormal fill's own rounding of avail / D
            let r = &sc.sourced[t];
            let f = sc.fill[cell];
            let below = |x: f64| {
                if x < f64::MIN_POSITIVE {
                    f64::from_bits(1)
                } else {
                    0.0
                }
            };
            // nothing was dispatched before a world's first T2b, so nothing was rounded
            let rounding = r.shipped_rounding.get(o).copied().unwrap_or(0.0)
                + f[0] * r.orders_rounding[o][0]
                + f[1] * r.orders_rounding[o][1]
                + below(f[0]) * m.demand_int[cell]
                + below(f[1]) * m.demand_hh[cell];
            let gap = (sent - sold).abs();
            if gap.is_nan() || gap > dispatch_tolerance(sent, sold, rounding) {
                let detail = format!("cell {cell}: dispatched {sent} of sales {sold}");
                return fail("dispatch mass", detail);
            }
        }

        // pops hold the first account IDs; the ledger tallies the income flows per account
        // as it posts them, the sum the journal gives, in i128 on every account (#1446)
        drop(span);
        let _span = timing::span("end.income", timing::NONE);
        let credited = |k: usize| self.ledger.tally(AccountId(k as u32));
        if let Some(k) = (0..inp.n_pops()).find(|&k| credited(k) != i128::from(sc.income_paid[k])) {
            let detail = format!(
                "pop {k}: journal credits {}, income paid {}",
                credited(k),
                sc.income_paid[k]
            );
            return fail("income", detail);
        }
        Ok(())
    }

    /// Restores a snapshot of a world built from the same inputs. The snapshot opens with the
    /// inputs' digest without the network, which must be this live world's (else a
    /// `DecodeError`), the digest of its network, which must be one this run has had, and
    /// its parameters. The restored world shares this world's inputs, kernel and layout where
    /// the network and parameters are this world's, and rebuilds them where not; only the
    /// dynamic state is decoded.
    fn restore(&self, d: &mut Decoder) -> Result<Self, DecodeError> {
        let ng = self.inputs.n_goods();
        if decode_hash(d)? != self.base_digest {
            return Err(DecodeError("snapshot belongs to other inputs".into()));
        }
        let network = decode_hash(d)?;
        let mut tariff: Vec<f32> = d.u32s()?.into_iter().map(f32::from_bits).collect();
        let n_tariff = self.inputs.wedges.tariff.len();
        if tariff.len() != n_tariff {
            expect_len("ntb", tariff.len(), 2 * n_tariff)?;
        }
        let ntb = tariff.split_off(n_tariff);
        let params = decode_params(
            d,
            (self.inputs.one_vintage(), self.params.technology),
            (self.inputs.has_transfers(), self.params.transfers),
            (
                self.inputs.has_drift(),
                (self.params.drift, self.params.drift_half_life),
            ),
            (self.inputs.has_phi(), self.params.critical_inputs),
        )?;
        let trade = decode_trade(
            d,
            &self.inputs.goods,
            self.trade.anchor.is_some(),
            self.trade.re_storage.is_some(),
        )?;
        let ledger = Ledger::decode_with_goods(d, ng)?;
        let mut markets = Markets::decode(d, &self.inputs.goods)?;
        // the policies are the restoring world's, built from the same parameters (ADR 0539)
        if let Some(re) = &self.markets.re {
            let normal = d.f64s()?;
            expect_len("normal supplies", normal.len(), re.cells.len())?;
            markets.re = Some(ReMarkets {
                normal,
                cells: re.cells.clone(),
            });
        }
        let pipeline = Pipeline::decode(d, ng)?;
        let mut columns = Vec::with_capacity(8);
        for _ in 0..8 {
            columns.push(d.f64s()?);
        }
        let [
            wage,
            employment,
            employed,
            income,
            output,
            sales,
            profit,
            price_index,
        ]: [Vec<f64>; 8] = columns.try_into().expect("eight columns");
        let expectation = d.f64s()?;
        let anchor_base = if trade.anchor.is_some() {
            match d.f64s()?.as_slice() {
                [] => None,
                &[i0, m0] => Some((i0, m0)),
                _ => return Err(DecodeError("anchor base".into())),
            }
        } else {
            None
        };
        let (consigned, anchor_chain) = if trade.anchor.is_some_and(|a| a.e3) {
            let consigned = d.f64s()?;
            let (price, bought, level) = (d.f64s()?, d.bools()?, d.f64s()?);
            let chain = match level.as_slice() {
                [] => None,
                &[level] => Some(AnchorChain {
                    price,
                    bought,
                    level,
                }),
                _ => return Err(DecodeError("anchor chain".into())),
            };
            (consigned, chain)
        } else {
            (vec![0.0; sales.len()], None)
        };
        let wage_clip_ticks = d.u32s()?;
        let lagged = d.f64s()?;
        let smooth_state = d.f64s()?;
        let pop = if d.at_end() || tagged_next(d) {
            None
        } else {
            Some(Demography::decode(d)?)
        };
        let disease = if pop.is_some()
            && !d.at_end()
            && d.peek_count()? == crate::disease::SNAPSHOT_TAG as usize
        {
            Some(Disease::decode(d)?)
        } else {
            None
        };
        let migration = if pop.is_some() && !d.at_end() && !tagged_next(d) {
            Some(Migration::decode(d)?)
        } else {
            None
        };
        let settlement = if migration.is_some() && !d.at_end() && !tagged_next(d) {
            Some(Settlement::decode(d)?)
        } else {
            None
        };
        let wage_grid = if wage_grid_next(d) {
            Some(WageGrid::decode(d)?)
        } else {
            None
        };
        let monetary = if monetary_next(d) {
            Some(crate::monetary::Policy::decode(d)?)
        } else {
            None
        };
        let fiscal = if !fiscal_next(d) {
            None
        } else {
            let g = crate::fiscal::Government::decode(d)?;
            expect_len(
                "fiscal countries",
                g.fiscal.len(),
                self.inputs.n_countries(),
            )?;
            Some(g)
        };
        let energy = if energy_next(d) {
            let p = crate::energy_policy::EnergyPolicy::decode(d)?;
            expect_len(
                "energy countries",
                p.countries.len(),
                self.inputs.n_countries(),
            )?;
            Some(p)
        } else {
            None
        };
        let state_cells = if state_cells_next(d) {
            let c = crate::state_cells::StateCells::decode(d)?;
            expect_len("state cells", c.share.len(), self.inputs.n_enterprises())?;
            Some(c)
        } else {
            None
        };
        let capital = if capital_next(d) {
            let c = crate::investment::Capital::decode(d)?;
            expect_len(
                "capital",
                c.pipelines.len() / c.classes,
                self.inputs.n_enterprises(),
            )?;
            Some(c)
        } else {
            None
        };

        let currencies = if currencies_next(d) {
            let c = crate::currency::Currencies::decode(d)?;
            expect_len(
                "currency countries",
                c.of_country.len(),
                self.inputs.n_countries(),
            )?;
            Some(c)
        } else {
            None
        };
        let consumption = if consumption_next(d) {
            let c = crate::consumption::Consumption::decode(d)?;
            expect_len("consumption pops", c.after.len(), self.inputs.n_pops())?;
            Some(c)
        } else {
            None
        };
        let within = if demand_next(d) {
            d.u32()?;
            let within = (0..self.inputs.n_countries())
                .map(|_| d.f64s())
                .collect::<Result<Vec<_>, _>>()?;
            for w in &within {
                expect_len("household weights", w.len(), ng)?;
            }
            Some(within)
        } else {
            None
        };
        let events = if crate::events::next(d) {
            Some(crate::events::decode(d)?)
        } else {
            None
        };
        let has_log = events.is_some();

        let inp = &*self.inputs;
        let (nc, np) = (inp.n_countries(), inp.n_provinces());
        let (n_pops, n_ent) = (inp.n_pops(), inp.n_enterprises());
        expect_len(
            "ledger accounts",
            ledger.n_accounts(),
            self.ledger.n_accounts(),
        )?;
        if let Some(c) = &currencies {
            for (k, &fin) in c.financier.iter().enumerate() {
                if fin.0 as usize >= ledger.n_accounts() {
                    return Err(DecodeError(format!(
                        "currency {k}: financier account {} beyond the ledger",
                        fin.0
                    )));
                }
                // a peg's defence moves the financier's balance to the mint in i64 steps
                if !crate::fx::absorbable(ledger.money_wide(fin)) {
                    return Err(DecodeError(format!(
                        "currency {k}: financier balance beyond {} transfers",
                        crate::fx::MAX_ABSORB_STEPS
                    )));
                }
            }
            for (k, &reserve) in c.reserve.iter().enumerate() {
                if reserve.0 as usize >= ledger.n_accounts() {
                    return Err(DecodeError(format!(
                        "currency {k}: reserve account {} beyond the ledger",
                        reserve.0
                    )));
                }
            }
        }
        expect_len("market provinces", markets.n_provinces(), np)?;
        validate_sourcing_state(&markets, &trade, &smooth_state)?;
        expect_len("pipeline buyers", pipeline.n_buyers(), n_pops + n_ent)?;
        expect_len("wages", wage.len(), np)?;
        expect_len("wage clip ticks", wage_clip_ticks.len(), np)?;
        if let Some((_, c)) = &pop {
            expect_len("cohort provinces", c.n_provinces(), np)?;
        }
        if let Some(s) = &settlement {
            expect_len("settlement provinces", s.n_provinces(), np)?;
            expect_len("settlement countries", s.income.len(), nc)?;
        }
        expect_len("expectation", expectation.len(), 2)?;
        expect_len("price index", price_index.len(), np * ng)?;
        for (what, column) in [("employed", &employed), ("income", &income)] {
            expect_len(what, column.len(), n_pops)?;
        }
        for (what, column) in [
            ("employment", &employment),
            ("output", &output),
            ("sales", &sales),
            ("profit", &profit),
        ] {
            expect_len(what, column.len(), n_ent)?;
        }

        let mut restored = EconWorld {
            inputs: Arc::clone(&self.inputs),
            kernel: Arc::clone(&self.kernel),
            target: Arc::clone(&self.target),
            smooth: smooth_state,
            weight_price: Vec::new(),
            params: self.params.clone(),
            trade: self.trade.clone(),
            layout: Arc::clone(&self.layout),
            digest: self.digest,
            base_digest: self.base_digest,
            network_digest: self.network_digest,
            networks: Arc::clone(&self.networks),
            ledger,
            balance_t: None,
            goods_t: None,
            seeds: Seeds::default(),
            markets,
            pipeline,
            price_index,
            wage,
            wage_clip_ticks,
            expected_inflation: expectation[0],
            price_level: expectation[1],
            anchor_base,
            employment,
            employed,
            income,
            output,
            consigned,
            anchor_chain,
            sales,
            profit,
            pop,
            migration,
            settlement,
            wage_grid,
            monetary,
            fiscal,
            energy,
            state_cells,
            capital,
            currencies,
            consumption,
            disease,
            demand_base: None,
            events: events.unwrap_or_default(),
            pop_drift: None,
            scratch: Scratch::new(nc, np, n_pops, n_ent, &inp.goods),
        };
        if restored.logging() && !has_log {
            return Err(DecodeError(
                "a logging section is on but the snapshot has no event log".into(),
            ));
        }
        let same_tariff = tariff
            .iter()
            .zip(&self.inputs.wedges.tariff)
            .all(|(a, b)| a.to_bits() == b.to_bits())
            && ntb.len() == self.inputs.wedges.ntb.len()
            && ntb
                .iter()
                .zip(&self.inputs.wedges.ntb)
                .all(|(a, b)| a.to_bits() == b.to_bits());
        if network != self.network_digest
            || !same_tariff
            || params != self.params
            || trade != self.trade
        {
            let mut inputs = (*self.inputs).clone();
            if network != self.network_digest {
                let (_, net) = self
                    .networks
                    .iter()
                    .find(|(d, _)| *d == network)
                    .ok_or_else(|| {
                        DecodeError("snapshot names a network this run has not had".into())
                    })?;
                inputs.network = (**net).clone();
            }
            inputs.wedges.tariff = tariff;
            inputs.wedges.ntb = ntb;
            let inputs = Arc::new(inputs);
            restored.configure(inputs, network, params, trade);
        }
        match (within, &self.demand_base) {
            (Some(within), _) => {
                let mut weights = restored.layout.pigl.clone();
                for (w, v) in weights.iter_mut().zip(within) {
                    w.within = v;
                }
                restored.demand_base = self
                    .demand_base
                    .clone()
                    .or_else(|| Some(self.inputs.countries.pigl.clone()));
                restored.put_household_weights(Some(weights));
            }
            (None, Some(base)) => restored.put_household_weights(base.clone()),
            (None, None) => {}
        }
        if restored.trade.partial_adjustment() {
            let mut kernel = (*restored.target).clone();
            if !kernel.set_crossing_k(&lagged) {
                return Err(DecodeError(
                    "lagged crossings do not fit the kernel of the snapshot".into(),
                ));
            }
            restored.kernel = Arc::new(kernel);
        } else {
            expect_len("lagged crossings", lagged.len(), 0)?;
            restored.kernel = Arc::clone(&restored.target);
        }
        // the shares' prices are rebuilt from the smoothed state at the next tick's start
        Ok(restored)
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use crate::fixture::small_world;
    use crate::inputs::MarketElasticity;
    use ceteris_core::snapshot::{canonical, decode_canonical_with};
    #[allow(unused_imports)]
    use ceteris_trade::goods::p2::{N as N_GOODS, TRADED as N_TRADED};

    /// Trade SPEC, Invariants, Dispatch mass: the x10 stop (block pack, tick 55, cell 33982)
    /// differs by 1.3e-9 of its sales, far beyond 1e-12 and the 2^-1022 floor, and passes with
    /// the rounding the kernel carries for it (here twice the gap); without it, it still fails,
    /// as does a real mismatch of 1e-6 at normal flows.
    #[test]
    fn dispatch_tolerance_covers_the_carried_rounding() {
        let (sent, sold): (f64, f64) = (1.4717616895918719e-297, 1.4717616915516175e-297);
        let gap = (sent - sold).abs();
        assert!(gap > DISPATCH_TOLERANCE * sold + f64::MIN_POSITIVE);
        assert!(gap <= dispatch_tolerance(sent, sold, 2.0 * gap));
        assert!(gap > dispatch_tolerance(sent, sold, 0.0));
        let (sent, sold): (f64, f64) = (1.0, 1.000001);
        assert!((sent - sold).abs() > dispatch_tolerance(sent, sold, 0.0));
        assert!((sent - sold).abs() > dispatch_tolerance(sent, sold, 1e-300));
    }

    /// Owner decision, 2026-10-25: ICIO coefficients are cost shares at base delivered prices.
    /// The base prices are the world's buyer prices at tick 0, and at them every input's cost
    /// share is the ICIO share, so a_VA = 1 - sum_k a_kg.
    #[test]
    fn coefficients_are_cost_shares_at_base_prices() {
        let inp = small_world();
        let w = EconWorld::new(
            Arc::new(inp.clone()),
            EconParams::default(),
            TradeParams::default(),
        );
        // Gamma P_d reproduces 1 / alpha_d to two roundings, within about f64::EPSILON
        // relative; twice that allowed (ADR 0200, As built)
        let base = inp.provinces.base_price.as_flat();
        for (cell, (&q, &b)) in w.price_index.iter().zip(base).enumerate() {
            assert!(
                q == b || (q - b).abs() <= 2.0 * f64::EPSILON * b,
                "cell {cell}: {q} vs {b}"
            );
        }
        assert!(
            inp.provinces
                .base_price
                .iter()
                .any(|q| q.iter().any(|&x| x > 1.0))
        );
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            let (a, coef) = (inp.country_column(e), &inp.enterprises.coef[e]);
            for k in 0..N_GOODS {
                let share = coef[k] * inp.provinces.base_price[i][k];
                assert!(
                    (share - a[k]).abs() <= 1e-15 * a[k],
                    "enterprise {e} input {k}"
                );
            }
            let c = inp.country_of(i);
            let g = usize::from(inp.enterprises.good[e]);
            assert!((w.layout().a_va[e] - inp.a_va(c, g)).abs() <= 1e-15);
        }
    }

    #[test]
    fn country_without_people_spends_nothing() {
        let mut inp = small_world();
        let params = EconParams::default();
        let base = base_spend(&inp, &params);
        let c = &mut inp.countries;
        c.s_l.push(c.s_l[0]);
        let (omega, io) = (c.omega[0].to_vec(), c.io[0].to_vec());
        c.omega.push(&omega);
        c.io.push(&io);
        c.unemployment.push(c.unemployment[0]);
        c.gini.push(c.gini[0]);
        let with_empty = base_spend(&inp, &params);
        assert_eq!(with_empty[..base.len()], base[..]);
        assert_eq!(with_empty[base.len()], 0.0);
    }

    fn world() -> EconWorld {
        EconWorld::new(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        )
    }

    fn money_sum(w: &EconWorld) -> i128 {
        let n = w.layout.accounts.mint.0 as usize + 1;
        (0..n as u32)
            .map(|a| w.ledger.money_wide(AccountId(a)))
            .sum()
    }

    #[test]
    fn fixture_world_opens_balanced_ledger() {
        let mut w = world();
        assert_eq!(money_sum(&w), 0);
        w.ledger.check(0).unwrap();
        let n = w.layout.accounts.mint.0 + 1;
        for a in 0..n {
            for g in 0..N_GOODS {
                assert!(w.ledger.goods(AccountId(a), g) >= 0.0);
            }
        }
        w.end_tick(0).unwrap();
        w.begin_tick();
        w.end_tick(0).unwrap();
    }

    #[test]
    fn world_accounts_follow_the_layout() {
        let w = world();
        let acc = &w.layout.accounts;
        let inp = small_world();
        assert_eq!(acc.pop.len(), inp.n_pops());
        assert_eq!(acc.enterprise.len(), inp.n_enterprises());
        assert_eq!(acc.market.len(), 25);
        assert_eq!(acc.gateway.len(), 7);
        assert_eq!(acc.transit.len(), N_TRADED);
        assert_eq!(acc.rebate.len(), 4);
        assert_eq!(acc.dividend.len(), 4);
        let mut all: Vec<u32> = acc
            .pop
            .iter()
            .chain(&acc.enterprise)
            .chain(&acc.market)
            .chain(&acc.gateway)
            .chain(&acc.transit)
            .chain(&acc.rebate)
            .chain(&acc.dividend)
            .map(|a| a.0)
            .collect();
        all.push(acc.mint.0);
        all.extend(acc.government.iter().map(|a| a.0));
        assert_eq!(all, (0..all.len() as u32).collect::<Vec<_>>());
    }

    #[test]
    fn world_starts_in_the_data_state() {
        let w = world();
        let inp = small_world();
        assert!(w.markets.price.iter().all(|&p| p == 1.0));
        assert_eq!(w.wage, inp.provinces.w0);
        assert_eq!(w.employment, inp.enterprises.l0);
        for k in 0..inp.n_pops() {
            let u = inp.countries.unemployment[inp.country_of(inp.pops.province[k] as usize)];
            assert_eq!(w.employed[k], (1.0 - u) * inp.pops.labour_force[k]);
        }
        // input stocks at the order-up-to level: (1 + COVER + L_k) coef_k A VA0 / a_VA, L_k
        // the lead at load, 0 for local goods; nothing in flight
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / w.layout.a_va[e];
            for k in 0..N_GOODS {
                let lead = w.scratch.lead[i * N_GOODS + k];
                assert!(lead >= 0.0 && (k < N_TRADED || lead == 0.0));
                let want = (1.0 + crate::systems::COVER + lead) * inp.coef(e, k) * y0;
                let held = w.ledger.goods(w.layout.accounts.enterprise[e], k);
                assert!((held - want).abs() <= 1e-12 * y0);
            }
        }
        assert!(w.pipeline.in_flight_all().iter().all(|&u| u == 0.0));
        // origin inventories at coverage times own base output; local goods and cells
        // without a market hold none
        for i in 0..25 {
            for g in 0..N_GOODS {
                let traded = g < N_TRADED;
                let cell = i * N_GOODS + g;
                let held = w.ledger.goods(w.layout.accounts.market[i], g);
                assert_eq!(held, w.markets.inventory[cell]);
                assert_eq!(held > 0.0, traded && w.markets.active[cell], "cell {cell}");
            }
        }
        for e in 0..inp.n_enterprises() {
            let (i, g) = (
                inp.enterprises.province[e] as usize,
                usize::from(inp.enterprises.good[e]),
            );
            if g < N_TRADED {
                let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / w.layout.a_va[e];
                let held = w.markets.inventory[i * N_GOODS + g];
                let want = w.trade.coverage[g] * y0;
                assert!(
                    (held - want).abs() <= 1e-12 * want,
                    "{i} {g}: {held} {want}"
                );
            }
        }
        // nothing in flight; the price index starts at the data state's prices
        assert!((0..N_GOODS).all(|g| w.pipeline.in_flight(g) == 0.0));
        for i in 0..25 {
            for g in 0..N_GOODS {
                let traded = g < N_TRADED;
                let p = w.price_index[i * N_GOODS + g];
                if traded {
                    // Gamma P_d at prices 1 is 1 / alpha_d there (ADR 0200): a mean of delivered
                    // unit costs, each at least the price 1
                    assert!(p.is_finite() && p >= 1.0, "{i} {g}: {p}");
                } else {
                    assert_eq!(p, 1.0);
                }
            }
        }
    }

    /// Econ SPEC, Initial state (merchant stocks of the data state): a one-province economy
    /// of Pitcairn's scale, the fixture's island at 1e-4 of its population and value added,
    /// gets no windfall at tick 1. Its pops may hold at most their money before, one month of
    /// its base value added, and the value of its whole stock and a month's output at the
    /// step-clipped price. When merchants stocked coverage times the world's orders at prices 1
    /// they held about 5,850 times their money.
    #[test]
    fn a_tiny_economy_has_no_tick_one_windfall() {
        const ISLAND: u32 = 24;
        const SCALE: f64 = 1e-4;
        let mut inp = small_world();
        for k in 0..inp.n_pops() {
            if inp.pops.province[k] == ISLAND {
                inp.pops.population[k] *= SCALE;
                inp.pops.labour_force[k] *= SCALE;
            }
        }
        inp.provinces.population[ISLAND as usize] *= SCALE;
        for e in 0..inp.n_enterprises() {
            if inp.enterprises.province[e] == ISLAND {
                inp.enterprises.va0[e] *= SCALE;
                inp.enterprises.va_target[e] *= SCALE;
            }
        }
        inp.set_base_point(&EconParams::default().edu_eff);
        let inp = Arc::new(inp);
        let trade = TradeParams::default();
        let c = inp.country_of(ISLAND as usize);
        for params in [EconParams::default(), EconParams::frictionless()] {
            let mut sim = EconWorld::sim(Arc::clone(&inp), params, trade.clone());
            let money = |w: &EconWorld| -> f64 {
                let lay = &w.layout;
                lay.country_pops[c]
                    .iter()
                    .map(|&k| to_numeraire(w.ledger.money(lay.accounts.pop[k as usize])))
                    .sum()
            };
            let before = money(sim.world());
            let lay = Arc::clone(&sim.world().layout);
            let (mut va, mut traded) = (0.0, 0.0);
            for e in lay.enterprises(ISLAND as usize) {
                va += inp.enterprises.va0[e];
                if usize::from(inp.enterprises.good[e]) < N_TRADED {
                    traded += inp.enterprises.a[e] * inp.enterprises.va0[e] / lay.a_va[e];
                }
            }
            let cover = trade.coverage.iter().copied().fold(0.0, f64::max);
            let clip = trade.c_max;
            let bound = before + va + (1.0 + cover) * libm::exp(clip) * traded;
            sim.step().unwrap();
            let after = money(sim.world());
            assert!(
                after <= bound,
                "island pops hold {after:.4e} after tick 1 against {before:.4e} before, \
                 bound {bound:.4e}"
            );
        }
    }

    /// National ownership: each pop gets its population share of its country's profit pool.
    #[test]
    fn world_mints_one_month_of_base_dividends() {
        let w = world();
        let inp = small_world();
        let lay = &w.layout;
        for (c, pops) in lay.country_pops.iter().enumerate() {
            let pool: f64 = (0..inp.n_enterprises())
                .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == c)
                .map(|e| (1.0 - inp.ent_s_l(e)) * inp.enterprises.va0[e])
                .sum();
            let people: f64 = pops.iter().map(|&k| inp.pops.population[k as usize]).sum();
            for &k in pops {
                let k = k as usize;
                let minted = to_numeraire(w.ledger.money(lay.accounts.pop[k]));
                // the profit pool only: tick 0 wages are paid at E2
                let share = inp.pops.population[k] / people;
                assert!((minted / (share * pool) - 1.0).abs() < 1e-9, "pop {k}");
                assert!((lay.ownership[k] / share - 1.0).abs() < 1e-15);
            }
        }
        assert_eq!(
            w.ledger.money(w.layout.accounts.mint),
            -w.layout
                .accounts
                .pop
                .iter()
                .map(|&a| w.ledger.money(a))
                .sum::<i64>()
        );
    }

    #[test]
    fn world_opens_origin_markets_where_enterprises_produce() {
        let w = world();
        let inp = small_world();
        let mut without_producer = 0;
        for i in 0..25 {
            let goods: Vec<usize> = w
                .layout
                .enterprises(i)
                .map(|e| usize::from(inp.enterprises.good[e]))
                .collect();
            for g in 0..N_TRADED {
                let active = w.markets.active[i * N_GOODS + g];
                assert_eq!(active, goods.contains(&g), "province {i} good {g}");
                without_producer += usize::from(!active);
            }
            for g in [7, 8, 9] {
                assert!(w.markets.active[i * N_GOODS + g]);
            }
        }
        assert!(without_producer > 0);
    }

    #[test]
    fn world_rounds_payments_half_to_even() {
        let half = 2.5 / MINOR_PER_UNIT;
        assert_eq!(half * MINOR_PER_UNIT, 2.5);
        assert_eq!(to_minor(half), 2);
        assert_eq!(to_minor(3.5 / MINOR_PER_UNIT), 4);
        assert_eq!(to_minor(-2.5 / MINOR_PER_UNIT), -2);
        assert_eq!(to_minor(1.2345), 12345);
        assert_eq!(to_numeraire(12345), 1.2345);
    }

    #[test]
    fn a_payment_beyond_the_ledger_or_not_finite_is_an_overflow() {
        for value in [f64::NAN, f64::INFINITY, 1e300] {
            let p = std::panic::catch_unwind(|| to_minor(value)).unwrap_err();
            assert!(
                p.downcast_ref::<ceteris_core::invariant::Overflow>()
                    .is_some()
            );
        }
    }

    #[test]
    fn a_non_finite_wage_halts_the_tick_with_an_overflow() {
        let mut w = world();
        w.wage[0] = f64::NAN;
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        let v = sim.step().unwrap_err();
        assert_eq!((v.tick, v.invariant), (0, "overflow"));
    }

    #[test]
    fn restore_rejects_a_financier_balance_a_peg_cannot_move_in_bounded_steps() {
        let nc = world().inputs().n_countries();
        let mut w = world().with_currencies((0..nc as u32).collect());
        let cur = w.currencies.as_ref().unwrap();
        let (mint, fin) = (cur.mint[1], cur.financier[1]);
        for _ in 0..crate::fx::MAX_ABSORB_STEPS {
            w.ledger.transfer(TRADE, mint, fin, i64::MAX);
        }
        round_trip(&w);
        w.ledger.transfer(TRADE, mint, fin, 1);
        let bytes = canonical(12, &w);
        let err = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap_err();
        assert!(err.to_string().contains("financier balance"), "{err}");
    }

    fn round_trip(w: &EconWorld) -> (Vec<u8>, EconWorld) {
        let bytes = canonical(12, w);
        let (tick, back) = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap();
        assert_eq!(tick, 12);
        (bytes, back)
    }

    fn population_sim() -> Sim<EconWorld> {
        let (d, c) = crate::pop::toy(world().inputs().n_provinces());
        Sim::new(
            world().with_population(d, c),
            crate::systems::schedule(),
            crate::systems::SEED,
        )
    }

    #[test]
    fn population_runs_conserved_and_changes_the_hash() {
        let mut on = population_sim();
        let before = on.world().pop.as_ref().unwrap().1.total();
        on.run_until(25).unwrap_or_else(|v| panic!("{v}"));
        let after = on.world().pop.as_ref().unwrap().1.total();
        assert_ne!(before, after);
        let mut off = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
        off.run_until(25).unwrap_or_else(|v| panic!("{v}"));
        assert_ne!(on.state_hash(), off.state_hash());
        let mut again = population_sim();
        again.run_until(25).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(on.state_hash(), again.state_hash());
    }

    #[test]
    fn population_off_adds_nothing_to_the_snapshot() {
        let off = world();
        let on = population_sim();
        assert!(canonical(0, on.world()).len() > canonical(0, &off).len());
        // the economy's own columns are untouched by the extra system
        let mut a = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
        a.run_until(6).unwrap_or_else(|v| panic!("{v}"));
        let mut b = population_sim();
        b.run_until(6).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(a.world().wage, b.world().wage);
        assert_eq!(a.world().income, b.world().income);
    }

    #[test]
    fn population_state_round_trips() {
        let mut sim = population_sim();
        sim.run_until(13).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.pop, w.pop);
    }

    fn disease_sim(incidence: f64) -> Sim<EconWorld> {
        use crate::disease::{N_DISEASE, tests::params};
        let mut sim = population_sim();
        let np = sim.world().inputs().n_provinces();
        let mut par = params();
        par.iter_mut().for_each(|k| k.incidence = incidence);
        let mut dis = Disease::zero(np, par);
        dis.prevalence.fill(0.02);
        let w = std::mem::replace(sim.world_mut(), world());
        *sim.world_mut() = EconWorld {
            disease: Some((dis, vec![[0.3; N_DISEASE]; np])),
            ..w
        };
        sim
    }

    /// With disease off the population run is unchanged; on, prevalence kills beyond the cause
    /// group path, conservation holds and the section survives a snapshot.
    #[test]
    fn disease_off_equals_status_quo_and_on_adds_deaths() {
        let mut off = population_sim();
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let mut on = disease_sim(0.002);
        on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let total = |s: &Sim<EconWorld>| s.world().pop.as_ref().unwrap().1.total();
        assert!(total(&on) < total(&off));
        let (dis, _) = on.world().disease.as_ref().unwrap();
        assert!(dis.prevalence.iter().any(|&x| x != 0.02));
        let (bytes, back) = round_trip(on.world());
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.disease, on.world().disease);

        let mut none = disease_sim(0.002);
        none.world_mut().disease = None;
        none.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(none.state_hash(), off.state_hash());
    }

    fn migration_sim(cap: u64) -> Sim<EconWorld> {
        let w = world();
        let (np, nc) = (w.inputs().n_provinces(), w.inputs().n_countries());
        let (d, c) = crate::pop::toy(np);
        let cost: Vec<f64> = (0..np * np)
            .map(|k| if k / np == k % np { 0.0 } else { 0.5 })
            .collect();
        let choice = crate::migration::ChoiceSet::dense(&cost, np);
        let mut m = Migration::new(choice, nc, 0.95, 0.7, 0.02);
        m.chi = 1.0;
        m.z = 0.3;
        m.accounts.iter_mut().for_each(|a| a.cap = cap);
        Sim::new(
            w.with_population(d, c).with_migration(m),
            crate::systems::schedule(),
            crate::systems::SEED,
        )
    }

    /// Migration compares wages in the numeraire (ADR 0714, #1358): a currency at rate 2 whose
    /// wages are halved moves the same persons as the same world at unit rates.
    #[test]
    fn migration_compares_wages_in_the_numeraire() {
        let unit = {
            let mut sim = migration_sim(50);
            let w = std::mem::replace(sim.world_mut(), world());
            w.with_currencies(vec![0, 1, 2, 3])
        };
        let mut apart = unit.clone();
        for i in 0..apart.inputs().n_provinces() {
            if apart.inputs().country_of(i) == 1 {
                apart.wage[i] *= 0.5;
            }
        }
        let cur = apart.currencies.as_mut().unwrap();
        cur.e[cur.of_country[1] as usize] = 2.0;
        let mut unit = unit;
        let before = unit.pop.as_ref().unwrap().1.clone();
        crate::systems::migration(&mut unit, 0);
        assert_ne!(unit.pop.as_ref().unwrap().1, before);
        crate::systems::migration(&mut apart, 0);
        assert_eq!(apart.pop.as_ref().unwrap().1, unit.pop.as_ref().unwrap().1);
        assert_eq!(apart.migration, unit.migration);
    }

    /// Migration moves persons between provinces only: with no births or deaths the total is
    /// fixed, the cells change, and the end-of-tick conservation check stays green.
    #[test]
    fn migration_conserves_persons_and_moves_cells() {
        for cap in [u64::MAX, 50] {
            let mut sim = migration_sim(cap);
            sim.world_mut().pop.as_mut().unwrap().0 = Default::default();
            let before = sim.world().pop.as_ref().unwrap().1.clone();
            sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            let after = &sim.world().pop.as_ref().unwrap().1;
            assert_eq!(before.total(), after.total());
            assert_ne!(&before, after);
        }
    }

    #[test]
    fn migration_is_deterministic_and_round_trips() {
        let (mut a, mut b) = (migration_sim(50), migration_sim(50));
        a.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        b.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(a.state_hash(), b.state_hash());
        let (bytes, back) = round_trip(a.world());
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.migration, a.world().migration);
        assert!(back.migration.unwrap().diaspora.iter().sum::<u64>() > 0);
    }

    /// Migration (227) reads the wage E1 set (coupling register row 14): with the wage channel
    /// held at a recorded path, doubling province 0's wage on that path draws persons into it.
    #[test]
    fn a_higher_wage_draws_migrants() {
        use crate::channels::Channel;
        let sim = || {
            let mut s = migration_sim(u64::MAX);
            s.world_mut().pop.as_mut().unwrap().0 = Default::default();
            s
        };
        let mut base = sim();
        base.world_mut().scratch.channels.record_from(0);
        base.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let path = base.world_mut().scratch.channels.take_record().unwrap();
        let totals = |raise: f64| {
            let mut path = path.clone();
            path.wage.iter_mut().for_each(|row| row[0] *= raise);
            let mut s = sim();
            s.world_mut()
                .scratch
                .channels
                .shut(Arc::new(path), &[Channel::Wages]);
            s.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            s.world().pop.as_ref().unwrap().1.province_totals()
        };
        let (held, raised) = (totals(1.0), totals(2.0));
        assert_eq!(held.iter().sum::<u64>(), raised.iter().sum::<u64>());
        assert!(raised[0] > held[0], "{} not above {}", raised[0], held[0]);
    }

    fn settlement_sim() -> Sim<EconWorld> {
        use crate::settlement::{N_CLASS, Settlement};
        let mut sim = migration_sim(50);
        let (np, cells) = (sim.world().inputs().n_provinces(), crate::pop::CELLS);
        let counts = sim.world().pop.as_ref().unwrap().1.counts().to_vec();
        let persons = (0..np)
            .flat_map(|p| {
                let t: u64 = counts[p * cells..(p + 1) * cells].iter().sum();
                [t / 2, t / 4, t - t / 2 - t / 4]
            })
            .collect();
        let mut st = Settlement::new(persons, vec![1e6; np * N_CLASS]);
        st.income = vec![2_000.0; sim.world().inputs().n_countries()];
        st.enabled = true;
        st.mu_move = 0.05;
        st.agglomeration = [0.0, 0.05, 0.1];
        st.cost = [0.0, 0.1, 0.2, 0.1, 0.0, 0.1, 0.2, 0.1, 0.0];
        sim.world_mut().settlement = Some(st);
        sim
    }

    /// With settlement off (`None`) the migration run is unchanged; on, classes follow the
    /// cohort totals per province, move persons, and the section survives a snapshot.
    #[test]
    fn settlement_off_equals_status_quo_and_on_moves_classes_within_provinces() {
        let mut off = migration_sim(50);
        let mut none = settlement_sim();
        none.world_mut().settlement = None;
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        none.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(off.state_hash(), none.state_hash());

        let mut on = settlement_sim();
        let before = on.world().settlement.clone().unwrap();
        on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let w = on.world();
        let st = w.settlement.as_ref().unwrap();
        let cohorts = &w.pop.as_ref().unwrap().1;
        assert_ne!(st.persons, before.persons);
        for p in 0..st.n_provinces() {
            let class: u64 = st.persons[p * 3..p * 3 + 3].iter().sum();
            let cell: u64 = cohorts.counts()[p * crate::pop::CELLS..(p + 1) * crate::pop::CELLS]
                .iter()
                .sum();
            assert_eq!(class, cell);
        }
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.settlement.as_ref(), Some(st));
    }

    /// Settlement (229) reads the economy through income (coupling register row 16): with the
    /// wage channel held at a recorded path, doubling every wage of country 0 after the first tick
    /// raises its real wage index, lowers the class premium and leaves fewer of its persons in
    /// cities.
    #[test]
    fn a_higher_real_wage_lowers_the_city_share() {
        use crate::channels::Channel;
        let mut base = settlement_sim();
        base.world_mut().scratch.channels.record_from(0);
        base.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let path = base.world_mut().scratch.channels.take_record().unwrap();
        let inputs = base.world().inputs().clone();
        let mine: Vec<usize> = (0..inputs.n_provinces())
            .filter(|&p| inputs.country_of(p) == 0)
            .collect();
        let city_share = |raise: f64| {
            let mut path = path.clone();
            path.wage.iter_mut().skip(1).for_each(|row| {
                mine.iter().for_each(|&p| row[p] *= raise);
            });
            let mut s = settlement_sim();
            s.world_mut()
                .scratch
                .channels
                .shut(Arc::new(path), &[Channel::Wages]);
            s.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            let st = s.world().settlement.as_ref().unwrap();
            let (city, all) = mine.iter().fold((0u64, 0u64), |(c, a), &p| {
                let cell = &st.persons[p * 3..p * 3 + 3];
                (c + cell[2], a + cell.iter().sum::<u64>())
            });
            city as f64 / all as f64
        };
        let (held, raised) = (city_share(1.0), city_share(2.0));
        assert!(raised < held, "{raised} not below {held}");
    }

    /// The class premia survive a province wage under the utility floor: the floor applies to the
    /// province wage, so scaling every wage down by 1e-30 moves the same persons.
    #[test]
    fn a_province_wage_under_the_floor_keeps_the_class_premia() {
        let step = |scale: f64| {
            let mut s = settlement_sim();
            let w = s.world_mut();
            w.wage.iter_mut().for_each(|x| *x *= scale);
            crate::systems::settlement(w);
            w.settlement.clone().unwrap().persons
        };
        assert_eq!(step(1e-30), step(1.0));
    }

    #[test]
    fn restore_rejects_a_settlement_that_does_not_fit_the_world() {
        let mut w = settlement_sim().world().clone();
        w.settlement.as_mut().unwrap().income.push(2_000.0);
        let bytes = canonical(12, &w);
        let err = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap_err();
        assert!(err.to_string().contains("settlement countries"), "{err}");
    }

    fn wage_grid_sim(enabled: bool) -> Sim<EconWorld> {
        use crate::skills::SkillCes;
        let w = world();
        let (np, ns) = (w.inputs().n_provinces(), w.inputs().n_goods());
        let low = (0..np * ns).map(|i| 4000 + 100 * (i % 7) as u64).collect();
        let high = (0..np * ns).map(|i| 1000 + 300 * (i % 5) as u64).collect();
        let mut g = crate::wagegrid::WageGrid::new(SkillCes::new(1.6, 0.4), ns, low, high);
        g.enabled = enabled;
        g.skills.enabled = true;
        g.switching.iter_mut().for_each(|k| {
            k.enabled = true;
            k.m = 0.1;
            k.omega = 0.5;
        });
        Sim::new(
            w.with_wage_grid(g),
            crate::systems::schedule(),
            crate::systems::SEED,
        )
    }

    /// With the wage grid off (`None`) the run is the status quo; on, it leaves the labour market
    /// as it was, gives each (province, sector, skill) its own wage, moves workers between
    /// sectors, and the section survives a snapshot.
    #[test]
    fn wage_grid_off_equals_status_quo_and_on_has_per_cell_wages() {
        let mut off = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
        let mut none = wage_grid_sim(true);
        none.world_mut().wage_grid = None;
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        none.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(off.state_hash(), none.state_hash());

        let mut on = wage_grid_sim(true);
        let before = on.world().wage_grid.clone().unwrap();
        on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let w = on.world();
        assert_eq!(w.wage, off.world().wage);
        assert_eq!(w.employment, off.world().employment);
        let g = w.wage_grid.as_ref().unwrap();
        let ns = g.n_sectors();
        for p in 0..g.n_provinces() {
            for s in 0..ns {
                let (wl, wh) = (g.wage[(p * ns + s) * 2], g.wage[(p * ns + s) * 2 + 1]);
                assert!(wh > wl);
            }
            for k in 0..2 {
                let now: u64 = g.switching[k].workers[p * ns..(p + 1) * ns].iter().sum();
                let was: u64 = before.switching[k].workers[p * ns..(p + 1) * ns]
                    .iter()
                    .sum();
                assert_eq!(now, was);
            }
        }
        assert_ne!(g.switching[0].workers, before.switching[0].workers);
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.wage_grid.as_ref(), Some(g));
    }

    fn monetary_sim() -> Sim<EconWorld> {
        use crate::monetary::{Policy, Rule};
        let w = world();
        let rule = Rule {
            r_star: 0.02,
            a_pi: 0.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        };
        let nc = w.inputs().n_countries();
        Sim::new(
            w.with_monetary(Policy::floating(nc, rule)),
            crate::systems::schedule(),
            crate::systems::SEED,
        )
    }

    /// With policy off the run is the status quo; on, the real economy is untouched, each country
    /// gets a rate that moves off its start value, and the section survives a snapshot.
    #[test]
    fn monetary_off_equals_status_quo_and_on_sets_policy_rates() {
        let mut off = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
        let mut on = monetary_sim();
        let start = on.world().monetary.clone().unwrap().rates;
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let w = on.world();
        assert_eq!(w.wage, off.world().wage);
        assert_eq!(w.employment, off.world().employment);
        let m = w.monetary.as_ref().unwrap();
        assert_ne!(m.rates, start);
        assert!(m.rates.iter().all(|r| r.is_finite()));
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.monetary.as_ref(), Some(m));
    }

    /// The monetary world with the HLW r* filter on, starting from r* = 2%.
    fn hlw_world(w: EconWorld) -> EconWorld {
        use crate::hlw::HlwParams;
        let m = w.monetary.clone().unwrap().with_hlw(
            HlwParams {
                a1: 1.0,
                a2: -0.2,
                a_r: -0.3,
                b_pi: 0.7,
                b_y: 0.1,
                c: 1.0,
                sigma_y_gap: 0.005,
                sigma_pi: 0.005,
                sigma_y_star: 0.004,
                sigma_g: 0.0005,
                sigma_z: 0.0015,
            },
            0.02,
        );
        w.with_monetary(m)
    }

    /// With the filter on, r* is re-estimated each year, so the policy rates differ from the
    /// fixed-intercept run while the real economy is untouched; replay and snapshot are exact.
    #[test]
    fn hlw_on_updates_r_star_annually_and_off_changes_nothing() {
        let sim = |hlw: bool| {
            let mut s = monetary_sim();
            if hlw {
                s = Sim::new(
                    hlw_world(s.world().clone()),
                    crate::systems::schedule(),
                    crate::systems::SEED,
                );
            }
            s.run_until(26).unwrap_or_else(|v| panic!("{v}"));
            s
        };
        let (off, on, again) = (sim(false), sim(true), sim(true));
        let (m0, m1) = (
            off.world().monetary.as_ref().unwrap(),
            on.world().monetary.as_ref().unwrap(),
        );
        assert_eq!(on.world().wage, off.world().wage);
        let star = |m: &crate::monetary::Policy| match m.banks[0].regime {
            crate::monetary::Regime::Float(r) => r.r_star,
            _ => unreachable!(),
        };
        assert_eq!(star(m0), 0.02);
        assert_ne!(star(m1), 0.02);
        assert_ne!(m1.rates, m0.rates);
        assert_eq!(on.world().monetary, again.world().monetary);
        let (bytes, back) = round_trip(on.world());
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.monetary.as_ref(), Some(m1));
    }

    fn hazard_sim(scale: f64) -> Sim<EconWorld> {
        Sim::new(
            world().with_monetary(hazard_policy(scale)),
            crate::systems::schedule(),
            crate::systems::SEED,
        )
    }

    /// Floating policy with every bank but the first pegged to it, regime hazards on at `scale`.
    fn hazard_policy(scale: f64) -> crate::monetary::Policy {
        use crate::monetary::{Policy, Regime, RegimeHazards, Rule};
        use crate::regime_hazard::TransitionHazards;
        let rule = Rule {
            r_star: 0.02,
            a_pi: 0.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        };
        let nc = world().inputs().n_countries();
        let mut policy = Policy::floating(nc, rule);
        for b in policy.banks.iter_mut().skip(1) {
            b.regime = Regime::HardPeg {
                anchor: 0,
                fallback: rule,
                defence_premium: 0.0,
            };
        }
        // Only the move to a free float has a large intercept: every peg breaks within a few months.
        let mut beta = [[-20.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 4];
        beta[3][0] = 2.0;
        policy.with_hazards(RegimeHazards {
            model: TransitionHazards { scale, beta },
            anchor: 0,
            defence_premium: 0.0,
        })
    }

    /// With the regime hazards on, an ensemble member's seed picks the switches: two members
    /// break the pegs in different months, and one member twice gives the same state, bit for
    /// bit (RFC 0517).
    #[test]
    fn a_member_seed_picks_the_regime_switches() {
        let inputs = Arc::new(small_world());
        let base = (EconParams::default(), TradeParams::default());
        let run = |seed| {
            let mut s = crate::ensemble::member_sim(&inputs, &base, &[], seed).unwrap();
            let w = s.world().clone().with_monetary(hazard_policy(0.05));
            *s.world_mut() = w;
            s.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            let breaks = s.world().monetary.as_ref().unwrap().peg_break_month.clone();
            (breaks, s.state_hash())
        };
        let (a, ha) = run(7);
        let (again, h_again) = run(7);
        let (b, hb) = run(8);
        assert_eq!((&a, ha), (&again, h_again));
        assert_ne!(a, b);
        assert_ne!(ha, hb);
    }

    /// Hazards at zero keep every peg; switched on, pegs break to floats, the break is recorded,
    /// the real economy is untouched, and the section survives a snapshot.
    #[test]
    fn regime_hazards_off_keep_pegs_and_on_break_them() {
        use crate::monetary::Regime;
        let mut off = hazard_sim(0.0);
        let mut on = hazard_sim(1.0);
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let pegs = |s: &Sim<EconWorld>| {
            s.world().monetary.as_ref().unwrap().banks[1..]
                .iter()
                .filter(|b| matches!(b.regime, Regime::HardPeg { .. }))
                .count()
        };
        assert!(pegs(&off) > 0);
        assert_eq!(pegs(&on), 0);
        let m = on.world().monetary.as_ref().unwrap();
        assert!(m.peg_break_month[1] != u32::MAX);
        assert_eq!(on.world().wage, off.world().wage);
        let w = on.world();
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.monetary, w.monetary);
    }

    /// With the regime hazards on, system 230 logs each regime switch a bank makes, at its tick
    /// with its country and new class, and nothing else; the log survives a snapshot and replays
    /// from one (RFC 0509).
    #[test]
    fn regime_switches_are_logged_one_event_each() {
        use crate::monetary::Regime;
        use crate::regime_hazard::RegimeClass;
        let class = |r: &Regime| match r {
            Regime::HardPeg { .. } => Some(RegimeClass::HardPeg),
            Regime::Float(_) => Some(RegimeClass::FreeFloat),
            Regime::Follower { .. } => None,
        };
        let mut on = hazard_sim(1.0);
        assert!(on.world().logging());
        let mut seen = Vec::new();
        while on.tick() < 14 {
            let before: Vec<_> = on.world().monetary.as_ref().unwrap().banks.clone();
            let t = on.tick();
            on.step().unwrap_or_else(|v| panic!("{v}"));
            let after = &on.world().monetary.as_ref().unwrap().banks;
            for (c, (b, a)) in before.iter().zip(after).enumerate() {
                if class(&b.regime) != class(&a.regime) {
                    seen.push((t, c as u32, class(&a.regime).unwrap().index() as f64));
                }
            }
        }
        assert!(!seen.is_empty());
        let events = on.world().events().events();
        let logged: Vec<_> = events
            .iter()
            .map(|e| (e.tick, e.subject.0, e.value))
            .collect();
        assert_eq!(logged, seen);
        assert!(events.iter().all(|e| {
            e.system == ceteris_core::schedule::SystemId(230)
                && e.kind == crate::events::REGIME_SWITCH
        }));

        let w = on.world();
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.events(), w.events());

        let log = w.events().clone();
        on.seek(12).unwrap();
        on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(on.world().events(), &log);
    }

    /// With the hazards at zero the log is on and empty, and a snapshot without it is refused;
    /// with the hazards off (monetary policy on) or every section off nothing is logged and the
    /// snapshot has no log section, so its bytes are those it had before the log (RFC 0509).
    #[test]
    fn no_hazards_log_no_events() {
        let tag = crate::events::SNAPSHOT_TAG.to_le_bytes();
        let mut zero = hazard_sim(0.0);
        zero.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let w = zero.world();
        assert!(w.logging());
        assert!(w.events().events().is_empty());
        let (bytes, back) = round_trip(w);
        assert_eq!(back.events(), w.events());
        let (rest, section) = bytes.split_at(bytes.len() - 8);
        assert_eq!(section, [tag, [0; 4]].concat());
        let err = decode_canonical_with(rest, |d| w.restore(d)).unwrap_err();
        assert!(err.to_string().contains("no event log"), "{err}");

        let mut plain = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
        for sim in [&mut monetary_sim(), &mut plain] {
            sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            let w = sim.world();
            assert!(!w.logging());
            assert!(w.events().events().is_empty());
            let (bytes, back) = round_trip(w);
            assert_ne!(bytes[bytes.len() - 8..bytes.len() - 4], tag);
            assert!(back.events().events().is_empty());
        }
    }

    fn government(nc: usize) -> crate::fiscal::Government {
        use crate::fiscal::{
            CORPORATE, Fiscal, Government, Instrument, N_REVENUE, PERSONAL_INCOME, VAT,
        };
        let mut instruments = [Instrument {
            rate: 0.0,
            base: 0,
            informality: 0.0,
            capacity: 0.0,
        }; N_REVENUE];
        for (i, rate) in [(PERSONAL_INCOME, 0.2), (VAT, 0.15), (CORPORATE, 0.25)] {
            instruments[i] = Instrument {
                rate,
                base: 0,
                informality: 0.2,
                capacity: 0.6,
            };
        }
        let fiscal = Fiscal {
            instruments,
            compliance: 0.9,
            depreciation: 0.001,
            build_rate: 0.5,
        };
        let mut capacity = [0.0; N_REVENUE];
        capacity[VAT] = 0.02;
        Government::uniform(
            nc,
            fiscal,
            [0.3, 0.2, 0.2, 0.2, 0.1, 0.05, 0.05],
            capacity,
            0.004,
        )
    }

    /// With the fiscal system off the government accounts stay at zero; on, each country collects
    /// revenue from the tick's bases, runs the 10% deficit its spending shares imply into debt
    /// that its ledger account holds as a negative balance (RFC 0454),
    /// builds VAT capacity, moves pops' money and so the real economy, and the section survives a
    /// snapshot next to the monetary one.
    #[test]
    fn fiscal_off_equals_status_quo_and_on_books_the_government_account() {
        use crate::fiscal::{CORPORATE, N_REVENUE, PERSONAL_INCOME, VAT};
        let mut off = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
        let w = monetary_sim().world().clone();
        let nc = w.inputs().n_countries();
        let mut on = Sim::new(
            w.with_fiscal(government(nc)),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        // The corporate base is the country's profit pool: its enterprises' payouts and its
        // markets' signed cash flow. The island's market builds stock after the opening price
        // step, so its pool is negative from tick 2 until about tick 13 (longer under the 0.3
        // price clip, RFC 0371), and a check at the last tick alone would test that timing. Each
        // country's bases are checked as seen at some tick of the run.
        let mut seen = vec![[false; N_REVENUE]; on.world().inputs().n_countries()];
        for t in 1..=14 {
            on.run_until(t).unwrap_or_else(|v| panic!("{v}"));
            let g = on.world().fiscal.as_ref().unwrap();
            for (s, f) in seen.iter_mut().zip(&g.fiscal) {
                for (i, x) in f.instruments.iter().enumerate() {
                    s[i] |= x.base > 0;
                }
            }
        }
        let w = on.world();
        let quo = off.world();
        for &a in &quo.layout.accounts.government {
            assert_eq!(quo.ledger.money_wide(a), 0);
        }
        let pops = |w: &EconWorld| -> Vec<i64> {
            w.layout
                .accounts
                .pop
                .iter()
                .map(|&a| w.ledger.money(a))
                .collect()
        };
        assert_ne!(pops(w), pops(quo));
        assert_ne!(w.employment, quo.employment);
        let g = w.fiscal.as_ref().unwrap();
        for ((f, &a), s) in g
            .fiscal
            .iter()
            .zip(&w.layout.accounts.government)
            .zip(&seen)
        {
            for i in [PERSONAL_INCOME, VAT, CORPORATE] {
                assert!(s[i], "instrument {i} has no base");
            }
            assert!(f.total_revenue() > 0);
            assert!(w.ledger.money_wide(a) < 0, "no debt");
            assert!(f.instruments[VAT].capacity > 0.6);
            assert!(f.instruments[PERSONAL_INCOME].capacity < 0.6);
        }
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.fiscal.as_ref(), Some(g));
        assert_eq!(back.monetary, w.monetary);
    }

    /// The fiscal-only world the energy wedges and state cells switch on from.
    fn fiscal_world() -> EconWorld {
        let nc = world().inputs().n_countries();
        monetary_sim().world().clone().with_fiscal(government(nc))
    }

    /// On top of the fiscal system, an excise books revenue to each government account from the
    /// buyers and a subsidy books a cost against the fiscal-only run, households' demand moves
    /// with the buyer price, and the section survives a snapshot.
    #[test]
    fn energy_wedges_book_the_government_account_against_the_fiscal_only_run() {
        use crate::energy_policy::{EnergyPolicy, EnergyWedges};
        let nc = world().inputs().n_countries();
        let run = |wedge: [i128; 3]| {
            let policy = EnergyPolicy {
                goods: [1, 2, 7],
                countries: vec![EnergyWedges { wedge }; nc],
            };
            let mut sim = Sim::new(
                fiscal_world().with_energy_policy(policy),
                crate::systems::schedule(),
                crate::systems::SEED,
            );
            sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            sim
        };
        let mut off = Sim::new(
            fiscal_world(),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let unit = MINOR_PER_UNIT as i128 / 20;
        let excise = run([unit, 0, unit]);
        let subsidy = run([-unit, -unit, 0]);
        let gov = |w: &EconWorld| -> Vec<i128> {
            w.layout
                .accounts
                .government
                .iter()
                .map(|&a| w.ledger.money_wide(a))
                .collect()
        };
        let sum = |w: &EconWorld| gov(w).iter().sum::<i128>();
        assert!(sum(excise.world()) > sum(off.world()));
        assert!(sum(subsidy.world()) < sum(off.world()));
        let pops = |w: &EconWorld| -> Vec<i64> {
            w.layout
                .accounts
                .pop
                .iter()
                .map(|&a| w.ledger.money(a))
                .collect()
        };
        assert_ne!(pops(excise.world()), pops(off.world()));
        assert_ne!(
            excise.world().scratch.pop_demand,
            off.world().scratch.pop_demand
        );
        let (bytes, back) = round_trip(excise.world());
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.energy, excise.world().energy);
    }

    fn one_off_edit(target: &str, value: f64) -> ceteris_run::Edit {
        use ceteris_run::{Edit, EditKind, EditOp, EditSource};
        Edit {
            tick: 0,
            source: EditSource::User,
            god: false,
            kind: EditKind::Policy,
            target: target.into(),
            value,
            op: EditOp::Set,
            query: None,
        }
    }

    /// The fiscal run with the consumption rule at the literature start until tick `until`,
    /// paying `v` per person in country 0 at tick `at` when `v` is some.
    fn one_off_sim(v: Option<f64>, at: u32, until: u32) -> Sim<EconWorld> {
        let mut w = fiscal_world();
        crate::sections::switch(&mut w, "section.consumption", 1.0).unwrap();
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        while sim.tick() < until {
            if sim.tick() == at
                && let Some(v) = v
            {
                crate::edit::apply_edit(sim.world_mut(), &one_off_edit("one_off.0", v)).unwrap();
            }
            sim.step().unwrap_or_else(|e| panic!("{e}"));
        }
        sim
    }

    /// RFC 0481 tests 1 and 2: `one_off.<country>` pays exactly `round_half_even(v x population x
    /// MINOR_PER_UNIT)` from the country's government account at the edit's tick, under
    /// [`ONE_OFF`] alone and split by population, and the tick's invariants hold; expected income
    /// at that tick is the run's without the transfer, bit for bit.
    #[test]
    fn a_one_off_transfer_pays_by_population_and_leaves_expected_income() {
        let (at, v) = (3, 25.0);
        let without = one_off_sim(None, at, at + 1);
        let with = one_off_sim(Some(v), at, at + 1);
        let w = with.world();
        let (inp, lay) = (w.inputs(), w.layout());
        let pops = &lay.country_pops[0];
        let population = |k: u32| inp.pops.population[k as usize];
        let people: f64 = pops.iter().map(|&k| population(k)).sum();
        let total = (v * people * MINOR_PER_UNIT).round_ties_even() as i64;
        let paid: Vec<&Entry> = (w.ledger.journal().iter())
            .filter(|x| x.flow == ONE_OFF)
            .collect();
        assert_eq!(paid.len(), pops.len());
        assert_eq!(paid.iter().map(|x| x.amount).sum::<i64>(), total);
        for (x, &k) in paid.iter().zip(pops) {
            let to = lay.accounts.pop[k as usize];
            assert_eq!((x.from, x.to), (lay.accounts.government[0], to));
            let share = total as f64 * population(k) / people;
            assert!(
                (x.amount as f64 - share).abs() <= 1.0,
                "pop {k}: {x:?} vs {share}"
            );
        }
        assert!(w.fiscal.as_ref().unwrap().one_off.iter().all(|&x| x == 0));
        let ye = |s: &Sim<EconWorld>| -> Vec<u64> {
            let c = s.world().consumption.as_ref().unwrap();
            c.expected.iter().map(|x| x.to_bits()).collect()
        };
        assert_eq!(ye(&with), ye(&without));
        assert_ne!(with.state_hash(), without.state_hash());
    }

    /// RFC 0481 test 3: refused without the fiscal system, for a country out of range and for a
    /// value that is not finite and positive or whose total does not fit the ledger.
    #[test]
    fn a_one_off_transfer_needs_the_fiscal_system_and_a_positive_amount() {
        use crate::edit::{EditError, apply_edit};
        assert_eq!(
            apply_edit(&mut world(), &one_off_edit("one_off.0", 1.0)),
            Err(EditError::NeedsSection {
                target: "one_off.0".into(),
                needs: "fiscal policy".into(),
            })
        );
        let mut w = fiscal_world();
        let n = w.inputs().n_countries();
        let past = format!("one_off.{n}");
        for (target, v) in [
            (past.as_str(), 1.0),
            ("one_off.0", 0.0),
            ("one_off.0", -1.0),
            ("one_off.0", f64::NAN),
            ("one_off.0", f64::INFINITY),
            ("one_off.0", 1e300),
        ] {
            assert_eq!(
                apply_edit(&mut w, &one_off_edit(target, v)),
                Err(EditError::OutOfRange(target.into())),
                "{v}"
            );
        }
        assert_eq!(
            apply_edit(&mut w, &one_off_edit("one_off.0.1", 1.0)),
            Err(EditError::UnknownTarget("one_off.0.1".into()))
        );
        assert_eq!(w.fiscal.as_ref().unwrap().one_off, vec![0; n]);
        apply_edit(&mut w, &one_off_edit("one_off.0", 1.0)).unwrap();
        assert!(w.fiscal.as_ref().unwrap().one_off[0] > 0);
    }

    /// RFC 0481 test 4: a run with a one-off transfer is bit-identical across thread counts, and
    /// from a snapshot taken at the end of the transfer's tick.
    #[test]
    fn a_one_off_transfer_replays_across_threads_and_a_snapshot() {
        let (at, until) = (3, 16);
        let run = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            pool.install(|| one_off_sim(Some(25.0), at, until).state_hash())
        };
        assert_eq!(run(1), run(4));
        let mut sim = one_off_sim(Some(25.0), at, at + 1);
        let bytes = canonical(sim.tick(), sim.world());
        let record = |sim: &mut Sim<EconWorld>| {
            let mut out = Vec::new();
            while sim.tick() < until {
                sim.step().unwrap_or_else(|v| panic!("{v}"));
                out.push(sim.state_hash());
            }
            out
        };
        let continuous = record(&mut sim);
        let mut back = one_off_sim(None, at, 0);
        back.load(&bytes).unwrap();
        assert_eq!(record(&mut back), continuous);
    }

    /// Government and investment shares that leave households no share of final demand are
    /// refused at load: with capital on, the consumption rule's spending is grossed up by the
    /// investment share kept, which needs a positive household share.
    #[test]
    #[should_panic(expected = "leave households")]
    fn shares_that_leave_households_nothing_are_refused() {
        let mut inp = crate::fixture::invest_world();
        let c = &mut inp.countries;
        let omega = c.omega[0].to_vec();
        for (x, w) in c.inv[0].iter_mut().zip(&omega) {
            *x = 0.9 * w;
        }
        inp.validate();
    }

    /// The government and investment rows are on the scale of `omega`, so the load check
    /// reads them over its total as the layout's split does: the same rows scaled together
    /// load as before.
    #[test]
    fn shares_on_the_scale_of_omega_load() {
        let mut inp = crate::fixture::invest_world();
        let c = &mut inp.countries;
        let scaled = |rows: &Rows<f64>| {
            let mut r = rows.iter().map(<[f64]>::to_vec).collect::<Vec<_>>();
            r[0].iter_mut().for_each(|x| *x *= 10.0);
            Rows::from_rows(rows.width(), r)
        };
        (c.omega, c.gov, c.inv) = (scaled(&c.omega), scaled(&c.gov), scaled(&c.inv));
        inp.validate();
    }

    /// With the consumption rule on, a pop's energy wedge, excise or subsidy, settles its
    /// purchases at the buyer price: it moves the rule's carried balance by what it moves the
    /// pop's money, so the next month's receipts leave it out.
    #[test]
    fn energy_wedges_settle_the_consumption_carried_balance() {
        use crate::energy_policy::{EnergyPolicy, EnergyWedges};
        let nc = world().inputs().n_countries();
        let unit = MINOR_PER_UNIT as i128 / 20;
        let money = |w: &EconWorld| -> Vec<i64> {
            (w.layout.accounts.pop.iter())
                .map(|&a| w.ledger.money(a))
                .collect()
        };
        for sign in [1, -1] {
            let wedge = [sign * unit, sign * 3 * unit, sign * unit];
            let policy = EnergyPolicy {
                goods: [1, 2, 7],
                countries: vec![EnergyWedges { wedge }; nc],
            };
            let mut w = fiscal_world().with_energy_policy(policy);
            crate::sections::switch(&mut w, "section.consumption", 1.0).unwrap();
            let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
            sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
            let w = sim.world_mut();
            let (paid, carried) = (money(w), w.consumption.as_ref().unwrap().after.clone());
            crate::systems::energy_policy(w);
            let diff = |a: &[i64], b: &[i64]| -> Vec<i64> {
                a.iter().zip(b).map(|(x, y)| x - y).collect()
            };
            let moved = diff(&money(w), &paid);
            assert!(
                moved.iter().any(|&m| m.signum() == -sign as i64),
                "{moved:?}"
            );
            assert_eq!(
                diff(&w.consumption.as_ref().unwrap().after, &carried),
                moved
            );
        }
    }

    /// System 233 on one destination basis (ADRs 0640 to 0642, #631). With a wedge in country 0
    /// alone, one more pass of the system on the state a tick left moves country 0's government by
    /// the wedge times the units bought in country 0 that tick, rounded half to even once: of a
    /// traded good the delivered units arriving there (home and pipeline), of a local good the
    /// units its markets sold. Each buyer there pays its share by its units, households and
    /// enterprises alike, and no account of another country moves, so its imports pay and its
    /// exports do not. The buyer price carries the wedge in country 0 only.
    #[test]
    fn energy_wedge_is_paid_on_the_units_bought_in_the_country() {
        use crate::energy_policy::{EnergyPolicy, EnergyWedges};
        use crate::systems::{energy_policy, wedge_amount};
        let nc = world().inputs().n_countries();
        assert!(nc >= 2);
        let unit = MINOR_PER_UNIT as i128 / 20;
        let goods = [1, 2, 7];
        let mut countries = vec![EnergyWedges::default(); nc];
        countries[0] = EnergyWedges {
            wedge: [unit, 3 * unit, unit],
        };
        let mut sim = Sim::new(
            fiscal_world().with_energy_policy(EnergyPolicy { goods, countries }),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world_mut();
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        assert!(goods.iter().any(|&g| g < nt) && goods.iter().any(|&g| g >= nt));
        let np = w.inputs.n_provinces();
        let home: Vec<usize> = (0..np).filter(|&i| w.inputs.country_of(i) == 0).collect();
        // per buyer account, the minor units it owes on this tick's energy purchases
        let mut owed: std::collections::BTreeMap<u32, i128> = Default::default();
        let mut total = 0i128;
        for (j, &g) in goods.iter().enumerate() {
            let wedge = [unit, 3 * unit, unit][j];
            let mut buyers: Vec<(AccountId, f64)> = Vec::new();
            let mut independent = 0.0;
            for &i in &home {
                if g < nt {
                    let p = &w.scratch.payments[g];
                    let lo = if i == 0 {
                        0
                    } else {
                        p.order_ends[i - 1] as usize
                    };
                    for o in &p.orders[lo..p.order_ends[i] as usize] {
                        buyers.push((o.account, o.home + o.slots.iter().sum::<f64>()));
                    }
                    let r = &w.scratch.sourced[g];
                    independent += r.arrive.iter().map(|a| a[i][0] + a[i][1]).sum::<f64>();
                } else {
                    let (d, ends) = (&w.scratch.energy_drawn, &w.scratch.energy_drawn_ends);
                    let lo = if i == 0 { 0 } else { ends[i - 1] as usize };
                    for &(account, k, units) in &d[lo..ends[i] as usize] {
                        if k == g {
                            buyers.push((account, units));
                        }
                    }
                    let l = &w.scratch.local[g - nt];
                    let lo = if i == 0 {
                        0
                    } else {
                        l.bought_ends[i - 1] as usize
                    };
                    buyers.extend_from_slice(&l.bought[lo..l.bought_ends[i] as usize]);
                    independent += w.markets.sales[i * ng + g];
                }
            }
            let units: f64 = buyers.iter().map(|b| b.1).sum();
            assert!(units > 0.0, "good {g} bought in country 0");
            assert!(
                (units - independent).abs() <= 1e-9 * independent,
                "good {g}: buyers' units {units} against the kernel's or the market's {independent}"
            );
            let amount = wedge_amount(wedge, units);
            total += amount;
            // the cumulative shares rounded half to even, as `split` does
            let (mut cum, mut paid) = (0.0, 0i128);
            for (k, &(a, u)) in buyers.iter().enumerate() {
                cum += u;
                let upto = if k + 1 == buyers.len() {
                    amount
                } else {
                    (amount as f64 * (cum / units)).round_ties_even() as i128
                };
                *owed.entry(a.0).or_default() += upto - paid;
                paid = upto;
            }
        }
        let n = w.layout.accounts.mint.0 as usize + 1;
        let before: Vec<i128> = (0..n as u32)
            .map(|a| w.ledger.money_wide(AccountId(a)))
            .collect();
        energy_policy(w);
        let gov0 = w.layout.accounts.government[0];
        let (mut households, mut enterprises) = (0, 0);
        for a in 0..n as u32 {
            let change = w.ledger.money_wide(AccountId(a)) - before[a as usize];
            let want = if AccountId(a) == gov0 {
                total
            } else {
                -owed.get(&a).copied().unwrap_or(0)
            };
            assert_eq!(change, want, "account {a}");
            if want < 0 {
                if w.layout.accounts.pop.contains(&AccountId(a)) {
                    households += 1;
                } else if w.layout.accounts.enterprise.contains(&AccountId(a)) {
                    enterprises += 1;
                }
            }
        }
        assert!(households > 0 && enterprises > 0);
        let buyer = crate::systems::buyer_index(w).unwrap();
        for i in 0..np {
            for g in 0..ng {
                let j = goods.iter().position(|&x| x == g);
                let add = match (w.inputs.country_of(i), j) {
                    (0, Some(j)) => to_numeraire_wide([unit, 3 * unit, unit][j]),
                    _ => 0.0,
                };
                let (b, p) = (buyer[i * ng + g], w.price_index[i * ng + g]);
                assert!(
                    b == p + add || (b.is_nan() && p.is_nan()),
                    "province {i} good {g}"
                );
            }
        }
        // enterprises value their inputs at that buyer price: the same labour step without the
        // policy hires differently in country 0 and the same elsewhere
        let mut with = w.clone();
        let mut without = w.clone();
        without.energy = None;
        crate::systems::labour(&mut with);
        crate::systems::labour(&mut without);
        let lay = &w.layout;
        let in_country = |c: usize| -> Vec<f64> {
            (0..np)
                .filter(|&i| w.inputs.country_of(i) == c)
                .flat_map(|i| lay.enterprises(i))
                .flat_map(|e| [with.employment[e], without.employment[e]])
                .collect()
        };
        let pairs = |v: Vec<f64>| v.chunks(2).map(|p| (p[0], p[1])).collect::<Vec<_>>();
        assert!(pairs(in_country(0)).iter().any(|(a, b)| a != b));
        for c in 1..nc {
            assert!(
                pairs(in_country(c)).iter().all(|(a, b)| a == b),
                "country {c}"
            );
        }
    }

    /// On top of the fiscal system, the state share of each enterprise's payout books to its
    /// government account instead of the pops, a share below the threshold changes nothing
    /// against the fiscal-only run, and the section survives a snapshot.
    #[test]
    fn state_cells_post_profits_to_the_government_account_against_the_fiscal_only_run() {
        use crate::state_cells::StateCells;
        let n_ent = world().inputs().n_enterprises();
        let run = |share: f64| {
            let cells = StateCells {
                share: vec![share; n_ent],
            };
            let mut sim = Sim::new(
                fiscal_world().with_state_cells(cells),
                crate::systems::schedule(),
                crate::systems::SEED,
            );
            sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            sim
        };
        let mut off = Sim::new(
            fiscal_world(),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let below = run(0.04);
        let on = run(0.5);
        let gov = |w: &EconWorld| -> i128 {
            w.layout
                .accounts
                .government
                .iter()
                .map(|&a| w.ledger.money_wide(a))
                .sum()
        };
        assert!(gov(on.world()) > gov(off.world()));
        assert_eq!(gov(below.world()), gov(off.world()));
        let pops = |w: &EconWorld| -> Vec<i64> {
            w.layout
                .accounts
                .pop
                .iter()
                .map(|&a| w.ledger.money(a))
                .collect()
        };
        assert_eq!(pops(below.world()), pops(off.world()));
        assert_ne!(pops(on.world()), pops(off.world()));
        let (bytes, back) = round_trip(on.world());
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.state_cells, on.world().state_cells);
    }

    /// The government account is untouched while fiscal is off (ADR 0359), so neither switch
    /// that posts to it can be turned on without fiscal (#630).
    #[test]
    #[should_panic(expected = "energy policy needs the fiscal system")]
    fn energy_policy_without_fiscal_is_refused() {
        use crate::energy_policy::{EnergyPolicy, EnergyWedges};
        let nc = world().inputs().n_countries();
        let _ = world().with_energy_policy(EnergyPolicy {
            goods: [1, 2, 7],
            countries: vec![EnergyWedges { wedge: [1, 0, 0] }; nc],
        });
    }

    #[test]
    #[should_panic(expected = "state cells need the fiscal system")]
    fn state_cells_without_fiscal_are_refused() {
        let n_ent = world().inputs().n_enterprises();
        let _ = world().with_state_cells(crate::state_cells::StateCells {
            share: vec![0.5; n_ent],
        });
    }

    /// With energy wedges or state cells on, only fiscal flows move the government account, which
    /// `end_tick` checks every tick (RFC 0454; #630); each switch moves the debt off the
    /// fiscal-only run, so the check is not met by the switch doing nothing.
    #[test]
    fn energy_and_state_cells_move_the_debt_through_fiscal_flows() {
        use crate::energy_policy::{EnergyPolicy, EnergyWedges};
        let base = world();
        let (nc, n_ent) = (base.inputs().n_countries(), base.inputs().n_enterprises());
        let unit = MINOR_PER_UNIT as i128 / 20;
        let energy = EnergyPolicy {
            goods: [1, 2, 7],
            countries: vec![
                EnergyWedges {
                    wedge: [unit, -unit, unit]
                };
                nc
            ],
        };
        let cells = crate::state_cells::StateCells {
            share: vec![0.5; n_ent],
        };
        let fiscal = monetary_sim().world().clone().with_fiscal(government(nc));
        let debts = |w: EconWorld| -> Vec<i128> {
            let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
            let mut out = Vec::new();
            while sim.tick() < 14 {
                sim.step().unwrap_or_else(|v| panic!("{v}"));
                let w = sim.world();
                for &a in &w.layout.accounts.government {
                    out.push(-w.ledger.money_wide(a));
                }
            }
            out
        };
        let only = debts(fiscal.clone());
        for (name, w) in [
            ("energy", fiscal.clone().with_energy_policy(energy.clone())),
            (
                "state cells",
                fiscal.clone().with_state_cells(cells.clone()),
            ),
            (
                "both",
                fiscal.with_energy_policy(energy).with_state_cells(cells),
            ),
        ] {
            assert_ne!(debts(w), only, "{name} left the debt unchanged");
        }
    }

    fn invest_world() -> EconWorld {
        EconWorld::new(
            Arc::new(crate::fixture::invest_world()),
            EconParams::default(),
            TradeParams::default(),
        )
    }

    /// Off, capital adds nothing; on, each enterprise's pipeline accumulates capital from its
    /// orders (permit lag, then Erlang stages) with goods it buys and draws from its stocks,
    /// and the section survives a snapshot.
    #[test]
    fn capital_off_equals_status_quo_and_on_accumulates_through_the_pipeline() {
        let run = |w: EconWorld| {
            let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
            sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            sim
        };
        let off = run(invest_world());
        let mut w = invest_world();
        w.open_capital(2, 4.0, 0.01, 1);
        let k0: f64 = w
            .capital
            .as_ref()
            .unwrap()
            .pipelines
            .iter()
            .map(|p| p.capital())
            .sum();
        assert!(k0 > 0.0);
        let on = run(w);
        assert!(off.world().capital.is_none());
        let c = on.world().capital.as_ref().unwrap();
        let k: f64 = c.pipelines.iter().map(|p| p.capital()).sum();
        assert!(k > 0.5 * k0, "capital {k} of {k0} at switch-on");
        assert_ne!(
            canonical(12, &{
                let mut w = on.world().clone();
                w.capital = None;
                w
            }),
            canonical(12, off.world()),
            "capital on bought nothing"
        );
        let (bytes, back) = round_trip(on.world());
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.capital, on.world().capital);
    }

    /// Switched on, each country orders what its pops would spend at the fixed investment
    /// shares,
    /// split over its enterprises by gross operating surplus, at a mix that costs one unit of
    /// money per unit of capital at the switch-on prices; pops then keep that share unspent.
    #[test]
    fn capital_orders_take_over_the_pops_investment_spending() {
        let mut w = invest_world();
        let (order, mix) = w.capital_orders();
        let (inp, lay) = (&*w.inputs, &*w.layout);
        let ng = inp.n_goods();
        let nc = inp.n_countries();
        let (mut ordered, mut spent) = (vec![0.0; nc], vec![0.0; nc]);
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            ordered[inp.country_of(i)] += order[e];
            if order[e] > 0.0 {
                let price = &w.price_index[i * ng..(i + 1) * ng];
                let cost: f64 = (0..ng).map(|g| mix[e][g] * price[g]).sum();
                assert!((cost - 1.0).abs() < 1e-12, "enterprise {e}: {cost}");
            }
        }
        let mut x = vec![0.0; ng];
        for k in 0..inp.n_pops() {
            let i = inp.pops.province[k] as usize;
            let c = inp.country_of(i);
            let money = to_numeraire(w.ledger.money(lay.accounts.pop[k]));
            let price = &w.price_index[i * ng..(i + 1) * ng];
            let at = lay.pigl_at(inp, &w.params, i, price);
            spent[c] += lay.pigl[c].inv.iter().sum::<f64>() * money;
            let saved = lay.pigl[c].inv.iter().sum::<f64>();
            for (firms_invest, kept) in [(false, 0.0), (true, saved)] {
                lay.pop_demand_at(inp, k, &at, price, money, firms_invest, &mut x);
                let total: f64 = (0..ng).map(|g| x[g] * price[g]).sum();
                let want = money * (1.0 - kept);
                assert!(
                    (total - want).abs() <= 1e-9 * money,
                    "pop {k}: {total} of {want}"
                );
            }
        }
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            let c = inp.country_of(i);
            spent[c] += lay.pigl[c].inv.iter().sum::<f64>() * w.wage[i] * w.employment[e];
        }
        assert!(spent.iter().sum::<f64>() > 0.0);
        for c in 0..nc {
            assert!(
                (ordered[c] - spent[c]).abs() <= 1e-9 * spent[c],
                "country {c}"
            );
        }
    }

    /// On, capital changes output: orders above those at switch-on grow the stock and so
    /// output.
    #[test]
    fn capital_on_changes_output_through_production() {
        let total = |scale: f64| {
            let mut w = invest_world();
            w.open_capital(2, 4.0, 0.01, 1);
            for o in &mut w.capital.as_mut().unwrap().order {
                *o *= scale;
            }
            let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
            sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            sim.world().output.iter().sum::<f64>()
        };
        let (steady, boosted) = (total(1.0), total(3.0));
        assert!(boosted > steady * (1.0 + 1e-6), "{boosted} vs {steady}");
    }

    #[test]
    fn capital_off_adds_nothing_to_the_snapshot() {
        let a = canonical(12, &world());
        let mut w = world();
        w.capital = None;
        assert_eq!(canonical(12, &w), a);
    }

    #[test]
    fn currencies_off_adds_nothing_to_the_snapshot() {
        let a = canonical(12, &world());
        let mut w = world();
        w.currencies = None;
        assert_eq!(canonical(12, &w), a);
    }

    /// Switched on with every rate at 1 (RFC 0366 build step 2): each currency's accounts sum
    /// to zero at the start, the world accounts are numeraire, the run is reproducible, and the
    /// section survives a snapshot. Separate areas expect their own inflation (ADR 0484), so
    /// only a one-currency layer equals the world without it
    /// (`one_currency_area_expectation_equals_the_p2_rule`).
    #[test]
    fn currency_layer_at_unit_rates_opens_balanced_and_round_trips() {
        // countries 0 and 1 share a currency; 2 and 3 float alone
        let on = || world().with_currencies(vec![0, 0, 1, 2]);
        let w = on();
        let c = w.currencies.as_ref().expect("on");
        assert_eq!(c.mint.len(), 3);
        assert_eq!(c.mint[c.numeraire as usize], w.layout.accounts.mint);
        assert!(c.balances(&w.ledger).iter().all(|&b| b == 0));
        assert!(c.e.iter().chain(&c.m).all(|&x| x == 1.0));
        let acc = &w.layout.accounts;
        assert_eq!(c.of_account[acc.pop[0].0 as usize], 0);
        let last_pop = *acc.pop.last().expect("pops");
        let last = w
            .inputs()
            .country_of(w.inputs().pops.province[w.inputs().n_pops() - 1] as usize);
        assert_eq!(c.of_account[last_pop.0 as usize], c.of_country[last]);
        assert_ne!(c.of_account[last_pop.0 as usize], c.numeraire);

        let b = run_14(on());
        let again = run_14(on());
        assert_eq!(canonical(12, again.world()), canonical(12, b.world()));
        let (bytes, back) = round_trip(b.world());
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.currencies, b.world().currencies);
    }

    fn run_14(w: EconWorld) -> Sim<EconWorld> {
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        sim
    }

    /// One currency for every country is one area, the world: at every tick its expected
    /// inflation, and the world's beside it, is the world-wide rule's without the layer bit for
    /// bit, and so is the real economy (RFC 0398, ADR 0484).
    #[test]
    fn one_currency_area_expectation_equals_the_p2_rule() {
        let nc = world().inputs().n_countries();
        let sim = |w: EconWorld| Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        let (mut on, mut off) = (sim(world().with_currencies(vec![0; nc])), sim(world()));
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for t in 1..=14 {
            on.run_until(t).unwrap_or_else(|v| panic!("{v}"));
            off.run_until(t).unwrap_or_else(|v| panic!("{v}"));
            let (a, b) = (off.world(), on.world());
            let want = a.expected_inflation.to_bits();
            let area = b.currencies.as_ref().expect("on").expected_inflation[0];
            assert_eq!(area.to_bits(), want, "tick {t}");
            assert_eq!(b.expected_inflation.to_bits(), want, "tick {t}");
            assert_eq!(bits(&a.output), bits(&b.output), "tick {t}");
            assert_eq!(bits(&a.sales), bits(&b.sales), "tick {t}");
            assert_eq!(bits(&a.price_index), bits(&b.price_index), "tick {t}");
            assert_eq!(bits(&a.wage), bits(&b.wage), "tick {t}");
        }
        assert_ne!(on.world().expected_inflation, 0.0);
    }

    /// A world with a currency per country, `steps` ticks in, and an entrant and host: the
    /// first country whose currency is not the numeraire enters the next country's.
    fn entry_world(steps: u32) -> (Sim<EconWorld>, usize, usize) {
        let nc = world().inputs().n_countries();
        let mut sim = Sim::new(
            world().with_currencies((0..nc as u32).collect()),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        sim.run_until(steps).unwrap_or_else(|v| panic!("{v}"));
        let cur = sim.world().currencies.as_ref().expect("on");
        let c = (0..nc)
            .find(|&c| cur.of_country[c] != cur.numeraire)
            .expect("a non-numeraire country");
        (sim, c, (c + 1) % nc)
    }

    /// Every currency's accounts sum to zero at and after an entry; the entrant's accounts all
    /// carry the host's currency, its old one retires with its mint empty, and the entrant's
    /// bank follows the host's (RFC 0472, ADRs 0673, 0674, 0676).
    #[test]
    fn union_entry_conserves_money_per_currency() {
        use crate::monetary::{Policy, Regime, Rule};
        let (mut sim, c, h) = entry_world(3);
        let nc = sim.world().inputs().n_countries();
        let rule = Rule {
            r_star: 0.02,
            a_pi: 0.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        };
        let w = sim.world_mut();
        *w = w.clone().with_monetary(Policy::floating(nc, rule));
        let x = w.currencies.as_ref().unwrap().of_country[c] as usize;
        w.enter_union(c, h);
        let w = sim.world();
        let cur = w.currencies.as_ref().unwrap();
        assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
        let u = cur.of_country[h];
        assert_eq!(cur.of_country[c], u);
        assert!(cur.retired[x]);
        assert_eq!(w.ledger.money_wide(cur.mint[x]), 0);
        assert_eq!(w.ledger.money_wide(cur.reserve[x]), 0);
        let owner = crate::currency::account_countries(
            w.ledger.n_accounts(),
            &w.layout.accounts,
            &w.inputs.network.gateway_country,
            &w.countries_of_holders(),
        );
        for (a, &o) in owner.iter().enumerate() {
            if o == Some(c) {
                assert_eq!(cur.of_account[a], u, "account {a}");
            }
        }
        let bank_u = cur.bank[u as usize] as usize;
        assert_eq!(
            w.monetary.as_ref().unwrap().banks[c].regime,
            Regime::Follower { anchor: bank_u }
        );
        for t in 4..=14 {
            sim.run_until(t).unwrap_or_else(|v| panic!("{v}"));
            let w = sim.world();
            let cur = w.currencies.as_ref().unwrap();
            assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0), "tick {t}");
        }
    }

    /// An entrant that leaves others in its currency keeps that currency, whose bank passes to
    /// its next country when the entrant held it (ADR 0676).
    #[test]
    fn union_entry_from_a_shared_currency_keeps_it_and_passes_its_bank() {
        let w = world().with_currencies(vec![0, 1, 1, 2]);
        let cur = w.currencies.as_ref().unwrap();
        assert_eq!(cur.bank, vec![0, 1, 3]);
        let mut w = w.clone();
        w.enter_union(1, 0);
        let cur = w.currencies.as_ref().unwrap();
        assert_eq!(cur.of_country, vec![0, 0, 1, 2]);
        assert_eq!(cur.bank, vec![0, 2, 3]);
        assert!(!cur.retired[1]);
        assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
    }

    fn floating(w: EconWorld) -> EconWorld {
        let rule = crate::monetary::Rule {
            r_star: 0.02,
            a_pi: 0.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        };
        let nc = w.inputs().n_countries();
        w.with_monetary(crate::monetary::Policy::floating(nc, rule))
    }

    /// The entrant's old regime and neutral-rate filter pass to its heir, and the banks that
    /// anchored on it re-point to the heir, so none is left following a follower (#1304 and
    /// #1307 reviews): C1's bank passes from country 1 to country 2, which floats as 1 did with
    /// 1's filter, and C2's peg on 1 moves to 2.
    #[test]
    fn union_entry_passes_the_regime_to_the_heir() {
        use crate::monetary::{Regime, policy_rates};
        let mut w = floating(world().with_currencies(vec![0, 1, 1, 2]));
        let prior = w.monetary.as_ref().unwrap().banks[1].regime;
        let peg = Regime::HardPeg {
            anchor: 1,
            fallback: match prior {
                Regime::Float(rule) => rule,
                _ => unreachable!("floating"),
            },
            defence_premium: 0.0,
        };
        let banks = &mut w.monetary.as_mut().unwrap().banks;
        banks[2].regime = Regime::Follower { anchor: 1 };
        banks[3].regime = peg;
        let mut w = hlw_world(w);
        let filters = w.monetary.as_ref().unwrap().hlw.clone();
        w.enter_union(1, 0);
        let hlw = &w.monetary.as_ref().unwrap().hlw;
        assert_eq!((&hlw[1], &hlw[2]), (&filters[2], &filters[1]));
        let banks = &w.monetary.as_ref().unwrap().banks;
        assert_eq!(banks[1].regime, Regime::Follower { anchor: 0 });
        assert_eq!(banks[2].regime, prior);
        assert!(matches!(banks[3].regime, Regime::HardPeg { anchor: 2, .. }));
        let rates = policy_rates(banks, &[0.03; 4], &[0.01; 4], &[0.0; 4]);
        assert!(rates.iter().all(|&r| r > 0.0), "{rates:?}");
    }

    /// A host whose bank anchored on the entrant takes the entrant's regime when X retires,
    /// rather than following itself, and an entrant into a host that follows another bank
    /// follows that bank (#1304 review).
    #[test]
    fn union_entry_never_leaves_a_bank_following_itself() {
        use crate::monetary::Regime;
        let mut w = floating(world().with_currencies(vec![0, 1, 2, 3]));
        let prior = w.monetary.as_ref().unwrap().banks[1].regime;
        let banks = &mut w.monetary.as_mut().unwrap().banks;
        banks[2].regime = Regime::Follower { anchor: 1 };
        banks[3].regime = Regime::Follower { anchor: 0 };
        let mut into_follower = w.clone();
        w.enter_union(1, 2);
        let banks = &w.monetary.as_ref().unwrap().banks;
        assert_eq!(banks[2].regime, prior);
        assert_eq!(banks[1].regime, Regime::Follower { anchor: 2 });
        into_follower.enter_union(1, 3);
        let banks = &into_follower.monetary.as_ref().unwrap().banks;
        assert_eq!(banks[1].regime, Regime::Follower { anchor: 0 });
        assert_eq!(banks[2].regime, Regime::Follower { anchor: 3 });
    }

    /// The E3 refresh values origin prices at their rates and a destination's buyer prices in
    /// its own currency (econ SPEC, Currencies; #1357): a currency at rate 2 whose posted
    /// prices are halved leaves every other destination's index as at unit rates and halves its
    /// own.
    #[test]
    fn price_refresh_converts_at_the_rates() {
        let unit = world().with_currencies(vec![0, 1, 2, 3]);
        let mut apart = unit.clone();
        assert!(apart.weight_price.is_empty());
        let ng = apart.inputs().n_goods();
        let of = |w: &EconWorld, i: usize| w.inputs().country_of(i);
        for i in 0..apart.inputs().n_provinces() {
            if of(&apart, i) == 1 {
                for p in &mut apart.markets.price[i * ng..(i + 1) * ng] {
                    *p *= 0.5;
                }
            }
        }
        let cur = apart.currencies.as_mut().unwrap();
        cur.e[cur.of_country[1] as usize] = 2.0;
        let (mut unit, mut apart) = (unit, apart);
        unit.refresh_price_index();
        apart.refresh_price_index();
        for i in 0..unit.inputs().n_provinces() {
            let scale = if of(&unit, i) == 1 { 0.5 } else { 1.0 };
            for c in i * ng..(i + 1) * ng {
                assert_eq!(
                    apart.price_index[c],
                    unit.price_index[c] * scale,
                    "cell {c}"
                );
            }
        }
    }

    /// A currency that retires into the numeraire hands its reserves, numeraire money, to the
    /// numeraire's financier, so the numeraire still holds none of its own and the ledger view
    /// still opens (#1304 review).
    #[test]
    fn union_entry_into_the_numeraire_keeps_its_reserves_empty() {
        let w = world().with_currencies(vec![0, 1, 2, 3]);
        let cur = w.currencies.as_ref().unwrap();
        let n = cur.numeraire;
        let host = cur.of_country.iter().position(|&k| k == n).unwrap();
        let c = (host + 1) % 4;
        let mut sim = Sim::new(
            w.with_reserves(c, 1_000),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        sim.world_mut().enter_union(c, host);
        let w = sim.world();
        let cur = w.currencies.as_ref().unwrap();
        assert_eq!(w.ledger.money_wide(cur.reserve[n as usize]), 0);
        assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
        let _ = crate::sfc::LedgerView::new(w);
        sim.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    }

    /// With every rate at 1, the expectation gain at 0 and the money anchor and monetary policy
    /// off, an entry changes no output, sales, price or wage (RFC 0472, ADRs 0673, 0675).
    #[test]
    fn union_entry_at_unit_rates_moves_nothing_real() {
        let run = |enter: bool| {
            let (mut sim, c, h) = entry_world(0);
            let w = sim.world_mut();
            w.trade.expectation_gain = 0.0;
            w.trade.anchor = None;
            assert!(w.monetary.is_none());
            sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
            if enter {
                sim.world_mut().enter_union(c, h);
            }
            sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
            sim
        };
        let (a, b) = (run(false), run(true));
        let (a, b) = (a.world(), b.world());
        assert_ne!(
            a.currencies.as_ref().unwrap().of_country,
            b.currencies.as_ref().unwrap().of_country
        );
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&a.output), bits(&b.output));
        assert_eq!(bits(&a.sales), bits(&b.sales));
        assert_eq!(bits(&a.price_index), bits(&b.price_index));
        assert_eq!(bits(&a.wage), bits(&b.wage));
    }

    /// A snapshot taken after an entry restores the merged layer, and the run from it gives the
    /// continuous run's hashes (ADR 0674).
    #[test]
    fn union_entry_snapshot_replays() {
        let (mut sim, c, h) = entry_world(3);
        sim.world_mut().enter_union(c, h);
        sim.run_until(8).unwrap_or_else(|v| panic!("{v}"));
        let bytes = canonical(sim.tick(), sim.world());
        let record = |sim: &mut Sim<EconWorld>| {
            let mut out = Vec::new();
            while sim.tick() < 16 {
                sim.step().unwrap_or_else(|v| panic!("{v}"));
                out.push(sim.state_hash());
            }
            out
        };
        let continuous = record(&mut sim);
        let (mut back, _, _) = entry_world(0);
        back.load(&bytes).unwrap();
        assert_eq!(back.world().currencies, {
            let (mut again, _, _) = entry_world(3);
            again.world_mut().enter_union(c, h);
            again.run_until(8).unwrap_or_else(|v| panic!("{v}"));
            again.world().currencies.clone()
        });
        assert_eq!(record(&mut back), continuous);
    }

    /// The cross-rate entry fixture (ADR 0715): the investment fixture with a currency per
    /// country (or, `shared`, countries 1 and 2 sharing one, country 1 entering 0's), monetary and fiscal policy, energy wedges (odd, so halving ties), the
    /// consumption rule, capital, the investment rule, the E3 money anchor and sourcing at
    /// partial adjustment on. The entrant is the first country
    /// off the numeraire and the host the next.
    fn cross_rate_world(shared: bool) -> (EconWorld, usize, usize) {
        use crate::energy_policy::{EnergyPolicy, EnergyWedges};
        let inputs = Arc::new(crate::fixture::invest_world());
        let nc = inputs.n_countries();
        let of_country = if shared {
            assert_eq!(nc, 4);
            vec![0, 1, 1, 2]
        } else {
            (0..nc as u32).collect()
        };
        let unit = MINOR_PER_UNIT as i128 / 20 + 1;
        let mut trade = TradeParams::default();
        trade.rho = trade.rho.map(|_| 0.5);
        trade.anchor = Some(ceteris_trade::PriceAnchor {
            e3: true,
            ..Default::default()
        });
        let w = floating(
            EconWorld::new(inputs, EconParams::default(), trade).with_currencies(of_country),
        )
        .with_fiscal(government(nc))
        .with_energy_policy(EnergyPolicy {
            goods: [1, 2, 7],
            countries: vec![
                EnergyWedges {
                    wedge: [unit, -unit, unit]
                };
                nc
            ],
        });
        let (np, ns) = (w.inputs().n_provinces(), w.inputs().n_goods());
        let low = (0..np * ns).map(|i| 4000 + 100 * (i % 7) as u64).collect();
        let high = (0..np * ns).map(|i| 1000 + 300 * (i % 5) as u64).collect();
        let mut grid =
            crate::wagegrid::WageGrid::new(crate::skills::SkillCes::new(1.6, 0.4), ns, low, high);
        grid.enabled = true;
        grid.skills.enabled = true;
        let mut w = w.with_wage_grid(grid);
        for s in [
            "section.consumption",
            "section.capital",
            "section.investment_rule",
        ] {
            crate::sections::switch(&mut w, s, 1.0).unwrap();
        }
        if shared {
            return (w, 1, 0);
        }
        let cur = w.currencies.as_ref().unwrap();
        let c = (0..nc)
            .find(|&c| cur.of_country[c] != cur.numeraire)
            .expect("a non-numeraire country");
        w.endow_reserves(c, 7 * MINOR_PER_UNIT as i64 + 1);
        (w, c, (c + 1) % nc)
    }

    /// At r = 2 and 1/2 an entry restates the entrant (ADRs 0712, 0713, 0715): every converted
    /// f64 level is exactly r times its value before, integer amounts exact at 2 and within half
    /// a minor unit at 1/2, the smoothed sourcing price shifted by -(theta + 1) ln r, the unit
    /// factor r; quantities and every other country's levels are unchanged, also for an entrant
    /// whose old currency carries on.
    #[test]
    fn union_entry_at_a_cross_rate_converts_the_entrant() {
        for shared in [false, true] {
            let (w, c, h) = cross_rate_world(shared);
            let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
            sim.run_until(7).unwrap_or_else(|v| panic!("{v}"));
            let base = sim.world().clone();
            let inp = Arc::clone(&base.inputs);
            let (ng, nt) = (inp.n_goods(), inp.goods.traded);
            let mine = |i: usize| inp.country_of(i) == c;
            let ent = |e: usize| mine(inp.enterprises.province[e] as usize);
            let pop = |k: usize| mine(inp.pops.province[k] as usize);
            let owner = crate::currency::account_countries(
                base.ledger.n_accounts(),
                &base.layout.accounts,
                &base.inputs.network.gateway_country,
                &base.countries_of_holders(),
            );
            let near = |a: i128, b: i128, r: f64| {
                if r == 2.0 {
                    a == 2 * b
                } else {
                    (a as f64 - b as f64 * r).abs() <= 0.5
                }
            };
            let g = base.fiscal.as_ref().unwrap();
            assert!(
                g.fiscal[c].instruments.iter().any(|x| x.base != 0),
                "{:?}",
                g.fiscal[c].instruments
            );
            for r in [2.0, 0.5] {
                let mut before = base.clone();
                before.fiscal.as_mut().unwrap().one_off[c] = 3;
                let cur = before.currencies.as_mut().unwrap();
                let (x, u) = (cur.of_country[c] as usize, cur.of_country[h] as usize);
                if x as u32 == cur.numeraire {
                    cur.e[u] = cur.e[x] / r;
                } else {
                    cur.e[x] = r * cur.e[u];
                }
                let mut after = before.clone();
                after.enter_union(c, h);
                let ln_r = libm::log(r);
                for i in 0..inp.n_provinces() {
                    let s = if mine(i) { r } else { 1.0 };
                    for cell in i * ng..(i + 1) * ng {
                        assert_eq!(after.markets.price[cell], before.markets.price[cell] * s);
                        assert_eq!(after.price_index[cell], before.price_index[cell] * s);
                        let g = cell % ng;
                        if g < nt && mine(i) {
                            let shift = (after.kernel.theta(g) + 1.0) * ln_r;
                            assert_eq!(after.smooth[cell], before.smooth[cell] - shift);
                        } else if g < nt {
                            assert_eq!(after.smooth[cell], before.smooth[cell]);
                        }
                        let (a, b) = (
                            after.anchor_chain.as_ref().unwrap(),
                            before.anchor_chain.as_ref().unwrap(),
                        );
                        assert_eq!(a.price[cell], b.price[cell] * s);
                    }
                    assert_eq!(after.wage[i], before.wage[i] * s);
                    let (ga, gb) = (
                        &after.wage_grid.as_ref().unwrap().wage,
                        &before.wage_grid.as_ref().unwrap().wage,
                    );
                    let per = ga.len() / inp.n_provinces();
                    for j in i * per..(i + 1) * per {
                        assert_eq!(ga[j], gb[j] * s);
                    }
                }
                let (ca, cb) = (
                    after.consumption.as_ref().unwrap(),
                    before.consumption.as_ref().unwrap(),
                );
                for k in 0..inp.n_pops() {
                    let s = if pop(k) { r } else { 1.0 };
                    assert_eq!(after.income[k], before.income[k] * s);
                    assert_eq!(ca.expected[k], cb.expected[k] * s);
                    assert!(near(i128::from(ca.after[k]), i128::from(cb.after[k]), s));
                    assert_eq!(after.employed[k], before.employed[k]);
                }
                let (ra, rb) = (
                    after.capital.as_ref().unwrap().rule.as_ref().unwrap(),
                    before.capital.as_ref().unwrap().rule.as_ref().unwrap(),
                );
                for e in 0..inp.n_enterprises() {
                    let s = if ent(e) { r } else { 1.0 };
                    assert_eq!(after.sales[e], before.sales[e] * s);
                    assert_eq!(after.profit[e], before.profit[e] * s);
                    assert_eq!(after.output[e], before.output[e]);
                    assert_eq!(after.employment[e], before.employment[e]);
                    assert_eq!(ra.sums(e), rb.sums(e).map(|v| v * s));
                }
                let (pa, pb) = (
                    after.monetary.as_ref().unwrap(),
                    before.monetary.as_ref().unwrap(),
                );
                for k in 0..inp.n_countries() {
                    let s = if k == c { r } else { 1.0 };
                    assert_eq!(pa.level[k], pb.level[k] * s);
                    assert_eq!(pa.year_level[k], pb.year_level[k] * s);
                    let (fa, fb) = (
                        &after.fiscal.as_ref().unwrap().fiscal[k],
                        &before.fiscal.as_ref().unwrap().fiscal[k],
                    );
                    for (a, b) in fa.instruments.iter().zip(&fb.instruments) {
                        assert!(near(a.base, b.base, s), "{} {}", a.base, b.base);
                    }
                    let (ea, eb) = (
                        after.energy.as_ref().unwrap().countries[k].wedge,
                        before.energy.as_ref().unwrap().countries[k].wedge,
                    );
                    for (a, b) in ea.iter().zip(&eb) {
                        assert!(near(*a, *b, s), "{a} {b}");
                    }
                    let (fa, fb) = (
                        after.fiscal.as_ref().unwrap(),
                        before.fiscal.as_ref().unwrap(),
                    );
                    assert!(near(
                        i128::from(fa.one_off[k]),
                        i128::from(fb.one_off[k]),
                        s
                    ));
                    let unit = after.currencies.as_ref().unwrap().unit[k];
                    assert_eq!(unit, s);
                }
                let (ca, cb) = (
                    after.currencies.as_ref().unwrap(),
                    before.currencies.as_ref().unwrap(),
                );
                if ca.retired[x] {
                    let held = |w: &EconWorld, a| w.ledger.money_wide(a);
                    let moved = held(&before, cb.reserve[x]);
                    assert!(moved > 0);
                    assert_eq!(held(&after, ca.reserve[x]), 0);
                    if u as u32 == cb.numeraire {
                        let got = cb
                            .convert_wide(x, u, held(&before, cb.financier[x]))
                            .unwrap();
                        assert_eq!(
                            held(&after, ca.financier[u]),
                            held(&before, cb.financier[u]) + got + moved
                        );
                    } else {
                        assert_eq!(
                            held(&after, ca.reserve[u]),
                            held(&before, cb.reserve[u]) + moved
                        );
                    }
                }
                for (a, o) in owner.iter().enumerate() {
                    if *o == Some(c) {
                        let id = AccountId(a as u32);
                        let (m, n) = (after.ledger.money_wide(id), before.ledger.money_wide(id));
                        assert!(near(m, n, r), "account {a}: {m} {n}");
                    }
                }
            }
        }
    }

    /// An entry whose rates are not finite and positive, or whose converted balances would leave
    /// their range, is refused before anything changes (#1366).
    #[test]
    fn union_entry_out_of_range_is_refused_and_changes_nothing() {
        use ceteris_run::{Edit, EditKind, EditOp, EditSource};
        let (w, c, h) = cross_rate_world(false);
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(7).unwrap_or_else(|v| panic!("{v}"));
        let target = format!("currency_union.{c}.{h}");
        let edit = Edit {
            tick: 7,
            source: EditSource::Replay,
            god: false,
            kind: EditKind::Policy,
            target: target.clone(),
            value: 1.0,
            op: EditOp::Set,
            query: None,
        };
        assert!(sim.world().union_entry_fits(c, h));
        for scale in [1e300, f64::INFINITY, f64::NAN, 0.0] {
            let mut w = sim.world().clone();
            let cur = w.currencies.as_mut().unwrap();
            let (x, u) = (cur.of_country[c] as usize, cur.of_country[h] as usize);
            cur.e[x] = scale * cur.e[u];
            let before = canonical(7, &w);
            assert!(!w.union_entry_fits(c, h), "{scale}");
            assert_eq!(
                crate::edit::apply_edit(&mut w, &edit),
                Err(crate::edit::EditError::OutOfRange(target.clone())),
                "{scale}"
            );
            assert_eq!(canonical(7, &w), before, "{scale}");
        }
    }

    /// Redenominates country `c`'s own currency by `k` (ADR 0715's fixture): its local levels,
    /// its currency's balances and the currency's levels times `k`, its rate over `k`.
    fn redenominate(w: &mut EconWorld, c: usize, k: f64) {
        w.restate_local(c, k, 1.0);
        let cur = w.currencies.as_mut().unwrap();
        let x = cur.of_country[c] as usize;
        assert_eq!(
            cur.of_country.iter().filter(|&&q| q as usize == x).count(),
            1
        );
        for a in 0..w.ledger.n_accounts() {
            let id = AccountId(a as u32);
            if cur.of_account[a] as usize == x && id != cur.mint[x] && w.ledger.is_open(id) {
                let b = w.ledger.money_wide(id);
                let add = crate::exact::scale(b, k, 1.0).unwrap() - b;
                crate::fx::move_wide(&mut w.ledger, MINT, cur.mint[x], id, add);
            }
        }
        for v in [
            &mut cur.price_level,
            &mut cur.base_index,
            &mut cur.chain_level,
            &mut cur.base_money,
        ] {
            if let Some(l) = v.get_mut(x) {
                *l *= k;
            }
        }
        cur.e[x] /= k;
        cur.m[x] /= k;
    }

    /// Redenomination is neutral across an entry (ADR 0715): the fixture with its entrant
    /// redenominated by 2 at tick 0 and its rate at 1/2, rates held, follows the unconverted
    /// fixture over ticks 1 to 48 across an entry into the host's union at tick 24 (cross rate
    /// 1/2 against 1): every country's quantities and numeraire values agree within 1e-4
    /// relative, the tolerance fixed in advance.
    #[test]
    fn redenomination_is_neutral_across_an_entry() {
        const TOLERANCE: f64 = 1e-4;
        let run = |k: f64| {
            let (mut w, c, h) = cross_rate_world(false);
            if k != 1.0 {
                redenominate(&mut w, c, k);
            }
            let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
            let mut out = Vec::new();
            while sim.tick() < 48 {
                if sim.tick() == 24 {
                    sim.world_mut().enter_union(c, h);
                }
                sim.step().unwrap_or_else(|v| panic!("{v}"));
                out.push(observe(sim.world()));
            }
            out
        };
        fn observe(w: &EconWorld) -> Vec<(&'static str, Vec<f64>)> {
            let inp = w.inputs();
            let cur = w.currencies.as_ref().unwrap();
            let rate = |k: usize| cur.e[cur.of_country[k] as usize];
            let at = |i: usize| rate(inp.country_of(i));
            let ng = inp.n_goods();
            let ent = |e: usize| at(inp.enterprises.province[e] as usize);
            let pop = |k: usize| at(inp.pops.province[k] as usize);
            vec![
                ("output", w.output.clone()),
                ("employment", w.employment.clone()),
                ("employed", w.employed.clone()),
                (
                    "price",
                    (0..w.markets.price.len())
                        .map(|j| w.markets.price[j] * at(j / ng))
                        .collect(),
                ),
                (
                    "price_index",
                    (0..w.price_index.len())
                        .map(|j| w.price_index[j] * at(j / ng))
                        .collect(),
                ),
                (
                    "wage",
                    w.wage.iter().enumerate().map(|(i, &v)| v * at(i)).collect(),
                ),
                (
                    "wage_grid",
                    w.wage_grid.as_ref().map_or_else(Vec::new, |g| {
                        let per = g.wage.len() / inp.n_provinces();
                        g.wage
                            .iter()
                            .enumerate()
                            .map(|(j, &v)| v * at(j / per))
                            .collect()
                    }),
                ),
                (
                    "sales",
                    w.sales
                        .iter()
                        .enumerate()
                        .map(|(e, &v)| v * ent(e))
                        .collect(),
                ),
                (
                    "income",
                    w.income
                        .iter()
                        .enumerate()
                        .map(|(k, &v)| v * pop(k))
                        .collect(),
                ),
                (
                    "ledger",
                    (0..w.ledger.n_accounts())
                        .map(|a| {
                            let b = w.ledger.money_wide(AccountId(a as u32));
                            b as f64 * cur.e[cur.of_account[a] as usize]
                        })
                        .collect(),
                ),
            ]
        }
        let (a, b) = (run(1.0), run(2.0));
        let mut worst = (0.0f64, "", 0, 0);
        for (t, (a, b)) in a.iter().zip(&b).enumerate() {
            for ((name, a), (_, b)) in a.iter().zip(b) {
                for (j, (&x, &y)) in a.iter().zip(b).enumerate() {
                    let gap = if x == y {
                        0.0
                    } else if x.is_finite() && y.is_finite() {
                        (x - y).abs() / x.abs().max(y.abs()).max(f64::MIN_POSITIVE)
                    } else {
                        f64::INFINITY
                    };
                    if gap > worst.0 {
                        worst = (gap, name, t + 1, j);
                    }
                }
            }
        }
        assert!(worst.0 <= TOLERANCE, "{worst:?}");
    }

    /// RFC 0498 D3: after an entry at cross rate r the host currency's scale is its own output
    /// plus the entrant's at r, and the next rate uses it. Gamma_c fixed when the rule opened
    /// kept the host's output alone.
    #[test]
    fn a_union_entry_scales_p184_by_the_unions_output() {
        for r in [1.0, 2.0] {
            let (mut sim, c, _) = entry_world(3);
            let w = sim.world_mut();
            w.open_fx(1.0, 12.0).unwrap();
            let cur = w.currencies.as_mut().unwrap();
            let x = cur.of_country[c] as usize;
            let h = (0..cur.of_country.len())
                .find(|&k| k != c && cur.of_country[k] != cur.numeraire)
                .expect("a host off the numeraire");
            let u = cur.of_country[h] as usize;
            cur.e[x] = r;
            let before = crate::fx::nominal_output(w);
            w.enter_union(c, h);
            let after = crate::fx::nominal_output(w);
            let want = before[u] + before[x] * r;
            assert!((after[u] - want).abs() <= 1e-12 * want, "{r}: {after:?}");
            assert_eq!(after[x], 0.0);
            let cur = w.currencies.as_ref().unwrap();
            let (fin, mint, m) = (cur.financier[u], cur.mint[u], cur.m[u]);
            let q = w.ledger.money_wide(fin);
            let short = (0.2 * want * MINOR_PER_UNIT).round() as i128;
            crate::fx::move_wide(&mut w.ledger, MINT, fin, mint, short + q);
            crate::fx::step(w);
            let e = w.currencies.as_ref().unwrap().e[u];
            let want = m * libm::exp(0.2);
            assert!((e - want).abs() <= 1e-9 * want, "{r}: {e} {want}");
        }
    }

    /// A retired currency has no area: its index is NaN and its pi^e and last index stay as
    /// they were; an area with no observation keeps its last index (#1300 review).
    #[test]
    fn an_area_with_no_observation_keeps_its_expectation() {
        let (mut sim, c, h) = entry_world(3);
        let x = sim.world().currencies.as_ref().unwrap().of_country[c] as usize;
        sim.world_mut().enter_union(c, h);
        let last = sim.world().currencies.as_ref().unwrap().price_level[x];
        assert!(sim.world().area_price_index()[x].is_nan());
        sim.run_until(8).unwrap_or_else(|v| panic!("{v}"));
        let cur = sim.world().currencies.as_ref().unwrap();
        assert_eq!(cur.expected_inflation[x], 0.0);
        assert_eq!(cur.price_level[x].to_bits(), last.to_bits());
        assert!(cur.expected_inflation.iter().all(|p| p.is_finite()));
        let mut level = vec![1.0, 2.0];
        keep_observed(&mut level, &[3.0, f64::NAN]);
        assert_eq!(level, vec![3.0, 2.0]);
    }

    /// An area's expected inflation moves only with its own index, at the gain P45; a pegged
    /// area, and one following a pegged area, takes its anchor's (RFC 0398, ADRs 0484, 0485).
    #[test]
    fn area_expectations_follow_their_own_index_and_pegs_their_anchor() {
        use crate::monetary::{Policy, Regime, Rule};
        let rule = Rule {
            r_star: 0.02,
            a_pi: 0.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        };
        let w = world();
        let nc = w.inputs().n_countries();
        assert_eq!(nc, 4);
        let mut policy = Policy::floating(nc, rule);
        policy.banks[2].regime = Regime::HardPeg {
            anchor: 0,
            fallback: rule,
            defence_premium: 0.0,
        };
        policy.banks[3].regime = Regime::Follower { anchor: 2 };
        let mut w = w.with_currencies(vec![0, 1, 2, 3]).with_monetary(policy);
        let g = w.trade.expectation_gain;
        let ng = w.inputs().n_goods();
        let lift = |w: &mut EconWorld, country: usize, by: f64| {
            let inp = Arc::clone(&w.inputs);
            for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == country) {
                for p in &mut w.price_index[i * ng..(i + 1) * ng] {
                    *p *= by;
                }
            }
        };
        let pi = |w: &EconWorld| w.currencies.as_ref().unwrap().expected_inflation.clone();

        let before = w.area_price_index();
        lift(&mut w, 0, 1.02);
        let after = w.area_price_index();
        w.update_expectation();
        let want = g * libm::log(after[0] / before[0]);
        assert!(want > 0.0);
        assert_eq!(pi(&w), vec![want, 0.0, want, want]);

        lift(&mut w, 1, 0.99);
        let moved = w.area_price_index();
        w.update_expectation();
        let one = g * libm::log(moved[1] / after[1]);
        let zero = want + g * (0.0 - want);
        assert_eq!(pi(&w), vec![zero, one, zero, zero]);
        let in_3 = (0..w.inputs().n_provinces())
            .find(|&i| w.inputs().country_of(i) == 3)
            .expect("a province");
        assert_eq!(w.expected_inflation_at(in_3), zero);
    }

    #[test]
    fn state_cells_off_adds_nothing_to_the_snapshot() {
        let a = canonical(12, &world());
        let mut w = world();
        w.state_cells = None;
        assert_eq!(canonical(12, &w), a);
    }

    #[test]
    fn energy_off_adds_nothing_to_the_snapshot() {
        let a = canonical(12, &world());
        let mut w = world();
        w.energy = None;
        assert_eq!(canonical(12, &w), a);
    }

    #[test]
    fn fiscal_off_adds_nothing_to_the_snapshot() {
        let a = canonical(12, &world());
        let mut w = world();
        w.fiscal = None;
        assert_eq!(canonical(12, &w), a);
    }

    #[test]
    fn monetary_off_adds_nothing_to_the_snapshot() {
        let a = canonical(12, &world());
        let mut w = world();
        w.monetary = None;
        assert_eq!(canonical(12, &w), a);
    }

    #[test]
    fn wage_grid_off_adds_nothing_to_the_snapshot() {
        let a = canonical(12, &world());
        let mut w = world();
        w.wage_grid = None;
        assert_eq!(canonical(12, &w), a);
    }

    #[test]
    fn migration_off_leaves_the_population_run_unchanged() {
        let mut on = migration_sim(u64::MAX);
        on.world_mut().migration = None;
        let mut off = population_sim();
        on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(on.state_hash(), off.state_hash());
    }

    /// Every switched-on module forks and threads like the status quo (ADR 0097): a seek back
    /// to tick 14 restores the tick-12 snapshot and replays to the hashes of the continuous run
    /// at every tick, and 1 and 4 threads give the same hashes.
    #[test]
    fn switched_on_modules_replay_from_a_snapshot_at_any_thread_count() {
        use crate::energy_policy::{EnergyPolicy, EnergyWedges};
        let base = world();
        let (nc, n_ent) = (base.inputs().n_countries(), base.inputs().n_enterprises());
        let invest = invest_world();
        let capital = {
            let mut w = invest.clone();
            w.open_capital(2, 4.0, 0.01, 1);
            w.capital.unwrap()
        };
        let energy = EnergyPolicy {
            goods: [1, 2, 7],
            countries: vec![EnergyWedges { wedge: [3, -2, 1] }; nc],
        };
        let cells = crate::state_cells::StateCells {
            share: vec![0.4; n_ent],
        };
        let monetary = monetary_sim().world().clone();
        let worlds: Vec<(&str, EconWorld)> = vec![
            ("population", population_sim().world().clone()),
            ("disease", disease_sim(0.002).world().clone()),
            ("migration", migration_sim(50).world().clone()),
            ("settlement", settlement_sim().world().clone()),
            ("wage grid", wage_grid_sim(true).world().clone()),
            ("hazards", hazard_sim(1.0).world().clone()),
            ("fiscal", monetary.clone().with_fiscal(government(nc))),
            ("hlw", hlw_world(monetary.clone())),
            ("energy", fiscal_world().with_energy_policy(energy.clone())),
            (
                "state cells",
                fiscal_world().with_state_cells(cells.clone()),
            ),
            ("capital", invest.clone().with_capital(capital.clone())),
            (
                "capital in production",
                invest.clone().with_capital({
                    let mut c = capital.clone();
                    c.order.iter_mut().for_each(|o| *o *= 3.0);
                    c
                }),
            ),
            (
                "all",
                migration_sim(50)
                    .world()
                    .clone()
                    .with_monetary(monetary.monetary.clone().unwrap())
                    .with_fiscal(government(nc))
                    .with_energy_policy(energy)
                    .with_state_cells(cells)
                    .with_capital(capital),
            ),
        ];
        let hashes = |w: &EconWorld, threads: usize, from: Option<u32>| {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            pool.install(|| {
                let mut sim = Sim::new(w.clone(), crate::systems::schedule(), crate::systems::SEED);
                let record = |sim: &mut Sim<EconWorld>| {
                    let mut out = Vec::new();
                    while sim.tick() < 40 {
                        sim.step().unwrap_or_else(|v| panic!("{v}"));
                        out.push((sim.tick(), sim.state_hash()));
                    }
                    out
                };
                let continuous = record(&mut sim);
                match from {
                    Some(t) => {
                        sim.seek(t).unwrap();
                        record(&mut sim)
                    }
                    None => continuous,
                }
            })
        };
        for (name, w) in &worlds {
            let continuous = hashes(w, 4, None);
            assert_eq!(hashes(w, 1, None), continuous, "{name}: 1 thread");
            let replayed = hashes(w, 4, Some(14));
            assert_eq!(
                replayed[..],
                continuous[14..],
                "{name}: replay from tick 14"
            );
        }
    }

    #[test]
    fn restore_rejects_invalid_sourcing_state() {
        let mut w = world();
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        let cell = (0..w.markets.price.len())
            .find(|&cell| cell % ng < nt && w.markets.active[cell])
            .unwrap();
        let rejects = |w: &EconWorld, field: &str| {
            let bytes = canonical(12, w);
            let err = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap_err();
            assert!(err.to_string().contains(field), "{err}");
        };
        let posted = w.markets.price[cell];
        for price in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            w.markets.price[cell] = price;
            rejects(&w, "active traded market price");
        }
        w.markets.price[cell] = posted;
        let rates = w.trade.rho;
        for rate in [-0.1, 0.0, 1.1, f64::NAN, f64::INFINITY] {
            w.trade.rho[0] = rate;
            rejects(&w, "short-run adjustment rate");
        }
        w.trade.rho = rates.map(|_| 0.5);
        w.advance_smoothing();
        for smooth in [f64::NAN, f64::NEG_INFINITY, f64::MAX] {
            w.smooth[cell] = smooth;
            rejects(&w, "smoothed price");
        }
    }

    #[test]
    fn encode_restore_round_trip() {
        let mut w = world();
        // move every kind of dynamic state off the data state
        w.wage[3] = 1.7;
        w.employment[5] *= 0.9;
        w.employed[2] *= 0.95;
        w.income[1] = 12.5;
        w.output[4] = 3.0;
        w.sales[4] = 2.0;
        w.profit[4] = -1.0;
        w.markets.price[17] = 0.8;
        w.markets.demand[17] = 4.0;
        w.pipeline.push(3, 7, 2, 0.5);
        w.price_index[4] = 0.75;
        w.expected_inflation = 0.004;
        w.price_level = 1.3;
        w.wage_clip_ticks[2] = 5;
        w.markets.clip_ticks[17] = 3;
        let (bytes, back) = round_trip(&w);
        assert_eq!(canonical(12, &back), bytes);
        assert!(Arc::ptr_eq(&back.inputs, &w.inputs));
        assert!(Arc::ptr_eq(&back.kernel, &w.kernel));
        assert_eq!(back.wage, w.wage);
        assert_eq!(back.pipeline, w.pipeline);
        assert_eq!(back.price_index, w.price_index);
        assert_eq!(back.expected_inflation, w.expected_inflation);
        assert_eq!(back.price_level, w.price_level);
        assert_eq!(back.wage_clip_ticks, w.wage_clip_ticks);
        assert_eq!(back.markets.clip_ticks, w.markets.clip_ticks);
    }

    fn slow_world(rho: f64) -> EconWorld {
        let trade = TradeParams {
            rho: [rho; ceteris_trade::N_CLASSES],
            ..TradeParams::default()
        };
        EconWorld::new(Arc::new(small_world()), EconParams::default(), trade)
    }

    fn tariffs_up(w: &mut EconWorld) {
        let mut wedges = w.inputs().wedges.clone();
        wedges.tariff.iter_mut().for_each(|t| *t = 0.25);
        w.set_wedges(wedges);
    }

    /// ADR 0027: a settled lagged kernel is its target bit for bit, so at any rho the steady
    /// state and every tick without a policy change equal the instant path's.
    #[test]
    fn lagged_kernel_without_a_change_equals_instant() {
        let mut slow = slow_world(0.1);
        let mut fast = world();
        for _ in 0..3 {
            slow.advance_kernel();
        }
        assert_eq!(slow.kernel().crossing_k(), fast.kernel().crossing_k());
        assert_eq!(slow.kernel().crossing_k(), slow.target.crossing_k());
        fast.advance_kernel();
    }

    /// `inv_loss inv_duty` of every crossing, in the order of [`Kernel::crossing_k`].
    fn per_unit(k: &Kernel) -> Vec<f64> {
        (0..k.n_goods())
            .filter_map(|g| k.try_good(g))
            .flat_map(|gk| gk.crossings.entries.iter().map(|e| e.inv_loss * e.inv_duty))
            .collect()
    }

    /// ADRs 0027 and 0633, closed form: a tariff edit keeps each crossing's quantity weight
    /// `Q = k inv_loss inv_duty`, so its k becomes `K0 (1 + t)` at once, and at tick n it is
    /// `ln K* + (1 - rho)^n (ln K0' - ln K*)` from that `K0'`; the other crossing fields follow
    /// at once.
    #[test]
    fn tariff_edit_moves_crossings_along_the_closed_form() {
        let rho = 0.2;
        let mut w = slow_world(rho);
        let k0 = w.kernel().crossing_k();
        let unit0 = per_unit(w.kernel());
        tariffs_up(&mut w);
        let unit1 = per_unit(&w.target);
        assert!(
            unit0.iter().zip(&unit1).any(|(a, b)| a != b),
            "the edit moves some duty"
        );
        let before: Vec<f64> = k0
            .iter()
            .zip(unit0.iter().zip(&unit1))
            .map(|(&k, (&a, &b))| if k > 0.0 { k * a / b } else { k })
            .collect();
        for (&k, &want) in w.kernel().crossing_k().iter().zip(&before) {
            assert!(
                (k - want).abs() <= 1e-12 * want.abs(),
                "the quantity weight holds through the edit: {k} vs {want}"
            );
        }
        let target = w.target.crossing_k();
        assert!(
            before.iter().zip(&target).any(|(a, b)| a != b),
            "the edit moves some k"
        );
        let duty = w.target.good(6).crossings.row(6)[0].inv_duty;
        assert_eq!(w.kernel().good(6).crossings.row(6)[0].inv_duty, duty);
        for n in 1..=6 {
            w.advance_kernel();
            let decay = (1.0 - rho).powi(n);
            for ((&k, &kb), &kt) in w.kernel().crossing_k().iter().zip(&before).zip(&target) {
                if kb > 0.0 && kt > 0.0 {
                    let want = kt.ln() + decay * (kb.ln() - kt.ln());
                    assert!(
                        (k.ln() - want).abs() < 1e-9,
                        "tick {n}: {} vs {want}",
                        k.ln()
                    );
                }
            }
        }
        for _ in 0..400 {
            w.advance_kernel();
        }
        assert_eq!(
            w.kernel().crossing_k(),
            target,
            "settles on the target exactly"
        );
    }

    fn price_index_at(k: &Kernel, g: usize, d: usize) -> f64 {
        let np = k.n_provinces();
        let mut out = Sourced::new();
        ceteris_trade::source(
            k,
            g,
            &vec![1.0; np],
            &vec![true; np],
            &vec![1.0; np],
            &vec![[1.0, 0.0]; np],
            &mut out,
        );
        out.price_index[d]
    }

    /// ADRs 0027 and 0633, the elasticity path: with every border at one tariff the foreign
    /// part of a destination's access through the lagged kernel scales with
    /// `f = ((1 + t1) / (1 + t0))^-theta` at the target, and at tick n by
    /// `(1 + t1)^(1 - (theta + 1) s)` with `s = 1 - (1 - rho)^n`: up by the duty while the
    /// quantities hold, then down to f, so the ex-tariff response is `(theta + 1) s`.
    #[test]
    fn tariff_elasticity_path_matches_closed_form() {
        let (rho, g, d) = (0.25, 0, 0);
        let mut w = slow_world(rho);
        let flat = |w: &mut EconWorld, t: f32| {
            let mut wedges = w.inputs().wedges.clone();
            wedges.tariff.iter_mut().for_each(|x| *x = t);
            w.set_wedges(wedges);
        };
        flat(&mut w, 0.0);
        for _ in 0..400 {
            w.advance_kernel();
        }
        let theta = w.kernel().theta(g);
        let phi0 = price_index_at(w.kernel(), g, d).powf(-theta);
        flat(&mut w, 0.25);
        let phi_end = price_index_at(&w.target, g, d).powf(-theta);
        let f = 1.25f64.powf(-theta);
        // phi = home + abroad f^s: two points fix both parts
        let abroad = (phi0 - phi_end) / (1.0 - f);
        let home = phi0 - abroad;
        assert!(abroad > 0.0 && home > 0.0, "home {home} abroad {abroad}");
        for n in 1..=8 {
            w.advance_kernel();
            let s = 1.0 - (1.0 - rho).powi(n);
            let want = home + abroad * 1.25f64.powf(1.0 - (theta + 1.0) * s);
            let got = price_index_at(w.kernel(), g, d).powf(-theta);
            assert!((got / want - 1.0).abs() < 1e-9, "tick {n}: {got} vs {want}");
        }
    }

    /// ADR 0634: under S12 the buyer pays the target kernel's price index at the posted
    /// prices, so a tariff reaches it at once while sourcing lags.
    #[test]
    fn sticky_buyer_price_is_the_targets_from_the_first_tick() {
        let (mut slow, mut fast) = (slow_world(0.2), world());
        tariffs_up(&mut slow);
        tariffs_up(&mut fast);
        slow.advance_kernel();
        fast.advance_kernel();
        assert_ne!(
            slow.kernel().crossing_k(),
            slow.target.crossing_k(),
            "sourcing lags"
        );
        slow.refresh_price_index();
        fast.refresh_price_index();
        assert_eq!(slow.price_index, fast.price_index);
    }

    /// Sticky sourcing keeps every invariant while a tariff is phased in, and settles on the
    /// target's prices.
    #[test]
    fn sticky_sourcing_runs_through_a_tariff_edit() {
        let trade = TradeParams {
            rho: [0.2; ceteris_trade::N_CLASSES],
            ..TradeParams::default()
        };
        let mut sim = EconWorld::sim(Arc::new(small_world()), EconParams::default(), trade);
        sim.run_until(6).unwrap_or_else(|v| panic!("{v}"));
        let mut wedges = sim.world_mut().inputs().wedges.clone();
        wedges.tariff.iter_mut().for_each(|x| *x = 0.25);
        sim.world_mut().set_wedges(wedges);
        sim.run_until(200).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world_mut();
        assert_eq!(w.kernel().crossing_k(), w.target.crossing_k());
        assert!(!w.smooth.is_empty());
    }

    /// The smoothed prices are snapshot state; the prices the shares read follow from them.
    #[test]
    fn smoothed_prices_round_trip() {
        let trade = TradeParams {
            rho: [0.2; ceteris_trade::N_CLASSES],
            ..TradeParams::default()
        };
        let mut sim = EconWorld::sim(Arc::new(small_world()), EconParams::default(), trade);
        sim.run_until(10).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world_mut();
        assert!(
            w.weight_price
                .iter()
                .zip(&w.markets.price)
                .any(|(a, b)| a != b)
        );
        let (bytes, mut back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.smooth, w.smooth);
        // the next tick start rebuilds the prices of the shares from the state
        w.advance_kernel();
        back.advance_kernel();
        assert_eq!(back.weight_price, w.weight_price);
    }

    /// `small_world` with competitive storage at the approved values and market elasticities
    /// `e` at every cell, as a calibration leaves them, and its trade parameters with the
    /// storage switch at agriculture's shock (ADR 0536) when `re` holds.
    fn stored(e: f64, re: bool) -> (EconInputs, TradeParams) {
        let mut inp = small_world();
        inp.storage = true;
        // the elasticities below stand for a calibration under the switch (RFC 0419 D7)
        inp.re_storage = re;
        inp.supply_shock_sigma = Some(vec![0.0727; N_GOODS]);
        let n = inp.n_provinces() * inp.n_goods();
        inp.market_elasticity = Some(MarketElasticity {
            demand: vec![e; n],
            supply: vec![1.0; n],
            limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
            blocks: None,
        });
        let trade = inp.trade_params();
        assert_eq!(trade.re_storage.is_some(), re);
        (inp, trade)
    }

    /// ADR 0542: with the switch off nothing of it is encoded, so the snapshot is the switch-on
    /// snapshot less the switch's parameters and normal supplies, and the digest is the status
    /// quo's; the goldens, unchanged, show the run is.
    #[test]
    fn re_storage_off_equals_status_quo() {
        let (inp_off, off) = stored(0.6, false);
        let (inp_on, on) = stored(0.6, true);
        let w_off = EconWorld::new(Arc::new(inp_off), EconParams::default(), off.clone());
        let w_on = EconWorld::new(Arc::new(inp_on), EconParams::default(), on.clone());
        assert!(w_off.markets.re.is_none());
        assert_ne!(w_on.digest, w_off.digest);
        let mut e = Encoder::default();
        encode_re_storage(&mut e, on.re_storage.as_ref().unwrap());
        e.f64s(&w_on.markets.re.as_ref().unwrap().normal);
        let extra = e.into_bytes().len();
        assert_eq!(
            canonical(12, &w_on).len(),
            canonical(12, &w_off).len() + extra
        );
    }

    /// RFC 0419: a world under the switch keeps every invariant for 36 ticks off its data state,
    /// orders other stocks than without it, and its normal supplies are snapshot state.
    #[test]
    fn re_storage_runs_and_round_trips() {
        let run = |re| {
            let (inp, trade) = stored(0.6, re);
            let mut sim = EconWorld::sim(Arc::new(inp), EconParams::default(), trade);
            sim.run_until(36).unwrap_or_else(|v| panic!("{v}"));
            sim
        };
        let mut sim = run(true);
        let off = run(false);
        let w = sim.world_mut();
        let re = w.markets.re.clone().unwrap();
        let stored: Vec<usize> = (0..re.cells.len())
            .filter(|&i| re.cells[i].is_some())
            .collect();
        assert!(!stored.is_empty());
        assert!(stored.iter().all(|&i| re.normal[i] > 0.0));
        assert!(
            stored
                .iter()
                .any(|&i| w.markets.storage[i] != off.world().markets.storage[i])
        );
        let (bytes, back) = round_trip(w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.markets.re, w.markets.re);
    }

    /// RFC 0419 (ADR 0541): under the switch a stored market's price gain is at its loop's J,
    /// E rho R + a eta eps / (2 - eta), and every other market's is the status quo's.
    #[test]
    fn re_storage_price_gains_carry_the_loop() {
        let (inp, on) = stored(0.6, true);
        let (_, off) = stored(0.6, false);
        let params = EconParams::default();
        let cells = re_cells(&inp, &on).unwrap();
        let k_on = price_gains(&inp, &params, &on, Some(&cells));
        let k_off = price_gains(&inp, &params, &off, None);
        let ng = inp.n_goods();
        let mut stored = 0;
        for (i, cell) in cells.iter().enumerate() {
            match cell {
                Some(c) => {
                    let lp = on.re_loop(i % ng, c.steady);
                    let j = 0.6 * lp.demand + lp.supply * params.eta / (2.0 - params.eta);
                    assert_eq!(k_on[i], on.price_gain(j), "cell {i}");
                    stored += 1;
                }
                None if !on.stores(i % ng) => assert_eq!(k_on[i], k_off[i], "cell {i}"),
                None => {}
            }
        }
        assert!(stored > 0);
    }

    /// ADR 0535: the switch reads the calibration's elasticities, so inputs without them refuse.
    #[test]
    #[should_panic(expected = "the storage switch reads the calibration's market elasticities")]
    fn re_storage_refuses_inputs_without_elasticities() {
        let (mut inp, trade) = stored(0.6, true);
        inp.market_elasticity = None;
        EconWorld::new(Arc::new(inp), EconParams::default(), trade);
    }

    /// Lagged crossings are snapshot state.
    #[test]
    fn lagged_kernel_round_trips() {
        let mut w = slow_world(0.2);
        tariffs_up(&mut w);
        w.advance_kernel();
        assert_ne!(w.kernel().crossing_k(), w.target.crossing_k());
        let (bytes, back) = round_trip(&w);
        assert_eq!(canonical(12, &back), bytes);
        assert_eq!(back.kernel().crossing_k(), w.kernel().crossing_k());
        assert_eq!(back.target.crossing_k(), w.target.crossing_k());
    }

    /// Parameters are snapshot state: a world under other parameters restores a snapshot
    /// under the snapshot's, its kernel and layout rebuilt.
    #[test]
    fn restore_takes_the_snapshots_parameters() {
        let w = world();
        let bytes = canonical(0, &w);
        let others = [
            (
                EconParams {
                    write_off_months: 6.0,
                    ..EconParams::default()
                },
                TradeParams::default(),
            ),
            (
                EconParams::default(),
                TradeParams {
                    c_max: 0.2,
                    ..TradeParams::default()
                },
            ),
            (
                EconParams::default(),
                TradeParams {
                    theta: vec![6.0; N_GOODS],
                    ..TradeParams::default()
                },
            ),
            (EconParams::frictionless(), TradeParams::default()),
        ];
        for (k, (params, trade)) in others.into_iter().enumerate() {
            let other = EconWorld::new(Arc::new(small_world()), params, trade);
            let (_, back) = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap();
            assert_eq!(back.params, w.params, "world {k}");
            assert_eq!(back.trade, w.trade, "world {k}");
            assert_eq!(back.digest(), w.digest(), "world {k}");
            assert_eq!(back.layout.price_gain, w.layout.price_gain, "world {k}");
            assert_eq!(back.layout.ent_loss_cap, w.layout.ent_loss_cap, "world {k}");
            assert_eq!(canonical(0, &back), bytes, "world {k}");
        }
    }

    /// S24 is snapshot state where the inputs carry binding weights (ADR 0580): a world with
    /// the switch off restores it on, as the snapshot ran.
    #[test]
    fn restore_takes_the_snapshots_critical_inputs() {
        let mut inputs = small_world();
        let (nc, n) = (inputs.n_countries(), N_GOODS * N_GOODS);
        inputs.countries.phi = Rows::from_rows(n, vec![vec![0.5; n]; nc]);
        let inputs = Arc::new(inputs);
        let on = EconParams {
            critical_inputs: true,
            ..EconParams::default()
        };
        let w = EconWorld::new(Arc::clone(&inputs), on, TradeParams::default());
        let off = EconWorld::new(inputs, EconParams::default(), TradeParams::default());
        assert_ne!(off.digest(), w.digest());
        let bytes = canonical(0, &w);
        let (_, back) = decode_canonical_with(&bytes, |d| off.restore(d)).unwrap();
        assert!(back.params.critical_inputs);
        assert_eq!(back.digest(), w.digest());
        assert_eq!(canonical(0, &back), bytes);
    }

    /// S24 needs binding weights (ADR 0580): inputs without them refuse it at load.
    #[test]
    #[should_panic(expected = "S24 critical inputs needs binding weights")]
    fn critical_inputs_without_weights_are_refused() {
        let on = EconParams {
            critical_inputs: true,
            ..EconParams::default()
        };
        EconWorld::new(Arc::new(small_world()), on, TradeParams::default());
    }

    #[test]
    fn restore_rejects_other_inputs() {
        let w = world();
        let bytes = canonical(0, &w);
        let mut inputs = small_world();
        inputs.weight[0] *= 1.01;
        let other = EconWorld::new(
            Arc::new(inputs),
            EconParams::default(),
            TradeParams::default(),
        );
        let err = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap_err();
        assert!(err.0.contains("other inputs"), "{err}");
    }

    /// The anchored rule's block limits set its gains, so a world that differs only in them is
    /// other inputs (#1052).
    #[test]
    fn restore_rejects_other_anchored_block_limits() {
        let (inp, trade) = stored(0.6, false);
        let w = EconWorld::new(Arc::new(inp.clone()), EconParams::default(), trade.clone());
        let bytes = canonical(0, &w);
        for which in 0..3 {
            let mut other = inp.clone();
            let m = other.market_elasticity.as_mut().unwrap();
            let limits = match which {
                0 => &mut m.anchored_limit,
                1 => &mut m.nominal_limit,
                _ => &mut m.good_limit,
            };
            limits[0][0] = 0.1;
            let other = EconWorld::new(Arc::new(other), EconParams::default(), trade.clone());
            let err = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap_err();
            assert!(err.0.contains("other inputs"), "{err}");
        }
    }

    /// A network the restoring run has never had cannot be named back.
    #[test]
    fn restore_rejects_a_network_the_run_has_not_had() {
        let w = world();
        let bytes = canonical(0, &w);
        let mut inputs = small_world();
        inputs.network.crossings[0].hours += 1.0;
        let other = EconWorld::new(
            Arc::new(inputs),
            EconParams::default(),
            TradeParams::default(),
        );
        assert_eq!(other.base_digest, w.base_digest);
        let err = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap_err();
        assert!(err.0.contains("network"), "{err}");
    }

    /// ADR 0263: J = E + eta eps / (2 - eta) at the run's eta caps the gain of the markets
    /// above J_ref = 2 m / kappa1 (20 at the defaults); inputs without a calibration run kappa1
    /// everywhere, and P03d reaches the static digest only with a calibration.
    #[test]
    fn gain_per_cell_follows_eta() {
        let trade = TradeParams::default();
        let mut inputs = small_world();
        let n = inputs.n_provinces() * N_GOODS;
        for params in [EconParams::default(), EconParams::frictionless()] {
            assert!(
                price_gains(&inputs, &params, &trade, None)
                    .iter()
                    .all(|&k| k == trade.kappa1)
            );
        }
        let other_share = TradeParams {
            gain_share: 0.25,
            ..trade.clone()
        };
        let digest =
            |inp: &EconInputs, t: &TradeParams| static_digest(inp, &EconParams::default(), t);
        assert_eq!(digest(&inputs, &trade), digest(&inputs, &other_share));

        // cell 0: E 11.57, eps 30.4 (J 16.92 default, 41.97 frictionless); cell 1: E 25, eps 0
        let (mut demand, mut supply) = (vec![1.0; n], vec![0.0; n]);
        (demand[0], supply[0], demand[1]) = (11.57, 30.4, 25.0);
        inputs.market_elasticity = Some(MarketElasticity {
            demand,
            supply,
            limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
            blocks: None,
        });
        assert_ne!(digest(&inputs, &trade), digest(&inputs, &other_share));
        let default = price_gains(&inputs, &EconParams::default(), &trade, None);
        let frictionless = price_gains(&inputs, &EconParams::frictionless(), &trade, None);
        assert_eq!(default[0], trade.kappa1);
        assert!((frictionless[0] - 1.0 / (11.57 + 30.4)).abs() < 1e-16);
        for gains in [&default, &frictionless] {
            assert!((gains[1] - 1.0 / 25.0).abs() < 1e-16);
            assert!(gains[2..].iter().all(|&k| k == trade.kappa1));
        }
        let mut w = EconWorld::new(Arc::new(inputs), EconParams::frictionless(), trade.clone());
        assert_eq!(w.layout().price_gain, frictionless);
        let mut net = w.inputs().network.clone();
        for l in &mut net.crossings {
            l.cost_per_t *= 4.0;
        }
        w.set_network(net);
        assert_eq!(w.layout().price_gain, frictionless);
    }

    /// #1193: scaling the gains as run scales each parameter and its cap together, so a capped
    /// gain min(p, c) runs at k min(p, c) (a_o, capped here, and kappa_m, capped at m K^m);
    /// one term at 0 zeros its gain, an uncapped one included, and holds every other.
    #[test]
    fn scale_price_gains_scales_each_gain_as_run() {
        let trade = TradeParams {
            anchor: Some(ceteris_trade::PriceAnchor::default()),
            kappa2: 0.3,
            ..TradeParams::default()
        };
        let mut inputs = small_world();
        let n = inputs.n_provinces() * N_GOODS;
        inputs.market_elasticity = Some(MarketElasticity {
            demand: vec![1.0; n],
            supply: vec![0.0; n],
            limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            anchored_limit: [vec![0.01; n], vec![0.01; n]],
            good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            nominal_limit: [vec![0.01; n], vec![0.01; n]],
            stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
            blocks: None,
        });
        let base = EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
        let a = base.trade().anchor.unwrap();
        let run = |w: &EconWorld, i: usize| {
            let a = w.trade().anchor.unwrap();
            let raw = if w.markets.is_traded(i) {
                a.kappa_r_traded / (w.trade().theta[i % N_GOODS] + 1.0)
            } else {
                a.kappa_r_local
            };
            raw.min(w.layout().anchor_gain_cap[i])
        };
        assert!(base.layout().nominal_gain < a.kappa_m, "kappa_m capped");
        assert!(
            (0..n).all(|i| run(&base, i) < a.kappa_r_local),
            "a_o capped"
        );
        let mut half = base.clone();
        half.scale_price_gains(&GainScale::all(0.5));
        let (b, h) = (base.layout(), half.layout());
        assert_eq!(h.nominal_gain, 0.5 * b.nominal_gain);
        for i in 0..n {
            assert_eq!(run(&half, i), 0.5 * run(&base, i), "a_o of cell {i}");
            assert_eq!(h.price_gain[i], 0.5 * b.price_gain[i]);
            assert_eq!(h.inventory_gain[i], 0.5 * b.inventory_gain[i]);
        }
        let mut off = base.clone();
        off.scale_price_gains(&GainScale {
            good_level: 0.0,
            ..GainScale::all(1.0)
        });
        assert!(off.layout().good_gain_cap.iter().all(|&c| c == 0.0));
        assert_eq!(off.trade().anchor.unwrap().kappa_b, 0.0);
        assert_eq!(off.layout().nominal_gain, b.nominal_gain);
        assert_eq!(off.layout().anchor_gain_cap, b.anchor_gain_cap);
    }

    /// Per-market inventory gain: kappa2 in every cell without a calibration and 0 at kappa2
    /// 0; with one, every stocked cell keeps (kappa1_cell, kappa2_cell) inside its region at
    /// the run's eta, oil's cells capped in the default mode (limit about 0.04 at total demand
    /// E 0.6), and local goods keep kappa2.
    #[test]
    fn inventory_gain_per_cell_stays_inside_the_region() {
        let trade = TradeParams {
            kappa2: 0.3,
            ..TradeParams::default()
        };
        let mut inputs = small_world();
        let n = inputs.n_provinces() * N_GOODS;
        let params = EconParams::default();
        assert!(
            inventory_gains(&inputs, &params, &trade, None)
                .iter()
                .all(|&k| k == 0.3)
        );
        inputs.market_elasticity = Some(MarketElasticity {
            demand: vec![0.6; n],
            supply: vec![2.61; n],
            limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
            blocks: None,
        });
        assert!(
            inventory_gains(&inputs, &params, &TradeParams::default(), None)
                .iter()
                .all(|&k| k == 0.0)
        );
        for params in [EconParams::default(), EconParams::frictionless()] {
            let k1 = price_gains(&inputs, &params, &trade, None);
            let k2 = inventory_gains(&inputs, &params, &trade, None);
            for i in 0..n {
                let g = i % N_GOODS;
                let cover = trade.coverage[g];
                if cover == 0.0 {
                    assert_eq!(k2[i], 0.3);
                    continue;
                }
                assert!(k2[i] <= 0.3);
                let inside =
                    ceteris_trade::stability::stable(0.6, params.eta, 2.61, cover, k1[i], k2[i]);
                assert!(inside, "cell {i}: {} {}", k1[i], k2[i]);
                if g == 1 && !params.frictionless {
                    assert!(k2[i] < 0.05, "cell {i}: {}", k2[i]);
                }
            }
        }
        let w = EconWorld::new(Arc::new(inputs), params, trade.clone());
        assert_eq!(
            w.layout().inventory_gain,
            inventory_gains(w.inputs(), w.params(), &trade, None)
        );
    }

    /// ADR 0267: each cell's gain is the per-market cap at the run's settings, capped at the
    /// share P03d of its block's limit gain under the run's wage regime: at the defaults the
    /// limit's share, and continuous in kappa1, P03d and eta around them, so a kappa1 just off
    /// the default keeps the block cap.
    #[test]
    fn block_limit_caps_the_gain_continuously() {
        let trade = TradeParams::default();
        let mut inputs = small_world();
        let n = inputs.n_provinces() * N_GOODS;
        // cell 0: J 16.92 default (uncapped), 41.97 frictionless (capped at 1 / 41.97)
        let (mut demand, mut supply) = (vec![1.0; n], vec![0.0; n]);
        (demand[0], supply[0]) = (11.57, 30.4);
        let (mut default, mut frictionless) = (vec![f64::INFINITY; n], vec![f64::INFINITY; n]);
        // limits of blocks scaled by 0.5 (default) and 0.5, 0.25 (frictionless)
        default[0] = 0.5 * trade.kappa1 / trade.gain_share;
        frictionless[0] = 0.5 * trade.price_gain(11.57 + 30.4) / trade.gain_share;
        frictionless[1] = 0.25 * trade.kappa1 / trade.gain_share;
        inputs.market_elasticity = Some(MarketElasticity {
            demand,
            supply,
            limit: [default, frictionless],
            anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
            blocks: None,
        });
        let gain =
            |params: &EconParams, trade: &TradeParams| price_gains(&inputs, params, trade, None);
        let at_default = gain(&EconParams::default(), &trade);
        assert_eq!(at_default[0], 0.5 * trade.kappa1);
        assert!(at_default[1..].iter().all(|&k| k == trade.kappa1));
        let at_frictionless = gain(&EconParams::frictionless(), &trade);
        assert!((at_frictionless[0] - 0.5 / (11.57 + 30.4)).abs() < 1e-16);
        assert_eq!(at_frictionless[1], 0.25 * trade.kappa1);
        // just off the default kappa1 the gains move by the relative change of kappa1 at most
        let near = TradeParams {
            kappa1: 0.0500000001,
            ..trade.clone()
        };
        let moved = near.kappa1 / trade.kappa1 - 1.0;
        for params in [EconParams::default(), EconParams::frictionless()] {
            let (a, b) = (gain(&params, &trade), gain(&params, &near));
            for (x, y) in a.iter().zip(&b) {
                assert!((x - y).abs() <= 1.01 * moved * x, "{x} vs {y}");
            }
        }
        // a larger kappa1 raises the unblocked cells only; a larger P03d raises the cap with it
        let fast = TradeParams {
            kappa1: 0.1,
            ..trade.clone()
        };
        let g = gain(&EconParams::default(), &fast);
        assert_eq!((g[0], g[1]), (0.5 * trade.kappa1, fast.kappa1));
        let wide = TradeParams {
            gain_share: 0.75,
            ..trade.clone()
        };
        let g = gain(&EconParams::default(), &wide);
        assert!((g[0] - 0.75 * trade.kappa1).abs() < 1e-16);
        // at another eta the per-market cap moves with eta and the block cap stays
        let other_eta = EconParams {
            eta: 0.5,
            ..EconParams::default()
        };
        let g = gain(&other_eta, &trade);
        let per_market = trade.price_gain(11.57 + 0.5 * 30.4 / 1.5);
        assert_eq!(g[0], per_market.min(0.5 * trade.kappa1));
        let digest = |inp: &EconInputs| inp.digest();
        let mut unscaled = inputs.clone();
        unscaled.market_elasticity.as_mut().unwrap().limit =
            [vec![f64::INFINITY; n], vec![f64::INFINITY; n]];
        assert_ne!(digest(&inputs), digest(&unscaled));
    }

    /// A storage loss without speculation is an untargeted stock that spoils (ADR 0091; trade
    /// SPEC, Competitive storage): refused.
    #[test]
    #[should_panic(expected = "no speculation intensity")]
    fn storage_loss_without_speculation_is_refused() {
        let mut trade = TradeParams::default();
        trade.storage_loss[0] = 0.003;
        EconWorld::new(Arc::new(small_world()), EconParams::default(), trade);
    }

    /// A data-state start keeps the calibration's price gains, whose block limits were
    /// computed at its storage parameters (ADR 0267): a speculation intensity of its own is
    /// refused.
    #[test]
    #[should_panic(expected = "market elasticities were computed under the default structural")]
    fn data_state_start_refuses_elasticities_of_other_storage_parameters() {
        let mut inputs = small_world();
        let n = inputs.n_provinces() * N_GOODS;
        inputs.market_elasticity = Some(MarketElasticity {
            demand: vec![1.0; n],
            supply: vec![0.0; n],
            limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
            blocks: None,
        });
        let mut trade = TradeParams::default();
        trade.speculation[5] = 5.714;
        EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
    }

    #[test]
    #[should_panic(expected = "market elasticities were computed under the default structural")]
    fn data_state_start_refuses_elasticities_of_other_structural_parameters() {
        let mut inputs = small_world();
        let n = inputs.n_provinces() * N_GOODS;
        inputs.market_elasticity = Some(MarketElasticity {
            demand: vec![1.0; n],
            supply: vec![0.0; n],
            limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
            stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
            blocks: None,
        });
        let params = EconParams {
            sigma_demand: EconParams::default().sigma_demand + 0.5,
            ..EconParams::default()
        };
        EconWorld::new(Arc::new(inputs), params, TradeParams::default());
    }

    #[test]
    fn digest_changes_with_inputs() {
        let base = small_world();
        let d = base.digest();
        let mut changed = small_world();
        changed.pops.labour_force[3] += 1.0;
        assert_ne!(changed.digest(), d);
        let mut changed = small_world();
        changed.network.crossings[0].hours += 1.0;
        assert_ne!(changed.digest(), d);
        let mut changed = small_world();
        changed.wedges.tariff[2] = 0.5;
        assert_ne!(changed.digest(), d);

        let (p, t) = (EconParams::default(), TradeParams::default());
        let s = static_digest(&base, &p, &t);
        assert_ne!(static_digest(&changed, &p, &t), s);
        let p2 = EconParams {
            eta: 0.31,
            ..EconParams::default()
        };
        assert_ne!(static_digest(&base, &p2, &t), s);
        let mut t2 = TradeParams::default();
        t2.coverage[2] = 2.5;
        assert_ne!(static_digest(&base, &p, &t2), s);
    }

    #[test]
    fn set_network_rebuilds_the_kernel_and_the_digest() {
        let mut w = world();
        let (digest, island) = (w.digest(), 24 * N_GOODS + 6);
        let before = w.price_index[island];
        let mut net = w.inputs().network.clone();
        w.set_network(net.clone());
        assert_eq!(w.digest(), digest);
        for l in &mut net.crossings {
            l.cost_per_t *= 4.0;
        }
        w.set_network(net.clone());
        assert_ne!(w.digest(), digest);
        assert_eq!(w.inputs().network.crossings, net.crossings);
        let loss = w.kernel().good(6).crossings.row(6)[0].inv_loss;
        let base = Kernel::build(&net, &w.inputs().weight, &w.inputs().wedges, w.trade());
        assert_eq!(loss, base.good(6).crossings.row(6)[0].inv_loss);
        // the buyer prices of the last E3 stand; at the next refresh the island's machinery,
        // all imported, costs more
        assert_eq!(w.price_index[island], before);
        w.refresh_price_index();
        assert!(w.price_index[island] > before);
        let snapshot = canonical(0, &w);
        let back = decode_canonical_with(&snapshot, |d| w.restore(d))
            .unwrap()
            .1;
        assert_eq!(back.digest(), w.digest());
    }

    #[test]
    #[should_panic(expected = "keep the provinces and gateways")]
    fn set_network_keeps_provinces_and_gateways() {
        let mut w = world();
        let mut net = w.inputs().network.clone();
        net.gateway_country.push(0);
        w.set_network(net);
    }

    #[test]
    fn world_end_tick_catches_broken_state() {
        let fresh = world();
        let mut w = fresh.clone();
        w.markets.price[11] = f64::NAN;
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "price bounds");
        let mut w = fresh.clone();
        w.wage[0] = 0.0;
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "price bounds");
        let mut w = fresh.clone();
        w.employed[0] = 1e12;
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "labour");
        let mut w = fresh.clone();
        w.employment[0] = 1e12;
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "labour");
        let mut w = fresh.clone();
        w.markets.inventory[0] += 1.0;
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "inventory");
        let mut w = fresh.clone();
        w.pipeline.push(1, 0, 0, 1.0);
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "transit");
        let mut w = fresh;
        let (g, m) = (w.layout.accounts.gateway[0], w.layout.accounts.mint);
        w.ledger.transfer(TRADE, m, g, 1);
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "gateway clearing");
    }

    /// #911: every accounting identity `end_tick` checks names its own violation when one is
    /// planted on a world that passes: persons beyond births less deaths, income the journal
    /// did not credit, money moved between currencies without the financiers, and a government
    /// account moved by a flow that is not fiscal.
    #[test]
    fn end_tick_catches_planted_accounting_violations() {
        let fresh = world();
        fresh.end_tick(0).unwrap();
        let mut w = fresh.clone();
        w.pop_drift = Some((0, 1));
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "cohort conservation");
        let mut w = fresh.clone();
        w.scratch.income_paid[0] += 1;
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "income");

        let nc = fresh.inputs().n_countries();
        let union: Vec<u32> = (0..nc as u32).map(|c| c.saturating_sub(1)).collect();
        let fx = fresh.clone().with_currencies(union);
        fx.end_tick(0).unwrap();
        let mut w = fx.clone();
        let mint = w.currencies.as_ref().unwrap().mint.clone();
        w.ledger.transfer(TRADE, mint[0], mint[1], 1);
        w.ledger.check(0).unwrap();
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "currency money");

        let fiscal = fresh.with_fiscal(government(nc));
        fiscal.end_tick(0).unwrap();
        let mut w = fiscal;
        let (gov, m) = (w.layout.accounts.government[0], w.layout.accounts.mint);
        w.ledger.transfer(TRADE, m, gov, 1);
        assert_eq!(w.end_tick(0).unwrap_err().invariant, "budget");
    }

    /// E3's price refresh begun at T1 (`EconWorld::start_refresh`) equals computing it at E3:
    /// a schedule whose demand system discards the begun refresh first, so E3 recomputes it
    /// serially, gives the same buyer price index, lead and state hash, bit for bit, each tick.
    #[test]
    fn a_refresh_begun_at_t1_equals_computing_it_at_e3() {
        use ceteris_core::schedule::{Ctx, Schedule, SystemDef, SystemId};
        fn serial_demand(w: &mut EconWorld, _: &Ctx) {
            if let Some(slot) = w.scratch.refresh.0.take() {
                let parts = Refresh::wait(&slot).expect("background price refresh failed");
                (w.scratch.sourced, w.scratch.columns) = (parts.sourced, parts.columns);
            }
            crate::systems::demand(w)
        }
        let serial = Schedule::new(
            crate::systems::schedule()
                .systems()
                .iter()
                .map(|s| SystemDef {
                    id: s.id,
                    name: s.name,
                    cadence: s.cadence,
                    run: if s.id == SystemId(204) {
                        serial_demand
                    } else {
                        s.run
                    },
                })
                .collect(),
        );
        let mut overlapped = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
        let mut computed = Sim::new(world(), serial, crate::systems::SEED);
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for t in 1..=13 {
            overlapped.run_until(t).unwrap_or_else(|v| panic!("{v}"));
            computed.run_until(t).unwrap_or_else(|v| panic!("{v}"));
            let (a, b) = (overlapped.world(), computed.world());
            assert_eq!(
                bits(&a.price_index),
                bits(&b.price_index),
                "tick {t}: index"
            );
            assert_eq!(
                bits(&a.scratch.lead),
                bits(&b.scratch.lead),
                "tick {t}: lead"
            );
            assert_eq!(overlapped.state_hash(), computed.state_hash(), "tick {t}");
        }
    }
}
