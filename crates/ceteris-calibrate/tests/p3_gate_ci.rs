//! P3 gate items 1 to 3 (specs/p3/PLAN.md, Branch J) on the calibrated CI pack: a null
//! intervention reproduces the parent at 1, 3 and all threads; relabelling the start year from
//! 2000 to 2100 leaves the run and state hashes alone; and the tariff experiment's paired
//! effects are tighter under common random numbers than under independent seeds on every
//! declared outcome. On the calibrated full pack the same tests run with `P3_GATE_K=32` (J2,
//! #171); the 100-year run and the `ceteris-reference` comparison are not here.
//!
//! Needs `CETERIS_PACK` set to the calibrated CI pack (`scripts/pack-ci.sh`) or the calibrated
//! full pack; skips without it. Run with `--release`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use ceteris_calibrate::benchmark;
use ceteris_core::rng::Seed;
use ceteris_core::snapshot::{Hash, hex};
use ceteris_econ::ensemble::{Member, run};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::effects::effect;
use ceteris_run::ensemble::register_priors;
use ceteris_run::{Edit, EditKind, EditOp, EditSource, ReplaySel, Scenario};
use ceteris_trade::TradeParams;

/// Month of the tariff edit (gate item 3).
const SHOCK: u32 = 24;
/// Horizon: two years after the edit.
const TICKS: u32 = 48;
/// Members per arm: 8 on the CI pack; `P3_GATE_K` sets it, 32 on the full pack (J2, #171).
fn k() -> u64 {
    std::env::var("P3_GATE_K")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8)
}
const MANUFACTURED: usize = 1;
const RISE: f64 = 0.25;

fn pack() -> Option<PathBuf> {
    let dir = std::env::var_os("CETERIS_PACK").map(PathBuf::from);
    if dir.is_none() {
        eprintln!("skipping: CETERIS_PACK unset (the calibrated CI pack)");
    }
    dir
}

struct Ci {
    inputs: Arc<EconInputs>,
    base: (EconParams, TradeParams),
    us: usize,
    cn: usize,
}

fn load(dir: &Path) -> Ci {
    let graph = Pack::load(dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, dir).unwrap();
    assert!(
        inputs.steady.is_some(),
        "{}: no calibrated steady state",
        dir.display()
    );
    let codes = benchmark::codes(dir).unwrap();
    let country = |code: &str| {
        codes
            .iter()
            .position(|c| c == code)
            .unwrap_or_else(|| panic!("{code} not in the pack"))
    };
    Ci {
        base: (EconParams::default(), inputs.trade_params()),
        inputs: Arc::new(inputs),
        us: country("USA"),
        cn: country("CHN"),
    }
}

/// The pack of `CETERIS_PACK`, loaded once: its block map keeps the limits a member measured at
/// its draws (ADR 0596), so the gate items' members at the same draws measure them once, not once
/// per item (#1121). The measurement is deterministic; the hashes are those of separate loads.
fn shared(dir: &Path) -> &'static Ci {
    static CI: OnceLock<Ci> = OnceLock::new();
    CI.get_or_init(|| load(dir))
}

impl Ci {
    fn base_rate(&self) -> f64 {
        f64::from(self.inputs.wedges.rate(self.us, self.cn, MANUFACTURED))
    }

    /// `tariff.<USA>.<CHN>.1` set to `value` at month [`SHOCK`].
    fn tariff(&self, value: f64) -> Edit {
        let (us, cn) = (self.us, self.cn);
        Edit {
            tick: SHOCK,
            source: EditSource::User,
            god: false,
            kind: EditKind::Policy,
            target: format!("tariff.{us}.{cn}.{MANUFACTURED}"),
            value,
            op: EditOp::Set,
            query: None,
        }
    }

    fn hashes(&self, log: &[Edit], seeds: &[u64]) -> Vec<Hash> {
        run(
            &self.inputs,
            &self.base,
            &register_priors(),
            log,
            seeds.iter().copied(),
            TICKS,
            |_| (),
        )
        .unwrap_or_else(|e| panic!("{e:?}"))
        .into_iter()
        .map(|m| m.state_hash)
        .collect()
    }
}

fn on_threads<T: Send>(threads: usize, f: impl FnOnce() -> T + Send) -> T {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap()
        .install(f)
}

/// Gate item 1: a branch that sets the tariff to the value it has is the parent, bit for bit,
/// at 1, 3 and all threads.
#[test]
fn null_intervention_reproduces_parent_on_the_ci_pack() {
    let Some(dir) = pack() else { return };
    let ci = shared(&dir);
    let null = [ci.tariff(ci.base_rate())];
    let seeds = [0, 1];
    let parent = ci.hashes(&[], &seeds);
    let all = rayon::current_num_threads();
    for threads in [1, 3, all] {
        let branch = on_threads(threads, || ci.hashes(&null, &seeds));
        assert_eq!(branch, parent, "{threads} threads");
    }
    for (k, h) in parent.iter().enumerate() {
        eprintln!("ci pack member {k} tick {TICKS} {}", hex(h));
    }
}

fn scenario(start_year: u32) -> Scenario {
    let mut s = Scenario::parse(&format!(
        "format = 1\npack_hash = \"ci\"\nengine = \"test+1\"\nstart_year = {start_year}\nseeds = [0]\n\n\
         [[branch]]\nid = \"main\"\n"
    ))
    .unwrap();
    s.replay = ReplaySel::Off;
    s
}

