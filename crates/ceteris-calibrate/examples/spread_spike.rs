//! SPIKE (#779, RFC 0391 D4 criteria 2 and 3) on the calibrated CI pack: business-cycle
//! shocks applied between ticks, no kernel and no change to the default schedule.
//!
//! Each member k draws the register priors (ADR 0322) and, in the shocked arms, a monthly AR(1)
//! in logs per country for productivity (multiplies the drift factor of A at E0) and for
//! government consumption (its change of level is minted to the country's pops in proportion
//! to their balances, so government spending, a fixed share of pop money, moves with it). The
//! innovations are keyed by (seed k, process, country, month) (ADR 0464), shared by a branch
//! and its baseline.
//!
//! Criterion 2: the 90% interval across members of the kappa1 paired effect (median US price
//! half-life after the 1% demand shift, ADR 0424) is at most 1.5 times its width with priors
//! only. Criterion 3: state and journal hashes of a shocked member are bit-identical across
//! runs and thread counts.
//!
//! The AR(1) sizes here are PLACEHOLDERS, not the D1 estimates (PWT and WDI are fetched
//! owner-side): one size for every country, swept at 0.5, 1 and 2 times.
//!
//! `cargo run --release -p ceteris-calibrate --example spread_spike -- <calibrated CI pack>`

use std::path::Path;
use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::speed_shocks::{Window, price_half_life_with};
use ceteris_core::entity::{EntityId, Kind};
use ceteris_core::rng::Seed;
use ceteris_core::schedule::SystemId;
use ceteris_core::sim::Sim;
use ceteris_core::snapshot::hex;
use ceteris_econ::edit::member_params;
use ceteris_econ::world::{MINT, to_minor, to_numeraire};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::{member_edits, register_priors};
use ceteris_trade::TradeParams;
use rayon::prelude::*;
use sha2::{Digest, Sha256};

const K: u64 = 32;
const TICKS: u32 = 132;
const TFP: SystemId = SystemId(0xFFE0);
const GOV: SystemId = SystemId(0xFFE1);
const INNOVATION: Kind = Kind(0x0779);

/// An annual AR(1) in logs.
#[derive(Clone, Copy)]
struct Ar1 {
    rho_a: f64,
    sigma_a: f64,
}

impl Ar1 {
    /// RFC 0391 D1: keeps the stationary variance and the year-on-year persistence.
    fn monthly(self) -> (f64, f64) {
        let rho_m = libm::pow(self.rho_a, 1.0 / 12.0);
        let sigma_m =
            self.sigma_a * ((1.0 - rho_m * rho_m) / (1.0 - self.rho_a * self.rho_a)).sqrt();
        (rho_m, sigma_m)
    }
}

/// PLACEHOLDER sizes, not estimates: detrended annual TFP and government consumption.
const TFP_BASE: Ar1 = Ar1 {
    rho_a: 0.7,
    sigma_a: 0.015,
};
const GOV_BASE: Ar1 = Ar1 {
    rho_a: 0.7,
    sigma_a: 0.025,
};

/// Log deviations by month and country, starting at zero at tick 0.
fn path(seed: u64, process: SystemId, ar: Ar1, countries: usize) -> Vec<Vec<f64>> {
    let (rho, sigma) = ar.monthly();
    let mut x = vec![0.0; countries];
    let mut out = vec![x.clone()];
    for t in 1..=TICKS {
        for (c, v) in x.iter_mut().enumerate() {
            let e = Seed(seed)
                .stream(t, process, INNOVATION, EntityId(c as u32))
                .normal();
            *v = rho * *v + sigma * e;
        }
        out.push(x.clone());
    }
    out
}

struct Shocks {
    a: Vec<Vec<f64>>,
    g: Vec<Vec<f64>>,
}

impl Shocks {
    fn draw(seed: u64, scale: f64, countries: usize) -> Self {
        let s = |ar: Ar1| Ar1 {
            sigma_a: scale * ar.sigma_a,
            ..ar
        };
        Self {
            a: path(seed, TFP, s(TFP_BASE), countries),
            g: path(seed, GOV, s(GOV_BASE), countries),
        }
    }

