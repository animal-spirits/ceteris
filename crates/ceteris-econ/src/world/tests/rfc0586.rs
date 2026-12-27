//! RFC 0586's tests: fuel taxes and subsidies as scenario edits.

use super::*;
use crate::edit::{EditError, apply_edit};
use crate::energy_policy::{EnergyPolicy, EnergyWedges};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

/// Refined fuels in [`fuel_world`].
const FUEL: usize = 2;

fn policy(target: &str, op: EditOp, value: f64) -> Edit {
    Edit {
        tick: 0,
        source: EditSource::User,
        god: false,
        kind: EditKind::Policy,
        target: target.into(),
        value,
        op,
        query: None,
    }
}

/// The fiscal world whose countries have taxed refined fuels since the base, at `tax` minor
/// units each.
fn fuel_world(tax: i128) -> EconWorld {
    let fuel = EnergyWedges {
        wedge: [0, tax, 0],
        base: [0, tax, 0],
    };
    let w = fiscal_world();
    let countries = vec![fuel; w.inputs().n_countries()];
    w.with_energy_policy(EnergyPolicy {
        goods: [1, FUEL, 7],
        countries,
    })
}

/// The run of [`fuel_world`] to tick 15, without and with `edit` applied at tick 3.
fn beside(tax: i128, edit: &Edit) -> [EconWorld; 2] {
    [false, true].map(|edited| {
        let mut s = Sim::new(
            fuel_world(tax),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        if edited {
            apply_edit(s.world_mut(), edit).unwrap();
        }
        s.run_until(15).unwrap_or_else(|v| panic!("{v}"));
        s.world().clone()
    })
}

/// The fuel country `c`'s households order this tick.
fn households(w: &EconWorld, c: usize) -> f64 {
    let ng = w.inputs().n_goods();
    (w.layout.country_pops[c].iter())
        .map(|&k| w.scratch.pop_demand[k as usize * ng + FUEL])
        .sum()
}

fn tax(w: &EconWorld, c: usize) -> i128 {
    w.energy.as_ref().unwrap().countries[c].wedge[1]
}

/// Doubling country 1's fuel tax doubles the amount on a unit, brings in more than half as much
/// again after a year although households buy less, and leaves the other countries' tax.
#[test]
fn a_higher_fuel_tax_cuts_purchases_and_raises_receipts() {
    let start = MINOR_PER_UNIT as i128 / 5;
    let [base, more] = beside(start, &policy("energy_tax.1.1", EditOp::Mul, 2.0));
    assert_eq!(
        [0, 1, 2, 3].map(|c| tax(&more, c)),
        [start, 2 * start, start, start]
    );
    let receipts = |w: &EconWorld| w.scratch.fiscal.wedges[1][0];
    assert!(households(&more, 1) < 0.9 * households(&base, 1));
    assert!(2 * receipts(&more) > 3 * receipts(&base));
}

/// A set tax is a share of what the good cost at the base in the country, in the country's money
/// now, and 0 ends it. Below 0 the government pays, and households buy more.
#[test]
fn a_fuel_tax_is_set_as_a_share_of_the_base_cost() {
    let inp = world().inputs().clone();
    let cost: Vec<f64> = (0..inp.n_provinces())
        .filter(|&i| inp.country_of(i) == 1)
        .map(|i| inp.provinces.base_price[i][FUEL] * MINOR_PER_UNIT)
        .collect();
    let mut w = fuel_world(0);
    apply_edit(&mut w, &policy("energy_tax.1.1", EditOp::Set, 0.5)).unwrap();
    let share = |p: &f64| tax(&w, 1) as f64 / p;
    assert!(cost.iter().any(|p| share(p) <= 0.5) && cost.iter().any(|p| share(p) >= 0.5));
    apply_edit(&mut w, &policy("energy_tax.1.1", EditOp::Set, 0.0)).unwrap();
    assert_eq!(tax(&w, 1), 0);
    let mut cur = fuel_world(0).with_currencies((0..inp.n_countries() as u32).collect());
    cur.currencies.as_mut().unwrap().unit[1] = 2.0;
    apply_edit(&mut cur, &policy("energy_tax.1.1", EditOp::Set, 0.25)).unwrap();
    apply_edit(&mut w, &policy("energy_tax.1.1", EditOp::Set, 0.5)).unwrap();
    assert_eq!(tax(&cur, 1), tax(&w, 1));

    let [base, less] = beside(0, &policy("energy_tax.1.1", EditOp::Set, -0.2));
    let [paid_in, paid_out] = less.scratch.fiscal.wedges[1];
    assert!(paid_in == 0 && paid_out > 0);
    assert!(households(&less, 1) > 1.1 * households(&base, 1));
}

#[test]
fn a_fuel_tax_out_of_range_is_refused_before_anything_changes() {
    let mut w = fuel_world(100);
    let before = canonical(0, &w);
    for (target, op, v) in [
        ("energy_tax.4.1", EditOp::Set, 0.1),
        ("energy_tax.0.3", EditOp::Set, 0.1),
        ("energy_tax.0.1", EditOp::Set, -1.0),
        ("energy_tax.0.1", EditOp::Set, f64::NAN),
        ("energy_tax.0.1", EditOp::Set, 1e300),
        ("energy_tax.0.1", EditOp::Mul, -1.0),
        ("energy_tax.0.1", EditOp::Mul, 1e300),
    ] {
        let got = apply_edit(&mut w, &policy(target, op, v));
        assert_eq!(got, Err(EditError::OutOfRange(target.into())), "{v}");
    }
    assert_eq!(canonical(0, &w), before);
    let got = apply_edit(
        &mut fiscal_world(),
        &policy("energy_tax.0.1", EditOp::Set, 0.1),
    );
    assert!(matches!(got, Err(EditError::NeedsSection { .. })));
}

/// A government that buys fuel owes the tax on it to itself: the receipts count it, no money
/// moves for it and the budget still meets the ledger every tick (RFC 0587).
#[test]
fn a_government_buying_fuel_taxes_itself_without_moving_money() {
    let mut w = fuel_world(MINOR_PER_UNIT as i128 / 5);
    let buys = policy(&format!("final_demand.1.{FUEL}"), EditOp::Set, 5e7);
    apply_edit(&mut w, &buys).unwrap();
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    let sc = &w.scratch.fiscal;
    let (all, own) = (sc.wedges[1][0], sc.own_wedges[1][0]);
    assert!(own > 0 && own < all, "{own} of {all}");
    assert_eq!(sc.own_wedges[0], [0, 0]);
    let gov = w.layout.accounts.government[1];
    let itself = |x: &ceteris_core::ledger::Entry| x.from == gov && x.to == gov;
    assert!(!w.ledger.journal().iter().any(itself));
}
