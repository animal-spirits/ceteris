//! The rounding bias of the population flows (#1698, found under #1696; RFC 0563 carries the
//! monthly deaths, births, exits and departures, RFC 0562 the migration and settlement moves): a
//! measurement of every flow, and the RFC 0562 limits on migration's (#1725).
//!
//! Each flow is stepped as the kernel steps it and, beside it, its exact (real-valued) flow is
//! summed from the same pre-step counts, so the cumulative integer flow less the cumulative
//! exact flow is the bias rounding alone adds along the run's own path. The flows:
//!
//! - education progression on the education tick (`Cohorts::progress`, bands 15-19 to 30-34): per
//!   (province, band, sex) the three moves `k -> k + 1` rounded together by largest remainder;
//!   exact `N_k min(m_k f, 1)`. Integer moves are read back from the counts before and after.
//! - the entry split of 10-14's monthly exits at level 0 across levels on entry to 15-19
//!   (`Cohorts::die_and_age`, ADR 0731): largest remainder of the integer exits; exact the
//!   exits times the level's share. The exits and the split are read back by stepping clones
//!   with every entrant at level 0 and at level 3.
//! - migration (`Migration::step`, system 227, RFCs 0562 and 0563): per origin province one
//!   carried departure total shared over its cells (ADR 0937), carried destination totals
//!   (ADR 0929) and a drawn allocation of cells to
//!   destinations on system 227's stream (ADR 0930); exact `mu_move N mu_od`. The moves are the
//!   kernel's own record (`Moves`), checked against the counts. Migration has no run path yet (a
//!   parked kernel, `specs/SWITCHES.md`) and no calibrated parameters, so it runs at stated
//!   stand-ins ([`MIGRATION`]).
//! - settlement (`Settlement::sync_totals` and `Settlement::step`, system 229, ADR 0932): the
//!   carried rescale of each province's class split to its cohort total, and per class carried
//!   departures split over the other classes. Parked too, with no pack class split: stand-ins
//!   ([`SETTLEMENT`]).
//!
//! Engine code is not touched and no hash moves: every integer flow is read from the kernels'
//! public record and state, and the reconstruction is asserted to reproduce the kernel's counts
//! exactly. The deaths and births run alongside (system 220 as built, with their carries) so the
//! stocks age and die as in a run.
//!
//! `rounding_bias_on_the_ci_pack` runs on the committed CI pack for [`CI_YEARS`] years, which
//! keeps it to seconds; `rounding_bias_on_the_full_pack` is the same on the pack at
//! `CETERIS_PACK` (else `data/packs/2000`) for [`YEARS`], run owner-side. Both read
//! `CETERIS_ROUNDING_YEARS` in place of their default. Run with `--nocapture` to see the tables.
//! `migration_rounding_meets_its_limits_on_the_ci_pack` holds migration to RFC 0562's limits on
//! the CI pack over [`YEARS`] years; it takes minutes, so it is run with `--release
//! --ignored`.

use std::path::{Path, PathBuf};

use ceteris_core::entity::EntityId;
use ceteris_core::rng::Seed;
use ceteris_core::schedule::SystemId;
use ceteris_econ::distance::great_circle_km;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::migration::{ChoiceSet, KIND, Migration, shares};
use ceteris_econ::pop::{
    CELLS, Cohorts, Demography, ENTRY_BAND, N_EDU, N_SEX, PROGRESS_BANDS, Progression, Splits,
};
use ceteris_econ::sections::population;
use ceteris_econ::settlement::{N_CLASS, Settlement, WAGE_FLOOR};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

/// Simulated years of the full-pack run: long enough for a yearly flow to round ten times.
const YEARS: u32 = 10;
/// Simulated years of the CI-pack run in the test suite: two education ticks and 24 months.
const CI_YEARS: u32 = 2;
/// Rows printed per table.
const TOP: usize = 15;
/// A country enters the relative ranking only with at least this many exact persons in the
/// flow over the run, so a ratio of two near-zero figures does not head the list.
const MIN_EXACT: f64 = 10.0;

/// Migration stand-ins: the world tests' nu 0.7 and mu_move 0.02 a month (`world/tests.rs`,
/// `migration_sim`), beta 0 so destinations are a logit on the moving costs alone, a moving
/// cost of 2 per log of `1 + km / 100` and 3 at a border, sixteen destinations per origin with
/// no anchors, uncapped admissions and one wage everywhere. Not calibrated (D1 has no fit yet).
/// The stocks still drift, as the choice sets are not symmetric, and the run prints the
/// largest country against the run path; each province's w0 with beta 0.95 drew much of the
/// CI pack into a few provinces within a year. Migration and settlement act on a copy of the
/// cohorts, so the run path's flows are measured on the stocks a run has.
struct MigrationStandIn {
    beta: f64,
    nu: f64,
    mu_move: f64,
    /// `per_log_km ln(1 + km / scale_km)`, plus `border` between countries.
    per_log_km: f64,
    scale_km: f64,
    border: f64,
    destinations: usize,
}

const MIGRATION: MigrationStandIn = MigrationStandIn {
    beta: 0.0,
    nu: 0.7,
    mu_move: 0.02,
    per_log_km: 2.0,
    scale_km: 100.0,
    border: 3.0,
    destinations: 16,
};

