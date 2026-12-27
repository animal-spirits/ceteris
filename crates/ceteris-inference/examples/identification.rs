//! Identification of the free parameters reachable on the P2 fixture, or on the calibrated
//! pack in `CETERIS_PACK`, against the five E2 statistics (spec 15.2, #224, #805, #905): Sobol
//! indices of each statistic over the register priors (global), and the local sensitivity
//! matrix at the E2 start (Brun, Reichert and Kuensch 2001). The trade gain share is drawn per
//! member, as in the E2 ensemble. On a pack the design is the E2 one (`Design::default`), the US
//! and the 20 Okun economies; on the fixture 48 months and its two countries.
//!
//! cargo run --release -p ceteris-inference --example identification -- [screen|local|sobol|growth N|probe X1..X8]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::benchmark;
use ceteris_econ::EconWorld;
use ceteris_econ::fixture::small_world;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::params::EconParams;
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_inference::inference::design::latin_hypercube;
use ceteris_inference::inference::{Bounds, sobol};
use ceteris_inference::speed_search::{Design, Ensemble, Evaluate, Moments};
use ceteris_inference::speed_series::Month;
use ceteris_inference::speed_shocks::Window;
use ceteris_trade::TradeParams;
use rayon::prelude::*;

/// The 20 economies of Ball, Leigh and Loungani (2017, Table 5), ADR 0435.
const OKUN_ECONOMIES: [&str; 20] = [
    "AUS", "AUT", "BEL", "CAN", "DNK", "FIN", "FRA", "DEU", "IRL", "ITA", "JPN", "NLD", "NZL",
    "NOR", "PRT", "ESP", "SWE", "CHE", "GBR", "USA",
];

/// The world the statistics are taken on.
struct Setup {
    inputs: Arc<EconInputs>,
    trade: TradeParams,
    us: usize,
    advanced: Vec<Option<usize>>,
    design: Design,
}

impl Setup {
    fn load() -> Setup {
        let Some(pack) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
            return Setup {
                inputs: Arc::new(small_world()),
                trade: TradeParams::default(),
                us: 0,
                advanced: vec![Some(0), None],
                design: Design {
                    months: 48,
                    window: Window {
                        fork: 12,
                        months: 36,
                    },
                },
            };
        };
        let graph = Pack::load(&pack, &TransportParams::default()).expect("pack");
        let inputs = EconInputs::from_pack(&graph, &pack).expect("pack inputs");
        let codes = benchmark::codes(&pack).expect("country codes");
        let index = |code: &str| codes.iter().position(|c| c == code);
        Setup {
            trade: inputs.trade_params(),
            inputs: Arc::new(inputs),
            us: index("USA").expect("the pack has the US"),
            advanced: OKUN_ECONOMIES.iter().map(|c| index(c)).collect(),
            design: Design::default(),
        }
    }
}

