//! Sellers that are short of goods ask at least what the goods cost them (DESIGN 8.2; RFC 0626). The price rule reads orders,
//! goods and stock, not costs, so a good whose inputs grow dearer can sell below cost for years while its makers close.

use crate::world::EconWorld;

/// The full cost of a unit in every market (province, good) with an enterprise: its inputs at the buyers' prices, and the
/// value added at which the enterprise would employ its normal labour at the going wage, `w L0 / (s_L A VA0)`, which holds the
/// wages and the normal return on its capital. The opening price of a calibrated world is this cost. Not finite where an input
/// cannot be had.
pub fn unit_costs(w: &EconWorld) -> Vec<(usize, f64)> {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let (ng, ent) = (inp.n_goods(), &inp.enterprises);
    let buyer = crate::systems::buyer_index(w);
    let index = buyer.as_deref().unwrap_or(&w.price_index);
    (0..inp.n_enterprises())
        .map(|e| {
            let i = ent.province[e] as usize;
            let (a, l0) = crate::systems::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
            let row = &index[i * ng..(i + 1) * ng];
            let inputs: f64 = (row.iter().enumerate())
                .map(|(k, p)| (lay.coef[e][k], p))
                .filter(|(coef, _)| *coef > 0.0)
                .map(|(coef, p)| coef * p)
                .sum();
            let value_added = w.wage[i] * l0 / (inp.ent_s_l(e) * a * ent.va0[e]);
            (
                i * ng + usize::from(ent.good[e]),
                inputs + lay.a_va[e] * value_added,
            )
        })
        .collect()
}

/// Raises the new price of each market with more orders than goods to its full cost of `costs`, by no more than the clip of
/// the price rule over its `last` price.
pub fn raise(w: &mut EconWorld, costs: &[(usize, f64)], last: &[f64]) {
    let most = libm::exp(w.trade.c_max);
    let m = &mut w.markets;
    for &(x, cost) in costs {
        if m.active[x] && m.demand[x] > m.supply[x] && cost.is_finite() {
            m.price[x] = m.price[x].max(cost.min(last[x] * most));
        }
    }
}
