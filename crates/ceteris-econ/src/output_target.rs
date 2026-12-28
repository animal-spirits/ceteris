//! What enterprises expect to sell (DESIGN 7.3, steps 1 and 2; RFC 0621). By default an enterprise hires for the output that pays
//! best at the posted price. With `section.output_target` on it hires for no more than the orders it expects and what brings its
//! market's stock back to its target, so unsold goods cut output and jobs and not prices alone.
//! Where the wage clears the labour market the limit holds for local goods, which no stock can keep (RFC 0652).

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the section of a snapshot, which follows risk appetite's.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F27;

/// P261, the part of the gap between a market's stock and its target that enterprises plan to close in a quarter: the middle of
/// the 5% to 20% that Ramey and West (1999) survey (RFC 0658).
pub const STOCK_SPEED: f64 = 0.125;

/// The part of a gap that a month closes where a quarter closes `quarterly` of it.
fn monthly(quarterly: f64) -> f64 {
    1.0 - libm::cbrt(1.0 - quarterly)
}

/// The enterprises' forecasts (`EconWorld::forecasts`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forecasts {
    /// Orders a month that each origin market expects, per (province, good); empty before the first orders.
    pub orders: Vec<f64>,
}

impl Forecasts {
    /// Takes in last month's orders at each market, with the forecast gain P226 a quarter ([`crate::investment_rule::GAIN`]). Before the
    /// first orders of a run there is nothing to forecast from.
    pub fn learn(&mut self, demand: &[f64]) {
        if self.orders.is_empty() {
            if demand.iter().any(|&d| d > 0.0) {
                self.orders = demand.to_vec();
            }
            return;
        }
        let gain = monthly(crate::investment_rule::GAIN);
        for (x, d) in self.orders.iter_mut().zip(demand) {
            *x += gain * (d - *x);
        }
    }

    /// The output that market `cell` can use this month: the orders it expects, and part of the gap between its `stock` and
    /// `coverage` months of them; at least 0. No limit before the first orders.
    pub fn output(&self, cell: usize, coverage: f64, stock: f64) -> f64 {
        let Some(&orders) = self.orders.get(cell) else {
            return f64::INFINITY;
        };
        let gap = if coverage > 0.0 {
            coverage * orders - stock
        } else {
            0.0
        };
        (orders + monthly(STOCK_SPEED) * gap).max(0.0)
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.orders);
    }

    /// Reads the section `encode` writes, for `n` markets.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("output target tag".into()));
        }
        let orders = d.f64s()?;
        if !orders.is_empty() && orders.len() != n {
            return Err(DecodeError("output target length".into()));
        }
        Ok(Self { orders })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quarter closes P226 of a lasting change of orders and P261 of a gap of stock.
    #[test]
    fn a_quarter_closes_the_measured_parts() {
        let mut f = Forecasts::default();
        f.learn(&[0.0]);
        assert_eq!(f.output(0, 2.0, 0.0), f64::INFINITY);
        f.learn(&[100.0]);
        assert_eq!(f.output(0, 2.0, 200.0), 100.0);
        for _ in 0..3 {
            f.learn(&[80.0]);
        }
        assert!((f.orders[0] - 88.0).abs() < 1e-9, "{:?}", f.orders);
        let (mut stock, f) = (
            250.0,
            Forecasts {
                orders: vec![100.0],
            },
        );
        for _ in 0..3 {
            stock += f.output(0, 2.0, stock) - 100.0;
        }
        assert!((stock - 243.75).abs() < 1e-9, "{stock}");
        assert_eq!(f.output(0, 2.0, 1e4), 0.0);
        // a good without a stock is made to order
        assert_eq!(f.output(0, 0.0, 50.0), 100.0);
    }
}
