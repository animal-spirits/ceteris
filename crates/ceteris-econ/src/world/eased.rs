//! Prices of makers who come to answer them more (RFC 0719, `section.sector_growth`): the reactions of the price rule of 8.2 follow
//! what a market takes without swinging as an industry loses its workers.

use super::*;
use crate::production::rho;

/// The least part of the price that a maker counts as left for pay and profit. One that sells below what its inputs cost makes
/// nothing, and its answer has no bound as it nears that point.
const LEAST_LEFT: f64 = 1e-3;

/// What a unit's inputs cost at the prices `index` of its province.
fn bought<T: Real>(coef: &[f64], index: &[T]) -> f64 {
    (coef.iter().zip(index))
        .filter(|(a, _)| **a > 0.0)
        .map(|(a, p)| a * p.value())
        .sum()
}

impl<T: Real> EconWorld<T> {
    /// The factor on both reactions of each market's price, `[province * n_goods + g]`: J of the opening over J now, at most 1, J being
    /// what [`crate::inputs::MarketElasticity::j`] caps them by (ADR 1303). `None` where the sectors do not grow apart, without a
    /// calibration and under the money-anchored rule.
    pub(crate) fn eased_reactions(&self) -> Option<Vec<f64>> {
        self.sector_growth.as_ref()?;
        let (inp, trade) = (&*self.inputs, &self.trade);
        let m = inp.market_elasticity.as_ref()?;
        if trade.anchor.is_some() {
            return None;
        }
        let (ng, sigma) = (inp.n_goods(), self.params.sigma_fl);
        let buyer = crate::systems::buyer_index(self);
        let index = buyer.as_deref().unwrap_or(&self.price_index);
        // the largest supply elasticity of each market's makers, as the calibration has it at the opening
        let mut now = vec![0.0f64; m.supply.len()];
        for e in 0..inp.n_enterprises() {
            let ent = &inp.enterprises;
            let (at, good) = (ent.province[e] as usize, usize::from(ent.good[e]));
            let (_, l0) = crate::systems::tech(inp, &self.scratch.drift, &self.scratch.cap, e);
            let workers = self.employment[e].value();
            if workers > 0.0 && l0 > 0.0 {
                let s_l = inp.ent_s_l(e);
                let pay_over_profit = s_l / (1.0 - s_l) * libm::pow(workers / l0, rho(sigma));
                let price = self.markets.price[at * ng + good].value();
                let left = 1.0 - bought(&self.layout.coef[e], &index[at * ng..]) / price;
                let cell = &mut now[at * ng + good];
                *cell = cell.max(sigma * pay_over_profit / left.max(LEAST_LEFT));
            }
        }
        let re = self.layout.re_cells.as_deref();
        let factor = |(i, &eps): (usize, &f64)| {
            let policy = re.and_then(|re| re[i].as_ref());
            let lp = policy.map(|p| trade.re_loop(i % ng, p.steady));
            let j = |eps: f64| m.j_at(i, eps, self.params.eta, trade, lp);
            let (then, now) = (j(m.supply[i]), j(eps));
            if now > then && then > 0.0 {
                then / now
            } else {
                1.0
            }
        };
        Some(now.iter().enumerate().map(factor).collect())
    }
}
