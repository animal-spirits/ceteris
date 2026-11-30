//! The pre-registered border x10 ensemble and criteria of RFC 0378.
//!
//! Member 0 is the unkicked run; member j moves k_j = (-1)^(j+1) ceil(j / 2) ledger units from
//! the mint to the first pop after settling, before the wedges are set (D1).
#![allow(dead_code)] // each test binary uses part of it

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_econ::systems::{SEED, schedule};

pub const K: usize = 32;
pub const TICKS: u32 = 1500;

/// K for the on-demand claim tests: `CETERIS_X10_K`, else 32.
pub fn k_from_env() -> usize {
    std::env::var("CETERIS_X10_K").map_or(K, |v| v.parse().expect("CETERIS_X10_K"))
}

pub fn kick(j: usize) -> i64 {
    let m = j.div_ceil(2) as i64;
    if j % 2 == 1 { m } else { -m }
}

#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub kick: i64,
    pub imax_700: f64,
    pub ymin_700: f64,
    pub imax: f64,
    pub ymin: f64,
    /// First tick that did not complete (violation or panic).
    pub halted: Option<u32>,
}

impl Member {
    /// C1, RFC 0342 go number.
    pub fn c1(&self) -> bool {
        self.halted.is_none_or(|t| t > 700) && self.imax_700 < 1.10 && self.ymin_700 > 0.9
    }

    /// C2 and C3, the ADR 0228 gate numbers.
    pub fn gate(&self) -> bool {
        self.halted.is_none() && self.imax <= 1.07 && self.ymin >= 0.9
    }
}

/// Runs members 0..k of the world `build` returns (settled, anchor and currencies as wanted).
pub fn run(k: usize, build: impl Fn() -> EconWorld + Sync) -> Vec<Member> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(vec![None; k]);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads.min(k) {
            s.spawn(|| {
                loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= k {
                        break;
                    }
                    let m = member(j, &build);
                    out.lock().unwrap()[j] = Some(m);
                }
            });
        }
    });
    let members: Vec<Member> = out.into_inner().unwrap().into_iter().flatten().collect();
    for (j, m) in members.iter().enumerate() {
        eprintln!(
            "member {j:>3} kick {:>4}: 700 index {:.4} output {:.4} | 1500 index {:.4} output {:.4} | halted {:?} | C1 {} gate {}",
            m.kick,
            m.imax_700,
            m.ymin_700,
            m.imax,
            m.ymin,
            m.halted,
            m.c1(),
            m.gate()
        );
    }
    members
}

fn member(j: usize, build: &impl Fn() -> EconWorld) -> Member {
    let mut w = build();
    let (i0, y0) = (w.world_price_index(), w.output.iter().sum::<f64>());
    let kick = kick(j);
    if kick != 0 {
        let acc = w.layout().accounts.clone();
        w.ledger
            .transfer(ceteris_econ::world::MINT, acc.mint, acc.pop[0], kick);
    }
    let mut wedges = ceteris_trade::network::Wedges::none(w.inputs().n_countries());
    wedges.ntb = vec![10.0; wedges.tariff.len()];
    w.set_wedges(wedges);
    let mut m = Member {
        kick,
        imax_700: 1.0,
        ymin_700: f64::INFINITY,
        imax: 1.0,
        ymin: f64::INFINITY,
        halted: None,
    };
    let mut t = 0;
    let done = catch_unwind(AssertUnwindSafe(|| {
        let mut sim = Sim::new(w, schedule(), SEED);
        for tick in 1..=TICKS {
            t = tick;
            if let Err(v) = sim.run_until(tick) {
                eprintln!("member {j} kick {kick} halted at tick {tick}: {v}");
                return false;
            }
            let w = sim.world();
            let (i, y) = (
                w.world_price_index() / i0,
                w.output.iter().sum::<f64>() / y0,
            );
            m.imax = m.imax.max(i);
            if tick > 20 {
                m.ymin = m.ymin.min(y);
            }
            if tick == 700 {
                (m.imax_700, m.ymin_700) = (m.imax, m.ymin);
            }
        }
        true
    }));
    if !matches!(done, Ok(true)) {
        m.halted = Some(t);
        if t <= 700 {
            (m.imax_700, m.ymin_700) = (m.imax, m.ymin);
        }
    }
    m
}

pub fn count(members: &[Member], c: impl Fn(&Member) -> bool) -> usize {
    members.iter().filter(|m| c(m)).count()
}
