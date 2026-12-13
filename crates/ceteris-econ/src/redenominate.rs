//! A country's local-unit state restated at a factor r (RFC 0482, ADRs 0712 and 0713): what a
//! currency-union entry at the cross rate r = e_X / e_U does before ADR 0675's re-take, and, with
//! the ledger and the currency's own levels, a redenomination.

use crate::world::EconWorld;

/// `x` times `r`, to the nearest minor unit, ties to even, as balances convert (ADR 0674).
fn minor(x: i128, r: f64) -> i128 {
    (x as f64 * r).round_ties_even() as i128
}

impl EconWorld {
    /// Restates every level held in `country`'s local unit at `r` (ADR 0712): posted prices of
    /// its provinces' cells and buyer prices of its destinations, province wages and the wage
    /// grid, pop income, enterprise sales and profit, the anchor chain's prices of its cells, the
    /// monetary policy's price levels, the fiscal instrument bases, the energy wedges, the
    /// consumption rule's carried balance and expected income, and the investment rule's money
    /// sums. f64 levels multiply by `r`, integer amounts round to the nearest minor unit, ties to
    /// even, and the smoothed sourcing price, a log level, shifts by `-(theta + 1) ln r`. The
    /// country's unit factor u_c multiplies by `r` (ADR 0713). Quantities, shares, rates and
    /// numeraire amounts stay; the ledger is the caller's. Needs the currency layer.
    pub(crate) fn restate_local(&mut self, country: usize, r: f64) {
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
            if let Some(grid) = &mut self.wage_grid {
                let per = grid.wage.len() / inp.n_provinces();
                for w in &mut grid.wage[i * per..(i + 1) * per] {
                    *w *= r;
                }
            }
        }
        if !self.smooth.is_empty() {
            self.refresh_weight_prices();
        }
        for &k in &pops {
            self.income[k] *= r;
            if let Some(c) = &mut self.consumption {
                c.after[k] = minor(i128::from(c.after[k]), r) as i64;
                c.expected[k] *= r;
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
            for levels in [&mut p.level, &mut p.year_level] {
                if let Some(l) = levels.get_mut(country) {
                    *l *= r;
                }
            }
        }
        if let Some(g) = &mut self.fiscal {
            for x in &mut g.fiscal[country].instruments {
                x.base = minor(x.base, r);
            }
        }
        if let Some(policy) = &mut self.energy {
            for w in &mut policy.countries[country].wedge {
                *w = minor(*w, r);
            }
        }
        let cur = self
            .currencies
            .as_mut()
            .expect("a restatement needs currencies");
        cur.unit[country] *= r;
    }
}
