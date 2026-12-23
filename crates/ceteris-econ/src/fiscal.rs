//! Fiscal state of one country (P5 Branch C1, spec/09 9.6, ADR 0042, `specs/money/SPEC.md`).
//! Revenue `R_i = tau_i Base_i (1 - informality_i) kappa_i compliance`, capacity kappa built by
//! spending and eroded slowly (Besley and Persson 2009), deficit financed by borrowing. The kernel
//! runs in the tick as system 232 through [`Government`], off by default. The debt is minus the
//! government ledger account (ADR 0363), held nowhere else (RFC 0454).

use ceteris_core::invariant::overflow;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the fiscal section of a snapshot, which follows the monetary one. The second version
/// holds no debt and no balance sheet (RFC 0454); the first is refused.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F11;

/// Personal income, payroll and social contributions, VAT and sales, corporate, tariffs, excises,
/// resource royalties and state-enterprise profits, seigniorage.
pub const N_REVENUE: usize = 8;
pub const PERSONAL_INCOME: usize = 0;
pub const PAYROLL: usize = 1;
pub const VAT: usize = 2;
pub const CORPORATE: usize = 3;
/// Pensions, health, education, social transfers, defence, infrastructure, energy subsidies.
pub const N_SPENDING: usize = 7;
/// The education category of `spending_share`.
pub const EDUCATION: usize = 2;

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
}

/// Minor units nearest `x`, halting (ADR 0214) where `x` is NaN or beyond `i128`, which a
/// cast would turn silently into 0 or the bound.
fn minor(x: f64) -> i128 {
    let r = x.round();
    if r.is_nan() || r < -2f64.powi(127) || r >= 2f64.powi(127) {
        overflow(format!(
            "fiscal amount {x} is not a finite amount of minor units"
        ));
    }
    r as i128
}

impl Fiscal {
    pub fn revenue(&self, i: usize) -> i128 {
        let x = &self.instruments[i];
        let r = x.rate * (x.base as f64) * (1.0 - x.informality) * x.capacity * self.compliance;
        minor(r)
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
}

/// The government of every country (system 232, `specs/money/SPEC.md`): its fiscal state. Its
/// money, and so its debt, is the government ledger account (ADRs 0359 to 0363, RFC 0454); the
/// system posts each [`Budget`] there.
#[derive(Clone, Debug, PartialEq)]
pub struct Government {
    pub fiscal: Vec<Fiscal>,
    /// Spending by category as a share of the tick's revenue; shares summing to 1 balance the
    /// primary budget. Held for the run until budgets are set by the state AI (P6, #546).
    pub spending_share: [f64; N_SPENDING],
    /// Capacity spending per instrument as a share of GDP, held for the run.
    pub capacity_spend: [f64; N_REVENUE],
    /// Interest per tick on the debt (#546).
    pub interest_rate: f64,
    /// Per country, the one-off transfers due at this tick's E3 (`one_off.<country>`, RFC 0481),
    /// minor units. E3 pays them before the tick's spending, so they are zero between ticks and
    /// outside the snapshot.
    pub one_off: Vec<i64>,
    /// The standing government purchases `final_demand.<country>.<good>` (ADR 0910), minor
    /// units a month in the country's unit, `[country * n_goods + good]`, standing until set
    /// again; empty while none was set. Written to the snapshot only when one is nonzero.
    pub final_demand: Vec<i64>,
}

/// Tag of the standing purchases in the fiscal section, written only when one is nonzero.
const FINAL_DEMAND_TAG: u32 = 0x3A6E_6F12;

/// One tick of one country's government account, minor units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub revenue: [i128; N_REVENUE],
    pub spending: i128,
    /// The part of `spending` on education, which system 223's response reads (#1647).
    pub education: i128,
    pub interest: i128,
}

impl Government {
    /// Every country starts from `fiscal`.
    pub fn uniform(
        n_countries: usize,
        fiscal: Fiscal,
        spending_share: [f64; N_SPENDING],
        capacity_spend: [f64; N_REVENUE],
        interest_rate: f64,
    ) -> Self {
        Self {
            fiscal: vec![fiscal; n_countries],
            spending_share,
            capacity_spend,
            interest_rate,
            one_off: vec![0; n_countries],
            final_demand: Vec::new(),
        }
    }

    /// Whether any standing purchase is nonzero (ADR 0910).
    pub fn buys(&self) -> bool {
        self.final_demand.iter().any(|&x| x != 0)
    }

