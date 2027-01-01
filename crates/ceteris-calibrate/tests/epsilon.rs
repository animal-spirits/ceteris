//! The dark distance cost fit (ADR 0272) on the P2 fixture.
#![allow(clippy::disallowed_methods)] // offline fitting test, as the crate

use std::path::PathBuf;

use ceteris_calibrate::border;
use ceteris_calibrate::epsilon::{self, Gravity, Targets};
use ceteris_calibrate::steady::{self, CalibrationError, Limits};
use ceteris_econ_io::PackInputs;
use ceteris_reference::io::{self, Inputs};

fn fixture() -> PathBuf {
    std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    )
}

fn quiet() -> impl FnMut(&str) {
    |_| {}
}

/// Pair distances for the fixture's countries: spread on a line, so ln distance varies.
fn ln_distance(n: usize) -> Vec<f64> {
    (0..n * n)
        .map(|k| {
            let (a, b) = (k / n, k % n);
            if a == b {
                f64::NAN
            } else {
                (500.0 * (a.abs_diff(b) as f64 + 0.3 * ((a + b) % 3) as f64)).ln()
            }
        })
        .collect()
}

struct World {
    inp: Inputs,
    class: Vec<usize>,
    groups: Vec<Vec<usize>>,
    icio: Vec<bool>,
    ln_d: Vec<f64>,
    gravity: Gravity,
}

fn world() -> World {
    let inp = io::load(fixture()).unwrap();
    let n_traded = inp.traded.iter().filter(|&&t| t).count();
    let class = inp.theta_class[..n_traded].to_vec();
    let n = inp.n_countries();
    let ln_d = ln_distance(n);
    let distw: Vec<f64> = ln_d.iter().map(|l| l.exp()).collect();
    let gravity = Gravity::new(n, &distw, &vec![0.0; n * n]);
    World {
        groups: border::friction_groups(&class),
        icio: vec![true; n],
        class,
        ln_d,
        gravity,
        inp,
    }
}

/// Targets as the model makes them at a known epsilon and nu: the nu targets and the data flows.
fn known(w: &World, epsilon: f64, nu_group: &[f64]) -> (Vec<f64>, Vec<f64>) {
    known_scaled(w, epsilon, &[1.0; border::N_CLASSES], nu_group)
}

fn known_scaled(w: &World, epsilon: f64, scale: &[f64], nu_group: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let d0 = epsilon::class_offsets(&w.inp, &w.class, &w.ln_d);
    let at = epsilon::at_epsilon(&w.inp, &w.class, &w.ln_d, &d0, scale, epsilon).unwrap();
    let nu = border::nu_of_goods(&w.groups, nu_group, &at.border_nu);
    let target =
        border::data_state_shares(&at, &nu, &w.groups, &w.icio, Limits::default()).unwrap();
    let (spend, supply) = border::spending_at(&at, &nu, Limits::default()).unwrap();
    let pairs =
        border::data_state_pair_values(&at, &nu, &spend, &supply, Limits::default()).unwrap();
    let (n, g, t) = (w.inp.n_countries(), w.inp.n_goods(), w.class.len());
    let flows = (0..n * n * t).map(|i| pairs[(i / t) * g + i % t]).collect();
    (target, flows)
}

/// epsilon 0 leaves the inputs as they are.
#[test]
fn epsilon_zero_is_the_inputs() {
    let w = world();
    let at = epsilon::at_epsilon(
        &w.inp,
        &w.class,
        &w.ln_d,
        &[0.0; border::N_CLASSES],
        &[1.0; border::N_CLASSES],
        0.0,
    )
    .unwrap();
    assert_eq!(at.crossing.k, w.inp.crossing.k);
}

/// Targets made at a known epsilon and nu come back from the fit: epsilon to its tolerance, the
/// shares to the nu fit's, the pooled coefficient to the data's.
#[test]
fn fit_recovers_a_known_epsilon() {
    let w = world();
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.0];
    let e0 = 0.4;
    let (nu_target, data_flows) = known(&w, e0, &nu_group);
    let t = Targets {
        theta_fit: false,
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
    };
    let fit = epsilon::fit_epsilon(&w.inp, &t, Limits::default(), &mut quiet()).unwrap();
    println!("{fit:?}");
    let json = fit.json().compact();
    assert!(
        json.contains("\"epsilon\"") && json.contains("\"held_out\""),
        "{json}"
    );
    assert!(!fit.at_zero);
    let file = tempfile::tempdir().unwrap().keep().join("epsilon.json");
    std::fs::write(&file, fit.json().pretty()).unwrap();
    let read = epsilon::read_fit(&file).unwrap();
    let e = read.epsilon;
    assert_eq!((e, read.nu), (fit.trial.epsilon, fit.trial.fit.nu.clone()));
    assert_eq!(read.ln_d0.len(), fit.trial.ln_d0.len());
    assert_eq!(read.scale, fit.trial.scale);
    assert_eq!(read.theta2, Some(fit.trial.theta2));
    assert!((fit.trial.epsilon - e0).abs() <= 2.0 * epsilon::EPSILON_TOL);
    assert!(fit.held_out.iter().all(|c| c.within), "{:?}", fit.held_out);
}

/// A model whose coefficient is already at the data's keeps epsilon 0.
#[test]
fn data_at_epsilon_zero_keeps_zero() {
    let w = world();
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.0];
    let (nu_target, mut data_flows) = known(&w, 0.0, &nu_group);
    // The data's coefficient a hair weaker than the model's own: the refitted nu is the known one
    // only to the fit's tolerance, so equal coefficients would leave the sign to rounding.
    let (n, n_t) = (w.inp.n_countries(), w.class.len());
    for (i, v) in data_flows.iter_mut().enumerate() {
        let l = w.ln_d[i / n_t];
        if l.is_finite() {
            *v *= (1e-3 * l).exp();
        }
    }
    debug_assert_eq!(data_flows.len(), n * n * n_t);
    let t = Targets {
        theta_fit: false,
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
    };
    let fit = epsilon::fit_epsilon(&w.inp, &t, Limits::default(), &mut quiet()).unwrap();
    assert!(fit.at_zero && fit.trial.epsilon == 0.0);
}

/// The economy's kernel with a `PairDistance` and the reference inputs at the same epsilon give
/// the same crossings, the tables round-trip, and the economy reads them back from them: the
/// calibration and the run apply one distance cost.
#[test]
fn run_and_calibration_apply_the_same_distance_cost() {
    use ceteris_calibrate::write::{self, Distance};
    use ceteris_econ::EconParams;
    use ceteris_econ::fixture::small_world;
    use ceteris_econ_io::distance::read_pair_distance;
    use ceteris_econ_io::export::write_inputs;
    use ceteris_trade::{Kernel, PairDistance, TradeParams};

    let mut econ = small_world();
    let n = econ.n_countries();
    let ln_d = ln_distance(n);
    let d = Distance {
        epsilon: 0.4,
        ln_d0: vec![6.0, 6.2, 6.4, f64::NAN, f64::NAN],
        scale: vec![1.0, 0.7, 1.0, 1.0, 1.0],
        ln_d: ln_d.clone(),
    };
    let dir = tempfile::tempdir().unwrap();
    write::write_distance(dir.path(), &d).unwrap();
    let read = write::read_distance(dir.path(), n).unwrap().unwrap();
    assert_eq!(read.epsilon, 0.4);
    assert_eq!(&read.ln_d0[..3], &d.ln_d0[..3]);
    assert_eq!(read.scale, d.scale);
    assert!(
        read.ln_d
            .iter()
            .zip(&ln_d)
            .all(|(a, b)| a == b || (a.is_nan() && b.is_nan()))
    );

    let export = |econ: &ceteris_econ::EconInputs| {
        let trade = TradeParams::default();
        let kernel = Kernel::build(&econ.network, &econ.weight, &econ.wedges, &trade);
        let tmp = tempfile::tempdir().unwrap();
        write_inputs(tmp.path(), econ, &kernel, &EconParams::default(), &trade).unwrap();
        io::load(tmp.path()).unwrap()
    };
    let plain = export(&econ);
    let pair: PairDistance = read_pair_distance(dir.path(), n).unwrap().unwrap();
    econ.network.pair_distance = Some(pair);
    let run = export(&econ);
    let cal = epsilon::at_distance(&plain, &read).unwrap();
    assert_ne!(run.crossing.k, plain.crossing.k);
    for (j, (a, b)) in run.crossing.k.iter().zip(&cal.crossing.k).enumerate() {
        assert!(
            (a - b).abs() <= 1e-12 * a.abs().max(b.abs()),
            "crossing {j}: run {a}, calibration {b}"
        );
    }
    for (a, b) in run.crossing.inv_loss.iter().zip(&cal.crossing.inv_loss) {
        assert!((a - b).abs() <= 1e-12 * a.abs().max(b.abs()));
    }
}

