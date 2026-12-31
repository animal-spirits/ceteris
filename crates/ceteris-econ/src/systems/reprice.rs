//! T4 reprice: currency groups, the chained price index and the money anchor.

use super::*;
use crate::world::Spare;
use ceteris_trade::market::CLEARED_IN;

/// The currency of each province, 0 for all without the currency layer, and how many there are.
fn currency_groups(w: &EconWorld) -> (Vec<usize>, usize) {
    match &w.currencies {
        None => (vec![0; w.inputs.n_provinces()], 1),
        Some(c) => (
            (0..w.inputs.n_provinces())
                .map(|i| c.of_country[w.inputs.country_of(i)] as usize)
                .collect(),
            c.e.len(),
        ),
    }
}

/// The local-price index of each currency's cells: the world price index's weighted mean over
/// the cells of its provinces, in cell order.
fn local_indices(w: &EconWorld, group: &[usize], n: usize) -> Vec<f64> {
    let ng = w.inputs.n_goods();
    let (mut num, mut den) = (vec![0.0; n], vec![0.0; n]);
    let cells = w.layout.index_weights.chunks_exact(ng);
    for ((weights, prices), &k) in cells.zip(w.price_index.chunks_exact(ng)).zip(group) {
        for (&a, &p) in weights.iter().zip(prices).filter(|(_, p)| p.is_finite()) {
            num[k] += a * p;
            den[k] += a;
        }
    }
    num.iter().zip(&den).map(|(n, d)| n / d).collect()
}

/// The anchor's index under the E3 package (trade SPEC, Money-anchored rule), one per currency:
/// the level of the last repricing moved by the base-weight-by-last-price weighted mean log
/// change over cells bought at both repricings. Traded cells with a finite buyer price are
/// bought, local cells when they sold; a price nobody pays does not move the index.
fn chained_index(w: &mut EconWorld, group: &[usize], n: usize) -> Vec<f64> {
    let ng = w.inputs.n_goods();
    let traded = w.inputs.goods.traded;
    let mut bought = Vec::with_capacity(w.price_index.len());
    for (prices, sales) in (w.price_index.chunks_exact(ng)).zip(w.markets.sales.chunks_exact(ng)) {
        let cells = prices.iter().zip(sales).enumerate();
        bought.extend(cells.map(|(g, (p, &s))| p.is_finite() && (g < traded || s > 0.0)));
    }
    let levels = match &w.anchor_chain {
        None => local_indices(w, group, n),
        Some(prev) => {
            let before = match &w.currencies {
                Some(c) => c.chain_level.clone(),
                None => vec![prev.level],
            };
            let (mut num, mut den) = (vec![0.0; n], vec![0.0; n]);
            let cells = group.iter().flat_map(|&k| std::iter::repeat_n(k, ng));
            for ((c, &now), k) in bought.iter().enumerate().zip(cells) {
                if now && prev.bought[c] {
                    let share = w.layout.index_weights[c] * prev.price[c];
                    num[k] += share * libm::log(w.price_index[c] / prev.price[c]);
                    den[k] += share;
                }
            }
            (0..n)
                .map(|g| before[g] * libm::exp(if den[g] > 0.0 { num[g] / den[g] } else { 0.0 }))
                .collect()
        }
    };
    w.anchor_chain = Some(crate::world::AnchorChain {
        price: w.price_index.clone(),
        bought,
        level: levels[0],
    });
    if let Some(c) = &mut w.currencies {
        c.chain_level = levels.clone();
    }
    levels
}

/// Re-takes the money anchor's I0 and M0 of the currencies `which` at the current index and
/// money, as at a money edit (trade SPEC, Money-anchored rule; ADR 0675 at a union entry);
/// nothing before the anchor's first repricing, which takes them.
pub(crate) fn retake_money_anchor(w: &mut EconWorld, which: &[usize]) {
    let Some(a) = w.trade.anchor else {
        return;
    };
    if w.currencies
        .as_ref()
        .is_none_or(|c| c.base_index.is_empty())
    {
        return;
    }
    let (group, n) = currency_groups(w);
    let index = if a.e3 {
        w.currencies.as_ref().expect("checked").chain_level.clone()
    } else {
        local_indices(w, &group, n)
    };
    let c = w.currencies.as_mut().expect("checked");
    for &g in which {
        c.base_index[g] = index[g];
        c.base_money[g] = -crate::world::to_numeraire_wide(w.ledger.money_wide(c.mint[g]));
    }
}

/// Takes the money anchor's I0 and M0 where the anchor is on and has not yet taken them, at
/// the current index and money, as its first repricing would (trade SPEC, Money-anchored rule):
/// a `money_scale` edit before the first repricing takes them before it scales the money
/// (ADR 0909). The index is the last repricing's chained level where the chain has one, else
/// the local index, which is what the first chained repricing starts from; the chain itself is
/// not touched.
pub(crate) fn take_money_anchor_base(w: &mut EconWorld) {
    let Some(a) = w.trade.anchor else {
        return;
    };
    let taken = match &w.currencies {
        Some(c) => !c.base_index.is_empty(),
        None => w.anchor_base.is_some(),
    };
    if taken {
        return;
    }
    let (group, n) = currency_groups(w);
    let index = match (&w.anchor_chain, a.e3) {
        (Some(chain), true) => match &w.currencies {
            Some(c) => c.chain_level.clone(),
            None => vec![chain.level],
        },
        _ => local_indices(w, &group, n),
    };
    match &mut w.currencies {
        Some(c) => {
            c.base_money = c
                .mint
                .iter()
                .map(|&m| -crate::world::to_numeraire_wide(w.ledger.money_wide(m)))
                .collect();
            c.base_index = index;
        }
        None => w.anchor_base = Some((index[0], w.money_issued())),
    }
}

