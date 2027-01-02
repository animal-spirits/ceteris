//! RFC 0373 switch-on tests: each model section can be turned on from a run by a tick-0
//! module-switch edit `section.<name>` (ADR 0417), built from the CI pack (ADR 0418), and moves
//! the economy (ADR 0419: a state-hash change alone does not count, since an on section adds
//! snapshot bytes). A section that has not landed fails at the edit (unknown target) and stays
//! ignored; landing removes the `ignore`, and may replace the market observable with a sharper
//! one where the section does not feed back into the real economy. Needs
//! `CETERIS_PACK` set to the calibrated CI pack (`scripts/pack-ci.sh`); run with `--release`.

#[path = "common/data.rs"]
mod data;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ceteris_calibrate::{benchmark, shock};
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::banks::MINIMUM;
use ceteris_econ::edit::{EditError, apply_edit};
use ceteris_econ::fiscal::{Budget, CORPORATE, EXCISES, PAYROLL, PERSONAL_INCOME, VAT};
use ceteris_econ::fixture::{made_up_government, united_states_banks};
use ceteris_econ::migration::IRREGULAR;
use ceteris_econ::migration_start::{Migrants, Pair};
use ceteris_econ::params::EconParams;
use ceteris_econ::pop::{Cohorts, WORKING_BANDS};
use ceteris_econ::segments::SkillStart;
use ceteris_econ::settlement_start::SettlementStart;
use ceteris_econ::systems::{SEED, output_and_potential, schedule};
use ceteris_econ::world::{EconWorld, MINOR_PER_UNIT};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use ceteris_trade::market::Markets;

const TICKS: u32 = 24;
const STORAGE_TICKS: u32 = 36;

fn switch(target: &str) -> Edit {
    Edit {
        tick: 0,
        source: EditSource::Cli,
        god: false,
        kind: EditKind::Switch,
        target: target.to_string(),
        value: 1.0,
        op: EditOp::Set,
        query: None,
    }
}

fn markets_after(world: EconWorld) -> (Vec<f64>, Vec<f64>) {
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..TICKS {
        sim.step().expect("invariants hold");
    }
    let m = &sim.world().markets;
    (m.price.clone(), m.supply.clone())
}

/// Switches `targets` on in order (a section's prerequisites first) and requires prices or
/// quantities after `TICKS` ticks to differ from the run with every section off.
fn switch_on_moves_the_economy(targets: &[&str]) {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let off = markets_after(benchmark::world(&pack, &[], None).unwrap());
    let mut world = benchmark::world(&pack, &[], None).unwrap();
    for t in targets {
        apply_edit(&mut world, &switch(t)).unwrap_or_else(|e| panic!("{t}: {e}"));
    }
    let on = markets_after(world);
    assert_ne!(
        on, off,
        "{targets:?} on leaves prices and quantities unchanged"
    );
}

/// Monetary policy (system 230) sets rates and leaves the real economy as it is, so its behaviour
/// is the rule's response: every country gets a rate, and rates move off r* + pi* with inflation
/// and the employment gap.
#[test]
fn monetary_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let mut world = benchmark::world(&pack, &[], None).unwrap();
    let nc = world.inputs().n_countries();
    apply_edit(&mut world, &switch("section.monetary")).unwrap();
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..TICKS {
        sim.step().expect("invariants hold");
    }
    let m = sim
        .world()
        .monetary
        .as_ref()
        .expect("section.monetary is on");
    assert_eq!(m.rates.len(), nc);
    assert!(m.rates.iter().all(|r| r.is_finite() && *r >= 0.0));
    assert!(
        m.rates.iter().any(|&r| r != 0.04),
        "every rate still at r* + pi*"
    );
}

/// The rational-expectations storage switch (RFC 0419) is built with the world, whose block
/// limits are calibrated under it (D7), so it needs the CI pack calibrated with `--re-storage`,
/// `CETERIS_PACK_RE` (`scripts/pack-ci-re.sh`). Its behaviour:
/// speculators carry with availability, so under border x2, which raises the stored goods' supply
/// above base, their stocks rise above base. With the switch off (the pack calibrated with
/// `--storage`) the adaptive rule draws them down: at tick 36 stocks 0.973 of base against 1.127
/// with the switch, supply 1.090 and 1.094 (#962). A pack calibrated without the switch refuses it.
#[test]
fn re_storage_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK_RE", "the CI pack calibrated under the switch") else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("border 2\n", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    let mut world = benchmark::world(&pack, &shocks, None).unwrap();
    apply_edit(&mut world, &switch("section.re_storage")).unwrap();
    let trade = world.trade().clone();
    assert!(trade.re_storage.is_some());
    let stored = |m: &Markets| -> Vec<usize> {
        (0..m.price.len())
            .filter(|&i| m.active[i] && trade.stores(i % m.n_goods()))
            .collect()
    };
    let mut sim = Sim::new(world, schedule(), SEED);
    let base = sim.world().markets.clone();
    let cells = stored(&base);
    assert!(!cells.is_empty());
    for _ in 0..STORAGE_TICKS {
        sim.step().expect("invariants hold");
    }
    let m = &sim.world().markets;
    let ratio = |now: &[f64], then: &[f64]| {
        cells.iter().map(|&i| now[i]).sum::<f64>() / cells.iter().map(|&i| then[i]).sum::<f64>()
    };
    let (supply, stock) = (
        ratio(&m.supply, &base.supply),
        ratio(&m.inventory, &base.inventory),
    );
    eprintln!(
        "border x2, tick {STORAGE_TICKS}: stored goods' supply {supply:.4}, stock {stock:.4} of base"
    );
    assert!(supply > 1.0, "supply {supply:.4} of base");
    assert!(
        stock > 1.0,
        "stock {stock:.4} of base with supply {supply:.4}"
    );

    if let Some(off) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) {
        let mut world = benchmark::world(&off, &[], None).unwrap();
        assert_eq!(
            apply_edit(&mut world, &switch("section.re_storage")),
            Err(EditError::NotCalibratedUnder("section.re_storage".into()))
        );
    }
}

