#![allow(clippy::disallowed_methods)] // tests are not hashed
//! Soak of the fixture world (#612, ADR 0214): 100 years of monthly ticks run with every
//! invariant asserted each tick, and the state hash at fixed checkpoints identical across thread
//! counts. The default-scenario soak on the real pack is `scripts/soak.sh`.

use ceteris_core::snapshot::hex;
use ceteris_econ::EconParams;
use ceteris_econ::EconWorld;
use ceteris_econ::fixture::small_world;
use std::sync::Arc;

const TICKS: u32 = 1200;
const CHECKPOINT: u32 = 120;

fn hashes(threads: usize) -> Vec<(u32, String)> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("thread pool");
    pool.install(|| {
        let inputs = Arc::new(small_world());
        let trade = inputs.trade_params();
        let mut sim = EconWorld::sim(inputs, EconParams::default(), trade);
        let mut out = Vec::new();
        for _ in 0..TICKS {
            sim.step().unwrap_or_else(|v| panic!("halt: {v}"));
            if sim.tick().is_multiple_of(CHECKPOINT) {
                out.push((sim.tick(), hex(&sim.state_hash())));
            }
        }
        out
    })
}

#[test]
fn hundred_years_hold_invariants_and_hash_across_thread_counts() {
    let one = hashes(1);
    assert_eq!(one.len(), (TICKS / CHECKPOINT) as usize);
    assert_eq!(one, hashes(4));
}
