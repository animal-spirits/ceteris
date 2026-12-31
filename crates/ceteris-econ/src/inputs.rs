//! Static data of the P2 world (`specs/econ/SPEC.md`, State components and Calibration).
//! Everything here is fixed for a run and lives outside snapshots; [`EconInputs::digest`]
//! pins it in the snapshot instead.

use std::sync::Arc;

use ceteris_core::rows::Rows;
use ceteris_core::snapshot::{Encoder, Hash, state_hash};
use ceteris_trade::PackGoods;
use ceteris_trade::{
    BulkLegs, GoodLegs, Goods, Leg, LegSet, LegTaus, Network, PairDistance, ReLoop, ReStorage,
    TradeParams, Wedges,
};

use crate::calibration::Steady;
use crate::demand::PiglWeights;
use crate::params::EconParams;

/// The elasticities of each market's price loop at the calibrated point (ADR 0263; trade SPEC,
/// Stability region, Per-market gain), `[province * n_goods + g]`, 0 where no market is active.
#[derive(Clone, Debug, PartialEq)]
pub struct MarketElasticity {
    /// E: the own-price elasticity of the orders the market receives.
    pub demand: Vec<f64>,
    /// eps: the largest supply elasticity of the market's enterprises.
    pub supply: Vec<f64>,
    /// The limit gain of the market's coupled block (ADR 0267; trade SPEC, Block gain) in the
    /// default mode and frictionless: the gain at which the block is at the edge of stability,
    /// computed at the default kappa1 (P03a), P03d and wage parameters (a run elsewhere measures
    /// its own, ADR 0596); infinite for a market in no block or one whose block is within its
    /// margin.
    pub limit: [Vec<f64>; 2],
    /// The limit gain of the market's origin gain a_o in its coupled block under the
    /// money-anchored rule (ADR 0591; trade SPEC, Block gain), default mode and frictionless: the
    /// block map of that rule's own step (ADR 0575) at kappa2 0, computed at the default anchor
    /// parameters, P03d and wage parameters; infinite as `limit` is.
    pub anchored_limit: [Vec<f64>; 2],
    /// The limit K^b_cell of kappa_b of the market's good in its coupled block under the
    /// money-anchored rule (ADRs 0840, 0841; trade SPEC, Block gain), default mode and
    /// frictionless: b kappa_b,g / m from the same joint scan as `anchored_limit`; infinite as
    /// `limit` is. A run caps kappa_b,g at the share P03d of its smallest over the good's cells.
    pub good_limit: [Vec<f64>; 2],
    /// The limit of kappa_m (P177) of the market's coupled block under the money-anchored rule
    /// (#1052; trade SPEC, Block gain), default mode and frictionless: that rule's block map as
    /// `anchored_limit` measures it, a_o at the share P03d of its J2 limit, with kappa_m scaled,
    /// at the default anchor parameters, P03d and wage parameters; infinite as `limit` is.
    pub nominal_limit: [Vec<f64>; 2],
    /// The stock limit K_b of the market's coupled block (ADR 0574; trade SPEC, Block stock
    /// limit), `[rule][mode]`: rule 0 the stock-flow rule and 1 the money-anchored rule (ADR
    /// 0575), mode 0 default and 1 frictionless, at the run gains each caps and the default
    /// anchor parameters; infinite for a market in no block, one with no stocked cell or one
    /// whose block is stable at every stock gain its cells' limits allow.
    pub stock: [[Vec<f64>; 2]; 2],
    /// The calibration's block map (ADR 0597), from which a run whose parameters differ from the
    /// calibration's measures the limits above at its own (ADR 0596, `world::run_elasticity`);
    /// `None` for elasticities built by hand, whose limits a run takes as given. Not in the
    /// digest: it is the calibrated steady state's, which the calibration's static digest and
    /// the limits it gives at the calibration's parameters pin.
    pub blocks: Option<Arc<crate::block::BlockMap>>,
}

impl MarketElasticity {
    /// J of cell `i` at employment speed `eta` (P41) under `trade`: E r + eta eps / (2 - eta), r
    /// the storage order's factor on the orders' elasticity at a competitively stored good's
    /// origin ([`TradeParams::order_response`], ADR 0091; 1 elsewhere). Under the storage switch
    /// at a stored cell, its loop `re` ([`TradeParams::re_loop`], RFC 0419): E rho R + a eta eps
    /// / (2 - eta).
    pub fn j(&self, i: usize, eta: f64, trade: &TradeParams, re: Option<ReLoop>) -> f64 {
        self.j_at(i, self.supply[i], eta, trade, re)
    }

    /// [`Self::j`] where the largest supply elasticity of the cell's enterprises is `eps`.
    pub(crate) fn j_at(
        &self,
        i: usize,
        eps: f64,
        eta: f64,
        trade: &TradeParams,
        re: Option<ReLoop>,
    ) -> f64 {
        let supply = eta * eps / (2.0 - eta);
        match re {
            Some(lp) => self.demand[i] * lp.demand + lp.supply * supply,
            // under the switch every market of a stored good has its loop, so this cell has none
            None if trade.re_storage.is_some() && trade.stores(i % trade.goods.n()) => supply,
            None => self.demand[i] * trade.order_response(i % trade.goods.n()) + supply,
        }
    }

    /// kappa1_cell of cell `i` in a run under `params` and `trade` (ADRs 0263, 0267): the
    /// per-market cap at the run's eta, kappa1 and P03d, capped again at the share P03d of the
    /// block limit gain of the run's wage regime (frictionless or the wage rule). J carries the
    /// storage response of `trade`; the limit is the calibration's, at its storage parameters.
    pub fn price_gain(
        &self,
        i: usize,
        params: &EconParams,
        trade: &TradeParams,
        re: Option<ReLoop>,
    ) -> f64 {
        let mode = usize::from(params.frictionless);
        trade
            .price_gain(self.j(i, params.eta, trade, re))
            .min(trade.gain_share * self.limit[mode][i])
    }

    /// The money-anchored rule's cap on a_o of cell `i` (ADR 0562): the share P03d of its J2
    /// limit 2 / J and of its block's limit gain under that rule (ADR 0591), as
    /// [`Self::price_gain`] caps kappa1.
    pub fn gain_cap(
        &self,
        i: usize,
        params: &EconParams,
        trade: &TradeParams,
        re: Option<ReLoop>,
    ) -> f64 {
        let mode = usize::from(params.frictionless);
        let j = self.j(i, params.eta, trade, re);
        (2.0 * trade.gain_share / j).min(trade.gain_share * self.anchored_limit[mode][i])
    }

    /// kappa_m of a run under the money-anchored rule `trade.anchor` (#1052): P177 capped at the
    /// share P03d of the smallest block limit of kappa_m of the run's mode
    /// ([`crate::block::nominal_gain`]).
    pub fn nominal_gain(&self, params: &EconParams, trade: &TradeParams) -> f64 {
        let a = trade.anchor.expect("the money-anchored rule");
        let mode = usize::from(params.frictionless);
        crate::block::nominal_gain(&self.nominal_limit[mode], trade.gain_share, a.kappa_m)
    }

    /// kappa2_cell of cell `i` (trade SPEC, Per-market inventory gain): kappa2 capped at the
    /// share P03d of the cell's kappa2 limit at its price gain `k1` ([`Self::price_gain`], or
    /// under the money-anchored rule its capped a_o, ADR 0573), E and eps the calibration's, at
    /// the run's eta and the good's coverage ([`TradeParams::inventory_gain`]), and at the share
    /// P03d of its block's stock limit under the run's rule and mode (ADR 0574). kappa2 where the
    /// good has no stock term (a local good, coverage 0, or a good whose origin stores, ADR
    /// 0091), which reads none.
    pub fn inventory_gain(
        &self,
        i: usize,
        k1: f64,
        anchored: bool,
        params: &EconParams,
        trade: &TradeParams,
    ) -> f64 {
        let g = i % trade.goods.n();
        let cover = trade.coverage[g];
        if cover <= 0.0 || trade.stores(g) {
            return trade.kappa2;
        }
        let block = self.stock[usize::from(anchored)][usize::from(params.frictionless)][i];
        trade
            .inventory_gain(k1, self.demand[i], params.eta, self.supply[i], cover)
            .min(trade.gain_share * block)
    }
}

