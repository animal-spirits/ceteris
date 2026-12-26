//! What a zero start of the destination, admission and settlement carries does to small places
//! (#1759; ADRs 0929, 0931, 0932 and 0956): each kernel is stepped alone for five years from
//! the CI pack's stocks, once from zero carries and once from carries spread over [-0.5, 0.5],
//! and the persons who reached a group of small places are read against their exact number at
//! months 12, 36 and 60.
//!
//! Stand-ins as `pop_rounding_bias.rs`: a logit on moving costs alone (nu 0.7, mu_move 0.02 a
//! month, sixteen destinations, one wage), settlement at mu_move 0.05. The admission run caps
//! every country at half of its applications in the uncapped run's first year. The study is
//! `docs/research/carry-starts-2026-12-24.md`. `CETERIS_PACK` names another pack.
//!
//! `cargo test --release -p ceteris-econ-io --test pop_carry_starts -- --ignored --nocapture`

use std::path::PathBuf;

use ceteris_core::entity::EntityId;
use ceteris_core::rng::Seed;
use ceteris_core::schedule::SystemId;
use ceteris_econ::distance::great_circle_km;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::migration::{ChoiceSet, KIND, Migration, shares};
use ceteris_econ::pop::Cohorts;
use ceteris_econ::rounding::spread_start;
use ceteris_econ::sections::population;
use ceteris_econ::settlement::{N_CLASS, Settlement, WAGE_FLOOR};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

const MONTHS: u32 = 60;
const READ_AT: [u32; 3] = [12, 36, 60];
const SEED: Seed = Seed(0x1759);

/// Persons moved into a group of places, integer and exact.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    integer: f64,
    exact: f64,
}

impl Tally {
    fn add(&mut self, integer: f64, exact: f64) {
        self.integer += integer;
        self.exact += exact;
    }

    /// The gap over the square root of the exact number, or over one person where that is more.
    fn ratio(self) -> f64 {
        (self.integer - self.exact) / self.exact.sqrt().max(1.0)
    }
}

/// Prints one line per reading: the group furthest from its exact number and all groups pooled.
/// Returns the worst absolute ratio, the pooled one included.
fn report(
    what: &str,
    start: &str,
    month: u32,
    groups: &[Tally],
    name: impl Fn(usize) -> String,
) -> f64 {
    let mut pooled = Tally::default();
    let mut worst = (0, 0.0f64);
    let mut beyond = 0;
    for (g, t) in groups.iter().enumerate() {
        pooled.add(t.integer, t.exact);
        if t.ratio().abs() > worst.1.abs() {
            worst = (g, t.ratio());
        }
        beyond += usize::from(t.ratio().abs() > 1.0);
    }
    let w = groups[worst.0];
    println!(
        "{what:34} {start:6} month {month:2}: worst {:+.2} ({} {:.0} for {:.1}), {beyond} of {} \
         beyond 1; pooled {:+.2} ({:.0} for {:.1})",
        worst.1,
        name(worst.0),
        w.integer,
        w.exact,
        groups.iter().filter(|t| t.exact > 0.0).count(),
        pooled.ratio(),
        pooled.integer,
        pooled.exact,
    );
    worst.1.abs().max(pooled.ratio().abs())
}

/// The provinces in the smaller half of their country by persons.
fn smaller_half(persons: &[u64], country: &[usize]) -> Vec<bool> {
    let mut small = vec![false; persons.len()];
    for c in 0..country.iter().max().map_or(0, |&c| c + 1) {
        let mut ps: Vec<usize> = (0..persons.len()).filter(|&p| country[p] == c).collect();
        ps.sort_by_key(|&p| persons[p]);
        for &p in &ps[..ps.len() / 2] {
            small[p] = true;
        }
    }
    small
}

struct Setup {
    cohorts: Cohorts,
    country: Vec<usize>,
    code: Vec<String>,
    small: Vec<bool>,
    choice: ChoiceSet,
}

impl Setup {
    fn migration(&self) -> Migration {
        let mut m = Migration::new(self.choice.clone(), self.code.len(), 0.0, 0.7, 0.02);
        m.spread_carries(&self.cohorts);
        m
    }

    /// Each origin's entries, as (entry, destination).
    fn entries(&self, o: usize) -> Vec<(usize, usize)> {
        self.choice
            .others(o)
            .zip(self.choice.others_dest(o))
            .collect()
    }
}