    /// Before tick `t`: productivity at its level of month t, and the month's change of the
    /// government deviation minted to the country's pops.
    fn apply(&self, w: &mut EconWorld, t: u32) {
        let t = t as usize;
        w.spike_shock_a = self.a[t].iter().map(|&x| libm::exp(x)).collect();
        if t == 0 {
            return;
        }
        let lay = w.layout();
        let mut moves = Vec::new();
        for (c, pops) in lay.country_pops.iter().enumerate() {
            let share: f64 = lay.pigl[c].gov.iter().sum();
            let rise = share * (libm::exp(self.g[t][c]) - libm::exp(self.g[t - 1][c]));
            let mint = w.currencies.as_ref().map_or(lay.accounts.mint, |cur| {
                cur.mint[cur.of_country[c] as usize]
            });
            for &k in pops {
                let to = lay.accounts.pop[k as usize];
                let amount = to_minor(rise * to_numeraire(w.ledger.money(to).max(0)));
                if amount != 0 {
                    moves.push((mint, to, amount));
                }
            }
        }
        for (from, to, amount) in moves {
            w.ledger.transfer(MINT, from, to, amount);
        }
    }
}

struct Ci {
    inputs: Arc<EconInputs>,
    base: (EconParams, TradeParams),
    us: usize,
}

fn load(dir: &Path) -> Ci {
    let graph = Pack::load(dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, dir).unwrap();
    assert!(inputs.steady.is_some(), "no calibrated steady state");
    let codes = benchmark::codes(dir).unwrap();
    let us = codes.iter().position(|c| c == "USA").unwrap();
    Ci {
        base: (EconParams::default(), inputs.trade_params()),
        inputs: Arc::new(inputs),
        us,
    }
}

impl Ci {
    fn build(&self, seed: u64) -> impl Fn() -> Sim<EconWorld> + '_ {
        let (p, t) =
            member_params(&self.base, &member_edits(Seed(seed), &register_priors())).unwrap();
        move || EconWorld::sim(Arc::clone(&self.inputs), p.clone(), t.clone())
    }

    /// Member `seed`'s kappa1 paired effect: the median US price half-life, months.
    fn effect(&self, seed: u64, scale: Option<f64>) -> Option<f64> {
        let shocks = scale.map(|s| Shocks::draw(seed, s, self.inputs.n_countries()));
        let hook = |w: &mut EconWorld, t: u32| {
            if let Some(s) = &shocks {
                s.apply(w, t);
            }
        };
        price_half_life_with(self.build(seed), hook, self.us, Window::default())
            .unwrap()
            .median
    }

    /// Per-tick state hashes and journal digests of member `seed`, shocked at scale 1.
    fn hashes(&self, seed: u64, threads: usize) -> Vec<String> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let shocks = Shocks::draw(seed, 1.0, self.inputs.n_countries());
            let mut sim = (self.build(seed))();
            let mut out = Vec::new();
            while sim.tick() < TICKS {
                let t = sim.tick();
                shocks.apply(sim.world_mut(), t);
                sim.step().unwrap();
                let mut j = Sha256::new();
                for e in sim.world().ledger.journal() {
                    j.update(e.flow.0.to_le_bytes());
                    j.update(e.from.0.to_le_bytes());
                    j.update(e.to.0.to_le_bytes());
                    j.update(e.amount.to_le_bytes());
                }
                out.push(format!("{} {:x}", hex(&sim.state_hash()), j.finalize()));
            }
            out
        })
    }
}

/// Type 7 quantile.
fn quantile(sorted: &[f64], q: f64) -> f64 {
    let h = (sorted.len() - 1) as f64 * q;
    let (lo, hi) = (h.floor() as usize, h.ceil() as usize);
    sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo])
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: spread_spike <calibrated CI pack>");
    let ci = load(Path::new(&dir));

    let a = ci.hashes(7, 4);
    let same_run = a == ci.hashes(7, 4);
    let same_threads = a == ci.hashes(7, 1);
    println!(
        "determinism (member 7, scale 1, {TICKS} ticks): repeat {same_run}, 1 vs 4 threads {same_threads}"
    );

    let mut width0 = None;
    for scale in [None, Some(0.5), Some(1.0), Some(2.0)] {
        let effects: Vec<Option<f64>> = (0..K)
            .into_par_iter()
            .map(|k| ci.effect(k, scale))
            .collect();
        let mut v: Vec<f64> = effects.iter().flatten().copied().collect();
        v.sort_by(f64::total_cmp);
        let (q05, q95) = (quantile(&v, 0.05), quantile(&v, 0.95));
        let width = q95 - q05;
        let ratio = width0.map(|w0: f64| width / w0);
        if scale.is_none() {
            width0 = Some(width);
        }
        println!(
            "scale {scale:?}: {} of {K} members with a half-life; median {:.3}, 90% [{q05:.3}, {q95:.3}], width {width:.3}, ratio to priors-only {ratio:?}",
            v.len(),
            quantile(&v, 0.5)
        );
        println!("  per member: {effects:?}");
    }
}