    /// Corporate tax of country `c` on the profit pool `base` (ADR 0362), which becomes the
    /// instrument's base for the tick.
    pub fn corporate_tax(&mut self, c: usize, base: i128) -> i128 {
        self.fiscal[c].instruments[CORPORATE].base = base;
        self.fiscal[c].revenue(CORPORATE)
    }

    /// One tick: set the bases the tick measured (`None` leaves an instrument's base as it is),
    /// collect, spend, pay interest on `debt` (each country's, minus its government account),
    /// then update capacity. Returns each country's budget for the ledger, whose deficit the
    /// account then carries.
    pub fn step(&mut self, bases: &[[Option<i128>; N_REVENUE]], debt: &[i128]) -> Vec<Budget> {
        assert_eq!(debt.len(), self.fiscal.len());
        let mut budgets = Vec::with_capacity(self.fiscal.len());
        for ((f, base), &debt) in self.fiscal.iter_mut().zip(bases).zip(debt) {
            for (x, b) in f.instruments.iter_mut().zip(base) {
                if let Some(b) = *b {
                    x.base = b;
                }
            }
            let revenue: [i128; N_REVENUE] = std::array::from_fn(|i| f.revenue(i));
            let total = revenue.iter().sum::<i128>() as f64;
            let spending = self.spending_share.map(|s| minor(s * total));
            let interest = minor((debt as f64) * self.interest_rate);
            f.update_capacity(&self.capacity_spend);
            budgets.push(Budget {
                revenue,
                spending: spending.iter().sum(),
                education: spending[EDUCATION],
                interest,
            });
        }
        budgets
    }

    pub fn encode(&self, e: &mut Encoder) {
        assert!(
            self.one_off.iter().all(|&x| x == 0),
            "one-off transfers due outside a tick"
        );
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.spending_share);
        e.f64s(&self.capacity_spend);
        e.f64(self.interest_rate);
        e.count(self.fiscal.len());
        for f in &self.fiscal {
            for x in &f.instruments {
                e.f64s(&[x.rate, x.informality, x.capacity]);
                e.i128(x.base);
            }
            e.f64s(&[f.compliance, f.depreciation, f.build_rate]);
        }
        if self.buys() {
            e.u32(FINAL_DEMAND_TAG);
            e.i64s(&self.final_demand);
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
        let mut fiscal = Vec::with_capacity(n);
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
            });
        }
        let final_demand = if d.peek_count() == Ok(FINAL_DEMAND_TAG as usize) {
            d.u32()?;
            let v = d.i64s()?;
            if v.is_empty() || v.len() % fiscal.len().max(1) != 0 {
                return Err(DecodeError("fiscal final demand length".into()));
            }
            v
        } else {
            Vec::new()
        };
        Ok(Self {
            one_off: vec![0; fiscal.len()],
            final_demand,
            fiscal,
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
    #[test]
    fn a_fiscal_amount_that_is_nan_or_beyond_i128_halts() {
        assert_eq!(super::minor(2.5), 3);
        assert_eq!(super::minor(-2f64.powi(127)), i128::MIN);
        for x in [f64::NAN, f64::INFINITY, 1e40] {
            let got = std::panic::catch_unwind(|| super::minor(x)).expect_err("halts");
            assert!(got.is::<ceteris_core::invariant::Overflow>(), "{x}");
        }
    }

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

    /// Interest is charged on the debt the ledger holds, which the step is given, and each
    /// budget's deficit is its spending and interest less its revenue.
    #[test]
    fn step_charges_interest_on_the_debt_it_is_given() {
        let mut g = Government::uniform(
            2,
            fiscal(),
            [0.3, 0.2, 0.2, 0.2, 0.1, 0.1, 0.0],
            [0.0; N_REVENUE],
            0.01,
        );
        let f = g.fiscal[0];
        let budgets = g.step(&[[None; N_REVENUE]; 2], &[0, 7_000_000]);
        assert_eq!(budgets[0].interest, 0);
        assert_eq!(budgets[1].interest, 70_000);
        let revenue: i128 = budgets[1].revenue.iter().sum();
        assert_eq!(revenue, f.total_revenue());
        let spending =
            [0.3, 0.2, 0.2, 0.2, 0.1, 0.1, 0.0].map(|s| (s * revenue as f64).round() as i128);
        assert_eq!(budgets[1].spending, spending.iter().sum::<i128>());
        assert_eq!(budgets[1].education, spending[EDUCATION]);
        assert_eq!(
            budgets[1].spending + budgets[1].interest - revenue,
            f.deficit(&spending, budgets[1].interest)
        );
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