/// A cached fit is bit-identical to an uncached one, a second run replays every trial from the
/// cache, and a changed target misses it.
#[test]
fn cached_fit_is_bit_identical() {
    let w = world();
    let (nu_target, data_flows) = known(&w, 0.4, &[0.15, 0.6, 0.35, 0.0, 0.0]);
    let targets = |nu: &[f64]| -> Vec<f64> { nu.to_vec() };
    let run = |nu: &[f64], cache: Option<&std::path::Path>| {
        let nu = targets(nu);
        let t = Targets {
            theta_fit: false,
            nu_target: &nu,
            icio: &w.icio,
            theta_class: &w.class,
            ln_d: &w.ln_d,
            gravity: &w.gravity,
            data_flows: &data_flows,
        };
        let mut lines = vec![];
        let fit = epsilon::fit_epsilon_cached(&w.inp, &t, Limits::default(), cache, &mut |l| {
            lines.push(l.to_owned())
        })
        .unwrap();
        // the class fit's lines follow the trials' (RFC 0688 tests them)
        lines.truncate(fit.evaluations);
        (
            format!("{:?}", fit.json().compact()),
            fit.trial.epsilon,
            lines,
        )
    };
    let dir = tempfile::tempdir().unwrap();
    let (plain, e_plain, _) = run(&nu_target, None);
    let (first, e_first, _) = run(&nu_target, Some(dir.path()));
    let (second, e_second, lines) = run(&nu_target, Some(dir.path()));
    assert_eq!(plain, first);
    assert_eq!(plain, second);
    assert_eq!(e_plain.to_bits(), e_first.to_bits());
    assert_eq!(e_plain.to_bits(), e_second.to_bits());
    assert!(
        lines.iter().all(|l| l.ends_with("from the cache")),
        "{lines:?}"
    );
    // a different target is a different key
    let mut other = nu_target.clone();
    other[0] *= 0.9;
    let (_, _, lines) = run(&other, Some(dir.path()));
    assert!(lines.iter().any(|l| !l.ends_with("from the cache")));
}