/// Education levels of a pop: below secondary, secondary, tertiary.
pub const N_EDU: usize = 3;

/// Per-country data, indexed by country.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Countries {
    /// Final demand shares Omega_g from all 2000 final demand.
    pub omega: Rows<f64>,
    /// Government's (GGFC and NPISH) and investment's (GFCF) parts of `omega` by good (ADR
    /// 0099, RFC 0301), on the same scale; households buy the rest. Empty where households buy
    /// all final demand (a generated world, a pack before ADR 0099).
    pub gov: Rows<f64>,
    pub inv: Rows<f64>,
    /// Input coefficients a_kg, units of k per unit of g, at `[k * n_goods + g]`.
    pub io: Rows<f64>,
    /// Binding weight phi_kg in [0, 1] of input k in good g (ADR 0577), at `[k * n_goods + g]`:
    /// the flow-weighted mean critical-input rating of the ICIO industry pairs it holds. Empty
    /// where the pack has none, which S24 refuses.
    pub phi: Rows<f64>,
    /// National labour share s_L (PWT), every sector's where `s_l_good` is empty.
    pub s_l: Vec<f64>,
    /// Labour share s_L,c,g of each good (ADRs 0307, 0308): the VA-weighted mean equals
    /// `s_l`. Empty where the inputs have none (a generated world, a pack before ADR 0104).
    pub s_l_good: Rows<f64>,
    /// Shares of net personal wealth of the bottom 50%, middle 40% and top 10%, from the 2000
    /// Gini (ADR 0311), width 3; empty where the inputs have none, and dividends are paid per person.
    pub wealth: Rows<f64>,
    /// 2000 unemployment rate (data; the model runs on `u_star`).
    pub unemployment: Vec<f64>,
    /// Natural rate u*, the mean unemployment rate 1995 to 2005 (ADR 0089): the base point,
    /// the wage rule's wedge and the frictionless labour target.
    pub u_star: Vec<f64>,
    /// 2000 Gini of income, the dispersion of each pop's lognormal income (ADR 0021).
    pub gini: Vec<f64>,
    /// Calibrated PIGL weights (ADR 0089, stage 4); `None` inverts them at load at the data
    /// state's prices (`world::household_preferences`).
    pub pigl: Option<Vec<PiglWeights>>,
    /// Price level p_c (ADR 0098): the base price of the country's local goods, at which the
    /// data state starts them. See [`EconInputs::set_price_levels`].
    pub price_level: Vec<f64>,
    /// Transfer ratio rho_c of 2000 (ADR 0315): minus the country's current account over its GDP;
    /// D_c = (rho_c - rho_bar) Y_c, rho_bar what makes the D_c sum to zero. Empty
    /// where the inputs have no current accounts (a generated world, a pack before ADR 0100).
    pub transfer: Vec<f64>,
    /// The share of each year 2000 to 2024 ([`TRANSFER_YEARS`] per country), the observed path
    /// (ADR 0300); empty with `transfer`.
    pub transfer_path: Rows<f64>,
    /// Foreign-owned share f_c,g of each good's profits (ADR 0309, AAMNE 2000; nonzero only for
    /// goods 1 to 6, at most 0.8), paid abroad through the world dividend account (ADR 0310).
    /// Empty where the inputs have none (a generated world, a pack before ADR 0309).
    pub foreign: Rows<f64>,
    /// Each host's parent vector, the share of its foreign-owned profits each country owns,
    /// width the country count, summing to 1 where some `foreign` share is nonzero; empty with
    /// `foreign`.
    pub owners: Rows<f64>,
    /// TFP drift g_A,c of 2000, per year (ADR 0103): the 1995-2000 PWT TFP trend relative to
    /// the world, shrunk to the regional mean. Empty where the inputs have none.
    pub drift_a: Vec<f64>,
    /// The pack's `f_gap`, the capital drift that RFC 0596 dropped. No system reads it: it is
    /// digested alone, so that calibrations made before still load.
    pub drift_f: Vec<f64>,
    /// How strongly investment follows the growth of an industry, eta_c (ADR 0695): Wurgler (2000), Table 2, his mean outside his
    /// sample. Empty where the inputs have none, and every country has the mean.
    pub investment_elasticity: Vec<f64>,
}

/// Years of the observed transfer path, 2000 to 2024 (ADR 0100), from [`TRANSFER_FIRST_YEAR`].
pub const TRANSFER_YEARS: usize = 25;
/// The first year of the observed transfer path, the year of tick 0.
pub const TRANSFER_FIRST_YEAR: usize = 2000;

/// Per-province data, indexed by province.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProvinceData {
    /// Same as `Network::province_country`.
    pub country: Vec<u16>,
    /// Pack province (graph node) of each province, for a world loaded from the pack
    /// ([`EconInputs::from_pack`]); empty for a generated world, whose provinces are no
    /// pack's.
    pub pack: Vec<u32>,
    pub population: Vec<f64>,
    /// Base wage w0, numeraire per effective labour unit. See [`EconInputs::set_base_point`].
    pub w0: Vec<f64>,
    /// Base delivered unit price q_d of every good at the province: the country's price level
    /// p_c for local goods (ADR 0098); for traded goods, sourcing in the data state with
    /// prices 1, tariffs and iceberg included, infinite where no origin is reachable. See
    /// [`EconInputs::set_base_prices`].
    pub base_price: Rows<f64>,
    /// Selection constant Gamma of every good at the province (ADR 0200): buyers of a traded
    /// good pay Gamma times the CES index P_d. Fixed where the world is calibrated, so that the
    /// buyer price there is the delivered unit price of the physical arrivals: the data state's
    /// `base_price / P_d` at prices 1 ([`EconInputs::set_base_prices`]), or the calibration
    /// tables' value. 1 for local goods and where no origin is reachable.
    pub gamma: Rows<f64>,
}

/// Pops, one per (province, education level), sorted by province.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PopData {
    /// Province index of each pop.
    pub province: Vec<u32>,
    /// Education level, `0..N_EDU`.
    pub edu: Vec<u8>,
    /// Labour force, at most the pop's population; effective labour is this times the education
    /// level's efficiency.
    pub labour_force: Vec<f64>,
    /// Head count of the pop, on the same scale as `labour_force`.
    pub population: Vec<f64>,
    /// Share of its country's profit pool (ADR 0308), by wealth; empty where
    /// every pop's share is its population share N_k / N_c. See
    /// [`EconInputs::set_dividend_shares`].
    pub dividend: Vec<f64>,
}

/// Enterprises, one per (province, sector), sorted by province and then sector.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntData {
    /// Province index of each enterprise.
    pub province: Vec<u32>,
    /// Sector, the good produced.
    pub good: Vec<u8>,
    /// Productivity A.
    pub a: Vec<f64>,
    /// Base value added VA0, numeraire per month.
    pub va0: Vec<f64>,
    /// Base employment L0, effective labour units. See [`EconInputs::set_base_point`].
    pub l0: Vec<f64>,
    /// Value added the calibration matches (pack VA for traded goods).
    pub va_target: Vec<f64>,
    /// Putty-clay input coefficients (ADR 0020): units of each good per unit of output,
    /// aggregated over the enterprise's capacity vintages. P2 has one vintage, `column`.
    pub coef: Rows<f64>,
    /// The 2000 vintage, which S09 FixedLeontief runs on: the country's ICIO cost shares at
    /// base delivered prices ([`EconInputs::set_coefficients`]) or at the calibrated prices
    /// (ADR 0089, [`EconInputs::calibrate`]).
    pub column: Rows<f64>,
    /// Value-added coefficient a_VA, real VA per unit of output: 1 - sum_k coef_k q_k at base
    /// prices for the base column, 1 - sum_k a_kg (the cost shares at the calibrated prices)
    /// for a calibrated one.
    pub a_va: Vec<f64>,
}

