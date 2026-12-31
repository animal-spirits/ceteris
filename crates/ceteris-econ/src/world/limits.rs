//! Digests and block limits: elasticity runs, gains, caps and active cells.

use super::*;
use crate::kept_limits::{self, Kept};
use ceteris_trade::params::EXPECTATION_GAIN;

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
        fixed_prices,
        // the limits bound the gains of the price rule, which clearing prices do not read
        clearing_prices: _,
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
        freight_class: _,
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
    // only when on (ADR 0911), so every digest without it stands
    if *fixed_prices {
        e.u8(0xF1);
    }
    e.f64s(theta);
    e.f64(*theta_scale);
    // the wage clip holds the slot the one clip of prices and wages held before RFC 0371, so
    // calibrated packs and fit caches keep their digests
    // P45's default likewise holds the slot of its first value, which no calibration depends on (RFC 0671)
    let first = 0.006;
    let gain = if *expectation_gain == EXPECTATION_GAIN {
        first
    } else {
        *expectation_gain
    };
    e.f64s(&[*kappa1, *kappa2, *c_max_wage, gain]);
    if *expectation_gain == first {
        e.u8(0xF2);
    }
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
    let folder = std::env::var_os(kept_limits::FOLDER);
    let folder = folder.as_ref().map(std::path::Path::new);
    run_elasticity_kept_in(folder, inp, params, trade, re)
}

/// [`try_run_elasticity`] with the limits kept in `folder` ([`kept_limits`]), if any, whatever the environment names.
///
/// # Errors
///
/// As [`try_run_elasticity`].
pub fn run_elasticity_kept_in<'a>(
    folder: Option<&std::path::Path>,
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
    let kept = folder.map(|folder| {
        let s = inp.steady.as_ref();
        let values = s.map(|s| [&s.price[..], &s.supply, &s.demand]);
        let world = static_digest(inp, params, trade);
        Kept::new(
            folder.into(),
            world,
            map,
            values.as_ref().map_or(&[], |v| v),
        )
    });
    type Measure<'m> = &'m dyn Fn(&[block::Map]) -> Result<Vec<f64>, BlockError>;
    let measured = |component: Limit, point: Point, measure: Measure| {
        map.try_measured(component, point, |maps| {
            if let Some(v) = kept.as_ref().and_then(|k| k.read(component, &point)) {
                return Ok(v);
            }
            let v = measure(maps)?;
            if let Some(kept) = &kept {
                kept.write(component, &point, &v);
            }
            Ok(v)
        })
    };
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
            measured(Limit::Anchored, point, &anchored_limit)?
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
            measured(Limit::Nominal, point, &nominal_limit)?
        };
        Ok(ceteris_trade::PriceAnchor {
            kappa_m: block::nominal_gain(&limit, trade.gain_share, a.kappa_m),
            ..a
        })
    };
    let mut out = m.clone();
    for &component in &needed {
        match component {
            Limit::Price => out.limit[mode] = measured(component, price_point, &price)?,
            Limit::Nominal => {
                out.nominal_limit[mode] = measured(component, point, &nominal_limit)?;
            }
            Limit::Anchored => {
                (out.anchored_limit[mode], out.good_limit[mode]) = joint()?;
            }
            Limit::Stock(false) => {
                let limit = if price_point.is_calibrated(Limit::Price) {
                    m.limit[mode].clone()
                } else {
                    measured(Limit::Price, price_point, &price)?
                };
                out.stock[0][mode] = measured(component, price_point, &|maps| {
                    Ok(block::stock_limits(
                        maps, &terms, params, trade, &limit, None,
                    ))
                })?;
            }
            Limit::Stock(true) => {
                let (limit, good) = joint()?;
                let a = run_anchor()?;
                out.stock[1][mode] = measured(component, point, &|maps| {
                    let gains = run_good(&good);
                    let anchored = Some((&a, &gains[..]));
                    Ok(block::stock_limits(
                        maps, &terms, params, trade, &limit, anchored,
                    ))
                })?;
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
