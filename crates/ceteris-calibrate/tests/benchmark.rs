#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The benchmark harness (ADR 0200, ADR 0207): shocks reach the kernel as written, welfare and
//! ACR are exact on the two-country toy and, with `CETERIS_PACK` set to a calibrated pack,
//! ADR 0200's benchmark cases (Japan under costlier borders, the EU under Brexit) have the
//! literature's sign. Run the pack cases with `--release`.

#[path = "common/data.rs"]
mod data;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ceteris_calibrate::bands::band;
use ceteris_calibrate::benchmark::{self, Outcome};
use ceteris_calibrate::border;
use ceteris_calibrate::shock::{self, Shock};
use std::sync::Arc;

use ceteris_core::rows::Rows;
use ceteris_core::sim::Sim;
use ceteris_econ::fixture::small_world;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconParams, EconWorld};
use ceteris_trade::goods::p2::{N as N_GOODS, TRADED as N_TRADED};
use ceteris_trade::kernel::Kernel;
use ceteris_trade::network::{Leg, Network, Wedges};
use ceteris_trade::{Sourced, TradeParams, dispatch, source};

const TRADED: [bool; N_GOODS] = {
    let mut t = [false; N_GOODS];
    let mut g = 0;
    while g < N_TRADED {
        t[g] = true;
        g += 1;
    }
    t
};

/// Ticks of every pack run, as the 28 October benchmark.
const TICKS: u32 = 1_200;
/// Ticks the border x10 row of RFC 0350 asks a run to survive, its base run to the same tick.
const X10_TICKS: u32 = 1_500;

/// The EU's 27 members after Brexit.
const EU27: [&str; 27] = [
    "AUT", "BEL", "BGR", "HRV", "CYP", "CZE", "DNK", "EST", "FIN", "FRA", "DEU", "GRC", "HUN",
    "IRL", "ITA", "LVA", "LTU", "LUX", "MLT", "NLD", "POL", "PRT", "ROU", "SVK", "SVN", "ESP",
    "SWE",
];

/// RFC 0370: the bands include Dhingra et al.'s future-integration term, which the shock files
/// omit. The source's own like-for-like soft value (NTB only, C7) lies outside the soft band and
/// the hard one (NTB plus tariff) inside, so the soft miss is a mapping miss by construction.
#[test]
fn brexit_bands_are_not_like_for_like() {
    let (soft_like, hard_like) = (-0.0053, -0.0131 - 0.0013);
    assert!(!band("F2").contains(soft_like));
    assert!(band("F1").contains(hard_like));
}

/// RFC 0370 D1 A: each Brexit shock file carries Dhingra et al.'s "No Future EU Integration"
/// term (Table 4): every ordered intra-EU27 pair's tau falls by 5.63% (soft) and 12.65% (hard).
/// Its baseline (#943) takes the same fall on every ordered intra-EU28 pair and nothing else, so
/// the two runs differ only in the UK's pairs.
#[test]
fn brexit_shocks_carry_the_integration_term() {
    let mut codes: Vec<String> = EU27.map(String::from).to_vec();
    codes.push("GBR".into());
    let gbr = codes.len() - 1;
    let pairs_at = |name: &str, factor: f64| -> (Vec<(usize, usize)>, usize) {
        let text = std::fs::read_to_string(data(name)).unwrap();
        let shocks = shock::parse(&text, &codes, N_GOODS).unwrap();
        let mut pairs: Vec<(usize, usize)> = shocks
            .iter()
            .filter_map(|s| match *s {
                Shock::Ntb {
                    exporter,
                    importer,
                    factor: f,
                } if f == factor => Some((exporter, importer)),
                _ => None,
            })
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        (pairs, shocks.len())
    };
    for (kind, factor) in [("soft", 0.9437), ("hard", 0.8735)] {
        let (brexit, _) = pairs_at(&format!("brexit-{kind}.shocks"), factor);
        assert!(brexit.iter().all(|&(e, i)| e != gbr && i != gbr), "{kind}");
        assert_eq!(brexit.len(), EU27.len() * (EU27.len() - 1), "{kind}");
        let (baseline, all) = pairs_at(&format!("brexit-{kind}-baseline.shocks"), factor);
        assert_eq!(baseline.len(), codes.len() * (codes.len() - 1), "{kind}");
        assert_eq!(
            all,
            baseline.len(),
            "{kind}: the baseline carries only the integration term"
        );
        let without_gbr: Vec<_> = baseline
            .into_iter()
            .filter(|&(e, i)| e != gbr && i != gbr)
            .collect();
        assert_eq!(without_gbr, brexit, "{kind}");
    }
}

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/benchmark")
        .join(name)
}

/// Every factor of the kernel's legs, as bits, good by good.
fn kernel_bits(k: &Kernel) -> Vec<u64> {
    let mut out = Vec::new();
    for g in (0..N_GOODS).filter(|&g| TRADED[g]) {
        let gk = k.good(g);
        for e in gk.domestic.entries.iter().chain(&gk.access.entries) {
            out.extend([u64::from(e.col), e.k.to_bits(), e.inv_tau.to_bits()]);
        }
        for e in gk.crossings.iter() {
            out.extend([
                u64::from(e.col),
                e.k.to_bits(),
                e.inv_duty.to_bits(),
                e.inv_loss.to_bits(),
                u64::from(e.lag),
            ]);
        }
    }
    out
}

fn shocked_kernel(shocks: &[Shock]) -> Kernel {
    let mut inputs = small_world();
    let trade = TradeParams::default();
    shock::apply(&mut inputs, shocks, &trade);
    let trade = shock::trade_params(&inputs, trade);
    Kernel::build(&inputs.network, &inputs.weight, &inputs.wedges, &trade)
}

#[test]
fn empty_shock_reproduces_the_default_kernel() {
    let inputs = small_world();
    assert!(inputs.network.bulk.is_some(), "the fixture has bulk legs");
    let default = Kernel::build(
        &inputs.network,
        &inputs.weight,
        &inputs.wedges,
        &TradeParams::default(),
    );
    assert_eq!(kernel_bits(&shocked_kernel(&[])), kernel_bits(&default));
    // an iceberg shock of 1 folds the bulk legs into route taus and changes nothing
    let one = Shock::Border {
        factor: 1.0,
        good: None,
    };
    assert_eq!(kernel_bits(&shocked_kernel(&[one])), kernel_bits(&default));
}

/// A border shock of one good scales that good's crossings and leaves the rest bit for bit.
#[test]
fn border_shock_scales_only_its_good() {
    let base = shocked_kernel(&[]);
    let shocked = shocked_kernel(&[Shock::Border {
        factor: 1.1,
        good: Some(3),
    }]);
    let theta = TradeParams::default().theta;
    for g in (0..N_GOODS).filter(|&g| TRADED[g]) {
        let (a, b) = (base.good(g), shocked.good(g));
        assert_eq!(a.domestic.entries, b.domestic.entries, "good {g}");
        assert_eq!(a.access.entries, b.access.entries, "good {g}");
        for (x, y) in a.crossings.iter().zip(b.crossings.iter()) {
            if g == 3 {
                let ratio = y.k / x.k;
                let want = 1.1f64.powf(-theta[g]);
                assert!((ratio / want - 1.0).abs() < 1e-12, "{ratio} vs {want}");
                assert!((x.inv_loss / y.inv_loss / 1.1 - 1.0).abs() < 1e-15);
            } else {
                assert_eq!(x, y, "good {g}");
            }
        }
    }
}

/// RFC 0370 D3: a factor that would take a crossing below tau 1 stops it at 1 and counts it;
/// before, the kernel panicked on the leg ("route tau below 1").
#[test]
fn a_cut_below_tau_1_stops_at_1_and_is_counted() {
    let trade = TradeParams::default();
    let mut inputs = small_world();
    let up = shock::apply(
        &mut inputs,
        &[Shock::Border {
            factor: 1.1,
            good: None,
        }],
        &trade,
    );
    assert!(up.cells > 0);
    assert_eq!((up.floored, up.shortfall), (0, 0.0));

    let mut base = small_world();
    base.fold_bulk_into_route_taus(&trade);
    let before = base.network.route_taus.as_ref().unwrap().crossings.clone();
    let mut inputs = small_world();
    let cut = shock::apply(
        &mut inputs,
        &[Shock::Border {
            factor: 0.5,
            good: None,
        }],
        &trade,
    );
    let after = &inputs.network.route_taus.as_ref().unwrap().crossings;
    let (mut floored, mut shortfall) = (0, 0.0);
    for (b, a) in before.iter().zip(after) {
        for (&tb, &ta) in b.iter().zip(a) {
            if tb * 0.5 < 1.0 {
                assert_eq!(ta, 1.0);
                floored += 1;
                shortfall -= (tb * 0.5).ln();
            } else {
                assert_eq!(ta, tb * 0.5);
            }
        }
    }
    assert!(floored > 0, "the fixture has crossings below tau 2");
    assert_eq!(cut.floored, floored);
    assert!((cut.shortfall - shortfall).abs() < 1e-12);
    // the kernel builds on the floored taus
    let trade = shock::trade_params(&inputs, trade);
    Kernel::build(&inputs.network, &inputs.weight, &inputs.wedges, &trade);
}