/// Least-iceberg legs per good (ADR 0279) are part of the calibrated state: the static digest
/// encodes them, so the switch needs the CI pack calibrated with `--iceberg-paths`,
/// `CETERIS_PACK_ICEBERG` (`scripts/pack-ci-iceberg.sh`), whose world is built on them. Its
/// behaviour: some traded good's legs are not the freight legs (a good with a time cost leaves
/// the least-freight path where a quicker one costs less in full). A pack calibrated on freight
/// legs has none and refuses the switch.
#[test]
fn iceberg_paths_switch_on() {
    let Some(pack) = data::dir(
        "CETERIS_PACK_ICEBERG",
        "the CI pack calibrated on iceberg legs",
    ) else {
        return;
    };
    let mut world = benchmark::world(&pack, &[], None).unwrap();
    apply_edit(&mut world, &switch("section.iceberg_paths")).unwrap();
    let net = &world.inputs().network;
    let legs = net
        .good_legs
        .as_ref()
        .expect("a world on least-iceberg legs");
    let freight = (&net.domestic, &net.access, &net.crossings);
    let moved: Vec<usize> = (0..legs.set.len())
        .filter(|&g| {
            let s = &legs.sets[usize::from(legs.set[g])];
            (&s.domestic, &s.access, &s.crossings) != freight
        })
        .collect();
    eprintln!(
        "{} leg sets for {} traded goods; goods off the freight legs: {moved:?}",
        legs.sets.len(),
        legs.set.len()
    );
    assert!(!moved.is_empty(), "every good on the freight legs");

    if let Some(off) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) {
        let mut world = benchmark::world(&off, &[], None).unwrap();
        assert!(world.inputs().network.good_legs.is_none());
        assert_eq!(
            apply_edit(&mut world, &switch("section.iceberg_paths")),
            Err(EditError::NotCalibratedUnder(
                "section.iceberg_paths".into()
            ))
        );
    }
}

macro_rules! section_test {
    ($name:ident, $issue:literal, [$($t:literal),+]) => {
        #[test]
        #[ignore = concat!("RFC 0373: unknown switch target at main; remove when the section lands (", $issue, ")")]
        fn $name() {
            switch_on_moves_the_economy(&[$($t),+]);
        }
    };
}

/// The labour market by skill (RFC 0584): with the wages of both groups clearing, as many of each
/// work as without the split and output holds. The CI pack has no skill tables yet (#949), so
/// without them the switch is refused by name and the run starts from made-up ones.
#[test]
fn skills_switch_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let mut world = benchmark::world(&pack, &[], None).unwrap();
    if world.inputs().skills.is_none() {
        assert!(matches!(
            apply_edit(&mut world, &switch("section.skills")),
            Err(EditError::NoTable { .. })
        ));
        let (nc, ng) = (world.inputs().n_countries(), world.inputs().n_goods());
        let mut inputs = world.inputs().clone();
        inputs.skills = Some(Arc::new(SkillStart {
            premium: vec![1.8; nc],
            pay_share: (0..nc * ng).map(|x| 0.1 + 0.04 * (x % ng) as f64).collect(),
        }));
        world = EconWorld::new(
            Arc::new(inputs),
            world.params().clone(),
            world.trade().clone(),
        );
    }
    apply_edit(&mut world, &switch("section.skills")).unwrap();
    let employed = |w: &EconWorld| w.employed.iter().sum::<f64>();
    let (before, output) = (employed(&world), output_and_potential(&world).0);
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..TICKS {
        sim.step().expect("invariants hold");
    }
    let w = sim.world();
    assert!((employed(w) / before - 1.0).abs() < 1e-3);
    for (now, then) in output_and_potential(w).0.iter().zip(output) {
        assert!((now / then - 1.0).abs() < 1e-3, "{now} of {then}");
    }
}

/// The labour market by sector (system 225, RFC 0584), which needs no table. Its workers change
/// sector slowly, so it runs on the default settings, not the benchmark's frictionless ones.
#[test]
fn sector_switching_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let start = || {
        let mut w = benchmark::world(&pack, &[], None).unwrap();
        w.set_params(EconParams {
            drift: false,
            ..EconParams::default()
        });
        w
    };
    let mut world = start();
    apply_edit(&mut world, &switch("section.sector_switching")).unwrap();
    // nobody moves at the steady state, so a demand shift shows the sectors at work
    let shift = |w: &mut EconWorld| {
        for c in 0..w.inputs().n_countries() {
            let shift = Edit {
                kind: EditKind::Param,
                op: EditOp::Mul,
                value: 0.8,
                ..switch(&format!("econ.alpha.{c}.4"))
            };
            apply_edit(w, &shift).unwrap();
        }
    };
    let mut off = start();
    shift(&mut off);
    shift(&mut world);
    assert_ne!(markets_after(world), markets_after(off));
}
/// The currency layer from the pack's `econ_currencies` table (ADRs 0525 to 0527) and the rate
/// rule on it: rates move currencies' external positions into province prices.
#[test]
fn fx_switches_on() {
    switch_on_moves_the_economy(&["section.currencies", "section.fx"]);
}
/// Capital with structures and equipment (ADR 0204, RFC 0449): enterprises buy their
/// pipelines' goods and production reads the capital stock.
#[test]
fn capital_switches_on() {
    switch_on_moves_the_economy(&["section.capital"]);
}

