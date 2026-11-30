//! The spec 15.2 pipeline on the two-country toy world: a Latin-hypercube design of runs,
//! an emulator of the world price index, its Sobol indices, a history-matching wave against a
//! run at a hidden truth, and an ABC-SMC posterior on the emulator. Prints each result's digest.
//!
//! cargo run --release -p ceteris-calibrate --example inference_toy

use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::inference::abc::{self, Config};
use ceteris_calibrate::inference::design::latin_hypercube;
use ceteris_calibrate::inference::gp::Gp;
use ceteris_calibrate::inference::history::{self, Target};
use ceteris_calibrate::inference::{Bounds, sobol};
use ceteris_econ::toy::ToyWorld;
use ceteris_econ::{EconParams, EconWorld};
use rayon::prelude::*;

fn price_index(p: &[f64]) -> f64 {
    let toy = ToyWorld::new(2, 2, ToyWorld::goods(3, 2))
        .tariff(p[0])
        .cost_per_tkm(p[1]);
    let (w, trade) = toy.build();
    let mut sim = EconWorld::sim(Arc::new(w), EconParams::default(), trade);
    sim.run_until(12).unwrap();
    sim.world().world_price_index()
}

fn main() {
    let b = Bounds::new(vec![0.0, 0.005], vec![0.3, 0.08]).unwrap();
    let t0 = Instant::now();
    let x = latin_hypercube(&b, 40, 1, 0);
    let y: Vec<f64> = x.par_iter().map(|p| price_index(p)).collect();
    let runs = t0.elapsed();
    let gp = Gp::fit(&b, &x, &y).unwrap();
    println!(
        "design: 40 runs in {runs:.2?}; emulator length scales {:?}, digest {}",
        gp.length_scales(),
        gp.digest()
    );

    let t1 = Instant::now();
    let ix = sobol::indices(|p| gp.predict(p).0, &b, 1 << 14, 2);
    println!(
        "sobol on the emulator ({} evaluations, {:.2?}): first {:.4?}, total {:.4?}, digest {}",
        (1 << 14) * 4,
        t1.elapsed(),
        ix.first,
        ix.total,
        ix.digest()
    );

    let truth = [0.12, 0.03];
    let observed = price_index(&truth);
    let target = Target {
        observed,
        var_obs: (1e-4 * observed).powi(2),
        var_md: 0.0,
    };
    let kept = history::wave(std::slice::from_ref(&gp), &[target], &b, 4000, 3, 0);
    println!(
        "history matching against the run at {truth:?}: {} of 4000 candidates not ruled out",
        kept.len()
    );

    let t2 = Instant::now();
    let sd_obs = libm::sqrt(target.var_obs);
    let post = abc::run(
        |p, s| {
            let (m, v) = gp.predict(p);
            vec![m + libm::sqrt(v + target.var_obs) * s.normal()]
        },
        &b,
        &[observed],
        &[sd_obs],
        &Config {
            particles: 1000,
            generations: 8,
            quantile: 0.5,
            max_attempts: 100_000,
            seed: 4,
        },
    )
    .unwrap();
    println!(
        "abc-smc on the emulator ({} emulator calls, {:.2?}): mean {:.4?}, sd {:.4?}, ess {:.0}, \
         final eps {:.3}, digest {}",
        post.simulations,
        t2.elapsed(),
        post.mean(),
        post.variance()
            .iter()
            .map(|v| libm::sqrt(*v))
            .collect::<Vec<_>>(),
        post.ess(),
        post.epsilons.last().unwrap(),
        post.digest()
    );
}