/// The countries' currencies (ADR 0525): ISO 4217 codes in order of first appearance over the
/// countries, and each country's index into them, the `of_country` of
/// `EconWorld::with_currencies`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CurrencyMap {
    /// ISO 4217 code of each currency.
    pub codes: Vec<String>,
    /// Index into `codes` of each country, in pack country order.
    pub of_country: Vec<u32>,
    /// Every period of each country in time order, in pack country order, from which replay
    /// emits the union entries (ADR 0670); empty where the table was not read.
    pub periods: Vec<Vec<ceteris_run::CurrencyPeriod>>,
}

/// A currency's central bank on 2000-01-01 (RFC 0473, ADRs 0677 to 0680): its regime, start
/// r* and g, target and slopes, annual fractions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BankStart {
    /// The currency it pegs to, an index into `CurrencyMap::codes`; `None` unpegged.
    pub anchor: Option<u32>,
    /// Ilzetzki, Reinhart and Rogoff coarse class (ADR 0485): 1 peg, 4 float, 5 freely falling.
    pub irr_class: u8,
    pub r_star: f64,
    /// Trend growth g0, the HLW filter's start (ADR 0681).
    pub g: f64,
    pub pi_star: f64,
    /// Consumer price inflation over the year before the run, the target where it is not known.
    pub inflation: f64,
    pub a_pi: f64,
    pub a_y: f64,
    /// Foreign reserves of the December before over that year's output, `None` where not known (RFC 0651).
    pub reserves: Option<f64>,
}

/// All static data of a P2 world.
///
/// The base point (`ProvinceData::w0`, `EntData::l0`) is data here, not derived at load: the
/// builder of the inputs fills it once with [`EconInputs::set_base_point`] (the data state) or
/// reads it from the calibration tables ([`EconInputs::calibrate`]), and `EconWorld::new` uses
/// it as given.
#[derive(Clone, Debug, Default)]
pub struct EconInputs {
    /// The goods of the pack (`econ_goods`); every goods-indexed field has one entry per good.
    pub goods: Goods,
    /// What the pack says of goods other than the ten, by which [`EconInputs::trade_params`] picks their parameters.
    pub pack_goods: Option<PackGoods>,
    pub network: Network,
    /// Weight per value w_g, tonnes per unit.
    pub weight: Vec<f64>,
    pub wedges: Wedges,
    pub countries: Countries,
    pub provinces: ProvinceData,
    pub pops: PopData,
    pub enterprises: EntData,
    /// The calibrated steady state a world starts from (ADR 0089, stage 5); `None` starts
    /// from the data state. Not in the digest: snapshots carry the state.
    pub steady: Option<Arc<Steady>>,
    /// P05 per good of the calibration (ADRs 0092, 0276), which its steady state was solved at;
    /// `None` uncalibrated. [`EconInputs::trade_params`] carries it into the trade parameters.
    pub border_nu: Option<Vec<f64>>,
    /// Whether the calibration was solved under the approved storage values
    /// (`TradeParams::with_storage`, RFC 0286 screen), which its static digest records;
    /// [`EconInputs::trade_params`] then turns storage on. False uncalibrated.
    pub storage: bool,
    /// Whether the calibration was solved under the rational-expectations storage switch (RFC
    /// 0419, ADR 0541) as well as the approved storage values, which its static digest records;
    /// [`EconInputs::trade_params`] then turns the switch on, at [`Self::supply_shock_sigma`].
    /// False uncalibrated.
    pub re_storage: bool,
    /// P189 per good, the supply-shock size the switch solves its policies at (ADR 0536), from
    /// the pack's `econ_supply_shocks` table, NaN for a good it has no row for; `None` where the
    /// pack has no table (the fixture, packs before #960).
    pub supply_shock_sigma: Option<Vec<f64>>,
    /// Each country's currency on 2000-01-01 from the pack's `econ_currencies` (ADRs 0525,
    /// 0526), which `section.currencies` builds the layer from (ADR 0527); `None` where the pack
    /// has no table (the fixture, packs before #734).
    pub currencies: Option<CurrencyMap>,
    /// Each currency's central bank on 2000-01-01 from the pack's `econ_monetary` (ADR 0682), in
    /// the order of `currencies`' codes, which `section.monetary` builds policy from; `None`
    /// where the pack has no table.
    pub monetary: Option<Vec<BankStart>>,
    /// Each country's public finances in 2000 from the pack's fiscal tables (ADR 0883), which
    /// `section.fiscal` starts from; `None` without them. Out of the digest: the government they
    /// build is in the world's state.
    pub fiscal: Option<Arc<Vec<crate::fiscal_start::CountryStart>>>,
    /// Each country's banks at the start of 2000 from the pack's `econ_banks` (RFC 0589), which
    /// `section.banks` opens; `None` without it, and for a country without 2000 balance sheets
    /// (ADR 0369). Out of the digest, as `fiscal`.
    pub banks: Option<Arc<Vec<Option<crate::banks::CountryBanks>>>>,
    /// The pack's population tables (ADRs 0716 to 0721), which `section.population` builds the
    /// population section from; `None` where the pack has no `econ_cohorts` (the fixture, packs
    /// before #949).
    pub population: Option<Arc<crate::pop::PackTables>>,
    /// Each country's fuel taxes less fuel subsidies at the origin over GDP, from the pack's
    /// `econ_energy_wedges` (ADR 0999), which `section.energy_policy` starts from; `None` without
    /// it. Out of the digest, as `fiscal`.
    pub energy: Option<Arc<Vec<f64>>>,
    /// The part of each country's oil and gas extraction and of its power that the state owned in 2000, over value added,
    /// from the pack's `econ_state_share` (ADR 1215), which `section.state_cells` starts from; `None` without it. Out of the
    /// digest, as `fiscal`.
    pub state_share: Option<Arc<Vec<[f64; 2]>>>,
    /// Each country's greenhouse gas emissions a year at the origin, from the pack's `econ_emissions` (RFC 0680), which
    /// [`EconWorld::emissions`](crate::world::EconWorld::emissions) moves with the run; `None` without it. Out of the digest,
    /// which no system's reading depends on.
    pub emissions: Option<Arc<Vec<crate::emissions::BySource>>>,
    /// Each country's productivity and human capital against the United States' at the origin, from the pack's
    /// `econ_catch_up` (RFC 0691), which `section.catch_up` starts from; `None` without it. Out of the digest, as `migrants`.
    pub catch_up: Option<Arc<crate::catch_up::Start>>,
    /// Migrants and movers by country pair from the pack's `econ_migrants` (ADR 0988), which
    /// `section.migration` starts from; `None` without it. Out of the digest: the migration they
    /// build is in the world's state.
    pub migrants: Option<Arc<crate::migration_start::Migrants>>,
    /// Persons by settlement class from the pack's `econ_settlement` (ADR 0995), which
    /// `section.settlement` starts from; `None` without it. Out of the digest, as `migrants`.
    pub settlement: Option<Arc<crate::settlement_start::SettlementStart>>,
    /// Each country's skill premium and its sectors' tertiary pay shares from the pack's
    /// `econ_skill_premium` and `econ_sector_skill` (RFC 0584), which `section.skills` starts from; `None` without it. Out of the
    /// digest, as `migrants`.
    pub skills: Option<Arc<crate::segments::SkillStart>>,
    /// Whether the calibration was solved at the fitted good-2 theta (`TradeParams::fitted`,
    /// #667), which its static digest records; [`EconInputs::trade_params`] then carries it.
    /// False uncalibrated and for tables exported before the fit.
    pub fitted: bool,
    /// The calibration's elasticities of each market's price loop (ADR 0263), which cap its
    /// price gain; `None` uncalibrated, where every market runs kappa1.
    pub market_elasticity: Option<MarketElasticity>,
    /// The chokepoints of the pack's transport graph and the network without some of them, which `section.chokepoints` closes by
    /// chance (RFC 0679); `None` without a graph. Out of the digest: the network that a world runs on is in it.
    pub chokepoints: Option<crate::chokepoint::Chokepoints>,
}

