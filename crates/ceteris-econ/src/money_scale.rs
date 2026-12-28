//! The god-mode scale of a currency's money stock, the State edit `money_scale.<country>`
//! (RFC 0553 D2, ADR 0909): every money balance of the currency the country uses times lambda,
//! the mint taking the difference, with the integer amounts that stand for balances off the
//! ledger. Prices, wages, incomes, expectations, the anchor chain, policy price levels, fiscal
//! bases and static nominal references stay, and the money anchor's I0 and M0 are not re-taken.

use ceteris_core::ledger::{AccountId, Entry, Ledger};
use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::exact::scale;
use crate::world::{EconWorld, MONEY_SCALE};

/// Tag of the section a snapshot carries while a scale's postings wait for the next tick.
const SNAPSHOT_TAG: u32 = 0x3A6E_6F09;

/// Writes the [`MONEY_SCALE`] entries of `ledger`'s journal from position `from` on, the postings
/// the next tick takes over; their money is in the balances.
pub(crate) fn encode_pending(ledger: &Ledger, from: usize, e: &mut Encoder) {
    let pending: Vec<&Entry> = ledger
        .journal()
        .iter()
        .skip(from)
        .filter(|x| x.flow == MONEY_SCALE)
        .collect();
    e.u32(SNAPSHOT_TAG);
    e.u32s(&pending.iter().map(|x| x.from.0).collect::<Vec<_>>());
    e.u32s(&pending.iter().map(|x| x.to.0).collect::<Vec<_>>());
    e.i64s(&pending.iter().map(|x| x.amount).collect::<Vec<_>>());
}

/// Whether the section of [`encode_pending`] comes next.
pub(crate) fn pending_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(SNAPSHOT_TAG as usize)
}

/// Reads the section of [`encode_pending`] back into the journal of `ledger`.
pub(crate) fn decode_pending(ledger: &mut Ledger, d: &mut Decoder) -> Result<(), DecodeError> {
    d.u32()?;
    let (from, to, amount) = (d.u32s()?, d.u32s()?, d.i64s()?);
    let n = ledger.n_accounts();
    if from.len() != to.len()
        || from.len() != amount.len()
        || from.iter().chain(&to).any(|&a| a as usize >= n)
    {
        return Err(DecodeError("pending money scale postings".into()));
    }
    for ((from, to), amount) in from.into_iter().zip(to).zip(amount) {
        ledger.restore_entry(Entry {
            flow: MONEY_SCALE,
            from: AccountId(from),
            to: AccountId(to),
            amount,
        });
    }
    Ok(())
}

/// `x lambda` exactly, to the nearest minor unit, ties to even.
fn scaled(x: i128, lambda: f64) -> Option<i128> {
    scale(x, lambda, 1.0)
}

/// The change of each money balance a scale makes, and the amounts off the ledger it scales.
struct Plan {
    /// The currency's mint, which takes minus every change.
    mint: AccountId,
    /// (account, change) for every other account of the currency with a nonzero change, in ID
    /// order.
    changes: Vec<(AccountId, i64)>,
    /// (pop, new carried balance) of the consumption rule.
    after: Vec<(usize, i64, i64)>,
    /// (country, new pending one-off) of the fiscal system.
    one_off: Vec<(usize, i64)>,
    /// (country, new amount set aside for purchases) of the fiscal system (RFC 0587).
    reserve: Vec<(usize, [i128; 2])>,
    /// What each country owes the IMF, where the currency is the numeraire (RFC 0659).
    fund: Vec<crate::fund::Loan>,
    /// The banks' books (RFC 0589).
    banks: Option<crate::banks::Banks>,
}

impl EconWorld {
    /// Whether country `c` uses the currency of country `country`: every country without the
    /// currency layer, which has one money.
    fn same_money(&self, country: usize, c: usize) -> bool {
        self.currencies
            .as_ref()
            .is_none_or(|cur| cur.of_country[c] == cur.of_country[country])
    }

