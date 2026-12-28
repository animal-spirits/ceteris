//! Fiscal state of one country (P5 Branch C1, spec/09 9.6, ADR 0042, `specs/money/SPEC.md`).
//! Revenue `R_i = tau_i Base_i (1 - informality_i) kappa_i compliance`, capacity kappa built by
//! spending and eroded slowly (Besley and Persson 2009), deficit financed by borrowing. The kernel
//! runs in the tick as system 232 through [`Government`], off by default. The debt is minus the
//! government ledger account (ADR 0363), held nowhere else (RFC 0454).

use crate::settlement::HIGH_INCOME;
use ceteris_core::entity::Kind;
use ceteris_core::invariant::overflow;
use ceteris_core::ledger::AccountId;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the fiscal section of a snapshot, which follows the monetary one. The third version
/// holds each country's spending shares and interest rate, the extractive goods (RFC 0545, ADR
/// 0970), the reference rates, the monthly transfers (RFC 0575), public capital (RFC
/// 0577), the rates that interest on the debt started from (RFC 0609), the budget rules (RFCs 0617, 0654 and 0655) and the accounts of the debt's holders (RFC 0622); earlier ones are refused.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F4B;

/// Personal income, payroll and social contributions, VAT and sales, corporate, taxes on
/// international trade, excises other than system 233's wedges, resource royalties, seigniorage.
/// Each has its own payer (ADR 0870).
pub const N_REVENUE: usize = 8;
pub const PERSONAL_INCOME: usize = 0;
pub const PAYROLL: usize = 1;
pub const VAT: usize = 2;
pub const CORPORATE: usize = 3;
/// The TARIFF and EXPORT_TAX receipts of the tick, measured by the run: it has no rate.
pub const TARIFFS: usize = 4;
pub const EXCISES: usize = 5;
pub const ROYALTIES: usize = 6;
/// Zero until the central bank has income.
pub const SEIGNIORAGE: usize = 7;
/// Pensions, health, education, social transfers, defence, infrastructure, energy subsidies,
/// general services (ADR 0887).
pub const N_SPENDING: usize = 8;
/// The infrastructure category of `spending_share`, which public capital follows (ADR 0977).
pub const INFRASTRUCTURE: usize = 5;
/// The education category of `spending_share`.
pub const EDUCATION: usize = 2;
/// Zero: the negative wedges of system 233 pay them.
pub const ENERGY_SUBSIDIES: usize = 6;
/// The categories whose spending buys goods, by what they buy ([`PiglWeights::bundles`]):
/// government consumption from health, education, defence and general services, investment from
/// infrastructure (RFCs 0587 D2, 0588). Pensions and social transfers are paid to pops.
///
/// [`PiglWeights::bundles`]: crate::demand::PiglWeights::bundles
pub const BUYING: [&[usize]; 2] = [&[1, EDUCATION, 4, 7], &[INFRASTRUCTURE]];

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
    /// What instrument `i` takes of `base` minor units.
    pub fn levy(&self, i: usize, base: i128) -> i128 {
        self.levy_at(self.instruments[i].rate, i, base)
    }

    fn levy_at(&self, rate: f64, i: usize, base: i128) -> i128 {
        let x = &self.instruments[i];
        let r = rate * (base as f64) * (1.0 - x.informality) * x.capacity * self.compliance;
        minor(r)
    }

    /// What instrument `i` takes of its own base.
    pub fn revenue(&self, i: usize) -> i128 {
        self.levy(i, self.instruments[i].base)
    }

    /// Capacity of each instrument rises with spending on it and decays: `k' = k(1 - d) + g s (1 - k)`.
    pub fn update_capacity(&mut self, capacity_spend_share: &[f64; N_REVENUE]) {
        for (x, s) in self.instruments.iter_mut().zip(capacity_spend_share) {
            x.capacity = (x.capacity * (1.0 - self.depreciation)
                + self.build_rate * s * (1.0 - x.capacity))
                .clamp(0.0, 1.0);
        }
    }
}

