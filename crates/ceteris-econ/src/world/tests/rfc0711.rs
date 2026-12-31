//! The tests of RFC 0711: a world with goods of the fifty opens the parts that look for a good. That each good is found is in
//! `ceteris-calibrate`'s `fifty_goods.rs`, which knows the pack's lists.

use super::*;
use crate::fuel_saving::Fuels;
use crate::sections::switch;

/// A world whose ten goods have names of the fifty: its refineries are apart from its wells, and its coal from its stone.
fn renamed() -> EconWorld {
    let w = world();
    let mut inputs = w.inputs().clone();
    inputs.goods.name = [
        "Crops and livestock",
        "Crude oil and gas",
        "Coal",
        "Food",
        "Refined fuels",
        "Iron and steel",
        "Metal ores",
        "Electricity and gas supply",
        "Construction",
        "Real estate",
    ]
    .map(String::from)
    .to_vec();
    inputs.emissions = Some(Arc::new(vec![
        [[1200.0; 3]; crate::emissions::N_SOURCES];
        inputs.n_countries()
    ]));
    let trade = TradeParams {
        goods: inputs.goods.clone(),
        ..w.trade().clone()
    };
    EconWorld::new(Arc::new(inputs), w.params().clone(), trade)
}

/// Wells and refineries burn no oil, everyone else burns what either sells, and builders burn coal where stone is another good.
#[test]
fn both_oils_are_burnt() {
    let w = renamed();
    let fuels = Fuels::of(&w.inputs).unwrap();
    assert_eq!(fuels.all().collect::<Vec<_>>(), [1, 4, 2]);
    for (maker, burns) in [
        (0, [true; 3]),
        (1, [false, false, true]),
        (4, [false, false, true]),
        (2, [true, true, false]),
        (8, [true; 3]),
    ] {
        let of = fuels
            .all()
            .map(|k| fuels.burnt(maker, k))
            .collect::<Vec<_>>();
        assert_eq!(of, burns, "{maker}");
    }
}

/// The sections that look for a good open on such a world and run.
#[test]
fn parts_open_on_goods_of_the_fifty() {
    let mut w = renamed();
    for s in [
        "section.growth",
        "section.sector_growth",
        "section.fuel_saving",
        "section.slow_farms",
    ] {
        switch(&mut w, s, 1.0).unwrap_or_else(|e| panic!("{s}: {e}"));
    }
    let mut s = Sim::new(w, crate::systems::schedule(), ceteris_core::rng::Seed(1));
    s.run_until(12).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    assert!(
        w.fuel_saving
            .as_ref()
            .unwrap()
            .saved
            .iter()
            .all(|s| *s > 0.0)
    );
    let emitted = w.emissions().unwrap();
    assert!(emitted.iter().flatten().flatten().all(|x| *x > 0.0));
}
