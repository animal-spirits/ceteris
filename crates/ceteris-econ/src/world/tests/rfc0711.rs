//! The tests of RFC 0711: the parts of the model that look for a good find it among the fifty as among the ten.

use ceteris_pack::econ::goods::{FIFTY, TEN};
use ceteris_trade::goods::Goods;

use super::*;
use crate::fuel_saving::Fuels;
use crate::named_goods::{self, CRUDE, FARMED, FIELDS, HOMES, ORES, POWER, PROCESSED, REFINED};
use crate::sections::switch;

fn goods(list: &ceteris_pack::econ::goods::Goods) -> Goods {
    let (n, name) = (list.len(), |g: &ceteris_pack::econ::goods::Good| {
        g.name.to_string()
    });
    let none = vec![0; n];
    let names = list.list.iter().map(name).collect();
    Goods::new(names, list.traded, vec![false; n], none.clone(), none)
}

/// The table of D2, by the industries that make each good.
#[test]
fn each_part_finds_its_goods() {
    let made = |list: &ceteris_pack::econ::goods::Goods, names: &[&str]| -> Vec<&str> {
        let found = named_goods::of(&goods(list), names);
        found.iter().map(|&g| list.list[g].industries[0]).collect()
    };
    let fifty = |names: &[&str]| made(&FIFTY, names);
    assert_eq!(fifty(&FARMED), ["A01", "A02", "A03"]);
    assert_eq!(fifty(&FIELDS), ["A01"]);
    assert_eq!(fifty(&PROCESSED), ["C20", "C23", "C24A", "C24B"]);
    assert_eq!(fifty(&CRUDE), ["B06"]);
    assert_eq!(fifty(&REFINED), ["C19"]);
    assert_eq!(fifty(&named_goods::COAL), ["B05"]);
    assert_eq!(fifty(&ORES), ["B07", "B08"]);
    assert_eq!(fifty(&POWER), ["D"]);
    assert_eq!(fifty(&HOMES), ["L"]);
    assert_eq!(fifty(&[named_goods::BUILT]), ["F"]);
    // among the ten each is one good, and ores have none of their own
    for names in [
        &FARMED[..],
        &FIELDS,
        &PROCESSED,
        &CRUDE,
        &REFINED,
        &named_goods::COAL,
        &POWER,
        &HOMES,
    ] {
        assert_eq!(made(&TEN, names).len(), 1, "{names:?}");
    }
    assert!(made(&TEN, &ORES).is_empty());
}

/// The rules that say what can be stored, whose tariff is that of primary goods and what demand counts it as give the ten what they had.
#[test]
fn the_rules_of_the_pack_give_the_ten_what_they_had() {
    let had = Goods::p2();
    for g in 0..TEN.len() {
        assert_eq!(TEN.storable(g), had.storable[g], "{g}");
        assert_eq!(TEN.category(g), had.category[g], "{g}");
        assert!(
            g >= TEN.traded || TEN.primary(g) == (had.group[g] == 0),
            "{g}"
        );
    }
    assert_eq!(
        (TEN.list.iter().map(|g| g.name)).collect::<Vec<_>>(),
        had.name
    );
}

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
    EconWorld::new(Arc::new(inputs), w.params().clone(), w.trade().clone())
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