/// The government of every country (system 232, `specs/money/SPEC.md`): its fiscal state. Its
/// money, and so its debt, is the government ledger account (ADRs 0359 to 0363, RFC 0454); the
/// system posts each [`Budget`] there.
#[derive(Clone, Debug, PartialEq)]
pub struct Government {
    pub fiscal: Vec<Fiscal>,
    /// Per country, the rates the run started with: spending reads the revenue at them, so a
    /// `tax_rate` edit moves the deficit and not spending (ADR 0972).
    pub reference_rate: Vec<[f64; N_REVENUE]>,
    /// Per country, spending by category as a share of the tick's revenue at the reference rates;
    /// shares summing to 1 balance the primary budget at them. Held for the run until budgets are set by the state AI (P6,
    /// #546).
    pub spending_share: Vec<[f64; N_SPENDING]>,
    /// Per country, public capital over its reference path (ADR 0977).
    pub public_capital: Vec<PublicCapital>,
    /// Per country, the account that holds the debt the run opened with and never spends (ADRs 0869, ADR 1095), opened by
    /// [`EconWorld::with_fiscal`]; empty before.
    ///
    /// [`EconWorld::with_fiscal`]: crate::world::EconWorld::with_fiscal
    pub debt_holders: Vec<AccountId>,
    /// P173; zero leaves productivity as it is.
    pub public_elasticity: f64,
    /// Per country, how its spending answers the output gap and the debt (RFC 0617); empty where spending keeps its share of revenue.
    pub rule: Vec<BudgetRule>,
    /// Capacity spending per instrument as a share of GDP, held for the run.
    pub capacity_spend: [f64; N_REVENUE],
    /// Per country, interest per tick on the debt (ADR 0889). With monetary policy on it follows the policy rate
    /// ([`Government::renew_debt`]).
    pub interest_rate: Vec<f64>,
    /// Per country, the growth of prices and output per tick that a run at rest leaves out, last year's inflation and trend
    /// growth. Savers put that much of their interest back to keep the debt at its size in the economy, so a government pays
    /// them the rest (ADR 1096). Empty is none.
    pub trend: Vec<f64>,
    /// Per country, `interest_rate` and the annual policy rate in the first month with monetary policy on; empty before.
    pub opening_rates: Vec<[f64; 2]>,
    /// The goods whose producers pay royalties, in ascending order (ADR 0970).
    pub extractive: Vec<usize>,
    /// Per country, what E4 has collected this tick for system 232's budget: corporate tax,
    /// taxes on trade and royalties. Zero between ticks and outside the snapshot.
    pub collected: Vec<[i128; N_REVENUE]>,
    /// Per country, the one-off transfers due at this tick's E3 (`one_off.<country>`, RFC 0481),
    /// minor units. E3 pays them before the tick's spending, so they are zero between ticks and
    /// outside the snapshot.
    pub one_off: Vec<i64>,
    /// Per country, the monthly transfer `transfer.<country>` on top of the spending shares (ADR
    /// 0973), minor units, standing until set again.
    pub transfer: Vec<i64>,
    /// The standing government purchases `final_demand.<country>.<good>` (ADR 0910), minor
    /// units a month in the country's unit, `[country * n_goods + good]`, standing until set
    /// again; empty while none was set. Written to the snapshot only when one is nonzero.
    pub final_demand: Vec<i64>,
    /// The government's own purchases (RFC 0587), which `section.fiscal` opens; `None` while pops
    /// buy the government's share of final demand (ADR 0361).
    pub purchases: Option<Purchases>,
    /// Per country, what it owes the IMF (RFC 0659); empty before the first programme.
    pub fund: Vec<crate::fund::Loan>,
}

/// What each government buys itself (RFCs 0587, 0588): for its consumption and for investment, a
/// held part of its spending on the categories of [`BUYING`], set aside at system 232 and spent at the
/// next E3 on the goods of that share of final demand, which its pops no longer pay for.
#[derive(Clone, Debug, PartialEq)]
pub struct Purchases {
    /// Per country, the part of each spending of [`BUYING`] that buys goods; pops are paid the
    /// rest.
    pub share: Vec<[f64; 2]>,
    /// Per country, the parts of the government and investment shares of final demand the
    /// government has taken over from its pops.
    pub taken: Vec<[f64; 2]>,
    /// Per province, what a person's share of its country's purchases weighs: the final demand
    /// at the start over the province's population.
    pub per_head: Vec<f64>,
    /// Per country, what its account holds for each at the next E3, minor units: the month's
    /// part of spending and what the last E3 left unspent.
    pub reserve: Vec<[i128; 2]>,
}

/// Tag of [`Purchases`] in the fiscal section.
const PURCHASES_TAG: u32 = 0x3A6E_6F15;

/// Tag of the IMF's loans in the fiscal section, written only after a first programme.
const FUND_TAG: u32 = 0x3A6E_6F16;

/// Tag of the standing purchases in the fiscal section, written only when one is nonzero.
const FINAL_DEMAND_TAG: u32 = 0x3A6E_6F12;

/// One tick of one country's government account, minor units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    pub revenue: [i128; N_REVENUE],
    /// Every category and the monthly transfer.
    pub spending: i128,
    /// The part of `spending` on education, which system 223's response reads (#1647).
    pub education: i128,
    /// The part of `spending` set aside for the government's purchases at the next E3 (RFC 0587).
    pub purchases: i128,
    pub interest: i128,
    /// The part of the debt that a default takes from its holders (RFC 0654).
    pub forgiven: i128,
    /// What the IMF lends less what it is paid (RFC 0659).
    pub fund: i128,
}

