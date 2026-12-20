//! #764 spike: the deep-ensemble surrogate against the Gaussian process on a toy output with
//! jitter, `sin(3 x1) + x2^2 - 0.5 x3 + 0.05 e` on the unit cube. Prints fit times by design size,
//! the held-out checks of the gates fixed in the issue before this ran, and the digests.
//!
//! cargo run --release -p ceteris-inference --example surrogate_spike

use std::time::Instant;

use ceteris_inference::inference::Bounds;
use ceteris_inference::inference::design::{SURROGATE, latin_hypercube, stream};
use ceteris_inference::inference::gp::Gp;
use ceteris_inference::inference::history::{self, Target};
use ceteris_inference::inference::surrogate::{self, Config, Emulator};

const NOISE: f64 = 0.05;

fn f(x: &[f64]) -> f64 {
    libm::sin(3.0 * x[0]) + x[1] * x[1] - 0.5 * x[2]
}

fn sample(x: &[Vec<f64>], stage: u32) -> Vec<f64> {
    x.iter()
        .enumerate()
        .map(|(i, p)| f(p) + NOISE * stream(9, SURROGATE, stage, i as u32).normal())
        .collect()
}

fn checks<E: Emulator + Sync>(name: &str, e: &E, b: &Bounds) {
    let xs = latin_hypercube(b, 500, 7, 0);
    let ys = sample(&xs, 900);
    let (mut inside, mut sq) = (0usize, 0.0);
    for (x, y) in xs.iter().zip(&ys) {
        let (m, v) = e.predict(x);
        if ((y - m) / v.sqrt()).abs() <= 3.0 {
            inside += 1;
        }
        let r = f(x) - m;
        sq += r * r;
    }
    let truth = [0.4, 0.6, 0.3];
    let t = Target {
        observed: f(&truth),
        var_obs: NOISE * NOISE,
        var_md: 0.0,
    };
    let imp = history::implausibility(std::slice::from_ref(e), &[t], &truth);
    let kept = history::wave(std::slice::from_ref(e), &[t], b, 4000, 3, 0).len();
    println!(
        "{name}: G1 |z|<=3 share {:.4}; G2 rmse {:.4}; G3 truth implausibility {imp:.3}, ruled out {:.3}",
        inside as f64 / 500.0,
        (sq / 500.0).sqrt(),
        1.0 - kept as f64 / 4000.0
    );
}

fn main() {
    let b = Bounds::new(vec![0.0; 3], vec![1.0; 3]).unwrap();
    for n in [250, 500, 1000, 2000, 4000] {
        let x = latin_hypercube(&b, n, 1, 0);
        let y = sample(&x, 1000);
        let t = Instant::now();
        let e = surrogate::train(&b, &x, &y, &Config::default()).unwrap();
        let te = t.elapsed();
        let (tg, gp) = if n <= 2000 {
            let t = Instant::now();
            let gp = Gp::fit(&b, &x, &y).unwrap();
            (Some(t.elapsed()), Some(gp))
        } else {
            (None, None)
        };
        println!(
            "n {n}: ensemble fit {te:.2?} (epochs {:?}), gp fit {tg:.2?}; ensemble digest {}",
            e.epochs,
            e.digest()
        );
        if n == 2000 {
            checks("ensemble n 2000", &e, &b);
            if let Some(gp) = gp {
                checks("gp n 2000", &gp, &b);
            }
        }
    }
}
