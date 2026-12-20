//! The benchmark harness (ADR 0200, ADR 0207): a calibrated pack run frictionless (V1) from its
//! steady state under [`crate::shock`]s, reduced to country aggregates, and the welfare, ACR and
//! openness measures computed from them.
//!
//! Welfare is the change in real income: d ln of the country's pop income less the
//! Omega-weighted d ln of its buyer prices. Home shares lambda are value shares of the
//! country's absorption of a traded good, both at origin prices over the last
//! `ceteris_econ::flows::WINDOW` ticks; absorption counts home purchases, domestic pairs and
//! imports. Two approximations, both exact to first order: a country's buyer price is the
//! population-weighted mean of its provinces' price levels, and Omega is the data's final
//! demand share, not the run's expenditure share.
//!
//! [`acr`] is the ACR prediction without input-output linkages, [`acr_io`] the one with them;
//! the model has Leontief intermediates, so its welfare follows the second. ADR 0207's
//! criterion grades [`acr_io_province`] against [`welfare_province`] (ADR 0268): the
//! input-output formula on each province's own home share, and the model's real income change
//! per province, both reduced to countries with base-run income weights (Ramondo,
//! Rodriguez-Clare and Saborio-Rodriguez 2016, Proposition 4).

use std::path::Path;
use std::sync::Arc;

use ceteris_core::rows::Rows;
use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_trade::{PriceAnchor, TradeParams};

use crate::shock::{self, Shock};
use crate::write::Table;
use ceteris_econ_io::PackInputs;

/// Ticks over which [`Outcome::max_dlnp_last`] is measured.
pub const LAST: u32 = 50;

/// Country aggregates at the end of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// Pop income per country, numeraire.
    pub income: Vec<f64>,
    /// Goods `0..traded` are traded.
    pub traded: usize,
    /// Final demand shares Omega per country.
    pub omega: Rows<f64>,
    /// Buyer prices, population-weighted over the country's provinces where finite; NaN
    /// where no province has one.
    pub buyer_price: Rows<f64>,
    /// lambda: the home share of absorption by value; NaN for local goods and where
    /// absorption is 0.
    pub home_share: Rows<f64>,
    /// Value bought by the country, at origin prices; 0 for local goods.
    pub absorption: Rows<f64>,
    /// Country of each province.
    pub province_country: Vec<usize>,
    /// Pop income per province, numeraire.
    pub province_income: Vec<f64>,
    /// Buyer price per province; not finite where the province has none.
    pub province_buyer_price: Rows<f64>,
    /// lambda per province: what it buys from itself over what it buys from every origin, by
    /// value at origin prices; NaN for local goods and where its absorption is 0.
    pub province_home_share: Rows<f64>,
    /// Value the exporter receives (net of tariff) and units shipped, per country pair, and the
    /// importer's ad valorem tariff on the pair, `[(exporter * n_countries + importer) * n_goods
    /// + g]`; 0 for local goods.
    pub pair_value: Vec<f64>,
    pub pair_units: Vec<f64>,
    pub pair_tariff: Vec<f64>,
    /// Largest |ln(p_T / p_{T - LAST})| over the active markets (from tick 0 if the run is
    /// shorter).
    pub max_dlnp_last: f64,
    pub ticks: u32,
}

/// ISO3 codes of the pack's countries, in row order.
pub fn codes(pack: &Path) -> Result<Vec<String>, String> {
    Table::open(&pack.join("econ_countries.arrow"))?.strings("code")
}

/// The World Bank region of each country (`econ_countries.region`, ADR 0098), in pack order.
pub fn regions(pack: &Path) -> Result<Vec<String>, String> {
    Table::open(&pack.join("econ_countries.arrow"))?.strings("region")
}

/// The pack's goods count (`econ_goods` rows).
pub fn n_goods(pack: &Path) -> Result<usize, String> {
    Ok(Table::open(&pack.join("econ_goods.arrow"))?.rows())
}