impl Budget {
    /// What pops are paid of `spending`.
    pub fn transfers(&self) -> i128 {
        self.spending - self.purchases
    }
}

impl Government {
    /// Every country starts from `fiscal`, `spending_share` and `interest_rate`; no good is
    /// extractive.
    pub fn uniform(
        n_countries: usize,
        fiscal: Fiscal,
        spending_share: [f64; N_SPENDING],
        capacity_spend: [f64; N_REVENUE],
        interest_rate: f64,
    ) -> Self {
        Self {
            fiscal: vec![fiscal; n_countries],
            reference_rate: vec![fiscal.instruments.map(|x| x.rate); n_countries],
            transfer: vec![0; n_countries],
            spending_share: vec![spending_share; n_countries],
            public_capital: vec![PublicCapital::new(spending_share[INFRASTRUCTURE]); n_countries],
            public_elasticity: PUBLIC_CAPITAL_ELASTICITY,
            debt_holders: Vec::new(),
            rule: Vec::new(),
            capacity_spend,
            interest_rate: vec![interest_rate; n_countries],
            opening_rates: Vec::new(),
            trend: Vec::new(),
            extractive: Vec::new(),
            collected: vec![[0; N_REVENUE]; n_countries],
            one_off: vec![0; n_countries],
            final_demand: Vec::new(),
            purchases: None,
            fund: Vec::new(),
        }
    }

    /// Starts every country's public capital on its reference path, at its present shares.
    pub(crate) fn open_public_capital(&mut self) {
        self.public_capital = (self.spending_share.iter())
            .map(|s| PublicCapital::new(s[INFRASTRUCTURE]))
            .collect();
    }

    /// Whether the government buys goods: its own purchases (RFC 0587) or a standing one.
    pub fn buys(&self) -> bool {
        self.purchases.is_some() || self.standing()
    }

    /// Whether any standing purchase is nonzero (ADR 0910).
    pub fn standing(&self) -> bool {
        self.final_demand.iter().any(|&x| x != 0)
    }

    /// The parts of the government and investment shares of final demand that country `c`'s
    /// government buys itself.
    pub fn taken(&self, c: usize) -> [f64; 2] {
        self.purchases.as_ref().map_or([0.0; 2], |p| p.taken[c])
    }

    /// Each country's debt where its account holds `balance`: what it holds for its purchases
    /// repays nothing (RFC 0587 D3).
    pub fn debt(&self, balance: &[i128]) -> Vec<i128> {
        let held = |c: usize| {
            self.purchases
                .as_ref()
                .map_or(0, |p| p.reserve[c].iter().sum())
        };
        (balance.iter().enumerate())
            .map(|(c, b)| held(c) - b)
            .collect()
    }

    /// Corporate tax of country `c` on the profit pool `base` (ADR 0362), which becomes the
    /// instrument's base for the tick.
    pub fn corporate_tax(&mut self, c: usize, base: i128) -> i128 {
        let tax = self.fiscal[c].levy(CORPORATE, base);
        self.collect(c, CORPORATE, base, tax);
        tax
    }

    /// Books `amount` that E4 has moved to country `c`'s account for `instrument`, on `base`.
    pub fn collect(&mut self, c: usize, instrument: usize, base: i128, amount: i128) {
        self.fiscal[c].instruments[instrument].base = base;
        self.collected[c][instrument] = amount;
    }

    /// Takes what each government paid for goods this tick (`paid`) off what it had set aside, so
    /// what short markets left unspent buys goods next month. A standing purchase (ADR 0910)
    /// shares the shortfall in proportion. [`Government::step`] then adds the month's own.
    pub fn keep_unspent(&mut self, paid: &[i128]) {
        let Some(p) = &mut self.purchases else {
            return;
        };
        let ng = self.final_demand.len() / p.reserve.len();
        for (c, (left, &paid)) in p.reserve.iter_mut().zip(paid).enumerate() {
            let standing: i64 = self.final_demand[c * ng..(c + 1) * ng].iter().sum();
            let due = left.iter().sum::<i128>() + i128::from(standing);
            if due > 0 {
                let unspent = (due - paid).max(0) as f64;
                *left = left.map(|x| minor(x as f64 / due as f64 * unspent));
            }
        }
    }

