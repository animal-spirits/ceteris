//! Metric values against closed forms (spec 15.4; RFC 0314 D3). Pass numbers fixed before the
//! first run.

use ceteris_score::metrics::{central_interval, coverage, crps, interval_score, pit, quantile};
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