impl EconInputs {
    /// The currency-union entries replay emits (ADR 0670), ticked from the date the currency
    /// map is taken on: none with the policy family off or without the currency table.
    pub fn union_entry_edits(
        &self,
        sel: ceteris_run::ReplaySel,
    ) -> Result<Vec<ceteris_run::Edit>, ceteris_run::ReplayError> {
        match &self.currencies {
            Some(map) => {
                ceteris_run::union_entry_edits(sel, crate::currency::CURRENCY_DATE, &map.periods)
            }
            None => Ok(Vec::new()),
        }
    }

    /// `edits` with the currency-union entries replay `sel` emits, in tick order: the log a run
    /// applies (ADR 0670). Within a tick a user's edits come before replay's
    /// (`ceteris_run::branch::due`), as tape rows do.
    pub fn with_replay(
        &self,
        sel: ceteris_run::ReplaySel,
        edits: impl IntoIterator<Item = ceteris_run::Edit>,
    ) -> Result<Vec<ceteris_run::Edit>, ceteris_run::ReplayError> {
        let mut log = self.union_entry_edits(sel)?;
        log.extend(edits);
        log.sort_by_key(|e| e.tick);
        Ok(log)
    }

    /// The edit log branch `branch` of `scenario` runs: replay's events and the edits of the
    /// branch and its ancestors before each fork (RFC 0517). The CLI runs it whole; a
    /// workbench runs the replay part on every branch.
    pub fn scenario_log(
        &self,
        scenario: &ceteris_run::Scenario,
        branch: &str,
    ) -> Result<Vec<ceteris_run::Edit>, String> {
        let edits = scenario.edits_of(branch).map_err(|e| e.to_string())?;
        self.with_replay(scenario.replay, edits)
            .map_err(|e| e.to_string())
    }

    /// The default trade parameters with the calibrated border friction, where there is one:
    /// the parameters the calibrated steady state holds under, mapped onto these inputs' goods
    /// ([`TradeParams::for_goods`]; the identity for the P2 goods).
    pub fn trade_params(&self) -> TradeParams {
        let base = if self.fitted {
            TradeParams::fitted()
        } else {
            TradeParams::default()
        };
        let default = if self.storage {
            base.with_storage()
        } else {
            base
        };
        let default = self.for_own_goods(default);
        TradeParams {
            border_nu: self.border_nu.clone().unwrap_or(default.border_nu),
            re_storage: self.re_storage.then(|| self.re_storage_params()),
            ..default
        }
    }

    /// `trade`, of the ten goods, mapped onto these inputs' goods: by what the pack says of them, else [`TradeParams::for_goods`].
    pub fn for_own_goods(&self, trade: TradeParams) -> TradeParams {
        match &self.pack_goods {
            Some(of) => trade.for_pack(self.goods.clone(), of),
            None => trade.for_goods(self.goods.clone()),
        }
    }

    /// The switch's parameters at these inputs' P189 (ADR 0536) and P190's value: a good with no
    /// sigma has NaN, which `TradeParams::check_storage` refuses at a stored good.
    pub fn re_storage_params(&self) -> ReStorage {
        ReStorage {
            sigma: self
                .supply_shock_sigma
                .clone()
                .unwrap_or_else(|| vec![f64::NAN; self.n_goods()]),
            normal_gain: ReStorage::NORMAL_GAIN,
        }
    }

    pub fn n_goods(&self) -> usize {
        self.goods.n()
    }

    pub fn n_countries(&self) -> usize {
        self.countries.s_l.len()
    }

    pub fn n_provinces(&self) -> usize {
        self.provinces.country.len()
    }

    /// Each country's base value added a month, its base nominal GDP.
    pub fn base_gdp(&self) -> Vec<f64> {
        let mut gdp = vec![0.0; self.n_countries()];
        for (&i, &va) in self.enterprises.province.iter().zip(&self.enterprises.va0) {
            gdp[self.country_of(i as usize)] += va;
        }
        gdp
    }

    pub fn n_pops(&self) -> usize {
        self.pops.province.len()
    }

    pub fn n_enterprises(&self) -> usize {
        self.enterprises.province.len()
    }

    /// Country of province `i`.
    pub fn country_of(&self, i: usize) -> usize {
        usize::from(self.provinces.country[i])
    }

    /// Each pop's share of its country's profit pool: `PopData::dividend`, or its population
    /// share N_k / N_c (0 in a country without people).
    pub fn pop_dividend_shares(&self) -> Vec<f64> {
        if !self.pops.dividend.is_empty() {
            return self.pops.dividend.clone();
        }
        let mut people = vec![0.0; self.n_countries()];
        for k in 0..self.n_pops() {
            people[self.country_of(self.pops.province[k] as usize)] += self.pops.population[k];
        }
        (0..self.n_pops())
            .map(|k| {
                let n = people[self.country_of(self.pops.province[k] as usize)];
                if n > 0.0 {
                    self.pops.population[k] / n
                } else {
                    0.0
                }
            })
            .collect()
    }

    /// Fills `PopData::dividend` from `Countries::wealth` (ADR 0308), once, after
    /// the base point: each country's pops are ranked by the mixture of their lognormal incomes
    /// at their base incomes per person with dividends per person and the within-pop dispersion
    /// those imply ([`crate::wealth::dividend_shares`]). Without wealth shares, empty.
    pub fn set_dividend_shares(&mut self, params: &EconParams) {
        self.pops.dividend.clear();
        if self.countries.wealth.is_empty() {
            return;
        }
        let income = crate::world::pop_base_income(self, params);
        let mut members = vec![Vec::new(); self.n_countries()];
        for k in 0..self.n_pops() {
            members[self.country_of(self.pops.province[k] as usize)].push(k);
        }
        let mut dividend = vec![0.0; self.n_pops()];
        for (c, ks) in members.iter().enumerate() {
            let pops: Vec<(f64, f64)> = ks
                .iter()
                .map(|&k| (self.pops.population[k], income[k]))
                .collect();
            let sigma = crate::demand::within_sigma(self.countries.gini[c], &pops);
            let w = &self.countries.wealth[c];
            let shares = crate::wealth::dividend_shares(&[w[0], w[1], w[2]], &pops, sigma);
            for (&k, d) in ks.iter().zip(shares) {
                dividend[k] = d;
            }
        }
        self.pops.dividend = dividend;
    }

    /// Labour share of enterprise `e`: its country's for its good (ADR 0104), else national.
    pub fn ent_s_l(&self, e: usize) -> f64 {
        let c = self.country_of(self.enterprises.province[e] as usize);
        if self.countries.s_l_good.is_empty() {
            self.countries.s_l[c]
        } else {
            self.countries.s_l_good[c][usize::from(self.enterprises.good[e])]
        }
    }

    /// Input coefficient a_kg of country `c`: units of `k` per unit of `g`.
    pub fn a(&self, c: usize, k: usize, g: usize) -> f64 {
        self.countries.io[c][k * self.n_goods() + g]
    }

    /// Whether the countries carry critical-input weights `Countries::phi`, which S24 needs.
    pub fn has_phi(&self) -> bool {
        !self.countries.phi.is_empty()
    }