/// Settlement stand-ins, the world tests' (`world/tests.rs`, `settlement_sim`): each province
/// split a half rural, a quarter town, the rest city; mu_move 0.05 a month, agglomeration 0,
/// 0.05, 0.1, class moving costs 0.1 a step; 2000 USD of income in every country; housing ample
/// and congestion off; the province wage is migration's one wage, times each class's premium
/// P213. The pack has no class split yet (GHS-SMOD, ADR 0703).
struct SettlementStandIn {
    mu_move: f64,
    agglomeration: [f64; N_CLASS],
    cost: f64,
    income: f64,
}

const SETTLEMENT: SettlementStandIn = SettlementStandIn {
    mu_move: 0.05,
    agglomeration: [0.0, 0.05, 0.1],
    cost: 0.1,
    income: 2_000.0,
};

/// A flow's cumulative integer and exact persons.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    integer: u64,
    exact: f64,
}

impl Tally {
    fn add(&mut self, integer: u64, exact: f64) {
        self.integer += integer;
        self.exact += exact;
    }

    fn bias(&self) -> f64 {
        self.integer as f64 - self.exact
    }
}

/// One row of a printed table: the country, the flow's exact persons over the run, its bias, and
/// the sum over its cells of each cell's absolute bias (bias that cancels across cells).
struct Row {
    code: String,
    persons: u64,
    exact: f64,
    bias: f64,
    cells: f64,
    extra: String,
}

fn relative(bias: f64, exact: f64) -> f64 {
    if exact > 0.0 { bias / exact } else { 0.0 }
}

/// Prints the world total and the top countries by absolute and by relative bias.
fn table(title: &str, extra: &str, rows: &[Row]) {
    let (exact, bias, cells) = rows.iter().fold((0.0, 0.0, 0.0), |(e, b, c), r| {
        (e + r.exact, b + r.bias, c + r.cells)
    });
    println!(
        "\n## {title}\nworld: exact {exact:.1}, bias {bias:+.1} ({:+.4}%), sum of cell |bias| \
         {cells:.1}",
        100.0 * relative(bias, exact)
    );
    let print = |head: &str, order: &[&Row]| {
        println!(
            "{head}\n| country | persons | exact | bias | bias / exact | sum cell abs |{extra}"
        );
        println!(
            "|---|---|---|---|---|---|{}",
            "---|".repeat(extra.matches('|').count())
        );
        for r in order.iter().take(TOP) {
            println!(
                "| {} | {} | {:.1} | {:+.1} | {:+.3}% | {:.1} |{}",
                r.code,
                r.persons,
                r.exact,
                r.bias,
                100.0 * relative(r.bias, r.exact),
                r.cells,
                r.extra
            );
        }
    };
    let mut by_abs: Vec<&Row> = rows.iter().collect();
    by_abs.sort_by(|a, b| {
        b.bias
            .abs()
            .total_cmp(&a.bias.abs())
            .then(a.code.cmp(&b.code))
    });
    print("top by |bias|:", &by_abs);
    let mut by_rel: Vec<&Row> = rows.iter().filter(|r| r.exact >= MIN_EXACT).collect();
    by_rel.sort_by(|a, b| {
        relative(b.bias, b.exact)
            .abs()
            .total_cmp(&relative(a.bias, a.exact).abs())
            .then(a.code.cmp(&b.code))
    });
    print(
        &format!("top by |bias / exact| (exact at least {MIN_EXACT}):"),
        &by_rel,
    );
}

fn prog_index(p: usize, a: usize, s: usize, k: usize) -> usize {
    ((p * PROGRESS_BANDS.len() + (a - PROGRESS_BANDS.start)) * N_SEX + s) * (N_EDU - 1) + k
}

fn entry_index(p: usize, s: usize, e: usize) -> usize {
    (p * N_SEX + s) * N_EDU + e
}

/// System 223's education on `cohorts` (`Demography::year_in`), its moves read back from the
/// counts before and after, asserted to conserve: per (province, band in [`PROGRESS_BANDS`],
/// sex, move k -> k + 1) integer and exact persons.
fn year(
    cohorts: &mut Cohorts,
    d: &Demography,
    prog: &Progression,
    country: &[usize],
) -> Vec<(u64, f64)> {
    let np = cohorts.n_provinces();
    let before = cohorts.clone();
    d.year_in(cohorts, country);
    let mut progression = vec![(0, 0.0); np * PROGRESS_BANDS.len() * N_SEX * (N_EDU - 1)];
    for (p, &c) in country.iter().enumerate() {
        let rates = prog.shares(c);
        for a in PROGRESS_BANDS {
            for s in 0..N_SEX {
                let m = rates[s][a - ENTRY_BAND];
                let (pre, post): (Vec<u64>, Vec<u64>) = (0..N_EDU)
                    .map(|e| (before.get(p, a, s, e), cohorts.get(p, a, s, e)))
                    .unzip();
                assert_eq!(
                    pre.iter().sum::<u64>(),
                    post.iter().sum::<u64>(),
                    "progression keeps province {p} band {a} sex {s}"
                );
                let mut inflow = 0u64;
                for k in 0..N_EDU - 1 {
                    // post_k = pre_k - out_k + out_{k-1}
                    let out = (pre[k] + inflow)
                        .checked_sub(post[k])
                        .expect("a move read back is not negative");
                    assert!(out <= pre[k], "at most the cell moves");
                    progression[prog_index(p, a, s, k)] = (out, pre[k] as f64 * m[k]);
                    inflow = out;
                }
                assert_eq!(post[N_EDU - 1], pre[N_EDU - 1] + inflow, "top level");
            }
        }
    }

    progression
}

