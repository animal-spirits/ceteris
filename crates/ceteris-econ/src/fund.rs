//! Loans of the International Monetary Fund to governments that lenders shut out (RFC 0659). Dollars go to the central bank, and
//! the government spends their value in its own money. It pays them back once the programme ends, before what it owes anyone else.

use ceteris_core::ledger::{AccountId, Flow, Ledger};
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::currency::Currencies;
use crate::fx::{move_wide, sellable, trade};
use crate::world::{INTEREST, LOAN};

/// P294, a programme's size over the country's GDP: the median of the 1980s and of 2003 to 2007 (Reinhart and Trebesch 2016,
/// Figure 6).
pub const SIZE: f64 = 0.04;

/// P295, months in which it is paid out: about three years, the mean length of programmes by the late 1990s (the same, Figure 8).
pub const PAID_OUT: u32 = 36;

/// P296, months after those in which it is paid back: a stand-by loan of three years is due within five (Krahnke 2020).
pub const PAID_BACK: u32 = 24;

/// What a country owes the Fund, in minor units of the numeraire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loan {
    /// Months until it is paid back; 0 without a loan.
    pub left: u32,
    /// What it still pays out a month while it does.
    pub part: i128,
    /// Lent and not paid back yet.
    pub owed: i128,
}

/// What moves in a month, in minor units of the numeraire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Month {
    /// Paid out.
    pub lent: i128,
    /// Paid back.
    pub repaid: i128,
    /// Interest paid.
    pub interest: i128,
}

impl Loan {
    /// A programme of `total`.
    pub fn new(total: i128) -> Self {
        Self {
            left: PAID_OUT + PAID_BACK,
            part: total / i128::from(PAID_OUT),
            owed: 0,
        }
    }

    /// A month of the loan at the annual `rate`.
    pub fn month(&mut self, rate: f64) -> Month {
        if self.left == 0 {
            return Month::default();
        }
        let mut m = Month {
            interest: (self.owed as f64 * rate.max(0.0) / 12.0).round() as i128,
            ..Month::default()
        };
        if self.left > PAID_BACK {
            m.lent = self.part;
        } else {
            m.repaid = self.owed / i128::from(self.left);
        }
        self.owed += m.lent - m.repaid;
        self.left -= 1;
        m
    }
}

/// Posts `m` between the Fund and `government`, whose money is currency `k`, and returns what the government has more in that
/// money. The financiers of the numeraire hold the Fund's dollars; the central bank buys them with new money, and sells its
/// reserves for what the government pays back, as far as they reach.
pub(crate) fn post(
    cur: &Currencies,
    ledger: &mut Ledger,
    k: usize,
    government: AccountId,
    m: Month,
) -> i128 {
    let own = k == cur.numeraire as usize;
    let rate = if own { 1.0 } else { cur.e[k] };
    let here = |x: i128| (x as f64 / rate).round() as i128;
    let (lent, repaid, interest) = (here(m.lent), here(m.repaid), here(m.interest));
    let world = cur.financier[k];
    if !own {
        trade(cur, ledger, k, -lent, -m.lent);
    }
    let mut flow = |f: Flow, from, to, x| move_wide(ledger, f, from, to, x);
    flow(LOAN, world, government, lent);
    flow(LOAN, government, world, repaid);
    flow(INTEREST, government, world, interest);
    if !own {
        let reserves = ledger.money_wide(cur.reserve[k]);
        let (paid, due) = (repaid + interest, m.repaid + m.interest);
        if due <= reserves {
            trade(cur, ledger, k, paid, due);
        } else if let Some((sold, value)) = sellable(reserves, rate) {
            trade(cur, ledger, k, sold, value);
        }
    }
    lent - repaid - interest
}

/// Writes the loans of a snapshot.
pub(crate) fn encode(loans: &[Loan], e: &mut Encoder) {
    e.count(loans.len());
    for l in loans {
        e.u32(l.left);
        e.i128(l.part);
        e.i128(l.owed);
    }
}

/// Reads what [`encode`] wrote for `n` countries.
///
/// # Errors
///
/// Loans of another number of countries, or that no programme leaves.
pub(crate) fn decode(d: &mut Decoder, n: usize) -> Result<Vec<Loan>, DecodeError> {
    let len = d.count()?;
    let loans = (0..len.min(n))
        .map(|_| {
            Ok(Loan {
                left: d.u32()?,
                part: d.i128()?,
                owed: d.i128()?,
            })
        })
        .collect::<Result<Vec<_>, DecodeError>>()?;
    let sound = |l: &Loan| l.left <= PAID_OUT + PAID_BACK && l.part >= 0 && l.owed >= 0;
    if len != n || !loans.iter().all(sound) {
        return Err(DecodeError("loans of the Fund by country".into()));
    }
    Ok(loans)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All of it is paid out in three years and back in two, with interest on what is owed.
    #[test]
    fn a_programme_pays_out_and_is_paid_back() {
        let mut l = Loan::new(36_000);
        let mut sum = Month::default();
        for month in 0..60 {
            let m = l.month(0.12);
            assert!(m.lent == 0 || m.repaid == 0);
            if month == 36 {
                assert_eq!((m.repaid, m.interest), (1_500, 360));
            }
            sum.lent += m.lent;
            sum.repaid += m.repaid;
        }
        assert_eq!((sum.lent, sum.repaid), (36_000, 36_000));
        assert_eq!((l.left, l.owed), (0, 0));
        assert_eq!(l.month(0.12), Month::default());
    }

    #[test]
    fn a_snapshot_keeps_the_loans() {
        let mut l = Loan::new(1 << 70);
        l.month(0.0);
        let loans = vec![l, Loan::default()];
        let mut e = Encoder::default();
        encode(&loans, &mut e);
        let bytes = e.into_bytes();
        assert_eq!(decode(&mut Decoder::new(&bytes), 2).unwrap(), loans);
        assert!(decode(&mut Decoder::new(&bytes), 3).is_err());
    }
}
