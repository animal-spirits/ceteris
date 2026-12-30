//! The tests of RFC 0704: lenders abroad pay for what a pegged bank's reserves don't.

use super::rfc0647::{SECTIONS, pegged};
use super::*;
use crate::lent_deficits::LENT;
use crate::monetary::Regime;
use crate::sections::switch;
use crate::sfc::LedgerView;

/// The pegged country's currency sold by foreigners for `share` of a year's output in each of `months`: whether its peg holds, and the reserves of its bank and
/// what lenders hold, over a year's output.
fn sold(lent: bool, share: f64, months: usize) -> (bool, f64, f64) {
    let mut w = pegged(SECTIONS);
    if lent {
        switch(&mut w, "section.lent_deficits", 1.0).unwrap();
    }
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    for _ in 0..months {
        let w = sim.world_mut();
        let cur = w.currencies.as_ref().unwrap();
        let (mint, financier) = (cur.mint[3], cur.financier[3]);
        let amount = to_minor(share * crate::fx::nominal_output(w)[3]);
        w.ledger.transfer(MINT, mint, financier, amount);
        let mut view = LedgerView::new(w);
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        let closed = view.tick(sim.world()).unwrap();
        assert!(closed.iter().all(|m| m.closes()));
    }
    let w = sim.world();
    let cur = w.currencies.as_ref().unwrap();
    let y = crate::fx::nominal_output(w)[3];
    let over = |a, e: f64| to_numeraire_wide(w.ledger.money_wide(a)) / e / y;
    let holds = matches!(
        w.monetary.as_ref().unwrap().banks[3].regime,
        Regime::HardPeg { .. }
    );
    (
        holds,
        over(cur.reserve[3], cur.e[3]),
        over(cur.financier[3], 1.0),
    )
}

/// Foreigners sell 1% of a year's output of the currency each month. That ends a peg whose bank pays alone; with lenders the bank keeps its
/// reserves.
#[test]
fn lenders_pay_for_the_deficits_of_a_peg() {
    let start = crate::fx::RESERVES_START;
    let (alone, left, _) = sold(false, 0.01, 12);
    assert!(!alone && left < 1e-6, "{left}");
    let (holds, kept, lent) = sold(true, 0.01, 12);
    assert!(holds && lent > start, "{lent}");
    assert!((kept - start).abs() < 0.02 * start, "{kept}");
}

/// Once the country owes P347 of a year's output, its reserves pay, and then the peg falls.
#[test]
fn lenders_stop_when_a_country_owes_too_much() {
    let (holds, kept, lent) = sold(true, 0.05, 10);
    assert!(holds && kept < 0.5 * crate::fx::RESERVES_START, "{kept}");
    assert!((lent - LENT).abs() < 1e-6, "{lent}");
    assert!(!sold(true, 0.05, 12).0);
}

/// The section needs currencies, and a snapshot keeps it.
#[test]
fn lent_deficits_restore_exactly() {
    assert!(switch(&mut world(), "section.lent_deficits", 1.0).is_err());
    let mut w = pegged(SECTIONS);
    switch(&mut w, "section.lent_deficits", 1.0).unwrap();
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    for _ in 0..3 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
    }
    let w = sim.world();
    assert_eq!(w.lent_deficits.as_ref().unwrap().kept.len(), 4);
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.lent_deficits, w.lent_deficits);
}