    /// The plan of [`EconWorld::scale_money`], or `None` where a scaled amount leaves its type:
    /// a narrow balance beyond `i64`, a change beyond one `i64` posting, or a scaled carried
    /// balance or one-off beyond `i64`.
    fn scale_plan(&self, country: usize, lambda: f64) -> Option<Plan> {
        let (mint, of_account) = match &self.currencies {
            Some(cur) => {
                let k = cur.of_country[country];
                (cur.mint[k as usize], Some((k, &cur.of_account)))
            }
            None => (self.layout.accounts.mint, None),
        };
        let mut changes = Vec::new();
        for a in 0..self.ledger.n_accounts() {
            let id = AccountId(a as u32);
            let ours = of_account.is_none_or(|(k, of)| of[a] == k);
            if id == mint || !ours || !self.ledger.is_open(id) {
                continue;
            }
            let old = self.ledger.money_wide(id);
            let new = scaled(old, lambda)?;
            if !self.ledger.is_wide(id) && i64::try_from(new).is_err() {
                return None;
            }
            let change = i64::try_from(new - old).ok()?;
            if change != 0 {
                changes.push((id, change));
            }
        }
        // the mint's balance must stay within its own (wide) range after every posting
        let total: i128 = changes.iter().map(|&(_, x)| i128::from(x)).sum();
        self.ledger.money_wide(mint).checked_sub(total)?;
        let inp = &*self.inputs;
        let mut after = Vec::new();
        if let Some(c) = &self.consumption {
            for (k, &x) in c.after.iter().enumerate() {
                if self.same_money(country, inp.country_of(inp.pops.province[k] as usize)) {
                    let by = |x: i64| i64::try_from(scaled(i128::from(x), lambda)?).ok();
                    after.push((k, by(x)?, by(c.saved[k])?));
                }
            }
        }
        let (mut one_off, mut reserve) = (Vec::new(), Vec::new());
        if let Some(g) = &self.fiscal {
            for (c, &x) in g.one_off.iter().enumerate() {
                if self.same_money(country, c) {
                    one_off.push((c, i64::try_from(scaled(i128::from(x), lambda)?).ok()?));
                    if let Some(p) = &g.purchases {
                        let [consumed, invested] = p.reserve[c];
                        reserve.push((c, [scaled(consumed, lambda)?, scaled(invested, lambda)?]));
                    }
                }
            }
        }
        let numeraire =
            |cur: &crate::currency::Currencies| cur.of_country[country] == cur.numeraire;
        let fund = match &self.fiscal {
            Some(g) if self.currencies.as_ref().is_some_and(numeraire) => (g.fund.iter())
                .map(|l| {
                    Some(crate::fund::Loan {
                        part: scaled(l.part, lambda)?,
                        owed: scaled(l.owed, lambda)?,
                        ..*l
                    })
                })
                .collect::<Option<Vec<_>>>()?,
            _ => Vec::new(),
        };
        let banks = match &self.banks {
            None => None,
            Some(b) => {
                let mut scaled = b.scaled(
                    |c| self.same_money(country, c),
                    |e| inp.country_of(inp.enterprises.province[e] as usize),
                    |i| inp.country_of(i),
                    |x| scaled(x, lambda),
                    |a| scaled(self.ledger.money_wide(a), lambda),
                )?;
                // homes are worth more only once prices have followed the money
                scaled.homes.pledged.clone_from(&b.homes.pledged);
                Some(scaled)
            }
        };
        Some(Plan {
            mint,
            changes,
            after,
            one_off,
            reserve,
            fund,
            banks,
        })
    }