/// The price rule a pack run takes by name, as `ceteris run --price-anchor` and
/// [`ANCHOR_VAR`] name it: `off` the stock-flow rule (the default), `e1` the anchored rule of
/// ADRs 0338 and 0340, `e3` that rule with ADR 0343's package (`PriceAnchor::e3`).
pub fn price_anchor(name: &str) -> Result<Option<PriceAnchor>, String> {
    match name {
        "off" => Ok(None),
        "e1" => Ok(Some(PriceAnchor::default())),
        "e3" => Ok(Some(PriceAnchor {
            e3: true,
            ..PriceAnchor::default()
        })),
        _ => Err(format!("price anchor '{name}': choose off, e1 or e3")),
    }
}

/// The environment variable the pack tests read the price rule from ([`price_anchor`]; unset is
/// `off`), so that one test suite gives each column of the free-moment rerun.
pub const ANCHOR_VAR: &str = "CETERIS_PRICE_ANCHOR";

/// [`price_anchor`] of [`ANCHOR_VAR`], `off` where it is unset.
pub fn anchor_from_env() -> Result<Option<PriceAnchor>, String> {
    std::env::var(ANCHOR_VAR).map_or(Ok(None), |v| price_anchor(&v))
}

/// The calibrated world of `pack` with `shocks` applied, frictionless, under the price rule
/// `anchor` (not structural: the calibrated steady state holds under either rule).
pub fn world(
    pack: &Path,
    shocks: &[Shock],
    anchor: Option<PriceAnchor>,
) -> Result<EconWorld, String> {
    let graph = Pack::load(pack, &TransportParams::default()).map_err(|e| e.to_string())?;
    let mut inputs = EconInputs::from_pack(&graph, pack).map_err(|e| e.to_string())?;
    if inputs.steady.is_none() {
        return Err(format!("{}: no calibrated steady state", pack.display()));
    }
    let trade = inputs.trade_params();
    let applied = shock::apply(&mut inputs, shocks, &trade);
    if applied.floored > 0 {
        eprintln!(
            "shock floor (RFC 0370 D3): {} of {} crossing cells stopped at tau 1, {:.4} log points \
             not delivered per floored cell",
            applied.floored,
            applied.cells,
            applied.shortfall / applied.floored as f64
        );
    }
    let trade = TradeParams {
        anchor,
        ..shock::trade_params(&inputs, trade)
    };
    Ok(EconWorld::new(
        Arc::new(inputs),
        // shocks are read against the steady state, which the initial drift leaves (ADR 0103)
        EconParams {
            drift: false,
            ..EconParams::frictionless()
        },
        trade,
    ))
}

/// Runs the calibrated pack in `pack` under `shocks` for `ticks` ticks, frictionless from its
/// steady state, under the price rule `anchor`.
pub fn run(
    pack: &Path,
    shocks: &[Shock],
    ticks: u32,
    anchor: Option<PriceAnchor>,
) -> Result<Outcome, String> {
    run_indexed(pack, shocks, ticks, anchor).map(|(o, _)| o)
}

/// [`run`], with the largest world price index in the numeraire over its tick-0 value, read at
/// every tick (the border x10 row's index, ADR 0765).
pub fn run_indexed(
    pack: &Path,
    shocks: &[Shock],
    ticks: u32,
    anchor: Option<PriceAnchor>,
) -> Result<(Outcome, f64), String> {
    let mut sim = Sim::new(world(pack, shocks, anchor)?, schedule(), SEED);
    run_sim(&mut sim, ticks)
}

/// Runs `sim` to tick `ticks`: its [`outcome`] there, and the largest world price index over its
/// value when the call began, read at every tick.
pub fn run_sim(sim: &mut Sim<EconWorld>, ticks: u32) -> Result<(Outcome, f64), String> {
    let i0 = sim.world().world_price_index();
    let mut index_max = 1.0_f64;
    // prices LAST ticks before the end, or where the call began if that is later
    let last = ticks.saturating_sub(LAST);
    let mut before = sim.world().markets.price.clone();
    for t in sim.tick() + 1..=ticks {
        if t == last + 1 {
            before.clone_from(&sim.world().markets.price);
        }
        sim.run_until(t).map_err(|v| v.to_string())?;
        index_max = index_max.max(sim.world().world_price_index() / i0);
    }
    let w = sim.world();
    Ok((outcome(w, max_dlnp(w, &before), sim.tick()), index_max))
}

