#![allow(clippy::disallowed_methods)]
//! Published checks of the sequence-space HANK reference (ADR 0025). Tolerances are the ones
//! fixed in specs/money/SPEC.md (HANK reference) before the first run.

use ceteris_reference::hank::grid::{IncomeChain, asset_grid};
use ceteris_reference::hank::household::{Household, SteadyState};
use ceteris_reference::hank::jacobian::{Input, Output, brute_force, fake_news};
use ceteris_reference::hank::matrix::Mat;
use ceteris_reference::hank::nk::{NkParams, gali_closed_form, monetary_response};

/// Step of the brute-force central differences (RFC 0374).
const BRUTE_H: f64 = 1e-6;

/// Quarterly incomplete-markets calibration with seven Rouwenhorst income states.
fn risky(na: usize) -> (Household, SteadyState) {
    let hh = Household {
        beta: 0.98,
        eis: 0.5,
        chain: IncomeChain::rouwenhorst(7, 0.966, 0.5),
        grid: asset_grid(0.0, 200.0, na),
    };
    let (r, z) = (0.01, 1.0);
    let policy = hh.policy_ss(r, z, hh.va_guess(r, z), 1e-11).unwrap();
    let ss = hh.steady_state(r, z, policy, hh.d_guess(), 1e-13).unwrap();
    (hh, ss)
}

/// No income risk, `beta (1 + r) = 1`, all households at zero assets: the representative agent.
fn representative(beta: f64, eis: f64) -> (Household, SteadyState) {
    let hh = Household {
        beta,
        eis,
        chain: IncomeChain::degenerate(),
        grid: asset_grid(-1.0, 10.0, 200),
    };
    let (r, z) = (1.0 / beta - 1.0, 1.0);
    let c: Vec<f64> = hh.grid.iter().map(|a| r * a + z).collect();
    let policy = hh.policy_ss(r, z, hh.va_from_c(r, &c), 1e-12).unwrap();
    let ss = hh.steady_state(r, z, policy, hh.d_at(0.0), 1e-14).unwrap();
    (hh, ss)
}

fn max_abs(a: &Mat, b: &Mat) -> f64 {
    a.data
        .iter()
        .zip(&b.data)
        .fold(0.0, |m, (x, y)| m.max((x - y).abs()))
}

#[test]
fn rouwenhorst_chain_has_mean_one_and_stochastic_rows() {
    let ch = IncomeChain::rouwenhorst(7, 0.966, 0.5);
    let n = ch.n();
    for i in 0..n {
        let row: f64 = ch.pi[i * n..(i + 1) * n].iter().sum();
        assert!((row - 1.0).abs() < 1e-14);
    }
    let mean: f64 = ch.e.iter().zip(&ch.stationary).map(|(e, p)| e * p).sum();
    assert!((mean - 1.0).abs() < 1e-14);
    for j in 0..n {
        let next: f64 = (0..n).map(|i| ch.stationary[i] * ch.pi[i * n + j]).sum();
        assert!((next - ch.stationary[j]).abs() < 1e-14);
    }
}

#[test]
fn fake_news_jacobian_equals_brute_force_jacobian() {
    let (hh, ss) = risky(200);
    let t = 40;
    let fake = fake_news(&hh, &ss, t);
    let brute = brute_force(&hh, &ss, t, BRUTE_H);
    for o in [Output::C, Output::A] {
        for i in [Input::R, Input::Z] {
            let err = max_abs(fake.get(o, i), brute.get(o, i));
            assert!(err <= 1e-6, "{o:?} to {i:?}: max abs {err:e}");
        }
    }
}

#[test]
fn spending_out_of_income_satisfies_the_present_value_budget() {
    let (hh, ss) = risky(200);
    let t = 300;
    let jac = fake_news(&hh, &ss, t);
    let q: Vec<f64> = (0..t).map(|k| (1.0 + ss.r).powi(-(k as i32))).collect();
    let mut worst: f64 = 0.0;
    for s in 0..t {
        let pv_c: f64 = (0..t).map(|k| q[k] * jac.c_z.get(k, s)).sum();
        let lhs = pv_c + q[t - 1] * jac.a_z.get(t - 1, s);
        worst = worst.max((lhs - q[s]).abs());
    }
    assert!(worst <= 1e-8, "max abs {worst:e}");
}

#[test]
fn representative_agent_impcs_match_the_closed_form() {
    let beta = 0.99;
    let (hh, ss) = representative(beta, 0.5);
    let t = 200;
    let jac = fake_news(&hh, &ss, t);
    let mut worst: f64 = 0.0;
    for i in 0..t {
        for s in 0..t {
            let want = (1.0 - beta) * beta.powi(s as i32);
            worst = worst.max((jac.c_z.get(i, s) - want).abs());
        }
    }
    assert!(worst <= 1e-8, "max abs {worst:e}");
}

#[test]
fn monetary_shock_responses_match_gali_closed_form() {
    let (beta, eis, rho): (f64, f64, f64) = (0.99, 0.5, 0.5);
    let (hh, ss) = representative(beta, eis);
    let p = NkParams {
        beta,
        kappa: 0.1,
        phi_pi: 1.5,
        phi_y: 0.125,
    };
    let t = 300;
    let jac = fake_news(&hh, &ss, t);
    let v: Vec<f64> = (0..t).map(|k| rho.powi(k as i32)).collect();
    let (dy, dpi) = monetary_response(&jac, p, ss.r, &v).unwrap();
    let (y, pi) = gali_closed_form(p, eis, rho, 40);
    let mut worst: f64 = 0.0;
    for k in 0..40 {
        worst = worst.max((dy[k] - y[k]).abs()).max((dpi[k] - pi[k]).abs());
    }
    assert!(worst <= 1e-8, "max abs {worst:e}");
}

/// Spike of #218: fake-news Jacobians at production size (seven income states, 500 asset
/// points, T = 300). Go if under 10 s in release. Run with
/// `cargo test -p ceteris-reference --release --test hank -- --ignored --nocapture`.
#[test]
#[ignore = "timing, release only"]
fn spike_fake_news_time_at_production_size() {
    let (hh, ss) = risky(500);
    let start = std::time::Instant::now();
    let jac = fake_news(&hh, &ss, 300);
    let secs = start.elapsed().as_secs_f64();
    println!(
        "fake news, 7 x 500 states, T = 300: {secs:.3} s (C_z[0][0] = {:.6})",
        jac.c_z.get(0, 0)
    );
    assert!(secs < 10.0);
}
