//! The tests of RFC 0680: greenhouse gas emissions by country.

use super::*;
use crate::emissions::{BySource, N_SOURCES};

/// What each country emits a year at the origin: 1,200 of every gas from every source.
fn table(countries: usize) -> Vec<BySource> {
    vec![[[1200.0; 3]; N_SOURCES]; countries]
}

fn emitting() -> EconWorld {
    let w = world();
    let mut inputs = w.inputs().clone();
    inputs.emissions = Some(Arc::new(table(inputs.n_countries())));
    EconWorld::new(Arc::new(inputs), w.params().clone(), w.trade().clone())
}

fn after(w: EconWorld, months: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), ceteris_core::rng::Seed(1));
    s.run_until(months).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// A world without the table has no emissions, and one with it runs the same bits.
#[test]
fn the_count_changes_nothing() {
    let (plain, with) = (after(world(), 12), after(emitting(), 12));
    assert!(plain.emissions().is_none());
    assert_eq!(plain.digest(), with.digest());
    assert_eq!(plain.output, with.output);
    assert_eq!(plain.markets.price, with.markets.price);
}

/// Burning twice the fuel, making twice the output and feeding twice the people emits twice as much; land stays.
#[test]
fn emissions_follow_what_is_used_and_made() {
    let mut w = after(emitting(), 1);
    let once = w.emissions().unwrap();
    let double = |x: &mut Vec<f64>| x.iter_mut().for_each(|v| *v *= 2.0);
    double(&mut w.scratch.input_used);
    double(&mut w.scratch.pop_demand);
    double(&mut w.output);
    double(&mut w.people.population);
    let opening = w.emissions_base.clone().unwrap();
    for ((a, b), opening) in once.iter().zip(w.emissions().unwrap()).zip(&*opening) {
        for s in 0..N_SOURCES {
            // land, and what nobody in the country made at the opening, stay at a twelfth of the table
            let still = s == N_SOURCES - 1 || opening[s] == 0.0;
            let times = if still { 1.0 } else { 2.0 };
            for gas in 0..3 {
                assert!((b[s][gas] - times * a[s][gas]).abs() <= 1e-9 * a[s][gas]);
            }
        }
    }
}

/// The first month emits about a twelfth of the year's table, from the base point it starts near.
#[test]
fn the_first_month_emits_what_the_table_says() {
    let w = after(emitting(), 1);
    for (c, country) in w.emissions().unwrap().iter().enumerate() {
        for (s, gases) in country.iter().enumerate() {
            assert!(
                (gases[0] / 100.0 - 1.0).abs() < 0.1,
                "country {c} source {s}: {gases:?}"
            );
        }
    }
}
