//! The tests of RFC 0702: farms that change their hiring slowly.

use super::*;
use crate::named_goods::FARMED;
use crate::systems::FARM_SPEED;

/// Farm jobs of the world after `months` at prices of farm goods a quarter lower, over those before.
fn left(on: &[&str], months: u32) -> f64 {
    let mut inp = small_world();
    inp.goods.name[0] = FARMED[0].into();
    let mut w = EconWorld::new(Arc::new(inp), EconParams::default(), TradeParams::default());
    for s in on {
        crate::sections::switch(&mut w, s, 1.0).unwrap();
    }
    let farms = |w: &EconWorld| -> f64 {
        (w.inputs.enterprises.good.iter().zip(&w.employment))
            .filter(|(g, _)| **g == 0)
            .map(|(_, l)| l)
            .sum()
    };
    let ng = w.inputs.n_goods();
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap();
    let before = farms(sim.world());
    for _ in 0..months {
        for p in sim.world_mut().markets.price.iter_mut().step_by(ng) {
            *p *= 0.75;
        }
        sim.step().unwrap();
    }
    farms(sim.world()) / before
}

/// With farm prices falling by a quarter a month, farms that hire at P41 are close to empty in half a year. With the section they keep at
/// least what the land under rice does, with the workers of a province in one market or by sector.
#[test]
fn low_prices_do_not_empty_the_farms() {
    let slow = "section.slow_farms";
    for on in [&[][..], &["section.sector_switching"]] {
        let quick = left(on, 6);
        let kept = left(&[on, &[slow]].concat(), 6);
        let least = libm::pow(1.0 - FARM_SPEED, 6.0);
        assert!(quick < 0.4, "{on:?}: {quick}");
        assert!(kept >= least - 0.02 && kept < 1.0, "{on:?}: {kept} {least}");
    }
}