#[test]
fn shock_files_name_countries_by_code() {
    let codes: Vec<String> = ["GBR", "FRA", "JPN"].map(String::from).to_vec();
    let text = "# comment\ntariff FRA GBR -1 0.05\nntb GBR FRA 1.0277 # soft\n\
                border 1.1\nborder 10 4\nprod JPN 3 1.5\n";
    assert_eq!(
        shock::parse(text, &codes, N_GOODS).unwrap(),
        vec![
            Shock::Tariff {
                importer: 1,
                exporter: 0,
                group: None,
                add: 0.05
            },
            Shock::Ntb {
                exporter: 0,
                importer: 1,
                factor: 1.0277
            },
            Shock::Border {
                factor: 1.1,
                good: None
            },
            Shock::Border {
                factor: 10.0,
                good: Some(4)
            },
            Shock::Prod {
                country: 2,
                good: 3,
                factor: 1.5
            },
        ]
    );
    let err = shock::parse("ntb GBR XXX 1.1", &codes, N_GOODS).unwrap_err();
    assert!(err.contains("XXX"), "{err}");
    for bad in [
        "ntb GBR FRA",
        "ntb GBR FRA -1",
        "border 1.1 10",
        "tariff FRA GBR 2 0.1",
        "quota GBR 1",
    ] {
        assert!(shock::parse(bad, &codes, N_GOODS).is_err(), "{bad}");
    }
    for name in [
        "border-1.1.shocks",
        "border-10.shocks",
        "brexit-soft.shocks",
        "brexit-hard.shocks",
        "brexit-soft-baseline.shocks",
        "brexit-hard-baseline.shocks",
    ] {
        let text = std::fs::read_to_string(data(name)).unwrap();
        let mut codes: Vec<String> = EU27.map(String::from).to_vec();
        codes.push("GBR".into());
        assert!(
            !shock::parse(&text, &codes, N_GOODS).unwrap().is_empty(),
            "{name}"
        );
    }
}

/// ADR 0200's two-country toy (`ceteris_trade::source`): one province per country, prices
/// fixed, Gamma held, two traded goods with their own theta and Omega and one local good. Under
/// costlier borders each traded good's buyer price moves by exactly 1/theta d ln lambda, so
/// `benchmark::welfare` equals the hand-computed d ln I - Omega_L d ln q_L - sum Omega_g /
/// theta_g d ln lambda_g to 1e-12, and `benchmark::acr` the lambda term alone: a missing or
/// inverted income term, a wrong Omega weighting, or the local good in `acr` each break it.
#[test]
fn welfare_and_acr_match_the_hand_computed_toy() {
    const GA: usize = 4;
    const GB: usize = 5;
    const LOCAL: usize = 8;
    const OMEGA: [(usize, f64); 3] = [(GA, 0.3), (GB, 0.5), (LOCAL, 0.2)];
    const INCOME: f64 = 1.1;
    const LOCAL_PRICE: f64 = 1.2;
    let weight = [0.5, 0.8, 0.9, 0.3, 0.002, 0.004, 0.001, 0.0, 0.0, 0.0];
    let leg = |from, to, cost_per_t| Leg {
        from,
        to,
        cost_per_t,
        hours: 10.0,
    };
    let world = |border: f64| Network {
        province_country: vec![0, 1],
        gateway_country: vec![0, 1],
        gateway_mass: vec![1.0, 1.0],
        access: vec![leg(0, 0, 20.0), leg(1, 1, 30.0)],
        crossings: vec![leg(0, 1, 60.0 * border), leg(1, 0, 80.0 * border)],
        ..Network::default()
    };
    let mut theta = [5.0; N_GOODS];
    theta[GB] = 3.0;
    let trade = TradeParams {
        theta: theta.to_vec(),
        ..TradeParams::default().bulk_off()
    };
    let mut wedges = Wedges::none(2);
    wedges.tariff.fill(0.05);
    let price = [1.0, 0.8];
    let spend = [[0.0, 100.0], [0.0, 0.0]];
    let gamma = [1.17, 0.93];
    let at = |border: f64, income: f64, local_price: f64, local_home: f64| {
        let k = Kernel::build(&world(border), &weight, &wedges, &trade);
        let mut omega = [0.0; N_GOODS];
        let mut q = [1.0; N_GOODS];
        let mut home = [f64::NAN; N_GOODS];
        let mut absorption = [0.0; N_GOODS];
        for (g, o) in OMEGA {
            omega[g] = o;
        }
        for g in [GA, GB] {
            let mut out = Sourced::new();
            source(&k, g, &price, &[true; 2], &gamma, &spend, &mut out);
            dispatch(&k, g, &price, &[[1.0; 2]; 2], &mut out);
            q[g] = out.buyer_price[0];
            home[g] = out.home[0][1] * price[0] / spend[0][1];
            absorption[g] = spend[0][1];
        }
        q[LOCAL] = local_price;
        // a real outcome has NaN here; a finite, moving share shows a local good leaking into acr
        home[LOCAL] = local_home;
        Outcome {
            traded: N_TRADED,
            income: vec![income * price[0]],
            omega: Rows::from_rows(N_GOODS, [omega]),
            buyer_price: Rows::from_rows(N_GOODS, [q]),
            home_share: Rows::from_rows(N_GOODS, [home]),
            absorption: Rows::from_rows(N_GOODS, [absorption]),
            province_country: vec![0],
            province_income: vec![income * price[0]],
            province_buyer_price: Rows::from_rows(N_GOODS, [q]),
            province_home_share: Rows::from_rows(N_GOODS, [home]),
            pair_value: Vec::new(),
            pair_units: Vec::new(),
            pair_tariff: Vec::new(),
            max_dlnp_last: 0.0,
            ticks: 0,
        }
    };
    let base = at(1.0, 1.0, 1.0, 0.5);
    for g in [GA, GB] {
        assert!(
            base.home_share[0][g] > 0.05 && base.home_share[0][g] < 0.95,
            "{g}: {}",
            base.home_share[0][g]
        );
    }
    assert_ne!(base.home_share[0][GA], base.home_share[0][GB]);
    for border in [1.1, 2.0, 10.0] {
        let shocked = at(border, INCOME, LOCAL_PRICE, 0.4);
        let dln = |g: usize| (shocked.home_share[0][g] / base.home_share[0][g]).ln();
        let want_acr = -(0.3 / 5.0 * dln(GA) + 0.5 / 3.0 * dln(GB));
        let want_welfare = INCOME.ln() - 0.2 * LOCAL_PRICE.ln() + want_acr;
        let (w, a) = (
            benchmark::welfare(&base, &shocked)[0],
            benchmark::acr(&base, &shocked, &theta)[0],
        );
        assert!(
            (a - want_acr).abs() < 1e-15,
            "x{border}: acr {a} vs {want_acr}"
        );
        assert!(
            (w - want_welfare).abs() < 1e-12,
            "x{border}: welfare {w} vs {want_welfare}"
        );
        assert!(a < 0.0, "x{border}: {a}");
        // with no input-output linkages the input-output form is the plain one
        let io = benchmark::acr_io(
            &base,
            &shocked,
            &theta,
            &Rows::filled(1, N_GOODS * N_GOODS, 0.0),
        )[0];
        assert_eq!(io.to_bits(), a.to_bits(), "x{border}");
        // one province: the province forms are the country forms
        let io_p = benchmark::acr_io_province(
            &base,
            &shocked,
            &theta,
            &Rows::filled(1, N_GOODS * N_GOODS, 0.0),
        )[0];
        assert_eq!(io_p.to_bits(), io.to_bits(), "x{border}");
        let w_p = benchmark::welfare_province(&base, &shocked)[0];
        assert_eq!(w_p.to_bits(), w.to_bits(), "x{border}");
    }
    let f = benchmark::foreign_share(&base, &[GA]);
    assert!((f - (1.0 - base.home_share[0][GA])).abs() < 1e-15);
}

/// An outcome of one country, `omega` and `home_share` per good at the base and shocked runs.
fn outcomes(omega: &[(usize, f64)], home: &[(usize, f64, f64)]) -> (Outcome, Outcome) {
    let mut o = [0.0; N_GOODS];
    for &(g, w) in omega {
        o[g] = w;
    }
    let at = |shocked: bool| {
        let mut h = [f64::NAN; N_GOODS];
        for &(g, l0, l1) in home {
            h[g] = if shocked { l1 } else { l0 };
        }
        Outcome {
            traded: N_TRADED,
            income: vec![1.0],
            omega: Rows::from_rows(N_GOODS, [o]),
            buyer_price: Rows::filled(1, N_GOODS, 1.0),
            home_share: Rows::from_rows(N_GOODS, [h]),
            absorption: Rows::filled(1, N_GOODS, 1.0),
            province_country: vec![0],
            province_income: vec![1.0],
            province_buyer_price: Rows::filled(1, N_GOODS, 1.0),
            province_home_share: Rows::from_rows(N_GOODS, [h]),
            pair_value: Vec::new(),
            pair_units: Vec::new(),
            pair_tariff: Vec::new(),
            max_dlnp_last: 0.0,
            ticks: 0,
        }
    };
    (at(false), at(true))
}