/// The provinces of the smaller half of each country, by `persons`, ties to the lower index.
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

/// The largest gap of a group's entrants of a level against the square root of their expected
/// number, or one person where that is more (RFC 0569 D3): `(ratio, group, level, gap)`, province
/// `p` in group `of(p)`, if any.
fn entry_gap(
    cells: &[(u64, f64)],
    of: impl Fn(usize) -> Option<usize>,
) -> (f64, usize, usize, f64) {
    let mut t: Vec<[Tally; N_EDU]> = Vec::new();
    for (i, &(k, x)) in cells.iter().enumerate() {
        if let Some(g) = of(i / (N_SEX * N_EDU)) {
            if g >= t.len() {
                t.resize(g + 1, [Tally::default(); N_EDU]);
            }
            t[g][i % N_EDU].add(k, x);
        }
    }
    let mut worst = (0.0, 0, 0, 0.0);
    for (c, l) in t.iter().enumerate() {
        for (e, t) in l.iter().enumerate() {
            let ratio = t.bias().abs() / t.exact.sqrt().max(1.0);
            if ratio > worst.0 {
                worst = (ratio, c, e, t.bias());
            }
        }
    }
    worst
}

/// The month's entry split, `before` its start and `after` the counts system 220 left: per
/// (province, sex, level entered) integer and exact persons. Births enter age 0 alone, so 15-19
/// is as the deaths and exits left it.
fn entries(
    before: &Cohorts,
    after: &Cohorts,
    d: &Demography,
    prog: &Progression,
    country: &[usize],
) -> Vec<(u64, f64)> {
    let np = before.n_provinces();
    let countries = country.iter().max().map_or(0, |&c| c + 1);
    let (brass, ageing) = (d.mortality.as_ref(), d.ageing.as_ref());
    let mut level0 = before.clone();
    level0.die_and_age(brass, ageing, None, country, None);
    let mut level3 = before.clone();
    let top = vec![Splits::entry([[0.0, 0.0, 0.0, 1.0]; N_SEX]); countries];
    level3.die_and_age(brass, ageing, Some(&top), country, None);
    let b = ENTRY_BAND + 1;
    let mut entry = vec![(0, 0.0); np * N_SEX * N_EDU];
    for (p, &c) in country.iter().enumerate() {
        for (s, shares) in prog.entry(c).iter().enumerate() {
            let moved = level3.get(p, b, s, N_EDU - 1) - level0.get(p, b, s, N_EDU - 1);
            let above: Vec<u64> = (1..N_EDU)
                .map(|e| after.get(p, b, s, e) - level0.get(p, b, s, e))
                .collect();
            let k0 = moved - above.iter().sum::<u64>();
            assert_eq!(
                after.get(p, b, s, 0) + moved,
                level0.get(p, b, s, 0) + k0,
                "the split sums to the outflow"
            );
            for e in 0..N_EDU {
                let k = if e == 0 { k0 } else { above[e - 1] };
                entry[entry_index(p, s, e)] = (k, moved as f64 * shares[e]);
            }
        }
    }
    entry
}

/// The seed of the measurement's migration draws (the spike's of RFC 0562).
const SEED: Seed = Seed(0x1722);

/// One month of migration through the kernel, its moves read back from its record and checked
/// against the counts. Returns the record's moves with each move's exact counterpart: per
/// (origin province, cell, destination province) the integer persons moved and the exact flow
/// `mu_move N mu_od` from the same pre-step counts (zero integer where the kernel moved
/// nobody), and the step's time.
struct MigrationMonth {
    flows: Vec<(usize, usize, usize, u64, f64)>,
    secs: f64,
    /// The largest `|r_d - R w_d|` over the choice-set entries after the step.
    rho: f64,
}