    /// A month of new debt in place of old (RFC 0609): the interest on each country's debt closes [`DEBT_RENEWAL`] a year of its gap to
    /// the rate it started from plus the change of the policy rate since, `policy` annual, and the `premium` of new debt, annual
    /// too, none where it has no entry (RFC 0654), never below 0.
    pub fn renew_debt(&mut self, policy: &[f64], premium: &[f64]) {
        if self.opening_rates.is_empty() {
            self.opening_rates = (self.interest_rate.iter().zip(policy))
                .map(|(&r, &p)| [r, p])
                .collect();
        }
        let renewed = 1.0 - libm::pow(1.0 - DEBT_RENEWAL, 1.0 / 12.0);
        for (((rate, [r0, p0]), p), x) in (self.interest_rate.iter_mut())
            .zip(&self.opening_rates)
            .zip(policy)
            .zip(premium.iter().chain(std::iter::repeat(&0.0)))
        {
            let new = (r0 + (p - p0 + x) / 12.0).max(0.0);
            *rate += renewed * (new - *rate);
        }
    }

    /// One tick: set the bases the tick measured (`None` leaves an instrument's base as it is),
    /// collect, add what E4 collected, spend, of `dividends`, what state-owned enterprises paid in E4 (empty without them), the same share as of the taxes, pay interest on `debt` (each country's at the
    /// start of the tick, ADR 0871) at its rate less `left_out`, the month's part of [`Government::trend`] that the run did not make itself, spending by its [`BudgetRule`] at each country's output gap `gap`, a log, set next month's purchases aside with what this month's left ([`Government::keep_unspent`]), then update capacity. `fund`: what the IMF lends it this month less what it pays back, and what it then owes it; empty without one. Returns each country's budget for the
    /// ledger, whose deficit the account then carries.
    pub fn step(
        &mut self,
        bases: &[[Option<i128>; N_REVENUE]],
        dividends: &[i128],
        debt: &[i128],
        gap: &[f64],
        left_out: &[f64],
        fund: &[[i128; 2]],
    ) -> Vec<Budget> {
        assert_eq!(
            [debt.len(), gap.len(), left_out.len()],
            [self.fiscal.len(); 3]
        );
        let mut budgets = Vec::with_capacity(self.fiscal.len());
        for (c, f) in self.fiscal.iter_mut().enumerate() {
            for (x, b) in f.instruments.iter_mut().zip(&bases[c]) {
                if let Some(b) = *b {
                    x.base = b;
                }
            }
            let collected = std::mem::take(&mut self.collected[c]);
            let revenue: [i128; N_REVENUE] = std::array::from_fn(|i| match i {
                CORPORATE | TARIFFS | ROYALTIES => collected[i],
                _ => f.revenue(i),
            });
            let at_reference = |i: usize| {
                let (x, reference) = (&f.instruments[i], self.reference_rate[c][i]);
                if x.rate == reference {
                    revenue[i]
                } else {
                    f.levy_at(reference, i, x.base)
                }
            };
            let total = (0..N_REVENUE).map(at_reference).sum::<i128>() as f64;
            let [lent, owed] = fund.get(c).copied().unwrap_or_default();
            let paid = dividends.get(c).copied().unwrap_or_default();
            // spending over taxes, with the same share of what state-owned enterprises paid
            let more = if paid > 0 && total > 0.0 {
                1.0 + paid as f64 / total
            } else {
                1.0
            };
            let shares = self.spending_share[c].map(|s| s * more);
            let factor = self.rule.get_mut(c).map_or(1.0, |r| {
                let debt = (debt[c] + owed) as f64;
                r.factor(shares.iter().sum(), total, debt, gap[c])
            });
            let interest = minor((debt[c] as f64) * (self.interest_rate[c] - left_out[c]));
            let mut spending = shares.map(|s| minor(s * total * factor));
            if self.rule.get(c).is_some_and(|r| r.shut_out) {
                let left =
                    revenue.iter().sum::<i128>() + paid - interest - i128::from(self.transfer[c])
                        + lent;
                let planned = spending.iter().sum::<i128>().max(1) as f64;
                let part = (left as f64 / planned).clamp(0.0, 1.0);
                spending = spending.map(|x| minor(x as f64 * part));
            }
            if let Some(r) = self.rule.get_mut(c) {
                // interest at the whole rate: what growth leaves out of the run is part of a deficit too
                let charged = debt[c] as f64 * self.interest_rate[c];
                let spent = spending.iter().sum::<i128>() + i128::from(self.transfer[c]);
                let taken = revenue.iter().sum::<i128>() + paid;
                r.consolidate((spent as f64 + charged - taken as f64) * r.revenue / total);
            }
            f.update_capacity(&self.capacity_spend);
            self.public_capital[c].step(self.spending_share[c][INFRASTRUCTURE]);
            let mut purchases = 0;
            if let Some(p) = &mut self.purchases {
                for (b, categories) in BUYING.iter().enumerate() {
                    let spent: i128 = categories.iter().map(|&k| spending[k]).sum();
                    let aside = minor(p.share[c][b] * spent as f64);
                    p.reserve[c][b] += aside;
                    purchases += aside;
                }
            }
            budgets.push(Budget {
                revenue,
                spending: spending.iter().sum::<i128>() + i128::from(self.transfer[c]),
                education: spending[EDUCATION],
                purchases,
                interest,
                forgiven: 0,
                fund: lent,
            });
        }
        budgets
    }