    /// Multiplies every money balance of the currency `country` uses by `lambda` (ADR 0909):
    /// each balance other than the mint's to the nearest minor unit, ties to even, the mint
    /// paying (or taking) each change under [`MONEY_SCALE`], so the money identity holds
    /// exactly; each pop's carried balance of the consumption rule, each pending one-off
    /// transfer and each amount set aside for purchases of the currency scale alike. With the money anchor on and its base not yet
    /// taken, the base is taken first at the current index and the money before the scale; it
    /// is never re-taken. Returns `false`, changing nothing, where a scaled amount leaves its
    /// type ([`EconWorld::scale_plan`]); the caller has checked `country` and `lambda`.
    pub fn scale_money(&mut self, country: usize, lambda: f64) -> bool {
        let Some(plan) = self.scale_plan(country, lambda) else {
            return false;
        };
        crate::systems::take_money_anchor_base(self);
        let start = self.ledger.journal().len();
        self.scratch.money_scaled.get_or_insert(start);
        for &(a, change) in &plan.changes {
            self.ledger.transfer(MONEY_SCALE, plan.mint, a, change);
        }
        self.banks = plan.banks;
        if let Some(c) = &mut self.consumption {
            for &(k, after, saved) in &plan.after {
                (c.after[k], c.saved[k]) = (after, saved);
            }
        }
        if let Some(g) = &mut self.fiscal {
            for &(c, x) in &plan.one_off {
                g.one_off[c] = x;
            }
            if !plan.fund.is_empty() {
                g.fund = plan.fund;
            }
            if let Some(p) = &mut g.purchases {
                for &(c, x) in &plan.reserve {
                    p.reserve[c] = x;
                }
            }
        }
        true
    }
}

impl<T: Real> EconWorld<T> {
    /// Multiplies the money of country c's pops by `growth[c]`, their mint paying or taking the
    /// change (ADR 1011). A transfer in proportion to balances moves no choice by itself. The
    /// consumption rule's carried balances scale alike, and the money anchor's M0 moves with
    /// its currency's money, so the anchor's target stays.
    pub fn grow_money(&mut self, growth: &[f64]) {
        if growth.iter().all(|&x| x == 1.0) {
            return;
        }
        let (inp, acc) = (&*self.inputs, &self.layout.accounts);
        let fits = |x: i128| {
            i64::try_from(x).unwrap_or_else(|_| panic!("a pop's money leaves i64 as it grows"))
        };
        let grown = |x: i64, by: f64| {
            fits(scaled(i128::from(x), by).expect("a growth factor is finite and positive"))
        };
        let issued = |w: &Self| -> Vec<i128> {
            match &w.currencies {
                Some(cur) => cur.mint.iter().map(|&m| w.ledger.money_wide(m)).collect(),
                None => vec![w.ledger.money_wide(w.layout.accounts.mint)],
            }
        };
        let before = issued(self);
        for (k, &a) in acc.pop.iter().enumerate() {
            let by = growth[inp.country_of(inp.pops.province[k] as usize)];
            let mint = match &self.currencies {
                Some(cur) => cur.mint[cur.of_account[a.0 as usize] as usize],
                None => acc.mint,
            };
            let old = self.ledger.money(a);
            let change = grown(old, by) - old;
            if change != 0 {
                self.ledger.transfer(MONEY_SCALE, mint, a, change);
            }
            if let Some(c) = &mut self.consumption {
                c.after[k] = grown(c.after[k], by);
                c.saved[k] = grown(c.saved[k], by);
            }
        }
        let by: Vec<f64> = issued(self)
            .iter()
            .zip(&before)
            .map(|(&now, &then)| {
                if then == 0 {
                    1.0
                } else {
                    now as f64 / then as f64
                }
            })
            .collect();
        match &mut self.currencies {
            // empty until the anchor has taken its base
            Some(cur) => (cur.base_money.iter_mut().zip(&by)).for_each(|(m, x)| *m *= x),
            None => {
                if let Some((_, m)) = &mut self.anchor_base {
                    *m *= by[0];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_balance_scales_to_the_nearest_minor_unit_ties_to_even() {
        assert_eq!(scaled(5, 0.5), Some(2));
        assert_eq!(scaled(7, 0.5), Some(4));
        assert_eq!(scaled(-5, 0.5), Some(-2));
        assert_eq!(scaled(-7, 0.5), Some(-4));
        assert_eq!(scaled(3, 1.1), Some(3));
        assert_eq!(scaled(10, 1.01), Some(10));
        // 1.01 is above 1.01 as an f64, so 50 x 1.01 lies above the tie
        assert_eq!(scaled(50, 1.01), Some(51));
        assert_eq!(scaled(51, 1.01), Some(52));
        // exact beyond 2^53, where an f64 product would round first
        let big = (1i128 << 60) + 1;
        assert_eq!(scaled(big, 2.0), Some(2 * big));
        assert_eq!(scaled(i128::MAX, 2.0), None);
    }
}