const NAMES: [&str; 8] = [
    "ln trade.kappa1",
    "trade.kappa2",
    "econ.kappa_w",
    "econ.delta_w",
    "econ.eta",
    "trade.c_max_wage",
    "ln trade.expectation_gain",
    "ln econ.write_off_months",
];
const STATS: [&str; 5] = [
    "kappa1 frequency",
    "ln kappa2 half-life",
    "kappa_w slope",
    "delta_w cut share",
    "eta Okun",
];
fn members() -> usize {
    std::env::var("MEMBERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2)
}

/// `KAPPA2` fixes trade.kappa2 (start and both bounds) at a value. The start is the register's
/// otherwise: kappa2 0 (P03b off).
fn kappa2_fixed() -> Option<f64> {
    std::env::var("KAPPA2").ok().and_then(|s| s.parse().ok())
}

fn bounds() -> Bounds {
    let mut b = Bounds::new(
        vec![
            libm::log(0.05),
            0.0,
            0.01,
            0.0,
            0.1,
            0.05,
            libm::log(0.004),
            libm::log(1.0),
        ],
        vec![
            libm::log(0.5),
            0.5,
            0.15,
            1.0,
            1.0,
            0.2,
            libm::log(0.65),
            libm::log(24.0),
        ],
    )
    .unwrap();
    if let Some(v) = kappa2_fixed() {
        (b.lo[1], b.hi[1]) = (v, v);
    }
    b
}

fn start(trade: &TradeParams) -> Vec<f64> {
    let (e, t) = (EconParams::default(), trade);
    vec![
        libm::log(0.05),
        kappa2_fixed().unwrap_or(0.0),
        e.kappa_w,
        e.delta_w,
        e.eta,
        t.c_max_wage,
        libm::log(t.expectation_gain),
        libm::log(e.write_off_months),
    ]
}

/// The five statistics at `x`, or `None` when a member fails.
fn stats(w: &Setup, x: &[f64]) -> Option<[f64; 5]> {
    let econ = EconParams {
        write_off_months: libm::exp(x[7]),
        ..EconParams::default()
    };
    let trade = TradeParams {
        c_max_wage: x[5],
        expectation_gain: libm::exp(x[6]),
        ..w.trade.clone()
    };
    let mut e = Ensemble {
        inputs: Arc::clone(&w.inputs),
        base: (econ, trade),
        us: w.us,
        advanced: w.advanced.clone(),
        design: w.design,
    };
    let m: Moments = e
        .moments(&[libm::exp(x[0]), x[1], x[2], x[3], x[4]], members())
        .ok()?;
    let v = |i: usize| m.estimate(i).map(|e| e.value);
    Some([
        v(0)?,
        libm::log(v(1)?.clamp(1e-3, 1200.0)),
        v(2)?,
        v(3)?,
        v(4)?,
    ])
}

/// The parameters at `x` on the setup's base, without member draws.
fn params(w: &Setup, x: &[f64]) -> (EconParams, TradeParams) {
    (
        EconParams {
            kappa_w: x[2],
            delta_w: x[3],
            eta: x[4],
            write_off_months: libm::exp(x[7]),
            ..EconParams::default()
        },
        TradeParams {
            kappa1: libm::exp(x[0]),
            kappa2: x[1],
            c_max_wage: x[5],
            expectation_gain: libm::exp(x[6]),
            ..w.trade.clone()
        },
    )
}

/// Unemployment, 100 ln price level and 100 ln output per country, by month, over 48 months.
fn path(w: &Setup, (e, t): (EconParams, TradeParams)) -> Vec<Vec<f64>> {
    let mut sim = EconWorld::sim(Arc::clone(&w.inputs), e, t);
    (0..48)
        .map(|_| {
            sim.step().expect("tick");
            let m = Month::read(sim.world());
            let ln = |v: &[f64]| v.iter().map(|y| 100.0 * libm::log(*y)).collect::<Vec<_>>();
            [m.unemployment.clone(), ln(&m.price), ln(&m.output)].concat()
        })
        .collect()
}

/// The largest |ln w - ln w_base| over provinces, by month, after every province's wage is
/// raised 1e-6 in log at the start: the wage dynamics' own growth, against the coupled
/// block's spectral radius (#910).
fn probe(w: &Setup, x: &[f64]) {
    let run = |shock: f64| {
        let mut sim = EconWorld::sim(Arc::clone(&w.inputs), params(w, x).0, params(w, x).1);
        sim.world_mut()
            .wage
            .iter_mut()
            .for_each(|v| *v *= libm::exp(shock));
        (0..48)
            .map(|_| {
                sim.step().expect("tick");
                sim.world()
                    .wage
                    .iter()
                    .map(|v| libm::log(*v))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    let (base, hit) = (run(0.0), run(1e-6));
    for (t, (b, h)) in base.iter().zip(&hit).enumerate() {
        let d = b
            .iter()
            .zip(h)
            .map(|(a, c)| (c - a).abs())
            .fold(0.0, f64::max);
        println!("month {t} max |d ln w| {d:.3e}");
    }
}

/// Share of province ticks over 48 months at which the wage step's clip c_max_wage bound, and
/// share of provinces whose wage change flipped sign every month from 36 to 47 (the wage rule's
/// sawtooth, which a clip-bound cycle hides from the growth measure).
fn wage_cycles(w: &Setup, (e, t): (EconParams, TradeParams)) -> (f64, f64) {
    let mut sim = EconWorld::sim(Arc::clone(&w.inputs), e, t);
    let mut wages = Vec::new();
    for month in 0..48 {
        sim.step().expect("tick");
        if month >= 35 {
            wages.push(sim.world().wage.clone());
        }
    }
    let ticks = &sim.world().wage_clip_ticks;
    let clip = ticks.iter().map(|&n| f64::from(n)).sum::<f64>() / (48.0 * ticks.len() as f64);
    let saws = (0..ticks.len())
        .filter(|&i| {
            let d: Vec<f64> = wages
                .windows(2)
                .map(|p| libm::log(p[1][i] / p[0][i]))
                .collect();
            d.windows(2).all(|d| d[0] * d[1] < 0.0)
        })
        .count();
    (clip, saws as f64 / ticks.len() as f64)
}

/// For `n` Latin hypercube points of the box: the growth from month 24 to month 47 of the
/// largest derivative of the monthly aggregates in ln kappa1 (central difference, step 1e-9,
/// where the paths are linear in the step). A ratio far above 1 marks a path that diverges.
fn growth(w: &Setup, n: usize) {
    let xs = latin_hypercube(&bounds(), n, 7, 0);
    let rows: Vec<(&Vec<f64>, f64, (f64, f64))> = xs
        .par_iter()
        .map(|x| {
            let h = 1e-9;
            let at = |s: f64| {
                let mut y = x.clone();
                y[0] += s;
                path(w, params(w, &y))
            };
            let (up, dn) = (at(h), at(-h));
            let d = |m: usize| {
                up[m]
                    .iter()
                    .zip(&dn[m])
                    .map(|(a, b)| ((a - b) / (2.0 * h)).abs())
                    .fold(0.0, f64::max)
            };
            (x, d(47) / d(24), wage_cycles(w, params(w, x)))
        })
        .collect();
    for (x, r, (c, saw)) in &rows {
        println!(
            "kappa1 {:.3} kappa2 {:.3} growth {r:.3e} clip {c:.3} saw {saw:.3} at {x:.3?}",
            libm::exp(x[0]),
            x[1]
        );
    }
    let diverging = rows.iter().filter(|r| r.1 > 10.0).count();
    let sawing = rows.iter().filter(|r| r.2.1 > 0.0).count();
    let either = rows.iter().filter(|r| r.1 > 10.0 || r.2.1 > 0.0).count();
    println!(
        "growth: {n} points, {diverging} with growth above 10, {sawing} with a wage sawtooth, {either} either"
    );
}

fn screen(w: &Setup, n: usize) {
    let t = Instant::now();
    let xs = latin_hypercube(&bounds(), n, 7, 0);
    let ys: Vec<_> = xs.par_iter().map(|x| stats(w, x)).collect();
    let failed = ys.iter().filter(|y| y.is_none()).count();
    println!("screen: {n} points in {:.1?}, {failed} failed", t.elapsed());
    for (x, y) in xs.iter().zip(&ys) {
        println!("{x:.3?} -> {y:.4?}");
    }
}

/// Central differences of the statistics at the start with steps of `step` of each box width,
/// scaled by the statistic's spread over the prior box (`spread`) and the parameter's box
/// width: the sensitivity matrix of Brun et al. (2001). Slopes that grow as the step shrinks
/// mark a statistic that jumps.
fn local(w: &Setup, spread: &[f64; 5], step: f64) {
    let b = bounds();
    let x0 = start(&w.trade);
    let cols: Vec<Vec<f64>> = (0..x0.len())
        .into_par_iter()
        .map(|j| {
            let h = step * (b.hi[j] - b.lo[j]);
            let (mut up, mut dn) = (x0.clone(), x0.clone());
            up[j] = (x0[j] + h).min(b.hi[j]);
            dn[j] = (x0[j] - h).max(b.lo[j]);
            let (Some(yu), Some(yd)) = (stats(w, &up), stats(w, &dn)) else {
                return vec![f64::NAN; 5];
            };
            (0..5)
                .map(|i| (yu[i] - yd[i]) / (up[j] - dn[j]) * (b.hi[j] - b.lo[j]) / spread[i])
                .collect()
        })
        .collect();
    println!("local sensitivity at the start (rows: parameters; columns: statistics):");
    for (j, c) in cols.iter().enumerate() {
        let norm = c.iter().map(|v| v * v).sum::<f64>().sqrt();
        println!("{:28} {c:8.3?}  norm {norm:.3}", NAMES[j]);
    }
}

fn global(w: &Setup, n: usize) {
    let b = bounds();
    let t = Instant::now();
    // One pass of the design: memoise by bit pattern so the five statistics share evaluations.
    let cache =
        std::sync::Mutex::new(std::collections::BTreeMap::<Vec<u64>, Option<[f64; 5]>>::new());
    let eval = |x: &[f64]| -> Option<[f64; 5]> {
        let key: Vec<u64> = x.iter().map(|v| v.to_bits()).collect();
        if let Some(y) = cache.lock().unwrap().get(&key) {
            return *y;
        }
        let y = stats(w, x);
        cache.lock().unwrap().insert(key, y);
        y
    };
    for (i, name) in STATS.iter().enumerate() {
        let ix = sobol::indices(|x| eval(x).map_or(f64::NAN, |y| y[i]), &b, n, 11);
        println!("{name}: variance {:.4e}", ix.variance);
        for (j, name) in NAMES.iter().enumerate() {
            println!(
                "  {name:28} first {:6.3} total {:6.3}",
                ix.first[j], ix.total[j]
            );
        }
    }
    let failed = cache
        .lock()
        .unwrap()
        .values()
        .filter(|y| y.is_none())
        .count();
    println!(
        "sobol: n {n}, {} evaluations ({failed} failed) in {:.1?}",
        cache.lock().unwrap().len(),
        t.elapsed()
    );
}

fn main() {
    let setup = Setup::load();
    let inputs = &setup;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d: usize| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    match args.first().map(String::as_str) {
        Some("screen") => screen(inputs, n(1, 16)),
        Some("local") => {
            let s: Vec<f64> = args[1..6].iter().map(|s| s.parse().unwrap()).collect();
            local(
                inputs,
                &s.try_into().expect("five spreads"),
                n(6, 0) as f64 / 1000.0,
            )
        }
        Some("sobol") => global(inputs, n(1, 32)),
        Some("growth") => growth(inputs, n(1, 64)),
        Some("probe") => {
            let x: Vec<f64> = args[1..9].iter().map(|s| s.parse().unwrap()).collect();
            probe(inputs, &x)
        }
        _ => eprintln!(
            "usage: [CETERIS_PACK=dir] [KAPPA2=v] [MEMBERS=n] identification screen [N] | local S1..S5 STEP_PERMILLE | sobol [N] | growth [N] | probe X1..X8"
        ),
    }
}