/// A class whose target share lies above what its distance cost allows (nu clamps at 0) takes
/// s_c < 1 and meets the target with nu = 0; the other classes keep s_c = 1 (ADR 0375, 0376).
#[test]
fn clamped_class_takes_an_epsilon_scale() {
    let w = world();
    let (e0, c, s0) = (0.4, 1, 0.5);
    let mut scale = [1.0; border::N_CLASSES];
    scale[c] = s0;
    let nu_group = [0.15, 0.0, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known_scaled(&w, e0, &scale, &nu_group);
    let t = Targets {
        theta_fit: false,
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
    };
    let tr = epsilon::fit_at_epsilon(&w.inp, &t, e0, Limits::default(), &mut quiet()).unwrap();
    assert!(tr.scale[c] < 1.0, "{:?}", tr.scale);
    assert!(tr.fit.nu[c] < 1e-4, "{:?}", tr.fit.nu);
    assert!(
        (tr.fit.share[c] - nu_target[c]).abs() <= 1e-4,
        "share {} target {}",
        tr.fit.share[c],
        nu_target[c]
    );
    assert!((tr.scale[c] - s0).abs() <= 1e-3, "{:?}", tr.scale);
    for k in (0..border::N_CLASSES).filter(|&k| k != c) {
        assert_eq!(tr.scale[k], 1.0);
    }
}

/// The Newton phase moves a trial within the scalings' tolerance (RFC 0362 D2): nu and s_c agree
/// with the sweep-only trial to 1e-13, and the trial is bit-identical at any thread count.
#[test]
fn newton_trial_agrees_with_the_sweep_and_threads() {
    let w = world();
    let (e0, c, s0) = (0.4, 1, 0.5);
    let mut scale = [1.0; border::N_CLASSES];
    scale[c] = s0;
    let nu_group = [0.15, 0.0, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known_scaled(&w, e0, &scale, &nu_group);
    let t = Targets {
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
        theta_fit: false,
    };
    let trial = |newton| {
        let limits = Limits {
            newton,
            ..Limits::default()
        };
        epsilon::fit_at_epsilon(&w.inp, &t, e0, limits, &mut quiet()).unwrap()
    };
    let (on, off) = (trial(true), trial(false));
    let worst = |a: &[f64], b: &[f64]| {
        a.iter()
            .zip(b)
            .fold(0.0f64, |m, (x, y)| m.max((x - y).abs()))
    };
    eprintln!(
        "nu {:e} scale {:e} ln_d0 {:e} pooled {:e}",
        worst(&on.fit.nu, &off.fit.nu),
        worst(&on.scale, &off.scale),
        worst(&on.ln_d0, &off.ln_d0),
        (on.pooled - off.pooled).abs()
    );
    assert!(worst(&on.fit.nu, &off.fit.nu) <= 1e-13);
    assert!(worst(&on.scale, &off.scale) <= 1e-13);
    assert!(worst(&on.ln_d0, &off.ln_d0) <= 1e-13);
    let bits = |t: &epsilon::Trial| -> Vec<u64> {
        [&t.fit.nu, &t.scale, &t.ln_d0, &t.classes]
            .into_iter()
            .flatten()
            .chain([&t.pooled])
            .map(|x| x.to_bits())
            .collect()
    };
    for threads in [1, 2, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let again = pool.install(|| trial(true));
        assert_eq!(bits(&again), bits(&on), "{threads} threads");
    }
}

/// A fit at a given epsilon is one trial at exactly that epsilon.
#[test]
fn fit_at_a_given_epsilon_is_one_trial() {
    let w = world();
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known(&w, 0.4, &nu_group);
    let t = Targets {
        theta_fit: false,
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
    };
    let fit =
        epsilon::fit_epsilon_at(&w.inp, &t, 0.37, Limits::default(), None, &mut quiet()).unwrap();
    assert_eq!(
        (fit.trial.epsilon, fit.evaluations, fit.at_zero),
        (0.37, 1, false)
    );
    assert!(fit.json().compact().contains("\"scale\""));
}

/// RFC 0355 D3: with `theta_fit` on, the trial's theta of good 2 is the one whose cross-border
/// share at nu 0 meets the target: targets made at theta 11 (good 2 at nu 0 and no distance cost of its own) on a world built at
/// 9.27 return 11, and with the switch off the mismatch shows up as a good 2 border friction.
#[test]
fn good_2_theta_is_fitted_jointly_with_epsilon() {
    let (truth, start) = (11.0, world());
    assert_ne!(start.inp.theta[epsilon::THETA_GOOD], truth);
    let mut w = world();
    w.inp = epsilon::at_theta(&start.inp, epsilon::THETA_GOOD, truth).unwrap();
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.5];
    let (nu_target, data_flows) = known_scaled(&w, 0.4, &[1.0, 1.0, 1.0, 0.0, 1.0], &nu_group);
    let targets = |theta_fit| Targets {
        theta_fit,
        nu_target: &nu_target,
        icio: &start.icio,
        theta_class: &start.class,
        ln_d: &start.ln_d,
        gravity: &start.gravity,
        data_flows: &data_flows,
    };
    let on = epsilon::fit_at_epsilon(
        &start.inp,
        &targets(true),
        0.4,
        Limits::default(),
        &mut quiet(),
    )
    .unwrap();
    assert!((on.theta2 - truth).abs() <= 1e-3, "theta {}", on.theta2);
    assert!(on.fit.nu[3] < 1e-4, "{:?}", on.fit.nu);
    // off, the starting theta absorbs the mismatch in a border friction the targets never had
    let off = epsilon::fit_at_epsilon(
        &start.inp,
        &targets(false),
        0.4,
        Limits::default(),
        &mut quiet(),
    )
    .unwrap();
    assert_eq!(off.theta2, start.inp.theta[epsilon::THETA_GOOD]);
    assert!(off.fit.nu[3] > 1e-2, "{:?}", off.fit.nu);
}

/// theta_2 is fitted at the other classes' settled s_c and nu, not at s_c = 1: targets made at
/// theta 11 with classes 0 and 1 clamped (s_c 0.5) return 11, and class 3 meets its share at
/// nu 0.
#[test]
fn good_2_theta_is_refitted_at_the_settled_epsilon_scales() {
    let (truth, start) = (11.0, world());
    let mut w = world();
    w.inp = epsilon::at_theta(&start.inp, epsilon::THETA_GOOD, truth).unwrap();
    let nu_group = [0.0, 0.0, 0.35, 0.0, 0.5];
    let (nu_target, data_flows) = known_scaled(&w, 0.4, &[0.5, 0.5, 1.0, 0.0, 1.0], &nu_group);
    let t = Targets {
        theta_fit: true,
        nu_target: &nu_target,
        icio: &start.icio,
        theta_class: &start.class,
        ln_d: &start.ln_d,
        gravity: &start.gravity,
        data_flows: &data_flows,
    };
    let tr = epsilon::fit_at_epsilon(&start.inp, &t, 0.4, Limits::default(), &mut quiet()).unwrap();
    assert!(tr.scale[0] < 1.0 && tr.scale[1] < 1.0, "{:?}", tr.scale);
    assert!((tr.theta2 - truth).abs() <= 1e-3, "theta {}", tr.theta2);
    assert!(tr.fit.nu[3] < 1e-4, "{:?}", tr.fit.nu);
}

/// Issues #619, #622: with the other classes' distance cost on (their buyer prices move), good 2
/// at nu 0 and epsilon scale 0 buys the share it buys in the calibrated state at those inputs.
/// Stage 1 inverts the PIGL weights at the buyer prices it spends at, so no cost in a buyer price
/// moves the level of the weights; the others' cost still moves duties, rebates and the final
/// demand balance, and the share with them, as the calibration has it.
#[test]
fn a_class_without_distance_cost_has_the_calibrated_share_under_the_others_cost() {
    const GOOD: usize = 2;
    let w = world();
    let lim = Limits::default();
    let k = w.groups.iter().position(|g| g.contains(&GOOD)).unwrap();
    let c = w.class[GOOD];
    let d0 = epsilon::class_offsets(&w.inp, &w.class, &w.ln_d);
    let mut nu = w.inp.border_nu.clone();
    for &g in &w.groups[k] {
        nu[g] = 0.0;
    }
    let share =
        |inp: &Inputs| border::data_state_shares(inp, &nu, &w.groups, &w.icio, lim).unwrap()[k];
    let base = share(&w.inp);
    let mut scale = [1.0; border::N_CLASSES];
    scale[c] = 0.0;
    let at = epsilon::at_epsilon(&w.inp, &w.class, &w.ln_d, &d0, &scale, 2.0).unwrap();
    // the other classes' cost is on: their buyer prices moved
    assert!((0..at.n_provinces()).any(|p| {
        (0..w.class.len())
            .any(|g| (at.base_price[(p, g)] / w.inp.base_price[(p, g)] - 1.0).abs() > 1e-2)
    }));
    // The others' cost moves duties, rebates and the final demand balance, so the share is no
    // longer the one at epsilon 0 (-5.3e-4 here): it is the calibrated state's at these inputs.
    assert!((share(&at) - base).abs() > 1e-4);
    let at_nu = border::at_border_nu(&at, &nu).unwrap();
    let s = steady::calibrate(&at_nu, &at_nu.u_star.clone(), &mut quiet()).unwrap();
    let mut spend = s.spend_hh.clone();
    for (a, b) in spend.data.iter_mut().zip(&s.spend_int.data) {
        *a += b;
    }
    let calibrated =
        border::cross_border_shares(&at_nu, &s.price, &spend, &w.icio, &w.groups).unwrap()[k];
    let moved = share(&at) - calibrated;
    // what is left is the buyer prices held at posted prices 1 (-2.1e-5 here)
    assert!(
        moved.abs() <= 5e-5,
        "share off the calibrated state's by {moved}"
    );
    // household spending by country and good stays at the data's final demand
    let (s0, _) = steady::data_state_spending(&w.inp, lim).unwrap();
    let (s1, _) = steady::data_state_spending(&at, lim).unwrap();
    let total = |m: &ceteris_reference::io::Mat| (0..m.rows).map(|p| m[(p, GOOD)]).sum::<f64>();
    assert!((total(&s1) / total(&s0) - 1.0).abs() <= 1e-4);
}

/// Issue #622: the data state the fits evaluate at is the calibrated state the run starts from,
/// buyer prices aside: with a distance cost and a border friction on, every group's cross-border
/// share and the pooled distance coefficient are the steady state's. Without stage 1's rebates
/// and final demand balance in the data state the shares were off by up to 7e-4 here and the
/// coefficient by 2.5e-2.
#[test]
fn the_fits_data_state_is_the_calibrated_state() {
    let w = world();
    let lim = Limits::default();
    let d0 = epsilon::class_offsets(&w.inp, &w.class, &w.ln_d);
    let at = epsilon::at_epsilon(
        &w.inp,
        &w.class,
        &w.ln_d,
        &d0,
        &[1.0; border::N_CLASSES],
        0.4,
    )
    .unwrap();
    let nu = border::nu_of_goods(&w.groups, &[0.15, 0.6, 0.35, 1.2, 0.5], &at.border_nu);
    let at_nu = border::at_border_nu(&at, &nu).unwrap();
    let fitted = border::data_state_shares(&at, &nu, &w.groups, &w.icio, lim).unwrap();
    let (spend, supply) = border::spending_at(&at, &nu, lim).unwrap();
    let pairs = border::data_state_pair_values(&at, &nu, &spend, &supply, lim).unwrap();

    let s = steady::calibrate(&at_nu, &at_nu.u_star.clone(), &mut quiet()).unwrap();
    let mut steady_spend = s.spend_hh.clone();
    for (a, b) in steady_spend.data.iter_mut().zip(&s.spend_int.data) {
        *a += b;
    }
    let calibrated =
        border::cross_border_shares(&at_nu, &s.price, &steady_spend, &w.icio, &w.groups).unwrap();
    for k in 0..w.groups.len() {
        assert!(
            (fitted[k] - calibrated[k]).abs() <= 5e-6,
            "group {k}: {} at the fit's state, {} calibrated",
            fitted[k],
            calibrated[k]
        );
    }
    let m = ceteris_reference::model::Model::new(&at_nu).unwrap();
    let steady_pairs = m
        .flows(&s.price, &steady_spend, &m.sourcing(&s.price))
        .pair_value;
    let (n, n_g, n_t) = (at.n_countries(), at.n_goods(), w.class.len());
    let pooled = |pairs: &[f64]| {
        let v: Vec<f64> = (0..n * n)
            .map(|k| pairs[k * n_g..k * n_g + n_t].iter().sum())
            .collect();
        w.gravity.coefficient(&v).unwrap().0
    };
    let (a, b) = (pooled(&pairs), pooled(&steady_pairs));
    // the residual, 1.1e-4 here, is the buyer prices held at posted prices 1
    assert!(
        (a - b).abs() <= 5e-4,
        "pooled {a} at the fit's state, {b} calibrated"
    );
}

/// The bracket's two end trials run concurrently; the fit, its progress lines and its journal
/// are bit-identical to one run on a single thread, where they run in sequence.
#[test]
fn concurrent_end_trials_match_sequential() {
    let w = world();
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known(&w, 0.4, &nu_group);
    let t = Targets {
        theta_fit: false,
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
    };
    let run = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let mut lines = vec![];
        let fit = pool
            .install(|| {
                epsilon::fit_epsilon(&w.inp, &t, Limits::default(), &mut |l| {
                    lines.push(l.to_string());
                })
            })
            .unwrap();
        (fit.json().compact(), fit.evaluations, lines)
    };
    let sequential = run(1);
    assert_eq!(run(4), sequential);
    assert_eq!(run(2), sequential);
}

