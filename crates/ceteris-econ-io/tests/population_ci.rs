//! The population tables of the committed CI pack (`tests/fixtures/pack-ci`, RFC 0353) and the
//! section `section.population` builds from them (#729): the reader runs on the pack in the
//! repository, so it needs no calibration and no environment variable.

use std::path::PathBuf;
use std::sync::Arc;

use ceteris_econ::edit::EditError;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::params::EconParams;
use ceteris_econ::pop::{CELLS, N_EDU};
use ceteris_econ::sections::switch;
use ceteris_econ::world::EconWorld;
use ceteris_econ_io::PackInputs;
use ceteris_econ_io::population::COHORTS;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::{Pack, read_table, u64s};
use ceteris_trade::TradeParams;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci")
}

fn inputs() -> EconInputs {
    let pack = Pack::load(&dir(), &TransportParams::default()).unwrap();
    EconInputs::from_pack_data(&pack, &dir()).unwrap()
}

/// Every economy province takes its pack province's counts: the run's cohorts and the persons
/// of pack provinces outside the economy add up to the table's total, every country has its
/// rows, and the counts are WPP-scaled persons, not shares.
#[test]
fn the_ci_pack_has_population_tables_for_every_run_province() {
    let inputs = inputs();
    let (np, nc) = (inputs.n_provinces(), inputs.n_countries());
    let t = inputs
        .population
        .as_ref()
        .expect("the CI pack has econ_cohorts");
    assert_eq!(t.cohorts.len(), np * CELLS);
    let raw: u64 = u64s(&read_table(&dir().join(COHORTS)).unwrap(), "persons")
        .unwrap()
        .iter()
        .sum();
    let run: u64 = t.cohorts.iter().sum();
    assert_eq!(run + t.outside, raw);
    eprintln!(
        "CI pack: {np} run provinces, {run} persons; {} persons in pack provinces outside the \
         economy; econ_headship {}",
        t.outside,
        if t.headship.is_some() {
            "present"
        } else {
            "absent (#1604)"
        }
    );
    assert!(run > 1_000_000, "{run} persons");
    for p in 0..np {
        assert!(
            t.cohorts[p * CELLS..(p + 1) * CELLS].iter().any(|&n| n > 0),
            "run province {p} has no persons"
        );
    }
    assert_eq!(
        (
            t.mortality.len(),
            t.tfr.len(),
            t.mu.len(),
            t.progression.len()
        ),
        (nc, nc, nc, nc)
    );
    assert!(t.tfr.iter().flatten().all(|&x| x > 0.0));
}

/// The switch builds the section from the CI pack's tables: the cohorts are the table's,
/// fertility takes each province's country row, and a year of demography adds births and
/// nothing else, every province conserved (#729). A world from inputs without the tables
/// refuses the switch by name.
#[test]
fn population_switches_on_from_the_ci_pack() {
    let inputs = Arc::new(inputs());
    let t = inputs.population.clone().unwrap();
    let mut w = EconWorld::new(
        inputs.clone(),
        EconParams::default(),
        TradeParams::default(),
    );
    switch(&mut w, "section.population", 1.0).unwrap();
    let (d, mut c) = w.pop.clone().expect("section.population is on");
    assert_eq!(c.counts(), &t.cohorts[..]);
    let f = d.fertility.as_ref().unwrap();
    for p in 0..inputs.n_provinces() {
        let k = inputs.country_of(p);
        assert_eq!((f.tfr[p], f.mu[p]), (t.tfr[k], t.mu[k]));
        assert_eq!(f.mu_rate[p], [0.0; N_EDU]);
    }
    assert!(d.mortality.is_none() && d.education.is_none());
    let before = c.province_totals();
    let mut births = vec![0u64; before.len()];
    for tick in 0..12 {
        let flows = d.step(&mut c, tick);
        assert!(flows.deaths.is_empty());
        for (b, n) in births.iter_mut().zip(&flows.births) {
            *b += n;
        }
    }
    let after = c.province_totals();
    for p in 0..before.len() {
        assert_eq!(after[p], before[p] + births[p], "province {p}");
    }
    let year: u64 = births.iter().sum();
    let total: u64 = before.iter().sum();
    eprintln!(
        "a year's births: {year} of {total} persons ({:.2} per 1000)",
        1e3 * year as f64 / total as f64
    );
    // a crude birth rate between 5 and 60 per 1000 bounds every country since 1950 (WPP)
    assert!((5e-3..6e-2).contains(&(year as f64 / total as f64)));

    let mut bare = (*inputs).clone();
    bare.population = None;
    let mut w = EconWorld::new(
        Arc::new(bare),
        EconParams::default(),
        TradeParams::default(),
    );
    assert_eq!(
        switch(&mut w, "section.population", 1.0),
        Err(EditError::NoTable {
            target: "section.population".into(),
            table: "econ_cohorts".into(),
        })
    );
}
