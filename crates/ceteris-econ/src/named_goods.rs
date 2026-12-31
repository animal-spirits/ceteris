//! The goods that parts of the economy look for by name, in the ten goods of P2 and in the fifty of ADR 0271. A pack names its goods in
//! `econ_goods`; a role that no good has leaves its part without a start.

use ceteris_trade::goods::Goods;

/// What farms, forests and fishing boats bring in.
pub const FARMED: [&str; 4] = ["Agriculture", "Crops and livestock", "Forestry", "Fishing"];
/// Fields and herds alone, whose soils and animals emit.
pub const FIELDS: [&str; 2] = ["Agriculture", "Crops and livestock"];
/// Oil and gas as pumped; among the ten one good with what refineries make of it.
pub const CRUDE: [&str; 2] = ["Crude oil, gas and refined fuels", "Crude oil and gas"];
/// What refineries make.
pub const REFINED: [&str; 2] = ["Crude oil, gas and refined fuels", "Refined fuels"];
/// Coal; among the ten one good with what other mines dig.
pub const COAL: [&str; 2] = ["Coal and other mining", "Coal"];
/// What is dug and not burnt, where it is a good apart from coal.
pub const ORES: [&str; 2] = ["Metal ores", "Stone, sand and other minerals"];
/// Goods whose making emits beside the fuel it burns: chemicals, cement and metals.
pub const PROCESSED: [&str; 5] = [
    "Chemicals and metals",
    "Chemicals",
    "Glass, cement and ceramics",
    "Iron and steel",
    "Other metals",
];
/// Power, with the gas and heat that its networks bring.
pub const POWER: [&str; 2] = ["Electricity and utilities", "Electricity and gas supply"];
/// What homes are let and lived in as.
pub const HOMES: [&str; 2] = ["Services", "Real estate"];
/// What builders make.
pub const BUILT: &str = "Construction";

/// The goods with one of `names`, in the order of the goods.
pub fn of(goods: &Goods, names: &[&str]) -> Vec<usize> {
    let named = |g: &usize| names.contains(&goods.name[*g].as_str());
    (0..goods.name.len()).filter(named).collect()
}

/// The good with one of `names`; `None` without one.
pub fn one(goods: &Goods, names: &[&str]) -> Option<usize> {
    of(goods, names).first().copied()
}