    pub fn encode(&self, e: &mut Encoder) {
        assert!(
            self.one_off.iter().all(|&x| x == 0),
            "one-off transfers due outside a tick"
        );
        assert!(
            self.collected.iter().flatten().all(|&x| x == 0),
            "revenue of E4 without its budget"
        );
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.capacity_spend);
        e.u32s(
            &self
                .extractive
                .iter()
                .map(|&g| g as u32)
                .collect::<Vec<_>>(),
        );
        e.count(self.fiscal.len());
        e.f64s(self.spending_share.as_flattened());
        e.f64s(&self.interest_rate);
        e.f64s(self.opening_rates.as_flattened());
        e.f64s(&self.trend);
        e.f64s(self.reference_rate.as_flattened());
        e.i64s(&self.transfer);
        e.f64(self.public_elasticity);
        for k in &self.public_capital {
            e.f64(k.stock);
            e.f64(k.reference_share);
        }
        for f in &self.fiscal {
            for x in &f.instruments {
                e.f64s(&[x.rate, x.informality, x.capacity]);
                e.i128(x.base);
            }
            e.f64s(&[f.compliance, f.depreciation, f.build_rate]);
        }
        let rule: Vec<f64> = (self.rule.iter()).flat_map(BudgetRule::state).collect();
        e.f64s(&rule);
        e.u32s(&self.debt_holders.iter().map(|a| a.0).collect::<Vec<_>>());
        if self.standing() {
            e.u32(FINAL_DEMAND_TAG);
            e.i64s(&self.final_demand);
        }
        if let Some(p) = &self.purchases {
            e.u32(PURCHASES_TAG);
            e.f64s(p.share.as_flattened());
            e.f64s(p.taken.as_flattened());
            e.f64s(&p.per_head);
            for &x in p.reserve.as_flattened() {
                e.i128(x);
            }
        }
        if !self.fund.is_empty() {
            e.u32(FUND_TAG);
            crate::fund::encode(&self.fund, e);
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
        let capacity_spend = array(d.f64s()?, "capacity spend")?;
        let extractive = d.u32s()?.iter().map(|&g| g as usize).collect();
        let n = d.count()?;
        let shares = d.f64s()?;
        let (spending_share, rest) = shares.as_chunks::<N_SPENDING>();
        let interest_rate = d.f64s()?;
        let opening = d.f64s()?;
        let (opening_rates, half) = opening.as_chunks::<2>();
        let trend = d.f64s()?;
        let rates = d.f64s()?;
        let (reference_rate, odd) = rates.as_chunks::<N_REVENUE>();
        let transfer = d.i64s()?;
        let lengths = [
            spending_share.len(),
            interest_rate.len(),
            reference_rate.len(),
            transfer.len(),
        ];
        if lengths != [n; 4]
            || ![0, n].contains(&opening_rates.len())
            || ![0, n].contains(&trend.len())
            || ![rest, odd, half].iter().all(|x| x.is_empty())
        {
            return Err(DecodeError("fiscal columns by country".into()));
        }
        let public_elasticity = d.f64()?;
        let public_capital = (0..n)
            .map(|_| {
                Ok(PublicCapital {
                    stock: d.f64()?,
                    reference_share: d.f64()?,
                })
            })
            .collect::<Result<_, DecodeError>>()?;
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
        let state = d.f64s()?;
        let (rule, rest) = state.as_chunks();
        if ![0, n].contains(&rule.len()) || !rest.is_empty() {
            return Err(DecodeError("fiscal budget rule by country".into()));
        }
        let rule = rule.iter().map(BudgetRule::from_state).collect();
        let debt_holders: Vec<AccountId> = d.u32s()?.into_iter().map(AccountId).collect();
        if ![0, n].contains(&debt_holders.len()) {
            return Err(DecodeError("fiscal debt holders by country".into()));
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
        let purchases = if d.peek_count() == Ok(PURCHASES_TAG as usize) {
            d.u32()?;
            let (share, taken, per_head) = (d.f64s()?, d.f64s()?, d.f64s()?);
            let part = |v: &[f64]| v.len() == 2 * n && v.iter().all(|x| (0.0..=1.0).contains(x));
            let pairs = |v: Vec<f64>| v.as_chunks::<2>().0.to_vec();
            let weights = per_head.iter().all(|x| x.is_finite() && *x >= 0.0);
            if !part(&share) || !part(&taken) || !weights {
                return Err(DecodeError("government purchases".into()));
            }
            let reserve = (0..n)
                .map(|_| Ok([d.i128()?, d.i128()?]))
                .collect::<Result<_, DecodeError>>()?;
            Some(Purchases {
                share: pairs(share),
                taken: pairs(taken),
                per_head,
                reserve,
            })
        } else {
            None
        };
        let fund = if d.peek_count() == Ok(FUND_TAG as usize) {
            d.u32()?;
            crate::fund::decode(d, n)?
        } else {
            Vec::new()
        };
        Ok(Self {
            purchases,
            fund,
            one_off: vec![0; n],
            reference_rate: reference_rate.to_vec(),
            transfer,
            collected: vec![[0; N_REVENUE]; n],
            final_demand,
            fiscal,
            spending_share: spending_share.to_vec(),
            public_capital,
            public_elasticity,
            debt_holders,
            rule,
            capacity_spend,
            interest_rate,
            opening_rates: opening_rates.to_vec(),
            trend,
            extractive,
        })
    }
}

/// How a government's primary balance over GDP moves (RFC 0617, ADR 1085): up with the output gap and with its debt over
/// GDP, as Mendoza and Ostry (2008) estimate. Its tax rates are held, so its spending makes the move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BudgetRule {
    /// Revenue over GDP in 2000, which turns the month's revenue at the reference rates into its GDP.
    pub revenue: f64,
    /// Primary balance over GDP per unit of the output gap, a log.
    pub gap: f64,
    /// Primary balance over GDP in a year per unit of debt over GDP.
    pub debt: f64,
    /// Debt over GDP in the first month, at which the rule asks nothing; NaN before it.
    pub opening_debt: f64,
    /// Debt over GDP last month; NaN before the first.
    pub owed: f64,
    /// Whether the country is a high-income one.
    pub rich: bool,
    /// GDP of 2000, in the units of the caller: its weight among the countries of its currency.
    pub gdp: f64,
    /// Whether lenders stay away since a default, so that the government spends no more than it takes.
    pub shut_out: bool,
    /// Deficit over GDP, interest included, the mean of about the last year.
    pub deficit: f64,
    /// Primary balance over GDP that the government has added to end a large deficit (RFC 0655).
    pub effort: f64,
}

