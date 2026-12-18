//! The Diebold-Mariano and Giacomini-White tests (spec 15.4; RFC 0521; ADRs 0817, 0818) and the
//! panel tests of the scorecard (RFC 0526) against hand values and their size under the null.
//! Hand values from an independent numpy and scipy computation of the same formulas; pass numbers
//! fixed before the first run.

use ceteris_score::compare::{cross_section, diebold_mariano, giacomini_white, time_block};

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

const MODEL: [f64; 10] = [1.2, 0.7, 1.9, 1.1, 0.4, 1.6, 0.9, 1.3, 2.1, 0.8];
const BENCH: [f64; 10] = [1.0, 1.1, 1.4, 1.5, 0.9, 1.2, 1.4, 1.0, 1.7, 1.3];
const TRENDING: [f64; 12] = [1.3, 1.5, 1.4, 1.1, 0.8, 0.9, 1.2, 1.6, 1.4, 1.3, 1.1, 0.7];

#[test]
fn diebold_mariano_matches_hand_values() {
    let r = diebold_mariano(&MODEL, &BENCH, 1).unwrap();
    assert!(close(r.mean, -0.05, 1e-12), "{r:?}");
    assert!(
        close(r.statistic, -0.359_081_923_911_840_85, 1e-12),
        "{r:?}"
    );
    assert_eq!(r.df, 9.0);
    assert!(close(r.p_value, 0.727_813_844_163_781_4, 1e-10), "{r:?}");

    let ones = [1.0; 12];
    for (h, s, p) in [
        (1, 2.362_011_590_487_099, 0.037_679_793_580_738_06),
        (2, 1.582_294_906_886_95, 0.141_888_539_504_674_2),
        (3, 1.663_061_046_988_072, 0.124_499_284_732_852_47),
    ] {
        let r = diebold_mariano(&TRENDING, &ones, h).unwrap();
        assert!(
            close(r.mean, 0.191_666_666_666_666_65, 1e-12),
            "h {h}: {r:?}"
        );
        assert!(close(r.statistic, s, 1e-12), "h {h}: {r:?}");
        assert!(close(r.p_value, p, 1e-10), "h {h}: {r:?}");
    }
    let swapped = diebold_mariano(&ones, &TRENDING, 2).unwrap();
    assert!(close(swapped.statistic, -1.582_294_906_886_95, 1e-12));
}

#[test]
fn diebold_mariano_refuses_a_variance_that_is_not_positive() {
    // The truncated sum at h = 2 is -0.01 for these losses.
    let err = diebold_mariano(&MODEL, &BENCH, 2).unwrap_err();
    assert!(err.contains("not positive"), "{err}");
    assert!(diebold_mariano(&[1.0; 5], &[0.5; 5], 1).is_err());
    assert!(diebold_mariano(&MODEL, &BENCH, 0).is_err());
    assert!(diebold_mariano(&MODEL, &BENCH, 10).is_err());
    assert!(diebold_mariano(&MODEL[..9], &BENCH, 1).is_err());
    assert!(diebold_mariano(&[1.0, f64::NAN, 2.0], &[0.0; 3], 1).is_err());
}

#[test]
fn giacomini_white_matches_hand_values() {
    for (tau, n, w, p) in [
        (1, 9, 3.123_113_049_312_312, 0.209_809_243_648_350_35),
        (2, 8, 0.135_428_483_369_207_82, 0.934_527_484_424_752_2),
        (3, 7, 2.185_084_751_751_123_4, 0.335_362_790_680_994_17),
    ] {
        let r = giacomini_white(&MODEL, &BENCH, tau).unwrap();
        assert_eq!(r.n, n);
        assert!(close(r.statistic, w, 1e-11), "tau {tau}: {r:?}");
        assert!(close(r.p_value, p, 1e-12), "tau {tau}: {r:?}");
    }
}

#[test]
fn giacomini_white_refuses_a_singular_moment_variance() {
    // A constant differential makes the two moments collinear.
    let err = giacomini_white(&[1.0; 8], &[0.5; 8], 1).unwrap_err();
    assert!(err.contains("positive definite"), "{err}");
    assert!(giacomini_white(&MODEL, &BENCH, 0).is_err());
    assert!(giacomini_white(&MODEL, &BENCH, 9).is_err());
}

/// A fixed stream of standard normals: SplitMix64 for uniforms, Box-Muller for normals.
struct Draws(u64);

impl Draws {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        let (u, v) = (self.uniform(), self.uniform());
        libm::sqrt(-2.0 * libm::log(u)) * libm::cos(std::f64::consts::TAU * v)
    }
}

/// Rejection rate at 5% over `reps` pairs of iid standard normal loss series of length `t`.
fn rejections(reps: usize, t: usize, test: impl Fn(&[f64], &[f64]) -> f64) -> f64 {
    let mut draws = Draws(7);
    let zero = vec![0.0; t];
    let hits = (0..reps)
        .filter(|_| {
            let d: Vec<f64> = (0..t).map(|_| draws.normal()).collect();
            test(&d, &zero) < 0.05
        })
        .count();
    hits as f64 / reps as f64
}

