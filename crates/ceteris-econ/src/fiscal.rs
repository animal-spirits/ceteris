//! Fiscal state of one country (P5 Branch C1, spec/09 9.6, ADR 0042, `specs/money/SPEC.md`).
//! Revenue `R_i = tau_i Base_i (1 - informality_i) kappa_i compliance`, capacity kappa built by
//! spending and eroded slowly (Besley and Persson 2009), deficit financed by borrowing. The kernel
//! runs in the tick as system 232 through [`Government`], off by default.

use crate::sfc::{
    BANKS, BONDS, BalanceSheets, DEPOSITS, GOVERNMENT, HOUSEHOLDS, INTEREST, N_INSTRUMENT,
    N_SECTOR, TAXES, TRANSFERS, Transactions, closes,
};
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the fiscal section of a snapshot, which follows the monetary one.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F01;

/// Personal income, payroll and social contributions, VAT and sales, corporate, tariffs, excises,
/// resource royalties and state-enterprise profits, seigniorage.
pub const N_REVENUE: usize = 8;
pub const PERSONAL_INCOME: usize = 0;
pub const PAYROLL: usize = 1;
pub const VAT: usize = 2;
pub const CORPORATE: usize = 3;
/// Pensions, health, education, social transfers, defence, infrastructure, energy subsidies.
pub const N_SPENDING: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instrument {
    pub rate: f64,
    pub base: i128,
    pub informality: f64,
    pub capacity: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fiscal {
    pub instruments: [Instrument; N_REVENUE],
    pub compliance: f64,
    /// Capacity depreciation per tick.
    pub depreciation: f64,
    /// Capacity gain per unit of capacity spending as a share of GDP.
    pub build_rate: f64,
    pub debt: i128,
}

impl Fiscal {
    pub fn revenue(&self, i: usize) -> i128 {
        let x = &self.instruments[i];
        let r = x.rate * (x.base as f64) * (1.0 - x.informality) * x.capacity * self.compliance;
        r.round() as i128
    }

    pub fn total_revenue(&self) -> i128 {
        (0..N_REVENUE).map(|i| self.revenue(i)).sum()
    }

    /// Capacity of each instrument rises with spending on it and decays: `k' = k(1 - d) + g s (1 - k)`.
    pub fn update_capacity(&mut self, capacity_spend_share: &[f64; N_REVENUE]) {
        for (x, s) in self.instruments.iter_mut().zip(capacity_spend_share) {
            x.capacity = (x.capacity * (1.0 - self.depreciation)
                + self.build_rate * s * (1.0 - x.capacity))
                .clamp(0.0, 1.0);
        }
    }

    /// Deficit `= spending + interest - revenue`, financed by borrowing.
    pub fn deficit(&self, spending: &[i128; N_SPENDING], interest: i128) -> i128 {
        spending.iter().sum::<i128>() + interest - self.total_revenue()
    }

    /// Close one tick in the government account and post it to the SFC matrices: taxes paid by
    /// households, spending and interest paid to households, the deficit sold as bonds to banks.
    /// Returns the debt-financing acquisitions and the flows.
    pub fn close_tick(
        &mut self,
        spending: &[i128; N_SPENDING],
        interest: i128,
    ) -> (Transactions, [[i128; N_SECTOR]; N_INSTRUMENT]) {
        let revenue = self.total_revenue();
        let spend: i128 = spending.iter().sum();
        let deficit = spend + interest - revenue;
        let mut tx = Transactions::default();
        tx.post(TAXES, HOUSEHOLDS, GOVERNMENT, revenue);
        tx.post(TRANSFERS, GOVERNMENT, HOUSEHOLDS, spend);
        tx.post(INTEREST, GOVERNMENT, HOUSEHOLDS, interest);
        let mut acq = [[0i128; N_SECTOR]; N_INSTRUMENT];
        acq[BONDS][GOVERNMENT] -= deficit;
        acq[BONDS][BANKS] += deficit;
        acq[DEPOSITS][HOUSEHOLDS] += deficit;
        acq[DEPOSITS][BANKS] -= deficit;
        self.debt += deficit;
        (tx, acq)
    }

    /// A receipt (negative: an outlay) booked outside the instruments, such as state-enterprise
    /// profit or an energy excise: it pays down the debt as a negative deficit.
    pub fn close_receipt(
        &mut self,
        amount: i128,
    ) -> (Transactions, [[i128; N_SECTOR]; N_INSTRUMENT]) {
        let mut tx = Transactions::default();
        let (from, to, amount) = if amount >= 0 {
            (HOUSEHOLDS, GOVERNMENT, amount)
        } else {
            (GOVERNMENT, HOUSEHOLDS, -amount)
        };
        tx.post(TAXES, from, to, amount);
        let mut acq = [[0i128; N_SECTOR]; N_INSTRUMENT];
        let deficit = if from == HOUSEHOLDS { -amount } else { amount };
        acq[BONDS][GOVERNMENT] -= deficit;
        acq[BONDS][BANKS] += deficit;
        acq[DEPOSITS][HOUSEHOLDS] += deficit;
        acq[DEPOSITS][BANKS] -= deficit;
        self.debt += deficit;
        (tx, acq)
    }
}

/// The government of every country (system 232, `specs/money/SPEC.md`): its fiscal state and
/// its column of the sector balance sheet, which holds the debt as bonds. Its money is the
/// government ledger account (ADRs 0359 to 0363); the system posts each [`Budget`] there.
#[derive(Clone, Debug, PartialEq)]
pub struct Government {
    pub fiscal: Vec<Fiscal>,
    pub sheets: Vec<BalanceSheets>,
    /// Spending by category as a share of the tick's revenue; shares summing to 1 balance the
    /// primary budget. Held for the run until budgets are set by the state AI (P6, #546).
    pub spending_share: [f64; N_SPENDING],
    /// Capacity spending per instrument as a share of GDP, held for the run.
    pub capacity_spend: [f64; N_REVENUE],
    /// Interest per tick on the debt (#546).
    pub interest_rate: f64,
}

/// One tick of one country's government account, minor units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub revenue: [i128; N_REVENUE],
    pub spending: i128,
    pub interest: i128,
}

