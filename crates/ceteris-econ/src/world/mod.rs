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
use crate::people::People;
use crate::pop::{Cohorts, Demography};
use crate::segments::Segments;
use crate::settlement::Settlement;

mod base;
mod builders;
mod eased;
mod essentials;
mod layout;
mod limits;
mod prices;
mod scratch;
mod snapshot;
mod state;
mod stocked;
mod unserved;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests;

pub use base::*;
pub use essentials::{ENERGY_NEED, FOOD_NEED};
pub use layout::*;
pub use limits::*;
use prices::*;
pub use prices::{FREE_FALL, GAIN_OF_A_FREE_FALL, PAST_INFLATION};
pub use scratch::*;
use snapshot::*;
pub(crate) use state::place_in;
pub use stocked::stocked_gains;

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
/// An export tax from an exporter's gateway to its country's rebate account, or a subsidy the
/// other way, the `export_tax.<exporter>.<importer>.<group>` edit (ADR 0908): taxes on
/// international trade with TARIFF (GFSM 1152).
pub const EXPORT_TAX: Flow = Flow(17);
/// The god-mode scale of a currency's money stock, `money_scale.<country>` (ADR 0909): the
/// currency's mint pays each balance's change, an other change in the sector matrices with no
/// row of the transactions-flow matrix.
pub const MONEY_SCALE: Flow = Flow(18);
/// A government purchase of a good, the `final_demand.<country>.<good>` edit (ADR 0910): the
/// government account pays its destination market, government consumption.
pub const FINAL_DEMAND: Flow = Flow(19);
/// Interest an enterprise pays its country's banks, and what they pay for their funding and
/// running to its profit pool (RFC 0589).
pub const INTEREST: Flow = Flow(20);
/// A term loan its country's banks make to an enterprise, or its repayment (RFC 0597): an exchange of money for a claim.
pub const LOAN: Flow = Flow(21);
/// What a pop deposits with its country's banks to fund their term loans, or gets back (RFC 0597): an exchange of money
/// for a claim.
pub const DEPOSIT: Flow = Flow(22);
/// The capital a government gives a bank to write off its bad loans (RFC 0599), a capital transfer as in SNA 2008.
pub const RESCUE: Flow = Flow(23);
/// The debt of 2000, from each government account to its country's debt holders before the first tick (ADR 0869): a
/// financial transaction with no row of the transactions-flow matrix.
pub const GOV_DEBT: Flow = Flow(24);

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

