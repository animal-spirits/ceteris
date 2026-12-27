//! The test of RFC 0644: without banks, enterprises invest only what their own money pays for.

use super::rfc0597::run;
use super::*;
use crate::sections::switch;

/// Without banks, a country whose enterprises want ten times the capital goods they did orders what it can pay for, and its
/// prices do not run away.
#[test]
fn orders_beyond_what_firms_can_pay_do_not_drive_prices() {
    let mut inputs = crate::fixture::invest_world();
    inputs.goods.name[8] = "Construction".into();
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let mut w = EconWorld::new(Arc::new(inputs), params, trade);
    for s in ["section.capital", "section.investment_rule"] {
        switch(&mut w, s, 1.0).unwrap();
    }
    let w = run(w, 12);
    let level = |w: &EconWorld| crate::systems::price_levels(w)[0];
    let calm = level(&run(w.clone(), 72));
    let mut eager = w;
    let own: Vec<bool> = (eager.inputs.enterprises.province.iter())
        .map(|&i| eager.inputs.country_of(i as usize) == 0)
        .collect();
    let capital = eager.capital.as_mut().unwrap();
    let orders = &mut capital.rule.as_mut().unwrap().reference;
    for (x, _) in (orders.chunks_mut(capital.classes).zip(&own)).filter(|(_, own)| **own) {
        x.iter_mut().for_each(|x| *x *= 10.0);
    }
    let eager = level(&run(eager, 72));
    assert!(eager < 2.0 * calm, "{eager} {calm}");
}