/// The data-state drift of capital on against off over ten years, printed for the record
/// (#534; a measurement, not a criterion): real output, the posted price sum and the capital
/// stock against switch-on, every year.
#[test]
#[ignore = "measurement: run by hand with --nocapture on the calibrated CI pack (#534)"]
fn capital_drift_is_measured() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let mut off = Sim::new(
        benchmark::world(&pack, &[], None).unwrap(),
        schedule(),
        SEED,
    );
    let mut world = benchmark::world(&pack, &[], None).unwrap();
    apply_edit(&mut world, &switch("section.capital")).unwrap();
    let k = |w: &EconWorld| {
        let c = w.capital.as_ref().unwrap();
        (0..c.pipelines.len() / c.classes)
            .map(|e| c.capital_of(e))
            .sum::<f64>()
    };
    let k0 = k(&world);
    let mut on = Sim::new(world, schedule(), SEED);
    let y = |w: &EconWorld| w.output.iter().sum::<f64>();
    let p = |w: &EconWorld| {
        w.markets
            .price
            .iter()
            .filter(|x| x.is_finite())
            .sum::<f64>()
    };
    for t in 1..=120u32 {
        off.step().expect("invariants hold");
        on.step().expect("invariants hold");
        if t <= 3 || t % 12 == 0 {
            let (a, b) = (off.world(), on.world());
            eprintln!(
                "tick {t}: output on/off {:.5}, price sum on/off {:.5}, K/K0 {:.5}",
                y(b) / y(a),
                p(b) / p(a),
                k(b) / k0
            );
        }
    }
}
/// Population (systems 223 and 220) from the pack's tables (#729). Its cohorts start at the pack's counts; mortality and education progression run at each
/// country's rows (#1653) and fertility at its country's; persons are conserved per province at
/// every tick (the run's own check), and births outnumber deaths (2000's world: WPP's crude
/// birth rate is over twice its death rate). They feed the labour market (RFC 0583): after two years
/// each country's labour force has moved with its persons of working age, within a hundredth,
/// and where it has grown the most against the run without them, more is made at a lower wage.
#[test]
fn population_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let off = benchmark::world(&pack, &[], None).unwrap();
    let mut world = off.clone();
    apply_edit(&mut world, &switch("section.population")).unwrap();
    let tables = world
        .inputs()
        .population
        .clone()
        .expect("the pack's tables");
    let (_, start) = world.pop.clone().expect("section.population is on");
    // the tables hold ages 0 to 4 in one band, the kernel the first year of life apart
    let province = start.counts().len() / start.n_provinces();
    let (cells, old) = (province / 22, province / 22 * 2);
    let merged: Vec<u64> = (start.counts().chunks(province))
        .flat_map(|n| {
            let young = (0..cells).map(|k| n[k] + n[cells + k]);
            young.chain(n[old..].iter().copied()).collect::<Vec<_>>()
        })
        .collect();
    assert!(merged == tables.cohorts, "other people than the tables'");
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..TICKS {
        sim.step().expect("invariants hold");
    }
    let (_, end) = sim.world().pop.as_ref().unwrap();
    let (before, after) = (start.total(), end.total());
    eprintln!("persons after {TICKS} ticks: {after} from {before}");
    assert!(after > before, "deaths at least births in {TICKS} ticks");

    let mut still = Sim::new(off, schedule(), SEED);
    assert_eq!(TICKS, 24);
    let open = sim.world().pop.as_ref().unwrap().1.clone();
    for _ in 0..25 {
        still.step().expect("invariants hold");
    }
    sim.step().expect("invariants hold");
    let nc = sim.world().inputs().n_countries();
    let country = |w: &EconWorld, i: usize| w.inputs().country_of(i);
    let workers = |c: &Cohorts| {
        let mut n = vec![0.0; nc];
        for i in 0..c.n_provinces() {
            n[country(sim.world(), i)] += c.in_bands(i, WORKING_BANDS) as f64;
        }
        n
    };
    // labour force, wage and value added of each country
    let read = |w: &EconWorld| {
        let mut out = vec![[0.0; 3]; nc];
        let mut work = vec![0.0; nc];
        for i in 0..w.inputs().n_provinces() {
            let c = country(w, i);
            let l: f64 = w.employment[w.layout().enterprises(i)].iter().sum();
            out[c][0] += w.people.labour_force[w.layout().pops(i)]
                .iter()
                .sum::<f64>();
            out[c][1] += w.wage[i] * l;
            work[c] += l;
        }
        let (output, _) = output_and_potential(w);
        for c in 0..nc {
            out[c][1] /= work[c];
            out[c][2] = output[c];
        }
        out
    };
    let (on, off) = (read(sim.world()), read(still.world()));
    let (then, now) = (workers(&start), workers(&open));
    let ratio = |c: usize, k: usize| on[c][k] / off[c][k] - 1.0;
    let mut order: Vec<usize> = (0..nc).collect();
    order.sort_by(|&a, &b| ratio(a, 0).total_cmp(&ratio(b, 0)));
    for &c in &order {
        let [people, wage, output] = [0, 1, 2].map(|k| 100.0 * ratio(c, k));
        eprintln!(
            "country {c}: labour force {people:+.2}%, wage {wage:+.2}%, output {output:+.2}%"
        );
        let persons = now[c] / then[c] - 1.0;
        assert!(
            (ratio(c, 0) - persons).abs() < 0.01,
            "country {c}: labour force {people}% for persons {persons}"
        );
    }
    let fastest = &order[nc - nc / 4..];
    let mean = |k: usize| fastest.iter().map(|&c| ratio(c, k)).sum::<f64>();
    assert!(mean(0) > 0.0 && mean(1) < 0.0 && mean(2) > 0.0);
}
/// Persons of each run province in the pack's cohorts.
fn persons(world: &EconWorld) -> Vec<f64> {
    let cohorts = &world.inputs().population.as_ref().unwrap().cohorts;
    let np = world.inputs().n_provinces();
    cohorts
        .chunks(cohorts.len() / np)
        .map(|c| c.iter().sum::<u64>() as f64)
        .collect()
}