impl BudgetRule {
    /// The rule of a country of `income` a head (USD of 2000) and of `gdp` in all that takes `revenue` of it.
    pub fn new(revenue: f64, income: f64, gdp: f64) -> Self {
        let rich = income >= HIGH_INCOME;
        let [gap, debt] = BUDGET_RULE[usize::from(rich)];
        Self {
            revenue,
            gap,
            debt,
            opening_debt: f64::NAN,
            owed: f64::NAN,
            rich,
            gdp,
            shut_out: false,
            deficit: 0.0,
            effort: 0.0,
        }
    }

    /// The country's group among lenders: 0 below [`HIGH_INCOME`], 1 a rich country whose bank serves others as much, 2 a rich one
    /// whose bank is its `own`.
    fn group(&self, own: bool) -> usize {
        usize::from(self.rich) * (1 + usize::from(own))
    }

    /// What lenders ask of new debt on top of the rate of 2000, annual (RFC 0654): [`DEBT_PREMIUM`] for debt over GDP above that
    /// of the first month, less for debt below it, and `mood`, what they ask of everyone (RFC 0620), but of a rich country with its
    /// `own` bank.
    pub fn premium(&self, own: bool, mood: f64) -> f64 {
        let group = self.group(own);
        let grown = self.owed - self.opening_debt;
        let debt = DEBT_PREMIUM[group] * if grown.is_finite() { grown } else { 0.0 };
        debt + if group == 2 { 0.0 } else { mood }
    }

    /// The probability that the country defaults within a year (RFC 0654): [`DEFAULTS`] of its spread, which is [`BASE_SPREAD`] and
    /// [`DEBT_PREMIUM`] for all its debt, and `mood`. None before its first month, and none with a bank of its `own` if rich.
    pub fn default_hazard(&self, own: bool, mood: f64) -> f64 {
        let group = self.group(own);
        if group == 2 || !self.owed.is_finite() {
            return 0.0;
        }
        let spread = BASE_SPREAD[group] + DEBT_PREMIUM[group] * self.owed + mood;
        (DEFAULTS * spread).clamp(0.0, 1.0)
    }

    /// A month between the country and its lenders, on the uniform draw `u`: whether it defaults now. After a default lenders stay
    /// away, [`SHUT_OUT`] years on average.
    pub fn meet_lenders(&mut self, u: f64, hazard: f64) -> bool {
        let monthly = |year: f64| 1.0 - libm::pow(1.0 - year, 1.0 / 12.0);
        if self.shut_out {
            self.shut_out = u >= 1.0 / (12.0 * SHUT_OUT);
            return false;
        }
        self.shut_out = u < monthly(hazard);
        self.shut_out
    }