/// A class short at zero friction is infeasible at every epsilon: the fit returns the typed
/// error naming the epsilon, not "too little cost" scored as a positive sign (RFC 0360 D4).
#[test]
fn a_target_above_the_zero_friction_share_is_infeasible_not_too_little_cost() {
    let w = world();
    let (e0, c, s0) = (0.4, 1, 0.5);
    let mut scale = [1.0; border::N_CLASSES];
    scale[c] = s0;
    let nu_group = [0.15, 0.0, 0.35, 0.0, 0.0];
    let (mut nu_target, data_flows) = known_scaled(&w, e0, &scale, &nu_group);
    nu_target[c] = 0.5 + 0.5 * nu_target[c];
    let t = Targets {
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
        theta_fit: false,
    };
    let err = epsilon::fit_epsilon(&w.inp, &t, Limits::default(), &mut quiet()).unwrap_err();
    let CalibrationError::Infeasible(e) = err else {
        panic!("{err}");
    };
    assert!(e.starts_with("epsilon "), "{e}");
}

/// #930: two classes made at s_c 0 with their groups at nu 0. The trial holds the other classes
/// at scale 1, so a class at s_c 0 there misses its target by 1e-4 to 1e-3 until the class fit
/// moves them; that miss is not infeasibility, and the fit at the true epsilon recovers the
/// scales the data were made at.
#[test]
fn a_class_short_at_scale_zero_mid_fit_is_judged_at_the_settled_state() {
    let w = world();
    let (e0, truth) = (0.4, [1.0, 0.0, 1.0, 0.0, 1.0]);
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known_scaled(&w, e0, &truth, &nu_group);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let fit =
        epsilon::fit_epsilon_at(&w.inp, &t, e0, Limits::default(), None, &mut quiet()).unwrap();
    for (c, (got, want)) in fit.trial.scale.iter().zip(truth).enumerate() {
        assert!(
            (got - want).abs() < 1e-3,
            "class {c}: {:?}",
            fit.trial.scale
        );
    }
}

/// #931: targets made at epsilon 0.4 with class 0 at s_c 0. Class 3's coefficient and share
/// answer s_c and nu almost alike, so its joint Newton crept along the valley to the floor and
/// stalled; the reduced solve recovers every class's scale at the true epsilon.
#[test]
fn a_near_singular_class_recovers_its_scale_at_the_true_epsilon() {
    let w = world();
    let (e0, truth) = (0.4, [0.0, 1.0, 1.0, 1.0, 1.0]);
    let (nu_target, data_flows) = known_scaled(&w, e0, &truth, &[0.15, 0.6, 0.35, 0.2, 0.5]);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let fit =
        epsilon::fit_epsilon_at(&w.inp, &t, e0, Limits::default(), None, &mut quiet()).unwrap();
    for (c, (got, want)) in fit.trial.scale.iter().zip(truth).enumerate() {
        assert!(
            (got - want).abs() < 1e-6,
            "class {c}: {:?}",
            fit.trial.scale
        );
    }
}

/// #972: targets made at epsilon 0.4 with class 0 at s_c 0 and group 1 at nu 9.9, fitted at 0.8.
/// At unit class scales group 1's share at the top of the nu bracket is still above its target;
/// it meets it once class 0's pinned group takes s_c 0. The trial judges the group at the
/// settled scales (RFC 0422), so the fit recovers every class at the truth times 0.4 / 0.8. Class
/// 4 trades among three countries, where the country effects absorb ln distance, so its
/// coefficient is not identified and it keeps the trial's s_c 1 (#1211): its truth is made 0.8 /
/// 0.4, so that is the truth times 0.4 / 0.8.
#[test]
fn a_group_at_its_nu_cap_is_judged_at_the_settled_class_scales() {
    let w = world();
    let (e0, e, truth) = (0.4, 0.8, [0.0, 1.0, 1.0, 1.0, 2.0]);
    let (nu_target, data_flows) = known_scaled(&w, e0, &truth, &[0.0, 9.9, 0.35, 0.2, 0.5]);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let fit =
        epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), None, &mut quiet()).unwrap();
    for (c, (got, want)) in fit.trial.scale.iter().zip(truth).enumerate() {
        assert!(
            (got - want * e0 / e).abs() < 1e-6,
            "class {c}: {:?}",
            fit.trial.scale
        );
    }
}

/// #931: targets made at epsilon 0.4, fitted at 1.5, where s_c times epsilon is identified.
/// Class 3's first full Newton step took its nu below 0 though its share holds nu 0.2 at the
/// root; the reduced solve recovers every class at the truth times 0.4 / 1.5. Class 4, not
/// identified on its three countries, keeps the trial's s_c 1 (#1211): its truth is made 1.5 /
/// 0.4, so that is the truth times 0.4 / 1.5.
#[test]
fn a_below_zero_step_off_the_root_is_no_verdict() {
    let w = world();
    let (e0, e, truth) = (0.4, 1.5, [1.4, 0.8, 1.0, 1.0, 3.75]);
    let (nu_target, data_flows) = known_scaled(&w, e0, &truth, &[0.15, 0.6, 0.35, 0.2, 0.5]);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let fit =
        epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), None, &mut quiet()).unwrap();
    for (c, (got, want)) in fit.trial.scale.iter().zip(truth).enumerate() {
        assert!(
            (got - want * e0 / e).abs() < 1e-6,
            "class {c}: {:?}",
            fit.trial.scale
        );
    }
}

/// d_0 is the smallest linked distance for every class (ADR 0412): a trial holds it, so every
/// crossing has `D >= 1`, and targets made there come back.
#[test]
fn d0_is_the_smallest_linked_distance_for_every_class() {
    let w = world();
    let n = w.inp.n_countries();
    let (e0, nu_group) = (0.4, [0.15, 0.6, 0.35, 0.3, 0.2]);
    let (nu_target, data_flows) = known(&w, e0, &nu_group);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let trial = epsilon::fit_at_epsilon(&w.inp, &t, e0, Limits::default(), &mut quiet()).unwrap();
    for c in 0..border::N_CLASSES {
        let min = (0..w.inp.crossing.good.len())
            .filter(|&j| {
                let g = w.inp.crossing.good[j];
                g < w.class.len() && w.class[g] == c && w.inp.crossing.k[j] > 0.0
            })
            .map(|j| {
                let a = w.inp.gateway_country[w.inp.crossing.row[j]];
                let b = w.inp.gateway_country[w.inp.crossing.col[j]];
                w.ln_d[a.min(b) * n + a.max(b)]
            })
            .filter(|l| l.is_finite())
            .fold(f64::NAN, f64::min);
        assert_eq!(trial.ln_d0[c].to_bits(), min.to_bits(), "class {c}");
    }
    for (k, nu) in nu_group.iter().enumerate() {
        assert!((trial.fit.nu[k] - nu).abs() <= 1e-4, "{:?}", trial.fit.nu);
    }
}