/// Costinot and Rodriguez-Clare (2014, fn. 20 of NBER WP 18896): one good using itself as an
/// input with cost share a amplifies the ACR change by 1/(1 - a); a local good that buys a
/// traded input passes its change on with the input's cost share, though Omega of the traded
/// good is 0.
#[test]
fn input_output_acr_matches_its_closed_forms() {
    const G: usize = 4;
    const LOCAL: usize = 9;
    let theta = [5.0; N_GOODS];
    let (base, shocked) = outcomes(&[(G, 1.0)], &[(G, 0.6, 0.5)]);
    let plain = -(0.5f64 / 0.6).ln() / 5.0;
    assert!((benchmark::acr(&base, &shocked, &theta)[0] - plain).abs() < 1e-15);
    for share in [0.0, 0.4, 0.55, 0.9] {
        let mut a = [0.0; N_GOODS * N_GOODS];
        a[G * N_GOODS + G] = share;
        let io = benchmark::acr_io(
            &base,
            &shocked,
            &theta,
            &Rows::from_rows(N_GOODS * N_GOODS, [a]),
        )[0];
        let want = plain / (1.0 - share);
        assert!((io / want - 1.0).abs() < 1e-14, "a {share}: {io} vs {want}");
    }

    let (base, shocked) = outcomes(&[(LOCAL, 1.0)], &[(G, 0.6, 0.5)]);
    assert_eq!(benchmark::acr(&base, &shocked, &theta)[0], 0.0);
    let mut a = [0.0; N_GOODS * N_GOODS];
    a[G * N_GOODS + LOCAL] = 0.3;
    a[LOCAL * N_GOODS + LOCAL] = 0.2;
    a[G * N_GOODS + G] = 0.4;
    let io = benchmark::acr_io(
        &base,
        &shocked,
        &theta,
        &Rows::from_rows(N_GOODS * N_GOODS, [a]),
    )[0];
    // v_L = 1 / (1 - 0.2), v_G = 0.3 v_L / (1 - 0.4)
    let want = 0.3 / 0.8 / 0.6 * plain;
    assert!((io / want - 1.0).abs() < 1e-14, "{io} vs {want}");
}

/// A good bought at home in one run only makes the country's ACR NaN in both forms; one bought
/// at home in neither adds nothing.
#[test]
fn acr_is_nan_where_a_home_share_vanishes_in_one_run() {
    let theta = [5.0; N_GOODS];
    let a = [[0.0; N_GOODS * N_GOODS]];
    for (l0, l1) in [(0.5, 0.0), (0.0, 0.5), (f64::NAN, 0.5), (0.5, f64::NAN)] {
        let (base, shocked) = outcomes(&[(2, 0.5), (3, 0.5)], &[(2, 0.6, 0.5), (3, l0, l1)]);
        assert!(
            benchmark::acr(&base, &shocked, &theta)[0].is_nan(),
            "{l0} {l1}"
        );
        assert!(
            benchmark::acr_io(
                &base,
                &shocked,
                &theta,
                &Rows::from_rows(N_GOODS * N_GOODS, a)
            )[0]
            .is_nan(),
            "{l0} {l1}"
        );
    }
    let (base, shocked) = outcomes(&[(2, 0.5), (3, 0.5)], &[(2, 0.6, 0.5), (3, 0.0, f64::NAN)]);
    let want = -0.5 / 5.0 * (0.5f64 / 0.6).ln();
    assert!((benchmark::acr(&base, &shocked, &theta)[0] - want).abs() < 1e-15);
    assert!(
        (benchmark::acr_io(
            &base,
            &shocked,
            &theta,
            &Rows::from_rows(N_GOODS * N_GOODS, a)
        )[0] - want)
            .abs()
            < 1e-15
    );
}

/// One country of provinces with base and shocked `(income, buyer price, home share)` each,
/// every good at the same buyer price and home share; the country rows are the province sums
/// for income and population-weighted means (equal populations) for the buyer price.
fn provinces(omega: &[(usize, f64)], rows: &[[(f64, f64, f64); 2]]) -> (Outcome, Outcome) {
    let mut o = [0.0; N_GOODS];
    for &(g, w) in omega {
        o[g] = w;
    }
    let at = |run: usize| {
        let n = rows.len() as f64;
        let income: Vec<f64> = rows.iter().map(|r| r[run].0).collect();
        let q = Rows::from_rows(N_GOODS, rows.iter().map(|r| [r[run].1; N_GOODS]));
        let home =
            Rows::from_rows(
                N_GOODS,
                rows.iter().map(|r| {
                    std::array::from_fn::<f64, N_GOODS, _>(|g| {
                        if TRADED[g] { r[run].2 } else { f64::NAN }
                    })
                }),
            );
        let mean = rows.iter().map(|r| r[run].1).sum::<f64>() / n;
        Outcome {
            traded: N_TRADED,
            income: vec![income.iter().sum()],
            omega: Rows::from_rows(N_GOODS, [o]),
            buyer_price: Rows::filled(1, N_GOODS, mean),
            home_share: Rows::filled(1, N_GOODS, f64::NAN),
            absorption: Rows::filled(1, N_GOODS, 1.0),
            province_country: vec![0; rows.len()],
            province_income: income,
            province_buyer_price: q,
            province_home_share: home,
            pair_value: Vec::new(),
            pair_units: Vec::new(),
            pair_tariff: Vec::new(),
            max_dlnp_last: 0.0,
            ticks: 0,
        }
    };
    (at(0), at(1))
}

/// ADR 0268, point 1 and 2: each province's input-output ACR and real income change, on its
/// own home share and buyer prices, weighted by base income share; a province with no base
/// income adds nothing.
#[test]
fn province_forms_weight_provinces_by_base_income() {
    const G: usize = 4;
    const LOCAL: usize = 9;
    let theta = [5.0; N_GOODS];
    let mut a = [0.0; N_GOODS * N_GOODS];
    a[G * N_GOODS + G] = 0.4;
    let a = Rows::from_rows(N_GOODS * N_GOODS, [a]);
    let omega = [(G, 0.6), (LOCAL, 0.4)];
    let (base, shocked) = provinces(
        &omega,
        &[
            [(3.0, 1.0, 0.8), (3.3, 1.02, 0.7)],
            [(1.0, 1.0, 0.5), (0.9, 1.05, 0.45)],
            [(0.0, 1.0, 0.9), (0.0, 1.0, 0.1)],
        ],
    );
    let dw = |l0: f64, l1: f64| -0.6 / 0.6 / 5.0 * (l1 / l0).ln();
    let want = 0.75 * dw(0.8, 0.7) + 0.25 * dw(0.5, 0.45);
    let got = benchmark::acr_io_province(&base, &shocked, &theta, &a)[0];
    assert!((got / want - 1.0).abs() < 1e-14, "{got} vs {want}");

    let real = |i0: f64, i1: f64, q0: f64, q1: f64| (i1 / i0).ln() - (q1 / q0).ln();
    let want = 0.75 * real(3.0, 3.3, 1.0, 1.02) + 0.25 * real(1.0, 0.9, 1.0, 1.05);
    let got = benchmark::welfare_province(&base, &shocked)[0];
    assert!((got / want - 1.0).abs() < 1e-14, "{got} vs {want}");

    // a province with no absorption of G in either run adds nothing for G, its weight kept
    let (base, shocked) = provinces(
        &omega,
        &[
            [(3.0, 1.0, 0.8), (3.3, 1.02, 0.7)],
            [(1.0, 1.0, f64::NAN), (0.9, 1.05, f64::NAN)],
        ],
    );
    let want = 0.75 * dw(0.8, 0.7);
    let got = benchmark::acr_io_province(&base, &shocked, &theta, &a)[0];
    assert!((got / want - 1.0).abs() < 1e-14, "{got} vs {want}");

    // a province that buys at home in one run only makes the country NaN
    let (base, shocked) = provinces(
        &omega,
        &[
            [(3.0, 1.0, 0.8), (3.3, 1.02, 0.7)],
            [(1.0, 1.0, 0.5), (0.9, 1.05, 0.0)],
        ],
    );
    assert!(benchmark::acr_io_province(&base, &shocked, &theta, &a)[0].is_nan());
}

/// Provinces reduce to their own country with that country's income: two countries, the
/// second with one province between two of the first.
#[test]
fn province_forms_reduce_to_each_province_country() {
    const G: usize = 4;
    let theta = [5.0; N_GOODS];
    let a = Rows::filled(2, N_GOODS * N_GOODS, 0.0);
    let rows = [
        [(3.0, 1.0, 0.8), (3.3, 1.02, 0.7)],
        [(2.0, 1.0, 0.6), (2.2, 1.01, 0.5)],
        [(1.0, 1.0, 0.5), (0.9, 1.05, 0.45)],
    ];
    let split = |o: Outcome| {
        let y = &o.province_income;
        let two = |r: &Rows<f64>| Rows::from_rows(N_GOODS, [0, 1].map(|_| r[0].to_vec()));
        Outcome {
            income: vec![y[0] + y[2], y[1]],
            omega: two(&o.omega),
            buyer_price: two(&o.buyer_price),
            home_share: two(&o.home_share),
            absorption: two(&o.absorption),
            province_country: vec![0, 1, 0],
            ..o
        }
    };
    let (base, shocked) = provinces(&[(G, 1.0)], &rows);
    let (base, shocked) = (split(base), split(shocked));
    let dw = |l0: f64, l1: f64| -(l1 / l0).ln() / 5.0;
    let got = benchmark::acr_io_province(&base, &shocked, &theta, &a);
    let want = [0.75 * dw(0.8, 0.7) + 0.25 * dw(0.5, 0.45), dw(0.6, 0.5)];
    for c in 0..2 {
        assert!(
            (got[c] / want[c] - 1.0).abs() < 1e-14,
            "{c}: {got:?} vs {want:?}"
        );
    }
    let real = |i0: f64, i1: f64, q1: f64| (i1 / i0).ln() - q1.ln();
    let got = benchmark::welfare_province(&base, &shocked);
    let want = [
        0.75 * real(3.0, 3.3, 1.02) + 0.25 * real(1.0, 0.9, 1.05),
        real(2.0, 2.2, 1.01),
    ];
    for c in 0..2 {
        assert!(
            (got[c] / want[c] - 1.0).abs() < 1e-14,
            "{c}: {got:?} vs {want:?}"
        );
    }
}

