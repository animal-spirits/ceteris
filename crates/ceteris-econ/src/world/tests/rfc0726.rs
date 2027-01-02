//! The tests of RFC 0726: with `section.expected_wages` on, people move for what their pay buys and the chance of a job.

use super::*;
use crate::edit::EditError;
use crate::sections::switch;
use crate::systems::{expected_wages, province_wages};

const SECTION: &str = "section.expected_wages";

/// A world with migration, and the section where `on`.
fn movers(on: bool) -> EconWorld {
    let mut w = migration_sim(u64::MAX).world().clone();
    w.pop.as_mut().unwrap().0 = Default::default();
    switch(&mut w, SECTION, f64::from(u8::from(on))).unwrap();
    w
}

/// The persons of each province after a year in which nothing but people moves.
fn a_year_of_moves(mut w: EconWorld) -> Vec<u64> {
    for tick in 0..12 {
        crate::systems::migration(&mut w, tick, |o| {
            crate::systems::SEED.stream(
                tick,
                ceteris_core::schedule::SystemId(227),
                crate::migration::KIND,
                ceteris_core::entity::EntityId(o as u32),
            )
        });
    }
    w.pop.unwrap().1.province_totals()
}

/// The same people move with the section as without it while nothing changes, and expected pay stays what it was where wages and prices
/// double.
#[test]
fn a_calm_year_moves_the_same_people_and_money_moves_nobody() {
    assert_eq!(
        a_year_of_moves(movers(true)),
        a_year_of_moves(movers(false))
    );
    let mut w = movers(true);
    let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a / b - 1.0).abs() < 1e-9);
    let start = expected_wages(&w);
    let wages = province_wages(&w);
    w.wage.iter_mut().for_each(|x| *x *= 2.0);
    w.price_index.iter_mut().for_each(|x| *x *= 2.0);
    assert!(close(&start, &expected_wages(&w)));
    assert!(!close(&wages, &province_wages(&w)));
}

/// A province where a tenth of the jobs go at the same wage, and one where everything gets a tenth dearer, lose people. By the wage
/// alone they lose nobody.
#[test]
fn people_leave_where_jobs_go_or_living_gets_dearer() {
    let ng = world().inputs().n_goods();
    let jobs = |w: &mut EconWorld| {
        for e in w.layout.enterprises(0) {
            w.employment[e] *= 0.9;
        }
    };
    let living = |w: &mut EconWorld| w.price_index[..ng].iter_mut().for_each(|x| *x *= 1.1);
    for (name, hit) in [
        ("jobs", &jobs as &dyn Fn(&mut EconWorld)),
        ("living", &living),
    ] {
        for on in [false, true] {
            let mut w = movers(on);
            hit(&mut w);
            let (calm, now) = (a_year_of_moves(movers(on))[0], a_year_of_moves(w)[0]);
            assert_eq!(now < calm, on, "{name}: {now} of {calm}");
            assert!(on || now == calm);
        }
    }
}

/// The section needs migration, comes back from a snapshot, and leaves a run without it its bytes.
#[test]
fn the_section_needs_migration_and_survives_a_snapshot() {
    let refused = switch(&mut world(), SECTION, 1.0);
    assert!(matches!(refused, Err(EditError::NeedsSection { .. })));
    switch(&mut world(), SECTION, 0.0).unwrap();
    for on in [false, true] {
        let w = movers(on);
        let back = round_trip(&w).1;
        assert_eq!(back.migration, w.migration);
        assert_eq!(back.migration.unwrap().expected, on);
    }
}