fn parts_at(w: &World, s: f64, start: Option<&border::Reference>) -> border::Parts {
    let d0 = epsilon::class_offsets(&w.inp, &w.class, &w.ln_d);
    let at =
        epsilon::at_epsilon(&w.inp, &w.class, &w.ln_d, &d0, &[s; border::N_CLASSES], 0.4).unwrap();
    let nu = border::nu_of_goods(&w.groups, &[0.15, 0.6, 0.35, 1.2, 0.5], &at.border_nu);
    border::data_state_parts_from(&at, &nu, &w.groups, &w.icio, Limits::default(), start).unwrap()
}

/// RFC 0361 D6: the data state's non-final scalings stop above `SINKHORN_TOL`, pass 1 at
/// `INNER_TOL_MAX`, and the returned pass's scaling ran at `SINKHORN_TOL`.
#[test]
fn data_state_scalings_tighten_to_the_last_pass() {
    let w = world();
    let d = steady::data_state_spending_from(&w.inp, Limits::default(), None).unwrap();
    assert_eq!(d.tols[0], steady::INNER_TOL_MAX);
    assert_eq!(*d.tols.last().unwrap(), steady::SINKHORN_TOL);
    assert!(
        d.tols[..d.tols.len() - 1]
            .iter()
            .any(|&t| t > steady::SINKHORN_TOL)
    );
    assert_eq!(d.tols.len(), d.sweeps.len());
}

/// RFC 0361 D5: the scalings take the reference as their start (the final scaling from its own
/// converged weights stops in far fewer sweeps than cold), an evaluation from the reference gives the cold one's
/// parts within tolerance, and its bits do not depend on what ran before it. How many sweeps a
/// reference saves at another s is a property of the pack, measured on the full pack.
#[test]
fn evaluations_start_from_the_reference() {
    let w = world();
    let cold0 = parts_at(&w, 0.0, None);
    let again0 = parts_at(&w, 0.0, Some(&cold0.reference));
    assert!(
        again0.reference.final_sweeps * 2 < cold0.reference.final_sweeps,
        "{} final sweeps from its own weights, {} cold",
        again0.reference.final_sweeps,
        cold0.reference.final_sweeps
    );
    assert!(again0.reference.data_sweeps[0] <= cold0.reference.data_sweeps[0]);
    let cold = parts_at(&w, 1.0, None);
    let warm = parts_at(&w, 1.0, Some(&cold0.reference));
    for (a, b) in warm.abroad.iter().zip(&cold.abroad) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} vs {b}");
    }
    let _unrelated = parts_at(&w, 0.5, Some(&cold0.reference));
    let again = parts_at(&w, 1.0, Some(&cold0.reference));
    assert_eq!(warm.abroad, again.abroad);
    assert_eq!(warm.total, again.total);
}

fn targets_of<'a>(
    w: &'a World,
    nu_target: &'a [f64],
    ln_d: &'a [f64],
    data_flows: &'a [f64],
) -> Targets<'a> {
    Targets {
        nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d,
        gravity: &w.gravity,
        data_flows,
        theta_fit: false,
    }
}

#[test]
fn preflight_accepts_the_fixture_and_reports_an_unlinked_pair() {
    let w = world();
    let nu_group = [0.15, 0.0, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known(&w, 0.4, &nu_group);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let report = epsilon::preflight(&w.inp, &t).unwrap();
    assert!(report.len() >= 3, "{report:?}");

    // a linked pair with no distance: its crossings carry no distance cost (`ln_factor`) and stay
    // out of d_0, as on the real pack; preflight reports the pair instead of refusing the fit
    let n = w.inp.n_countries();
    let mut ln_d = w.ln_d.clone();
    let j = (0..w.inp.crossing.good.len())
        .find(|&j| w.inp.crossing.good[j] < w.class.len() && w.inp.crossing.k[j] > 0.0)
        .unwrap();
    let (a, b) = (
        w.inp.gateway_country[w.inp.crossing.row[j]],
        w.inp.gateway_country[w.inp.crossing.col[j]],
    );
    assert_ne!(a, b);
    ln_d[a * n + b] = f64::NAN;
    let bad = targets_of(&w, &nu_target, &ln_d, &data_flows);
    let report = epsilon::preflight(&w.inp, &bad).unwrap();
    let line = report
        .iter()
        .find(|l| l.contains("no finite ln distance"))
        .unwrap_or_else(|| panic!("{report:?}"));
    assert!(line.contains(&format!("({a}, {b})")), "{line}");
    // the bracket checks still run
    assert!(report.len() >= 4, "{report:?}");
}

#[test]
fn live_progress_is_emitted_per_line_with_stamp_and_epsilon_and_keeps_the_result() {
    use std::sync::Mutex;
    let w = world();
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known(&w, 0.4, &nu_group);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let dir = std::env::temp_dir().join(format!("ceteris-live-{}", std::process::id()));
    let log = ceteris_calibrate::run_log::RunLog::new(&dir).unwrap();
    let lines = Mutex::new(vec![]);
    let live = |l: &str| lines.lock().unwrap().push(l.to_string());
    let logged =
        epsilon::fit_epsilon_logged(&w.inp, &t, Limits::default(), None, Some(0.4), &log, &live)
            .unwrap();
    let plain =
        epsilon::fit_epsilon_at(&w.inp, &t, 0.4, Limits::default(), None, &mut quiet()).unwrap();
    assert_eq!(logged.json().compact(), plain.json().compact());
    let lines = lines.into_inner().unwrap();
    assert!(!lines.is_empty());
    assert!(
        lines
            .iter()
            .all(|l| l.starts_with('[') && l.contains("s] epsilon 0.4")),
        "{lines:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The committed 3e0b732 fit (the 2000 rebuild of 2026-12-31, #1529) is what a pack calibration applies
/// (#667, #940): its theta_2 is
/// `GOOD2_THETA_FITTED`, which `TradeParams::fitted` carries while the default keeps the fixture's
/// 9.27, and its epsilon switches the distance cost on, moving the crossings of the fixture off
/// the frictionless ones.
#[test]
fn committed_fit_theta_2_is_the_fitted_one_and_epsilon_switches_the_cost_on() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fits/epsilon-3e0b732.json");
    let fit = epsilon::read_fit(&file).unwrap();
    assert_eq!(fit.theta2, Some(ceteris_trade::params::GOOD2_THETA_FITTED));
    assert_eq!(
        ceteris_trade::TradeParams::fitted().theta[epsilon::THETA_GOOD],
        ceteris_trade::params::GOOD2_THETA_FITTED
    );
    assert_eq!(
        ceteris_trade::TradeParams::default().theta[epsilon::THETA_GOOD],
        ceteris_trade::params::GOOD2_THETA
    );
    assert_eq!((fit.epsilon * 1e5).round(), 38_991.0);
    assert_eq!(fit.ln_d0.len(), border::N_CLASSES);
    let w = world();
    let at = |epsilon: f64| {
        epsilon::at_epsilon(&w.inp, &w.class, &w.ln_d, &fit.ln_d0, &fit.scale, epsilon).unwrap()
    };
    assert_eq!(at(0.0).crossing.k, w.inp.crossing.k);
    assert_ne!(at(fit.epsilon).crossing.k, w.inp.crossing.k);
}

/// The d5e2 held-out record (#700, RFC 0369): classes 0, 1, 2 and 4 outside 2 s.e., class 3
/// within; classes 3 and 4 below s_c 1, so exempt under P179. A refit that changes a verdict
/// fails here and updates `docs/research/h2-held-out-classes-2026-11-29.md`.
#[test]
fn d5e2_held_out_class_gaps_are_the_recorded_ones() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fits/epsilon-d5e2.json");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let within: Vec<bool> = v["held_out"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let (model, data, se) = (
                c["model"].as_f64().unwrap(),
                c["data"].as_f64().unwrap(),
                c["data_se"].as_f64().unwrap(),
            );
            let w = (model - data).abs() <= 2.0 * se;
            assert_eq!(c["within"].as_i64().unwrap() == 1, w, "{c}");
            w
        })
        .collect();
    assert_eq!(within, [false, false, false, true, false]);
    let fit = epsilon::read_fit(&file).unwrap();
    assert_eq!(&fit.scale[..3], &[1.0; 3]);
    assert!(fit.scale[3] < 1.0 && fit.scale[4] < 1.0, "{:?}", fit.scale);
}