#[test]
fn both_tests_hold_their_size_under_the_null() {
    let dm = rejections(4000, 40, |m, b| diebold_mariano(m, b, 1).unwrap().p_value);
    assert!((0.035..=0.065).contains(&dm), "Diebold-Mariano size {dm}");
    let gw = rejections(4000, 100, |m, b| giacomini_white(m, b, 1).unwrap().p_value);
    assert!((0.03..=0.08).contains(&gw), "Giacomini-White size {gw}");
}

#[test]
fn cross_section_matches_hand_values() {
    let r = cross_section(&MODEL, &BENCH).unwrap();
    assert_eq!(r.n, 10);
    assert!(close(r.mean, -0.05, 1e-12), "{r:?}");
    assert!(close(r.statistic, -0.378_505_582_052_232_1, 1e-12), "{r:?}");
    assert!(close(r.p_value, 0.705_055_047_814_732_6, 1e-10), "{r:?}");
    let r = cross_section(&TRENDING, &[1.0; 12]).unwrap();
    assert!(close(r.statistic, 2.467_040_646_073_103_4, 1e-12), "{r:?}");
    assert!(close(r.p_value, 0.013_623_489_224_215_213, 1e-10), "{r:?}");
}

#[test]
fn cross_section_refuses_few_countries_and_no_spread() {
    let err = cross_section(&MODEL[..9], &BENCH[..9]).unwrap_err();
    assert!(err.contains("fewer than"), "{err}");
    let err = cross_section(&[1.0; 12], &[0.5; 12]).unwrap_err();
    assert!(err.contains("not positive"), "{err}");
    assert!(cross_section(&MODEL[..9], &BENCH).is_err());
    let mut nan = MODEL;
    nan[3] = f64::NAN;
    assert!(cross_section(&nan, &BENCH).is_err());
}

#[test]
fn time_block_matches_hand_values() {
    let r = time_block(&[(&MODEL[..5], &BENCH[..5]), (&MODEL[5..], &BENCH[5..])]).unwrap();
    assert_eq!((r.k, r.df), (2, 1.0));
    assert!(close(r.mean, -0.111_803_398_874_989_43, 1e-12), "{r:?}");
    assert!(close(r.statistic, -0.714_285_714_285_713_3, 1e-12), "{r:?}");
    assert!(close(r.p_value, 0.605_136_913_422_507_3, 1e-10), "{r:?}");
    let ones = [1.0; 5];
    let r = time_block(&[
        (&TRENDING[..3], &ones[..3]),
        (&TRENDING[3..7], &ones[..4]),
        (&TRENDING[7..], &ones[..5]),
    ])
    .unwrap();
    assert!(close(r.mean, 0.394_918_426_025_834_93, 1e-12), "{r:?}");
    assert!(close(r.statistic, 1.918_956_116_029_196_8, 1e-12), "{r:?}");
    assert!(close(r.p_value, 0.194_993_427_837_629_3, 1e-10), "{r:?}");
}

#[test]
fn time_block_refuses_one_origin_an_empty_origin_and_no_spread() {
    assert!(time_block(&[(&MODEL, &BENCH)]).is_err());
    assert!(time_block(&[(&MODEL, &BENCH), (&[], &[])]).is_err());
    let err = time_block(&[(&[1.0; 4], &[0.0; 4]), (&[2.0; 4], &[1.0; 4])]).unwrap_err();
    assert!(err.contains("not positive"), "{err}");
}

#[test]
fn panel_tests_hold_their_size_under_the_null() {
    // 50 countries, iid normal differentials.
    let cs = rejections(4000, 50, |m, b| cross_section(m, b).unwrap().p_value);
    assert!((0.035..=0.065).contains(&cs), "cross-section size {cs}");
    // Two and three origins of 50 countries, each origin's differentials shifted by a common
    // shock as large as a country's own noise, which the unconditional null averages over.
    let mut draws = Draws(11);
    for k in [2, 3] {
        let zero = vec![0.0; 50];
        let hits = (0..4000)
            .filter(|_| {
                let ds: Vec<Vec<f64>> = (0..k)
                    .map(|_| {
                        let f = draws.normal();
                        (0..50).map(|_| f + draws.normal()).collect()
                    })
                    .collect();
                let blocks: Vec<(&[f64], &[f64])> =
                    ds.iter().map(|d| (d.as_slice(), zero.as_slice())).collect();
                time_block(&blocks).unwrap().p_value < 0.05
            })
            .count();
        let size = hits as f64 / 4000.0;
        assert!(
            (0.035..=0.065).contains(&size),
            "time-block size {size} at K = {k}"
        );
    }
}