fn migrate(
    cohorts: &mut Cohorts,
    m: &mut Migration,
    wage: &[f64],
    country: &[usize],
    tick: u32,
) -> MigrationMonth {
    let pre = cohorts.counts().to_vec();
    let started = std::time::Instant::now();
    let moved = m.step(cohorts, wage, country, tick, |o| {
        SEED.stream(tick, SystemId(227), KIND, EntityId(o as u32))
    });
    let secs = started.elapsed().as_secs_f64();
    let np = cohorts.n_provinces();
    let mut next = pre.clone();
    let mut moved_net = vec![0i64; np];
    let mut integer = std::collections::BTreeMap::new();
    for x in &moved.moves {
        next[x.origin * CELLS + x.cell] -= x.persons;
        next[x.destination * CELLS + x.cell] += x.persons;
        moved_net[x.origin] -= x.persons as i64;
        moved_net[x.destination] += x.persons as i64;
        *integer
            .entry((x.origin, x.cell, x.destination))
            .or_insert(0u64) += x.persons;
    }
    assert_eq!(moved.net, moved_net, "migration's net arrivals read back");
    assert_eq!(cohorts.counts(), &next[..], "migration's moves read back");
    let mut flows = Vec::new();
    let mut rho = 0.0f64;
    for o in 0..np {
        let share = shares(&m.v, &m.choice, o, m.beta, m.nu);
        let dest = m.choice.destinations(o);
        let me = m.choice.stay(o);
        for c in 0..CELLS {
            let stock = pre[o * CELLS + c];
            if stock == 0 {
                continue;
            }
            for (&d, &sh) in dest.iter().zip(&share) {
                let d = d as usize;
                if d == o {
                    continue;
                }
                let k = integer.remove(&(o, c, d)).unwrap_or(0);
                flows.push((o, c, d, k, m.mu_move * stock as f64 * sh));
            }
        }
        let entries = m.choice.others(o);
        let carry = &m.destination[entries];
        let big_r: f64 = carry.iter().sum();
        let leave = 1.0 - share[me];
        let w = (0..dest.len())
            .filter(|&j| j != me)
            .map(|j| share[j] / leave);
        for (r, w) in carry.iter().zip(w) {
            rho = rho.max((r - big_r * w).abs());
        }
    }
    assert!(integer.is_empty(), "every move has an exact flow");
    MigrationMonth { flows, secs, rho }
}

/// One month of settlement read back: per (province, class) the sync's integer and exact persons
/// after the rescale, and per (province, class of origin) the integer and exact departures, and
/// per (province, class) the integer and exact net change by moves. Asserts the reconstruction
/// reproduces the kernel's counts.
struct SettlementMonth {
    sync: Vec<(u64, f64)>,
    departures: Vec<(u64, f64)>,
    net: Vec<(i64, f64)>,
}

fn settle(s: &mut Settlement, totals: &[u64], wage: &[f64]) -> SettlementMonth {
    let np = s.n_provinces();
    let pre = s.persons.clone();
    s.sync_totals(totals);
    let mut sync = vec![(0, 0.0); np * N_CLASS];
    for (p, &total) in totals.iter().enumerate() {
        let i = p * N_CLASS..(p + 1) * N_CLASS;
        let sum: u64 = pre[i.clone()].iter().sum();
        assert_eq!(
            s.persons[i.clone()].iter().sum::<u64>(),
            total,
            "sync to the total"
        );
        for c in 0..N_CLASS {
            let k = p * N_CLASS + c;
            let exact = if sum == 0 {
                total as f64 / N_CLASS as f64
            } else {
                pre[k] as f64 * total as f64 / sum as f64
            };
            sync[k] = (s.persons[k], exact);
        }
    }

    let mid = s.persons.clone();
    let share: Vec<_> = (0..np).map(|p| s.shares(p, wage)).collect();
    let moves = s.step(wage);
    let mut departures = vec![(0, 0.0); np * N_CLASS];
    let mut net = vec![(0i64, 0.0); np * N_CLASS];
    for (p, share) in share.iter().enumerate() {
        for (o, share) in share.iter().enumerate() {
            let stock = mid[p * N_CLASS + o];
            for d in (0..N_CLASS).filter(|&d| d != o) {
                let k = moves[(p * N_CLASS + o) * N_CLASS + d];
                let exact = s.mu_move * stock as f64 * share[d];
                let (from, to) = (p * N_CLASS + o, p * N_CLASS + d);
                departures[from].0 += k;
                departures[from].1 += exact;
                net[from].0 -= k as i64;
                net[from].1 -= exact;
                net[to].0 += k as i64;
                net[to].1 += exact;
            }
        }
    }
    for (k, (&n, &(d, _))) in s.persons.iter().zip(&net).enumerate() {
        assert_eq!(
            n as i64,
            mid[k] as i64 + d,
            "settlement's moves read back at {k}"
        );
    }
    SettlementMonth {
        sync,
        departures,
        net,
    }
}

/// Years to run: `CETERIS_ROUNDING_YEARS`, else `default`.
fn years(default: u32) -> u32 {
    std::env::var("CETERIS_ROUNDING_YEARS")
        .ok()
        .map(|y| y.parse().expect("CETERIS_ROUNDING_YEARS is a whole number"))
        .unwrap_or(default)
}

/// Migration's figures over a run, against RFC 0562's limits (#1725), each a share of its
/// exact flow.
struct MigrationSummary {
    /// World departures: bias over exact.
    world: f64,
    /// The country of at least 100,000 persons at the start with the largest
    /// `|bias| / exact` of its departures, and that share.
    country: (String, f64),
    /// The (origin country, destination country) pair of at least 1,000 exact persons with
    /// the largest `|bias| / exact`, and that share.
    pair: (String, f64),
    /// The world's cross-border flows by (sex, education), bias over exact.
    by_sex_education: [f64; N_SEX * N_EDU],
    /// Largest `|R|` of an origin's departure total (its cells' carries summed, ADR 0938),
    /// largest `|departure carry|` of a cell and largest `|r_d - R w_d|` at a month's end.
    max_departure_carry: f64,
    max_cell_carry: f64,
    /// The largest gaps of the entrants of a level over a standard deviation of a fair draw
    /// ([`entry_gap`]): of a country, of a country's smaller half, of every smaller half.
    max_entry: [f64; 3],
    max_rho: f64,
    /// The migration step's mean time per tick, seconds.
    secs_per_tick: f64,
}