impl Government {
    /// Every country starts from `fiscal` with no debt and an empty balance sheet.
    pub fn uniform(
        n_countries: usize,
        fiscal: Fiscal,
        spending_share: [f64; N_SPENDING],
        capacity_spend: [f64; N_REVENUE],
        interest_rate: f64,
    ) -> Self {
        Self {
            fiscal: vec![fiscal; n_countries],
            sheets: vec![BalanceSheets::default(); n_countries],
            spending_share,
            capacity_spend,
            interest_rate,
        }
    }

    /// Books a receipt (negative: an outlay) that the ledger already holds in country `c`'s
    /// government account, so the account stays equal to minus the debt (#630).
    pub fn receive(&mut self, c: usize, amount: i128) {
        let before = self.sheets[c];
        let (tx, acq) = self.fiscal[c].close_receipt(amount);
        self.sheets[c].apply(&acq, &[[0; N_SECTOR]; N_INSTRUMENT]);
        let zero = [[0; N_SECTOR]; N_INSTRUMENT];
        assert!(
            closes(&before, &self.sheets[c], &tx, &acq, &zero),
            "country {c}: a receipt of {amount} leaves the SFC matrices open"
        );
    }

    /// Corporate tax of country `c` on the profit pool `base` (ADR 0362), which becomes the
    /// instrument's base for the tick.
    pub fn corporate_tax(&mut self, c: usize, base: i128) -> i128 {
        self.fiscal[c].instruments[CORPORATE].base = base;
        self.fiscal[c].revenue(CORPORATE)
    }