/// `world` with the pack's migrants, or made-up ones where it has none (#949): each country's
/// persons move to another province at 1% a year and to other countries at 0.1%, spread over them
/// by their persons.
fn with_moves(pack: &Path, world: EconWorld) -> EconWorld {
    if world.inputs().migrants.is_some() {
        return world;
    }
    let nc = world.inputs().n_countries();
    let mut people = vec![0.0; nc];
    for (p, n) in persons(&world).into_iter().enumerate() {
        people[world.inputs().country_of(p)] += n;
    }
    let all: f64 = people.iter().sum();
    let pairs = (0..nc * nc).map(|k| {
        let (origin, destination) = (k / nc, k % nc);
        let (stock, rate) = if origin == destination {
            (0.0, 0.01)
        } else {
            let to = people[destination] / (all - people[origin]);
            (0.03 * to * people[origin], 0.001 * to)
        };
        Pair {
            origin,
            destination,
            stock,
            flow: rate * people[origin],
        }
    });
    let pairs = pairs.collect();
    let geo = Pack::load(pack, &TransportParams::default())
        .unwrap()
        .provinces;
    let mut inputs = world.inputs().clone();
    let at = inputs.provinces.pack.iter().map(|&p| {
        let p = p as usize;
        [geo.lon[p], geo.lat[p]]
    });
    inputs.migrants = Some(Arc::new(Migrants {
        pairs,
        at: at.collect(),
    }));
    EconWorld::new(
        Arc::new(inputs),
        world.params().clone(),
        world.trade().clone(),
    )
}

/// Migration (system 227) from `econ_migrants` (RFC 0580). Labour supply does not read the
/// cohorts yet (#1293), so its behaviour is the moves: a year of them brings each country the
/// arrivals its table counts. The CI pack has no table yet (#949), so without one the switch is
/// refused by name and the run starts from a made-up one ([`with_moves`]).
#[test]
fn migration_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let world = benchmark::world(&pack, &[], None).unwrap();
    assert!(matches!(
        apply_edit(&mut world.clone(), &switch("section.migration")),
        Err(EditError::NoTable { .. } | EditError::NeedsSection { .. })
    ));
    let nc = world.inputs().n_countries();
    let mut world = with_moves(&pack, world);
    for section in ["section.population", "section.migration"] {
        apply_edit(&mut world, &switch(section)).unwrap();
    }
    let mut expected = world.clone();
    apply_edit(&mut expected, &switch("section.expected_wages")).unwrap();
    for world in [world, expected] {
        brings_who_the_table_counts(world, nc);
    }
}

