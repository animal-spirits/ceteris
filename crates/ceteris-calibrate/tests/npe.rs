//! Neural posterior estimation (#764, `specs/inference/SPEC.md`) on a
//! linear Gaussian model whose posterior is known: `x = (theta_1, theta_1 + theta_2) + 0.3 e`,
//! `theta` uniform on [-3, 3]^2. Away from the box edges the posterior is Gaussian with mean
//! `(x_1, x_2 - x_1)` and covariance `0.09 [[1, -1], [-1, 2]]`, correlation `-1 / sqrt 2`.
//! Pass numbers were fixed in the SPEC before the first run.

use std::sync::OnceLock;

use ceteris_calibrate::inference::Bounds;
use ceteris_calibrate::inference::design::stream;
use ceteris_calibrate::inference::npe::{self, Config, Npe};
use ceteris_calibrate::inference::sbc;
use ceteris_core::rng::Stream;

/// Test-local stream namespace for posterior draws.
const DRAWS: u16 = 0xC1F1;
const NOISE: f64 = 0.3;

fn prior() -> Bounds {
    Bounds::new(vec![-3.0; 2], vec![3.0; 2]).unwrap()
}

fn simulate(theta: &[f64], s: &mut Stream) -> Vec<f64> {
    vec![
        theta[0] + NOISE * s.normal(),
        theta[0] + theta[1] + NOISE * s.normal(),
    ]
}

fn config() -> Config {
    Config {
        simulations: 5000,
        hidden: vec![32, 32],
        components: 2,
        batch: 200,
        rate: 1e-3,
        max_epochs: 300,
        seed: 1,
        ..Config::default()
    }
}

fn trained() -> &'static Npe {
    static NPE: OnceLock<Npe> = OnceLock::new();
    NPE.get_or_init(|| npe::train(simulate, &prior(), &config()).unwrap())
}

fn on_threads<T: Send>(n: usize, f: impl FnOnce() -> T + Send) -> T {
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()
        .unwrap()
        .install(f)
}

#[test]
fn npe_recovers_the_linear_gaussian_posterior() {
    let npe = trained();
    let sd = [NOISE, NOISE * 2f64.sqrt()];
    let truths = [
        [0.0, 0.0],
        [1.0, -1.0],
        [-1.5, 0.5],
        [0.5, 1.5],
        [-0.5, -1.0],
    ];
    for (k, t) in truths.iter().enumerate() {
        let x = [t[0], t[0] + t[1]];
        let draws = npe
            .sample(&x, 4000, &mut stream(2, DRAWS, 0, k as u32))
            .unwrap();
        let n = draws.len() as f64;
        let mean: Vec<f64> = (0..2)
            .map(|i| draws.iter().map(|d| d[i]).sum::<f64>() / n)
            .collect();
        let cov = |i: usize, j: usize| {
            draws
                .iter()
                .map(|d| (d[i] - mean[i]) * (d[j] - mean[j]))
                .sum::<f64>()
                / n
        };
        for i in 0..2 {
            let err = (mean[i] - t[i]).abs() / sd[i];
            assert!(
                err <= 0.25,
                "{t:?} dim {i}: mean {} is {err:.3} sd off",
                mean[i]
            );
            let ratio = cov(i, i).sqrt() / sd[i];
            assert!(
                (0.8..=1.25).contains(&ratio),
                "{t:?} dim {i}: sd ratio {ratio:.3}"
            );
        }
        let corr = cov(0, 1) / (cov(0, 0) * cov(1, 1)).sqrt();
        assert!(
            (corr + 0.5f64.sqrt()).abs() <= 0.1,
            "{t:?}: correlation {corr:.3}"
        );
    }
}

#[test]
fn npe_passes_simulation_based_calibration() {
    let npe = trained();
    let prior = prior();
    let ranks = sbc::run(
        |s: &mut Stream| {
            let u: Vec<f64> = (0..2).map(|_| s.uniform()).collect();
            prior.from_unit(&u)
        },
        simulate,
        |x: &[f64], draws: u32, s: &mut Stream| npe.sample(x, draws as usize, s),
        300,
        99,
        3,
    )
    .unwrap();
    for d in 0..2 {
        let u = ranks.uniformity(d, 20).unwrap();
        assert!(u.p_value >= 0.01, "dim {d}: {u:?}");
    }
}

#[test]
fn npe_reproduces_across_runs_and_thread_counts() {
    let cfg = Config {
        simulations: 400,
        hidden: vec![8],
        components: 2,
        max_epochs: 5,
        seed: 4,
        ..Config::default()
    };
    let run = |threads: usize| {
        on_threads(threads, || {
            let npe = npe::train(simulate, &prior(), &cfg).unwrap();
            let draws = npe
                .sample(&[0.2, -0.4], 50, &mut stream(5, DRAWS, 0, 0))
                .unwrap();
            (npe.digest(), draws)
        })
    };
    let one = run(1);
    assert_eq!(one, run(1));
    assert_eq!(one, run(4));
}

#[test]
fn npe_refuses_bad_settings_and_summaries() {
    let cfg = Config {
        simulations: 5,
        validation: 0.01,
        ..Config::default()
    };
    assert!(npe::train(simulate, &prior(), &cfg).is_err());
    let cfg = Config {
        simulations: 20,
        max_epochs: 1,
        ..Config::default()
    };
    let nan = |_: &[f64], _: &mut Stream| vec![f64::NAN, 0.0];
    let err = npe::train(nan, &prior(), &cfg).unwrap_err();
    assert!(err.contains("simulation 0"), "{err}");
}