    /// Binding weight phi of input `k` in enterprise `e`'s good (ADR 0577), 1 without weights.
    pub fn phi(&self, e: usize, k: usize) -> f64 {
        if !self.has_phi() {
            return 1.0;
        }
        let (c, g) = (
            self.country_of(self.enterprises.province[e] as usize),
            usize::from(self.enterprises.good[e]),
        );
        self.countries.phi[c][k * self.n_goods() + g]
    }

    /// Putty-clay input coefficient of enterprise `e`: units of `k` per unit of its output.
    pub fn coef(&self, e: usize, k: usize) -> f64 {
        self.enterprises.coef[e][k]
    }

    /// Fills `ProvinceData::base_price` and `ProvinceData::gamma` from sourcing at prices 1
    /// over the kernel of this network under `trade` ([`crate::world::base_delivered_prices`]).
    pub fn set_base_prices(&mut self, trade: &TradeParams) {
        (self.provinces.base_price, self.provinces.gamma) =
            crate::world::base_delivered_prices(self, trade);
    }

    /// Sets each country's price level p_c to `levels` (ADR 0098) and what follows from it in
    /// the data state: A = 1 / p_c for local enterprises (1 for traded ones), the base prices
    /// under `trade` and the coefficients, so that values, cost shares and the base point stay
    /// those of the data.
    pub fn set_price_levels(&mut self, levels: Vec<f64>, trade: &TradeParams) {
        self.countries.price_level = levels;
        for e in 0..self.n_enterprises() {
            self.enterprises.a[e] = 1.0 / self.base_output_price(e);
        }
        self.set_base_prices(trade);
        self.set_coefficients();
    }

    /// Price of good `g` at province `i` in the data state: 1 for traded goods, the country's
    /// price level p_c for local goods (ADR 0098).
    pub fn data_state_price(&self, i: usize, g: usize) -> f64 {
        if self.goods.is_traded(g) {
            1.0
        } else {
            self.countries.price_level[self.country_of(i)]
        }
    }

    /// p_o of enterprise `e`: the data state's price of its output at its province.
    pub fn base_output_price(&self, e: usize) -> f64 {
        let ent = &self.enterprises;
        self.data_state_price(ent.province[e] as usize, usize::from(ent.good[e]))
    }

    /// Sets the network's route taus to the kernel's least-cost factors (S05) under `trade`,
    /// from each good's legs as the kernel picks them (its good legs, ADR 0279, else the bulk
    /// legs for the bulk classes' goods, ADR 0247), with each good's leg hours, and drops the
    /// bulk and good legs, since route taus exclude both. The world then runs with the bulk
    /// freight rate off; its kernel is the one of these inputs at `trade`. Folding bulk legs
    /// drops the sea paths too: the bulk goods' routes are gone, so the world records no
    /// shipping density (ADR 0655).
    pub fn fold_bulk_into_route_taus(&mut self, trade: &TradeParams) {
        let bulk = self.network.bulk.take();
        let good_legs = self.network.good_legs.take();
        if bulk.is_some() {
            self.network.sea_paths = None;
        }
        let (weight, n) = (&self.weight, self.n_goods());
        let on_bulk = |g: usize| {
            bulk.as_ref()
                .is_some_and(|b| b.classes[usize::from(trade.freight_class[g])])
        };
        let factors = |base: &[Leg], bulk: Option<&Vec<Leg>>, pick: fn(&LegSet) -> &Vec<Leg>| {
            let leg = |i: usize, g: usize| match &good_legs {
                Some(gl) if g < gl.set.len() => &pick(&gl.sets[usize::from(gl.set[g])])[i],
                _ => bulk.filter(|_| on_bulk(g)).map_or(&base[i], |b| &b[i]),
            };
            let taus = Rows::from_flat(
                (0..base.len())
                    .flat_map(|i| {
                        (0..n).map(move |g| {
                            let l = leg(i, g);
                            // the kernel's least-cost factor, bit for bit
                            1.0 + l.cost_per_t * weight[g] + trade.time_cost[g] * l.hours / 24.0
                        })
                    })
                    .collect(),
                n,
            );
            let hours = Rows::from_flat(
                (0..base.len())
                    .flat_map(|i| (0..n).map(move |g| leg(i, g).hours))
                    .collect(),
                n,
            );
            (taus, hours)
        };
        let net = &self.network;
        let (domestic, domestic_hours) =
            factors(&net.domestic, bulk.as_ref().map(|b| &b.domestic), |s| {
                &s.domestic
            });
        let (access, access_hours) =
            factors(&net.access, bulk.as_ref().map(|b| &b.access), |s| &s.access);
        let (crossings, crossing_hours) =
            factors(&net.crossings, bulk.as_ref().map(|b| &b.crossings), |s| {
                &s.crossings
            });
        self.network.route_taus = Some(LegTaus {
            domestic,
            access,
            crossings,
            domestic_hours,
            access_hours,
            crossing_hours,
        });
    }

    /// Fills every enterprise's 2000 column with [`EconInputs::cost_share_column`], its
    /// coefficients with that one vintage (ADR 0020) and a_VA with [`EconInputs::base_a_va`].
    /// Needs the base prices.
    pub fn set_coefficients(&mut self) {
        let column = Rows::from_rows(
            self.n_goods(),
            (0..self.n_enterprises()).map(|e| self.cost_share_column(e)),
        );
        self.enterprises.a_va = (0..self.n_enterprises())
            .map(|e| self.base_a_va(e, &column[e]))
            .collect();
        self.enterprises.coef = column.clone();
        self.enterprises.column = column;
    }

    /// The ICIO column of enterprise `e`'s country and sector, a_kg for every k: cost shares
    /// of output at base prices.
    pub fn country_column(&self, e: usize) -> Vec<f64> {
        let c = self.country_of(self.enterprises.province[e] as usize);
        let g = usize::from(self.enterprises.good[e]);
        (0..self.n_goods()).map(|k| self.a(c, k, g)).collect()
    }

    /// The 2000 column of enterprise `e`, which S09 FixedLeontief runs on.
    pub fn base_column(&self, e: usize) -> &[f64] {
        &self.enterprises.column[e]
    }

    /// Physical coefficients of enterprise `e` from its country's cost shares (owner decision,
    /// 2026-10-25): coef_k = a_kg p_o / q_k, q_k the base delivered price of k at its province
    /// and p_o that of its output ([`EconInputs::base_output_price`], ADR 0098), so at base
    /// prices every input's cost share is the ICIO share; 0 where k is unreachable.
    pub fn cost_share_column(&self, e: usize) -> Vec<f64> {
        let q = &self.provinces.base_price[self.enterprises.province[e] as usize];
        let (a, p_o) = (self.country_column(e), self.base_output_price(e));
        (0..a.len())
            .map(|k| if a[k] > 0.0 { a[k] * p_o / q[k] } else { 0.0 })
            .collect()
    }

    /// Value-added coefficient of coefficients `coef` of enterprise `e` at the base prices of
    /// its province: a_VA = 1 - sum_k coef_k q_k / p_o over reachable inputs (1 - sum_k a_kg
    /// for the base column).
    pub fn base_a_va(&self, e: usize, coef: &[f64]) -> f64 {
        let q = &self.provinces.base_price[self.enterprises.province[e] as usize];
        1.0 - (0..coef.len())
            .filter(|&k| coef[k] > 0.0)
            .map(|k| coef[k] * q[k])
            .sum::<f64>()
            / self.base_output_price(e)
    }

    /// Whether every enterprise's coefficients are its 2000 column (one vintage), so that
    /// both S09 settings read the same numbers.
    pub fn one_vintage(&self) -> bool {
        self.enterprises.coef == self.enterprises.column
    }

    /// Whether some country has a nonzero drift (ADR 0103), so that the S23 switch and P153
    /// change the run.
    pub fn has_drift(&self) -> bool {
        let c = &self.countries;
        c.drift_a.iter().chain(&c.drift_f).any(|&g| g != 0.0)
    }

