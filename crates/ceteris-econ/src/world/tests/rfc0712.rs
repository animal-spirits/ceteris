//! The tests of RFC 0712: oil at a price that the whole world sets, from fields that answer it slowly.

use super::*;
use crate::edit::EditError;
use crate::oil_market::{FIELD_SPEED, FIELDS, USE};
use crate::sections::switch;

const OIL: &str = "section.oil_market";

fn with_oil() -> EconWorld {
    let mut w = world();
    switch(&mut w, OIL, 1.0).unwrap();
    w
}

fn sim(w: EconWorld) -> Sim<EconWorld> {
    Sim::new(w, crate::systems::schedule(), crate::systems::SEED)
}

/// Mean log price of oil over the provinces that sell it.
fn price(w: &EconWorld) -> f64 {
    let ng = w.inputs.n_goods();
    let sold = |i: &usize| w.markets.supply[i * ng + 1] > 0.0;
    let of: Vec<usize> = (0..w.inputs.n_provinces()).filter(sold).collect();
    of.iter()
        .map(|i| libm::log(w.markets.price[i * ng + 1]))
        .sum::<f64>()
        / of.len() as f64
}

/// Where fields make a twentieth less for two months, oil gets dearer by more with the section on, and cheaper where they make more.
#[test]
fn what_the_world_lacks_moves_the_price() {
    let moved = |on: bool, by: f64| {
        let path = |by: f64| {
            let mut s = sim(if on { with_oil() } else { world() });
            s.run_until(3).unwrap();
            s.world_mut().scale_fields(by);
            s.run_until(5).unwrap();
            price(s.world())
        };
        path(by) - path(1.0)
    };
    let (less, more) = (moved(true, 0.95), moved(true, 1.05));
    assert!(less > 0.1 && more < -0.1, "{less} {more}");
    assert!(less > 5.0 * moved(false, 0.95).abs(), "{less}");
}

/// Users who need a twentieth more fuel for the same work do so at once, and no more than before when the need ends.
#[test]
fn a_need_for_fuel_comes_and_goes() {
    let mut w = world();
    switch(&mut w, "section.fuel_saving", 1.0).unwrap();
    let before = w.layout.coef.clone();
    let maker = (0..before.len()).find(|&e| before[e][1] > 0.0).unwrap();
    w.need_fuel(0.05);
    let more = w.layout.coef[maker][1] / before[maker][1];
    assert!((libm::log(more) - 0.05).abs() < 1e-12, "{more}");
    w.need_fuel(-0.05);
    let left = w.layout.coef[maker][1] / before[maker][1];
    assert!((left - 1.0).abs() < 1e-12, "{left}");
}

/// Fields make a little more in the month after their price rose by a tenth, however much one more worker would earn them.
#[test]
fn fields_answer_slowly() {
    let mut w = with_oil();
    let ng = w.inputs.n_goods();
    let fields = w.oil_market.as_ref().unwrap().fields.clone();
    assert!(!fields.is_empty());
    for p in w.markets.price.iter_mut().skip(1).step_by(ng) {
        *p *= 1.1;
    }
    w.answer_oil_prices();
    let market = w.oil_market.clone().unwrap();
    let due = FIELD_SPEED * FIELDS * libm::log(1.1);
    for x in market.answers(w.inputs.n_enterprises()).iter().flatten() {
        assert!((x - due).abs() < 1e-12, "{x} {due}");
    }
}

/// Firms burn less oil for the same work where it got dearer, but fields and refineries take what they took, and all burn as before with
/// the section off again.
#[test]
fn firms_burn_less_of_what_is_dear() {
    let mut w = with_oil();
    let ng = w.inputs.n_goods();
    let before = w.layout.coef.clone();
    // what weights oil has among consumer prices goes into them as well
    for p in w.price_index.iter_mut().skip(1).step_by(ng) {
        *p *= 1.1;
    }
    w.answer_oil_prices();
    let good = &w.inputs.enterprises.good;
    for (e, coef) in before.iter().enumerate().filter(|(_, c)| c[1] > 0.0) {
        let less = libm::log(w.layout.coef[e][1] / coef[1]);
        if good[e] == 1 {
            assert_eq!(less, 0.0);
        } else {
            let due = -USE * libm::log(1.1);
            assert!(
                less < 0.0 && (less - due).abs() < 0.2 * due.abs(),
                "{less} {due}"
            );
        }
    }
    switch(&mut w, OIL, 0.0).unwrap();
    assert_eq!(w.layout.coef, before);
}

/// It can't share the price with a rule that sets it as well, nor open where no good is oil.
#[test]
fn it_refuses_what_it_does_not_fit() {
    let mut w = world();
    w.trade.anchor = Some(ceteris_trade::PriceAnchor::default());
    let refused = switch(&mut w, OIL, 1.0);
    assert!(
        matches!(refused, Err(EditError::Excludes { .. })),
        "{refused:?}"
    );
    let mut w = world();
    Arc::make_mut(&mut w.inputs).goods.name[1] = "Wine".into();
    let refused = switch(&mut w, OIL, 1.0);
    assert!(
        matches!(refused, Err(EditError::NoTable { .. })),
        "{refused:?}"
    );
}

/// Read back from a snapshot it goes on with the same bits, and off again it leaves none.
#[test]
fn the_oil_market_survives_a_snapshot() {
    let mut s = sim(with_oil());
    s.run_until(2).unwrap();
    s.world_mut().scale_fields(0.95);
    s.run_until(6).unwrap();
    let w = s.world().clone();
    let bytes = canonical(6, &w);
    let (_, back) = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap();
    assert_eq!(back.oil_market, w.oil_market);
    assert_eq!(canonical(6, &back), bytes);
    let mut w = world();
    let before = canonical(0, &w);
    switch(&mut w, OIL, 1.0).unwrap();
    assert_ne!(canonical(0, &w), before);
    switch(&mut w, OIL, 0.0).unwrap();
    assert_eq!(canonical(0, &w), before);
}