/// Largest |d ln p| over the active markets of `w` since prices `before`.
pub fn max_dlnp(w: &EconWorld, before: &[f64]) -> f64 {
    w.markets
        .price
        .iter()
        .zip(before)
        .zip(&w.markets.active)
        .filter(|&(_, &on)| on)
        .map(|((p, q), _)| libm::log(p / q).abs())
        .fold(0.0, f64::max)
}

/// The country aggregates of `w` at its current tick.
pub fn outcome(w: &EconWorld, max_dlnp_last: f64, ticks: u32) -> Outcome {
    let inp = w.inputs();
    let (nc, np) = (inp.n_countries(), inp.n_provinces());
    let (ng, nt) = (inp.goods.n(), inp.goods.traded);
    let country = |i: usize| inp.country_of(i);

    let mut province_income = vec![0.0; np];
    for k in 0..inp.n_pops() {
        province_income[inp.pops.province[k] as usize] += w.income[k];
    }
    let mut income = vec![0.0; nc];
    for (i, y) in province_income.iter().enumerate() {
        income[country(i)] += y;
    }
    let (mut q, mut qw) = (Rows::filled(nc, ng, 0.0), Rows::filled(nc, ng, 0.0));
    for i in 0..np {
        let c = country(i);
        for g in 0..ng {
            let p = w.price_index[i * ng + g];
            if p.is_finite() {
                q[c][g] += inp.provinces.population[i] * p;
                qw[c][g] += inp.provinces.population[i];
            }
        }
    }
    let buyer_price = ratio(&q, &qw);

    let mean = w.scratch.flows.mean();
    let (mut home, mut absorption) = (Rows::filled(nc, ng, 0.0), Rows::filled(nc, ng, 0.0));
    for g in 0..nt {
        for ex in 0..nc {
            for im in 0..nc {
                let v = mean.pair_value[(ex * nc + im) * ng + g];
                absorption[im][g] += v;
                if ex == im {
                    home[im][g] += v;
                }
            }
        }
        for i in 0..np {
            let v = mean.home_value[i * ng + g];
            absorption[country(i)][g] += v;
            home[country(i)][g] += v;
        }
    }
    let home_share = ratio(&home, &absorption);
    let traded_only = |v: &[f64]| {
        let flat = v
            .iter()
            .enumerate()
            .map(|(k, &x)| if k % ng < nt { x } else { 0.0 })
            .collect();
        Rows::from_flat(flat, ng)
    };
    let province_home_share = ratio(
        &traded_only(&mean.home_value),
        &traded_only(&mean.absorption),
    );
    Outcome {
        traded: nt,
        income,
        omega: inp.countries.omega.clone(),
        buyer_price,
        home_share,
        absorption,
        province_country: (0..np).map(country).collect(),
        province_income,
        province_buyer_price: Rows::from_flat(w.price_index[..np * ng].to_vec(), ng),
        province_home_share,
        pair_value: mean.pair_value.clone(),
        pair_units: mean.pair_units.clone(),
        pair_tariff: pair_tariff(inp, ng, nt),
        max_dlnp_last,
        ticks,
    }
}

fn pair_tariff(inp: &EconInputs, ng: usize, nt: usize) -> Vec<f64> {
    let nc = inp.n_countries();
    let mut t = vec![0.0; nc * nc * ng];
    for ex in 0..nc {
        for im in (0..nc).filter(|&im| im != ex) {
            for g in 0..nt {
                let r = inp.wedges.tariff[(im * nc + ex) * 2 + inp.goods.tariff_group(g)];
                t[(ex * nc + im) * ng + g] = f64::from(r);
            }
        }
    }
    t
}