    /// Whether some country has a nonzero transfer share (ADR 0100), so that the S22 switch
    /// changes the run; without one all three settings run alike.
    pub fn has_transfers(&self) -> bool {
        let c = &self.countries;
        c.transfer
            .iter()
            .chain(c.transfer_path.as_flat())
            .any(|&s| s != 0.0)
    }

    /// Whether some country has a nonzero foreign-owned share (ADR 0310), so that the world
    /// dividend account opens.
    pub fn has_foreign(&self) -> bool {
        self.countries.foreign.as_flat().iter().any(|&f| f != 0.0)
    }

    /// Foreign-owned share of enterprise `e`'s payout: its country's share of its good, 0
    /// without foreign shares.
    pub fn ent_foreign(&self, e: usize) -> f64 {
        if self.countries.foreign.is_empty() {
            return 0.0;
        }
        let c = self.country_of(self.enterprises.province[e] as usize);
        self.countries.foreign[c][usize::from(self.enterprises.good[e])]
    }

    /// Adds each host's foreign-owned profits `abroad` to its owners' `pool` by its parent
    /// vector (ADR 0310); nothing without foreign shares.
    pub fn pay_abroad(&self, abroad: &[f64], pool: &mut [f64]) {
        for (h, &paid) in abroad.iter().enumerate().filter(|(_, x)| **x > 0.0) {
            for (slot, &o) in pool.iter_mut().zip(&self.countries.owners[h]) {
                *slot += o * paid;
            }
        }
    }

    /// Value-added coefficient a_VA = 1 - sum_k a_kg of sector `g` in country `c`.
    pub fn a_va(&self, c: usize, g: usize) -> f64 {
        1.0 - (0..self.n_goods()).map(|k| self.a(c, k, g)).sum::<f64>()
    }

    /// Effective labour supply per province, L^s_i = sum_k e_k LF_k (P42 `edu_eff`).
    pub fn labour_supply(&self, edu_eff: &[f64; N_EDU]) -> Vec<f64> {
        let mut out = vec![0.0; self.n_provinces()];
        for k in 0..self.n_pops() {
            let i = self.pops.province[k] as usize;
            out[i] += edu_eff[usize::from(self.pops.edu[k])] * self.pops.labour_force[k];
        }
        out
    }

    /// Fills the base point from VA0 (ADR 0089): w0_i = sum_g s_L VA0_ig / ((1 - u*_i)
    /// L^s_i) and L0_ig = s_L VA0_ig / w0_i, so base wages clear base employment at the
    /// natural rate. Panics for a province with no value added or no labour supply.
    pub fn set_base_point(&mut self, edu_eff: &[f64; N_EDU]) {
        let supply = self.labour_supply(edu_eff);
        let mut bill = vec![0.0; self.n_provinces()];
        for e in 0..self.n_enterprises() {
            let i = self.enterprises.province[e] as usize;
            bill[i] += self.ent_s_l(e) * self.enterprises.va0[e];
        }
        self.provinces.w0 = (0..self.n_provinces())
            .map(|i| {
                assert!(
                    bill[i] > 0.0 && supply[i] > 0.0,
                    "province {i} needs value added and labour for a base wage"
                );
                bill[i] / ((1.0 - self.countries.u_star[self.country_of(i)]) * supply[i])
            })
            .collect();
        self.enterprises.l0 = (0..self.n_enterprises())
            .map(|e| {
                let i = self.enterprises.province[e] as usize;
                self.ent_s_l(e) * self.enterprises.va0[e] / self.provinces.w0[i]
            })
            .collect();
    }

