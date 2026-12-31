//! The tests of RFC 0705: pegs end, and begin again, as often as they did in the record.

use super::rfc0647::{SECTIONS, pegged};
use super::*;
use crate::fx::BROKEN_PEG;
use crate::monetary::{FLOAT_YEARS, NO_ANCHOR, PEG_YEARS, Regime, RegimeHazards};
use crate::regime_hazard::{Covariates, RegimeClass};
use crate::sections::switch;

fn holds(w: &EconWorld) -> bool {
    let bank = w.monetary.as_ref().unwrap().banks[3];
    matches!(bank.regime, Regime::HardPeg { anchor: 0, .. })
}

/// What the pegged country's currency is worth in its anchor's.
fn rate(w: &EconWorld) -> f64 {
    let e = &w.currencies.as_ref().unwrap().e;
    e[3] / e[0]
}

/// Over many draws a peg lasts P348 years on average and a float P349, and a bank that never pegged has no anchor.
#[test]
fn spells_last_as_long_as_in_the_record() {
    let w = pegged(SECTIONS);
    let h = RegimeHazards::of_pegs(w.monetary.as_ref().unwrap());
    assert_eq!(h.anchors, [NO_ANCHOR, NO_ANCHOR, NO_ANCHOR, 0]);
    for (from, years) in [
        (RegimeClass::HardPeg, PEG_YEARS),
        (RegimeClass::FreeFloat, FLOAT_YEARS),
    ] {
        let n = 1_000_000;
        let ended = (0..n)
            .filter(|&k| {
                let u = (f64::from(k) + 0.5) / f64::from(n);
                h.model.step(from, &Covariates::default(), u) != from
            })
            .count();
        let months = f64::from(n) / ended as f64;
        assert!((months / (12.0 * years) - 1.0).abs() < 0.01, "{months}");
    }
}

/// A peg that ends leaves the rate near where it was, and one that begins again holds the rate of that day, through a snapshot too.
#[test]
fn a_peg_begins_again_at_the_rate_of_the_day() {
    let mut w = pegged(SECTIONS);
    switch(&mut w, "section.peg_spells", 1.0).unwrap();
    let chance = |w: &mut EconWorld, class: RegimeClass, z: f64| {
        let h = w.monetary.as_mut().unwrap().hazards.as_mut().unwrap();
        h.model.beta[class.index()][0] = z;
    };
    chance(&mut w, RegimeClass::HardPeg, f64::NEG_INFINITY);
    chance(&mut w, RegimeClass::FreeFloat, 5.0);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    let step = |sim: &mut Sim<EconWorld>| sim.step().unwrap_or_else(|v| panic!("{v}"));
    // a bank changes nothing before it has seen a month
    while holds(sim.world()) {
        assert_eq!(rate(sim.world()), 1.0);
        step(&mut sim);
    }
    assert!((rate(sim.world()) - 1.0).abs() < 0.1);
    sim.world_mut().currencies.as_mut().unwrap().m[3] = 0.7;
    step(&mut sim);
    chance(sim.world_mut(), RegimeClass::FreeFloat, f64::NEG_INFINITY);
    chance(sim.world_mut(), RegimeClass::HardPeg, 5.0);
    step(&mut sim);
    let day = rate(sim.world());
    assert!((day - 0.7).abs() < 0.1, "{day}");
    for _ in 0..6 {
        step(&mut sim);
        assert!(holds(sim.world()));
        assert!((rate(sim.world()) / day - 1.0).abs() < 1e-12);
    }
    let (bytes, mut back) = round_trip(sim.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.monetary, sim.world().monetary);
    switch(&mut back, "section.peg_spells", 0.0).unwrap();
    assert!((back.monetary.as_ref().unwrap().parity(3) / day - 1.0).abs() < 1e-12);
}

/// A currency whose peg lenders paid for is expected cheaper when the peg ends, by the more the more they hold; one whose country owes
/// nothing isn't.
#[test]
fn a_peg_that_lenders_paid_for_ends_in_a_fall() {
    let after = |lent: f64| {
        let mut w = pegged(SECTIONS);
        for s in [
            "section.moving_parity",
            "section.lent_deficits",
            "section.peg_spells",
        ] {
            switch(&mut w, s, 1.0).unwrap();
        }
        let h = w.monetary.as_mut().unwrap().hazards.as_mut().unwrap();
        h.model.beta[RegimeClass::HardPeg.index()][0] = f64::NEG_INFINITY;
        h.model.beta[RegimeClass::FreeFloat.index()][0] = 5.0;
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        while holds(sim.world()) {
            let w = sim.world_mut();
            let cur = w.currencies.as_ref().unwrap();
            let (mint, financier) = (cur.mint[3], cur.financier[3]);
            let amount = to_minor(lent * crate::fx::nominal_output(w)[3]);
            w.ledger.transfer(MINT, mint, financier, amount);
            sim.step().unwrap();
        }
        sim.step().unwrap();
        libm::log(sim.world().currencies.as_ref().unwrap().m[3])
    };
    let (none, half, all) = (after(0.0), after(0.25), after(0.6));
    assert!(none.abs() < 0.02, "{none}");
    assert!((half + 0.5 * BROKEN_PEG).abs() < 0.03, "{half}");
    assert!((all + BROKEN_PEG).abs() < 0.03, "{all}");
}

/// The section needs central banks, and switched off before any peg ended it leaves nothing.
#[test]
fn spells_need_central_banks() {
    assert!(switch(&mut world(), "section.peg_spells", 1.0).is_err());
    let w = pegged(SECTIONS);
    let mut other = w.clone();
    switch(&mut other, "section.peg_spells", 1.0).unwrap();
    switch(&mut other, "section.peg_spells", 0.0).unwrap();
    assert_eq!(other.monetary, w.monetary);
}

/// A peg stays worth the same when its anchor's or its own currency drops zeros, and when its anchor enters another currency.
#[test]
fn a_peg_keeps_its_worth_through_new_units() {
    let mut w = pegged(SECTIONS);
    switch(&mut w, "section.peg_spells", 1.0).unwrap();
    let p = w.monetary.as_mut().unwrap();
    p.pegged_at[3] = 0.5;
    p.restate_pegs(|c| c == 3, 100.0);
    assert_eq!(p.parity(3), 50.0);
    p.restate_pegs(|c| c == 0, 100.0);
    assert_eq!(p.parity(3), 0.5);
    p.hand_on_pegs(0, 1, 4.0);
    assert_eq!(p.parity(3), 2.0);
    let anchors = |p: &crate::monetary::Policy| p.hazards.as_ref().unwrap().anchors.clone();
    assert_eq!(anchors(p), [NO_ANCHOR, NO_ANCHOR, NO_ANCHOR, 1]);
    p.hand_on_pegs(1, 3, 1.0);
    assert_eq!(anchors(p), [NO_ANCHOR; 4]);
}
