//! What enterprises pay their owners (RFC 0642). By default an enterprise pays out all its money at E4. With
//! `section.payouts` on, its payout follows what it earns slowly (Lintner 1956; Poterba 1987), and what is left repays its
//! term loan the same month.

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the section of a snapshot, which follows risk appetite's.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F2C;

/// P274, the part of the gap between dividends and what profits call for that a year closes.
pub const SPEED: f64 = 0.30;

/// Months over which an enterprise learns what it earns before it keeps anything.
pub const WARM_UP: u32 = 12;

/// The enterprises' payouts (`EconWorld::payouts`).
#[derive(Clone, Debug, PartialEq)]
pub struct Payouts {
    /// Months since the switch.
    pub months: u32,
    /// Per enterprise, the monthly earnings that its payout follows, numeraire.
    pub usual: Vec<f64>,
    /// Per enterprise, what it keeps this month to repay its loan with, minor units.
    pub kept: Vec<i64>,
}

impl Payouts {
    /// `n` enterprises that have earned nothing yet.
    pub fn new(n: usize) -> Self {
        Self {
            months: 0,
            usual: vec![0.0; n],
            kept: vec![0; n],
        }
    }

    /// The part of the gap between what an enterprise earns and what its payout follows that this month closes.
    pub fn step(&self) -> f64 {
        if self.learning() {
            1.0 / f64::from(self.months + 1)
        } else {
            1.0 - libm::pow(1.0 - SPEED, 1.0 / 12.0)
        }
    }

    /// Whether this is one of the first [`WARM_UP`] months.
    pub fn learning(&self) -> bool {
        self.months < WARM_UP
    }

    /// Scales enterprise `e`'s amounts by `r`, for a new unit of money.
    pub fn restate(&mut self, e: usize, r: f64) {
        self.usual[e] *= r;
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.u32(self.months);
        e.f64s(&self.usual);
    }

    /// Reads the section `encode` writes, for `n` enterprises. Nothing is kept between months.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("payouts tag".into()));
        }
        let mut p = Self::new(n);
        p.months = d.u32()?;
        p.usual = d.f64s()?;
        if p.usual.len() != n {
            return Err(DecodeError("payouts length".into()));
        }
        Ok(p)
    }
}

/// What an enterprise that has earned `earned` this month after its costs would pay its owners; `usual` is its
/// [`Payouts::usual`]. The first [`WARM_UP`] months, with `learning`, it pays all of it and averages what it earns. `step` is
/// the month's ([`Payouts::step`]).
pub(crate) fn pay(usual: &mut f64, learning: bool, earned: f64, step: f64) -> f64 {
    *usual += step * (earned - *usual);
    if learning {
        earned.max(0.0)
    } else {
        usual.clamp(0.0, earned.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What an enterprise that earns `earned(t)` in month `t` pays out each month.
    fn run(months: usize, earned: impl Fn(usize) -> f64) -> Vec<f64> {
        let mut p = Payouts::new(1);
        (0..months)
            .map(|t| {
                let (learning, step) = (p.learning(), p.step());
                let paid = pay(&mut p.usual[0], learning, earned(t), step);
                p.months += 1;
                paid
            })
            .collect()
    }

    /// Steady earnings are paid out in full, and a year closes P274 of a rise of them.
    #[test]
    fn payouts_follow_earnings_slowly() {
        assert!(run(48, |_| 100.0).iter().all(|x| (x - 100.0).abs() < 1e-9));
        let paid = run(300, |t| if t < 24 { 100.0 } else { 150.0 });
        let year = (paid[35] - 100.0) / 50.0;
        assert!((year - SPEED).abs() < 1e-9, "{year}");
        assert!(paid[299] > 149.0, "{}", paid[299]);
    }

    /// An enterprise pays no more than it earns, and nothing in a month of losses.
    #[test]
    fn payouts_stop_at_the_money_there_is() {
        let paid = run(40, |t| {
            [100.0, 40.0, -10.0][usize::from(t >= 20) + usize::from(t >= 30)]
        });
        assert!(paid[20..30].iter().all(|&x| x == 40.0), "{paid:?}");
        assert!(paid[30..].iter().all(|&x| x == 0.0), "{paid:?}");
    }
}