/// A year of moves in `world` brings each of its `nc` countries its table's arrivals within a tenth.
fn brings_who_the_table_counts(world: EconWorld, nc: usize) {
    let table = world.inputs().migrants.clone().unwrap();
    let start = world.migration.as_ref().unwrap().diaspora.clone();
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..12 {
        sim.step().expect("invariants hold");
    }
    let end = &sim.world().migration.as_ref().unwrap().diaspora;
    for d in 0..nc {
        let of = |v: &[u64]| (0..nc).map(|o| v[o * nc + d]).sum::<u64>();
        let arrived = (of(end) - of(&start)) as f64;
        let due: f64 = table
            .pairs
            .iter()
            .filter(|p| p.destination == d && p.origin != d)
            .map(|p| p.flow)
            .sum();
        eprintln!("country {d}: {arrived} arrivals in a year, {due:.0} in the table");
        assert!((arrived - due).abs() < 0.1 * due + 100.0);
    }
}
/// The country that takes in most people caps them at half of what its table counts (RFC 0725): in the year after, it lets in no
/// more than that, and the share of those turned away who come all the same is P170. Where the odds of moving there double, twice
/// as many apply.
#[test]
fn a_cap_halves_who_comes_in() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let world = benchmark::world(&pack, &[], None).unwrap();
    let nc = world.inputs().n_countries();
    let mut world = with_moves(&pack, world);
    for section in ["section.population", "section.migration"] {
        apply_edit(&mut world, &switch(section)).unwrap();
    }
    let table = world.inputs().migrants.clone().unwrap();
    let due = |d: usize| -> f64 {
        (table.pairs.iter())
            .filter(|p| p.destination == d && p.origin != d)
            .map(|p| p.flow)
            .sum()
    };
    let into = (0..nc).max_by(|&a, &b| due(a).total_cmp(&due(b))).unwrap();
    let cap = (due(into) / 2.0).round();
    // who came, and who of them was let in
    let year = |policy: &[(String, EditOp, f64)]| {
        let mut w = world.clone();
        for (target, op, value) in policy {
            let edit = Edit {
                kind: EditKind::Policy,
                op: *op,
                value: *value,
                ..switch(target)
            };
            apply_edit(&mut w, &edit).unwrap();
        }
        let settled = |w: &EconWorld| -> u64 {
            let m = w.migration.as_ref().unwrap();
            (0..nc).map(|o| m.diaspora[o * nc + into]).sum()
        };
        let start = settled(&w);
        let mut sim = Sim::new(w, schedule(), SEED);
        for _ in 0..12 {
            sim.step().expect("invariants hold");
        }
        let w = sim.world();
        let let_in = w.migration.as_ref().unwrap().accounts[into].used;
        ((settled(w) - start) as f64, let_in as f64)
    };
    let (open, _) = year(&[]);
    let limit = (format!("admission_cap.{into}"), EditOp::Set, cap);
    let (came, let_in) = year(std::slice::from_ref(&limit));
    let eased = (0..nc).filter(|&o| o != into).filter_map(|o| {
        let moves = table
            .pairs
            .iter()
            .any(|p| (p.origin, p.destination) == (o, into) && p.flow > 0.0);
        moves.then(|| (format!("migration_ease.{o}.{into}"), EditOp::Mul, 2.0))
    });
    let (twice, _) = year(&eased.collect::<Vec<_>>());
    eprintln!(
        "country {into}: {open} come in a year, {twice} where it is twice as easy; under a cap of {cap} {let_in} are let in and {came} come"
    );
    assert!(let_in <= cap && let_in > 0.999 * cap);
    let irregular = (came - let_in) / (open - let_in);
    assert!((irregular - IRREGULAR).abs() < 0.005, "{irregular}");
    assert!((twice / open - 2.0).abs() < 0.02, "{}", twice / open);
}
section_test!(
    disease_switches_on,
    "#731",
    ["section.population", "section.disease"]
);
/// The settlement classes (system 229) from `econ_settlement` (RFC 0581). Nothing reads the classes
/// yet, so their behaviour is their own: a run carries on the change of the five years before it.
/// The CI pack has no table yet (#949), so without one the switch is refused by name and the run
/// starts from a made-up one: every province half rural, a quarter in towns and a quarter in
/// cities, from 55, 24 and 21% five years before, at an income of 5,000 USD.
#[test]
fn settlement_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let world = benchmark::world(&pack, &[], None).unwrap();
    let mut world = with_moves(&pack, world);
    for section in ["section.population", "section.migration"] {
        apply_edit(&mut world, &switch(section)).unwrap();
    }
    if world.inputs().settlement.is_none() {
        assert!(matches!(
            apply_edit(&mut world, &switch("section.settlement")),
            Err(EditError::NoTable { .. })
        ));
        let nc = world.inputs().n_countries();
        let people = persons(&world);
        let spread = |shares: [f64; 3]| people.iter().map(move |n| shares.map(|s| s * n));
        let mut inputs = world.inputs().clone();
        inputs.settlement = Some(Arc::new(SettlementStart {
            now: spread([0.5, 0.25, 0.25]).collect(),
            before: spread([0.55, 0.24, 0.21]).collect(),
            income: vec![5_000.0; nc],
            region: vec!["South Asia".to_owned(); nc],
        }));
        world = EconWorld::new(
            Arc::new(inputs),
            world.params().clone(),
            world.trade().clone(),
        );
        for section in ["section.population", "section.migration"] {
            apply_edit(&mut world, &switch(section)).unwrap();
        }
    }
    let table = world.inputs().settlement.clone().unwrap();
    apply_edit(&mut world, &switch("section.settlement")).unwrap();
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..12 {
        sim.step().expect("invariants hold");
    }
    let shares = |x: &mut dyn Iterator<Item = [f64; 3]>| {
        let sum = x.fold([0.0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
        sum.map(|s| s / sum.iter().sum::<f64>())
    };
    let now = shares(&mut table.now.iter().copied());
    let before = shares(&mut table.before.iter().copied());
    let s = sim.world().settlement.as_ref().unwrap();
    let classes = s.persons.chunks(3);
    let end = shares(&mut classes.map(|c| [c[0] as f64, c[1] as f64, c[2] as f64]));
    eprintln!("rural, town and city shares: {before:?}, {now:?}, a year on {end:?}");
    for k in 0..3 {
        let (year, past) = (end[k] - now[k], (now[k] - before[k]) / 5.0);
        assert!(
            (year - past).abs() < 0.25 * past.abs() + 1e-3,
            "class {k}: {year} for {past}"
        );
    }
}

/// The fiscal system (232) from its tables. The CI pack has none yet (#949), so without them the
/// switch is refused by name, and the run below starts from one made-up set for every country:
/// the first tick collects each instrument's 2000 revenue on the run's own bases (RFC 0576),
/// and taxes and spending then move prices and quantities.
#[test]
fn fiscal_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let mut off = benchmark::world(&pack, &[], None).unwrap();
    if off.inputs().fiscal.is_none() {
        assert!(matches!(
            apply_edit(&mut off, &switch("section.fiscal")),
            Err(EditError::NoTable { .. })
        ));
    }
    let c = made_up_government();
    let mut inputs = off.inputs().clone();
    let nc = inputs.n_countries();
    inputs.fiscal = Some(Arc::new(vec![c.clone(); nc]));
    let mut on = EconWorld::new(Arc::new(inputs), off.params().clone(), off.trade().clone());
    apply_edit(&mut on, &switch("section.fiscal")).unwrap();
    for note in on.start_notes() {
        eprintln!("{note}");
    }
    let gdp = on.inputs().base_gdp();
    let mut first = Sim::new(on.clone(), schedule(), SEED);
    first.step().expect("invariants hold");
    let g = first.world().fiscal.as_ref().expect("section.fiscal is on");
    for (k, f) in g.fiscal.iter().enumerate() {
        for i in [PERSONAL_INCOME, PAYROLL, VAT, CORPORATE, EXCISES] {
            let x = &f.instruments[i];
            let got = x.rate * x.capacity * (1.0 - x.informality) * x.base as f64;
            let due = c.revenue[i].revenue * gdp[k] * MINOR_PER_UNIT;
            assert!(
                (got / due - 1.0).abs() < 1e-9,
                "country {k}, instrument {i}: {got} of {due}"
            );
        }
    }
    assert_ne!(markets_after(on), markets_after(off));
}

