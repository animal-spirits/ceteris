//! Sellers that are short of goods ask at least what the goods cost them (DESIGN 8.2; RFC 0626). The price rule reads orders,
//! goods and stock, not costs, so a good whose inputs grow dearer can sell below cost for years while its makers close.

use crate::production::{labour_for_value_added, marginal_value_added, rho};
use crate::world::EconWorld;
use ceteris_core::real::Real;
use ceteris_trade::params::TradeParams;
use rayon::prelude::*;

/// The cost of the last unit of its orders in every market (province, good) with an enterprise (RFC 0641): its inputs at the
/// buyers' prices, and the wage over what one more worker adds where it employs enough to make its orders, or its normal labour
/// if that is less. At normal labour this is the full cost, with the normal return on capital, which the opening price of a
/// calibrated world is. Not finite where an input cannot be had. In the smoothed calibration build the lesser of the two labours
/// is a soft minimum (RFC 0672).
pub fn unit_costs<T: Real + Send + Sync>(w: &EconWorld<T>) -> Vec<(usize, T)> {
    costs_where(w, |_, _| true)
}

/// Those of the [`unit_costs`] that [`raise`] moves a price for, the others left out: where orders are filled, and where the cost
/// at normal labour, which no seller's passes, is too low to move the price by a bit (#2200). With tangents or in the smoothed build
/// all.
pub fn raising_costs<T: Real + Send + Sync>(w: &EconWorld<T>) -> Vec<(usize, T)> {
    if T::TANGENTS || w.markets.smooth.is_some() {
        return unit_costs(w);
    }
    let ng = w.inputs.n_goods();
    let share: Vec<f64> = (0..w.markets.price.len())
        .map(|x| match w.markets.active[x] {
            true => unfilled_at(w, x, ng).value(),
            false => 0.0,
        })
        .collect();
    costs_where(w, |x, most| {
        let price = w.markets.price[x].value();
        share[x] > 0.0 && share[x] * (most() * ROUNDING - price) > price * HALF_A_BIT
    })
}

/// More than the rounding of a cost can add to it, as a factor.
const ROUNDING: f64 = 1.0 + 1e-9;

/// A rise of less than this part of a number leaves it as it is.
const HALF_A_BIT: f64 = f64::EPSILON / 8.0;

/// The [`unit_costs`] of the markets that are `needed`, asked with the market and what its cost is at most.
fn costs_where<T: Real + Send + Sync>(
    w: &EconWorld<T>,
    needed: impl Fn(usize, &dyn Fn() -> f64) -> bool + Sync,
) -> Vec<(usize, T)> {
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
    let supply: Vec<f64> = (0..inp.n_provinces())
        .map(|i| w.labour_supply(i) / lay.labour_supply[i])
        .collect();
    let least_added: Vec<f64> = (supply.iter())
        .map(|&x| match x > 1.0 {
            true => libm::pow(x, rho.value() - 1.0),
            false => 1.0,
        })
        .collect();
    // so that what an enterprise doesn't use adds 0 to a sum over all goods, and what can't be had makes it huge
    let finite: Vec<f64> = (index.iter()).map(|p| p.value().min(f64::MAX)).collect();
    (0..inp.n_enterprises())
        .into_par_iter()
        .filter_map(|e| {
            let (i, x) = (ent.province[e] as usize, market(e));
            let (a, l0) = crate::systems::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
            // normal labour follows the workforce (RFC 0665)
            let normal = c(l0 * supply[i]);
            let province = i * ng..(i + 1) * ng;
            let (a, va0, l0) = (c(a), c(ent.va0[e]), c(l0));
            let (s_l, a_va) = (c(inp.ent_s_l(e)), c(lay.a_va[e]));
            // at a labour of x times its base one more worker adds at least `least_added[i]`, min(1, x^(rho - 1)), times a VA0 s_L / L0
            let most = || {
                let least = (a * va0 * s_l / l0).value() * least_added[i];
                let inputs = roughly_summed(&lay.coef[e], &finite[province.clone()]);
                inputs + (a_va * w.wage[i]).value() / least
            };
            if !needed(x, &most) {
                return None;
            }
            let mut inputs = c(0.0);
            for (k, &p) in index[province]
                .iter()
                .enumerate()
                .filter(|(k, _)| lay.coef[e][*k] > 0.0)
            {
                inputs += c(lay.coef[e][k]) * p;
            }
            let labour = if w.output[e].value() > 0.0 {
                let ordered =
                    orders(&w.markets.demand, &w.scratch.unserved, x) * w.output[e] / made[x];
                let needed = labour_for_value_added(ordered * a_va, a, va0, l0, s_l, rho);
                least(needed, normal, w.markets.smooth)
            } else {
                normal
            };
            let more = marginal_value_added(a, va0, l0, s_l, rho, labour);
            Some((x, inputs + a_va * w.wage[i] / more))
        })
        .collect()
}

/// The sum of `x` times `y`, four at a time, so its last bits are those of another order of summing.
fn roughly_summed(x: &[f64], y: &[f64]) -> f64 {
    let ((x, x_rest), (y, y_rest)) = (x.as_chunks::<4>(), y.as_chunks::<4>());
    let mut lanes = [0.0; 4];
    for (x, y) in x.iter().zip(y) {
        for (sum, (x, y)) in lanes.iter_mut().zip(x.iter().zip(y)) {
            *sum += x * y;
        }
    }
    let rest: f64 = x_rest.iter().zip(y_rest).map(|(x, y)| x * y).sum();
    lanes[0] + lanes[1] + lanes[2] + lanes[3] + rest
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

/// The months of orders of good `g` that sellers keep in stock whatever is ordered: none where prices look at warehouses.
fn kept(stocked: bool, trade: &TradeParams, g: usize) -> f64 {
    if stocked { 0.0 } else { trade.coverage[g] }
}

/// The share of market `x`'s orders that sellers cannot fill.
fn unfilled_at<T: Real>(w: &EconWorld<T>, x: usize, ng: usize) -> T {
    let m = &w.markets;
    let target = T::cst(kept(w.stocked_prices, &w.trade, x % ng)) * m.demand[x];
    let orders = orders(&m.demand, &w.scratch.unserved, x);
    unfilled(orders, m.supply[x], m.inventory[x], target, m.smooth)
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
            let target = T::cst(kept(stocked, &w.trade, x % ng)) * demand[x];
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