/// Five years of migration alone. Destination groups: per country, arrivals in its smaller half
/// of provinces; and per origin country, the moves on entries that expect under one person a
/// month. With `caps`, instead, per country the admissions on entries that get under one a month.
fn migrate(s: &Setup, start: &str, caps: Option<&[u64]>) -> (f64, Vec<u64>) {
    let nc = s.code.len();
    let mut m = s.migration();
    let np = s.country.len();
    if start == "spread" {
        if caps.is_none() {
            for o in 0..np {
                let at: Vec<usize> = s.choice.others(o).collect();
                spread_start(&at, o, &mut m.destination);
            }
        } else {
            let mut at = vec![Vec::new(); nc];
            for o in 0..np {
                for (e, d) in s.entries(o) {
                    if s.country[d] != s.country[o] {
                        at[s.country[d]].push(e);
                    }
                }
            }
            for (c, at) in at.iter().enumerate() {
                spread_start(at, c, &mut m.admitted);
            }
        }
    }
    if let Some(caps) = caps {
        for (a, &cap) in m.accounts.iter_mut().zip(caps) {
            a.cap = cap;
        }
    }
    let first = m.admitted.clone();
    let wage = vec![1.0; np];
    let mut cohorts = s.cohorts.clone();
    let mut by_entry = vec![Tally::default(); s.choice.n_others()];
    let mut entry_of = std::collections::BTreeMap::new();
    for o in 0..np {
        for (e, d) in s.entries(o) {
            entry_of.insert((o, d), e);
        }
    }
    let mut applied = vec![0u64; nc];
    let mut worst = 0.0f64;
    for tick in 0..MONTHS {
        let pre = cohorts.province_totals();
        let moved = m.step(&mut cohorts, &wage, &s.country, tick, |o| {
            SEED.stream(tick, SystemId(227), KIND, EntityId(o as u32))
        });
        for x in &moved.moves {
            by_entry[entry_of[&(x.origin, x.destination)]].integer += x.persons as f64;
            if tick < 12 && s.country[x.origin] != s.country[x.destination] {
                applied[s.country[x.destination]] += x.persons;
            }
        }
        for (o, &persons) in pre.iter().enumerate() {
            let share = shares(&m.v, &m.choice, o, m.beta, m.nu);
            let me = m.choice.stay(o);
            let others = share.iter().enumerate().filter(|&(j, _)| j != me);
            for ((e, _), (_, &w)) in s.entries(o).into_iter().zip(others) {
                by_entry[e].exact += m.mu_move * persons as f64 * w;
            }
        }
        let month = tick + 1;
        if !READ_AT.contains(&month) {
            continue;
        }
        let (mut places, mut thin) = (vec![Tally::default(); nc], vec![Tally::default(); nc]);
        for o in 0..np {
            for (e, d) in s.entries(o) {
                let mut t = by_entry[e];
                let mut into = s.country[o];
                if caps.is_some() {
                    if s.country[d] == s.country[o] {
                        continue;
                    }
                    // every admission is booked on its carry, so the exact number is the
                    // persons admitted and what the carry gained
                    t.exact = t.integer + m.admitted[e] - first[e];
                    into = s.country[d];
                }
                if s.small[d] {
                    places[s.country[d]].add(t.integer, t.exact);
                }
                if t.exact < f64::from(month) {
                    thin[into].add(t.integer, t.exact);
                }
            }
        }
        let name = |g: usize| s.code[g].clone();
        let what = if caps.is_some() {
            "admissions"
        } else {
            "arrivals"
        };
        worst = worst
            .max(report(
                &format!("{what}, smaller provinces"),
                start,
                month,
                &places,
                name,
            ))
            .max(report(
                &format!("{what}, thin entries"),
                start,
                month,
                &thin,
                name,
            ));
    }
    (worst, applied)
}