    /// Panics with the first broken contract: lengths, sort orders, ranges.
    pub fn validate(&self) {
        let (nc, np, n) = (self.n_countries(), self.n_provinces(), self.n_goods());
        let widths = [
            self.weight.len(),
            self.border_nu.as_ref().map_or(n, Vec::len),
            self.countries.omega.width(),
            self.countries.io.width() / n.max(1),
            self.provinces.base_price.width(),
            self.provinces.gamma.width(),
            self.enterprises.coef.width(),
            self.enterprises.column.width(),
        ];
        assert!(
            widths.iter().all(|&w| w == n),
            "goods-indexed data not sized to the {n} goods: {widths:?}"
        );
        let c = &self.countries;
        assert!(
            c.omega.len() == nc
                && c.io.len() == nc
                && c.unemployment.len() == nc
                && c.u_star.len() == nc
                && c.gini.len() == nc
                && c.price_level.len() == nc
                && c.pigl.as_ref().is_none_or(|w| w.len() == nc)
                && (c.transfer.is_empty() || c.transfer.len() == nc)
                && (c.gov.is_empty() || (c.gov.len() == nc && c.gov.width() == n))
                && c.inv.len() == c.gov.len()
                && (c.s_l_good.is_empty() || (c.s_l_good.len() == nc && c.s_l_good.width() == n))
                && (c.wealth.is_empty() || (c.wealth.len() == nc && c.wealth.width() == 3))
                && (c.inv.is_empty() || c.inv.width() == n)
                && (c.transfer_path.is_empty()
                    || (c.transfer_path.len() == nc && c.transfer_path.width() == TRANSFER_YEARS))
                && (c.foreign.is_empty() || (c.foreign.len() == nc && c.foreign.width() == n))
                && c.owners.len() == c.foreign.len()
                && [0, nc].contains(&c.investment_elasticity.len())
                && (c.owners.is_empty() || c.owners.width() == nc)
                && (c.phi.is_empty() || (c.phi.len() == nc && c.phi.width() == n * n)),
            "country columns disagree in length"
        );
        assert!(
            c.phi.as_flat().iter().all(|w| (0.0..=1.0).contains(w)),
            "binding weights phi must lie in [0, 1]"
        );
        assert_eq!(
            self.wedges.n_countries(),
            nc,
            "wedges cover a different country count"
        );
        for k in 0..nc {
            assert!(
                c.s_l[k] > 0.0 && c.s_l[k] < 1.0,
                "country {k}: labour share {}",
                c.s_l[k]
            );
            if !c.wealth.is_empty() {
                let w = &c.wealth[k];
                assert!(
                    w.iter().all(|&x| x >= 0.0) && (w.iter().sum::<f64>() - 1.0).abs() < 1e-9,
                    "country {k}: wealth shares {w:?}"
                );
            }
            if !c.gov.is_empty() {
                // on the scale of `omega`, as the layout's split reads them
                let (g, i) = (&c.gov[k], &c.inv[k]);
                let total: f64 = c.omega[k].iter().sum();
                let households = 1.0 - (g.iter().sum::<f64>() + i.iter().sum::<f64>()) / total;
                assert!(
                    g.iter().chain(i).all(|&x| x >= 0.0) && households > 0.0,
                    "country {k}: government and investment shares leave households {households}"
                );
            }
            if !c.foreign.is_empty() {
                let (f, o) = (&c.foreign[k], &c.owners[k]);
                assert!(
                    f.iter().all(|&x| (0.0..1.0).contains(&x)) && o.iter().all(|&x| x >= 0.0),
                    "country {k}: foreign shares {f:?}, owners {o:?}"
                );
                assert!(
                    f.iter().all(|&x| x == 0.0) || (o.iter().sum::<f64>() - 1.0).abs() < 1e-9,
                    "country {k}: owners sum to {}",
                    o.iter().sum::<f64>()
                );
            }
            if !c.s_l_good.is_empty() {
                assert!(
                    c.s_l_good[k].iter().all(|&s| s > 0.0 && s < 1.0),
                    "country {k}: labour shares {:?}",
                    &c.s_l_good[k]
                );
            }
            assert!(
                (0.0..1.0).contains(&c.unemployment[k]),
                "country {k}: unemployment {}",
                c.unemployment[k]
            );
            assert!(
                (0.0..1.0).contains(&c.u_star[k]),
                "country {k}: natural rate {}",
                c.u_star[k]
            );
            assert!(
                c.price_level[k] > 0.0 && c.price_level[k].is_finite(),
                "country {k}: price level {}",
                c.price_level[k]
            );
            assert!(
                (0.0..1.0).contains(&c.gini[k]),
                "country {k}: Gini {}",
                c.gini[k]
            );
            assert!(
                c.omega[k].iter().all(|&w| w >= 0.0) && c.omega[k].iter().any(|&w| w > 0.0),
                "country {k}: final demand shares {:?}",
                &c.omega[k]
            );
            assert!(
                c.io[k].iter().all(|&a| a >= 0.0),
                "country {k}: negative input coefficient"
            );
            for g in 0..self.n_goods() {
                assert!(
                    self.a_va(k, g) > 0.0,
                    "country {k} sector {g}: no value added"
                );
            }
        }

        let p = &self.provinces;
        assert!(
            p.population.len() == np
                && p.w0.len() == np
                && p.base_price.len() == np
                && p.gamma.len() == np,
            "province columns disagree in length; fill base prices with set_base_prices"
        );
        assert!(
            p.base_price
                .iter()
                .all(|q| q.iter().all(|&x| x > 0.0 && !x.is_nan())),
            "base delivered prices must be positive"
        );
        assert!(
            p.gamma
                .iter()
                .all(|g| g.iter().all(|&x| x > 0.0 && x.is_finite())),
            "selection constants must be positive and finite"
        );
        assert_eq!(
            p.country, self.network.province_country,
            "province countries differ from the network"
        );
        assert!(
            p.country.iter().all(|&k| usize::from(k) < nc),
            "province country out of range"
        );
        assert!(
            p.w0.iter().all(|&w| w.is_finite() && w > 0.0),
            "base wages must be finite and positive; fill them with set_base_point"
        );
        assert!(
            p.pack.is_empty() || (p.pack.len() == np && p.pack.is_sorted_by(|a, b| a < b)),
            "pack provinces must be one per province, increasing"
        );

        let pp = &self.pops;
        let n = pp.province.len();
        assert!(
            pp.edu.len() == n && pp.labour_force.len() == n && pp.population.len() == n,
            "pop columns disagree in length"
        );
        for k in 0..n {
            assert!(
                (pp.province[k] as usize) < np,
                "pop {k}: province out of range"
            );
            assert!(
                k == 0 || pp.province[k - 1] <= pp.province[k],
                "pops not sorted by province at {k}"
            );
            assert!(usize::from(pp.edu[k]) < N_EDU, "pop {k}: education level");
            assert!(
                pp.labour_force[k] >= 0.0 && pp.labour_force[k] <= pp.population[k],
                "pop {k}: labour force {} of population {}",
                pp.labour_force[k],
                pp.population[k]
            );
        }

        let e = &self.enterprises;
        let n = e.province.len();
        assert!(
            e.good.len() == n
                && e.a.len() == n
                && e.va0.len() == n
                && e.l0.len() == n
                && e.va_target.len() == n
                && e.coef.len() == n
                && e.column.len() == n
                && e.a_va.len() == n,
            "enterprise columns disagree in length"
        );
        for k in 0..n {
            assert!((e.province[k] as usize) < np, "enterprise {k}: province");
            assert!(
                usize::from(e.good[k]) < self.n_goods(),
                "enterprise {k}: good"
            );
            assert!(
                k == 0 || (e.province[k - 1], e.good[k - 1]) < (e.province[k], e.good[k]),
                "enterprises not sorted by (province, good) or duplicated at {k}"
            );
            assert!(
                e.a[k] > 0.0 && e.va0[k] >= 0.0 && e.l0[k] >= 0.0,
                "enterprise {k}: A {}, VA0 {}, L0 {}",
                e.a[k],
                e.va0[k],
                e.l0[k]
            );
            assert!(
                e.a[k].is_finite()
                    && e.va0[k].is_finite()
                    && e.l0[k].is_finite()
                    && e.va_target[k].is_finite(),
                "enterprise {k}: non-finite data"
            );
            for coef in [&e.coef[k], &e.column[k]] {
                assert!(
                    coef.iter().all(|a| a.is_finite() && *a >= 0.0),
                    "enterprise {k}: input coefficients {coef:?}; fill them with set_coefficients"
                );
            }
            assert!(
                e.a_va[k] > 0.0 && e.a_va[k] <= 1.0,
                "enterprise {k}: value-added coefficient {}",
                e.a_va[k]
            );
        }
    }

    /// BLAKE3 of a canonical encoding of every field.
    pub fn digest(&self) -> Hash {
        self.digest_with(true)
    }

    /// [`EconInputs::digest`] without the network, which snapshots name by
    /// [`network_digest`].
    pub fn base_digest(&self) -> Hash {
        self.digest_with(false)
    }

