//! Sellers that are short of goods ask at least what the goods cost them (DESIGN 8.2; RFC 0626). The price rule reads orders,
//! goods and stock, not costs, so a good whose inputs grow dearer can sell below cost for years while its makers close.

use crate::production::{labour_for_value_added, marginal_value_added, rho};
use crate::world::EconWorld;
use ceteris_core::real::Real;
use rayon::prelude::*;

/// The cost of the last unit of its orders in every market (province, good) with an enterprise (RFC 0641): its inputs at the
/// buyers' prices, and the wage over what one more worker adds where it employs enough to make its orders, or its normal labour
/// if that is less. At normal labour this is the full cost, with the normal return on capital, which the opening price of a
/// calibrated world is. Not finite where an input cannot be had. In the smoothed calibration build the lesser of the two labours
/// is a soft minimum (RFC 0672).
pub fn unit_costs<T: Real + Send + Sync>(w: &EconWorld<T>) -> Vec<(usize, T)> {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let (ng, ent) = (inp.n_goods(), &inp.enterprises);
    let buyer = crate::systems::buyer_index(w);
    let index = buyer.as_deref().unwrap_or(&w.price_index);
    let market = |e: usize| ent.province[e] as usize * ng + usize::from(ent.good[e]);
    let c = T::cst;
    let rho = rho(w.seeds.param::<T>("econ.sigma_fl", w.params.sigma_fl));
    let mut made = vec![c(0.0); w.markets.price.len()];
    for e in 0..inp.n_enterprises() {
        made[market(e)] += w.output[e];
    }
    (0..inp.n_enterprises())
        .into_par_iter()
        .map(|e| {
            let (i, x) = (ent.province[e] as usize, market(e));
            let (a, l0) = crate::systems::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
            // normal labour follows the workforce (RFC 0665)
            let normal = c(l0 * (w.labour_supply(i) / lay.labour_supply[i]));
            let row = &index[i * ng..(i + 1) * ng];
            let mut inputs = c(0.0);
            for (k, &p) in row
                .iter()
                .enumerate()
                .filter(|(k, _)| lay.coef[e][*k] > 0.0)
            {
                inputs += c(lay.coef[e][k]) * p;
            }
            let (a, va0, l0) = (c(a), c(ent.va0[e]), c(l0));
            let (s_l, a_va) = (c(inp.ent_s_l(e)), c(lay.a_va[e]));
            let labour = if w.output[e].value() > 0.0 {
                let ordered =
                    orders(&w.markets.demand, &w.scratch.unserved, x) * w.output[e] / made[x];
                let needed = labour_for_value_added(ordered * a_va, a, va0, l0, s_l, rho);
                least(needed, normal, w.markets.smooth)
            } else {
                normal
            };
            let more = marginal_value_added(a, va0, l0, s_l, rho, labour);
            (x, inputs + a_va * w.wage[i] / more)
        })
        .collect()
}

/// The orders of market x: its demand, and what enterprises went without because it was short (`Scratch::unserved`, RFC 0667).
fn orders<T: Real>(demand: &[T], unserved: &[T], x: usize) -> T {
    match unserved.get(x) {
        Some(&u) => demand[x] + u,
        None => demand[x],
    }
}

/// The lesser of `x` and `y`, `y` above 0; at the temperature `smooth` of a calibration build the soft minimum of them over `y`
/// (ADR 0530).
fn least<T: Real>(x: T, y: T, smooth: Option<f64>) -> T {
    match smooth {
        Some(tau) => y * (x / y).soft_min(T::cst(1.0), tau),
        None => x.min(y),
    }
}

/// `x` where it is above 0 and else 0; at the temperature `smooth` its soft maximum with 0.
fn above_zero<T: Real>(x: T, smooth: Option<f64>) -> T {
    match smooth {
        Some(tau) => -(-x).soft_min(T::cst(0.0), tau),
        None => x.max(T::cst(0.0)),
    }
}

/// The share of the `orders` that sellers cannot fill from what they made and what they hold above the stock `target` that they
/// keep (RFC 0664), in [0, 1]. Neither part has a kink in the smoothed build.
fn unfilled<T: Real>(orders: T, made: T, stock: T, target: T, smooth: Option<f64>) -> T {
    let zero = T::cst(0.0);
    if orders.value() <= 0.0 {
        return zero;
    }
    let spare = if smooth.is_some() {
        orders * above_zero((stock - target) / orders, smooth)
    } else {
        above_zero(stock - target, None)
    };
    above_zero(T::cst(1.0) - (made + spare) / orders, smooth)
}

/// Raises the new price of each market toward its full cost of `costs` by the share of its orders that sellers cannot fill
/// ([`unfilled`]). Where prices look at warehouses (`section.stocked_prices`), that term answers a stock below its target, and here
/// all of it counts as goods (ADR 1304). The clip of the price rule does not bound it (RFC 0682): makers that need each other's
/// goods and all rise by the clip keep the relative prices at which they closed. `costs` come province by province.
pub fn raise<T: Real + Send + Sync>(w: &mut EconWorld<T>, costs: &[(usize, T)]) {
    let (ng, stocked) = (w.inputs.n_goods(), w.stocked_prices);
    let (m, unserved) = (&mut w.markets, &w.scratch.unserved);
    let (smooth, block) = (m.smooth, 256 * ng);
    let (demand, supply, inventory, active) = (&m.demand, &m.supply, &m.inventory, &m.active);
    let by_block = |x: usize| costs.partition_point(|c| c.0 / ng * ng < x);
    (m.price.par_chunks_mut(block).enumerate()).for_each(|(b, prices)| {
        let first = b * block;
        for &(x, cost) in &costs[by_block(first)..by_block(first + block)] {
            let price = &mut prices[x - first];
            let kept = if stocked {
                0.0
            } else {
                w.trade.coverage[x % ng]
            };
            let target = T::cst(kept) * demand[x];
            if active[x]
                && cost.value().is_finite()
                && (smooth.is_some() || cost.value() > price.value())
            {
                let orders = orders(demand, unserved, x);
                let share = unfilled(orders, supply[x], inventory[x], target, smooth);
                *price = match smooth {
                    Some(_) => {
                        let above = above_zero(cost / *price - T::cst(1.0), smooth);
                        *price + *price * share * above
                    }
                    None => *price + share * (cost - *price),
                };
            }
        }
    });
}
