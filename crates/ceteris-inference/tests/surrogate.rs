//! Deep-ensemble surrogate (#764, `specs/inference/SPEC.md`) on a toy output with jitter,
//! `sin(3 x1) + x2^2 - 0.5 x3 + 0.05 e` on the unit cube. Pass numbers were fixed before the
//! first run.

use std::sync::OnceLock;

use ceteris_inference::inference::Bounds;
use ceteris_inference::inference::design::{latin_hypercube, stream};
use ceteris_inference::inference::history::{self, Target};
use ceteris_inference::inference::surrogate::{self, Config, Ensemble};

/// Test-local stream namespace for the toy's jitter.
const JITTER: u16 = 0xC1F2;
const NOISE: f64 = 0.05;

fn f(x: &[f64]) -> f64 {
    libm::sin(3.0 * x[0]) + x[1] * x[1] - 0.5 * x[2]
}

fn cube() -> Bounds {
    Bounds::new(vec![0.0; 3], vec![1.0; 3]).unwrap()
}

fn sample(x: &[Vec<f64>], stage: u32) -> Vec<f64> {
    x.iter()
        .enumerate()
        .map(|(i, p)| f(p) + NOISE * stream(9, JITTER, stage, i as u32).normal())
        .collect()
}

fn trained(n: usize) -> Ensemble {
    let x = latin_hypercube(&cube(), n, 1, 0);
    let y = sample(&x, 0);
    surrogate::train(&cube(), &x, &y, &Config::default()).unwrap()
}

fn ensemble() -> &'static Ensemble {
    static E: OnceLock<Ensemble> = OnceLock::new();
    E.get_or_init(|| trained(2000))
}

fn on_threads<T: Send>(n: usize, f: impl FnOnce() -> T + Send) -> T {
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()
        .unwrap()
        .install(f)
}

#[test]
fn surrogate_covers_and_tracks_held_out_runs() {
    let xs = latin_hypercube(&cube(), 500, 7, 0);
    let ys = sample(&xs, 1);
    let (mut inside, mut sq) = (0usize, 0.0);
    for (x, y) in xs.iter().zip(&ys) {
        let (m, v) = ensemble().predict(x);
        if ((y - m) / v.sqrt()).abs() <= 3.0 {
            inside += 1;
        }
        sq += (f(x) - m) * (f(x) - m);
    }
    let share = inside as f64 / 500.0;
    let rmse = (sq / 500.0).sqrt();
    assert!(share >= 0.95, "share of |z| <= 3: {share}");
    assert!(rmse <= 0.10, "rmse of the mean: {rmse}");
}

#[test]
fn history_matching_on_the_surrogate_keeps_the_truth_and_rules_out_half() {
    let truth = [0.4, 0.6, 0.3];
    let t = Target {
        observed: f(&truth),
        var_obs: NOISE * NOISE,
        var_md: 0.0,
    };
    let e = std::slice::from_ref(ensemble());
    let imp = history::implausibility(e, &[t], &truth);
    assert!(imp <= 3.0, "truth implausibility {imp}");
    let kept = history::wave(e, &[t], &cube(), 4000, 3, 0).len();
    let ruled_out = 1.0 - kept as f64 / 4000.0;
    assert!(ruled_out >= 0.5, "ruled out {ruled_out}");
}

#[test]
fn surrogate_reproduces_across_runs_and_thread_counts() {
    let one = on_threads(1, || trained(500)).digest();
    let four = on_threads(4, || trained(500)).digest();
    assert_eq!(one, four);
    assert_eq!(one, trained(500).digest());
}

#[test]
fn surrogate_refuses_bad_designs() {
    let b = cube();
    let x = latin_hypercube(&b, 20, 1, 0);
    let y = sample(&x, 0);
    let cfg = Config::default();
    assert!(surrogate::train(&b, &x, &y[..19], &cfg).is_err());
    assert!(surrogate::train(&b, &x[..1], &y[..1], &cfg).is_err());
    let mut nan = y.clone();
    nan[3] = f64::NAN;
    assert!(surrogate::train(&b, &x, &nan, &cfg).is_err());
    let members = Config {
        members: 0,
        ..Config::default()
    };
    assert!(surrogate::train(&b, &x, &y, &members).is_err());
}