/// Banks (RFC 0589). The CI pack has no `econ_banks` yet, so without it the switch is refused by name and
/// the run starts from the United States' banks of 2000 in every country. Doubled border costs leave
/// enterprises insolvent: some banks roll bad loans over, none writes itself below the minimum,
/// and prices move because owners no longer pay at once.
#[test]
fn banks_switch_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("border 2\n", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    let mut off = benchmark::world(&pack, &shocks, None).unwrap();
    if off.inputs().banks.is_none() {
        assert!(matches!(
            apply_edit(&mut off, &switch("section.banks")),
            Err(EditError::NoTable { .. })
        ));
    }
    let mut inputs = off.inputs().clone();
    inputs.banks = Some(Arc::new(vec![
        Some(united_states_banks());
        inputs.n_countries()
    ]));
    let mut on = EconWorld::new(Arc::new(inputs), off.params().clone(), off.trade().clone());
    apply_edit(&mut on, &switch("section.banks")).unwrap();
    let mut sim = Sim::new(on.clone(), schedule(), SEED);
    for _ in 0..3 {
        sim.step().expect("invariants hold");
    }
    let banks = sim.world().banks.as_ref().expect("section.banks is on");
    let books: Vec<_> = banks.books.iter().flatten().collect();
    assert!(books.iter().any(|b| b.zombie_share() > 0.5));
    assert!(books.iter().any(|b| b.zombie_share() == 0.0));
    for b in books {
        for (equity, loans) in b.equity.iter().zip(&b.loans) {
            assert!(*equity as f64 >= MINIMUM * *loans as f64);
        }
    }
    assert_ne!(markets_after(on), markets_after(off));
}

/// Firm entry and exit (RFC 0590) needs no pack table. Doubled border costs close firms where trade
/// was and open them where it is replaced, and output moves with the number of manufacturers.
#[test]
fn entry_exit_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("border 2\n", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    let off = benchmark::world(&pack, &shocks, None).unwrap();
    let mut on = off.clone();
    apply_edit(&mut on, &switch("section.entry_exit")).unwrap();
    let mut sim = Sim::new(on.clone(), schedule(), SEED);
    for _ in 0..12 {
        sim.step().expect("invariants hold");
    }
    let firms = sim
        .world()
        .firms
        .as_ref()
        .expect("section.entry_exit is on");
    assert!(firms.cells.iter().any(|c| c.count < 0.9));
    assert!(firms.cells.iter().any(|c| c.count > 1.1));
    assert!(firms.cells.iter().all(|c| c.size > 0.0));
    assert_ne!(markets_after(on), markets_after(off));
}

/// House prices (RFC 0611) need no pack table. In a year of a calm run they stay near their base, and enterprises build
/// homes by them.
#[test]
fn housing_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    let mut off = benchmark::world(&pack, &shocks, None).unwrap();
    for s in ["section.capital", "section.investment_rule"] {
        apply_edit(&mut off, &switch(s)).unwrap();
    }
    let mut on = off.clone();
    apply_edit(&mut on, &switch("section.housing")).unwrap();
    let after_a_year = |w: EconWorld| {
        let mut sim = Sim::new(w, schedule(), SEED);
        for _ in 0..12 {
            sim.step().expect("invariants hold");
        }
        sim.world().clone()
    };
    let (on, off) = (after_a_year(on), after_a_year(off));
    let price = &on.housing.as_ref().expect("section.housing is on").price;
    assert!(price.iter().all(|q| q.abs() < 0.05), "{price:?}");
    assert!(price.iter().any(|&q| q != 0.0));
    let orders = |w: &EconWorld| w.capital.as_ref().unwrap().order.clone();
    assert_ne!(orders(&on), orders(&off));
}

/// Markdowns (RFC 0592) need no pack table. Doubled border costs leave exporters with stock they cannot
/// sell, and marking it down lowers prices and keeps households out of debt.
#[test]
fn markdowns_switch_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("border 2\n", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    // on by default (RFC 0673)
    let on = benchmark::world(&pack, &shocks, None).unwrap();
    let mut off = on.clone();
    let edit = Edit {
        value: 0.0,
        ..switch("section.markdowns")
    };
    apply_edit(&mut off, &edit).unwrap();
    let after = |w: EconWorld| {
        let mut sim = Sim::new(w, schedule(), SEED);
        for _ in 0..60 {
            sim.step().expect("invariants hold");
        }
        let w = sim.world();
        let owed: i64 = (w.layout().accounts.pop.iter())
            .map(|&a| (-w.ledger.money(a)).max(0))
            .sum();
        (w.world_price_index(), owed)
    };
    let (off, on) = (after(off), after(on));
    eprintln!(
        "price index {} and {}, household debt {} and {}",
        off.0, on.0, off.1, on.1
    );
    assert!(on.0 < off.0, "{off:?} {on:?}");
    assert!(on.1 < off.1 / 2, "{off:?} {on:?}");
}

/// Gradual refills of local goods (RFC 0602) need no pack table. In the first year of doubled border costs, fewer local
/// prices jump by more than 10% in a month; the second year has more, as shortages last longer (RFC 0602, Results).
#[test]
fn local_refill_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("border 2\n", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    // on by default (RFC 0666)
    let on = benchmark::world(&pack, &shocks, None).unwrap();
    let mut off = on.clone();
    let edit = Edit {
        value: 0.0,
        ..switch("section.local_refill")
    };
    apply_edit(&mut off, &edit).unwrap();
    let jumps = |w: EconWorld| {
        let mut sim = Sim::new(w, schedule(), SEED);
        let mut jumps = 0;
        for _ in 0..12 {
            let before = sim.world().markets.price.clone();
            sim.step().expect("invariants hold");
            let w = sim.world();
            let (ng, nt) = (w.inputs().n_goods(), w.inputs().goods.traded);
            jumps += (before.iter().zip(&w.markets.price).enumerate())
                .filter(|(c, (a, b))| c % ng >= nt && libm::log(*b / *a).abs() > 0.1)
                .count();
        }
        jumps
    };
    let (off, on) = (jumps(off), jumps(on));
    eprintln!("jumps of local prices {off} and {on}");
    assert!(on < off, "{off} {on}");
}

