//! The econ tables of the pack, computed from the P1 tables and the readers' sources.

pub mod build;
pub mod catch_up;
pub mod cohorts;
pub mod currencies;
pub mod downscale;
pub mod drift;
pub mod elasticities;
pub mod emissions;
pub mod factories;
pub mod factors;
pub mod fertility;
pub mod fertility_trend;
pub mod fiscal;
pub mod fiscal_years;
pub mod foreign;
pub mod fuels;
pub mod gateways;
pub mod goods;
pub mod headship;
pub mod icio;
pub mod internal_moves;
pub mod leave_out;
pub mod migrants;
pub mod monetary;
pub mod mortality;
pub mod moves;
pub mod people;
pub mod price_level;
pub mod progression;
pub mod ras;
pub mod settlement;
pub mod shocks;
pub mod tariffs;
pub mod theta;
pub mod transfers;

/// The sources typed into the crate's config instead of read from a fetched file, each with a table built from it: its
/// lineage names them, and the pack records them beside the files it opened.
pub const TYPED: [(&str, &str); 4] = [
    ("econ_countries.arrow", elasticities::SOURCE),
    (currencies::TABLE, currencies::SOURCE),
    (monetary::TABLE, currencies::SOURCE),
    (migrants::TABLE, internal_moves::SOURCE),
];

/// The [`TYPED`] sources of `table`.
pub fn typed_sources(table: &str) -> impl Iterator<Item = String> {
    let of = TYPED.into_iter().filter(move |(t, _)| *t == table);
    of.map(|(_, source)| source.to_owned())
}
