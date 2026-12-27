//! Neural posterior estimation (#764, `specs/inference/SPEC.md`) on a
//! linear Gaussian model whose posterior is known: `x = (theta_1, theta_1 + theta_2) + 0.3 e`,
//! `theta` uniform on [-3, 3]^2. Away from the box edges the posterior is Gaussian with mean
//! `(x_1, x_2 - x_1)` and covariance `0.09 [[1, -1], [-1, 2]]`, correlation `-1 / sqrt 2`.
//! The robust tests add an error of sd 0.4 per summary; the MMD tests check observations
//! against the training summaries (#1103). Pass numbers were fixed in the SPEC before the first
//! run.

use std::sync::OnceLock;

use ceteris_core::rng::Stream;
use ceteris_inference::inference::Bounds;
use ceteris_inference::inference::design::stream;
use ceteris_inference::inference::mmd::{self, Null};
use ceteris_inference::inference::npe::{self, Config, Npe};
use ceteris_inference::inference::sbc;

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

/// Sd of the discrepancy in the robust tests.
const DISCREPANCY: f64 = 0.4;

/// Trained with the discrepancy as `noise`.
fn robust() -> &'static Npe {
    static NPE: OnceLock<Npe> = OnceLock::new();
    NPE.get_or_init(|| {
        let cfg = Config {
            noise: vec![DISCREPANCY; 2],
            ..config()
        };
        npe::train(simulate, &prior(), &cfg).unwrap()
    })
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
    assert_recovers(trained(), NOISE);
}

#[test]
fn npe_with_discrepancy_noise_widens_to_the_known_posterior() {
    assert_recovers(robust(), (NOISE * NOISE + DISCREPANCY * DISCREPANCY).sqrt());
}

/// At five noise-free observations: means, sds and correlation of the posterior of the toy
/// with total noise sd `noise`.
fn assert_recovers(npe: &Npe, noise: f64) {
    let sd = [noise, noise * 2f64.sqrt()];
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

/// SBC p-values of `npe` on data from the toy plus an error of sd `extra` per summary.
fn sbc_p(npe: &Npe, extra: f64) -> [f64; 2] {
    let prior = prior();
    let ranks = sbc::run(
        |s: &mut Stream| {
            let u: Vec<f64> = (0..2).map(|_| s.uniform()).collect();
            prior.from_unit(&u)
        },
        |theta: &[f64], s: &mut Stream| {
            let x = simulate(theta, s);
            x.iter().map(|v| v + extra * s.normal()).collect()
        },
        |x: &[f64], draws: u32, s: &mut Stream| npe.sample(x, draws as usize, s),
        300,
        99,
        3,
    )
    .unwrap();
    [0, 1].map(|d| ranks.uniformity(d, 20).unwrap().p_value)
}

#[test]
fn npe_passes_simulation_based_calibration() {
    let p = sbc_p(trained(), 0.0);
    assert!(p.iter().all(|p| *p >= 0.01), "{p:?}");
}

#[test]
fn discrepancy_noise_restores_calibration_under_misspecification() {
    let robust = sbc_p(robust(), DISCREPANCY);
    assert!(robust.iter().all(|p| *p >= 0.01), "with noise: {robust:?}");
    let plain = sbc_p(trained(), DISCREPANCY);
    assert!(plain.iter().all(|p| *p < 1e-3), "without: {plain:?}");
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
    let cfg = Config {
        noise: vec![0.1],
        ..cfg
    };
    let err = npe::train(simulate, &prior(), &cfg).unwrap_err();
    assert!(err.contains("noise"), "{err}");
}

/// The MMD null of the trained toy.
fn null() -> &'static Null {
    static NULL: OnceLock<Null> = OnceLock::new();
    NULL.get_or_init(|| {
        let cfg = mmd::Config {
            samples: 300,
            seed: 6,
            ..mmd::Config::default()
        };
        trained().null(&cfg).unwrap()
    })
}

