//! The tests of RFC 0590: firms that enter and leave each enterprise.

use super::rfc0589::united_states;
use super::*;
use crate::entry_exit::{Cell, DEATH};
use crate::sections::switch;

fn world(banks: bool, firms: bool) -> EconWorld {
    let mut inputs = crate::fixture::invest_world();
    inputs.banks = Some(Arc::new(vec![Some(united_states()); inputs.n_countries()]));
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let mut w = EconWorld::new(Arc::new(inputs), params, trade);
    switch(&mut w, "section.banks", f64::from(u8::from(banks))).unwrap();
    switch(&mut w, "section.entry_exit", f64::from(u8::from(firms))).unwrap();
    w
}

fn run(w: EconWorld, ticks: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

fn cells(w: &EconWorld) -> &[Cell] {
    &w.firms.as_ref().unwrap().cells
}

/// Scales the productivity of enterprise `e`'s base by `x`, seen by the run as a shock at tick 0.
fn overdraw(w: &mut EconWorld, e: usize, caps: i64) {
    let to = w.layout.accounts.pop[0];
    let from = w.layout.accounts.enterprise[e];
    w.ledger
        .transfer(SALE, from, to, caps * w.layout.ent_loss_cap[e]);
}

#[test]
fn entry_exit_off_equals_fixed_mass_path() {
    let moved = |w: &EconWorld| (w.output.clone(), w.markets.price.clone(), w.income.clone());
    let off = run(world(false, false), 24);
    // an untouched cell has factor 1, so no month before the first step can differ
    assert_eq!(
        moved(&run(world(false, true), 3)),
        moved(&run(world(false, false), 3))
    );
    assert!(off.firms.is_none());
    // the fixture starts within rounding of its steady state, and its firms stay near the base
    for c in cells(&run(world(false, true), 24)) {
        assert!(
            (c.size - 1.0).abs() < 0.05 && (c.count - 1.0).abs() < 0.15,
            "{c:?}"
        );
    }
}

/// An enterprise whose debt its bank writes off loses that share of its firms, and with fewer
/// manufacturing firms a cell makes less from the same inputs.
#[test]
fn a_write_off_closes_firms() {
    let e = 6;
    let quarter = |caps: i64| {
        let mut w = world(true, true);
        if caps > 0 {
            overdraw(&mut w, e, caps);
        }
        run(w, 3)
    };
    let (calm, hit) = (quarter(0), quarter(2));
    let (a, b) = (cells(&calm)[e], cells(&hit)[e]);
    assert!(b.count < a.count - DEATH, "{a:?} {b:?}");
    assert!(b.size < a.size - DEATH);
}

/// An enterprise with a tenth less of firm size makes that much less a month, to the power of its good's returns to firms.
#[test]
fn an_enterprise_with_fewer_firms_makes_less() {
    let mut fewer = world(false, true);
    let firms = fewer.firms.as_mut().unwrap();
    let e = (0..firms.scale.len())
        .max_by(|&a, &b| firms.scale[a].total_cmp(&firms.scale[b]))
        .unwrap();
    assert!(firms.scale[e] > 0.0);
    firms.cells[e].size = 0.9;
    let factor = firms.factor(e);
    let made = |w: EconWorld| run(w, 1).output[e];
    let less = made(fewer) / made(world(false, true));
    assert!(less < 1.0 && less > factor - 0.05, "{less} at {factor}");
}

#[test]
fn entry_and_exit_survive_a_snapshot() {
    let mut w = world(true, true);
    overdraw(&mut w, 3, 4);
    for ticks in [2, 4] {
        let w = run(w.clone(), ticks);
        let (_, back) = round_trip(&w);
        assert_eq!(back.firms, w.firms);
    }
}