/// ADR 0268, point 2: the income-weighted welfare less the population-weighted one is, to first
/// order, -sum_g Omega_g sum_p (s_p - pi_p) d ln q_pg, the covariance of income per head with
/// price changes inside the country; the remainder is second order in d ln q.
#[test]
fn income_weights_differ_from_population_weights_by_the_price_covariance() {
    const G: usize = 4;
    let omega = [(G, 1.0)];
    let d: [f64; 2] = [1e-3, -2e-3];
    let (base, shocked) = provinces(
        &omega,
        &[
            [(3.0, 1.0, 0.8), (3.0 * 1.001, d[0].exp(), 0.8)],
            [(1.0, 1.0, 0.5), (1.0 * 1.001, d[1].exp(), 0.5)],
        ],
    );
    let gap =
        benchmark::welfare_province(&base, &shocked)[0] - benchmark::welfare(&base, &shocked)[0];
    let want = -((0.75 - 0.5) * d[0] + (0.25 - 0.5) * d[1]);
    assert!((gap - want).abs() < d[1] * d[1], "{gap} vs {want}");
}

/// `benchmark::outcome` on the small world run frictionless: lambda in [0, 1] for the traded
/// goods with absorption and NaN for the local ones; absorption the importer's sum of the flow
/// window's pair values and home purchases; the foreign share the exporter-not-importer pair
/// values over absorption.
#[test]
fn outcome_aggregates_the_flow_window() {
    const TICKS: u32 = 15;
    let world = EconWorld::new(
        Arc::new(small_world()),
        EconParams::frictionless(),
        TradeParams::default(),
    );
    let mut sim = Sim::new(world, schedule(), SEED);
    sim.run_until(TICKS).unwrap();
    let w = sim.world();
    let o = benchmark::outcome(w, 0.0, sim.tick());
    let inp = w.inputs();
    let (nc, np) = (inp.n_countries(), inp.n_provinces());
    let mean = w.scratch.flows.mean();
    let traded: Vec<usize> = (0..N_GOODS).filter(|&g| TRADED[g]).collect();
    let (mut abroad, mut total, mut with_absorption) = (0.0, 0.0, 0);
    for c in 0..nc {
        for (g, &is_traded) in TRADED.iter().enumerate() {
            let l = o.home_share[c][g];
            if !is_traded {
                assert!(l.is_nan(), "country {c} good {g}: {l}");
                assert_eq!(o.absorption[c][g], 0.0);
                continue;
            }
            let pairs: f64 = (0..nc)
                .map(|ex| mean.pair_value[(ex * nc + c) * N_GOODS + g])
                .sum();
            let home: f64 = (0..np)
                .filter(|&i| inp.country_of(i) == c)
                .map(|i| mean.home_value[i * N_GOODS + g])
                .sum();
            let want = pairs + home;
            assert!(
                (o.absorption[c][g] - want).abs() <= 1e-12 * want,
                "country {c} good {g}: {} vs {want}",
                o.absorption[c][g]
            );
            if want > 0.0 {
                with_absorption += 1;
                assert!((0.0..=1.0).contains(&l), "country {c} good {g}: {l}");
                abroad += pairs - mean.pair_value[(c * nc + c) * N_GOODS + g];
                total += want;
            } else {
                assert!(l.is_nan(), "country {c} good {g}: {l}");
            }
        }
    }
    assert!(
        with_absorption > nc,
        "{with_absorption} cells with absorption"
    );
    // provinces: income adds up to the country's, lambda is home purchases over absorption
    for c in 0..nc {
        let sum: f64 = (0..np)
            .filter(|&i| o.province_country[i] == c)
            .map(|i| o.province_income[i])
            .sum();
        assert!((sum - o.income[c]).abs() <= 1e-12 * o.income[c], "{c}");
    }
    let mut with_home = 0;
    for i in 0..np {
        assert_eq!(o.province_country[i], inp.country_of(i));
        for (g, &traded) in TRADED.iter().enumerate() {
            let l = o.province_home_share[i][g];
            let a = mean.absorption[i * N_GOODS + g];
            if traded && a > 0.0 {
                assert_eq!(l, mean.home_value[i * N_GOODS + g] / a, "{i} {g}");
                assert!((0.0..=1.0).contains(&l), "province {i} good {g}: {l}");
                with_home += usize::from(l < 1.0);
            } else {
                assert!(l.is_nan(), "province {i} good {g}: {l}");
            }
            assert_eq!(
                o.province_buyer_price[i][g].to_bits(),
                w.price_index[i * N_GOODS + g].to_bits()
            );
        }
    }
    assert!(
        with_home > np,
        "{with_home} province cells buying elsewhere"
    );
    let f = benchmark::foreign_share(&o, &traded);
    assert!(f > 0.0 && f < 1.0, "{f}");
    assert!(
        (f - abroad / total).abs() < 1e-12,
        "{f} vs {}",
        abroad / total
    );
}

fn pack() -> Option<PathBuf> {
    data::dir("CETERIS_PACK", "a calibrated pack")
}

/// The price rule of every pack run ([`benchmark::ANCHOR_VAR`]).
fn anchor() -> Option<ceteris_trade::PriceAnchor> {
    benchmark::anchor_from_env().unwrap()
}

fn codes(pack: &Path) -> &'static [String] {
    static CODES: OnceLock<Vec<String>> = OnceLock::new();
    CODES.get_or_init(|| benchmark::codes(pack).unwrap())
}

fn base(pack: &Path) -> &'static Outcome {
    static BASE: OnceLock<Outcome> = OnceLock::new();
    BASE.get_or_init(|| {
        eprintln!(
            "price rule: {}",
            std::env::var(benchmark::ANCHOR_VAR).unwrap_or_else(|_| "off".into())
        );
        benchmark::run(pack, &[], TICKS, anchor()).unwrap()
    })
}

fn run(pack: &Path, file: &str) -> Result<Outcome, String> {
    benchmark::run(pack, &shocks(pack, file)?, TICKS, anchor())
}

/// Every crossing's tau times 1.1, which several cases read.
fn dearer_borders(pack: &Path) -> &'static Outcome {
    static RUN: OnceLock<Outcome> = OnceLock::new();
    RUN.get_or_init(|| run(pack, "border-1.1.shocks").unwrap())
}

fn shocks(pack: &Path, file: &str) -> Result<Vec<Shock>, String> {
    let text = std::fs::read_to_string(data(file)).unwrap();
    shock::parse(&text, codes(pack), benchmark::n_goods(pack)?)
}

/// The `kind` Brexit case ("soft" or "hard") as (baseline, shocked): Dhingra et al.'s welfare is
/// against a baseline in which the EU, the UK included, integrates further, so the baseline run
/// takes the intra-EU28 integration term and the Brexit run excludes the UK from it (#943).
fn brexit(pack: &Path, kind: &str) -> (Outcome, Outcome) {
    let baseline = run(pack, &format!("brexit-{kind}-baseline.shocks")).unwrap();
    (
        baseline,
        run(pack, &format!("brexit-{kind}.shocks")).unwrap(),
    )
}

fn country(pack: &Path, code: &str) -> usize {
    codes(pack).iter().position(|c| c == code).unwrap()
}

/// Base-income-weighted mean of `w` over the EU27 members in the pack.
fn eu27(pack: &Path, base: &Outcome, w: &[f64]) -> f64 {
    let members: Vec<usize> = EU27
        .iter()
        .filter_map(|m| codes(pack).iter().position(|c| c == m))
        .collect();
    let total: f64 = members.iter().map(|&c| base.income[c]).sum();
    members.iter().map(|&c| base.income[c] * w[c]).sum::<f64>() / total
}

#[test]
fn theta_spread_is_max_over_min_of_class_thetas() {
    let class = [0, 0, 1, 2];
    let theta = [2.9, 2.9, 9.0, 16.9];
    let s = benchmark::theta_spread(&theta, &class, &[0, 1, 2, 3]);
    assert!((s - 16.9 / 2.9).abs() < 1e-15);
    assert!(band("theta_spread").contains(s));
    assert!(benchmark::theta_spread(&theta, &class, &[0, 1]).is_nan());
    assert!(benchmark::theta_spread(&[0.0, 5.0], &[0, 1], &[0, 1]).is_nan());
}

#[test]
fn a_base_that_is_not_stationary_scores_no_band() {
    assert!(benchmark::base_scorable(1.6e-7).is_ok());
    // the E3 base of #667: 4.9999 against 1.6e-7 under the default rule
    let e = benchmark::base_scorable(4.9999).unwrap_err();
    assert!(e.contains("not stationary"), "{e}");
    assert!(benchmark::base_scorable(f64::NAN).is_err());
}