/// Pass-through of a tariff change on `exporter`'s goods into `importer`'s tariff-inclusive
/// border price, the object of Amiti, Redding and Weinstein (2019): the change in ln of unit
/// value times (1 + tariff) over the change in ln (1 + tariff), summed over the traded goods
/// whose tariff moved and that ship in both runs, weighted by base value. The unit value is
/// what the exporter receives per unit, so 1 means the exporter's price did not move. NaN where
/// no such good ships.
pub fn border_pass_through(
    base: &Outcome,
    shocked: &Outcome,
    exporter: usize,
    importer: usize,
) -> f64 {
    let (nc, ng) = (base.income.len(), base.omega.width());
    let (mut num, mut den) = (0.0, 0.0);
    for g in 0..base.traded {
        let k = (exporter * nc + importer) * ng + g;
        let dt = libm::log((1.0 + shocked.pair_tariff[k]) / (1.0 + base.pair_tariff[k]));
        let (u0, u1) = (base.pair_units[k], shocked.pair_units[k]);
        if dt == 0.0 || u0 <= 0.0 || u1 <= 0.0 {
            continue;
        }
        let duv = libm::log((shocked.pair_value[k] / u1) / (base.pair_value[k] / u0));
        num += base.pair_value[k] * (duv + dt);
        den += base.pair_value[k] * dt;
    }
    if den == 0.0 { f64::NAN } else { num / den }
}

/// A tariff change of `importer` on `exporter`'s traded goods, each term over the importer's base
/// income and summed over the goods whose tariff moved, as [`border_pass_through`] reads them (RFC
/// 0532, ADRs 0842 and 0844).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harberger {
    /// The Harberger scale H: base imports times the tariff change, sum over goods of base value
    /// times d tariff.
    pub scale: f64,
    /// The buyer loss: base tariff-inclusive imports times d ln of their tariff-inclusive border
    /// price, over the goods that ship in both runs.
    pub buyer_loss: f64,
    /// The change in tariff revenue, shocked tariff times shocked value less the base's.
    pub revenue: f64,
}

/// The [`Harberger`] terms of `importer`'s tariffs on `exporter` from `base` to `shocked`.
pub fn harberger(base: &Outcome, shocked: &Outcome, exporter: usize, importer: usize) -> Harberger {
    let (nc, ng) = (base.income.len(), base.omega.width());
    let (mut scale, mut buyer_loss, mut revenue) = (0.0, 0.0, 0.0);
    for g in 0..base.traded {
        let k = (exporter * nc + importer) * ng + g;
        let (v0, v1) = (base.pair_value[k], shocked.pair_value[k]);
        let (t0, t1) = (base.pair_tariff[k], shocked.pair_tariff[k]);
        if t1 == t0 {
            continue;
        }
        scale += v0 * (t1 - t0);
        revenue += t1 * v1 - t0 * v0;
        let (u0, u1) = (base.pair_units[k], shocked.pair_units[k]);
        if u0 > 0.0 && u1 > 0.0 {
            let dlnp = libm::log((v1 / u1) / (v0 / u0)) + libm::log((1.0 + t1) / (1.0 + t0));
            buyer_loss += v0 * (1.0 + t0) * dlnp;
        }
    }
    let income = base.income[importer];
    Harberger {
        scale: scale / income,
        buyer_loss: buyer_loss / income,
        revenue: revenue / income,
    }
}

/// `num / den` per entry where `den > 0`, else NaN.
fn ratio(num: &Rows<f64>, den: &Rows<f64>) -> Rows<f64> {
    let flat = num
        .as_flat()
        .iter()
        .zip(den.as_flat())
        .map(|(n, d)| if *d > 0.0 { n / d } else { f64::NAN })
        .collect();
    Rows::from_flat(flat, num.width())
}

/// Welfare change per country from `base` to `shocked`: d ln income less the Omega-weighted
/// d ln buyer prices, over the goods with Omega > 0.
pub fn welfare(base: &Outcome, shocked: &Outcome) -> Vec<f64> {
    (0..base.income.len())
        .map(|c| {
            let prices: f64 = (0..base.omega.width())
                .filter(|&g| base.omega[c][g] > 0.0)
                .map(|g| {
                    base.omega[c][g] * libm::log(shocked.buyer_price[c][g] / base.buyer_price[c][g])
                })
                .sum();
            libm::log(shocked.income[c] / base.income[c]) - prices
        })
        .collect()
}

