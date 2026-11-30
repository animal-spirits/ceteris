//! The held-out H2 checks of ADR 0415 on gravity panels with known parameters.
#![allow(clippy::disallowed_methods)] // offline fitting test, as the crate

use ceteris_calibrate::held_out::{
    GATED_CLASSES, N_INTERVALS, Panel, held_out, interval_check, theta_recovery,
};

const N_C: usize = 9;
const N_G: usize = 3;
const CLASS: [usize; N_G] = [0, 0, 1];

/// A deterministic factor in (0.8, 1.2) per ordered pair.
fn jitter(e: usize, m: usize) -> f64 {
    let h = ((e * 31 + m * 17 + e * m * 7) % 23) as f64 / 22.0;
    0.8 + 0.4 * h
}

fn km(a: usize, b: usize) -> f64 {
    500.0 * 1.7_f64.powi(a.abs_diff(b) as i32 - 1) * (1.0 + 0.3 * ((a + b) % 3) as f64)
}

struct World {
    ln_distw: Vec<f64>,
    tariff: Vec<f64>,
}

fn world() -> World {
    let ln_distw = (0..N_C * N_C)
        .map(|k| {
            let (a, b) = (k / N_C, k % N_C);
            if a == b { f64::NAN } else { km(a, b).ln() }
        })
        .collect();
    let tariff = (0..N_C * N_C * N_G)
        .map(|k| {
            let (e, m, g) = (k / (N_C * N_G), k / N_G % N_C, k % N_G);
            if e == m {
                0.0
            } else {
                0.02 * ((e * 5 + m * 3 + g) % 7) as f64
            }
        })
        .collect();
    World { ln_distw, tariff }
}

impl World {
    fn panel(&self) -> Panel<'_> {
        Panel {
            n_c: N_C,
            n_g: N_G,
            ln_distw: &self.ln_distw,
            tariff: &self.tariff,
            theta_class: &CLASS,
        }
    }

    /// Origin values (what the importer pays over 1 + t) from a gravity with tariff elasticity
    /// `theta[class]`, distance elasticity `delta[class]` and exporter and importer effects.
    fn flows(&self, theta: [f64; 2], delta: [f64; 2], noise: bool) -> Vec<f64> {
        (0..N_C * N_C * N_G)
            .map(|k| {
                let (e, m, g) = (k / (N_C * N_G), k / N_G % N_C, k % N_G);
                if e == m {
                    return 0.0;
                }
                let c = CLASS[g];
                let t = self.tariff[k];
                let fe = (0.3 * e as f64 + 0.2 * g as f64).exp() * (0.5 + 0.1 * m as f64);
                let paid = fe
                    * (1.0 + t).powf(-theta[c])
                    * self.ln_distw[e * N_C + m].mul_add(-delta[c], 0.0).exp();
                let j = if noise { jitter(e, m) } else { 1.0 };
                paid / (1.0 + t) * j
            })
            .collect()
    }
}

#[test]
fn theta_is_recovered_when_the_flows_carry_it() {
    let w = world();
    let v = w.flows([4.0, 8.0], [0.9, 0.7], false);
    let r = theta_recovery(&w.panel(), &v, &[4.0, 8.0]).unwrap();
    assert_eq!(r.len(), 2);
    for t in &r {
        assert!(t.within, "{t:?}");
        assert!((t.theta - t.theta_c).abs() < 1e-6, "{t:?}");
        assert_eq!(t.gated, GATED_CLASSES.contains(&t.class));
    }
}

#[test]
fn theta_off_its_class_value_misses_the_band() {
    let w = world();
    let v = w.flows([4.3, 8.0], [0.9, 0.7], false);
    let r = held_out(&w.panel(), &v, &v, &[4.0, 8.0]).unwrap();
    assert_eq!(r.misses(), [0]);
    assert!(r.theta[1].within);
}

#[test]
fn an_ungated_class_is_reported_not_counted() {
    let w = world();
    let panel = Panel {
        theta_class: &[0, 0, 2],
        ..w.panel()
    };
    let v = w.flows([4.0, 8.0], [0.9, 0.7], false);
    let r = held_out(&panel, &v, &v, &[4.0, 8.0, 8.0]).unwrap();
    let c2 = r.theta.iter().find(|t| t.class == 2).unwrap();
    assert!(!c2.gated);
    assert!(r.misses().is_empty() || r.misses() == [1]);
}

#[test]
fn matching_distance_profiles_are_within_and_a_flat_model_is_not() {
    let w = world();
    let data = w.flows([4.0, 8.0], [0.9, 0.7], true);
    let same = w.flows([4.0, 8.0], [0.9, 0.7], false);
    let r = interval_check(&w.panel(), &same, &data, 2).unwrap();
    assert!(!r.is_empty());
    assert!(
        r.iter().all(|i| i.within && i.interval < N_INTERVALS),
        "{r:?}"
    );

    let flat = w.flows([4.0, 8.0], [0.2, 0.7], false);
    let r = interval_check(&w.panel(), &flat, &data, 2).unwrap();
    let class0: Vec<_> = r.iter().filter(|i| i.class == 0).collect();
    assert!(class0.iter().any(|i| !i.within), "{class0:?}");
    assert!(r.iter().filter(|i| i.class == 1).all(|i| i.within), "{r:?}");
}

#[test]
fn intervals_follow_eaton_and_kortum_edges() {
    let w = world();
    let v = w.flows([4.0, 8.0], [0.9, 0.7], false);
    let r = interval_check(&w.panel(), &v, &v, 2).unwrap();
    // the nearest pairs (about 500 km) sit in interval 0, the farthest (over 9,656 km) in 5
    let mut seen: Vec<usize> = r.iter().map(|i| i.interval).collect();
    seen.dedup();
    assert!(seen.contains(&5) && !seen.contains(&0), "{seen:?}");
}