/// kappa_m (ln(I / I0) - ln(M / M0)) of each province's currency (ADR 0338; ADR 0404: each
/// currency anchors on its own money stock and local index), kappa_m as run (#1052).
fn anchor_nominal(w: &mut EconWorld, a: &ceteris_trade::PriceAnchor) -> Vec<f64> {
    let (group, n) = currency_groups(w);
    let index = if a.e3 {
        chained_index(w, &group, n)
    } else {
        local_indices(w, &group, n)
    };
    let money: Vec<f64> = match &w.currencies {
        Some(c) => c
            .mint
            .iter()
            .map(|&m| -crate::world::to_numeraire_wide(w.ledger.money_wide(m)))
            .collect(),
        None => vec![w.money_issued()],
    };
    let base: Vec<(f64, f64)> = match &mut w.currencies {
        Some(c) => {
            if c.base_index.is_empty() {
                (c.base_index, c.base_money) = (index.clone(), money.clone());
            }
            c.base_index
                .iter()
                .copied()
                .zip(c.base_money.iter().copied())
                .collect()
        }
        None => vec![*w.anchor_base.get_or_insert((index[0], money[0]))],
    };
    let kappa_m = w.layout.nominal_gain;
    let per_currency: Vec<f64> = (0..n)
        .map(|g| kappa_m * (libm::log(index[g] / base[g].0) - libm::log(money[g] / base[g].1)))
        .collect();
    group.iter().map(|&g| per_currency[g]).collect()
}

/// T4: the stock-flow price rule with expected inflation on every active market (cells
/// without a market keep their price, which nothing reads), then the update of expected
/// inflation from the world price index (ADR 0019). Under fixed prices nothing reprices and
/// pi^e is not updated (ADR 0911). With `section.output_target` on the rule reads, for the supply, what enterprises would
/// make if they could sell it, so idle capacity lowers prices as unsold goods do (RFC 0621).
/// With `section.full_cost` on a market with more orders than goods then asks at least its full cost (RFC 0626).
pub fn reprice(w: &mut EconWorld) {
    if w.params.fixed_prices {
        return;
    }
    if w.params.clearing_prices {
        return w.update_expectation();
    }
    at_full_output(w, |w| above_cost(w, reprice_by_rule));
}

/// T4 of a gradient run: as [`reprice`] under [`reprice_rule`].
pub(crate) fn reprice_gradient<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    if !w.params.fixed_prices {
        at_full_output(w, |w| above_cost(w, reprice_rule));
    }
}

/// Reprices by `step` with, for the supply, what enterprises would make if they could sell it (`Scratch::spare`).
fn at_full_output<T: Real>(w: &mut EconWorld<T>, step: impl FnOnce(&mut EconWorld<T>)) {
    if w.scratch.spare.is_empty() {
        return step(w);
    }
    let made = w.markets.supply.clone();
    for (q, spare) in w.markets.supply.iter_mut().zip(&w.scratch.spare) {
        *q = match *spare {
            Spare::Times(x) => *q * x,
            Spare::Units(x) => q.max(x),
        };
    }
    step(w);
    w.markets.supply = made;
}

/// The price `rule`, then with `section.full_cost` on at least the full cost of what is short (RFC 0626).
fn above_cost<T: Real + Send + Sync>(w: &mut EconWorld<T>, rule: impl FnOnce(&mut EconWorld<T>)) {
    if !w.full_cost {
        return rule(w);
    }
    let costs = crate::full_cost::unit_costs(w);
    rule(w);
    crate::full_cost::raise(w, &costs);
}

fn reprice_by_rule(w: &mut EconWorld) {
    if let Some(a) = w.trade.anchor {
        let nominal = anchor_nominal(w, &a);
        let rate = province_rates(&w.currencies, &w.inputs);
        let lay = &w.layout;
        w.markets.reprice_anchored(
            &w.trade,
            &a,
            &nominal,
            &rate,
            &lay.anchor_gain_cap,
            &lay.good_gain_cap,
            &lay.inventory_gain,
        );
        w.update_expectation();
        return;
    }
    reprice_rule(w);
}

/// Each market's `gains` times the factor `by` on them, or as they are.
fn ease<'a, T: Real>(gains: &'a [f64], by: Option<&[f64]>) -> std::borrow::Cow<'a, [T]> {
    match by {
        Some(by) => (gains.iter().zip(by))
            .map(|(gain, by)| T::cst(gain * by))
            .collect(),
        None => T::csts(gains),
    }
}

/// T4 without the money anchor, which a gradient run has off ([`EconWorld::lift`]); nothing
/// under fixed prices (ADR 0911).
pub fn reprice_rule<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    if w.params.fixed_prices {
        return;
    }
    let world = w.world_step();
    let eased = w.eased_reactions();
    let gain = ease(&w.layout.price_gain, eased.as_deref());
    let stock_gain = ease(&w.layout.inventory_gain, eased.as_deref());
    let pi: Vec<T> = (0..w.inputs.n_provinces())
        .map(|i| w.expected_inflation_at(i))
        .collect();
    let (inp, trend) = (&*w.inputs, &w.scratch.price_trend);
    let ng = inp.n_goods();
    let cleared_in = if w.stocked_prices { CLEARED_IN } else { 0.0 };
    w.markets
        .reprice_with(&w.trade, &gain, &stock_gain, cleared_in, |i, g| {
            let step = match trend.get(inp.country_of(i) * ng + g) {
                Some(&x) => pi[i] + T::cst(x),
                None => pi[i],
            };
            match world {
                Some((oil, x)) if oil == g => step + T::cst(x),
                _ => step,
            }
        });
    w.update_expectation();
}