/// Welfare change per country from `base` to `shocked` reduced from its provinces (ADR 0268):
/// sum over provinces p of s_p (d ln I_p - sum over g with Omega_cg > 0 of Omega_cg d ln q_pg),
/// s_p = I_p / I_c in `base`. A province with no base income adds nothing; one with no buyer
/// price for a good with Omega_cg > 0 makes its country NaN.
pub fn welfare_province(base: &Outcome, shocked: &Outcome) -> Vec<f64> {
    by_province(base, |p, c| {
        let prices: f64 = (0..base.omega.width())
            .filter(|&g| base.omega[c][g] > 0.0)
            .map(|g| {
                base.omega[c][g]
                    * libm::log(
                        shocked.province_buyer_price[p][g] / base.province_buyer_price[p][g],
                    )
            })
            .sum();
        libm::log(shocked.province_income[p] / base.province_income[p]) - prices
    })
}

/// sum over provinces p of country c of s_p f(p, c), s_p = I_p / I_c in `base`, per country;
/// provinces with no base income are left out.
fn by_province(base: &Outcome, f: impl Fn(usize, usize) -> f64) -> Vec<f64> {
    let mut out = vec![0.0; base.income.len()];
    for (p, (&c, &y)) in base
        .province_country
        .iter()
        .zip(&base.province_income)
        .enumerate()
        .filter(|(_, (_, y))| **y > 0.0)
    {
        out[c] += y / base.income[c] * f(p, c);
    }
    out
}

/// The multi-sector ACR welfare change per country (Arkolakis, Costinot and Rodriguez-Clare
/// 2012): -sum over traded g of Omega_cg / theta_g d ln lambda_cg, over the goods with
/// Omega > 0. A good the country buys nothing of at home in both runs adds nothing; one it buys
/// at home in one run only makes the country's value NaN.
pub fn acr(base: &Outcome, shocked: &Outcome, theta: &[f64]) -> Vec<f64> {
    (0..base.income.len())
        .map(|c| {
            weighted_dln_home(
                base.traded,
                &base.home_share[c],
                &shocked.home_share[c],
                &base.omega[c],
                theta,
            )
        })
        .collect()
}

/// The multi-sector ACR welfare change per country with input-output linkages (Costinot and
/// Rodriguez-Clare 2014, section 3.4, eq. (28) under perfect competition, delta_k = 0, as in
/// NBER WP 18896; Caliendo and Parro 2015): d ln W_c = -Omega_c' (I - A_c')^-1 diag(1/theta)
/// d ln lambda_c, with `a[c]` the country's cost shares a_kg of input k in sector g at
/// `[k * n + g]` (`Countries::io`, which the calibrated coefficients reproduce at the
/// calibrated prices). Local goods have no lambda term but pass cost changes on through
/// (I - A_c')^-1. Goods with a zero weight in Omega_c' (I - A_c')^-1 add nothing; otherwise as
/// [`acr`], which this is when A_c is 0.
pub fn acr_io(base: &Outcome, shocked: &Outcome, theta: &[f64], a: &Rows<f64>) -> Vec<f64> {
    (0..base.income.len())
        .map(|c| {
            let weight = leontief_weights(&base.omega[c], &a[c]);
            weighted_dln_home(
                base.traded,
                &base.home_share[c],
                &shocked.home_share[c],
                &weight,
                theta,
            )
        })
        .collect()
}

/// [`acr_io`] graded per province (ADR 0268; Ramondo, Rodriguez-Clare and Saborio-Rodriguez
/// 2016, eq. (18)): d ln W_p = -Omega_c' (I - A_c')^-1 diag(1/theta) d ln lambda_p on each
/// province's own home share, with its country's Omega and A, reduced to countries as
/// sum_p s_p d ln W_p, s_p = I_p / I_c in `base`. A province NaN makes its country NaN; a
/// province with no base income adds nothing.
pub fn acr_io_province(
    base: &Outcome,
    shocked: &Outcome,
    theta: &[f64],
    a: &Rows<f64>,
) -> Vec<f64> {
    let weight: Vec<Vec<f64>> = (0..base.income.len())
        .map(|c| leontief_weights(&base.omega[c], &a[c]))
        .collect();
    by_province(base, |p, c| {
        weighted_dln_home(
            base.traded,
            &base.province_home_share[p],
            &shocked.province_home_share[p],
            &weight[c],
            theta,
        )
    })
}

