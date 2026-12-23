//! The rounding bias of the population flows that still round with no carry (#1698, found under
//! #1696; RFC 0555 carried the monthly deaths and births): a measurement, with no pass limit.
//!
//! Each flow is stepped as the kernel steps it and, beside it, its exact (real-valued) flow is
//! summed from the same pre-step counts, so the cumulative integer flow less the cumulative
//! exact flow is the bias rounding alone adds along the run's own path. The flows:
//!
//! - education progression on the ageing tick (`Cohorts::progress`, bands 15-19 to 30-34): per
//!   (province, band, sex) the three moves `k -> k + 1` rounded together by largest remainder;
//!   exact `N_k min(m_k f, 1)`. Integer moves are read back from the counts before and after.
//! - the entry split of band 10-14's outflow across levels on entry to 15-19
//!   (`Cohorts::age_entering`, ADR 0731): largest remainder of the integer outflow; exact the
//!   outflow times the level's share. The outflow and the split are read back by ageing clones
//!   with every entrant at level 0 (`Cohorts::age`) and at level 3.
//! - migration (`Migration::step`, system 227): per origin cell `round(mu_move N)` movers, then
//!   Hamilton over the destinations; exact `mu_move N mu_od`. Migration has no run path yet (a
//!   parked kernel, `specs/SWITCHES.md`) and no calibrated parameters, so it runs at stated
//!   stand-ins ([`MIGRATION`]).
//! - settlement (`Settlement::sync_totals` and `Settlement::step`, system 229): the rescale of
//!   each province's class split to its cohort total, and per class `round(mu_move N)` movers by
//!   Hamilton over the classes. Parked too, with no pack class split: stand-ins ([`SETTLEMENT`]).
//!
//! Engine code is not touched and no hash moves: every integer flow is read from public state,
//! and the reconstruction is asserted to reproduce the kernel's counts exactly, so a change to a
//! kernel fails here rather than being measured wrong. The deaths and births run alongside
//! (system 220 as built, with their carries) so the stocks age and die as in a run.
//!
//! `rounding_bias_on_the_ci_pack` runs on the committed CI pack for [`CI_YEARS`] years, which
//! keeps it to seconds; `rounding_bias_on_the_full_pack` is the same on the pack at
//! `CETERIS_PACK` (else `data/packs/2000`) for [`YEARS`], run owner-side. Both read
//! `CETERIS_ROUNDING_YEARS` in place of their default. Run with `--nocapture` to see the tables.

use std::path::{Path, PathBuf};

use ceteris_econ::inputs::EconInputs;
use ceteris_econ::migration::{ChoiceSet, Migration, MovingCost, flows, shares};
use ceteris_econ::pop::{
    CELLS, Cohorts, Demography, ENTRY_BAND, N_EDU, N_SEX, PROGRESS_BANDS, Progression,
};
use ceteris_econ::sections::population;
use ceteris_econ::settlement::{N_CLASS, Settlement, WAGE_FLOOR};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

/// Simulated years of the full-pack run: long enough for a yearly flow to round ten times.
const YEARS: u32 = 10;
/// Simulated years of the CI-pack run in the test suite: two ageing ticks and 24 months.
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
    cost: MovingCost,
    destinations: usize,
}

const MIGRATION: MigrationStandIn = MigrationStandIn {
    beta: 0.0,
    nu: 0.7,
    mu_move: 0.02,
    cost: MovingCost {
        per_log_km: 2.0,
        scale_km: 100.0,
        border: 3.0,
    },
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
    cost: [f64; N_CLASS * N_CLASS],
    income: f64,
}

