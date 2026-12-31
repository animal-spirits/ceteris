//! The tests of RFC 0711: a world with goods of the fifty opens the parts that look for a good. That each good is found is in
//! `ceteris-calibrate`'s `fifty_goods.rs`, which knows the pack's lists.

use ceteris_trade::PackGoods;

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

/// A world in which each traded good has a class of trade elasticity of its own, seven in all, and the freight of the good of the ten it
/// was part of.
fn seven_classes() -> EconWorld {
    let w = world();
    let mut inputs = w.inputs().clone();
    let theta = [5.65, 13.72, 7.73, 3.01, 1.67, 0.39, 64.85, 0.0, 0.0, 0.0];
    inputs.pack_goods = Some(PackGoods {
        part_of: (0..10).collect(),
        theta_class: vec![3, 5, 4, 2, 1, 0, 6, 0, 0, 0],
        theta: theta.to_vec(),
    });
    let trade = inputs.trade_params();
    assert_eq!((trade.rho.len(), trade.bulk_sea.len()), (7, 5));
    assert_eq!(trade.freight_class, TradeParams::default().freight_class);
    EconWorld::new(Arc::new(inputs), w.params().clone(), trade)
}

/// It runs for a year, and read back from a snapshot it has its classes and the same bits.
#[test]
fn a_world_with_seven_classes_runs_and_is_read_back() {
    let mut s = Sim::new(seven_classes(), crate::systems::schedule(), ceteris_core::rng::Seed(1));
    s.run_until(12).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world().clone();
    assert!(w.output.iter().all(|x| x.is_finite()));
    let bytes = canonical(12, &w);
    let (_, back) = decode_canonical_with(&bytes, |d| seven_classes().restore(d)).unwrap();
    assert_eq!(back.trade.theta_class, w.trade.theta_class);
    assert_eq!(back.trade.freight_class, w.trade.freight_class);
    assert_eq!(canonical(12, &back), bytes);
}

/// What a pack says of the ten themselves gives them the parameters that they have.
#[test]
fn the_ten_as_parts_of_themselves_change_nothing() {
    let had = TradeParams::default();
    let of = PackGoods {
        part_of: (0..10).collect(),
        theta_class: had.theta_class.clone(),
        theta: had.theta.clone(),
    };
    assert_eq!(had.clone().for_pack(had.goods.clone(), &of), had);
}