/// The held-out record of the per-class fit 5dcc661 (ADR 0415, #703), which the flagship
/// rescore of run-20261202T185252Z used: classes 0 to 3 within 2 s.e. of the data's class
/// coefficients, class 0 at s_c above 1 and class 1 below it, classes 2 and 3 at 0; class 4
/// outside, held at its share root below 1 (exempt under P179). A refit that changes a verdict
/// fails here and updates `docs/research/h2-held-out-classes-2026-11-29.md`.
#[test]
fn per_class_fit_held_out_record_is_the_recorded_one() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fits/epsilon-5dcc661.json");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let within: Vec<bool> = v["held_out"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let (model, data, se) = (
                c["model"].as_f64().unwrap(),
                c["data"].as_f64().unwrap(),
                c["data_se"].as_f64().unwrap(),
            );
            let w = (model - data).abs() <= 2.0 * se;
            assert_eq!(c["within"].as_i64().unwrap() == 1, w, "{c}");
            w
        })
        .collect();
    assert_eq!(within, [true, true, true, true, false]);
    let fit = epsilon::read_fit(&file).unwrap();
    assert!(fit.scale[0] > 1.0 && fit.scale[1] < 1.0, "{:?}", fit.scale);
    assert_eq!(&fit.scale[2..4], &[0.0; 2]);
    assert!(fit.scale[4] > 0.0 && fit.scale[4] < 1.0, "{:?}", fit.scale);
}

/// ADR 0415 switch-on: targets made at known per-class s_c (class 0 above 1, class 1 below) come
/// back from the class fit with every class coefficient at the data's; with s_c held at 1 (the
/// epsilon trial alone), class 0's coefficient misses.
#[test]
fn class_fit_recovers_known_per_class_scales() {
    let w = world();
    let e0 = 0.4;
    let truth = [1.4, 0.8, 1.0, 1.0, 1.0];
    let nu_group = [0.15, 0.6, 0.35, 0.2, 0.5];
    let (nu_target, data_flows) = known_scaled(&w, e0, &truth, &nu_group);
    let t = Targets {
        theta_fit: false,
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
    };
    let off = epsilon::fit_at_epsilon(&w.inp, &t, e0, Limits::default(), &mut quiet()).unwrap();
    let fit =
        epsilon::fit_epsilon_at(&w.inp, &t, e0, Limits::default(), None, &mut quiet()).unwrap();
    for c in (0..border::N_CLASSES).filter(|&c| fit.trial.classes[c].is_finite()) {
        assert!(
            (fit.trial.scale[c] - truth[c]).abs() <= 1e-3,
            "{:?}",
            fit.trial.scale
        );
    }
    for h in &fit.held_out {
        assert!((h.model - h.data).abs() <= 1e-5, "{h:?}");
        assert!(h.within, "{h:?}");
    }
    let class0 = fit.held_out.iter().find(|h| h.class == 0).unwrap();
    assert_eq!(off.scale[0], 1.0);
    // the fixture's flows carry no sampling noise: the miss is read against the fit's 1e-5
    assert!(
        (off.classes[0] - class0.data).abs() > 0.1,
        "off {} data {}",
        off.classes[0],
        class0.data
    );
}

/// ADR 0415 held-out checks run at a fitted trial: with the data made by the model itself at the
/// fitted state, the interval profiles are the data's and every class reports a finite theta.
#[test]
fn held_out_checks_run_at_a_fitted_trial() {
    let w = world();
    let nu_group = [0.15, 0.6, 0.35, 0.0, 0.0];
    let (nu_target, data_flows) = known(&w, 0.4, &nu_group);
    let t = Targets {
        theta_fit: false,
        nu_target: &nu_target,
        icio: &w.icio,
        theta_class: &w.class,
        ln_d: &w.ln_d,
        gravity: &w.gravity,
        data_flows: &data_flows,
    };
    let fit =
        epsilon::fit_epsilon_at(&w.inp, &t, 0.4, Limits::default(), None, &mut quiet()).unwrap();
    let n = w.inp.n_countries();
    let data = epsilon::PackData {
        ln_d: w.ln_d.clone(),
        gravity: w.gravity.clone(),
        data_flows: data_flows.clone(),
        tariff: (0..n * n * 2).map(|k| 0.01 * (k % 5) as f64).collect(),
        tariff_group: (0..w.class.len()).map(|g| g % 2).collect(),
    };
    let h = epsilon::held_out_checks(&w.inp, &t, &fit.trial, &data, Limits::default()).unwrap();
    assert!(!h.theta.is_empty() && h.theta.iter().all(|c| c.theta.is_finite()));
    assert!(!h.intervals.is_empty());
    assert!(h.json().compact().contains("theta_recovery"));
}

/// The econ build writes `econ_goods` without `tariff_group` (P2 goods, format 3), as the CI
/// pack holds it; the epsilon fit's tariffs must read such a pack (#891).
#[test]
fn pack_tariffs_read_a_pack_without_tariff_group_columns() {
    let pack = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    let goods = std::fs::read(pack.join("econ_goods.arrow")).unwrap();
    assert!(
        !goods.windows(12).any(|w| w == b"tariff_group"),
        "the fixture no longer stands for an econ-build pack"
    );
    let graph =
        ceteris_geo::pack::Pack::load(&pack, &ceteris_geo::graph::TransportParams::default())
            .unwrap();
    let econ = ceteris_econ::EconInputs::from_pack_data(&graph, &pack).unwrap();
    let (tariff, group) = epsilon::pack_tariffs(&pack, &econ).unwrap();
    let p2 = ceteris_trade::goods::Goods::p2();
    let expected: Vec<usize> = p2.traded_goods().map(|g| p2.tariff_group(g)).collect();
    assert_eq!(group, expected);
    let n = econ.n_countries();
    assert_eq!(tariff.len(), n * n * 2);
    assert!(tariff.iter().any(|&t| t > 0.0));
}

