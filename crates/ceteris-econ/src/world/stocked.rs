//! Prices that look at warehouses (RFC 0716, `section.stocked_prices`): the stock term of the price rule of 8.2, strong enough to
//! close the gap between a market's stock and its target at the pace of the record.

use super::*;
use crate::output_target::STOCK_SPEED;

/// The part of the gap between a market's stock and its target that closes in a month: that of a quarter is P261 (ADR 1296).
fn refill_rate() -> f64 {
    -libm::log(1.0 - STOCK_SPEED) / 3.0
}

/// kappa2_cell of every cell under the section, at the price gains `k1`: what closes the gap of the cell's stock at
/// [`refill_rate`], kappa1_cell s_g times it (ADR 1296), capped at the share P03d of its limit as [`inventory_gains`] is, for buyers
/// who react at once and for buyers who follow the price at the run's rate P53 (ADR 1297). 0 in a cell without a stock term.
pub fn stocked_gains(
    inp: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
    re: Option<&[Option<CellPolicy>]>,
    k1: &[f64],
) -> Vec<f64> {
    let ng = inp.n_goods();
    // the blocks' stock limits are measured where the stock term is on
    let on = |kappa2: f64| TradeParams {
        kappa2,
        ..trade.clone()
    };
    let m = run_elasticity(inp, params, &on(1.0), re);
    let gain = |(i, &k1): (usize, &f64)| {
        let g = i % ng;
        let cover = trade.coverage[g];
        if cover <= 0.0 || trade.stores(g) {
            return 0.0;
        }
        let refills = on(refill_rate() * k1 * cover);
        let Some(m) = &m else {
            return refills.kappa2;
        };
        let (e, eps) = (m.demand[i], m.supply[i]);
        let slow = refills.slow_inventory_gain(k1, e, trade.rho_of(g), params.eta, eps, cover);
        slow.min(m.inventory_gain(i, k1, false, params, &refills))
    };
    k1.iter().enumerate().map(gain).collect()
}

impl EconWorld {
    /// Has sellers' prices look at their market's stock from now on, or no longer.
    pub(crate) fn set_stocked_prices(&mut self, on: bool) {
        self.stocked_prices = on;
        self.fit_stock_gains();
    }

    /// Sets the stock term of every market: that of the section where it is on, else that of the parameters. The money-anchored rule
    /// has a stock term of its own, which the section leaves alone.
    pub(super) fn fit_stock_gains(&mut self) {
        let (inp, params, trade) = (&*self.inputs, &self.params, &self.trade);
        let re = self.layout.re_cells.as_deref();
        let gains = if self.stocked_prices && trade.anchor.is_none() {
            stocked_gains(inp, params, trade, re, &self.layout.price_gain)
        } else {
            inventory_gains(inp, params, trade, re)
        };
        if gains != self.layout.inventory_gain {
            Arc::make_mut(&mut self.layout).inventory_gain = gains;
        }
    }
}