const SETTLEMENT: SettlementStandIn = SettlementStandIn {
    mu_move: 0.05,
    agglomeration: [0.0, 0.05, 0.1],
    cost: [0.0, 0.1, 0.2, 0.1, 0.0, 0.1, 0.2, 0.1, 0.0],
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

/// Largest-remainder rounding as the kernels' `hamilton_into` does it, for reconstructing
/// settlement's gross class moves; checked against the kernel's counts every month.
fn hamilton(exact: &[f64], cap: u64) -> Vec<u64> {
    let mut out: Vec<u64> = exact
        .iter()
        .map(|&x| if x >= cap as f64 { cap } else { x as u64 })
        .collect();
    let floors: u64 = out.iter().sum();
    let total = (libm::round(exact.iter().sum::<f64>()) as u64).min(cap * exact.len() as u64);
    let mut left = total.saturating_sub(floors);
    let frac = |k: usize| exact[k] - libm::floor(exact[k]);
    let mut order: Vec<usize> = (0..exact.len()).collect();
    order.sort_by(|&i, &j| frac(j).total_cmp(&frac(i)).then(i.cmp(&j)));
    for k in order {
        if left == 0 {
            break;
        }
        if out[k] < cap {
            out[k] += 1;
            left -= 1;
        }
    }
    out
}

/// Each province's progression and entry flows of one ageing tick, cohort counts read back.
struct Year {
    /// Per (province, band in [`PROGRESS_BANDS`], sex, move k -> k + 1): integer and exact.
    progression: Vec<(u64, f64)>,
    /// Per (province, sex, level entered): integer and exact.
    entry: Vec<(u64, f64)>,
}

fn prog_index(p: usize, a: usize, s: usize, k: usize) -> usize {
    ((p * PROGRESS_BANDS.len() + (a - PROGRESS_BANDS.start)) * N_SEX + s) * (N_EDU - 1) + k
}

fn entry_index(p: usize, s: usize, e: usize) -> usize {
    (p * N_SEX + s) * N_EDU + e
}

/// System 223's education and ageing on `cohorts` (`Demography::year_in`), with its flows read
/// back: progression from the counts before and after `Cohorts::progress`, the entry split by
/// ageing clones. Asserts the step equals `year_in` and that the read-back flows conserve.
fn year(cohorts: &mut Cohorts, d: &Demography, prog: &Progression, country: &[usize]) -> Year {
    let np = cohorts.n_provinces();
    let mut reference = cohorts.clone();
    d.year_in(&mut reference, country);

    let before = cohorts.clone();
    cohorts.progress(prog, country);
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

    let entry_split: Vec<_> = country.iter().map(|&c| prog.entry(c)).collect();
    let mut level0 = cohorts.clone();
    level0.age();
    let mut level3 = cohorts.clone();
    let top: Vec<[[f64; N_EDU]; N_SEX]> = vec![[[0.0, 0.0, 0.0, 1.0]; N_SEX]; np];
    level3.age_entering(Some(&top));
    cohorts.age_entering(Some(&entry_split));
    assert!(
        *cohorts == reference,
        "progression then ageing is system 223's year"
    );
    let b = ENTRY_BAND + 1;
    let mut entry = vec![(0, 0.0); np * N_SEX * N_EDU];
    for (p, split) in entry_split.iter().enumerate() {
        for (s, shares) in split.iter().enumerate() {
            let moved = level3.get(p, b, s, N_EDU - 1) - level0.get(p, b, s, N_EDU - 1);
            let above: Vec<u64> = (1..N_EDU)
                .map(|e| cohorts.get(p, b, s, e) - level0.get(p, b, s, e))
                .collect();
            let k0 = moved - above.iter().sum::<u64>();
            assert_eq!(
                cohorts.get(p, b, s, 0) + moved,
                level0.get(p, b, s, 0) + k0,
                "the split sums to the outflow"
            );
            for e in 0..N_EDU {
                let k = if e == 0 { k0 } else { above[e - 1] };
                entry[entry_index(p, s, e)] = (k, moved as f64 * shares[e]);
            }
        }
    }
    Year { progression, entry }
}

/// One month of migration with its moves read back; asserts they reproduce the kernel's counts.
/// Returns per (origin province, cell) the integer and exact departures, and the bias of the
/// cell's reconsidering movers, `round(mu_move N) - mu_move N`, stayers included.
fn migrate(
    cohorts: &mut Cohorts,
    m: &mut Migration,
    wage: &[f64],
    country: &[usize],
    tick: u32,
) -> Vec<(u64, f64, f64)> {
    let pre = cohorts.counts().to_vec();
    let net = m.step(cohorts, wage, country, tick);
    let np = cohorts.n_provinces();
    let mut next = pre.clone();
    let mut moved_net = vec![0i64; np];
    let mut out = vec![(0, 0.0, 0.0); pre.len()];
    for o in 0..np {
        let share = shares(&m.v, &m.choice, o, m.beta, m.nu);
        let dest = m.choice.destinations(o);
        for c in 0..CELLS {
            let stock = pre[o * CELLS + c];
            if stock == 0 {
                continue;
            }
            let f = flows(stock, m.mu_move, &share);
            let mut gone = 0;
            let mut exact = 0.0;
            for ((&d, &k), &sh) in dest.iter().zip(&f).zip(&share) {
                let d = d as usize;
                if d == o {
                    continue;
                }
                exact += m.mu_move * stock as f64 * sh;
                gone += k;
                next[o * CELLS + c] -= k;
                next[d * CELLS + c] += k;
                moved_net[o] -= k as i64;
                moved_net[d] += k as i64;
            }
            let movers = m.mu_move * stock as f64;
            out[o * CELLS + c] = (gone, exact, libm::round(movers) - movers);
        }
    }
    assert_eq!(net, moved_net, "migration's net arrivals read back");
    assert_eq!(cohorts.counts(), &next[..], "migration's moves read back");
    out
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
            let exact = if sum == total {
                pre[k] as f64
            } else if sum == 0 {
                total as f64 / N_CLASS as f64
            } else {
                pre[k] as f64 * total as f64 / sum as f64
            };
            sync[k] = (s.persons[k], exact);
        }
    }

    let mid = s.persons.clone();
    s.step(wage);
    let mut departures = vec![(0, 0.0); np * N_CLASS];
    let mut net = vec![(0i64, 0.0); np * N_CLASS];
    for p in 0..np {
        let u: Vec<f64> = (0..N_CLASS)
            .map(|c| {
                let i = p * N_CLASS + c;
                let n = mid[i] as f64;
                libm::log(wage[i].max(WAGE_FLOOR))
                    + s.amenity[i]
                    + s.agglomeration[c] * libm::log(n + 1.0)
                    - s.congestion * n / s.housing[i].max(1.0)
            })
            .collect();
        for o in 0..N_CLASS {
            let stock = mid[p * N_CLASS + o];
            let movers = libm::round(s.mu_move * stock as f64) as u64;
            let v: Vec<f64> = (0..N_CLASS)
                .map(|d| (u[d] - s.cost[o * N_CLASS + d]) / s.nu)
                .collect();
            let max = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let z: f64 = v.iter().map(|&x| libm::exp(x - max)).sum();
            let share: Vec<f64> = v.iter().map(|&x| libm::exp(x - max) / z).collect();
            let exact_int: Vec<f64> = share.iter().map(|&x| x * movers as f64).collect();
            let flow = hamilton(&exact_int, movers);
            for d in (0..N_CLASS).filter(|&d| d != o) {
                let exact = s.mu_move * stock as f64 * share[d];
                let (from, to) = (p * N_CLASS + o, p * N_CLASS + d);
                departures[from].0 += flow[d];
                departures[from].1 += exact;
                net[from].0 -= flow[d] as i64;
                net[from].1 -= exact;
                net[to].0 += flow[d] as i64;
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

/// The measurement on the pack at `dir` for `years` years; prints the tables.
fn measure(dir: &Path, years: u32) {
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

    let cost = MIGRATION.cost.from_pack(&pack.provinces, &inputs.provinces);
    let choice = ChoiceSet::build(&cost, np, MIGRATION.destinations, &[]);
    drop(cost);
    let mut migration = Migration::new(choice, nc, MIGRATION.beta, MIGRATION.nu, MIGRATION.mu_move);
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
    settlement.cost = SETTLEMENT.cost;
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
    let mut movers_bias = vec![0.0f64; nc];
    let mut sync_cells = vec![(0.0f64, 0.0f64); np * N_CLASS];
    let mut dep_cells = vec![(0u64, 0.0); np * N_CLASS];
    let mut net_cells = vec![(0i64, 0.0); np * N_CLASS];
    // the first year's education bias valued at each level's annual death rate: the deaths it
    // adds to ADR 0898's 2000 CDR (ADR 0912's kernel year: education at tick 0, then mortality)
    let mut deaths_2000 = vec![0.0f64; nc];
    let (mut born, mut died) = (0u64, 0u64);
    let mut moved = cohorts.clone();

    for tick in 0..12 * years {
        if Cohorts::is_ageing_tick(tick) {
            let y = year(&mut cohorts, &d, &prog, &country);
            for (acc, &(k, x)) in prog_cells.iter_mut().zip(&y.progression) {
                acc.0 += k;
                acc.1 += x;
            }
            for (acc, &(k, x)) in entry_cells.iter_mut().zip(&y.entry) {
                acc.0 += k;
                acc.1 += x;
            }
            if tick == 0 {
                let annual = |c: usize, a: usize, s: usize, e: usize| {
                    1.0 - libm::pow(1.0 - brass.monthly_q(c, a, s, e), 12.0)
                };
                for (p, &c) in country.iter().enumerate() {
                    for a in PROGRESS_BANDS {
                        for s in 0..N_SEX {
                            for k in 0..N_EDU - 1 {
                                let (n, x) = y.progression[prog_index(p, a, s, k)];
                                deaths_2000[c] +=
                                    (n as f64 - x) * (annual(c, a, s, k + 1) - annual(c, a, s, k));
                            }
                        }
                    }
                    for s in 0..N_SEX {
                        for e in 0..N_EDU {
                            let (n, x) = y.entry[entry_index(p, s, e)];
                            deaths_2000[c] += (n as f64 - x) * annual(c, ENTRY_BAND + 1, s, e);
                        }
                    }
                }
            }
        }
        let before = cohorts.province_totals();
        let flows = d.month_with(&mut cohorts, &country, None);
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
        if Cohorts::is_ageing_tick(tick) {
            d.year_in(&mut moved, &country);
        }
        d.month_with(&mut moved, &country, None);
        let total = moved.total();
        let moves = migrate(&mut moved, &mut migration, &wage, &country, tick);
        for (i, (acc, &(k, x, r))) in mig_cells.iter_mut().zip(&moves).enumerate() {
            acc.0 += k;
            acc.1 += x;
            movers_bias[country[i / CELLS]] += r;
        }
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
    table(
        "Migration departures (stand-in parameters; a parked kernel)",
        " movers bias, round(mu_move N) | persons in cells under 1 / (2 mu_move) at the end |",
        &rows(&t, &abs, &|c| {
            format!(" {:+.1} | {} |", movers_bias[c], small[c])
        }),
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
}

#[test]
fn rounding_bias_on_the_ci_pack() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    measure(&dir, years(CI_YEARS));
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