    fn digest_with(&self, with_network: bool) -> Hash {
        // destructured so a new field cannot be left out of the digest
        let EconInputs {
            goods,
            // the default trade parameters it picks; the world digests the trade parameters
            pack_goods: _,
            network,
            weight,
            wedges,
            countries,
            provinces,
            pops,
            enterprises,
            // the initial state, which snapshots carry
            steady: _,
            // the default trade parameters it picks; the world digests the trade parameters
            storage: _,
            re_storage: _,
            // read by the switch only, whose digest encodes it
            supply_shock_sigma: _,
            // read by section.currencies only; the layer it builds is in the world's state
            currencies: _,
            // read by section.monetary only; the policy it builds is in the world's state
            monetary: _,
            // read by section.fiscal only, as `monetary` is by its section
            fiscal: _,
            banks: _,
            energy: _,
            state_share: _,
            // read by no system, only by the emissions of a month
            emissions: _,
            catch_up: _,
            migrants: _,
            settlement: _,
            skills: _,
            // read by section.population only; the cohorts and demography it builds are in the
            // world's state
            population: _,
            fitted: _,
            chokepoints: _,
            border_nu,
            market_elasticity,
        } = self;
        let Network {
            province_country,
            gateway_country,
            gateway_mass,
            domestic,
            access,
            crossings,
            route_taus,
            bulk,
            good_legs,
            pair_distance,
            // an observable's input, which no system reads (ADR 0655)
            sea_paths: _,
        } = network;
        let Countries {
            omega,
            gov,
            inv,
            io,
            phi,
            s_l,
            s_l_good,
            // acts only through `PopData::dividend`, which is derived from it
            wealth: _,
            unemployment,
            u_star,
            gini,
            pigl,
            price_level,
            transfer,
            transfer_path,
            foreign,
            owners,
            drift_a,
            drift_f,
            // read by section.investment_rule only; the rule it builds is in the world's state
            investment_elasticity: _,
        } = countries;
        let ProvinceData {
            country,
            population,
            w0,
            pack,
            base_price,
            gamma,
        } = provinces;
        let PopData {
            province: pop_province,
            edu,
            labour_force,
            population: pop_population,
            dividend,
        } = pops;
        let EntData {
            province: ent_province,
            good,
            a,
            va0,
            l0,
            va_target,
            coef,
            column,
            a_va,
        } = enterprises;

        let mut e = Encoder::default();
        b"ceteris-econ-inputs-1".iter().for_each(|&b| e.u8(b));
        // the goods table only where it is not P2's, so P2 worlds keep their digest
        if *goods != Goods::p2() {
            b"goods".iter().for_each(|&b| e.u8(b));
            e.count(goods.n());
            for name in &goods.name {
                e.count(name.len());
                name.bytes().for_each(|b| e.u8(b));
            }
            e.count(goods.traded);
            e.bools(&goods.storable);
            goods.group.iter().for_each(|&g| e.u8(g));
        }
        if with_network {
            u16s(&mut e, province_country);
            u16s(&mut e, gateway_country);
            e.f64s(gateway_mass);
            for legs in [domestic, access, crossings] {
                encode_legs(&mut e, legs);
            }
        }
        e.f64s(weight);
        e.count(wedges.tariff.len());
        wedges.tariff.iter().for_each(|t| e.u32(t.to_bits()));
        e.f64s(omega.as_flat());
        e.f64s(io.as_flat());
        e.f64s(s_l);
        e.f64s(unemployment);
        e.f64s(u_star);
        e.f64s(gini);
        u16s(&mut e, country);
        e.f64s(population);
        e.f64s(w0);
        e.f64s(base_price.as_flat());
        e.f64s(gamma.as_flat());
        e.u32s(pop_province);
        e.count(edu.len());
        edu.iter().for_each(|&b| e.u8(b));
        e.f64s(labour_force);
        e.f64s(pop_population);
        e.u32s(ent_province);
        e.count(good.len());
        good.iter().for_each(|&b| e.u8(b));
        e.f64s(a);
        e.f64s(va0);
        e.f64s(l0);
        e.f64s(va_target);
        e.f64s(coef.as_flat());
        e.f64s(column.as_flat());
        e.f64s(a_va);
        if let Some(weights) = pigl {
            b"pigl-weights".iter().for_each(|&b| e.u8(b));
            for w in weights {
                e.f64(w.scale);
                e.f64s(&w.omega);
                e.f64s(&w.within);
                e.f64(w.sigma);
                // only where present, so calibrations before ADR 0099 keep their digest
                if !w.gov.is_empty() {
                    e.f64s(&w.gov);
                    e.f64s(&w.inv);
                }
            }
        }
        // appended only where some country's is not 1, so worlds before ADR 0098 keep their digest
        if price_level.iter().any(|&p| p != 1.0) {
            b"price-level".iter().for_each(|&b| e.u8(b));
            e.f64s(price_level);
        }
        // appended only where present, so worlds before ADR 0104 keep their digest
        if !s_l_good.is_empty() {
            b"sector-labour-shares".iter().for_each(|&b| e.u8(b));
            e.f64s(s_l_good.as_flat());
        }
        if !dividend.is_empty() {
            b"dividend-shares".iter().for_each(|&b| e.u8(b));
            e.f64s(dividend);
        }
        // appended only where present, so worlds without the split keep their digest
        if !gov.is_empty() {
            b"final-demanders".iter().for_each(|&b| e.u8(b));
            e.f64s(gov.as_flat());
            e.f64s(inv.as_flat());
        }
        // appended only where some share is nonzero, so worlds without transfers keep their digest
        if self.has_transfers() {
            b"transfers".iter().for_each(|&b| e.u8(b));
            e.f64s(transfer);
            e.f64s(transfer_path.as_flat());
        }
        // appended only where some share is nonzero, so worlds without foreign owners keep theirs
        if self.has_foreign() {
            b"foreign-owners".iter().for_each(|&b| e.u8(b));
            e.f64s(foreign.as_flat());
            e.f64s(owners.as_flat());
        }
        // appended only where some drift is nonzero, so worlds without drifts keep their digest
        if self.has_drift() {
            b"drift".iter().for_each(|&b| e.u8(b));
            e.f64s(drift_a);
            e.f64s(drift_f);
        }
        // appended only where present, so packs without critical-input weights keep their digest
        if !phi.is_empty() {
            b"critical-inputs".iter().for_each(|&b| e.u8(b));
            e.f64s(phi.as_flat());
        }
        if let Some(nu) = border_nu {
            b"border-nu".iter().for_each(|&b| e.u8(b));
            e.f64s(nu);
        }
        // appended only when present, so uncalibrated worlds keep their digest
        if let Some(m) = market_elasticity {
            b"market-elasticity".iter().for_each(|&b| e.u8(b));
            e.f64s(&m.demand);
            e.f64s(&m.supply);
            e.f64s(&m.limit[0]);
            e.f64s(&m.limit[1]);
            for v in m.stock.iter().flatten() {
                e.f64s(v);
            }
            for v in m.anchored_limit.iter().chain(&m.nominal_limit) {
                e.f64s(v);
            }
            // appended only where some block caps kappa_b, so calibrations from before it keep
            // their digest
            if m.good_limit.iter().flatten().any(|x| x.is_finite()) {
                b"good-limit".iter().for_each(|&b| e.u8(b));
                m.good_limit.iter().for_each(|v| e.f64s(v));
            }
        }
        // appended only when present, so generated worlds keep their digest
        if !pack.is_empty() {
            b"pack-provinces".iter().for_each(|&b| e.u8(b));
            e.u32s(pack);
        }
        if with_network {
            encode_network_tail(&mut e, route_taus, bulk, good_legs, pair_distance);
        }
        state_hash(&e.into_bytes())
    }
}

/// BLAKE3 of a canonical encoding of every field of `net`, the network [`EconInputs::digest`]
/// covers.
pub fn network_digest(net: &Network) -> Hash {
    let Network {
        province_country,
        gateway_country,
        gateway_mass,
        domestic,
        access,
        crossings,
        route_taus,
        bulk,
        good_legs,
        pair_distance,
        // an observable's input, which no system reads (ADR 0655)
        sea_paths: _,
    } = net;
    let mut e = Encoder::default();
    b"ceteris-econ-network-1".iter().for_each(|&b| e.u8(b));
    u16s(&mut e, province_country);
    u16s(&mut e, gateway_country);
    e.f64s(gateway_mass);
    for legs in [domestic, access, crossings] {
        encode_legs(&mut e, legs);
    }
    encode_network_tail(&mut e, route_taus, bulk, good_legs, pair_distance);
    state_hash(&e.into_bytes())
}

fn encode_network_tail(
    e: &mut Encoder,
    route_taus: &Option<LegTaus>,
    bulk: &Option<BulkLegs>,
    good_legs: &Option<GoodLegs>,
    pair_distance: &Option<PairDistance>,
) {
    // appended only when present, so least-cost networks keep their digest
    if let Some(rt) = route_taus {
        b"route-taus".iter().for_each(|&b| e.u8(b));
        for list in [
            &rt.domestic,
            &rt.access,
            &rt.crossings,
            &rt.domestic_hours,
            &rt.access_hours,
            &rt.crossing_hours,
        ] {
            e.f64s(list.as_flat());
        }
    }
    // appended only when present, so networks without a bulk freight rate keep their digest
    if let Some(b) = bulk {
        b"bulk-legs".iter().for_each(|&b| e.u8(b));
        b.classes.iter().for_each(|&c| e.u8(u8::from(c)));
        for legs in [&b.domestic, &b.access, &b.crossings] {
            encode_legs(e, legs);
        }
    }
    // appended only when present, so least-cost networks keep their digest
    if let Some(gl) = good_legs {
        b"good-legs".iter().for_each(|&b| e.u8(b));
        gl.set.iter().for_each(|&s| e.u8(s));
        e.f64s(&gl.kappa);
        e.count(gl.sets.len());
        for s in &gl.sets {
            for legs in [&s.domestic, &s.access, &s.crossings] {
                encode_legs(e, legs);
            }
        }
    }
    // appended only when present, so networks without the dark distance cost keep their digest
    if let Some(d) = pair_distance {
        b"pair-distance".iter().for_each(|&b| e.u8(b));
        e.f64(d.epsilon);
        e.count(d.ln_rel.len());
        d.ln_rel.iter().for_each(|r| e.f64s(r));
    }
}

fn u16s(e: &mut Encoder, vs: &[u16]) {
    e.count(vs.len());
    vs.iter().for_each(|&v| e.u16(v));
}

fn encode_legs(e: &mut Encoder, legs: &[Leg]) {
    e.count(legs.len());
    for l in legs {
        e.u32(l.from);
        e.u32(l.to);
        e.f64(l.cost_per_t);
        e.f64(l.hours);
    }
}