    /// What multiplies spending of `share` of `revenue`, the month's revenue, at `debt` and at the output gap `gap`.
    fn factor(&mut self, share: f64, revenue: f64, debt: f64, gap: f64) -> f64 {
        let owed = debt * self.revenue / (12.0 * revenue);
        if !owed.is_finite() || share <= 0.0 {
            return 1.0;
        }
        if self.opening_debt.is_nan() {
            self.opening_debt = owed;
        }
        self.owed = owed;
        let balance = self.gap * gap + self.debt * (owed - self.opening_debt) + self.effort;
        (1.0 - balance / (self.revenue * share)).max(0.0)
    }

    /// Takes in the month's deficit, over its GDP. While the last year's is above [`LARGE_DEFICIT`] the government adds
    /// [`CONSOLIDATION`] a year to its primary balance, and in surplus it gives up as much (RFC 0655).
    fn consolidate(&mut self, deficit: f64) {
        if !deficit.is_finite() {
            return;
        }
        self.deficit += (deficit - self.deficit) / 12.0;
        let step = CONSOLIDATION / 12.0;
        if self.deficit > LARGE_DEFICIT {
            self.effort += step;
        } else if self.deficit < 0.0 {
            self.effort = (self.effort - step).max(0.0);
        }
    }

    fn state(&self) -> [f64; 10] {
        let flag = |x: bool| f64::from(u8::from(x));
        [
            self.revenue,
            self.gap,
            self.debt,
            self.opening_debt,
            self.owed,
            flag(self.rich),
            self.gdp,
            flag(self.shut_out),
            self.deficit,
            self.effort,
        ]
    }

    fn from_state(
        &[
            revenue,
            gap,
            debt,
            opening_debt,
            owed,
            rich,
            gdp,
            shut_out,
            deficit,
            effort,
        ]: &[f64; 10],
    ) -> Self {
        Self {
            revenue,
            gap,
            debt,
            opening_debt,
            owed,
            rich: rich != 0.0,
            gdp,
            shut_out: shut_out != 0.0,
            deficit,
            effort,
        }
    }
}

/// P251 and P252, [`BudgetRule::gap`] and [`BudgetRule::debt`] below [`HIGH_INCOME`] and from it (Mendoza and Ostry 2008,
/// Tables 3 and 1).
pub const BUDGET_RULE: [[f64; 2]; 2] = [[0.090, 0.036], [0.309, 0.020]];

/// P21, the yearly rate that lenders ask more per unit of debt over GDP: of a country below [`HIGH_INCOME`], of a rich one whose
/// bank serves others as much, and of a rich one with a bank of its own (Dell'Erba, Hausmann and Panizza 2013, Tables 2 and 3;
/// RFC 0654).
pub const DEBT_PREMIUM: [f64; 3] = [0.0447, 0.0257, 0.0031];

/// P283, the yearly spread of a country without debt, by the groups of [`DEBT_PREMIUM`]: the 4.5% that lenders asked of emerging
/// countries in years without a default (Uribe and Schmitt-Grohe 2017, Table 13.4), less what 44% of GDP in debt accounts for.
pub const BASE_SPREAD: [f64; 2] = [0.025, 0.0];

/// P284, defaults a year per unit of spread: 2.2% of countries defaulted where lenders asked 4.5% (Uribe and Schmitt-Grohe 2017,
/// Table 13.5).
pub const DEFAULTS: f64 = 0.49;

/// P175, the part of its debt that a country in default does not pay back (Cruces and Trebesch 2013, 180 restructurings).
pub const HAIRCUT: f64 = 0.37;

/// P176, the mean years after a default until a country borrows again (Cruces and Trebesch 2013, 67 restructurings; the median is 3).
pub const SHUT_OUT: f64 = 5.1;

/// RNG stream kind of the monthly draw between a country and its lenders.
pub const DEFAULT_KIND: Kind = Kind(0x5204);

/// P285, the yearly deficit over GDP above which a government starts to close it: the 75th percentile of rich and poor countries
/// from 1960 to 2003 (Alesina, Ardagna and Trebbi 2006).
pub const LARGE_DEFICIT: f64 = 0.0475;

/// P286, how much of GDP a year such a government cuts its deficit by (the same, Table 3: 1.5 points in the first year, 4 in
/// four).
pub const CONSOLIDATION: f64 = 0.015;

