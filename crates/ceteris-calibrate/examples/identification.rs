//! Identification of the free parameters reachable on the P2 fixture against the five E2
//! statistics (spec 15.2, #224, #805): Sobol indices of each statistic over the register
//! priors (global), and the local sensitivity matrix at the E2 start (Brun, Reichert and
//! Kuensch 2001). The trade gain share is drawn per member, as in the E2 ensemble.
//!
//! cargo run --release -p ceteris-calibrate --example identification -- [screen|local|sobol N]

use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::inference::design::latin_hypercube;
use ceteris_calibrate::inference::{Bounds, sobol};
use ceteris_calibrate::speed_search::{Design, Ensemble, Evaluate, Moments};
use ceteris_calibrate::speed_shocks::Window;
use ceteris_econ::fixture::small_world;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::params::EconParams;
use ceteris_trade::TradeParams;
use rayon::prelude::*;

const NAMES: [&str; 8] = [
    "ln trade.kappa1",
    "trade.kappa2",
    "econ.kappa_w",
    "econ.delta_w",
    "econ.eta",
    "trade.c_max",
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

fn bounds() -> Bounds {
    Bounds::new(
        vec![
            libm::log(0.05),
            0.0,
            0.05,
            0.0,
            0.1,
            0.05,
            libm::log(0.004),
            libm::log(1.0),
        ],
        vec![
            libm::log(0.5),
            0.5,
            0.5,
            1.0,
            1.0,
            0.2,
            libm::log(0.65),
            libm::log(24.0),
        ],
    )
    .unwrap()
}

fn start() -> Vec<f64> {
    let (e, t) = (EconParams::default(), TradeParams::default());
    vec![
        libm::log(0.05),
        0.05,
        e.kappa_w,
        e.delta_w,
        e.eta,
        t.c_max,
        libm::log(t.expectation_gain),
        libm::log(e.write_off_months),
    ]
}

/// The five statistics at `x`, or `None` when a member fails.
fn stats(inputs: &Arc<EconInputs>, x: &[f64]) -> Option<[f64; 5]> {
    let econ = EconParams {
        write_off_months: libm::exp(x[7]),
        ..EconParams::default()
    };
    let trade = TradeParams {
        c_max: x[5],
        expectation_gain: libm::exp(x[6]),
        ..TradeParams::default()
    };
    let mut e = Ensemble {
        inputs: Arc::clone(inputs),
        base: (econ, trade),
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

fn screen(inputs: &Arc<EconInputs>, n: usize) {
    let t = Instant::now();
    let xs = latin_hypercube(&bounds(), n, 7, 0);
    let ys: Vec<_> = xs.par_iter().map(|x| stats(inputs, x)).collect();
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
fn local(inputs: &Arc<EconInputs>, spread: &[f64; 5], step: f64) {
    let b = bounds();
    let x0 = start();
    let cols: Vec<Vec<f64>> = (0..x0.len())
        .into_par_iter()
        .map(|j| {
            let h = step * (b.hi[j] - b.lo[j]);
            let (mut up, mut dn) = (x0.clone(), x0.clone());
            up[j] = (x0[j] + h).min(b.hi[j]);
            dn[j] = (x0[j] - h).max(b.lo[j]);
            let (Some(yu), Some(yd)) = (stats(inputs, &up), stats(inputs, &dn)) else {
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

fn global(inputs: &Arc<EconInputs>, n: usize) {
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
        let y = stats(inputs, x);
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
    let inputs = Arc::new(small_world());
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d: usize| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    match args.first().map(String::as_str) {
        Some("screen") => screen(&inputs, n(1, 16)),
        Some("local") => {
            let s: Vec<f64> = args[1..6].iter().map(|s| s.parse().unwrap()).collect();
            local(
                &inputs,
                &s.try_into().expect("five spreads"),
                n(6, 0) as f64 / 1000.0,
            )
        }
        Some("sobol") => global(&inputs, n(1, 32)),
        _ => eprintln!("usage: identification screen [N] | local S1..S5 STEP_PERMILLE | sobol [N]"),
    }
}