/// RFC 0350 PPML theta spread: the run's thetas by class, from the pack alone (no solver run).
#[test]
#[ignore = "pack-gated; needs CETERIS_PACK"]
fn ppml_theta_spread_meets_the_rfc_0350_band() {
    let Some(pack) = pack() else { return };
    let world = benchmark::world(&pack, &[], anchor()).unwrap();
    let theta: [f64; N_GOODS] = std::array::from_fn(|g| world.kernel().theta(g));
    let class: Vec<usize> = world
        .trade()
        .theta_class
        .iter()
        .map(|&c| usize::from(c))
        .collect();
    let traded: Vec<usize> = (0..N_GOODS).filter(|&g| TRADED[g]).collect();
    let s = benchmark::theta_spread(&theta, &class, &traded);
    eprintln!("PPML theta spread {s:e} (band {})", band("theta_spread"));
    assert!(band("theta_spread").contains(s), "spread {s}");
}

/// Scores the base of the chosen price rule: its bands are scored only on a stationary base.
/// Under `CETERIS_PRICE_ANCHOR=e3` the base was pinned as not stationary (#667); on the 2000 pack
/// it now settles (max |dlnp| 7.4e-8 over the last 50 ticks, #999), so every rule asserts it.
#[test]
#[ignore = "pack-gated solver run; nightly job"]
fn base_scorability_is_reported_per_price_rule() {
    let Some(pack) = pack() else { return };
    let verdict = benchmark::base_scorable(base(&pack).max_dlnp_last);
    eprintln!("base scorable: {verdict:?}");
    verdict.unwrap();
}

#[test]
#[ignore = "pack-gated solver run; nightly job"]
fn japan_loses_from_costlier_borders() {
    let Some(pack) = pack() else { return };
    let base = base(&pack);
    let shocked = dearer_borders(&pack);
    let w = benchmark::welfare(base, shocked);
    let jpn = w[country(&pack, "JPN")];
    eprintln!(
        "border x1.1: JPN {jpn:e}, GBR {:e}, EU27 {:e}; base max |dlnp| {:e}, shocked {:e}",
        w[country(&pack, "GBR")],
        eu27(&pack, base, &w),
        base.max_dlnp_last,
        shocked.max_dlnp_last
    );
    assert!(jpn < 0.0, "JPN welfare {jpn}");
}

/// How far the CI pack's value lay above or below the full pack's, at most, over the six settings of #588 (ADR 0372).
const JPN_GAP: f64 = 0.001753;
const EU27_GAP: f64 = 0.006931;

/// The moments that the CI pack predicts for the full pack in every setting of #588, against their RFC 0350 bands widened by
/// that gap (ADR 0372): `scripts/pack-ci.sh` fails a pull request on these and on the pack's goldens, and reports the rest.
#[test]
#[ignore = "pack-gated solver run; CI pack job"]
fn moments_validated_on_the_ci_pack_hold() {
    let Some(pack) = pack() else { return };
    let (base, shocked) = (base(&pack), dearer_borders(&pack));
    let w = benchmark::welfare(base, shocked);
    let (jpn, eu) = (w[country(&pack, "JPN")], eu27(&pack, base, &w));
    let (wrong, ..) = acr_stats(&acr_pairs(&pack, base, shocked));
    eprintln!("border x1.1: JPN {jpn:e}, EU27 {eu:e}, {wrong} countries of the wrong sign");
    assert!(band("F3").contains(jpn - JPN_GAP), "JPN welfare {jpn}");
    assert!(band("F3").contains(eu - EU27_GAP), "EU27 welfare {eu}");
    assert!(
        band("G3_wrong_sign").contains(wrong as f64),
        "{wrong} countries of the wrong sign"
    );
}

#[test]
#[ignore = "pack-gated solver run; nightly job"]
fn eu_loses_from_soft_brexit() {
    let Some(pack) = pack() else { return };
    let (baseline, shocked) = brexit(&pack, "soft");
    let w = benchmark::welfare(&baseline, &shocked);
    let (gbr, eu) = (w[country(&pack, "GBR")], eu27(&pack, &baseline, &w));
    eprintln!(
        "soft Brexit: GBR {gbr:e}, EU27 {eu:e}, JPN {:e}; shocked max |dlnp| {:e}",
        w[country(&pack, "JPN")],
        shocked.max_dlnp_last
    );
    assert!(eu <= 0.0, "EU27 welfare {eu}");
    // RFC 0350 band, like for like with its source since RFC 0370 D1 (#560)
    assert!(
        band("F2").contains(gbr),
        "GBR soft {gbr} outside {}",
        band("F2")
    );
}

/// ICIO countries with |ACR| above 1e-4 and finite welfare and ACR, as (welfare, ACR) pairs.
fn graded(icio: &[bool], w: &[f64], a: &[f64]) -> Vec<(f64, f64)> {
    (0..w.len())
        .filter(|&c| icio[c] && w[c].is_finite() && a[c].is_finite() && a[c].abs() > 1e-4)
        .map(|c| (w[c], a[c]))
        .collect()
}

/// The fewest graded countries a welfare / ACR quantile or correlation is computed over (ADR 0838),
/// the cross-section RFC 0526 refuses below.
const MIN_GRADED: usize = 10;

/// Countries of the wrong sign, the model / ACR ratio at quantiles p10, p50 and p90, and the
/// correlation of `pairs`; the quantiles and correlation are NaN below [`MIN_GRADED`] countries.
fn acr_stats(pairs: &[(f64, f64)]) -> (usize, [f64; 3], f64) {
    let wrong = pairs.iter().filter(|(w, a)| w * a <= 0.0).count();
    if pairs.len() < MIN_GRADED {
        return (wrong, [f64::NAN; 3], f64::NAN);
    }
    let mut ratio: Vec<f64> = pairs.iter().map(|(w, a)| w / a).collect();
    ratio.sort_by(f64::total_cmp);
    let at = |q: f64| ratio[((ratio.len() - 1) as f64 * q).round() as usize];
    let n = pairs.len() as f64;
    let (mw, ma) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let cov: f64 = pairs.iter().map(|(w, a)| (w - mw) * (a - ma)).sum();
    let (vw, va): (f64, f64) = (
        pairs.iter().map(|(w, _)| (w - mw).powi(2)).sum(),
        pairs.iter().map(|(_, a)| (a - ma).powi(2)).sum(),
    );
    (wrong, [at(0.1), at(0.5), at(0.9)], cov / (vw * va).sqrt())
}

#[test]
fn acr_stats_of_no_graded_country_are_nan_not_a_panic() {
    let (wrong, quantiles, corr) = acr_stats(&[]);
    assert_eq!(wrong, 0);
    assert!(quantiles.iter().all(|q| q.is_nan()) && corr.is_nan());
}

#[test]
fn acr_stats_need_ten_graded_countries() {
    let pairs: Vec<(f64, f64)> = (1..=MIN_GRADED)
        .map(|c| (c as f64, if c == 1 { -1.0 } else { c as f64 }))
        .collect();
    let (wrong, quantiles, corr) = acr_stats(&pairs[..MIN_GRADED - 1]);
    assert_eq!(wrong, 1);
    assert!(quantiles.iter().all(|q| q.is_nan()) && corr.is_nan());
    let (wrong, [_, median, _], corr) = acr_stats(&pairs);
    assert_eq!(wrong, 1);
    assert_eq!(median, 1.0);
    assert!(corr.is_finite());
}

/// The model's theta per good, the theta classes of the traded goods grouped, and the ICIO
/// foreign-share target of each group.
fn openness_groups(pack: &Path) -> (Vec<Vec<usize>>, Vec<f64>, Vec<bool>) {
    let world = benchmark::world(pack, &[], anchor()).unwrap();
    let class: Vec<usize> = world
        .trade()
        .theta_class
        .iter()
        .map(|&c| usize::from(c))
        .collect();
    let n_traded = (0..N_GOODS).filter(|&g| TRADED[g]).count();
    let groups = border::class_groups(&class[..n_traded]);
    let (target, icio) = border::target_shares(pack, &groups).unwrap();
    (groups, target, icio)
}

/// ADR 0207 criterion 1, frozen for C7 (specs/pre-p3/PLAN.md, ADR 0257): per theta class and for
/// all traded goods together, the model's absorption-weighted foreign share 1 - lambda is within
/// [1/1.5, 1.5] times ICIO 2000's. The class targets are what nu is fitted to (ADR 0092); the
/// all-goods one is not fitted and is the free check.
#[test]
fn openness_within_1_5_of_icio() {
    let Some(pack) = pack() else { return };
    let base = base(&pack);
    let (groups, target, _) = openness_groups(&pack);
    let traded: Vec<usize> = (0..N_GOODS).filter(|&g| TRADED[g]).collect();
    let (world_target, _) = border::target_shares(&pack, std::slice::from_ref(&traded)).unwrap();
    let mut rows: Vec<(String, f64, f64)> = groups
        .iter()
        .zip(&target)
        .map(|(goods, &t)| {
            (
                format!("class group {goods:?}"),
                benchmark::foreign_share(base, goods),
                t,
            )
        })
        .collect();
    rows.push((
        "all traded goods".into(),
        benchmark::foreign_share(base, &traded),
        world_target[0],
    ));
    let mut misses = Vec::new();
    for (name, model, icio) in &rows {
        let r = model / icio;
        eprintln!("openness {name}: model {model:e}, ICIO {icio:e}, ratio {r:e}");
        if !band("G2").contains(r) {
            misses.push(name.clone());
        }
    }
    assert!(
        misses.is_empty(),
        "openness outside [1/1.5, 1.5] of ICIO: {misses:?}"
    );
}