/// The energy wedges (system 233) from `econ_energy_wedges` (RFC 0582), with the fiscal system. The
/// CI pack has no table yet (#949), so without one the switch is refused by name and the run starts
/// from a made-up one: fuel taxes of 1.5% of GDP, but in the first country 5%, more than all its
/// excises, and in the second fuel sold 2% of GDP below its untaxed price.
#[test]
fn energy_policy_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let mut off = benchmark::world(&pack, &[], None).unwrap();
    if off.inputs().energy.is_none() {
        assert!(matches!(
            apply_edit(&mut off, &switch("section.energy_policy")),
            Err(EditError::NoTable { .. })
        ));
    }
    let mut inputs = off.inputs().clone();
    let nc = inputs.n_countries();
    let mut fuels = vec![0.015; nc];
    (fuels[0], fuels[1]) = (0.05, -0.02);
    inputs.fiscal = Some(Arc::new(vec![made_up_government(); nc]));
    inputs.energy = Some(Arc::new(fuels));
    let world = EconWorld::new(Arc::new(inputs), off.params().clone(), off.trade().clone());
    let mut fiscal = world.clone();
    apply_edit(&mut fiscal, &switch("section.fiscal")).unwrap();
    assert!(matches!(
        apply_edit(&mut fiscal.clone(), &switch("section.energy_policy")),
        Err(EditError::AfterFiscal(_))
    ));
    let mut on = world;
    apply_edit(&mut on, &switch("section.energy_policy")).unwrap();
    for note in on.start_notes() {
        eprintln!("{note}");
    }
    let gdp = on.inputs().base_gdp();
    let first = |w: &EconWorld| {
        let mut sim = Sim::new(w.clone(), schedule(), SEED);
        sim.step().expect("invariants hold");
        sim
    };
    let (with, without) = (first(&on), first(&fiscal));
    let sc = &with.world().scratch.fiscal;
    let spent = |sim: &Sim<EconWorld>, k: usize| sim.world().scratch.fiscal.budgets[k].spending;
    let mut worst: f64 = 0.0;
    for (k, gdp) in gdp.iter().enumerate() {
        let month = gdp * MINOR_PER_UNIT;
        let due = [0.03, 0.0].get(k).copied().unwrap_or(0.015) * month;
        let [tax, subsidy] = sc.wedges[k];
        assert!(
            (tax as f64 - due).abs() <= 0.01 * due,
            "country {k}: fuel taxes of {tax} for {due}"
        );
        assert_eq!(subsidy, 0);
        worst = worst.max((tax as f64 - due).abs() / due.max(1.0));
        // fuel taxes and the other excises are the table's excises together
        let excises = tax as f64 + sc.budgets[k].revenue[EXCISES] as f64;
        assert!(
            (excises / (0.03 * month) - 1.0).abs() < 0.01,
            "country {k}: excises of {excises}"
        );
        // and the government spends what it spends without them, but for the 1.1% that the revenue
        // no instrument collects (`other_revenue`) weighs more in what is left of the total
        let ratio = spent(&with, k) as f64 / spent(&without, k) as f64;
        assert!(
            (ratio - 1.0).abs() < 0.015,
            "country {k}: spending x{ratio}"
        );
    }
    eprintln!("largest gap of a fuel tax from its table: {worst:.1e}");
    // who pays changes, so prices move against the fiscal system alone
    assert_ne!(markets_after(on), markets_after(fiscal));
}

/// The state's part of oil, gas and power (RFC 0677) from `econ_state_share`. The CI pack has no table yet (#949), so without one
/// the switch is refused by name and the run starts from a made-up one: the first country's state owns all its oil and gas and
/// half its power, the second's less than the threshold of 5%, every other's a third of both.
#[test]
fn state_cells_switches_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let mut off = benchmark::world(&pack, &[], None).unwrap();
    if off.inputs().state_share.is_none() {
        assert!(matches!(
            apply_edit(&mut off, &switch("section.state_cells")),
            Err(EditError::NoTable { .. })
        ));
    }
    let mut inputs = off.inputs().clone();
    let nc = inputs.n_countries();
    let mut shares = vec![[1.0 / 3.0; 2]; nc];
    (shares[0], shares[1]) = ([1.0, 0.5], [0.04, 0.0]);
    inputs.fiscal = Some(Arc::new(vec![made_up_government(); nc]));
    inputs.state_share = Some(Arc::new(shares));
    let world = EconWorld::new(Arc::new(inputs), off.params().clone(), off.trade().clone());
    let mut fiscal = world.clone();
    apply_edit(&mut fiscal, &switch("section.fiscal")).unwrap();
    // its profits are part of the bases that the tax rates are set on
    assert!(matches!(
        apply_edit(&mut fiscal.clone(), &switch("section.state_cells")),
        Err(EditError::AfterFiscal(_))
    ));
    let mut on = world;
    apply_edit(&mut on, &switch("section.state_cells")).unwrap();
    apply_edit(&mut on, &switch("section.fiscal")).unwrap();
    for note in on.start_notes() {
        eprintln!("{note}");
    }
    let gdp = on.inputs().base_gdp();
    let first = |w: &EconWorld| {
        let mut sim = Sim::new(w.clone(), schedule(), SEED);
        sim.step().expect("invariants hold");
        sim
    };
    let (with, without) = (first(&on), first(&fiscal));
    let (a, b) = (
        &with.world().scratch.fiscal,
        &without.world().scratch.fiscal,
    );
    assert!(b.dividends.is_empty());
    let taxes = |x: &Budget| x.revenue.iter().sum::<i128>() as f64;
    let share = |x: &Budget, more: i128| x.spending as f64 / (taxes(x) + more as f64);
    for (k, &paid) in a.dividends.iter().enumerate() {
        let (now, then) = (&a.budgets[k], &b.budgets[k]);
        let ratio = taxes(now) / taxes(then);
        eprintln!(
            "country {k}: {:.3}% of GDP from state-owned energy, taxes x{ratio:.5}, spending x{:.5}",
            100.0 * paid as f64 / (gdp[k] * MINOR_PER_UNIT),
            now.spending as f64 / then.spending as f64
        );
        assert_eq!(paid > 0, k != 1, "country {k} gets {paid}");
        // the taxes of 2000 are collected all the same, and the government spends the same share of both
        assert!((ratio - 1.0).abs() < 0.01, "country {k}: taxes x{ratio}");
        let (now, then) = (share(now, paid), share(then, 0));
        assert!(
            (now / then - 1.0).abs() < 1e-6,
            "country {k}: {now} for {then}"
        );
    }
    assert_ne!(markets_after(on), markets_after(fiscal));
}

