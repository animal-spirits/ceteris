//! A country's local-unit state restated at a factor r (RFC 0482, ADRs 0712 and 0713): what a
//! currency-union entry at the cross rate r = e_X / e_U does before ADR 0675's re-take, and, with
//! the ledger and the currency's own levels, a redenomination.

use crate::exact::scale;
use crate::world::EconWorld;

/// `x e_X / e_U`, exactly, to the nearest minor unit, ties to even, as balances convert (ADR
/// 0674); the caller has checked it fits ([`EconWorld::local_amounts_fit`]).
fn minor(x: i128, ex: f64, eu: f64) -> i128 {
    scale(x, ex, eu).expect("an entry checks its conversions")
}

fn minor64(x: i64, ex: f64, eu: f64) -> i64 {
    i64::try_from(minor(i128::from(x), ex, eu)).expect("an entry checks its conversions")
}

impl EconWorld {
    /// Whether `country`'s integer local-unit amounts (the consumption rule's carried balance,
    /// the pending one-off transfer, the monthly transfer, standing purchases and what is set aside for purchases, the banks' books, the fiscal
    /// instrument bases and the energy wedges) convert
    /// at `e_X / e_U` within their types, and its unit factor stays finite and positive.
    pub(crate) fn local_amounts_fit(&self, country: usize, ex: f64, eu: f64) -> bool {
        let fits64 =
            |x: i64| scale(i128::from(x), ex, eu).is_some_and(|y| i64::try_from(y).is_ok());
        let fits = |x: i128| scale(x, ex, eu).is_some();
        let inp = &*self.inputs;
        let unit = self.currencies.as_ref().map_or(1.0, |c| c.unit[country]) * (ex / eu);
        unit.is_finite()
            && unit > 0.0
            && self.consumption.as_ref().is_none_or(|c| {
                (0..inp.n_pops())
                    .filter(|&k| inp.country_of(inp.pops.province[k] as usize) == country)
                    .all(|k| fits64(c.after[k]) && fits64(c.saved[k]))
            })
            && self.fiscal.as_ref().is_none_or(|g| {
                let ng = inp.n_goods();
                fits64(g.one_off[country])
                    && fits64(g.transfer[country])
                    && g.purchases
                        .as_ref()
                        .is_none_or(|p| p.reserve[country].iter().all(|&x| fits(x)))
                    && (g.final_demand.iter().skip(country * ng).take(ng)).all(|&x| fits64(x))
                    && g.fiscal[country].instruments.iter().all(|x| fits(x.base))
            })
            && (self.banks.is_none() || self.restated_banks(country, ex, eu).is_some())
            && (self.energy.as_ref())
                .is_none_or(|p| p.countries[country].wedge.iter().all(|&w| fits(w)))
    }

    /// The banks with `country`'s books at `e_X / e_U` (RFC 0589), its ledger account converted
    /// likewise; `None` with banks off or where an amount does not fit.
    fn restated_banks(&self, country: usize, ex: f64, eu: f64) -> Option<crate::banks::Banks> {
        let inp = &*self.inputs;
        self.banks.as_ref()?.scaled(
            |c| c == country,
            |e| inp.country_of(inp.enterprises.province[e] as usize),
            |i| inp.country_of(i),
            |x| scale(x, ex, eu),
            |a| scale(self.ledger.money_wide(a), ex, eu),
        )
    }

    /// Restates every level held in `country`'s local unit at `r = e_X / e_U` (ADR 0712): posted prices of
    /// its provinces' cells and buyer prices of its destinations, province wages and the wage
    /// grid, pop income, enterprise sales and profit, the anchor chain's prices of its cells, the
    /// monetary policy's price levels, the fiscal instrument bases, the energy wedges, the
    /// consumption rule's carried balance and expected income, and the investment rule's money
    /// sums, the pending one-off transfer, the monthly transfer, the standing purchases and what is set aside for purchases. f64 levels multiply by `r`, integer amounts convert
    /// as balances do, exactly to the nearest minor unit, ties to even, and the smoothed sourcing price, a log level, shifts by `-(theta + 1) ln r`. The
    /// country's unit factor u_c multiplies by `r` (ADR 0713). Quantities, shares, rates and
    /// numeraire amounts stay; the ledger is the caller's. Needs the currency layer.
    pub(crate) fn restate_local(&mut self, country: usize, ex: f64, eu: f64) {
        let r = ex / eu;
        if self.banks.is_some() {
            self.banks = self.restated_banks(country, ex, eu);
        }
        let inp = &*self.inputs;
        let (ng, nt) = (inp.n_goods(), inp.goods.traded);
        let provinces: Vec<usize> = (0..inp.n_provinces())
            .filter(|&i| inp.country_of(i) == country)
            .collect();
        let pops: Vec<usize> = (0..inp.n_pops())
            .filter(|&k| inp.country_of(inp.pops.province[k] as usize) == country)
            .collect();
        let enterprises: Vec<usize> = (0..inp.n_enterprises())
            .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == country)
            .collect();
        let ln_r = libm::log(r);
        for &i in &provinces {
            for cell in i * ng..(i + 1) * ng {
                self.markets.price[cell] *= r;
                self.price_index[cell] *= r;
                if let Some(chain) = &mut self.anchor_chain {
                    chain.price[cell] *= r;
                }
                let g = cell % ng;
                if g < nt && !self.smooth.is_empty() {
                    self.smooth[cell] -= (self.kernel.theta(g) + 1.0) * ln_r;
                }
            }
            self.wage[i] *= r;
        }
        if !self.smooth.is_empty() {
            self.refresh_weight_prices();
        }
        for &k in &pops {
            self.income[k] *= r;
            if let Some(c) = &mut self.consumption {
                c.after[k] = minor64(c.after[k], ex, eu);
                c.expected[k] *= r;
                c.saved[k] = minor64(c.saved[k], ex, eu);
                c.saving[k] *= r;
            }
        }
        for &e in &enterprises {
            self.sales[e] *= r;
            self.profit[e] *= r;
            if let Some(rule) = self.capital.as_mut().and_then(|k| k.rule.as_mut()) {
                rule.restate(e, r);
            }
        }
        if let Some(p) = &mut self.monetary {
            if let Some(l) = p.level.get_mut(country) {
                *l *= r;
            }
            if let Some(past) = p.past.get_mut(country) {
                past.iter_mut().for_each(|l| *l *= r);
            }
        }
        if let Some(g) = &mut self.fiscal {
            g.one_off[country] = minor64(g.one_off[country], ex, eu);
            g.transfer[country] = minor64(g.transfer[country], ex, eu);
            for x in g.final_demand.iter_mut().skip(country * ng).take(ng) {
                *x = minor64(*x, ex, eu);
            }
            if let Some(p) = &mut g.purchases {
                p.reserve[country] = p.reserve[country].map(|x| minor(x, ex, eu));
            }
            for x in &mut g.fiscal[country].instruments {
                x.base = minor(x.base, ex, eu);
            }
        }
        if let Some(policy) = &mut self.energy {
            for w in &mut policy.countries[country].wedge {
                *w = minor(*w, ex, eu);
            }
        }
        let cur = self
            .currencies
            .as_mut()
            .expect("a restatement needs currencies");
        cur.unit[country] *= r;
    }
}
