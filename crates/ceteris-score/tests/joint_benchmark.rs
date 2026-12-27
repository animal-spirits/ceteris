//! The VAR benchmark's joint forecast scored by the energy and variogram scores against closed
//! forms and hand values (spec 15.4; RFC 0522; ADR 0819). Hand values from mpmath at 50 digits;
//! pass numbers fixed before the first run.

use ceteris_score::benchmark::{JointNormal, abs_moment};
use ceteris_score::metrics::VARIOGRAM_ORDER;
use ceteris_score::predictive::Normal;

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

fn standard(d: usize) -> JointNormal {
    JointNormal {
        mean: vec![0.0; d],
        cov: (0..d)
            .map(|i| (0..d).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
            .collect(),
    }
}

/// A joint forecast of three variables with correlations of both signs.
fn three() -> JointNormal {
    JointNormal {
        mean: vec![2.1, 1.8, 6.5],
        cov: vec![
            vec![1.2, 0.3, -0.4],
            vec![0.3, 0.9, -0.2],
            vec![-0.4, -0.2, 0.6],
        ],
    }
}

#[test]
fn absolute_moments_match_hand_values_on_both_branches() {
    // (mean, sd, E|D|^0.5, E|D|^1.5); 37 and 38 sit either side of the switch to the expansion.
    let cases = [
        (0.0, 1.0, 0.822_178_958_662_458_6, 0.860_039_987_324_519_5),
        (1.3, 0.7, 1.101_321_955_599_857, 1.661_302_388_387_551),
        (10.0, 1.0, 3.158_286_735_881_518_7, 31.741_587_709_726_317),
        (-37.0, 1.0, 6.082_206_747_239_548, 225.123_871_693_899_88),
        (38.0, 1.0, 6.163_880_032_792_884, 234.308_573_052_765_8),
        (1e3, 1.0, 31.622_772_648_833_01, 31_622.788_460_227_242),
        (2.5, 1e-3, 1.581_138_798_461_408_3, 3.952_847_312_381_306),
        (0.0, 2.5, 1.299_979_076_819_397, 3.399_606_548_459_78),
    ];
    for (mean, sd, half, three_halves) in cases {
        for (p, want) in [(0.5, half), (1.5, three_halves)] {
            let got = abs_moment(mean, sd, p);
            assert!(
                rel(got, want) < 1e-12,
                "E|N({mean}, {sd}^2)|^{p}: {got} against {want}"
            );
        }
    }
    assert_eq!(abs_moment(-4.0, 0.0, 0.5), 2.0);
}

#[test]
fn variogram_score_matches_the_hand_value() {
    let vs = three().variogram_score(&[0.5, 3.2, 7.4], VARIOGRAM_ORDER, |_, _| 1.0);
    let want = 1.701_926_722_997_196_2;
    assert!(rel(vs, want) < 1e-12, "{vs} against {want}");
    // weights scale each ordered pair's term; a shift shared by every variable changes nothing
    let doubled = three().variogram_score(&[0.5, 3.2, 7.4], VARIOGRAM_ORDER, |_, _| 2.0);
    assert!(rel(doubled, 2.0 * want) < 1e-12);
    let mut shifted = three();
    shifted.mean.iter_mut().for_each(|m| *m += 5.0);
    let moved = shifted.variogram_score(&[5.5, 8.2, 12.4], VARIOGRAM_ORDER, |_, _| 1.0);
    assert!(rel(moved, want) < 1e-12);
}

#[test]
fn energy_score_of_one_variable_is_the_crps() {
    let f = JointNormal {
        mean: vec![0.5],
        cov: vec![vec![4.0]],
    };
    for y in [-3.0, 0.5, 1.7, 6.0] {
        let (es, crps) = (f.energy_score(&[y]).unwrap(), Normal::new(0.5, 2.0).crps(y));
        assert!((es - crps).abs() < 0.02, "y {y}: {es} against {crps}");
    }
}

#[test]
fn energy_score_matches_closed_forms_and_a_long_simulation() {
    // N(0, I_3) at 0: E||X|| = 2 sqrt(2 / pi), E||X - X'|| = sqrt(2) E||X||.
    let exact = (1.0 - std::f64::consts::FRAC_1_SQRT_2) * 2.0 * (2.0 / std::f64::consts::PI).sqrt();
    let es = standard(3).energy_score(&[0.0; 3]).unwrap();
    assert!((es - exact).abs() < 5e-3, "{es} against {exact}");
    // 4e7 independent pairs of draws (numpy), standard error about 1e-4.
    let es = three().energy_score(&[0.5, 3.2, 7.4]).unwrap();
    assert!(rel(es, 1.643_041_556) < 0.01, "{es}");
}

#[test]
fn energy_score_is_the_same_on_every_call_and_refuses_a_singular_covariance() {
    let y = [0.5, 3.2, 7.4];
    assert_eq!(
        three().energy_score(&y).unwrap().to_bits(),
        three().energy_score(&y).unwrap().to_bits()
    );
    let singular = JointNormal {
        mean: vec![0.0, 0.0],
        cov: vec![vec![1.0, 1.0], vec![1.0, 1.0]],
    };
    assert!(singular.energy_score(&[0.0, 0.0]).is_err());
}