    /// One tick: set the bases the tick measured (`None` leaves an instrument's base as it is),
    /// collect, spend, pay interest, finance the deficit and post it all to the balance sheet,
    /// then update capacity. Returns each country's budget for the ledger.
    pub fn step(&mut self, bases: &[[Option<i128>; N_REVENUE]]) -> Vec<Budget> {
        let mut budgets = Vec::with_capacity(self.fiscal.len());
        for ((f, sheet), base) in self.fiscal.iter_mut().zip(&mut self.sheets).zip(bases) {
            for (x, b) in f.instruments.iter_mut().zip(base) {
                if let Some(b) = *b {
                    x.base = b;
                }
            }
            let revenue: [i128; N_REVENUE] = std::array::from_fn(|i| f.revenue(i));
            let total = revenue.iter().sum::<i128>() as f64;
            let spending = self.spending_share.map(|s| (s * total).round() as i128);
            let interest = ((f.debt as f64) * self.interest_rate).round() as i128;
            let before = *sheet;
            let (tx, acq) = f.close_tick(&spending, interest);
            sheet.apply(&acq, &[[0; N_SECTOR]; N_INSTRUMENT]);
            let zero = [[0; N_SECTOR]; N_INSTRUMENT];
            assert!(
                closes(&before, sheet, &tx, &acq, &zero),
                "the tick's budget leaves the SFC matrices open"
            );
            f.update_capacity(&self.capacity_spend);
            budgets.push(Budget {
                revenue,
                spending: spending.iter().sum(),
                interest,
            });
        }
        budgets
    }

    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.spending_share);
        e.f64s(&self.capacity_spend);
        e.f64(self.interest_rate);
        e.count(self.fiscal.len());
        for (f, sheet) in self.fiscal.iter().zip(&self.sheets) {
            for x in &f.instruments {
                e.f64s(&[x.rate, x.informality, x.capacity]);
                e.i128(x.base);
            }
            e.f64s(&[f.compliance, f.depreciation, f.build_rate]);
            e.i128(f.debt);
            for &v in sheet.positions.as_flattened() {
                e.i128(v);
            }
        }
    }

    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("fiscal section tag".into()));
        }
        fn array<const N: usize>(v: Vec<f64>, what: &str) -> Result<[f64; N], DecodeError> {
            v.try_into()
                .map_err(|_| DecodeError(format!("fiscal {what} length")))
        }
        let spending_share = array(d.f64s()?, "spending share")?;
        let capacity_spend = array(d.f64s()?, "capacity spend")?;
        let interest_rate = d.f64()?;
        let n = d.count()?;
        let (mut fiscal, mut sheets) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for _ in 0..n {
            let mut instruments = [Instrument {
                rate: 0.0,
                base: 0,
                informality: 0.0,
                capacity: 0.0,
            }; N_REVENUE];
            for x in &mut instruments {
                let v: [f64; 3] = array(d.f64s()?, "instrument")?;
                *x = Instrument {
                    rate: v[0],
                    base: d.i128()?,
                    informality: v[1],
                    capacity: v[2],
                };
            }
            let [compliance, depreciation, build_rate]: [f64; 3] = array(d.f64s()?, "state")?;
            fiscal.push(Fiscal {
                instruments,
                compliance,
                depreciation,
                build_rate,
                debt: d.i128()?,
            });
            let mut sheet = BalanceSheets::default();
            for v in sheet.positions.as_flattened_mut() {
                *v = d.i128()?;
            }
            sheets.push(sheet);
        }
        Ok(Self {
            fiscal,
            sheets,
            spending_share,
            capacity_spend,
            interest_rate,
        })
    }
}

/// Public capital of one type (core infrastructure or other), ADR 0042. Productivity factor
/// `A / A_cal = (K_g / K_g0)^P173`; investment is scaled by an efficiency factor (P174).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PublicCapital {
    pub stock: f64,
    pub stock0: f64,
    /// P173; zero leaves productivity at its calibrated level.
    pub elasticity: f64,
    pub depreciation: f64,
}

impl PublicCapital {
    pub fn productivity_factor(&self) -> f64 {
        if self.elasticity == 0.0 {
            return 1.0;
        }
        libm::pow(self.stock / self.stock0, self.elasticity)
    }

    /// `K' = K (1 - d) + efficiency * investment`, with efficiency from P174 in `[0, 1]`.
    pub fn invest(&mut self, investment: f64, efficiency: f64) {
        self.stock = self.stock * (1.0 - self.depreciation) + efficiency * investment;
    }
}