/// P236, the part of its debt that a government renews in a year at the going rate: 34.8% of the marketable debt of the United
/// States in private hands was due within a year in 2000 (Economic Report of the President 2007, Table B-88; ADR 1066).
pub const DEBT_RENEWAL: f64 = 0.35;

/// P173, the elasticity of output to public capital with labour and private capital held: the mean
/// of 578 estimates in 68 studies (Bom and Ligthart 2014; ADR 0978).
pub const PUBLIC_CAPITAL_ELASTICITY: f64 = 0.106;

/// P217, the share of its gap to the level its investment sustains that public capital closes in a
/// year: depreciation 4% and trend growth 3% (ADR 0979).
pub const PUBLIC_CAPITAL_RATE: f64 = 0.07;

/// One country's public capital, over the stock it would have had at the infrastructure share the
/// run started with (ADRs 0042, 0977). Neither the stock's level nor the efficiency of public
/// investment enters, as both cancel in the ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PublicCapital {
    /// 1 at the start and for as long as the share is left as it was.
    pub stock: f64,
    /// `spending_share` of [`INFRASTRUCTURE`] at the start of the run.
    pub reference_share: f64,
}

impl PublicCapital {
    fn new(reference_share: f64) -> Self {
        Self {
            stock: 1.0,
            reference_share,
        }
    }

    /// One month at the infrastructure share `share`.
    pub fn step(&mut self, share: f64) {
        // a share of zero at the start can never be edited, so it still is one
        let level = if share == self.reference_share {
            1.0
        } else {
            share / self.reference_share
        };
        self.stock += PUBLIC_CAPITAL_RATE / 12.0 * (level - self.stock);
    }

    /// The multiplier of the country's productivity.
    pub fn productivity(&self, elasticity: f64) -> f64 {
        libm::pow(self.stock, elasticity)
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
        instruments[CORPORATE] = x(0.3, 0, 0.0, 1.0);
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

    /// Interest is charged on the debt the step is given, at each country's rate; each spends
    /// its own shares of what the step and E4 collected, and E4's part is then spent.
    #[test]
    fn step_budgets_each_country_on_its_own_terms() {
        let share = [0.3, 0.2, 0.2, 0.1, 0.1, 0.05, 0.0, 0.05];
        let mut g = Government::uniform(2, fiscal(), share, [0.0; N_REVENUE], 0.01);
        g.interest_rate[1] = 0.02;
        g.spending_share[0] = [0.0; N_SPENDING];
        let f = g.fiscal[1];
        let tax = g.corporate_tax(1, 1_000_000);
        assert_eq!(tax, f.levy(CORPORATE, 1_000_000));
        g.collect(1, TARIFFS, 500, 500);
        g.collect(1, ROYALTIES, 9_000, 90);
        let budgets = g.step(
            &[[None; N_REVENUE]; 2],
            &[],
            &[7_000_000, 7_000_000],
            &[0.0; 2],
            &[0.0; 2],
            &[],
        );
        assert_eq!(
            (budgets[0].interest, budgets[1].interest),
            (70_000, 140_000)
        );
        assert_eq!((budgets[0].spending, budgets[0].education), (0, 0));
        let revenue = budgets[1].revenue;
        assert_eq!(revenue[CORPORATE], tax);
        assert_eq!((revenue[TARIFFS], revenue[ROYALTIES]), (500, 90));
        for i in [PERSONAL_INCOME, PAYROLL, VAT, EXCISES, SEIGNIORAGE] {
            assert_eq!(revenue[i], f.revenue(i));
        }
        let total = revenue.iter().sum::<i128>() as f64;
        let spending = share.map(|s| (s * total).round() as i128);
        assert_eq!(budgets[1].spending, spending.iter().sum::<i128>());
        assert_eq!(budgets[1].education, spending[EDUCATION]);
        assert!(g.collected.iter().flatten().all(|&x| x == 0));
    }

    /// Public capital closes 7% of the gap to its new level in a year, so half in ten years, and
    /// productivity follows with P173's elasticity; without an edit both stay exactly 1.
    #[test]
    fn public_capital_follows_its_investment() {
        let mut k = PublicCapital {
            stock: 1.0,
            reference_share: 0.06,
        };
        for _ in 0..600 {
            k.step(0.06);
        }
        assert_eq!(
            (k.stock, k.productivity(PUBLIC_CAPITAL_ELASTICITY)),
            (1.0, 1.0)
        );
        let mut years = 0;
        while k.stock < 1.5 {
            for _ in 0..12 {
                k.step(0.12);
            }
            years += 1;
        }
        assert_eq!(years, 10);
        assert_eq!(k.productivity(0.0), 1.0);
        let up = k.productivity(PUBLIC_CAPITAL_ELASTICITY);
        assert!((up - libm::pow(k.stock, 0.106)).abs() < 1e-15, "{up}");
    }
}