/// Five years of settlement alone: per (country, class of origin, class entered) the moves in
/// the country's smaller half of provinces.
fn settle(s: &Setup, start: &str) -> f64 {
    let (np, nc) = (s.country.len(), s.code.len());
    let persons: Vec<u64> = s
        .cohorts
        .province_totals()
        .into_iter()
        .flat_map(|t| [t / 2, t / 4, t - t / 2 - t / 4])
        .collect();
    let mut k = Settlement::new(persons, vec![1e15; np * N_CLASS]);
    k.enabled = true;
    k.mu_move = 0.05;
    k.agglomeration = [0.0, 0.05, 0.1];
    k.cost = vec![0.1; np];
    k.income = vec![2_000.0; nc];
    if start == "spread" {
        for c in 0..nc {
            for o in 0..N_CLASS {
                let ps: Vec<usize> = (0..np).filter(|&p| s.country[p] == c).collect();
                let at: Vec<usize> = ps.iter().map(|p| p * N_CLASS + o).collect();
                spread_start(&at, c * N_CLASS + o, &mut k.departure);
                // the two destinations of a class carry opposite starts, so their sum is zero
                let pair = |p: usize| (p * N_CLASS + o) * (N_CLASS - 1);
                let at: Vec<usize> = ps.iter().map(|&p| pair(p)).collect();
                spread_start(&at, (nc + c) * N_CLASS + o, &mut k.split);
                for i in at {
                    k.split[i + 1] = -k.split[i];
                }
            }
        }
    }
    let premia = k.premia(&vec![1.0; nc]);
    let wage: Vec<f64> = (0..np)
        .flat_map(|p| premia[s.country[p]].map(|r| WAGE_FLOOR.max(1.0) * libm::exp(r)))
        .collect();
    let mut groups = vec![Tally::default(); nc * N_CLASS * N_CLASS];
    let mut worst = 0.0f64;
    for tick in 0..MONTHS {
        let pre = k.persons.clone();
        let share: Vec<_> = (0..np).map(|p| k.shares(p, &wage)).collect();
        let moves = k.step(&wage);
        for p in (0..np).filter(|&p| s.small[p]) {
            for o in 0..N_CLASS {
                for d in (0..N_CLASS).filter(|&d| d != o) {
                    let n = moves[(p * N_CLASS + o) * N_CLASS + d];
                    let exact = k.mu_move * pre[p * N_CLASS + o] as f64 * share[p][o][d];
                    groups[(s.country[p] * N_CLASS + o) * N_CLASS + d].add(n as f64, exact);
                }
            }
        }
        if READ_AT.contains(&(tick + 1)) {
            let name = |g: usize| {
                let (o, d) = (g / N_CLASS % N_CLASS, g % N_CLASS);
                format!("{} {o}>{d}", s.code[g / (N_CLASS * N_CLASS)])
            };
            worst = worst.max(report(
                "class moves, smaller provinces",
                start,
                tick + 1,
                &groups,
                name,
            ));
        }
    }
    worst
}

#[test]
#[ignore = "#1759: five years on the CI pack, minutes; run with --release --ignored"]
fn carries_from_zero_against_carries_spread() {
    let dir = std::env::var_os("CETERIS_PACK").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci"),
        PathBuf::from,
    );
    let pack = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack_data(&pack, &dir).unwrap();
    let (_, cohorts) = population(&inputs).expect("a pack with the population tables");
    let np = inputs.n_provinces();
    let country: Vec<usize> = (0..np).map(|p| inputs.country_of(p)).collect();
    let mut code = vec![String::new(); inputs.n_countries()];
    for (p, &c) in country.iter().enumerate() {
        code[c].clone_from(&pack.provinces.country[inputs.provinces.pack[p] as usize]);
    }
    // 2 per log of 1 plus the distance over 100 km, and 3 more across a border
    let at: Vec<(f64, f64)> = (inputs.provinces.pack.iter())
        .map(|&p| {
            (
                pack.provinces.lon[p as usize],
                pack.provinces.lat[p as usize],
            )
        })
        .collect();
    let cost: Vec<f64> = (0..np * np)
        .map(|od| {
            let (o, d) = (od / np, od % np);
            let km = great_circle_km(at[o].0, at[o].1, at[d].0, at[d].1);
            let border = if country[o] == country[d] { 0.0 } else { 3.0 };
            if o == d {
                0.0
            } else {
                2.0 * libm::log(1.0 + km / 100.0) + border
            }
        })
        .collect();
    let s = Setup {
        small: smaller_half(&cohorts.province_totals(), &country),
        choice: ChoiceSet::build(&cost, np, 16, &[]),
        cohorts,
        country,
        code,
    };
    println!("{np} provinces, {} persons", s.cohorts.total());
    let (arrivals, applied) = migrate(&s, "zero", None);
    migrate(&s, "spread", None);
    let caps: Vec<u64> = applied.iter().map(|a| a / 2).collect();
    let (admissions, _) = migrate(&s, "zero", Some(&caps));
    migrate(&s, "spread", Some(&caps));
    let settlement = settle(&s, "zero");
    settle(&s, "spread");
    // the criterion of the study, written before the first run
    for (what, worst) in [
        ("arrivals", arrivals),
        ("admissions", admissions),
        ("class moves", settlement),
    ] {
        assert!(worst <= 1.0, "{what} from zero carries: {worst}");
    }
}