/// The pairs that ADR 0268 grades: province-weighted welfare and province-graded input-output ACR.
fn acr_pairs(pack: &Path, base: &Outcome, shocked: &Outcome) -> Vec<(f64, f64)> {
    let (_, _, icio) = openness_groups(pack);
    let world = benchmark::world(pack, &[], anchor()).unwrap();
    let theta: [f64; N_GOODS] = std::array::from_fn(|g| world.kernel().theta(g));
    graded(
        &icio,
        &benchmark::welfare_province(base, shocked),
        &benchmark::acr_io_province(base, shocked, &theta, &world.inputs().countries.io),
    )
}

/// ADR 0207 criterion 2 as ADR 0268 grades it (frozen for C7): under every crossing tau x 1.1,
/// the model's province-weighted welfare against the province-graded input-output ACR over the
/// ICIO countries with |ACR| above 1e-4: every sign agrees, the median ratio is in [0.8, 1.25]
/// and the correlation is at least 0.9.
#[test]
fn acr_formula_holds_under_costlier_borders() {
    let Some(pack) = pack() else { return };
    let pairs = acr_pairs(&pack, base(&pack), dearer_borders(&pack));
    let (wrong, [p10, median, p90], corr) = acr_stats(&pairs);
    eprintln!(
        "ACR x1.1 province: {} countries, {wrong} of the wrong sign, median {median:e} \
         (p10 {p10:e}, p90 {p90:e}), correlation {corr:e}",
        pairs.len()
    );
    assert!(
        band("G3_wrong_sign").contains(wrong as f64),
        "{wrong} countries of the wrong sign"
    );
    assert!(band("G3_median").contains(median), "median {median}");
    assert!(band("G3_correlation").contains(corr), "correlation {corr}");
}

/// ADR 0207's three criteria and the hard Brexit case on the pack, printed for the record (C7
/// asserts them): openness per theta class against ICIO 2000, ACR under border costs x1.1 in
/// three forms (ADR 0268 grades the province one against the province-weighted welfare; the
/// country forms of ADR 0265 and ACR 2012 against the country welfare) with each country's gap
/// between the input-output country and province forms (x10: [`border_x10_is_reported`]).
#[test]
#[ignore = "report only; about 4 minutes on the pack in release"]
fn benchmark_cases_are_reported() {
    let Some(pack) = pack() else { return };
    let base = base(&pack);
    // theta, classes and A of the run itself
    let world = benchmark::world(&pack, &[], anchor()).unwrap();
    let theta: [f64; N_GOODS] = std::array::from_fn(|g| world.kernel().theta(g));
    let io = &world.inputs().countries.io;
    let class: Vec<usize> = world
        .trade()
        .theta_class
        .iter()
        .map(|&c| usize::from(c))
        .collect();
    let n_traded = (0..N_GOODS).filter(|&g| TRADED[g]).count();
    let groups = border::class_groups(&class[..n_traded]);
    let (target, icio) = border::target_shares(&pack, &groups).unwrap();
    for (goods, t) in groups.iter().zip(&target) {
        let c = class[goods[0]];
        let model = benchmark::foreign_share(base, goods);
        eprintln!(
            "openness class {c}: model {model:e}, ICIO {t:e}, ratio {:e}",
            model / t
        );
    }
    let traded: Vec<usize> = (0..N_GOODS).filter(|&g| TRADED[g]).collect();
    eprintln!(
        "openness traded: model {:.4}",
        benchmark::foreign_share(base, &traded)
    );
    eprintln!(
        "base max |dlnp| over the last {} ticks {:e}",
        benchmark::LAST,
        base.max_dlnp_last
    );

    let shocked = dearer_borders(&pack);
    let w = benchmark::welfare(base, shocked);
    let w_province = benchmark::welfare_province(base, shocked);
    let io_country = benchmark::acr_io(base, shocked, &theta, io);
    let io_province = benchmark::acr_io_province(base, shocked, &theta, io);
    eprintln!("ACR x1.1: max |dlnp| {:e}", shocked.max_dlnp_last);
    for (name, w, a) in [
        ("plain", &w, benchmark::acr(base, shocked, &theta)),
        ("input-output", &w, io_country.clone()),
        ("province", &w_province, io_province.clone()),
    ] {
        // a province with no buyer price for a good it demands makes its country's welfare NaN
        let nan = (0..w.len())
            .filter(|&c| icio[c] && (a[c].is_nan() || w[c].is_nan()))
            .count();
        let pairs = graded(&icio, w, &a);
        let (wrong, [p10, median, p90], corr) = acr_stats(&pairs);
        if name == "province" {
            // ADR 0268's criterion, asserted by C7 at B8 on a settled baseline, reported here
            eprintln!(
                "ACR x1.1 criterion (ADR 0268): signs {}, median in [0.8, 1.25] {}, \
                 correlation >= 0.9 {}",
                band("G3_wrong_sign").contains(wrong as f64),
                band("G3_median").contains(median),
                band("G3_correlation").contains(corr)
            );
        }
        eprintln!(
            "ACR x1.1 {name}: {} ICIO countries with |ACR| > 1e-4 ({nan} NaN in either), {wrong} of the \
             wrong sign, model/ACR median {:.3}, p10 {:.3}, p90 {:.3}, correlation {:.3}",
            pairs.len(),
            median,
            p10,
            p90,
            corr,
        );
    }
    eprintln!("ACR x1.1 per country: welfare, province welfare, input-output, province, gap");
    for c in (0..w.len()).filter(|&c| icio[c]) {
        eprintln!(
            "  {} {:+.3e} {:+.3e} {:+.3e} {:+.3e} {:+.3e}",
            codes(&pack)[c],
            w[c],
            w_province[c],
            io_country[c],
            io_province[c],
            io_country[c] - io_province[c]
        );
    }

    let (baseline, hard) = brexit(&pack, "hard");
    let w = benchmark::welfare(&baseline, &hard);
    eprintln!(
        "hard Brexit: GBR {:e}, EU27 {:e}, IRL {:e}; max |dlnp| {:e}",
        w[country(&pack, "GBR")],
        eu27(&pack, &baseline, &w),
        w[country(&pack, "IRL")],
        hard.max_dlnp_last
    );
    let gbr = w[country(&pack, "GBR")];
    // RFC 0350 band, like for like since RFC 0370 D1 (#560)
    assert!(
        band("F1").contains(gbr),
        "GBR hard {gbr} outside {}",
        band("F1")
    );
}

/// RFC 0350's border x10 row on the pack, printed for the record (RFC 0090: reported, not
/// scored): the ticks survived of 1,500, the largest world price index over its tick-0 value
/// (ADR 0765), and the ACR-IO row's statistic against the base at the same tick (ADR 0766),
/// with that base's own stationarity verdict. Its own test so the other cases do not wait on
/// it; the CI pack job skips it (#1009).
#[test]
#[ignore = "report only; minutes on the pack in release"]
fn border_x10_is_reported() {
    let Some(pack) = pack() else { return };
    report_x10(&pack, "border x10", &[]);
}

/// The same row in the world whose prices ADR 1132 reads after such a shock: with households that save, enterprises that make what they
/// expect to sell, and markdowns. Without the first two, households owe more than twice the world's money within five years and prices
/// follow what they spend (#2042).
#[test]
#[ignore = "report only; minutes on the pack in release"]
fn border_x10_with_savings_is_reported() {
    let Some(pack) = pack() else { return };
    let on = ["consumption", "output_target", "markdowns"];
    report_x10(&pack, "with savings, border x10", &on);
}

fn report_x10(pack: &Path, name: &str, sections: &[&str]) {
    let run = |file: Option<&str>| {
        let shocks = file.map_or(Ok(Vec::new()), |f| shocks(pack, f))?;
        let mut world = benchmark::world(pack, &shocks, anchor())?;
        for s in sections {
            ceteris_econ::sections::switch(&mut world, &format!("section.{s}"), 1.0)
                .map_err(|e| e.to_string())?;
        }
        benchmark::run_sim(&mut Sim::new(world, schedule(), SEED), X10_TICKS)
    };
    // the run may stop on a panic in the model rather than an invariant violation
    let (o, index) = match std::panic::catch_unwind(|| run(Some("border-10.shocks"))) {
        Err(_) => return eprintln!("{name}: the run panicked (above)"),
        Ok(Err(e)) => return eprintln!("{name}: {e}"),
        Ok(Ok(run)) => run,
    };
    // the welfare moment is scored on its own base, checked as the 1,200-tick base is; full
    // precision so a band edge is read as the run gave it
    let head = format!(
        "{name}: {} ticks, max |dlnp| over the last {} {:e}, index max {index:e}",
        o.ticks,
        benchmark::LAST,
        o.max_dlnp_last
    );
    let base = match run(None) {
        Ok((base, _)) => base,
        Err(e) => return eprintln!("{head}; base run: {e}"),
    };
    eprintln!(
        "base scorable {}: {:?}",
        name.trim_start_matches("border "),
        benchmark::base_scorable(base.max_dlnp_last)
    );
    let (_, _, icio) = openness_groups(pack);
    let world = benchmark::world(pack, &[], anchor()).unwrap();
    let theta: [f64; N_GOODS] = std::array::from_fn(|g| world.kernel().theta(g));
    let pairs = graded(
        &icio,
        &benchmark::welfare_province(&base, &o),
        &benchmark::acr_io_province(&base, &o, &theta, &world.inputs().countries.io),
    );
    let (wrong, [p10, median, p90], _) = acr_stats(&pairs);
    eprintln!(
        "{head}, welfare / ACR median {median:e} ({} countries, {wrong} of the wrong sign, p10 \
         {p10:.3}, p90 {p90:.3})",
        pairs.len()
    );
}