/// -sum over traded g < `traded` with weight > 0 of weight_g / theta_g d ln lambda_g from
/// `base` to `shocked` home shares, as [`acr`].
fn weighted_dln_home(
    traded: usize,
    base: &[f64],
    shocked: &[f64],
    weight: &[f64],
    theta: &[f64],
) -> f64 {
    -(0..traded)
        .filter(|&g| weight[g] > 0.0)
        .map(|g| {
            let (l0, l1) = (base[g], shocked[g]);
            let none = |l: f64| l.is_nan() || l <= 0.0;
            match (none(l0), none(l1)) {
                (true, true) => 0.0,
                (false, false) => weight[g] / theta[g] * libm::log(l1 / l0),
                _ => f64::NAN,
            }
        })
        .sum::<f64>()
}

/// v solving (I - A) v = omega, that is v' = omega' (I - A')^-1, A at `[k * n + g]`:
/// Gaussian elimination with partial pivoting.
fn leontief_weights(omega: &[f64], a: &[f64]) -> Vec<f64> {
    let n = omega.len();
    assert_eq!(a.len(), n * n, "input-output table");
    let mut m: Vec<Vec<f64>> = (0..n)
        .map(|k| {
            (0..=n)
                .map(|g| match g {
                    _ if g == n => omega[k],
                    _ if g == k => 1.0 - a[k * n + g],
                    _ => -a[k * n + g],
                })
                .collect()
        })
        .collect();
    for col in 0..n {
        let pivot = (col..n)
            .max_by(|&x, &y| m[x][col].abs().total_cmp(&m[y][col].abs()))
            .unwrap_or(col);
        m.swap(col, pivot);
        let top = m[col].clone();
        for row in &mut m[col + 1..] {
            let f = row[col] / top[col];
            for (x, t) in row[col..].iter_mut().zip(&top[col..]) {
                *x -= f * t;
            }
        }
    }
    let mut v = vec![0.0; n];
    for k in (0..n).rev() {
        let rest: f64 = (k + 1..n).map(|j| m[k][j] * v[j]).sum();
        v[k] = (m[k][n] - rest) / m[k][k];
    }
    v
}

/// Largest |d ln p| over the last [`LAST`] ticks at which a base run counts as stationary: the
/// default rule's base sits at 1.6e-7, so any band scored on a base above this is not a score.
pub const STATIONARY_TOL: f64 = 1e-6;

/// Whether bands can be scored on a base run that ended with `max_dlnp_last`.
pub fn base_scorable(max_dlnp_last: f64) -> Result<(), String> {
    if max_dlnp_last <= STATIONARY_TOL {
        Ok(())
    } else {
        Err(format!(
            "base not stationary: max |dlnp| over the last {LAST} ticks {max_dlnp_last:e} > \
             {STATIONARY_TOL:e}; no band is scored"
        ))
    }
}

/// max / min of the per-class theta over `goods`, where `class[g]` is the class of good `g`
/// (RFC 0350, PPML theta by class). NaN where fewer than two classes appear or a theta is not
/// positive and finite.
pub fn theta_spread(theta: &[f64], class: &[usize], goods: &[usize]) -> f64 {
    let mut per_class: Vec<Option<f64>> = Vec::new();
    for &g in goods {
        if class[g] >= per_class.len() {
            per_class.resize(class[g] + 1, None);
        }
        per_class[class[g]].get_or_insert(theta[g]);
    }
    let v: Vec<f64> = per_class.into_iter().flatten().collect();
    if v.len() < 2 || v.iter().any(|t| !(t.is_finite() && *t > 0.0)) {
        return f64::NAN;
    }
    v.iter().copied().fold(f64::MIN, f64::max) / v.iter().copied().fold(f64::MAX, f64::min)
}

/// The world's absorption-weighted foreign share 1 - lambda of `goods`, over the countries
/// with absorption.
pub fn foreign_share(o: &Outcome, goods: &[usize]) -> f64 {
    let (mut abroad, mut total) = (0.0, 0.0);
    for (l, a) in o.home_share.iter().zip(&o.absorption) {
        for &g in goods {
            if a[g] > 0.0 {
                abroad += (1.0 - l[g]) * a[g];
                total += a[g];
            }
        }
    }
    abroad / total
}