/// The P2 world. Static parts (inputs, kernel, parameters, layout) are read-only; the
/// public fields are the dynamic state that snapshots carry.
#[derive(Clone, Debug)]
pub struct EconWorld<T: Real = f64> {
    pub(crate) inputs: Arc<EconInputs>,
    /// The kernel sourcing and dispatch run on: the target kernel (same `Arc`) under instant
    /// adjustment, else its crossings lagged behind the target (S12, ADR 0027). Its crossing k
    /// are dynamic state when lagged.
    pub(crate) kernel: Arc<Kernel>,
    /// The kernel of the network, tariffs and parameters now in force; under S12 what a held basket is worth
    /// is counted by it (ADR 1294).
    pub(crate) target: Arc<Kernel>,
    /// Smoothed quantity weights of each country's sellers for the short-run adjustment (S12, ADRs 0027, 0633, 1295), state: per
    /// `[country * ng + g]` of the traded goods the log `-(theta + 1) ln p~` of what their prices come to
    /// ([`country_prices`]), [`NO_SELLER_YET`] until someone sells. Empty under instant adjustment, and until the first tick.
    pub(crate) smooth: Vec<T>,
    /// Each seller's posted price times by how much its country's sellers weigh as if they were dearer: their held quantity weight
    /// at today's prices to the power `-1 / theta`, over the same of a free choice. The origin shares read it, so within a country
    /// they are free and between countries slow. Empty when `smooth` is. Derived, not state.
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
    /// Employment L per enterprise, effective labour units; with `segments` on, in the units of
    /// its production function.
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
    /// Heads and labour force of each pop: the pack's, or with `pop` those the cohorts held when
    /// the tick opened (RFC 0583). In the snapshot after the population section.
    pub people: People,
    /// Internal migration and admissions (P4 D1/D2, system 227); needs `pop`. `None` is off and
    /// adds nothing to the snapshot.
    pub migration: Option<Migration>,
    /// Settlement classes per province (P4 D3, system 229); needs `migration`. `None` is off and
    /// adds nothing to the snapshot.
    pub settlement: Option<Settlement>,
    /// The labour market by skill and sector (P4 C1/C2; E1 and system 225); `wage` is then a
    /// province's mean wage. `None` is one market a province and adds nothing to the snapshot. Its
    /// section is tagged and after the settlement one.
    pub segments: Option<Segments>,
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
    /// Banks' books (RFC 0589); `None` is off. Its section is tagged and after the consumption one.
    pub banks: Option<crate::banks::Banks>,
    /// Firm entry and exit of system 244 (RFC 0590); `None` is off. Its section is tagged and after
    /// the banks one.
    pub firms: Option<crate::entry_exit::Firms>,
    /// House prices and homes by province (system 236, RFC 0611); `None` with `section.housing` off.
    pub housing: Option<crate::housing::Housing>,
    /// What lenders everywhere ask on top of expected losses (system 238, RFC 0620); `None` with `section.risk_appetite` off.
    pub risk: Option<crate::risk::Risk>,
    /// What enterprises usually earn, while `section.payouts` is on (RFC 0642).
    pub payouts: Option<crate::payout::Payouts>,
    /// What households have heard of their banks' stances, while `section.dear_money` is on (RFC 0653).
    pub dear_money: Option<crate::dear_money::DearMoney>,
    /// How governments limit mortgages by themselves, while `section.lending_limits` is on (RFC 0660).
    pub lending_limits: Option<crate::lending_limits::LendingLimits>,
    /// What each market expects to sell, while `section.output_target` is on (RFC 0621).
    pub forecasts: Option<crate::output_target::Forecasts>,
    /// The prices that exporters post abroad, while `section.export_prices` is on (RFC 0625).
    pub export_prices: Option<crate::export_prices::ExportPrices>,
    /// Whether enterprises refill their stock of local goods over months, not in one (RFC 0602,
    /// `section.local_refill`).
    pub gradual_refill: bool,
    /// Whether sellers with more orders than goods ask at least what those cost to make (RFCs 0626 and 0641,
    /// `section.full_cost`).
    pub full_cost: bool,
    /// Whether the floor of the wage moves with the country's real wage (RFC 0661, `section.outside_option`).
    pub outside_option: bool,
    /// The epidemics of new diseases, while `section.epidemics` is on (RFC 0669).
    pub epidemics: Option<crate::epidemic::Epidemics>,
    /// The canals and straits that are closed, while `section.chokepoints` is on (RFC 0679).
    pub chokepoints: Option<crate::chokepoint::Closures>,
    /// The growth that all countries share, while `section.growth` is on (RFC 0681).
    pub growth: Option<crate::growth::Growth>,
    /// How far each country has caught up with the United States, while `section.catch_up` is on (RFC 0691).
    pub catch_up: Option<crate::catch_up::CatchUp>,
    /// How far the sectors have grown apart, while `section.sector_growth` is on (RFC 0693).
    pub sector_growth: Option<crate::sector_growth::SectorGrowth>,
    /// What drives each source of emissions in a month of the state the world opens in (RFC 0680), with the pack's
    /// emissions: configuration, not state.
    pub(crate) emissions_base: Option<Arc<crate::emissions::Activity>>,
    /// Whether scarce local goods are shared by what each enterprise used at the opening (RFC 0667, `section.contract_shares`).
    pub contract_shares: bool,
    /// Whether the parity that a currency goes back to follows its real rate (RFC 0694, `section.moving_parity`).
    pub moving_parity: bool,
    /// Whether farms change their hiring at the speed at which land goes in and out of crops (RFC 0702, `section.slow_farms`).
    pub slow_farms: bool,
    /// Whether no enterprise lets more of its workers go in a month than left in the worst month of the record (RFC 0706,
    /// `section.slow_layoffs`).
    pub slow_layoffs: bool,
    /// What merchants owe for unsold goods, while `section.stock_credit` is on (RFC 0724).
    pub stock_credit: Option<crate::stock_credit::StockCredit>,
    /// The units of each good at each province that a person needs in a month, where needs come first in a shortage (RFC 0720,
    /// `section.essentials`).
    pub essentials: Option<Arc<Vec<f64>>>,
    /// Whether sellers' prices look at what their market has in stock (RFC 0716, `section.stocked_prices`).
    pub stocked_prices: bool,
    /// Whether people expect their central bank's target in part, and not only the inflation of the past (RFC 0707,
    /// `section.anchored_expectations`).
    pub anchored_expectations: bool,
    /// The reserves that banks keep while lenders pay for deficits, with `section.lent_deficits` on (RFC 0704).
    pub lent_deficits: Option<crate::lent_deficits::LentDeficits>,
    /// What people expect their pay to gain on prices, while `section.pay_growth` is on (RFC 0703).
    pub pay_growth: Option<crate::pay_growth::PayGrowth>,
    /// What is left of the transfers of 2000, while `section.fading_transfers` is on (RFC 0694).
    pub transfer_fade: Option<f64>,
    /// How much fuel each country has come to save, while `section.fuel_saving` is on (RFC 0695).
    pub fuel_saving: Option<crate::fuel_saving::FuelSaving>,
    /// What oil fields remember of their prices, while `section.oil_market` is on (RFC 0712).
    pub oil_market: Option<crate::oil_market::OilMarket>,
    /// What each enterprise's machines were built to use, while `section.input_choice` is on (RFC 0727).
    pub input_choice: Option<crate::input_choice::InputChoice>,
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
