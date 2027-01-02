//! The tests of RFC 0731: with `section.small_families` on, the births of a country below 1.77 children go on with its own fall.

use super::*;
use crate::births::by_country;
use crate::edit::EditError;
use crate::fixture::{small_world, with_population};
use crate::sections::switch;
use crate::systems::{SEED, schedule};

const SECTION: &str = "section.small_families";

/// A world of `inputs` with its people on.
fn peopled(inputs: EconInputs) -> EconWorld {
    let mut w = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    switch(&mut w, "section.population", 1.0).unwrap();
    w
}

/// A world with its people on, whose first country had 1.9 children ten years ago and has 1.6, and whose others had as many as now.
fn world_of_small_families() -> EconWorld {
    let mut inputs = with_population(small_world());
    let mut t = (**inputs.population.as_ref().unwrap()).clone();
    t.tfr[0] = [1.6; crate::pop::N_EDU];
    t.fertility_trend = Some(t.tfr.iter().map(|r| Some([r[0]; 2])).collect());
    t.fertility_trend.as_mut().unwrap()[0] = Some([1.9, 1.6]);
    inputs.population = Some(Arc::new(t));
    peopled(inputs)
}

/// Births per woman by country after three years.
fn births_after_three_years(w: EconWorld) -> Vec<f64> {
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(36).unwrap_or_else(|v| panic!("{v}"));
    let (w, inp) = (sim.world(), sim.world().inputs());
    let country: Vec<usize> = (0..inp.n_provinces()).map(|p| inp.country_of(p)).collect();
    let (d, cohorts) = w.pop.as_ref().unwrap();
    let rates = &d.fertility.as_ref().unwrap().tfr;
    by_country(rates, cohorts, &country, inp.n_countries())
}

#[test]
fn a_country_with_small_families_goes_on_at_its_own_fall() {
    let without = world_of_small_families();
    let mut with = without.clone();
    switch(&mut with, SECTION, 1.0).unwrap();
    let (without, with) = (
        births_after_three_years(without),
        births_after_three_years(with),
    );
    assert!(with[0] < without[0] - 0.01, "{with:?} {without:?}");
    assert_eq!(with[1..], without[1..]);
}

/// Off again it leaves nothing behind, and it is refused without people and without the pack's figures.
#[test]
fn it_needs_people_and_figures() {
    let start = world_of_small_families();
    let mut w = start.clone();
    switch(&mut w, SECTION, 1.0).unwrap();
    assert_ne!(w.pop, start.pop);
    switch(&mut w, SECTION, 0.0).unwrap();
    assert_eq!(w.pop, start.pop);
    let mut nobody = world();
    assert!(matches!(
        switch(&mut nobody, SECTION, 1.0),
        Err(EditError::NeedsSection { .. })
    ));
    let mut w = peopled(with_population(small_world()));
    assert!(matches!(
        switch(&mut w, SECTION, 1.0),
        Err(EditError::NoTable { .. })
    ));
}
