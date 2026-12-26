//! The tests of RFC 0641: a seller short of goods asks what its orders cost to make.

use super::*;
use crate::full_cost::unit_costs;
use crate::production::{labour_target_uncapped, rho, value_added};
use crate::sections::switch;

/// The cost is the price at which the enterprise's own hiring rule makes what is ordered. It grows with the orders until the
/// enterprise employs its normal labour, and there it is the cost of a full plant whatever more is ordered.
#[test]
fn the_cost_is_the_price_at_which_the_orders_are_made() {
    let mut w = invest_world();
    switch(&mut w, "section.full_cost", 1.0).unwrap();
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world().clone();
    let (inp, lay, ng) = (w.inputs(), w.layout(), w.inputs().n_goods());
    let r = rho(w.params().sigma_fl);
    for e in 0..inp.n_enterprises() {
        let i = inp.enterprises.province[e] as usize;
        let x = i * ng + usize::from(inp.enterprises.good[e]);
        let (a, l0) = crate::systems::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
        let (va0, s_l, a_va) = (inp.enterprises.va0[e], inp.ent_s_l(e), lay.a_va[e]);
        let full = a * va0 / a_va;
        let cost = |orders: f64| {
            let mut w = w.clone();
            w.output[e] = 0.4 * full;
            w.markets.demand[x] = orders * full;
            unit_costs(&w)[e].1
        };
        let plant = a_va * w.wage[i] * l0 / (s_l * a * va0);
        let inputs = cost(1.0) - plant;
        for orders in [0.41, 0.7, 0.95] {
            let p = (cost(orders) - inputs) / a_va;
            let labour = labour_target_uncapped(p, w.wage[i], a, va0, l0, s_l, r);
            let made = value_added(a, va0, l0, s_l, r, labour) / a_va;
            assert!(
                (made / (orders * full) - 1.0).abs() < 1e-6,
                "enterprise {e}: {made}"
            );
        }
        assert!(cost(0.41) < cost(0.7) && cost(0.7) < cost(0.95) && cost(0.95) < cost(1.0));
        assert_eq!(cost(1.0).to_bits(), cost(3.0).to_bits());
    }
}
