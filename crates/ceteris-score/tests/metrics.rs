//! Metric values against closed forms (spec 15.4; RFC 0314 D3). Pass numbers fixed before the
//! first run.

use ceteris_score::metrics::{
    VARIOGRAM_ORDER, central_interval, coverage, crps, energy_score, interval_score, pit, quantile,
    variogram_score,
};
use ceteris_score::t0::{log_rmse, ratio_check, spearman};

/// Midpoints of `m` equal cells of [0, 1]: a fine stand-in for U(0, 1).
fn uniform(m: usize) -> Vec<f64> {
    (0..m).map(|i| (i as f64 + 0.5) / m as f64).collect()
}

#[test]
fn crps_of_a_uniform_ensemble_matches_the_closed_form() {
    // CRPS(U(0, 1), y) = (y^2 + (1 - y)^2) / 2 - 1/6 on [0, 1]. A grid is not a random draw, so
    // the fair spread term sits 1 / (6m) = 8.3e-5 above 1/6 here.
    let members = uniform(2000);
    for y in [0.0, 0.25, 0.5, 0.9, 1.0] {
        let exact = (y * y + (1.0 - y) * (1.0 - y)) / 2.0 - 1.0 / 6.0;
        assert!((crps(&members, y) - exact).abs() < 1e-4, "y {y}");
    }
    // Outside the support it grows one for one with the distance.
    let at_two = crps(&members, 2.0);
    assert!((at_two - (1.5 - 1.0 / 6.0)).abs() < 1e-4);
}

#[test]
fn fair_crps_of_two_members_takes_half_their_distance_off() {
    // mean |x - y| = 1/2 at y = 1/2; the spread term is |0 - 1| / 2 = 1/2.
    assert_eq!(crps(&[0.0, 1.0], 0.5), 0.0);
    assert_eq!(crps(&[1.0, 0.0], 0.5), crps(&[0.0, 1.0], 0.5));
}

#[test]
fn quantiles_interpolate_between_order_statistics() {
    let x = [3.0, 1.0, 2.0, 4.0];
    assert_eq!(quantile(&x, 0.0), 1.0);
    assert_eq!(quantile(&x, 1.0), 4.0);
    assert_eq!(quantile(&x, 0.5), 2.5);
    let (lo, hi) = central_interval(&uniform(1001), 0.9);
    assert!((lo - 0.05).abs() < 1e-3 && (hi - 0.95).abs() < 1e-3);
}

#[test]
fn interval_score_is_the_width_plus_the_scaled_miss() {
    assert_eq!(interval_score(0.0, 1.0, 0.5, 0.9), 1.0);
    // alpha = 0.1: penalty 20 per unit outside.
    assert!((interval_score(0.0, 1.0, 1.5, 0.9) - 11.0).abs() < 1e-12);
    assert!((interval_score(0.0, 1.0, -0.25, 0.9) - 6.0).abs() < 1e-12);
}

#[test]
fn a_calibrated_90_band_covers_about_90_percent() {
    let members = uniform(1001);
    let band = central_interval(&members, 0.9);
    let observed = uniform(200);
    let bands = vec![band; observed.len()];
    let share = coverage(&bands, &observed);
    assert!((share - 0.9).abs() <= 0.01, "{share}");
}

#[test]
fn pit_is_the_mid_rank_of_the_realised_value() {
    let x = [1.0, 2.0, 3.0, 4.0];
    assert_eq!(pit(&x, 0.0), 0.0);
    assert_eq!(pit(&x, 2.5), 0.5);
    assert_eq!(pit(&x, 2.0), 0.375);
    assert_eq!(pit(&x, 9.0), 1.0);
}

#[test]
fn the_ratio_check_passes_at_70_percent_in_band() {
    let data = [1.0; 10];
    let mut model = [1.2; 10];
    model[7..].copy_from_slice(&[2.0, 0.5, 3.0]);
    let check = ratio_check(&model, &data);
    assert_eq!((check.n, check.within), (10, 7));
    assert!(check.pass());
    assert_eq!(check.median, 1.2);
    model[6] = 1.6;
    assert!(!ratio_check(&model, &data).pass());
}

