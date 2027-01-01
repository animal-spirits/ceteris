//! A country's local-unit state restated at a factor r (RFC 0482, ADRs 0712 and 0713): what a
//! currency-union entry at the cross rate r = e_X / e_U does before ADR 0675's re-take, and, with
//! the ledger and the currency's own levels, a redenomination ([`EconWorld::redenominate`]).
//!
//! A currency whose prices have run away drops zeros at the start of a month (RFC 0686), as countries do, so its money keeps fitting
//! the ledger: nothing real changes.

use ceteris_core::ledger::AccountId;
use ceteris_core::schedule::SystemId;

use crate::events::ZEROS_DROPPED;
use crate::exact::scale;
use crate::world::{EconWorld, MONEY_SCALE};

/// P326: how many times the opening's a currency's prices reach before it drops zeros. A payment in a large country's money outgrows the
/// ledger at some thousand times.
pub const RUN_AWAY: f64 = 100.0;

/// How many old units make a new one. Brazil dropped three zeros in five of its six changes of value.
pub const ZEROS: f64 = 1000.0;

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
    /// as balances do, exactly to the nearest minor unit, ties to even. The smoothed sourcing
    /// price is in the numeraire and stays; what the shares read of it follows the posted price. The
    /// country's unit factor u_c multiplies by `r` (ADR 0713). Quantities, shares, rates and
    /// numeraire amounts stay; the ledger is the caller's. Needs the currency layer.
    pub(crate) fn restate_local(&mut self, country: usize, ex: f64, eu: f64) {
        let r = ex / eu;
        if self.anchored_expectations
            && let Some(pay) = (self.pay_growth.as_mut()).and_then(|x| x.pay.get_mut(country))
        {
            *pay += libm::log(r);
        }
        if self.banks.is_some() {
            self.banks = self.restated_banks(country, ex, eu);
        }
        let inp = &*self.inputs;
        let ng = inp.n_goods();
        let provinces: Vec<usize> = (0..inp.n_provinces())
            .filter(|&i| inp.country_of(i) == country)
            .collect();
        let pops: Vec<usize> = (0..inp.n_pops())
            .filter(|&k| inp.country_of(inp.pops.province[k] as usize) == country)
            .collect();
        let enterprises: Vec<usize> = (0..inp.n_enterprises())
            .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == country)
            .collect();
        for &i in &provinces {
            for cell in i * ng..(i + 1) * ng {
                self.markets.price[cell] *= r;
                self.price_index[cell] *= r;
                if let Some(chain) = &mut self.anchor_chain {
                    chain.price[cell] *= r;
                }
                if let Some(p) = self.weight_price.get_mut(cell) {
                    *p *= r;
                }
            }
            self.wage[i] *= r;
            if let Some(x) = &mut self.stock_credit {
                x.restate(i, r);
            }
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
            if let Some(p) = &mut self.payouts {
                p.restate(e, r);
            }
        }
        if let Some(p) = &mut self.monetary {
            if let Some(l) = p.level.get_mut(country) {
                *l *= r;
            }
            if let Some(past) = p.past.get_mut(country) {
                past.iter_mut().for_each(|l| *l *= r);
            }
            if let Some(q) = p.quarters.get_mut(country) {
                q.restate(r);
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

    /// The currencies that drop zeros before the next month: those whose prices stand above [`RUN_AWAY`] times the opening's, and those
    /// pegged to them, which share their unit. The numeraire keeps its own, since every rate is in it.
    pub fn due_to_drop_zeros(&self) -> Vec<usize> {
        let Some((cur, fx)) = (self.currencies.as_ref()).and_then(|c| Some((c, c.fx.as_ref()?)))
        else {
            return Vec::new();
        };
        let over = |a: usize| cur.price_level[a] > RUN_AWAY * fx.base[a];
        if !(0..cur.e.len()).any(over) {
            return Vec::new();
        }
        let anchor = self.area_anchors();
        (0..cur.e.len())
            .filter(|&a| {
                let root = anchor[a];
                !cur.retired[a] && root as u32 != cur.numeraire && over(root)
            })
            .collect()
    }

    /// The first currency that dropped zeros in this run, and the month. A run that should be calm failed if there is one.
    pub fn first_to_drop_zeros(&self) -> Option<(u32, u32)> {
        (self.events.events().iter())
            .find(|e| e.system == SystemId(246) && e.kind == ZEROS_DROPPED)
            .map(|e| (e.subject.0, e.tick + 1))
    }

    /// Drops the zeros that [`EconWorld::due_to_drop_zeros`] names.
    pub(crate) fn drop_zeros(&mut self) {
        for a in self.due_to_drop_zeros() {
            self.redenominate(a, ZEROS);
        }
    }

    /// Replaces currency `a`, between two months, by one of which each unit is `old` of the old ones: every balance, price, wage
    /// and other amount in it is divided by `old` and its exchange rate multiplied. The changes of the balances are the next
    /// month's, as those of a [`EconWorld::scale_money`]. Not for the numeraire.
    pub fn redenominate(&mut self, a: usize, old: f64) {
        let cur = self.currencies.as_ref().expect("needs currencies");
        assert_ne!(a as u32, cur.numeraire, "every rate is in the numeraire");
        let members: Vec<usize> = (0..cur.of_country.len())
            .filter(|&c| cur.of_country[c] as usize == a)
            .collect();
        for c in members {
            self.restate_local(c, 1.0, old);
        }
        let from = self.ledger.journal().len();
        self.scratch.money_scaled.get_or_insert(from);
        let cur = self.currencies.as_mut().expect("checked");
        for k in 0..self.ledger.n_accounts() {
            let id = AccountId(k as u32);
            if cur.of_account[k] as usize == a && id != cur.mint[a] && self.ledger.is_open(id) {
                let held = self.ledger.money_wide(id);
                let change = minor(held, 1.0, old) - held;
                crate::fx::move_wide(&mut self.ledger, MONEY_SCALE, cur.mint[a], id, change);
            }
        }
        for levels in [
            &mut cur.price_level,
            &mut cur.base_index,
            &mut cur.chain_level,
            &mut cur.base_money,
        ] {
            if let Some(l) = levels.get_mut(a) {
                *l /= old;
            }
        }
        cur.e[a] *= old;
        cur.m[a] *= old;
        if let Some(p) = &mut self.monetary {
            p.restate_pegs(|c| cur.of_country[c] as usize == a, old);
        }
        if let Some(p) = &mut self.export_prices {
            p.restate(a as u32, 1.0 / old);
        }
    }
}
