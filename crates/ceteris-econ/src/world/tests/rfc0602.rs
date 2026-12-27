//! The tests of RFC 0602: enterprises refill their stock of local goods over months.

use super::*;
use crate::sections::switch;
use crate::systems::LOCAL_REFILL;

/// The first month's orders with a part of every enterprise's stock gone, `section.local_refill` at `on`.
fn world(kept: f64, on: bool) -> EconWorld {
    let mut w = invest_world();
    switch(&mut w, "section.local_refill", f64::from(u8::from(on))).unwrap();
    let ng = w.inputs.n_goods();
    for e in 0..w.inputs.n_enterprises() {
        let account = w.layout.accounts.enterprise[e];
        for g in 0..ng {
            let held = w.ledger.goods(account, g);
            w.ledger.destroy(account, g, held * (1.0 - kept));
        }
    }
    crate::systems::demand(&mut w);
    w
}

/// A month's order of a local good closes P229 of the gap to its target, that of a traded good all of it.
#[test]
fn a_month_closes_part_of_the_gap_of_local_goods() {
    let (whole, part) = (world(0.5, false), world(0.5, true));
    let (ng, nt) = (whole.inputs.n_goods(), whole.inputs.goods.traded);
    let mut local = 0;
    for (c, (&all, &some)) in (whole.scratch.ent_order.iter())
        .zip(&part.scratch.ent_order)
        .enumerate()
    {
        if c % ng < nt {
            assert_eq!(some, all, "traded good {}", c % ng);
        } else if all > 0.0 {
            assert!((some / all - LOCAL_REFILL).abs() < 1e-12, "{some} of {all}");
            local += 1;
        }
    }
    assert!(local > 0);
}

/// A full stock orders nothing, and the switch changes nothing there.
#[test]
fn a_full_stock_of_local_goods_orders_nothing() {
    let (off, on) = (world(1.0, false), world(1.0, true));
    let ng = off.inputs.n_goods();
    let total = |w: &EconWorld| -> f64 {
        let nt = w.inputs.goods.traded;
        let rows = w.scratch.ent_order.chunks(ng);
        rows.flat_map(|row| &row[nt..]).sum()
    };
    let gone = world(0.5, false);
    assert!(total(&on) <= total(&off));
    assert!(
        total(&off) < 0.01 * total(&gone),
        "{} {}",
        total(&off),
        total(&gone)
    );
}

#[test]
fn the_switch_survives_a_snapshot() {
    for on in [false, true] {
        let (_, back) = round_trip(&world(0.5, on));
        assert_eq!(back.gradual_refill, on);
    }
}
