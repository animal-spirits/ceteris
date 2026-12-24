//! The population tables of the committed CI pack (`tests/fixtures/pack-ci`, RFC 0353) and the
//! section `section.population` builds from them (#729, #1653): the reader runs on the pack in
//! the repository, so it needs no calibration and no environment variable.

use std::path::PathBuf;
use std::sync::Arc;

use ceteris_econ::edit::EditError;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::params::EconParams;
use ceteris_econ::pop::{Cohorts, FERT_BANDS, Fertility, N_EDU, PACK_CELLS};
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
    assert_eq!(t.cohorts.len(), np * PACK_CELLS);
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
            t.cohorts[p * PACK_CELLS..(p + 1) * PACK_CELLS]
                .iter()
                .any(|&n| n > 0),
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
/// mortality and progression take every country's rows (#1653), fertility takes each
/// province's country row, and a year of demography conserves every province (its change is its
/// births less its deaths). The year's births are within 2% of what the pack's fertility gives
/// the 2000 women (#1653, Right stage). A world from inputs without the tables refuses the
/// switch by name.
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
    let life = t
        .life
        .as_ref()
        .expect("econ_mortality has its life-table columns");
    let country: Vec<usize> = (0..inputs.n_provinces())
        .map(|p| inputs.country_of(p))
        .collect();
    assert_eq!(c, Cohorts::from_bands(&t.cohorts, &country, &life.start));
    let b = d.mortality.as_ref().expect("mortality is on");
    assert_eq!(
        (&b.std_l, &b.country, &b.factor),
        (&t.std_l, &t.mortality, &life.factor)
    );
    assert_eq!(d.ageing.as_ref().expect("ageing is on").exit, life.exit);
    let e = d.education.as_ref().expect("education progression is on");
    assert_eq!(e.rate, t.progression);
    let f = d.fertility.as_ref().unwrap();
    let mut expected = 0.0;
    for (p, &k) in country.iter().enumerate() {
        assert_eq!((f.tfr[p], f.mu[p]), (t.tfr[k], t.mu[k]));
        assert_eq!(f.mu_rate[p], [0.0; N_EDU]);
        for e in 0..N_EDU {
            let rates = Fertility::asfr(f.tfr[p][e], f.mu[p][e], 0.0);
            for (i, a) in FERT_BANDS.enumerate() {
                expected += rates[i] * c.get(p, a, 1, e) as f64;
            }
        }
    }
    let before = c.province_totals();
    let (mut births, mut deaths) = (vec![0u64; before.len()], vec![0u64; before.len()]);
    for tick in 0..12 {
        let flows = d.step_in(&mut c, tick, &country, None);
        for p in 0..before.len() {
            births[p] += flows.births[p];
            deaths[p] += flows.deaths[p];
        }
    }
    let after = c.province_totals();
    for p in 0..before.len() {
        assert_eq!(after[p] + deaths[p], before[p] + births[p], "province {p}");
    }
    let (born, died): (u64, u64) = (births.iter().sum(), deaths.iter().sum());
    let total: u64 = before.iter().sum();
    let per_1000 = |x: f64| 1e3 * x / total as f64;
    eprintln!(
        "the first year: {born} births ({:.2} per 1000; the pack's fertility on the 2000 \
         women gives {:.2}) and {died} deaths ({:.2} per 1000) of {total} persons",
        per_1000(born as f64),
        per_1000(expected),
        per_1000(died as f64)
    );
    assert!(
        (born as f64 / expected - 1.0).abs() < 0.02,
        "{born} births against {expected:.0}"
    );
    // crude birth rates between 5 and 60 per 1000 and death rates between 1 and 40 bound every
    // country since 1950 (WPP)
    assert!((5e-3..6e-2).contains(&(born as f64 / total as f64)));
    assert!((1e-3..4e-2).contains(&(died as f64 / total as f64)));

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
