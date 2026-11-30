//! Cost of forward-mode derivatives on the PIGL kernel (ADR 0096, P9 Branch A spike, #227):
//! one province's price aggregates and one pop's demand over the ten goods of P2, in f64 and in
//! `Dual<10>` with tangents on six parameters and four prices. The go number is fixed on #227: `Dual<10>` at most 11 times f64.

use std::hint::black_box;

use ceteris_core::real::{Dual, Real};
use ceteris_econ::EconParams;
use ceteris_econ::demand::{PiglAt, PiglKnobs, PiglWeights, invert_pigl};
use ceteris_trade::goods::p2::{CATEGORY, N};
use criterion::{Criterion, criterion_group, criterion_main};

const OMEGA: [f64; N] = [0.06, 0.0, 0.01, 0.12, 0.08, 0.04, 0.07, 0.04, 0.10, 0.48];
const PRICES: [f64; N] = [1.0, 3.0, 0.7, 2.2, 1.4, 5.0, 0.9, 1.1, 2.0, 0.5];

fn demand<T: Real>(w: &PiglWeights, price: &[T], knobs: PiglKnobs<T>, out: &mut [T]) {
    PiglAt::with(w, price, knobs).demand(w, price, T::cst(2.6), T::cst(0.7), out);
}

fn bench(c: &mut Criterion) {
    let p = EconParams::default();
    let w = invert_pigl(&OMEGA, &CATEGORY, 2.0, 0.7, &p);
    let k = PiglKnobs::of(&p);
    let mut g = c.benchmark_group("pigl");
    let mut out = [0.0; N];
    g.bench_function("f64", |b| {
        b.iter(|| demand(&w, black_box(&PRICES), black_box(k), &mut out))
    });
    // tangents as in calibration: six parameters and four prices
    let mut price: Vec<Dual<10>> = PRICES.iter().map(|&v| Dual::cst(v)).collect();
    for (i, g) in [0, 3, 5, 9].into_iter().enumerate() {
        price[g] = Dual::var(PRICES[g], 6 + i);
    }
    let dk = PiglKnobs {
        sigma_demand: Dual::var(k.sigma_demand, 0),
        sigma_b: Dual::var(k.sigma_b, 1),
        phi: Dual::var(k.phi, 2),
        gamma: Dual::var(k.gamma, 3),
        theta: [
            Dual::cst(k.theta[0]),
            Dual::var(k.theta[1], 5),
            Dual::cst(k.theta[2]),
        ],
        eps: Dual::var(k.eps, 4),
    };
    let mut dout = [Dual::<10>::cst(0.0); N];
    g.bench_function("dual10", |b| {
        b.iter(|| demand(&w, black_box(&price), black_box(dk), &mut dout))
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
