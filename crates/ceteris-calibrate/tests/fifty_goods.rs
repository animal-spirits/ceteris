//! The parts of the model that look for a good by its name find it in the pack's lists, the fifty as the ten (RFC 0711).

use ceteris_econ::named_goods::{
    self, BUILT, COAL, CRUDE, FARMED, FIELDS, HOMES, ORES, POWER, PROCESSED, REFINED,
};
use ceteris_pack::econ::goods::{FIFTY, Goods as List, TEN};
use ceteris_trade::goods::Goods;
use ceteris_trade::{PackGoods, TradeParams};

/// The goods table that the model reads from a pack built with `list`.
fn goods(list: &List) -> Goods {
    let each = 0..list.len();
    Goods::new(
        list.list.iter().map(|g| g.name.to_string()).collect(),
        list.traded,
        each.clone().map(|g| list.storable(g)).collect(),
        each.clone()
            .map(|g| u8::from(g < list.traded && !list.primary(g)))
            .collect(),
        each.map(|g| list.category(g)).collect(),
    )
}

/// The table of D2, by the industries that make each good.
#[test]
fn each_part_finds_its_goods() {
    let made = |list: &List, names: &[&str]| -> Vec<&str> {
        let found = named_goods::of(&goods(list), names);
        found.iter().map(|&g| list.list[g].industries[0]).collect()
    };
    let fifty = |names: &[&str]| made(&FIFTY, names);
    assert_eq!(fifty(&FARMED), ["A01", "A02", "A03"]);
    assert_eq!(fifty(&FIELDS), ["A01"]);
    assert_eq!(fifty(&PROCESSED), ["C20", "C23", "C24A", "C24B"]);
    assert_eq!(fifty(&CRUDE), ["B06"]);
    assert_eq!(fifty(&REFINED), ["C19"]);
    assert_eq!(fifty(&COAL), ["B05"]);
    assert_eq!(fifty(&ORES), ["B07", "B08"]);
    assert_eq!(fifty(&POWER), ["D"]);
    assert_eq!(fifty(&HOMES), ["L"]);
    assert_eq!(fifty(&[BUILT]), ["F"]);
    // among the ten each is one good, and ores have none of their own
    for names in [
        &FARMED[..],
        &FIELDS,
        &PROCESSED,
        &CRUDE,
        &REFINED,
        &COAL,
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
    assert_eq!(goods(&TEN), Goods::p2());
}

/// Among the fifty: farms' goods and what is dug and pumped, fuels, chemicals and metals can be stored; metals but iron and steel pay the
/// rate of primary goods.
#[test]
fn the_rules_of_the_pack_on_the_fifty() {
    let with = |of: &dyn Fn(usize) -> bool| -> Vec<&str> {
        let made = |g: usize| FIFTY.list[g].industries[0];
        (0..FIFTY.len()).filter(|&g| of(g)).map(made).collect()
    };
    let goods = goods(&FIFTY);
    let dug = ["A01", "A02", "A03", "B05", "B06", "B07", "B08"];
    let and = |more: &[&'static str]| [&dug[..], more].concat();
    assert_eq!(
        with(&|g| goods.storable[g]),
        and(&["C19", "C20", "C24A", "C24B"])
    );
    let primary = |g| g < goods.traded && goods.group[g] == 0;
    assert_eq!(with(&primary), and(&["C10T12", "C19", "C24B"]));
    assert_eq!(
        with(&|g| goods.category[g] == 0),
        ["A01", "A02", "A03", "C10T12"]
    );
    assert_eq!(with(&|g| goods.category[g] == 2).len(), 24);
}

/// The classes of ADR 0274 by industry, with the elasticity of each.
const CLASSES: [(f64, &[&str]); 7] = [
    (0.39, &["C301", "C302T309"]),
    (1.67, &["C28", "C22", "C29"]),
    (3.01, &["C23", "C10T12", "C20", "C21", "C24A", "C24B"]),
    (5.65, &["C31T33", "C25"]),
    (7.73, &["C26", "C13T15", "A01", "A02", "A03"]),
    (13.72, &["C16", "C27", "B05", "B06", "B07", "B08", "C17_18"]),
    (64.85, &["C19"]),
];

/// Each of the fifty takes its costs of transit and storage from the good of the ten it was part of, its trade elasticity from the pack,
/// and only what goes by tanker or in bulk pays that freight: electrical equipment is in a class with coal and doesn't.
#[test]
fn the_fifty_take_their_parameters() {
    let class = |g: usize| {
        let of = |(_, made): &(f64, &[&str])| made.contains(&FIFTY.list[g].industries[0]);
        CLASSES.iter().position(of)
    };
    let part_of: Vec<u8> = (0..50).map(|g| FIFTY.part_of_ten(g)).collect();
    let pack = PackGoods {
        part_of: part_of.clone(),
        theta_class: (0..50).map(|g| class(g).unwrap_or(0) as u8).collect(),
        theta: (0..50)
            .map(|g| class(g).map_or(0.0, |c| CLASSES[c].0))
            .collect(),
    };
    assert!((0..50).all(|g| class(g).is_some() == (g < FIFTY.traded)));
    let ten = TradeParams::default();
    let p = ten.clone().for_pack(goods(&FIFTY), &pack);
    p.check_goods().unwrap();
    assert_eq!(p.rho.len(), 7);
    let (bulk, _, _) = p.bulk_rate().unwrap();
    let shipped: Vec<&str> = (0..FIFTY.traded)
        .filter(|&g| bulk[usize::from(p.freight_class[g])])
        .map(|g| FIFTY.list[g].industries[0])
        .collect();
    assert_eq!(shipped, ["B05", "B06", "B07", "B08", "C19"]);
    for (g, &s) in part_of.iter().enumerate() {
        let s = usize::from(s);
        assert_eq!(
            (p.time_cost[g], p.coverage[g]),
            (ten.time_cost[s], FIFTY.list[g].coverage)
        );
        assert_eq!(p.goods.is_traded(g), ten.goods.is_traded(s), "{g}");
    }
}
