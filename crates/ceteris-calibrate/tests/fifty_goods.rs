//! The parts of the model that look for a good by its name find it in the pack's lists, the fifty as the ten (RFC 0711).

use ceteris_econ::named_goods::{
    self, BUILT, COAL, CRUDE, FARMED, FIELDS, HOMES, ORES, POWER, PROCESSED, REFINED,
};
use ceteris_pack::econ::goods::{FIFTY, Goods as List, TEN};
use ceteris_trade::goods::Goods;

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