/// Debt service minus growth: `(r - g)` reported per state.
pub fn r_minus_g(interest_rate: f64, growth: f64) -> f64 {
    interest_rate - growth
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fiscal() -> Fiscal {
        let x = |rate, base: i128, informality, capacity| Instrument {
            rate,
            base,
            informality,
            capacity,
        };
        let mut instruments = [x(0.0, 0, 0.0, 0.0); N_REVENUE];
        instruments[0] = x(0.20, 1_000_000_000_000, 0.3, 0.6);
        instruments[2] = x(0.15, 2_000_000_000_000, 0.2, 0.8);
        instruments[4] = x(0.05, 500_000_000_000, 0.0, 1.0);
        Fiscal {
            instruments,
            compliance: 0.9,
            depreciation: 0.001,
            build_rate: 0.5,
            debt: 0,
        }
    }

    #[test]
    fn informality_shrinks_the_base() {
        let mut f = fiscal();
        let r0 = f.revenue(0);
        f.instruments[0].informality = 0.5;
        assert!(f.revenue(0) < r0);
        f.instruments[0].informality = 1.0;
        assert_eq!(f.revenue(0), 0);
    }

    #[test]
    fn capacity_builds_with_spending_and_decays_without() {
        let mut f = fiscal();
        let k = f.instruments[0].capacity;
        let mut s = [0.0; N_REVENUE];
        f.update_capacity(&s);
        assert!(f.instruments[0].capacity < k);
        s[0] = 0.02;
        for _ in 0..200 {
            f.update_capacity(&s);
        }
        assert!(f.instruments[0].capacity > k && f.instruments[0].capacity <= 1.0);
    }

    #[test]
    fn revenue_and_spending_close_in_the_government_account() {
        let mut f = fiscal();
        let mut sheets = BalanceSheets::default();
        for t in 0..50i128 {
            let spending = [3, 1, 2, 4, 2, 1, 0].map(|v| v * 40_000_000_000 + t * 1_000);
            let interest = 10_000_000_000 + f.debt / 100;
            let expect = f.deficit(&spending, interest);
            let before = sheets;
            let debt = f.debt;
            let (tx, acq) = f.close_tick(&spending, interest);
            assert_eq!(f.debt - debt, expect);
            let mut after = before;
            after.apply(&acq, &[[0; N_SECTOR]; N_INSTRUMENT]);
            assert!(closes(
                &before,
                &after,
                &tx,
                &acq,
                &[[0; N_SECTOR]; N_INSTRUMENT]
            ));
            assert_eq!(after.positions[BONDS][GOVERNMENT], -f.debt);
            sheets = after;
        }
    }

    proptest::proptest! {
        /// #911: any spending, interest and receipts close both SFC matrices each tick, and the
        /// bonds the government issued stay minus its debt.
        #[test]
        fn any_budget_closes_the_sfc_matrices(
            ticks in proptest::collection::vec(
                (
                    proptest::array::uniform7(0i128..1_000_000_000_000_000),
                    0i128..1_000_000_000_000,
                    -1_000_000_000_000i128..1_000_000_000_000,
                ),
                1..24,
            ),
        ) {
            let mut f = fiscal();
            let mut sheets = BalanceSheets::default();
            let zero = [[0; N_SECTOR]; N_INSTRUMENT];
            for (spending, interest, receipt) in ticks {
                for (tx, acq) in [f.close_tick(&spending, interest), f.close_receipt(receipt)] {
                    let before = sheets;
                    sheets.apply(&acq, &zero);
                    proptest::prop_assert!(closes(&before, &sheets, &tx, &acq, &zero));
                }
                proptest::prop_assert_eq!(sheets.positions[BONDS][GOVERNMENT], -f.debt);
            }
        }
    }

    /// The check fails on a planted violation: a deficit financed by bonds the banks never
    /// bought leaves the bond row open.
    #[test]
    fn closes_names_an_unfinanced_deficit() {
        let mut f = fiscal();
        let (tx, mut acq) = f.close_tick(&[1_000; N_SPENDING], 0);
        let zero = [[0; N_SECTOR]; N_INSTRUMENT];
        let before = BalanceSheets::default();
        acq[BONDS][BANKS] = 0;
        let mut after = before;
        after.apply(&acq, &zero);
        assert!(!closes(&before, &after, &tx, &acq, &zero));
    }

    #[test]
    fn public_capital_elasticity_zero_equals_status_quo() {
        let mut k = PublicCapital {
            stock: 100.0,
            stock0: 100.0,
            elasticity: 0.0,
            depreciation: 0.01,
        };
        for _ in 0..50 {
            k.invest(5.0, 0.7);
        }
        assert_eq!(k.productivity_factor(), 1.0);
    }

    #[test]
    fn public_capital_raises_productivity_and_efficiency_scales_investment() {
        let k0 = PublicCapital {
            stock: 100.0,
            stock0: 100.0,
            elasticity: 0.08,
            depreciation: 0.0,
        };
        assert_eq!(k0.productivity_factor(), 1.0);
        let (mut lo, mut hi) = (k0, k0);
        lo.invest(10.0, 0.5);
        hi.invest(10.0, 1.0);
        assert!(lo.productivity_factor() > 1.0);
        assert!(hi.productivity_factor() > lo.productivity_factor());
        assert!((lo.stock - 105.0).abs() < 1e-12);
        let doubled = PublicCapital { stock: 200.0, ..k0 };
        assert!((doubled.productivity_factor() - libm::pow(2.0, 0.08)).abs() < 1e-12);
    }
}
