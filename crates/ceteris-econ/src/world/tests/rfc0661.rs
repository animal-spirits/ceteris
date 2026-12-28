//! The tests of RFC 0661: the floor of the wage moves with what work pays in the country.

use super::*;
use crate::outside_option::{ELASTICITY, scales};
use crate::sections::switch;

fn on(mut w: EconWorld) -> EconWorld {
    switch(&mut w, "section.outside_option", 1.0).unwrap();
    w
}

/// At the base every country's real wage is its base wage, so floors stand. Where a country's wages halve they fall by the
/// elasticity, and the others stay.
#[test]
fn floors_follow_the_countrys_real_wage() {
    let mut w = invest_world();
    let index = w.price_index.clone();
    let at = |w: &EconWorld| scales(w, &index, |_| 1.0);
    for s in at(&w) {
        assert!((s - 1.0).abs() < 1e-9, "{s}");
    }
    let inp = Arc::clone(&w.inputs);
    for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == 0) {
        w.wage[i] *= 0.5;
    }
    let halved = at(&w);
    assert!((halved[0] - 0.5f64.powf(ELASTICITY)).abs() < 1e-9);
    assert!((halved[1] - 1.0).abs() < 1e-9);
}

/// A calm run, where no floor binds, is the same with the section on.
#[test]
fn a_calm_run_is_unchanged() {
    let end = |w: EconWorld| {
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.run_until(12).unwrap_or_else(|v| panic!("{v}"));
        s.world().clone()
    };
    let (off, moved) = (end(invest_world()), end(on(invest_world())));
    assert_eq!(off.wage, moved.wage);
    assert_eq!(off.employment, moved.employment);
}

/// A country whose enterprises all make a tenth of what they made keeps more of its people at work when the value of not
/// working falls with its wages.
#[test]
fn a_poorer_country_keeps_working() {
    let end = |mut w: EconWorld| {
        let inp = Arc::clone(&w.inputs);
        for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == 0) {
            // the floor's own price of a life without work, five times dearer
            Arc::make_mut(&mut w.layout).wage_floor[i] *= 5.0;
        }
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        (0..inp.n_enterprises())
            .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == 0)
            .map(|e| w.employment[e])
            .sum::<f64>()
    };
    let (off, moved) = (end(invest_world()), end(on(invest_world())));
    println!("at work {off}, with the section {moved}");
    assert!(moved > 1.2 * off);
}

#[test]
fn the_section_survives_a_snapshot() {
    let w = on(invest_world());
    let (_, back) = round_trip(&w);
    assert!(back.outside_option);
}