#[test]
fn spearman_reads_ranks_not_levels() {
    let data = [1.0, 2.0, 3.0, 4.0, 5.0];
    assert!((spearman(&[10.0, 20.0, 300.0, 4000.0, 5e4], &data) - 1.0).abs() < 1e-12);
    assert!((spearman(&[5.0, 4.0, 3.0, 2.0, 1.0], &data) + 1.0).abs() < 1e-12);
    // Ties take their mean rank: ranks (1.5, 1.5, 3, 4, 5) against (1..5).
    let tied = spearman(&[1.0, 1.0, 3.0, 4.0, 5.0], &data);
    assert!((tied - 0.974_679_434_480_896_4).abs() < 1e-12, "{tied}");
}

#[test]
fn log_rmse_is_symmetric_in_a_ratio() {
    let e = log_rmse(&[2.0, 0.5], &[1.0, 1.0]);
    assert!((e - std::f64::consts::LN_2).abs() < 1e-12);
}

/// A deterministic stand-in for draws of two independent standard normals: `r` radii at the
/// midpoints of the Rayleigh distribution's cells, each at `a` evenly spaced angles.
fn polar_normal(r: usize, a: usize, turn: f64) -> Vec<Vec<f64>> {
    let mut out = Vec::with_capacity(r * a);
    for i in 0..r {
        let u = (i as f64 + 0.5) / r as f64;
        let radius = (-2.0 * libm::log(1.0 - u)).sqrt();
        for k in 0..a {
            let t = std::f64::consts::TAU * (k as f64 + turn) / a as f64;
            out.push(vec![radius * libm::cos(t), radius * libm::sin(t)]);
        }
    }
    out
}

#[test]
fn energy_score_of_a_bivariate_normal_ensemble_matches_the_closed_form() {
    // For X ~ N(0, I_2): E||X|| = sqrt(pi / 2) (Rayleigh mean) and X - X' ~ N(0, 2 I_2), so
    // E||X - X'|| = sqrt(pi). ES(N(0, I_2), 0) = sqrt(pi / 2) - sqrt(pi) / 2 = 0.3671.
    let members = polar_normal(60, 40, 0.5);
    let pi = std::f64::consts::PI;
    let exact = (pi / 2.0).sqrt() - pi.sqrt() / 2.0;
    let es = energy_score(&members, &[0.0, 0.0]);
    assert!(
        (es - exact).abs() < 5e-3,
        "energy score {es} against {exact}"
    );
}

#[test]
fn energy_score_of_one_variable_is_the_crps() {
    let x = [0.3, -1.2, 2.5, 0.0, 0.7, 1.1];
    let members: Vec<Vec<f64>> = x.iter().map(|&v| vec![v]).collect();
    for y in [-2.0, 0.0, 0.4, 3.0] {
        let (es, c) = (energy_score(&members, &[y]), crps(&x, y));
        assert!(
            (es - c).abs() <= 1e-12 * c.abs().max(1.0),
            "y {y}: {es} against {c}"
        );
    }
}

#[test]
fn joint_scores_do_not_depend_on_member_order() {
    let members = polar_normal(5, 7, 0.25);
    let mut reversed = members.clone();
    reversed.reverse();
    reversed.rotate_left(3);
    let y = [0.4, -1.3];
    assert_eq!(
        energy_score(&members, &y).to_bits(),
        energy_score(&reversed, &y).to_bits()
    );
    let unit = |_: usize, _: usize| 1.0;
    assert_eq!(
        variogram_score(&members, &y, VARIOGRAM_ORDER, unit).to_bits(),
        variogram_score(&reversed, &y, VARIOGRAM_ORDER, unit).to_bits()
    );
}

#[test]
fn variogram_score_of_three_members_by_hand() {
    // Members (0, 0), (0, 1) and (0, 4): u = |x_1 - x_2|^0.5 = 0, 1, 2, so sum u = 3,
    // sum u^2 = 5 and sum_{k != l} u_k u_l / (3 * 2) = (9 - 5) / 6 = 2/3. At y = (1, 1), a = 0,
    // so each ordered pair adds 2/3, a third less than the plug-in's mean(u)^2 = 1.
    let members = vec![vec![0.0, 0.0], vec![0.0, 1.0], vec![0.0, 4.0]];
    let vs = variogram_score(&members, &[1.0, 1.0], VARIOGRAM_ORDER, |_, _| 1.0);
    assert!((vs - 4.0 / 3.0).abs() < 1e-15, "{vs}");
    // Weights scale each pair's term.
    let w = variogram_score(&members, &[1.0, 1.0], VARIOGRAM_ORDER, |i, _| [2.0, 3.0][i]);
    assert!((w - 10.0 / 3.0).abs() < 1e-14, "{w}");
    // It cannot see a bias shared by every variable.
    let shifted = variogram_score(&members, &[11.0, 11.0], VARIOGRAM_ORDER, |_, _| 1.0);
    assert_eq!(shifted.to_bits(), vs.to_bits());
    // At y = (0, 1), a = 1: each pair adds 1 - 2 + 2/3 = -1/3. A fair score can be negative.
    let near = variogram_score(&members, &[0.0, 1.0], VARIOGRAM_ORDER, |_, _| 1.0);
    assert!((near + 2.0 / 3.0).abs() < 1e-15, "{near}");
}