/// The epsilon fit takes its legs from the inputs it fits, which `calibrate --iceberg-paths`
/// exports on least-iceberg legs (ADR 0839, #1560): what it reads from the pack beside them, the
/// country-pair distance and the tariffs (`epsilon::pack_data`), is the same on either legs.
#[test]
fn the_epsilon_fit_reads_its_legs_from_the_inputs_alone() {
    use ceteris_geo::graph::{PathChoice, TransportParams};
    let pack = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    let params = |paths| TransportParams {
        path_choice: paths,
        ..TransportParams::default()
    };
    let pack_side = |paths| {
        let graph = ceteris_geo::pack::Pack::load(&pack, &params(paths)).unwrap();
        let econ = ceteris_econ::EconInputs::from_pack_data(&graph, &pack).unwrap();
        let tariffs = epsilon::pack_tariffs(&pack, &econ).unwrap();
        format!("{:?}{tariffs:?}", econ.country_distw(&graph))
    };
    assert_eq!(
        pack_side(PathChoice::Freight),
        pack_side(PathChoice::Iceberg)
    );
    let inputs = |paths| {
        let tmp = tempfile::tempdir().unwrap();
        ceteris_calibrate::export_pack(
            &pack,
            tmp.path(),
            ceteris_calibrate::StorageMode::Off,
            paths,
        )
        .unwrap();
        format!("{:?}", io::load(tmp.path()).unwrap())
    };
    assert_ne!(inputs(PathChoice::Freight), inputs(PathChoice::Iceberg));
}

/// #973: targets made at epsilon 0.4 with class 0 at s_c 0 and group 4 at nu 9.9. Group 4's share
/// is on its floor from about nu 4 on (flat to 1e-14 of the target), so its target is met there
/// and nu is not identified. At the trial's first state (epsilon 0.8, unit scales) the border fit
/// meets the group at share = target + MET_REL target, far below the bracket's top, where the
/// scaling is marginal, rather than holding it at the top.
#[test]
fn a_target_on_its_share_floor_is_met_below_the_bracket_top() {
    let w = world();
    let (nu_target, _) = known_scaled(
        &w,
        0.4,
        &[0.0, 1.0, 1.0, 1.0, 1.0],
        &[0.0, 0.6, 0.35, 0.2, 9.9],
    );
    let d0 = epsilon::class_offsets(&w.inp, &w.class, &w.ln_d);
    let at = epsilon::at_epsilon(&w.inp, &w.class, &w.ln_d, &d0, &[1.0; 5], 0.8).unwrap();
    let (fit, held) = border::fit_border_nu_holding(
        &at,
        &w.groups,
        &nu_target,
        &w.icio,
        Limits::default(),
        None,
        &mut quiet(),
    )
    .unwrap();
    assert!(held.is_empty(), "{held:?}");
    let gap = fit.share[4] / nu_target[4] - 1.0;
    assert!(
        gap > 0.0 && gap <= epsilon::MET_REL,
        "share {} target {}",
        fit.share[4],
        nu_target[4]
    );
    assert!(fit.nu[4] < 0.5 * border::NU_MAX, "{:?}", fit.nu);
}

/// #973, the whole fit at epsilon 0.8 of the case above. Class 4 is group 4's single good: on the
/// share's floor its only international flows are one exporter's, and its distance coefficient is
/// set by pair flows of 1e-11 and below, under the scaling's noise (at nu 9.9 it moves by 2.5e-6
/// from s_c 0.5 to 4). The data here are the model's at nu 9.9, so the data's own coefficient
/// rests on those flows: the two pairs of one exporter a double resolves, where the country effects
/// absorb ln distance. The class has no target and keeps the trial's s_c 1 (#1211), and the fit
/// recovers the other classes at the truth times 0.4 / 0.8, where it used to end on class 4.
#[test]
fn a_class_unidentified_on_its_share_floor_keeps_its_scale() {
    let w = world();
    let (e0, e, truth) = (0.4, 0.8, [0.0, 1.0, 1.0, 1.0, 1.0]);
    let (nu_target, data_flows) = known_scaled(&w, e0, &truth, &[0.0, 0.6, 0.35, 0.2, 9.9]);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let mut lines = vec![];
    let fit = epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), None, &mut |l: &str| {
        lines.push(l.to_string())
    })
    .unwrap();
    assert!(
        lines.iter().any(|l| l.contains(
            "class 4's data distance coefficient is not identified, s_c stays 1: the flows a double resolves leave 2 pairs of 1 exporters and 2 importers"
        )),
        "{lines:?}"
    );
    assert_eq!(fit.trial.scale[4], 1.0);
    assert!(
        fit.held_out.iter().all(|h| h.class != 4),
        "{:?}",
        fit.held_out
    );
    for (c, want) in truth.iter().enumerate().take(4) {
        assert!(
            (fit.trial.scale[c] - want * e0 / e).abs() < 1e-5,
            "class {c}: {:?}",
            fit.trial.scale
        );
    }
}

/// A class with goods but no international flow in the data has no target either: its
/// identification comes before its coefficient, so the fit keeps its s_c and gives it no held-out
/// check instead of failing on a coefficient no observation reaches (#1224).
#[test]
fn a_class_with_no_international_flow_keeps_its_scale() {
    let w = world();
    let (e0, e, truth) = (0.4, 0.8, [0.0, 1.0, 1.0, 1.0, 1.0]);
    let (nu_target, mut data_flows) = known_scaled(&w, e0, &truth, &[0.0, 0.6, 0.35, 0.2, 9.9]);
    let (n, n_t) = (w.inp.n_countries(), w.class.len());
    for k in (0..n * n).filter(|k| k / n != k % n) {
        for g in (0..n_t).filter(|&g| w.class[g] == 4) {
            data_flows[k * n_t + g] = 0.0;
        }
    }
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let mut lines = vec![];
    let fit = epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), None, &mut |l: &str| {
        lines.push(l.to_string())
    })
    .unwrap();
    assert!(
        lines.iter().any(|l| l
            .contains("class 4's data distance coefficient is not identified, s_c stays 1: the flows a double resolves leave 0 pairs")),
        "{lines:?}"
    );
    assert_eq!(fit.trial.scale[4], 1.0);
    assert!(
        fit.held_out.iter().all(|h| h.class != 4),
        "{:?}",
        fit.held_out
    );
    for (c, want) in truth.iter().enumerate().take(4) {
        assert!(
            (fit.trial.scale[c] - want * e0 / e).abs() < 1e-5,
            "class {c}: {:?}",
            fit.trial.scale
        );
    }
}

/// RFC 0490 D1 (ADR 0736): a pack that reads another pack's fit (`--epsilon-from`) keeps the
/// file's epsilon, ln d_0 and scale; with `--refit-border` its nu is fitted to its own targets
/// instead of read from the file. The targets here are the model's at epsilon 0.4 and a known
/// nu; the file carries the same distance cost and another pack's nu. Without the refit the
/// applied nu is the file's and every group misses its target; with it the known nu comes back.
#[test]
fn a_fit_file_keeps_its_nu_unless_the_border_is_refitted() {
    let w = world();
    let (e0, own) = (0.4, [0.15, 0.6, 0.35, 0.2, 0.25]);
    let (target, _) = known(&w, e0, &own);
    let file = epsilon::FitFile {
        epsilon: e0,
        ln_d0: epsilon::class_offsets(&w.inp, &w.class, &w.ln_d),
        scale: vec![1.0; border::N_CLASSES],
        nu: vec![0.5, 0.1, 0.9, 0.6, 0.05],
        theta2: None,
    };
    let at = epsilon::at_epsilon(&w.inp, &w.class, &w.ln_d, &file.ln_d0, &file.scale, e0).unwrap();
    let shares = |nu: &[f64]| {
        let nu = border::nu_of_goods(&w.groups, nu, &at.border_nu);
        border::data_state_shares(&at, &nu, &w.groups, &w.icio, Limits::default()).unwrap()
    };
    let miss = |nu: &[f64]| -> Vec<f64> {
        shares(nu)
            .iter()
            .zip(&target)
            .map(|(s, t)| (s / t - 1.0).abs())
            .collect()
    };

    let kept = file
        .border_nu(&at, &w.groups, None, Limits::default(), &mut quiet())
        .unwrap();
    assert_eq!(kept, file.nu);
    assert!(miss(&kept).iter().all(|&m| m > 0.02), "{:?}", miss(&kept));

    let refit = Some((&target[..], &w.icio[..]));
    let fitted = file
        .border_nu(&at, &w.groups, refit, Limits::default(), &mut quiet())
        .unwrap();
    for k in 0..w.groups.len() {
        assert!(
            (fitted[k] - own[k]).abs() < 1e-6 && (fitted[k] - file.nu[k]).abs() > 0.04,
            "group {k}: fitted {fitted:?}, known {own:?}, file {:?}",
            file.nu
        );
    }
    assert!(
        miss(&fitted).iter().all(|&m| m < 1e-7),
        "{:?}",
        miss(&fitted)
    );
}

