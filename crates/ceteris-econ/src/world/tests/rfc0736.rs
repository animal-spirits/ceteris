//! The tests of RFC 0736: with `section.school_trend` on, schooling goes on rising.

use super::*;
use crate::edit::EditError;
use crate::fixture::{small_world, with_population};
use crate::pop::{N_EDU, PACK_CELLS, STUDENT_BANDS};
use crate::sections::switch;
use crate::systems::{SEED, schedule};

const SECTION: &str = "section.school_trend";

/// A world with its people on, in whose first country ever more people finished secondary school, and in whose others as many as ever.
fn world_of_schools() -> EconWorld {
    let mut inputs = with_population(small_world());
    let mut t = (**inputs.population.as_ref().unwrap()).clone();
    let country: Vec<usize> = (0..inputs.n_provinces())
        .map(|p| inputs.country_of(p))
        .collect();
    for (cells, &c) in t
        .cohorts
        .as_chunks_mut::<PACK_CELLS>()
        .0
        .iter_mut()
        .zip(&country)
    {
        for (i, n) in cells.iter_mut().enumerate() {
            let (band, edu) = (i / (2 * N_EDU), i % N_EDU);
            let rest = if c == 0 {
                400 + 100 * band as u64
            } else {
                1000
            };
            *n = [100, rest, 800, 200][edu];
        }
    }
    inputs.population = Some(Arc::new(t));
    let mut w = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    switch(&mut w, "section.population", 1.0).unwrap();
    w
}

/// The share of each country's people aged 10 to 34 who finished secondary school, after five years.
fn schooled(w: EconWorld) -> Vec<f64> {
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(60).unwrap_or_else(|v| panic!("{v}"));
    let (_, back) = round_trip(sim.world());
    assert_eq!(back.pop, sim.world().pop);
    let w = sim.world();
    let (_, cohorts) = w.pop.as_ref().unwrap();
    let mut out = vec![[0.0; 2]; w.inputs().n_countries()];
    for p in 0..w.inputs().n_provinces() {
        for (a, s, e) in
            STUDENT_BANDS.flat_map(|a| (0..2).flat_map(move |s| (0..N_EDU).map(move |e| (a, s, e))))
        {
            out[w.inputs().country_of(p)][usize::from(e > 1)] += cohorts.get(p, a, s, e) as f64;
        }
    }
    out.iter()
        .map(|[less, more]| more / (less + more))
        .collect()
}

#[test]
fn a_country_whose_young_went_to_school_longer_goes_on() {
    let without = world_of_schools();
    let mut with = without.clone();
    switch(&mut with, SECTION, 1.0).unwrap();
    let (without, with) = (schooled(without), schooled(with));
    assert!(with[0] > without[0] + 0.001, "{with:?} {without:?}");
    for (x, y) in with.iter().zip(&without).skip(1) {
        assert!((x - y).abs() < 1e-3, "{with:?} {without:?}");
    }
}

/// Off again it leaves nothing behind, and it is refused without people.
#[test]
fn it_needs_people() {
    let off = world_of_schools();
    let mut w = off.clone();
    switch(&mut w, SECTION, 1.0).unwrap();
    assert!(w.pop != off.pop);
    switch(&mut w, SECTION, 0.0).unwrap();
    assert!(w.pop == off.pop);
    let mut bare = EconWorld::new(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    );
    let refused = switch(&mut bare, SECTION, 1.0);
    assert!(matches!(refused, Err(EditError::NeedsSection { .. })));
}
