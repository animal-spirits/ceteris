//! Sellers that are short of goods ask at least what the goods cost them (DESIGN 8.2; RFC 0626). The price rule reads orders,
//! goods and stock, not costs, so a good whose inputs grow dearer can sell below cost for years while its makers close.

use crate::production::{labour_for_value_added, marginal_value_added, rho};
use crate::world::EconWorld;

/// The cost of the last unit of its orders in every market (province, good) with an enterprise (RFC 0641): its inputs at the
/// buyers' prices, and the wage over what one more worker adds where it employs enough to make its orders, or its normal labour
/// if that is less. At normal labour this is the full cost, with the normal return on capital, which the opening price of a
/// calibrated world is. Not finite where an input cannot be had.
pub fn unit_costs(w: &EconWorld) -> Vec<(usize, f64)> {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let (ng, ent) = (inp.n_goods(), &inp.enterprises);
    let buyer = crate::systems::buyer_index(w);
    let index = buyer.as_deref().unwrap_or(&w.price_index);
    let market = |e: usize| ent.province[e] as usize * ng + usize::from(ent.good[e]);
    let rho = rho(w.params.sigma_fl);
    let mut made = vec![0.0; w.markets.price.len()];
    for e in 0..inp.n_enterprises() {
        made[market(e)] += w.output[e];
    }
    (0..inp.n_enterprises())
        .map(|e| {
            let (i, x) = (ent.province[e] as usize, market(e));
            let (a, l0) = crate::systems::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
            let row = &index[i * ng..(i + 1) * ng];
            let inputs: f64 = (row.iter().enumerate())
                .map(|(k, p)| (lay.coef[e][k], p))
                .filter(|(coef, _)| *coef > 0.0)
                .map(|(coef, p)| coef * p)
                .sum();
            let (va0, s_l) = (ent.va0[e], inp.ent_s_l(e));
            let a_va = lay.a_va[e];
            let labour = if w.output[e] > 0.0 {
                let ordered = w.markets.demand[x] * w.output[e] / made[x];
                labour_for_value_added(ordered * a_va, a, va0, l0, s_l, rho).min(l0)
            } else {
                l0
            };
            let more = marginal_value_added(a, va0, l0, s_l, rho, labour);
            (x, inputs + a_va * w.wage[i] / more)
        })
        .collect()
}

/// Whether a seller cannot fill its `orders`: they are more than what it made and what it holds above its target stock (RFC 0664).
/// With the margin of [`crate::systems::cap_cuts`], since at rest the two are equal but for rounding.
fn short(orders: f64, made: f64, stock: f64, target: f64) -> bool {
    crate::systems::cap_cuts(orders, made + (stock - target).max(0.0))
}

/// Raises the new price of each market that is [`short`] of goods to its full cost of `costs`, by no more than the clip of
/// the price rule over its `last` price.
pub fn raise(w: &mut EconWorld, costs: &[(usize, f64)], last: &[f64]) {
    let most = libm::exp(w.trade.c_max);
    let ng = w.inputs.n_goods();
    let m = &mut w.markets;
    for &(x, cost) in costs {
        let target = w.trade.coverage[x % ng] * m.demand[x];
        if m.active[x]
            && short(m.demand[x], m.supply[x], m.inventory[x], target)
            && cost.is_finite()
        {
            m.price[x] = m.price[x].max(cost.min(last[x] * most));
        }
    }
}
