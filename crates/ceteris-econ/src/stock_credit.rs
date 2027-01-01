//! What a province's merchants owe for unsold goods (RFC 0724). By default their owners pay at E4 for everything that the merchants
//! bought and didn't sell. With `section.stock_credit` on they pay only for what the goods have lost: what merchants paid for a
//! rise of their stock beyond the usual one stays a debt of theirs, as long as the goods are there and worth it.

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the section of a snapshot, which follows slow layoffs'.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F67;

/// What the merchants of each province owe (`EconWorld::stock_credit`), in their country's money.
#[derive(Clone, Debug, PartialEq)]
pub struct StockCredit {
    /// Per province, what the stock beyond the usual one was worth at last month's prices; infinite before the first month, which
    /// then lends nothing.
    pub worth: Vec<f64>,
    /// Per province, the merchants' debt after last month's payouts.
    pub owed: Vec<f64>,
}

impl StockCredit {
    /// The merchants of `n` provinces, who owe nothing.
    pub fn new(n: usize) -> Self {
        Self {
            worth: vec![f64::INFINITY; n],
            owed: vec![0.0; n],
        }
    }

    /// Scales province `i`'s amounts by `r`, for a new unit of money.
    pub fn restate(&mut self, i: usize, r: f64) {
        self.worth[i] *= r;
        self.owed[i] *= r;
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.worth);
        e.f64s(&self.owed);
    }

    /// Reads the section `encode` writes, for `n` provinces.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("stock credit tag".into()));
        }
        let (worth, owed) = (d.f64s()?, d.f64s()?);
        if worth.len() != n || owed.len() != n {
            return Err(DecodeError("stock credit length".into()));
        }
        Ok(Self { worth, owed })
    }
}

/// What merchants who are short of `short` before this month's payouts go on owing. Their debt rises at most by what the stock beyond
/// the usual one, now worth `now`, has gained in worth since last month (`worth`), and falls with it: goods that spoil, sell or get
/// cheaper are no longer there to owe for. Updates `worth` and the debt `owed`.
pub(crate) fn carry(worth: &mut f64, owed: &mut f64, now: f64, short: f64) -> f64 {
    *owed = short.min(*owed + now - *worth).clamp(0.0, now);
    *worth = now;
    *owed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The debt of merchants month by month, whose stock beyond the usual one is worth `now` and who take in `flow`, and what the
    /// owners get.
    fn run(months: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let (mut worth, mut owed) = (0.0, 0.0);
        (months.iter())
            .map(|&(now, flow)| {
                let cash = flow - owed;
                let debt = carry(&mut worth, &mut owed, now, -cash);
                (debt, cash + debt)
            })
            .collect()
    }

    #[test]
    fn goods_in_the_warehouse_are_no_loss_until_they_spoil_or_sell_for_less() {
        // 100 bought for the stock; a tenth spoils; half sells at its price; the rest at 30 in place of 45
        let got = run(&[(100.0, -100.0), (90.0, 0.0), (45.0, 45.0), (0.0, 30.0)]);
        assert_eq!(
            got,
            [(100.0, 0.0), (90.0, -10.0), (45.0, 0.0), (0.0, -15.0)]
        );
    }

    #[test]
    fn a_loss_that_leaves_no_goods_is_paid_at_once() {
        assert_eq!(
            run(&[(50.0, 0.0), (50.0, -20.0)]),
            [(0.0, 0.0), (0.0, -20.0)]
        );
    }

    #[test]
    fn the_owners_get_what_dearer_goods_bring_when_they_sell() {
        let got = run(&[(100.0, -100.0), (150.0, 0.0), (0.0, 150.0)]);
        assert_eq!(got, [(100.0, 0.0), (100.0, 0.0), (0.0, 50.0)]);
    }
}