/// #1256: targets made at epsilon 0.4 and unit scales with group 3 at nu 9.9, fitted at 0.4.
/// Group 3's share is on its floor from about nu 4 on (within 1e-8 of the target), so the border
/// fit meets it at share = target + MET_REL target, at nu 3.16 (#1212). Class 3's joint root
/// solves the unshifted share and settles at s_c 1 and nu 9.9, where its coefficient is the
/// data's -67.08; no scale moves, and the trial's coefficient, read at the border fit's nu, is
/// -41.18. The settled pass used to return that trial; it is now the typed mismatch naming the
/// class, both nu and the gap.
#[test]
fn a_class_fitted_at_another_nu_than_the_border_fits_is_a_mismatch() {
    let w = world();
    let e = 0.4;
    let (nu_target, data_flows) = known(&w, e, &[0.15, 0.6, 0.35, 9.9, 0.5]);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let mut lines = vec![];
    let err = epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), None, &mut |l: &str| {
        lines.push(l.to_string())
    })
    .unwrap_err();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("group 3") && l.contains("meets its target at the share's floor")),
        "{lines:?}"
    );
    let CalibrationError::ClassMismatch(m) = &err else {
        panic!("{err}");
    };
    let steady::ClassMismatch {
        class,
        scale,
        model,
        data,
        band,
        groups,
        border_nu,
        root_nu,
        ..
    } = (**m).clone();
    assert_eq!((class, groups), (3, vec![3]));
    assert!((scale - 1.0).abs() < 1e-6, "{scale}");
    assert!(border_nu[0] > 2.0 && border_nu[0] < 4.5, "{border_nu:?}");
    assert!((root_nu[0] - 9.9).abs() < 1e-3, "{root_nu:?}");
    assert!(model - data > 20.0, "model {model} data {data}");
    // the coefficient at the border fit's nu does not cross the data's anywhere the solvers
    // resolve s_c
    assert!(band.0 > 20.0 && band.1 > band.0, "{band:?}");
    let said = err.to_string();
    assert!(
        said.contains("class 3's returned distance coefficient") && said.contains("fitted at nu"),
        "{said}"
    );
}

/// #1426: the settled class fit returns one state: its border fit's nu and its coefficients are
/// the ones at the scales it returns, so fitting the border and reading the coefficients again at
/// the returned scales gives them bit for bit. It used to return the scales its last pass left
/// with the border fit and coefficients of the scales that pass began with.
#[test]
fn a_settled_class_fit_is_read_at_the_scales_it_returns() {
    let w = world();
    let e = 0.4;
    let (nu_target, data_flows) = known_scaled(
        &w,
        e,
        &[1.2, 0.8, 1.0, 1.1, 0.9],
        &[0.15, 0.6, 0.35, 0.4, 0.5],
    );
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let tr = epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), None, &mut quiet())
        .unwrap()
        .trial;
    let at = epsilon::at_epsilon(&w.inp, t.theta_class, t.ln_d, &tr.ln_d0, &tr.scale, e).unwrap();
    let groups = border::friction_groups(t.theta_class);
    let (fit, _) = border::fit_border_nu_holding(
        &at,
        &groups,
        t.nu_target,
        t.icio,
        Limits::default(),
        Some(&epsilon::own_nu(&at, &groups)),
        &mut quiet(),
    )
    .unwrap();
    let nu = fit.nu_of_goods(&at.border_nu);
    let (pooled, classes) =
        epsilon::model_coefficients(&at, &t, &nu, Limits::default(), None).unwrap();
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(
        bits(&fit.nu),
        bits(&tr.fit.nu),
        "{:?} {:?}",
        fit.nu,
        tr.fit.nu
    );
    assert_eq!(
        bits(&classes),
        bits(&tr.classes),
        "{classes:?} {:?}",
        tr.classes
    );
    assert_eq!(pooled.to_bits(), tr.pooled.to_bits());
}

/// Class 0's share target is the model's at s_c 1.2 and nu 0, below a data coefficient made at
/// s_c 3: the share sets its s_c, and the fit neither looks for the coefficient's own root nor
/// goes near the top of the bracket, where trade hardly balances (RFC 0688).
#[test]
fn a_class_capped_by_its_share_is_not_searched_past_the_cap() {
    let w = world();
    let e = 0.4;
    let nu = [0.0, 0.6, 0.35, 0.2, 0.5];
    let (nu_target, _) = known_scaled(&w, e, &[1.2, 0.8, 1.0, 1.0, 1.0], &nu);
    let (_, data_flows) = known_scaled(&w, e, &[3.0, 0.8, 1.0, 1.0, 1.0], &nu);
    let t = targets_of(&w, &nu_target, &w.ln_d, &data_flows);
    let mut lines = vec![];
    let fit = epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), None, &mut |l: &str| {
        lines.push(l.to_string())
    })
    .unwrap()
    .trial;
    assert!((fit.scale[0] - 1.2).abs() < 1e-5, "{:?}", fit.scale);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("class 0 s_c") && l.contains("capped by the ICIO share")),
        "{lines:?}"
    );
    let probed: Vec<f64> = lines
        .iter()
        .filter_map(|l| {
            let at = l
                .split_once("class 0 at nu 0, s_c ")
                .or_else(|| l.split_once("class 0 at s_c "))?
                .1;
            at.split([':', ' ']).next()?.parse().ok()
        })
        .collect();
    assert!(
        probed.len() > 3 && probed.iter().all(|&s| s < 2.0),
        "{probed:?}"
    );
}

/// A class fit stopped part way and started again with its cache replays the steps it had
/// finished, computes the rest and ends on the same bits as one that never stopped (RFC 0688).
#[test]
fn a_stopped_class_fit_goes_on_where_it_was() {
    let w = world();
    let e = 0.4;
    let (nu_target, data_flows) = known_scaled(
        &w,
        e,
        &[1.2, 0.8, 1.0, 0.0, 0.9],
        &[0.15, 0.6, 0.35, 0.0, 0.5],
    );
    let t = Targets {
        theta_fit: true,
        ..targets_of(&w, &nu_target, &w.ln_d, &data_flows)
    };
    let run = |cache: Option<&std::path::Path>| {
        let mut lines = vec![];
        let fit = epsilon::fit_epsilon_at(&w.inp, &t, e, Limits::default(), cache, &mut |l| {
            lines.push(l.to_string())
        })
        .unwrap();
        let probes = lines
            .iter()
            .filter(|l| l.contains(": residuals [") || l.contains(" at nu 0, s_c "))
            .count();
        (fit.json().compact(), probes)
    };
    let dir = tempfile::tempdir().unwrap();
    let (plain, all) = run(None);
    assert_eq!(run(Some(dir.path())), (plain.clone(), all));
    let file = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|f| f.unwrap().path())
        .find(|f| f.extension().is_some_and(|x| x == "steps"))
        .expect("the class fit's steps");
    // killed in the middle of writing a line
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, &text[..text.len() / 2]).unwrap();
    let (again, some) = run(Some(dir.path()));
    assert_eq!(again, plain);
    assert!(0 < some && some < all, "{some} probes of {all}");
    assert_eq!(run(Some(dir.path())), (plain, 0));
}