#[test]
fn mmd_check_holds_its_size_on_data_from_the_model() {
    let prior = prior();
    let flagged: Vec<(usize, f64)> = (0..200u32)
        .filter_map(|i| {
            let mut s = stream(7, DRAWS, 1, i);
            let u: Vec<f64> = (0..2).map(|_| s.uniform()).collect();
            let x = simulate(&prior.from_unit(&u), &mut s);
            let check = trained().check(null(), &x).unwrap();
            check.misspecified().then_some((i as usize, check.p_value))
        })
        .collect();
    assert!(
        flagged.len() <= 20,
        "{} of 200 flagged: {flagged:?}",
        flagged.len()
    );
}

#[test]
fn mmd_check_flags_summaries_the_model_cannot_produce() {
    for x in [
        [6.0, 6.0],
        [-6.0, -6.0],
        [3.0, -6.0],
        [-3.0, 6.0],
        [0.0, 9.0],
    ] {
        let check = trained().check(null(), &x).unwrap();
        assert!(check.misspecified(), "{x:?}: {check:?}");
    }
}

#[test]
fn sample_checked_refuses_flagged_summaries() {
    let npe = trained();
    let err = npe
        .sample_checked(null(), &[6.0, 6.0], 100, &mut stream(8, DRAWS, 0, 0))
        .unwrap_err();
    assert!(err.contains("outside"), "{err}");
    let draws = npe
        .sample_checked(null(), &[0.5, 0.0], 100, &mut stream(8, DRAWS, 0, 1))
        .unwrap();
    assert_eq!(draws.len(), 100);
}

#[test]
fn check_refuses_malformed_summaries_and_powerless_nulls() {
    let npe = trained();
    for x in [
        &[0.5, 0.0, f64::NAN][..],
        &[0.5][..],
        &[0.5, f64::INFINITY][..],
    ] {
        let err = npe.check(null(), x).unwrap_err();
        assert!(err.contains("2 finite values"), "{x:?}: {err}");
        let err = npe
            .sample_checked(null(), x, 10, &mut stream(8, DRAWS, 0, 2))
            .unwrap_err();
        assert!(err.contains("2 finite values"), "{x:?}: {err}");
        assert!(npe.sample(x, 10, &mut stream(8, DRAWS, 0, 3)).is_err());
    }
    // 19 shuffles: the smallest p-value is 1/20, never below the level.
    for (shuffles, ok) in [(19, false), (20, true)] {
        let cfg = mmd::Config {
            shuffles,
            samples: 50,
            seed: 6,
        };
        assert_eq!(npe.null(&cfg).is_ok(), ok, "{shuffles} shuffles");
    }
}

#[test]
fn mmd_null_reproduces_across_runs_and_thread_counts() {
    let cfg = Config {
        simulations: 400,
        hidden: vec![8],
        components: 2,
        max_epochs: 5,
        seed: 4,
        ..Config::default()
    };
    let check = mmd::Config {
        shuffles: 200,
        samples: 100,
        seed: 9,
    };
    let run = |threads: usize| {
        on_threads(threads, || {
            let npe = npe::train(simulate, &prior(), &cfg).unwrap();
            let null = npe.null(&check).unwrap();
            (null.digest(), npe.check(&null, &[0.2, -0.4]).unwrap())
        })
    };
    let one = run(1);
    assert_eq!(one, run(1));
    assert_eq!(one, run(4));
}

/// A learning rate that is not finite and positive would return the initial weights as trained
/// (#1514); the check comes before any simulation.
#[test]
fn npe_refuses_a_bad_learning_rate() {
    for rate in [0.0, -1e-3, f64::NAN] {
        let cfg = Config { rate, ..config() };
        let e = npe::train(simulate, &prior(), &cfg).unwrap_err();
        assert!(e.contains("learning rate"), "{e}");
    }
}