/// Gate item 2: the same pack with its year relabelled 2000 to 2100, in the manifest and in the
/// scenario, gives the same run hash and the same state hash.
#[test]
fn year_relabel_2000_to_2100_keeps_the_hashes_on_the_ci_pack() {
    let Some(dir) = pack() else { return };
    let relabelled = tempfile::tempdir().unwrap();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            std::fs::copy(entry.path(), relabelled.path().join(entry.file_name())).unwrap();
        }
    }
    let manifest = relabelled.path().join("manifest.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let year = "\"year\": 2000";
    // the full pack's manifest also carries its build config's year (#171)
    let n = text.matches(year).count();
    assert!((1..=2).contains(&n), "{n} year fields in the manifest");
    std::fs::write(&manifest, text.replace(year, "\"year\": 2100")).unwrap();

    let (a, b) = (scenario(2000), scenario(2100));
    assert_eq!(
        a.run_hash("main", 0).unwrap(),
        b.run_hash("main", 0).unwrap()
    );
    let log = a.edits_of("main").unwrap();
    assert_eq!(
        shared(&dir).hashes(&log, &[0]),
        load(relabelled.path()).hashes(&log, &[0])
    );
}

/// Declared outcomes of gate item 3, at the horizon.
const OUTCOMES: [&str; 4] = [
    "us_manufacturing_output",
    "china_manufacturing_output",
    "china_to_us_manufactured_flow",
    "us_manufactured_price_index",
];

/// The declared outcomes of `w`. Output is supply at the prices `p0` (the undrawn tick-0
/// prices), so a price move is not read as output; the flow is China to the US over the flow
/// window, at origin prices; the price index is the population-weighted mean of the log price
/// index of the US provinces, over the manufactured goods.
fn outcomes(w: &EconWorld, p0: &[f64], (us, cn): (usize, usize)) -> Vec<f64> {
    let inp = w.inputs();
    let (ng, nc) = (inp.goods.n(), inp.n_countries());
    let manufactured: Vec<usize> = (0..inp.goods.traded)
        .filter(|&g| inp.goods.tariff_group(g) == MANUFACTURED)
        .collect();
    let output = |c: usize| -> f64 {
        (0..inp.n_provinces())
            .filter(|&i| inp.country_of(i) == c)
            .flat_map(|i| manufactured.iter().map(move |&g| i * ng + g))
            .map(|k| w.markets.supply[k] * p0[k])
            .filter(|v| v.is_finite())
            .sum()
    };
    let mean = w.scratch.flows.mean();
    let flow: f64 = manufactured
        .iter()
        .map(|&g| mean.pair_value[(cn * nc + us) * ng + g])
        .sum();
    let (mut num, mut den) = (0.0, 0.0);
    for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == us) {
        let pop = inp.provinces.population[i];
        for &g in &manufactured {
            let p = w.price_index[i * ng + g];
            if p.is_finite() && p > 0.0 {
                num += pop * libm::log(p);
                den += pop;
            }
        }
    }
    vec![output(us), output(cn), flow, num / den]
}

/// Gate item 3 on the CI pack: US +25 points on manufactured imports from China at month 24.
/// The branch's members under CRN share their draws with the baseline's; the independent arm
/// takes seeds K to 2K - 1. Every declared outcome's 90% bootstrap interval is narrower under
/// CRN.
#[test]
fn crn_intervals_tighter_than_independent_on_the_ci_pack() {
    let Some(dir) = pack() else { return };
    let ci = shared(&dir);
    let p0 = EconWorld::new(Arc::clone(&ci.inputs), ci.base.0.clone(), ci.base.1.clone())
        .markets
        .price
        .clone();
    let shock = [ci.tariff(ci.base_rate() + RISE)];
    let arm = |log: &[Edit], seeds: std::ops::Range<u64>| -> Vec<Member<Vec<f64>>> {
        run(
            &ci.inputs,
            &ci.base,
            &register_priors(),
            log,
            seeds,
            TICKS,
            |w| outcomes(w, &p0, (ci.us, ci.cn)),
        )
        .unwrap_or_else(|e| panic!("{e:?}"))
    };
    let k = k();
    eprintln!("{k} members per arm");
    let baseline = arm(&[], 0..k);
    let crn = arm(&shock, 0..k);
    let independent = arm(&shock, k..2 * k);
    let col =
        |m: &[Member<Vec<f64>>], i: usize| -> Vec<f64> { m.iter().map(|m| m.outcome[i]).collect() };
    let mut wider = vec![];
    for (i, name) in OUTCOMES.iter().enumerate() {
        let interval =
            |arm: &[Member<Vec<f64>>]| effect(&col(arm, i), &col(&baseline, i), Seed(7)).interval;
        let (c, d) = (interval(&crn), interval(&independent));
        eprintln!(
            "{name}: crn {:.6e} [{:.6e}, {:.6e}] width {:.3e}; independent {:.6e} [{:.6e}, {:.6e}] width {:.3e}",
            c.mean,
            c.lo,
            c.hi,
            c.hi - c.lo,
            d.mean,
            d.lo,
            d.hi,
            d.hi - d.lo
        );
        if c.hi - c.lo >= d.hi - d.lo {
            wider.push(*name);
        }
    }
    assert!(wider.is_empty(), "CRN not tighter on {wider:?}");
}