/// Two countries, two traded goods; country 0 exports both to country 1 at a base unit value of
/// 2, and country 1 raises its tariff on good 0 only, by 10 points from 5%.
fn pair_outcome(uv: [f64; 2], tariff: [f64; 2]) -> Outcome {
    let (nc, ng) = (2, 2);
    let mut o = Outcome {
        traded: ng,
        income: vec![1.0; nc],
        omega: Rows::filled(nc, ng, 0.5),
        buyer_price: Rows::filled(nc, ng, 1.0),
        home_share: Rows::filled(nc, ng, 0.5),
        absorption: Rows::filled(nc, ng, 1.0),
        province_country: vec![0, 1],
        province_income: vec![1.0; nc],
        province_buyer_price: Rows::filled(nc, ng, 1.0),
        province_home_share: Rows::filled(nc, ng, 0.5),
        pair_value: vec![0.0; nc * nc * ng],
        pair_units: vec![0.0; nc * nc * ng],
        pair_tariff: vec![0.0; nc * nc * ng],
        max_dlnp_last: 0.0,
        ticks: 0,
    };
    for g in 0..ng {
        let k = ng + g; // exporter 0, importer 1
        o.pair_units[k] = 3.0;
        o.pair_value[k] = 3.0 * uv[g];
        o.pair_tariff[k] = tariff[g];
    }
    o
}

#[test]
fn border_pass_through_reads_the_exporter_price_of_the_goods_whose_tariff_moved() {
    let base = pair_outcome([2.0, 2.0], [0.05, 0.05]);
    // exporter price unchanged: complete pass-through, whatever good 1 (untaxed change) does
    let full = pair_outcome([2.0, 2.6], [0.15, 0.05]);
    assert!((benchmark::border_pass_through(&base, &full, 0, 1) - 1.0).abs() < 1e-15);
    // exporter absorbs a quarter of the tariff change in log points
    let dt = (1.15f64 / 1.05).ln();
    let part = pair_outcome([2.0 * (-0.25 * dt).exp(), 2.0], [0.15, 0.05]);
    let pt = benchmark::border_pass_through(&base, &part, 0, 1);
    assert!((pt - 0.75).abs() < 1e-12, "{pt}");
    // the other direction carries no tariff change
    assert!(benchmark::border_pass_through(&base, &part, 1, 0).is_nan());
}

#[test]
fn harberger_terms_read_the_moved_tariff_on_base_and_shocked_flows() {
    let base = pair_outcome([2.0, 2.0], [0.05, 0.05]);
    // complete pass-through on good 0, units unchanged: revenue is H, the buyer loss its log
    // form; good 1, whose tariff did not move, counts in none of them
    let full = pair_outcome([2.0, 2.6], [0.15, 0.05]);
    let h = benchmark::harberger(&base, &full, 0, 1);
    assert!((h.scale - 6.0 * 0.10).abs() < 1e-15, "{h:?}");
    assert!((h.revenue - 6.0 * 0.10).abs() < 1e-15, "{h:?}");
    let loss = 6.0 * 1.05 * (1.15f64 / 1.05).ln();
    assert!((h.buyer_loss - loss).abs() < 1e-15, "{h:?}");
    // a third fewer units of good 0 at the same price: revenue on what still ships
    let mut fewer = full.clone();
    fewer.pair_units[2] = 2.0;
    fewer.pair_value[2] = 4.0;
    let h = benchmark::harberger(&base, &fewer, 0, 1);
    assert!((h.scale - 0.6).abs() < 1e-15, "{h:?}");
    assert!(
        (h.revenue - (0.15 * 4.0 - 0.05 * 6.0)).abs() < 1e-15,
        "{h:?}"
    );
    assert!((h.buyer_loss - loss).abs() < 1e-15, "{h:?}");
    // no tariff moved the other way
    assert_eq!(benchmark::harberger(&base, &full, 1, 0).scale, 0.0);
}

/// The US-China 2018 tariff case (`us-china-2018.shocks`) on the pack, printed for the record:
/// the literature reads near-complete pass-through of the tariffs to US buyer prices (Amiti,
/// Redding and Weinstein 2019; Fajgelbaum et al. 2020). Pass-through is scored on the US border
/// price of Chinese goods ([`benchmark::border_pass_through`], RFC 0411); the earlier proxy, 1 +
/// d ln q_CHN / d ln (1 + t) with q_CHN China's population-weighted buyer price of traded goods,
/// is printed beside it for comparison with the records made before. US welfare, the buyer loss
/// and the tariff revenue change are scored per unit of the case's Harberger scale H
/// ([`benchmark::harberger`], RFC 0532).
#[test]
#[ignore = "report only; about 2 minutes on the pack in release"]
fn us_china_2018_is_reported() {
    let Some(pack) = pack() else { return };
    let base = base(&pack);
    let shocked = run(&pack, "us-china-2018.shocks").unwrap();
    let w = benchmark::welfare(base, &shocked);
    let (usa, chn) = (country(&pack, "USA"), country(&pack, "CHN"));
    let traded: Vec<usize> = (0..N_GOODS).filter(|&g| TRADED[g]).collect();
    let mean_dlnq = |c: usize| {
        let (mut num, mut den) = (0.0, 0.0);
        for &g in &traded {
            let (a, b) = (base.buyer_price[c][g], shocked.buyer_price[c][g]);
            let wt = base.absorption[c][g];
            if a > 0.0 && b > 0.0 && wt > 0.0 {
                num += wt * (b / a).ln();
                den += wt;
            }
        }
        num / den
    };
    let (d_chn, d_usa) = (mean_dlnq(chn), mean_dlnq(usa));
    let d = welfare_terms(base, &shocked, usa);
    eprintln!(
        "US-China 2018 USA terms (RFC 0372): d ln I {:e}, traded price term {:e}, local price term \
         {:e}, rest-of-world d ln I {:e}, import share of income {:e}, third-country terms of trade \
         (d ln I - d ln I_row) x imports {:e}",
        d.dln_income,
        d.traded,
        d.local,
        d.dln_income_row,
        d.imports,
        (d.dln_income - d.dln_income_row) * d.imports
    );
    eprintln!(
        "US-China 2018: USA welfare {:e}, CHN welfare {:e}; traded buyer price d ln q USA {d_usa:e}, \
         CHN {d_chn:e}; border pass-through {:e} (band {}), proxy {:e}; max |dlnp| {:e}",
        w[usa],
        w[chn],
        benchmark::border_pass_through(base, &shocked, chn, usa),
        band("us_china_pass_through"),
        1.0 + d_chn / 1.061_f64.ln(),
        shocked.max_dlnp_last
    );
    let h = benchmark::harberger(base, &shocked, chn, usa);
    eprintln!(
        "US-China 2018 per H (RFC 0532): scale H {:e}, welfare {:e}, buyer loss {:e}, revenue {:e}",
        h.scale,
        w[usa] / h.scale,
        h.buyer_loss / h.scale,
        h.revenue / h.scale
    );
    let v = verdict(&h, w[usa]);
    eprintln!("US-China 2018 verdict (RFC 0532): {v}");
    // The #684 record predates RFC 0532 and holds no H, so its verdict is of the RFC 0350 band:
    // only a record that holds H is compared, and the owner-side read writes the first (#1571).
    let recorded = us_china_record();
    if recorded.get("scale_h").is_some() {
        assert_eq!(
            v,
            recorded["verdict"].as_str().unwrap(),
            "the US-China verdict moved: update us-china-2018-record.json (RFC 0532)"
        );
    }
}

/// RFC 0532: US welfare, the buyer loss and the revenue change, each per unit of H, in their bands.
fn verdict(h: &benchmark::Harberger, w: f64) -> &'static str {
    let per_h = [
        ("us_china_welfare", w),
        ("us_china_buyer_loss", h.buyer_loss),
        ("us_china_revenue", h.revenue),
    ];
    if per_h.iter().all(|&(id, v)| band(id).contains(v / h.scale)) {
        "pass"
    } else {
        "miss"
    }
}

fn us_china_record() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(data("us-china-2018-record.json")).unwrap())
        .unwrap()
}

/// The pieces of `benchmark::welfare` for country `c` (RFC 0372): d ln I, the Omega-weighted
/// buyer-price terms over traded and local goods, d ln I of every other country together, and
/// the country's imports (traded absorption off its home share) over its base income.
struct Terms {
    dln_income: f64,
    traded: f64,
    local: f64,
    dln_income_row: f64,
    imports: f64,
}