/// Canals and straits that close (RFC 0679), on the pack's own graph. With all of them closed every leg is still there, and the world
/// starts and ends on the network that it was loaded with. With Suez closed for three years, trade falls where the way by sea gets
/// longer, as it did from 1967 (Feyrer 2021: 0.3 to 0.56% for every percent of distance; the results are in the RFC).
#[test]
fn chokepoints_switch_on() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let off = benchmark::world(&pack, &[], None).unwrap();
    let mut on = off.clone();
    apply_edit(&mut on, &switch("section.chokepoints")).unwrap();
    let all = on.inputs().chokepoints.clone().unwrap();
    let suez = all.names.iter().position(|n| n == "Suez Canal").unwrap();
    let legs = |w: &EconWorld| {
        let n = &w.inputs().network;
        (n.domestic.len(), n.access.len(), n.crossings.len())
    };
    let first = on.digest();
    let mut shut = on.clone();
    shut.close_chokepoints(vec![true; all.names.len()]);
    assert_eq!(legs(&shut), legs(&on));
    shut.close_chokepoints(vec![false; all.names.len()]);
    assert_eq!(shut.digest(), first);

    let mut closed = vec![false; all.names.len()];
    closed[suez] = true;
    // with the section off, so that nothing opens by chance
    let mut shut = off.clone();
    shut.set_network(all.network(off.inputs(), &closed));
    let nc = on.inputs().n_countries();
    // the sea kilometres of the cheapest crossing of each pair
    let km = |w: &EconWorld| {
        let net = &w.inputs().network;
        let sea = &net.sea_paths.as_ref().unwrap().base.crossings;
        let mut of = vec![0.0; net.crossings.len()];
        for (l, k) in (0..sea.zones()).flat_map(|z| sea.of(z)) {
            of[l as usize] += k;
        }
        let mut best = vec![(f64::INFINITY, 0.0); nc * nc];
        for (l, &k) in net.crossings.iter().zip(&of) {
            let at = |g: u32| usize::from(net.gateway_country[g as usize]);
            let cell = &mut best[at(l.from) * nc + at(l.to)];
            if l.cost_per_t < cell.0 {
                *cell = (l.cost_per_t, k);
            }
        }
        best.into_iter().map(|x| x.1).collect::<Vec<_>>()
    };
    let (before, longer) = (km(&on), km(&shut));
    let trade = |w: &EconWorld| {
        let mut sim = Sim::new(w.clone(), schedule(), SEED);
        for _ in 0..36 {
            sim.step().expect("invariants hold");
        }
        let w = sim.world();
        let made: f64 = output_and_potential(w).0.iter().sum();
        (w.scratch.flows.mean().pair_value, made)
    };
    let ((open, made), (less, made_less)) = (trade(&off), trade(&shut));
    let ng = open.len() / (nc * nc);
    let sum = |x: &[f64], pair: usize| x[pair * ng..(pair + 1) * ng].iter().sum::<f64>();
    // how much longer the way of each pair gets, how much its trade changes, both in logs, and its trade before
    let pairs: Vec<[f64; 3]> = (0..nc * nc)
        .filter(|&p| p / nc != p % nc && before[p] > 0.0 && sum(&open, p) > 0.0)
        .map(|p| {
            let trade = sum(&open, p);
            [
                libm::log(longer[p] / before[p]),
                libm::log(sum(&less, p) / trade),
                trade,
            ]
        })
        .collect();
    let slope = |weight: &dyn Fn(&[f64; 3]) -> f64| {
        let total = |x: &dyn Fn(&[f64; 3]) -> f64| -> f64 {
            pairs.iter().map(|p| weight(p) * x(p)).sum::<f64>()
                / pairs.iter().map(weight).sum::<f64>()
        };
        let mean = [total(&|p| p[0]), total(&|p| p[1])];
        total(&|p| (p[0] - mean[0]) * (p[1] - mean[1])) / total(&|p| (p[0] - mean[0]).powi(2))
    };
    let (by_trade, by_pair) = (-slope(&|p| p[2]), -slope(&|_| 1.0));
    eprintln!(
        "Suez closed for three years: {} of {} country pairs go a longer way; for each percent of it trade falls {by_trade:.3}% \
         weighing pairs by their trade and {by_pair:.3}% weighing them alike; world output {:+.3}%",
        pairs.iter().filter(|p| p[0] > 0.01).count(),
        pairs.len(),
        100.0 * (made_less / made - 1.0)
    );
    assert!((0.2..1.0).contains(&by_trade), "{by_trade}");
    // while every passage is open the switch changes nothing
    let quiet = |w: EconWorld| {
        let mut sim = Sim::new(w, schedule(), Seed(1));
        sim.run_until(TICKS).expect("invariants hold");
        assert!(sim.world().events().events().is_empty());
        sim.world().markets.price.clone()
    };
    assert_eq!(quiet(on), quiet(off));
}
