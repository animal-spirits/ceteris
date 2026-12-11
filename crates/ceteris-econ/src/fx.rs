//! System 231, the exchange-rate rule of the external-balance closure (ADR 0228, RFC 0366,
//! ADRs 0403 to 0407; `specs/money/SPEC.md`, P5a). Off unless `EconWorld::with_fx` set P184 and
//! P185.
//!
//! e_c(t) = m_c(t-1) (1 + i_c) / (1 + i* + Gamma_c Q_c(t)), with e_c numeraire per unit of c,
//! Q_c = q_c e_c(t-1) the financier's balance in numeraire value, m_c the anchoring expectation
//! (ADR 0622: the financier's excess return on holding c is (1 + i_c) m_c / e_c - (1 + i*)). Rates are monthly: the policy
//! rates of system 230 are annual and enter divided by 12; without monetary policy they are 0.

use ceteris_core::ledger::{AccountId, Flow, Ledger};

use crate::currency::Currencies;
use crate::monetary::Regime;
use crate::world::{EconWorld, RESERVES, to_numeraire_wide};

/// The rate that clears the financier's position `q` (numeraire value) given the expectation
/// `expected` of next month's rate.
pub fn rate(expected: f64, i_star: f64, i_c: f64, gamma_c: f64, q: f64) -> f64 {
    expected * (1.0 + i_c) / (1.0 + i_star + gamma_c * q)
}

/// The anchoring expectation after observing rate `e`.
pub fn anchor(m: f64, e: f64, decay: f64) -> f64 {
    m + decay * (e - m)
}

/// The most `i64` transfers a peg's [`trade`] makes for one balance: far past any position a run
/// reaches (one transfer moves about 9.2e14 numeraire units), so a restored balance beyond it is
/// refused rather than moved step by step.
pub const MAX_ABSORB_STEPS: u128 = 1 << 12;

/// Whether a peg's [`trade`] moves `balance` in at most [`MAX_ABSORB_STEPS`] transfers.
pub fn absorbable(balance: i128) -> bool {
    balance.unsigned_abs() <= MAX_ABSORB_STEPS * u128::from(i64::MAX.unsigned_abs())
}

/// Moves `amount` from `from` to `to` under `flow` in `i64` transfers; a negative amount moves
/// the other way.
fn move_wide(ledger: &mut Ledger, flow: Flow, from: AccountId, to: AccountId, amount: i128) {
    let mut left = amount;
    while left != 0 {
        let step = left.clamp(-i128::from(i64::MAX), i128::from(i64::MAX)) as i64;
        if step > 0 {
            ledger.transfer(flow, from, to, step);
        } else {
            ledger.transfer(flow, to, from, -step);
        }
        left -= i128::from(step);
    }
}

/// The numeraire value, in minor units, of `amount` minor units of a currency at `rate`.
fn value_at(amount: i128, rate: f64) -> i128 {
    (amount as f64 * rate).round() as i128
}

/// Currency `c`'s bank takes `amount` of c from its financier at `parity` (RFC 0454): c from the
/// financier to the mint, and its value from the bank's reserve account to the numeraire's
/// financier, both under [`RESERVES`]. A negative amount is the bank selling c for reserves.
fn trade(cur: &Currencies, ledger: &mut Ledger, c: usize, amount: i128, parity: f64) {
    move_wide(ledger, RESERVES, cur.financier[c], cur.mint[c], amount);
    let numeraire = cur.financier[cur.numeraire as usize];
    move_wide(
        ledger,
        RESERVES,
        cur.reserve[c],
        numeraire,
        value_at(amount, parity),
    );
}

pub fn step(w: &mut EconWorld) {
    let Some(cur) = &mut w.currencies else {
        return;
    };
    let Some(fx) = cur.fx.clone() else {
        return;
    };
    let n = cur.e.len();
    // each currency's bank is its first country's; union members follow the anchor's rate
    let mut bank_of = vec![usize::MAX; n];
    for (k, &c) in cur.of_country.iter().enumerate().rev() {
        bank_of[c as usize] = k;
    }
    let numeraire = cur.numeraire as usize;
    let annual = |w: &EconWorld, c: usize| w.monetary.as_ref().map_or(0.0, |p| p.rates[bank_of[c]]);
    let i_star = annual(w, numeraire) / 12.0;
    let cur = w.currencies.as_mut().expect("checked");
    let parity_of = |regime: Regime, of_country: &[u32], e: &[f64]| match regime {
        Regime::HardPeg { anchor, .. } => Some(e[of_country[anchor] as usize]),
        _ => None,
    };
    for (c, &bank) in bank_of.iter().enumerate() {
        if c as u32 == cur.numeraire {
            continue;
        }
        let regime = w.monetary.as_ref().map(|p| p.banks[bank].regime);
        let pegged = regime.and_then(|r| parity_of(r, &cur.of_country, &cur.e));
        let held = match (pegged, &mut w.monetary) {
            (Some(parity), Some(p)) => {
                let position = w.ledger.money_wide(cur.financier[c]);
                let reserves = w.ledger.money_wide(cur.reserve[c]);
                let pressure = to_numeraire_wide(value_at(position, parity));
                if p.banks[bank].defend(pressure, to_numeraire_wide(reserves)) {
                    trade(cur, &mut w.ledger, c, position, parity);
                    true
                } else {
                    // the bank sells what is left before it floats; flooring keeps the
                    // value it pays within its reserves
                    let sold = (reserves.max(0) as f64 / parity).floor() as i128;
                    trade(cur, &mut w.ledger, c, sold, parity);
                    false
                }
            }
            _ => false,
        };
        let e = if held {
            pegged.expect("held implies a peg")
        } else {
            let q = to_numeraire_wide(w.ledger.money_wide(cur.financier[c])) * cur.e[c];
            let i_c = w.monetary.as_ref().map_or(0.0, |p| p.rates[bank] / 12.0);
            rate(cur.m[c], i_star, i_c, fx.gamma[c], q)
        };
        cur.m[c] = anchor(cur.m[c], e, fx.decay);
        cur.e[c] = e;
    }
}
