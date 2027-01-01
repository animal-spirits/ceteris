//! The tests of RFC 0720: basic food and energy come first in a shortage.

use super::*;
use crate::fixture::invest_world;
use crate::named_goods;
use crate::sections::switch;
use crate::systems::{clear, demand, labour, produce, source};
use ceteris_trade::Rationing;

const SECTION: &str = "section.essentials";
const FOOD: usize = 3;

fn world(on: bool) -> EconWorld {
    let mut inputs = invest_world();
    inputs.goods.name[0] = "Agriculture".into();
    inputs.goods.name[1] = named_goods::CRUDE[0].into();
    inputs.goods.name[FOOD] = "Food".into();
    inputs.goods.name[7] = named_goods::POWER[0].into();
    let mut w = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    switch(&mut w, SECTION, f64::from(u8::from(on))).unwrap();
    w
}

/// A month up to the clearing of the markets, the stock and output of every food market cut to the part `left` of its orders.
fn short_of_food(mut w: EconWorld, left: f64) -> EconWorld {
    labour(&mut w);
    produce(&mut w);
    demand(&mut w);
    source(&mut w);
    let ng = w.inputs.n_goods();
    for o in 0..w.inputs.n_provinces() {
        let c = o * ng + FOOD;
        w.markets.supply[c] = 0.0;
        w.markets.inventory[c] = left * (w.markets.demand_int[c] + w.markets.demand_hh[c]);
    }
    clear(&mut w);
    w
}

/// Needs are met by food, fuels and power; the people of the fixture buy no oil.
#[test]
fn needs_are_part_of_what_people_buy() {
    let w = world(true);
    let needed = w.essentials.clone().unwrap();
    let ng = w.inputs.n_goods();
    for g in 0..ng {
        let some = (0..w.inputs.n_provinces()).any(|i| needed[i * ng + g] > 0.0);
        assert_eq!(some, [0, 2, FOOD, 7].contains(&g), "good {g}");
    }
}

/// Where a tenth of the orders for food can be filled, people get what they need before enterprises get any. Under the mixed rule,
/// and without the section, enterprises come first.
#[test]
fn people_get_what_they_need_first() {
    let ng = world(true).inputs.n_goods();
    let got = |w: &EconWorld, class: usize| -> f64 {
        let m = &w.markets;
        let ordered = if class == 0 {
            &m.demand_int
        } else {
            &m.demand_hh
        };
        (0..w.inputs.n_provinces())
            .map(|o| o * ng + FOOD)
            .map(|c| w.scratch.fill[c][class] * ordered[c])
            .sum()
    };
    let (off, on) = (
        short_of_food(world(false), 0.1),
        short_of_food(world(true), 0.1),
    );
    let mut mixed = world(true);
    mixed.params.rationing = Rationing::Mixed;
    let mixed = short_of_food(mixed, 0.1);
    assert_eq!(mixed.scratch.fill, off.scratch.fill);
    assert_eq!(got(&off, 1), 0.0);
    assert!(got(&on, 1) > 0.0);
    let all = |w: &EconWorld| got(w, 0) + got(w, 1);
    assert!((all(&on) / all(&off) - 1.0).abs() < 1e-12);
    // what people order that they need, by seller, is filled in full where there is that much
    let mut asked = on.clone();
    asked.markets.supply.fill(0.0);
    asked.markets.inventory.fill(0.0);
    let essential = asked.essential_orders();
    for o in 0..on.inputs.n_provinces() {
        let c = o * ng + FOOD;
        let have = 0.1 * (on.markets.demand_int[c] + on.markets.demand_hh[c]);
        let (need, given) = (
            essential[c],
            on.scratch.fill[c][1] * on.markets.demand_hh[c],
        );
        assert!(
            given >= need.min(have) * (1.0 - 1e-12),
            "{o}: {given} {need} {have}"
        );
    }
}

/// A province whose power falls short to a tenth keeps what its people need out of the enterprises' hands.
#[test]
fn power_for_homes_is_kept() {
    const POWER: usize = 7;
    // by province what is left of the month's power for people, what they need, and what was made
    let month = |on: bool| -> Vec<[f64; 3]> {
        let mut sim = Sim::new(world(on), crate::systems::schedule(), crate::systems::SEED);
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        let mut w = sim.world().clone();
        for e in 0..w.inputs.n_enterprises() {
            if usize::from(w.inputs.enterprises.good[e]) == POWER {
                w.employment[e] *= 0.1;
            }
        }
        let need: Vec<f64> = (0..w.inputs.n_provinces())
            .map(|i| w.kept_for_homes(i).first().copied().unwrap_or(0.0))
            .collect();
        produce(&mut w);
        let ng = w.inputs.n_goods();
        let (made, drawn) = (&w.markets.supply, &w.scratch.drawn);
        (need.iter().enumerate())
            .map(|(i, &need)| (i * ng + POWER, need))
            .map(|(c, need)| [made[c] - drawn[c], need, made[c]])
            .collect()
    };
    let (without, with) = (month(false), month(true));
    let left = |x: &[[f64; 3]]| x.iter().map(|x| x[0]).sum::<f64>();
    let needed: f64 = with.iter().map(|x| x[1]).sum();
    assert!(needed > 0.0);
    assert!(
        left(&with) > left(&without) + 0.1 * needed,
        "{with:?} {without:?}"
    );
    for (i, [left, need, made]) in with.into_iter().enumerate() {
        let least = need.min(made);
        assert!(left >= 0.5 * least, "{i}: {left} of {least}");
    }
}

#[test]
fn the_section_survives_a_snapshot() {
    let on = world(true);
    let (_, back) = round_trip(&on);
    assert_eq!(back.essentials, on.essentials);
}