/// Countries enter the departure limit with at least this many persons at the start.
const LIMIT_COUNTRY_PERSONS: u64 = 100_000;
/// Country pairs enter the pair limit with at least this many exact persons over the run.
const LIMIT_PAIR_EXACT: f64 = 1_000.0;

/// The measurement on the pack at `dir` for `years` years; prints the tables and returns
/// migration's figures.
fn measure(dir: &Path, years: u32) -> MigrationSummary {
    let started = std::time::Instant::now();
    let pack = Pack::load(dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack_data(&pack, dir).unwrap();
    let (d, mut cohorts) = population(&inputs).expect("a pack with the population tables");
    let prog = d.education.clone().expect("education progression is on");
    let brass = d.mortality.clone().expect("mortality is on");
    let (np, nc) = (inputs.n_provinces(), inputs.n_countries());
    let country: Vec<usize> = (0..np).map(|p| inputs.country_of(p)).collect();
    let mut code = vec![String::new(); nc];
    for (p, &c) in country.iter().enumerate() {
        code[c].clone_from(&pack.provinces.country[inputs.provinces.pack[p] as usize]);
    }
    let start_persons: Vec<u64> = {
        let mut v = vec![0u64; nc];
        for (p, n) in cohorts.province_totals().into_iter().enumerate() {
            v[country[p]] += n;
        }
        v
    };
    let total0 = cohorts.total();
    println!(
        "pack {}: {np} provinces, {nc} countries, {total0} persons; {years} years ({} ticks)",
        dir.display(),
        12 * years
    );

    let at: Vec<(f64, f64)> = inputs
        .provinces
        .pack
        .iter()
        .map(|&p| {
            let p = p as usize;
            (pack.provinces.lon[p], pack.provinces.lat[p])
        })
        .collect();
    let cost: Vec<f64> = (0..np * np)
        .map(|k| {
            let (o, d) = (k / np, k % np);
            let km = great_circle_km(at[o].0, at[o].1, at[d].0, at[d].1);
            let border = f64::from(country[o] != country[d]) * MIGRATION.border;
            MIGRATION.per_log_km * libm::log(1.0 + km / MIGRATION.scale_km) + border
        })
        .collect();
    let choice = ChoiceSet::build(&cost, np, MIGRATION.destinations, &[]);
    drop(cost);
    let mut migration = Migration::new(choice, nc, MIGRATION.beta, MIGRATION.nu, MIGRATION.mu_move);
    migration.spread_carries(&cohorts);
    let wage = vec![1.0f64; np];

    let persons: Vec<u64> = cohorts
        .province_totals()
        .into_iter()
        .flat_map(|t| [t / 2, t / 4, t - t / 2 - t / 4])
        .collect();
    let mut settlement = Settlement::new(persons, vec![1e15; np * N_CLASS]);
    settlement.enabled = true;
    settlement.mu_move = SETTLEMENT.mu_move;
    settlement.agglomeration = SETTLEMENT.agglomeration;
    settlement.cost = vec![SETTLEMENT.cost; np];
    settlement.income = vec![SETTLEMENT.income; nc];
    let premia = settlement.premia(&vec![1.0; nc]);
    let class_wage: Vec<f64> = (0..np)
        .flat_map(|p| {
            let w = wage[p].max(WAGE_FLOOR);
            premia[country[p]].map(|r| w * libm::exp(r))
        })
        .collect();

    let mut prog_cells = vec![(0u64, 0.0); np * PROGRESS_BANDS.len() * N_SEX * (N_EDU - 1)];
    let mut entry_cells = vec![(0u64, 0.0); np * N_SEX * N_EDU];
    let mut mig_cells = vec![(0u64, 0.0); np * CELLS];
    // per (origin country, destination country, sex, education): integer and exact persons
    let mut groups = vec![(0u64, 0.0f64); nc * nc * N_SEX * N_EDU];
    let (mut mig_secs, mut max_rho, mut max_carry) = (0.0f64, 0.0f64, 0.0f64);
    let mut max_cell_carry = 0.0f64;
    let mut sync_cells = vec![(0.0f64, 0.0f64); np * N_CLASS];
    let mut dep_cells = vec![(0u64, 0.0); np * N_CLASS];
    let mut net_cells = vec![(0i64, 0.0); np * N_CLASS];
    // the first year's education bias valued at each level's annual death rate: the deaths it
    // adds to ADR 0898's 2000 CDR (ADR 0912's kernel year: education at tick 0, then mortality)
    let mut deaths_2000 = vec![0.0f64; nc];
    let (mut born, mut died) = (0u64, 0u64);
    let mut moved = cohorts.clone();
    let small = smaller_half(&cohorts.province_totals(), &country);
    let mut max_entry = [0.0f64; 3];

    for tick in 0..12 * years {
        let annual = |c: usize, a: usize, s: usize, e: usize| {
            1.0 - libm::exp(-brass.annual_rate(c, a, s, e))
        };
        if Cohorts::is_education_tick(tick) {
            let moves = year(&mut cohorts, &d, &prog, &country);
            for (acc, &(k, x)) in prog_cells.iter_mut().zip(&moves) {
                acc.0 += k;
                acc.1 += x;
            }
            if tick == 0 {
                for (p, &c) in country.iter().enumerate() {
                    for a in PROGRESS_BANDS {
                        for s in 0..N_SEX {
                            for k in 0..N_EDU - 1 {
                                let (n, x) = moves[prog_index(p, a, s, k)];
                                deaths_2000[c] +=
                                    (n as f64 - x) * (annual(c, a, s, k + 1) - annual(c, a, s, k));
                            }
                        }
                    }
                }
            }
        }
        let start = cohorts.clone();
        let before = cohorts.province_totals();
        let flows = d.month_with(&mut cohorts, &country, None);
        let entered = entries(&start, &cohorts, &d, &prog, &country);
        for (acc, &(k, x)) in entry_cells.iter_mut().zip(&entered) {
            acc.0 += k;
            acc.1 += x;
        }
        if [12, 24, 60, 120].contains(&(tick + 1)) {
            let whole = entry_gap(&entry_cells, |p| Some(country[p]));
            let half = entry_gap(&entry_cells, |p| small[p].then_some(country[p]));
            let pooled = entry_gap(&entry_cells, |p| small[p].then_some(0));
            for (i, (name, (ratio, c, e, gap))) in [
                ("a country", whole),
                ("a country's smaller half", half),
                ("every smaller half", pooled),
            ]
            .into_iter()
            .enumerate()
            {
                println!(
                    "entrants by month {}, {name}: largest gap {ratio:.3} of the square root of \
                     the expected or one person ({} level {e}, {gap:+.1})",
                    tick + 1,
                    if i == 2 { "all" } else { &code[c] }
                );
                max_entry[i] = max_entry[i].max(ratio);
            }
        }
        if tick < 12 {
            // an entrant of month `tick` is there for the months after it
            let left = f64::from(11 - tick) / 12.0;
            for (p, &c) in country.iter().enumerate() {
                for s in 0..N_SEX {
                    for e in 0..N_EDU {
                        let (n, x) = entered[entry_index(p, s, e)];
                        deaths_2000[c] += (n as f64 - x) * annual(c, ENTRY_BAND + 1, s, e) * left;
                    }
                }
            }
        }
        for (p, (&b, a)) in before.iter().zip(cohorts.province_totals()).enumerate() {
            assert_eq!(
                a + flows.deaths[p],
                b + flows.births[p],
                "province {p} changes by its births less its deaths"
            );
        }
        born += flows.total_births();
        died += flows.total_deaths();

        // the parked kernels act on their own copy, so the run path above stays as a run has it
        if Cohorts::is_education_tick(tick) {
            d.year_in(&mut moved, &country);
        }
        d.month_with(&mut moved, &country, None);
        let total = moved.total();
        let month = migrate(&mut moved, &mut migration, &wage, &country, tick);
        for &(o, c, dp, k, x) in &month.flows {
            let acc = &mut mig_cells[o * CELLS + c];
            acc.0 += k;
            acc.1 += x;
            let g = &mut groups
                [((country[o] * nc + country[dp]) * N_SEX + c / N_EDU % N_SEX) * N_EDU + c % N_EDU];
            g.0 += k;
            g.1 += x;
        }
        mig_secs += month.secs;
        max_rho = max_rho.max(month.rho);
        max_carry = migration
            .departure
            .chunks(CELLS)
            .fold(max_carry, |m, k| m.max(k.iter().sum::<f64>().abs()));
        max_cell_carry = migration
            .departure
            .iter()
            .fold(max_cell_carry, |m, &k| m.max(k.abs()));
        assert_eq!(moved.total(), total, "migration keeps the world total");

        let month = settle(&mut settlement, &moved.province_totals(), &class_wage);
        for (acc, &(k, x)) in sync_cells.iter_mut().zip(&month.sync) {
            acc.0 += k as f64 - x;
            acc.1 += x;
        }
        for (acc, &(k, x)) in dep_cells.iter_mut().zip(&month.departures) {
            acc.0 += k;
            acc.1 += x;
        }
        for (acc, &(k, x)) in net_cells.iter_mut().zip(&month.net) {
            acc.0 += k;
            acc.1 += x;
        }
    }
    assert_eq!(
        cohorts.total() + died,
        total0 + born,
        "the world changes by births less deaths"
    );
    let end = |cohorts: &Cohorts| {
        let mut v = vec![0u64; nc];
        for (p, n) in cohorts.province_totals().into_iter().enumerate() {
            v[country[p]] += n;
        }
        v
    };
    let (end_run, end_moved) = (end(&cohorts), end(&moved));
    let largest = (0..nc)
        .filter(|&c| start_persons[c] > 0)
        .map(|c| (end_moved[c] as f64 / end_run[c].max(1) as f64, c))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    println!(
        "run path: {born} births, {died} deaths, {} persons at the end; with migration, the \
         largest country against the run path {} at {:.3} times; {:.0} s",
        cohorts.total(),
        code[largest.1],
        largest.0,
        started.elapsed().as_secs_f64()
    );

    // per-country tallies, and the sum of each cell's absolute bias
    let fold = |cells: &[(u64, f64)], per: usize| {
        let mut t = vec![Tally::default(); nc];
        let mut abs = vec![0.0; nc];
        for (i, &(k, x)) in cells.iter().enumerate() {
            let c = country[i / per];
            t[c].add(k, x);
            abs[c] += (k as f64 - x).abs();
        }
        (t, abs)
    };
    let rows = |t: &[Tally], abs: &[f64], extra: &dyn Fn(usize) -> String| -> Vec<Row> {
        (0..nc)
            .filter(|&c| start_persons[c] > 0)
            .map(|c| Row {
                code: code[c].clone(),
                persons: start_persons[c],
                exact: t[c].exact,
                bias: t[c].bias(),
                cells: abs[c],
                extra: extra(c),
            })
            .collect()
    };

    let per_p = PROGRESS_BANDS.len() * N_SEX * (N_EDU - 1);
    let (t, abs) = fold(&prog_cells, per_p);
    let per_1000 = |c: usize| 1e3 * deaths_2000[c] / start_persons[c] as f64;
    table(
        "Education progression (bands 15-19 to 30-34, all moves k -> k + 1)",
        " 2000 CDR effect per 1000 (with entry) |",
        &rows(&t, &abs, &|c| format!(" {:+.2e} |", per_1000(c))),
    );
    let worst = (0..nc)
        .filter(|&c| start_persons[c] > 0)
        .max_by(|&a, &b| per_1000(a).abs().total_cmp(&per_1000(b).abs()))
        .unwrap();
    println!(
        "largest 2000 CDR effect of the education bias: {} {:+.2e} per 1000 (ADR 0898: 0.5)",
        code[worst],
        per_1000(worst)
    );

    // entry: the split sums to the outflow, so the bias is in the levels
    let mut levels = vec![[Tally::default(); N_EDU]; nc];
    let mut abs_e = vec![0.0; nc];
    for (i, &(k, x)) in entry_cells.iter().enumerate() {
        let c = country[i / (N_SEX * N_EDU)];
        levels[c][i % N_EDU].add(k, x);
        abs_e[c] += (k as f64 - x).abs();
    }
    for (c, l) in levels.iter().enumerate() {
        let integer: u64 = l.iter().map(|t| t.integer).sum();
        let exact: f64 = l.iter().map(|t| t.exact).sum();
        assert!(
            (integer as f64 - exact).abs() <= 1e-6 * exact.max(1.0),
            "{}: the entry split sums to its outflow",
            code[c]
        );
    }
    // the row's exact and bias are those of the entrants above level 0 (secondary or more is
    // levels 2 and 3; tertiary is 3); each level's bias follows
    let above: Vec<Tally> = levels
        .iter()
        .map(|l| {
            let mut t = Tally::default();
            for x in &l[1..] {
                t.add(x.integer, x.exact);
            }
            t
        })
        .collect();
    table(
        "Entry split of band 10-14 into 15-19 (row: entrants above level 0)",
        " bias L0 | L1 | L2 | L3 | L3 bias / exact |",
        &rows(&above, &abs_e, &|c| {
            let l = &levels[c];
            format!(
                " {:+.1} | {:+.1} | {:+.1} | {:+.1} | {:+.2}% |",
                l[0].bias(),
                l[1].bias(),
                l[2].bias(),
                l[3].bias(),
                100.0 * relative(l[3].bias(), l[3].exact)
            )
        }),
    );

    let (t, abs) = fold(&mig_cells, CELLS);
    let small: Vec<u64> = {
        let mut v = vec![0u64; nc];
        let below = 0.5 / MIGRATION.mu_move;
        for (p, n) in moved.counts().chunks(CELLS).enumerate() {
            v[country[p]] += n
                .iter()
                .filter(|&&x| x > 0 && (x as f64) < below)
                .sum::<u64>();
        }
        v
    };
    // the departure gap is the cells' end carries: those of cells the run emptied and the rest
    let (mut emptied, mut held) = (vec![0.0f64; nc], vec![0.0f64; nc]);
    for (i, &k) in migration.departure.iter().enumerate() {
        let c = country[i / CELLS];
        if moved.counts()[i] == 0 {
            emptied[c] += k;
        } else {
            held[c] += k;
        }
    }
    table(
        "Migration departures (RFCs 0562 and 0563; stand-in parameters; a parked kernel)",
        " end carries, emptied cells | end carries, other cells | persons in cells under 1 / \
         (2 mu_move) at the end |",
        &rows(&t, &abs, &|c| {
            format!(" {:+.1} | {:+.1} | {} |", emptied[c], held[c], small[c])
        }),
    );

    let world = {
        let (k, x) = mig_cells
            .iter()
            .fold((0u64, 0.0f64), |(a, b), &(k, x)| (a + k, b + x));
        relative(k as f64 - x, x)
    };
    let country_worst = (0..nc)
        .filter(|&c| start_persons[c] >= LIMIT_COUNTRY_PERSONS)
        .map(|c| (code[c].clone(), relative(t[c].bias(), t[c].exact)))
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()).then(b.0.cmp(&a.0)))
        .expect("a country of at least 100,000 persons");
    let mut pairs = vec![(0u64, 0.0f64); nc * nc];
    let mut by_sex_education = [(0u64, 0.0f64); N_SEX * N_EDU];
    for (i, &(k, x)) in groups.iter().enumerate() {
        let pair = i / (N_SEX * N_EDU);
        pairs[pair].0 += k;
        pairs[pair].1 += x;
        if pair / nc != pair % nc {
            by_sex_education[i % (N_SEX * N_EDU)].0 += k;
            by_sex_education[i % (N_SEX * N_EDU)].1 += x;
        }
    }
    let pair_worst = pairs
        .iter()
        .enumerate()
        .filter(|(_, p)| p.1 >= LIMIT_PAIR_EXACT)
        .map(|(i, &(k, x))| {
            (
                format!("{}->{}", code[i / nc], code[i % nc]),
                relative(k as f64 - x, x),
            )
        })
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()).then(b.0.cmp(&a.0)))
        .expect("a pair of at least 1,000 exact persons");
    let n_pairs = pairs.iter().filter(|p| p.1 >= LIMIT_PAIR_EXACT).count();
    let summary = MigrationSummary {
        world,
        country: country_worst,
        pair: pair_worst,
        by_sex_education: by_sex_education.map(|(k, x)| relative(k as f64 - x, x)),
        max_departure_carry: max_carry,
        max_cell_carry,
        max_entry,
        max_rho,
        secs_per_tick: mig_secs / f64::from(12 * years),
    };
    println!(
        "\n## Migration against RFC 0562 (#1725)\nworld departures {:+.5}%; worst country of at \
         least {LIMIT_COUNTRY_PERSONS} persons {} {:+.4}%; worst of {n_pairs} pairs of at least \
         {LIMIT_PAIR_EXACT} exact persons {} {:+.4}%; cross-border by (sex, education) %: {}; \
         max |origin departure carry| {:.4}; max |cell departure carry| {:.4}; max |r_d - R w_d| \
         {:.4}; migration step {:.1} ms a tick",
        100.0 * summary.world,
        summary.country.0,
        100.0 * summary.country.1,
        summary.pair.0,
        100.0 * summary.pair.1,
        summary
            .by_sex_education
            .iter()
            .map(|x| format!("{:+.4}", 100.0 * x))
            .collect::<Vec<_>>()
            .join(" "),
        summary.max_departure_carry,
        summary.max_cell_carry,
        summary.max_rho,
        1e3 * summary.secs_per_tick
    );

    let (t, abs) = fold(&dep_cells, N_CLASS);
    let city = |c: usize| -> (f64, f64) {
        (0..np)
            .filter(|&p| country[p] == c)
            .map(|p| {
                let (k, x) = net_cells[p * N_CLASS + N_CLASS - 1];
                (k as f64 - x, sync_cells[p * N_CLASS + N_CLASS - 1].0)
            })
            .fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y))
    };
    table(
        "Settlement class moves (stand-in parameters and class split; a parked kernel)",
        " city net bias, moves | city bias, sync |",
        &rows(&t, &abs, &|c| {
            let (moves, sync) = city(c);
            format!(" {moves:+.1} | {sync:+.1} |")
        }),
    );
    summary
}

