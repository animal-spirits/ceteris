use super::passes::solve_lu;
use super::*;

/// The export the reference model reads is the one the simulator writes (the reference
/// crate does not depend on econ, so the two constants are checked here).
#[test]
fn export_format_matches_the_reference_reader() {
    assert_eq!(
        ceteris_econ_io::export::EXPORT_FORMAT,
        ceteris_reference::io::EXPORT_FORMAT
    );
}

#[test]
fn sci_matches_python_format() {
    for (x, want) in [
        (1.0, "1.000e+00"),
        (0.38041, "3.804e-01"),
        (9.5917e-14, "9.592e-14"),
        (1234.5, "1.234e+03"),
        (1e100, "1.000e+100"),
        (0.0, "0.000e+00"),
        (f64::NAN, "nan"),
        (f64::INFINITY, "inf"),
    ] {
        assert_eq!(sci(x), want, "{x}");
    }
}

/// The mixing state holds rebates and PIGL scales relative to their block's unit, the other
/// blocks as they are, and unpacks back to the same values.
#[test]
fn state_packs_rebates_and_scales_relative_to_their_unit() {
    let state = State {
        n_p: 2,
        n_c: 2,
        traded: vec![true, false],
        sigma: vec![0.1, 0.2],
        rebate_unit: 4e9,
        scale_unit: 2.5,
        level: Mat::from_fn(2, 2, |p, g| if g == 0 { 1.0 } else { 1.0 + 0.3 * p as f64 }),
        split: true,
    };
    // the local good keeps its price level (ADR 0098), which the state does not carry
    let q = Mat::from_fn(2, 2, |p, g| {
        if g == 0 {
            1.5 + p as f64
        } else {
            1.0 + 0.3 * p as f64
        }
    });
    let rebate = vec![1e9, 4e9];
    let w = Weights {
        scale: vec![2.5, 0.5],
        omega: Mat::from_fn(2, N_CATEGORIES, |c, j| 0.1 * (c + j) as f64),
        within: Mat::from_fn(2, 2, |c, g| 0.3 + 0.1 * (c + g) as f64),
        sigma: state.sigma.clone(),
        gov: Mat::from_fn(2, 2, |c, g| 0.01 * (1 + c + g) as f64),
        inv: Mat::from_fn(2, 2, |c, g| 0.02 * (1 + c + g) as f64),
    };
    let z = state.pack(&q, &rebate, &w);
    assert_eq!(&z[..2], &[libm::log(1.5f64), libm::log(2.5f64)]);
    assert_eq!(&z[2..4], &[0.25, 1.0]);
    assert_eq!(&z[4..6], &[1.0, 0.2]);
    let (q2, rebate2, w2) = state.unpack(&z);
    let close = |a: &[f64], b: &[f64]| {
        a.iter()
            .zip(b)
            .all(|(x, y)| (x - y).abs() <= 1e-15 * y.abs())
    };
    assert!(close(&q2.data, &q.data) && close(&rebate2, &rebate));
    assert!(close(&w2.scale, &w.scale));
    assert_eq!(
        (w2.omega.data, w2.within.data, w2.gov, w2.inv),
        (w.omega.data, w.within.data, w.gov, w.inv)
    );
    assert_eq!(block_unit(&[0.0, 0.0]), 1.0);
    assert_eq!(block_unit(&[-3.0, 2.0]), 3.0);
}

#[test]
fn solve_lu_pivots() {
    let mut a = vec![0.0, 2.0, 1.0, 1.0, 1.0, 0.0, 3.0, 0.0, 1.0];
    let mut b = vec![3.0, 2.0, 4.0];
    solve_lu(&mut a, 3, &mut b).unwrap();
    for (got, want) in b.iter().zip([1.0, 1.0, 1.0]) {
        assert!((got - want).abs() < 1e-15, "{b:?}");
    }
    let mut singular = vec![1.0, 2.0, 2.0, 4.0];
    assert!(solve_lu(&mut singular, 2, &mut [1.0, 1.0]).is_none());
}