#[test]
fn variogram_score_does_not_depend_on_the_member_count() {
    // A U-statistic is the mean of itself over every subset of its members, so the score of all
    // six members equals the mean score of every 2-member and every 3-member ensemble drawn from
    // them; the plug-in estimator's mean falls as members are added.
    let members = vec![
        vec![0.3, -1.2, 2.0],
        vec![1.7, 0.4, -0.6],
        vec![-0.9, 2.2, 0.1],
        vec![0.0, 0.8, 1.5],
        vec![2.4, -0.3, -1.1],
        vec![-1.5, 1.0, 0.9],
    ];
    let y = [0.5, 0.2, -0.4];
    let unit = |_: usize, _: usize| 1.0;
    let all = variogram_score(&members, &y, VARIOGRAM_ORDER, unit);
    let n = members.len();
    let (mut pairs, mut count) = (0.0, 0);
    for k in 0..n {
        for l in k + 1..n {
            let sub = vec![members[k].clone(), members[l].clone()];
            pairs += variogram_score(&sub, &y, VARIOGRAM_ORDER, unit);
            count += 1;
        }
    }
    assert!(
        (pairs / count as f64 - all).abs() < 1e-12,
        "{} {all}",
        pairs / count as f64
    );
    let (mut triples, mut count) = (0.0, 0);
    for k in 0..n {
        for l in k + 1..n {
            for q in l + 1..n {
                let sub = vec![members[k].clone(), members[l].clone(), members[q].clone()];
                triples += variogram_score(&sub, &y, VARIOGRAM_ORDER, unit);
                count += 1;
            }
        }
    }
    assert!(
        (triples / count as f64 - all).abs() < 1e-12,
        "{} {all}",
        triples / count as f64
    );
}

/// Pairs with correlation `rho` from the deterministic normal grid.
fn correlated(rho: f64, turn: f64) -> Vec<Vec<f64>> {
    polar_normal(24, 24, turn)
        .into_iter()
        .map(|z| vec![z[0], rho * z[0] + (1.0 - rho * rho).sqrt() * z[1]])
        .collect()
}

#[test]
fn variogram_score_prefers_the_true_dependence_where_the_energy_score_barely_moves() {
    // Outcomes correlated at 0.8. Forecast A has the right margins and correlation, forecast B
    // the right margins and none. Averaged over the outcomes the variogram score separates them
    // by far more of its own size than the energy score does (Pic et al. 2025).
    let outcomes = correlated(0.8, 0.37);
    let (a, b) = (correlated(0.8, 0.5), correlated(0.0, 0.5));
    let mean = |score: &dyn Fn(&[f64]) -> f64| {
        outcomes.iter().map(|y| score(y)).sum::<f64>() / outcomes.len() as f64
    };
    let unit = |_: usize, _: usize| 1.0;
    let (vs_a, vs_b) = (
        mean(&|y| variogram_score(&a, y, VARIOGRAM_ORDER, unit)),
        mean(&|y| variogram_score(&b, y, VARIOGRAM_ORDER, unit)),
    );
    let (es_a, es_b) = (
        mean(&|y| energy_score(&a, y)),
        mean(&|y| energy_score(&b, y)),
    );
    assert!(
        vs_a < vs_b && es_a < es_b,
        "vs {vs_a} {vs_b}, es {es_a} {es_b}"
    );
    let (vs_gain, es_gain) = ((vs_b - vs_a) / vs_a, (es_b - es_a) / es_a);
    assert!(
        vs_gain > 4.0 * es_gain,
        "variogram gain {vs_gain}, energy gain {es_gain}"
    );
}