fn welfare_terms(base: &Outcome, shocked: &Outcome, c: usize) -> Terms {
    let (mut traded, mut local) = (0.0, 0.0);
    for g in (0..base.omega.width()).filter(|&g| base.omega[c][g] > 0.0) {
        let t = base.omega[c][g] * (shocked.buyer_price[c][g] / base.buyer_price[c][g]).ln();
        if g < base.traded {
            traded += t
        } else {
            local += t
        }
    }
    let row = |o: &Outcome| -> f64 {
        o.income
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != c)
            .map(|(_, y)| y)
            .sum()
    };
    let imports: f64 = (0..base.traded)
        .filter(|&g| base.home_share[c][g].is_finite())
        .map(|g| base.absorption[c][g] * (1.0 - base.home_share[c][g]))
        .sum();
    Terms {
        dln_income: (shocked.income[c] / base.income[c]).ln(),
        traded,
        local,
        dln_income_row: (row(shocked) / row(base)).ln(),
        imports: imports / base.income[c],
    }
}

/// RFC 0372 pin: the recorded US-China 2018 result (#684 fit) is a wrong-sign miss of the RFC
/// 0350 band in percent of GDP, owned by Antonio. It holds no H, so RFC 0532's verdict cannot be
/// read from it: `us_china_2018_is_reported` prints the new verdict beside it, and the record
/// takes it, with `scale_h`, at the owner-side read of the next full-pack run (#1571).
#[test]
fn us_china_2018_record_is_the_wrong_sign_miss() {
    let r = us_china_record();
    assert!(r["usa_welfare"].as_f64().unwrap() > 0.0);
    assert_eq!(r["verdict"].as_str().unwrap(), "wrong sign");
    assert_eq!(r["owner"].as_str().unwrap(), "Antonio");
    assert!(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(r["rfc"].as_str().unwrap())
            .exists()
    );
}

/// #942 diagnosis: the x10 border case tick by tick, naming the account, tick and province of
/// the ledger overflow and the price index extremes before it.
#[test]
#[ignore = "pack-gated; needs CETERIS_PACK"]
fn x10_overflow_diagnosis() {
    let Some(pack) = pack() else { return };
    let file = std::env::var("X10_FILE").unwrap_or("border-10.shocks".into());
    let text = std::fs::read_to_string(data(&file)).unwrap();
    let shocks = shock::parse(&text, codes(&pack), benchmark::n_goods(&pack).unwrap()).unwrap();
    let mut sim = Sim::new(
        benchmark::world(&pack, &shocks, anchor()).unwrap(),
        schedule(),
        SEED,
    );
    eprintln!("case {file}");
    let stats = |sim: &Sim<EconWorld>| {
        let w = sim.world();
        let inp = w.inputs();
        let ng = inp.goods.n();
        let (mut hi, mut lo) = ((f64::MIN, 0, 0), (f64::MAX, 0, 0));
        for (k, &p) in w
            .price_index
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_finite() && **p > 0.0)
        {
            if p > hi.0 {
                hi = (p, k / ng, k % ng);
            }
            if p < lo.0 {
                lo = (p, k / ng, k % ng);
            }
        }
        format!(
            "tick {} price index max {:e} (province {}, good {}), min {:e} (province {}, good {})",
            sim.tick(),
            hi.0,
            hi.1,
            hi.2,
            lo.0,
            lo.1,
            lo.2
        )
    };
    for t in 1..=TICKS {
        let before = stats(&sim);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sim.run_until(t)));
        if t >= 60 {
            let w = sim.world();
            eprintln!(
                "BILL t {t}: province 3901 wage {:.6e}, enterprise 35741 employment {:.6e}, product {:.6e}",
                w.wage[3901],
                w.employment[35741],
                w.wage[3901] * w.employment[35741]
            );
        }
        if t <= 12 || t % 8 == 0 {
            let w = sim.world();
            let ne = w.inputs().n_enterprises();
            let zombie = (0..ne)
                .filter(|&e| w.output[e] == 0.0 && w.employment[e] > 0.0)
                .count();
            let idle = (0..ne)
                .filter(|&e| w.output[e] == 0.0 && w.employment[e] == 0.0)
                .count();
            let live = (0..ne).filter(|&e| w.output[e] > 0.0).count();
            let sup0 = w
                .markets
                .supply
                .iter()
                .zip(&w.markets.demand)
                .zip(&w.markets.active)
                .filter(|((s, d), a)| **a && **s == 0.0 && **d > 0.0)
                .count();
            eprintln!(
                "FIRMS t {t}: producing {live}, employing with zero output {zombie}, idle {idle} of {ne}; active cells with demand and zero supply {sup0}"
            );
        }
        if t >= 20 && t % 4 == 0 {
            let w = sim.world();
            let ng = w.inputs().goods.n();
            let (cell, p) = w
                .markets
                .price
                .iter()
                .enumerate()
                .filter(|(_, p)| p.is_finite())
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(k, p)| (k, *p))
                .unwrap();
            let (prov, g) = (cell / ng, cell % ng);
            let wmax = w.wage.iter().cloned().fold(f64::MIN, f64::max);
            let wmed = {
                let mut v = w.wage.clone();
                v.sort_by(|a, b| a.total_cmp(b));
                v[v.len() / 2]
            };
            let mp = w.markets.price.iter().filter(|p| p.is_finite()).count();
            let hi = w
                .markets
                .price
                .iter()
                .filter(|p| p.is_finite() && **p > 10.0)
                .count();
            if t == 36 || t == 56 || t == 64 {
                let inp = w.inputs();
                for e in (0..inp.n_enterprises())
                    .filter(|&e| inp.enterprises.province[e] as usize == prov)
                {
                    eprintln!(
                        "ENT t {t} prov {prov} ent {e} good {} A {:.3e} L0 {:.3e} employment {:.3e} output {:.3e} sales {:.3e} profit {:.3e} money {}",
                        inp.enterprises.good[e],
                        inp.enterprises.a[e],
                        inp.enterprises.l0[e],
                        w.employment[e],
                        w.output[e],
                        w.sales[e],
                        w.profit[e],
                        w.ledger
                            .money(ceteris_core::ledger::AccountId((inp.n_pops() + e) as u32))
                    );
                }
            }
            eprintln!(
                "CELL t {t} prov {prov} good {g} price {p:.4e} supply {:.4e} demand {:.4e} inv {:.4e} active {} | pi_e {:.4} | wage max {wmax:.3e} median {wmed:.3e} | cells price>10: {hi} of {mp}",
                w.markets.supply[cell],
                w.markets.demand[cell],
                w.markets.inventory[cell],
                w.markets.active[cell],
                w.expected_inflation
            );
        }
        if t % 5 == 0 || t < 3 {
            let w = sim.world();
            let inp = w.inputs();
            let hi = w
                .price_index
                .iter()
                .enumerate()
                .filter(|(_, p)| p.is_finite())
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(k, _)| k / inp.goods.n())
                .unwrap();
            let nent = inp
                .enterprises
                .province
                .iter()
                .filter(|&&q| q as usize == hi)
                .count();
            let pm = |a: usize| w.ledger.money(ceteris_core::ledger::AccountId(a as u32));
            eprintln!(
                "{} | max province {hi} country {} pop {} enterprises {nent} | pop money min {} max {} negative pops {} | pop0 money {}",
                stats(&sim),
                codes(&pack)[inp.country_of(hi)],
                inp.provinces.population[hi],
                (0..inp.n_pops()).map(pm).min().unwrap(),
                (0..inp.n_pops()).map(pm).max().unwrap(),
                (0..inp.n_pops()).filter(|&a| pm(a) < 0).count(),
                pm(0)
            );
        }
        if let Err(e) = r {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            eprintln!(
                "PANIC while running to tick {t} (last completed {}): {msg}",
                sim.tick()
            );
            eprintln!("last good: {before}");
            return;
        }
    }
    eprintln!("x10 completed {TICKS} ticks without a panic");
}

/// ADR 0765: the indexed run is the plain run, the outcome bit for bit, with the largest world
/// price index over its tick-0 value across every tick beside it.
#[test]
fn an_indexed_run_reads_the_world_index_at_every_tick() {
    const TICKS: u32 = 60;
    let sim = || {
        let world = EconWorld::new(
            Arc::new(small_world()),
            EconParams::frictionless(),
            TradeParams::default(),
        );
        Sim::new(world, schedule(), SEED)
    };
    let mut plain = sim();
    let i0 = plain.world().world_price_index();
    let mut want = 1.0_f64;
    let mut before = vec![];
    for t in 1..=TICKS {
        if t == TICKS - benchmark::LAST + 1 {
            before = plain.world().markets.price.clone();
        }
        plain.run_until(t).unwrap();
        want = want.max(plain.world().world_price_index() / i0);
    }
    let w = plain.world();
    let want_o = benchmark::outcome(w, benchmark::max_dlnp(w, &before), plain.tick());
    let (o, index) = benchmark::run_sim(&mut sim(), TICKS).unwrap();
    assert_eq!(index.to_bits(), want.to_bits());
    assert!(index >= 1.0);
    assert_eq!(o.ticks, TICKS);
    assert_eq!(o.max_dlnp_last.to_bits(), want_o.max_dlnp_last.to_bits());
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&o.income), bits(&want_o.income));
}
