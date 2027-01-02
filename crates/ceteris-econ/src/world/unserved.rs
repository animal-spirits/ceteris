//! Slow buyers leave a seller for what it can't deliver (RFC 0732).

use super::*;

/// What is left at the least of the weight that a seller's price asks for, after any time without goods (RFC 0732 D2).
const LEAST_LEFT: f64 = 1e-3;

impl<T: Real + Send + Sync> EconWorld<T> {
    /// Under S12, takes from the quantity weight that buyers hold of each country and traded good the part of this month's orders
    /// that the country's sellers together didn't fill. It comes back as after any other change, `rho` of the gap a month.
    pub(crate) fn leave_unserved(&mut self) {
        if self.smooth.is_empty() {
            return;
        }
        let (ng, nt) = (self.inputs.n_goods(), self.inputs.goods.traded);
        let none = || vec![T::cst(0.0); self.smooth.len()];
        let (mut asked, mut got) = (none(), none());
        // by how much the country's sellers weigh as if they were dearer, one number for all of them (ADR 1295)
        let mut dearer = vec![T::cst(1.0); self.smooth.len()];
        let m = &self.markets;
        for cell in (0..m.price.len()).filter(|&cell| cell % ng < nt && m.active[cell]) {
            let at = self.inputs.country_of(cell / ng) * ng + cell % ng;
            let orders = [m.demand_int[cell], m.demand_hh[cell]];
            for (order, fill) in orders.into_iter().zip(self.scratch.fill[cell]) {
                asked[at] += order;
                got[at] += order * fill;
            }
            dearer[at] = self.weight_price[cell] / m.price[cell];
        }
        for (at, held) in self.smooth.iter_mut().enumerate() {
            let g = at % ng;
            // rounding in the sums is no want of goods
            if self.trade.rho_of(g) >= 1.0 || got[at].value() >= asked[at].value() * (1.0 - 1e-9) {
                continue;
            }
            let gap = dearer[at].ln() * -self.kernel.theta(g);
            let floor = T::cst(libm::log(LEAST_LEFT)).min(gap);
            let left = if got[at].value() > 0.0 {
                (gap + (got[at] / asked[at]).ln()).max(floor)
            } else {
                floor
            };
            *held += left - gap;
        }
    }
}