#[test]
fn rounding_bias_on_the_ci_pack() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    let s = measure(&dir, years(CI_YEARS));
    assert!(s.max_departure_carry <= 0.5 + 1e-9);
}

/// RFC 0562's limits on migration (#1725), fixed by the RFC before this code ran: on the CI
/// pack over ten years at the stand-ins, world departures within 0.001% of their exact flow,
/// every country of at least 100,000 persons within 0.05%, every country pair of at least
/// 1,000 exact persons within 0.1%, and the world's cross-border flows by sex and education
/// within 0.05%. Every origin's departure carry, its cells' sum, stays within one half (ADRs
/// 0937, 0938; the cells' own carries are not clamped).
#[test]
#[ignore = "#1725: ten years on the CI pack, minutes; run with --release --ignored"]
fn migration_rounding_meets_its_limits_on_the_ci_pack() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    // the criterion is fixed at ten years (RFC 0562), so no override
    let s = measure(&dir, YEARS);
    assert!(s.max_departure_carry <= 0.5 + 1e-9);
    // RFC 0569 D3, fixed at ten years as well
    assert!(
        s.max_entry[0] <= 1.0 && s.max_entry[2] <= 1.0,
        "{:?}",
        s.max_entry
    );
    assert!(s.max_entry[1] <= 3.0, "{:?}", s.max_entry);
    assert!(s.world.abs() <= 1e-5, "world departures {:+e}", s.world);
    assert!(
        s.country.1.abs() <= 5e-4,
        "{} departures {:+e}",
        s.country.0,
        s.country.1
    );
    assert!(s.pair.1.abs() <= 1e-3, "pair {} {:+e}", s.pair.0, s.pair.1);
    for (g, x) in s.by_sex_education.iter().enumerate() {
        assert!(
            x.abs() <= 5e-4,
            "cross-border sex {} education {}: {x:+e}",
            g / N_EDU,
            g % N_EDU
        );
    }
}

#[test]
#[ignore = "#1698: owner-side on the full pack (CETERIS_PACK); prints the bias tables"]
fn rounding_bias_on_the_full_pack() {
    let dir = ceteris_geo::pack::default_dir();
    if !dir.join(ceteris_econ_io::population::COHORTS).exists() {
        eprintln!(
            "skipping: no econ_cohorts at {}; set CETERIS_PACK",
            dir.display()
        );
        return;
    }
    measure(&dir, years(YEARS));
}
