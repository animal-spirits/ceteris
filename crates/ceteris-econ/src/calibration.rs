//! The calibrated steady state of ADR 0089 (`specs/econ/SPEC.md`, Calibration) a world starts
//! from ([`Steady`]: prices, stocks, the pipeline, money and the last D, Q and sales).
//! `ceteris_econ_io::calibration` reads it, with the static inputs, from the tables
//! `ceteris calibrate` writes (ADR 0865).

use ceteris_core::rows::Rows;

/// The state at the start of a tick of the calibrated steady state (stage 5), in economy
/// indices.
#[derive(Clone, Debug, PartialEq)]
pub struct Steady {
    /// Posted price per cell `[province * n_goods + g]`: origin markets of traded goods, 1
    /// for local goods and cells without a market.
    pub price: Vec<f64>,
    /// Last Q, D (by buyer class at traded origins) and sales per cell, D = Q = sales.
    pub supply: Vec<f64>,
    pub demand: Vec<f64>,
    pub demand_int: Vec<f64>,
    pub demand_hh: Vec<f64>,
    pub sales: Vec<f64>,
    /// Merchant stock S per cell, coverage times Q at traded origins.
    pub inventory: Vec<f64>,
    /// Last output, sales and profit per enterprise.
    pub output: Vec<f64>,
    pub ent_sales: Vec<f64>,
    pub profit: Vec<f64>,
    /// Input stock per enterprise, (1 + COVER) months of use.
    pub stock: Rows<f64>,
    /// Money per pop at the start of a tick (dividends and rebates; wages come at E2) and
    /// its income per month.
    pub money: Vec<f64>,
    pub income: Vec<f64>,
    /// Goods in flight: (pipeline buyer, pops then enterprises; good; ticks ahead, 1 to 4;
    /// units), due at the T1 that many ticks ahead.
    pub pipeline: Vec<(u32, u8, u8, f64)>,
}
