//! Banks' books (P5 Branch F, F1; DESIGN 9.11, RFC 0589): each country's five archetypes lend to its enterprises
//! and hold the losses those cannot bear. A loan is a term loan, which follows the value of the enterprise's
//! capital with `section.capital` on (RFC 0597) and otherwise stays what it was in 2000, or an overdraft, an enterprise's negative balance on the ledger. Deposits fund the term loans.
//!
//! A country has one bank account on the ledger. A ledger balance below zero already is a bank's claim and one
//! above zero its debt, so that account holds `equity + deposits - term loans` summed over the archetypes, and it is
//! empty when the books open. The steps are in [`crate::systems`], inside E4.
//!
//! Later slices of F1: the monthly fixed-point loop, the contagion channels, deposit insurance and
//! the rest of the safety net.

use ceteris_core::entity::Kind;
use ceteris_core::ledger::AccountId;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the banks section of a snapshot, which follows the consumption one. RFC 0615 gave it a new tag, so earlier
/// ones are refused.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F30;

/// Global systemic, domestic universal, regional savings and cooperative, state-owned, nonbank
/// lenders (DESIGN 9.11, ADR 0367).
pub const N_ARCHETYPE: usize = 5;

/// Capital a bank must hold over its risk-weighted assets, the 1988 Basel Accord's 8% (paragraph 44).
pub const MINIMUM: f64 = 0.08;

/// Yearly share of the gap to its target capital that a bank closes: the middle of the 28% to 41%
/// that Berger, DeYoung, Flannery, Lee and Oztekin (2008) estimate for US bank holding companies.
pub const ADJUSTMENT: f64 = 0.345;

/// P222, what a bank adds to its loan rate per unit its capital ratio is short of its target: 16.1 basis points a
/// percentage point, the median of the models of the Macroeconomic Assessment Group (2010, Table 1, 32
/// quarters).
pub const PREMIUM: f64 = 0.161;

/// P225, the yearly share of the gap to its target debt that an enterprise closes: about 25% (Lemmon, Roberts
/// and Zender 2008), inside the 7% to 34% of Fama and French (2002) and Flannery and Rangan (2006).
pub const DEBT_ADJUSTMENT: f64 = 0.25;

/// P249, the fall of the debt that an enterprise aims for, a log, per unit of what its banks add to the loan rate: the
/// loans of the Macroeconomic Assessment Group's models (2010) 18 and 32 quarters on, with [`DEBT_ADJUSTMENT`].
pub const DEBT_PRICE: f64 = 15.0;

/// P267, the fall of the debt that an enterprise aims for, a log, per unit of the real rate of the central bank: 1.0 at the
/// short and 1.8 at the long real rate in the euro area, 1980 to 1999, which a lasting change moves alike (Calza, Gartner and Sousa
/// 2001, equation 2).
pub const DEBT_RATE: f64 = 2.8;

/// P250, the investment that an enterprise gives up per unit of credit it loses: 33 cents a dollar in the United
/// States, 2021 to 2023 (Greenwald, Krainer and Paul 2024).
pub const CREDIT_INVESTMENT: f64 = 0.33;

/// P227, the months in a row a bank rolls bad loans over before its government makes up the capital to write them off:
/// the median of the banking crises before 2007 (Laeven and Valencia 2010).
pub const RESCUE_MONTHS: u32 = 12;

/// P228, the part of a loan that a bank loses when the borrower fails: the mean of 10,737 defaults of large companies in
/// almost 140 countries, 2000 to 2015 (Global Credit Data 2019).
pub const LOSS_GIVEN_DEFAULT: f64 = 0.24;

/// P230, what a bank loses in a year on the loans of firms that close in ordinary times: the net charge-off rate on
/// business loans of United States banks, 0.76% on average from 1985 to 2025 and 0.74% in 2000 (Federal Reserve, ADR 1051).
pub const CHARGE_OFFS: f64 = 0.0075;

/// RNG stream kind of the monthly draw of runs on banks (RFC 0608), one entity a country.
pub const RUN_KIND: Kind = Kind(0x5202);

/// P232, how far a bank's capital ratio, net of the bad loans it has not written off, is below its target when
/// depositors may run: 36%, what banks' equity had lost when panics began (Baron, Verner and Xiong 2021).
pub const RUN_THRESHOLD: f64 = 0.36;

/// P233, the yearly chance of a run on a bank below [`RUN_THRESHOLD`]: 34 of the 143 crashes of bank equity from 1870 to
/// 2016 came with a panic (Baron, Verner and Xiong 2021).
pub const RUN_CHANCE: f64 = 34.0 / 143.0;

/// P234, the part of its deposits that a bank loses in a run: 19.2%, the fall of deposits after systemic runs from 1800 to
/// 2022 (Jamilov, Koenig, Mueller and Saidi 2024). Central banks lent a median 20.2% of deposits at the peak
/// of a crisis (Laeven and Valencia 2018).
pub const RUN_SIZE: f64 = 0.192;

/// P235, the months to maturity of a new business loan: 389 days, United States banks in 2000 (Federal Reserve).
pub const LOAN_MONTHS: f64 = 389.0 / 365.25 * 12.0;

/// The weight of a mortgage in a bank's risk-weighted assets, 50% in the 1988 Basel Accord (annex 2).
pub const HOME_WEIGHT: f64 = 0.5;

/// P244, the yearly share of the gap that households close between their mortgages and the debt their homes carry at the
/// base: a dollar of home value adds 3.3 cents a year to spending (Guren, McKay, Nakamura and Steinsson 2021), which
/// is this share of the half of its value that a home is mortgaged for.
pub const HOME_BORROWING: f64 = 0.066;

/// P245, what banks lose in a year on mortgages per unit that homes are worth less than when the loans on them were made, and
/// P246, the share of the loans that is made anew in a year. They fit the charge-off rate on home mortgages of United
/// States commercial banks from 2000 to 2013 best (Federal Reserve; S&P Case-Shiller index).
pub const HOME_LOSSES: f64 = 0.178;
/// P327, the yearly inflation up to which it lowers the real rate that borrowers see. In 100 countries over 36 years banks lend much less
/// to firms and households where prices rise by more than 15% a year, and no more the faster they rise (Boyd, Levine and Smith 2001;
/// RFC 0684).
pub const DEAR_INFLATION: f64 = 0.15;

/// P246, see [`HOME_LOSSES`].
pub const HOME_RENEWAL: f64 = 0.35;

/// P247, how much smaller a new mortgage is per unit of a home's value that a limit takes off what may be lent on it. With
/// [`HOME_RENEWAL`], a point off lowers household credit by 0.46% in a year, the mean of 68 tightenings from 2000 to 2016
/// in 58 countries (Alam and others 2019).
pub const HOME_LIMIT: f64 = 1.33;

/// P268, how much less households owe on homes of the same price in the end, a log, per unit of the real mortgage rate over that
/// of the first month: fewer people buy, and each borrows less.
pub const HOME_RATE: f64 = 18.0;

/// P275, the part of what the rate moves of net new mortgages that borrowers take out in cash and spend; the rest are loans to buy
/// homes, which pass from the buyer to the seller (RFC 0643).
pub const HOME_CASH: f64 = 0.35;

/// The yearly share of the way there. With [`HOME_RATE`] it lowers mortgages as rises of the short rate did in the four years
/// after them in 14 rich countries from 1870 to 2010 (Jorda, Schularick and Taylor 2015; RFC 0638).
pub const HOME_RATE_SPEED: f64 = 0.12;

/// P287 and P288, what banks hold of their own government's bonds per unit of their capital, in a country below
/// [`crate::settlement::HIGH_INCOME`] and in a rich one: public bonds over assets, capital over assets and the home share of the bonds
/// (Gennaioli, Martin and Rossi 2018, Tables 1 and 2; RFC 0656).
pub const OWN_BONDS: [f64; 2] = [1.1, 0.6];

/// P289, how much less a bank lends to enterprises in a year, a share of its loans, per unit that its capital ratio has fallen below its own of
/// 2000: banks of the euro area lent 2.0% to 2.3% less a point (Maurin and Toivanen 2012), of which [`PREMIUM`],
/// [`DEBT_PRICE`] and [`DEBT_ADJUSTMENT`] give 0.6% (RFC 0656).
pub const CAPITAL_LENDING: f64 = 1.5;

/// The tightest limit a scenario may set: Alam and others measure tightenings of up to 25 points.
pub const MOST_HOME_LIMIT: f64 = 0.25;

/// One archetype of a country at the start of 2000: a row of `econ_banks`. Rates are annual.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Terms {
    /// Its share of the country's loans to enterprises.
    pub share: f64,
    /// Total capital over risk-weighted assets, which it then aims for.
    pub capital: f64,
    /// Interest earned on its loans.
    pub loan_rate: f64,
    /// Interest paid on its funding.
    pub funding_rate: f64,
    /// Operating costs less fee income, over its loans.
    pub cost_rate: f64,
}

/// A country's rows of `econ_banks`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CountryBanks {
    /// Loans to enterprises at the end of 1999 over a year's GDP.
    pub loans: f64,
    /// Mortgages of its households over a year's GDP, 0 where there are no data.
    pub mortgages: f64,
    /// Its rows, in the order of DESIGN 9.11.
    pub archetypes: [Terms; N_ARCHETYPE],
}

impl CountryBanks {
    /// Whether the rows can open a book: shares that sum to 1, and capital above [`MINIMUM`] and
    /// below the loans for every archetype that lends.
    pub fn is_valid(&self) -> bool {
        let lends = |t: &Terms| {
            let rates = [t.loan_rate, t.funding_rate, t.cost_rate];
            t.share > 0.0
                && t.capital >= MINIMUM
                && t.capital < 1.0
                && rates.iter().all(|r| (0.0..1.0).contains(r))
        };
        let sum: f64 = self.archetypes.iter().map(|t| t.share).sum();
        self.loans > 0.0
            && self.loans.is_finite()
            && self.mortgages >= 0.0
            && self.mortgages.is_finite()
            && (sum - 1.0).abs() < 1e-9
            && self.archetypes.iter().all(|t| t.share == 0.0 || lends(t))
    }
}

/// One country's books, minor units, by archetype.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    /// Shares, capital targets and rates of 2000.
    pub terms: [Terms; N_ARCHETYPE],
    /// Term loans to enterprises, at par.
    pub loans: [i128; N_ARCHETYPE],
    /// Mortgages of households, at par; 0 until `section.housing` is on too (RFC 0612).
    pub mortgages: [i128; N_ARCHETYPE],
    /// The country's mortgages of 2000 over a year's GDP, which the book opens with then.
    pub mortgage_share: f64,
    /// Deposits that fund them all.
    pub deposits: [i128; N_ARCHETYPE],
    /// Capital: loans, mortgages and overdrafts less what the bank owes.
    pub equity: [i128; N_ARCHETYPE],
    /// The part of its deposits that depositors took out in a run and its central bank has lent it since (RFC 0608).
    pub withdrawn: [i128; N_ARCHETYPE],
    /// `z_b` of the last month (ADR 0368): of the loans that insolvent enterprises cannot repay, the
    /// share each bank rolled over because writing it off would have taken it below [`MINIMUM`].
    pub zombie: [f64; N_ARCHETYPE],
    /// The months in a row that each has rolled loans over, up to the last one (RFC 0599).
    pub rolling: [u32; N_ARCHETYPE],
    /// What each adds to its loan rate next month for the capital it lacks (RFC 0591).
    pub premium: [f64; N_ARCHETYPE],
    /// What the country's regulator adds to the capital ratio that its banks aim for (`capital_buffer.<country>`, RFC 0610).
    pub buffer: f64,
    /// What a limit takes off the part of a home's value that may be lent on it (`mortgage_limit.<country>`, RFC 0613).
    pub home_limit: f64,
    /// The size of the mortgages in place over what they would be without limits.
    pub home_size: f64,
    /// What the mortgage rate has done to the mortgages in place, a log.
    pub home_rate: f64,
    /// The policy rate of the book's first month, which `terms` go with.
    pub base_rate: Option<f64>,
}

impl Book {
    /// The book of a country whose enterprises owe `loans` in all.
    pub fn open(terms: [Terms; N_ARCHETYPE], loans: i128) -> Self {
        let mut parts = Vec::new();
        crate::systems::split(loans, terms.iter().map(|t| t.share), &mut parts);
        let loans: [i128; N_ARCHETYPE] = std::array::from_fn(|a| i128::from(parts[a]));
        let equity =
            std::array::from_fn(|a| (loans[a] as f64 * terms[a].capital).round_ties_even() as i128);
        Self {
            terms,
            loans,
            mortgages: [0; N_ARCHETYPE],
            mortgage_share: 0.0,
            deposits: std::array::from_fn(|a| loans[a] - equity[a]),
            equity,
            withdrawn: [0; N_ARCHETYPE],
            zombie: [0.0; N_ARCHETYPE],
            rolling: [0; N_ARCHETYPE],
            premium: [0.0; N_ARCHETYPE],
            buffer: 0.0,
            home_limit: 0.0,
            home_size: 1.0,
            home_rate: 0.0,
            base_rate: None,
        }
    }

    /// Adds the mortgages that the country's households owe, `total` in all: each archetype holds its share of 2000, with
    /// its capital ratio of them as weighted and deposits for the rest.
    pub fn open_mortgages(&mut self, total: i128) {
        let mut parts = Vec::new();
        crate::systems::split(total, self.terms.iter().map(|t| t.share), &mut parts);
        for (a, &part) in parts.iter().enumerate() {
            let part = i128::from(part);
            let capital = part as f64 * HOME_WEIGHT * self.terms[a].capital;
            let capital = capital.round_ties_even() as i128;
            self.mortgages[a] += part;
            self.equity[a] += capital;
            self.deposits[a] += part - capital;
        }
    }

    /// What the country's bank account must hold.
    pub fn account(&self) -> i128 {
        let sum = |x: &[i128; N_ARCHETYPE]| x.iter().sum::<i128>();
        sum(&self.equity) + sum(&self.deposits) - sum(&self.loans) - sum(&self.mortgages)
    }

    /// Archetype `a`'s risk-weighted assets, `lent` its overdrafts.
    pub fn assets(&self, a: usize, lent: i128) -> i128 {
        let homes = (self.mortgages[a] as f64 * HOME_WEIGHT).round_ties_even() as i128;
        self.loans[a] + lent + homes
    }

    /// Each archetype's part of the country's loans.
    pub fn shares(&self) -> [f64; N_ARCHETYPE] {
        let total: i128 = self.loans.iter().sum();
        if total > 0 {
            self.loans.map(|l| l as f64 / total as f64)
        } else {
            self.terms.map(|t| t.share)
        }
    }

    /// Whether depositors may run on archetype `a`, which has rolled over `bad` of its `assets`: its capital net of them is
    /// [`RUN_THRESHOLD`] below its target, and it has paid for the last run.
    pub fn is_weak(&self, a: usize, assets: i128, bad: i128) -> bool {
        let floor = (1.0 - RUN_THRESHOLD) * self.terms[a].capital;
        self.deposits[a] > 0
            && self.withdrawn[a] == 0
            && ((self.equity[a] - bad) as f64) < floor * (assets - bad) as f64
    }

    /// Of its loans that mature this month, what each archetype does not renew: all until its central bank has its money back (RFC 0608),
    /// and [`CAPITAL_LENDING`] for the capital that losses have taken, which [`Book::premium`] tells (RFC 0656).
    pub fn called(&self) -> [i128; N_ARCHETYPE] {
        std::array::from_fn(|a| {
            let loans = self.loans[a].max(0) as f64;
            let short = (self.premium[a] / PREMIUM - self.buffer).max(0.0);
            let kept_back = (loans * CAPITAL_LENDING * short / 12.0).floor() as i128;
            ((loans / LOAN_MONTHS).floor() as i128).min(self.withdrawn[a] + kept_back)
        })
    }

    /// Takes back `repaid` of the country's loans, and `called` of those that the archetypes do not renew, in the proportions of
    /// [`Book::called`]. Deposits fall as much and go back to the depositors, those whose money the central bank had replaced first.
    pub fn repay(&mut self, repaid: i128, called: i128) {
        let (mut all, mut mine) = (Vec::new(), Vec::new());
        crate::systems::split(repaid, self.shares().into_iter(), &mut all);
        let calls = self.called().map(|x| x as f64);
        crate::systems::split(called, calls.into_iter(), &mut mine);
        for a in 0..N_ARCHETYPE {
            let part = i128::from(all[a]) + i128::from(mine[a]);
            self.loans[a] -= part;
            self.pay_back(a, part);
        }
    }

    /// Archetype `a` pays `x` of its deposits back.
    fn pay_back(&mut self, a: usize, x: i128) {
        self.deposits[a] -= x;
        self.withdrawn[a] = (self.withdrawn[a] - x).max(0);
    }

    /// Lends `wanted` in all (RFC 0597), `overdrafts` already lent; returns what is lent and what the banks then pay back to
    /// depositors. The archetypes meet the demand in their shares of 2000, each as far as its
    /// capital stays at [`MINIMUM`] and not while its central bank funds it after a run (RFC 0608), and deposits move with the loans. An archetype that then holds money beyond its loans, such
    /// as the dividends it kept back after a loss, pays that much of its deposits back (RFC 0603).
    pub fn lend(&mut self, wanted: i128, overdrafts: i128) -> (i128, i128) {
        let mut parts = Vec::new();
        let mut lent = Vec::new();
        crate::systems::split(overdrafts, self.shares().into_iter(), &mut lent);
        crate::systems::split(wanted, self.terms.iter().map(|t| t.share), &mut parts);
        let (mut total, mut back) = (0, 0);
        for a in 0..N_ARCHETYPE {
            let most = (self.equity[a] as f64 / MINIMUM).floor() as i128;
            let room = (most - self.assets(a, i128::from(lent[a]))).max(0);
            let new = if self.withdrawn[a] > 0 {
                0
            } else {
                i128::from(parts[a]).min(room)
            };
            self.loans[a] += new;
            self.deposits[a] += new;
            total += new;
            let idle = (self.equity[a] + self.deposits[a] - self.loans[a] - self.mortgages[a])
                .min(self.deposits[a])
                .max(0);
            self.pay_back(a, idle);
            back += idle;
        }
        (total, back)
    }

    /// Lends households `wanted` in all for their homes, `overdrafts` already lent, and returns what is lent: each archetype its
    /// share of 2000, as far as its capital stays at [`MINIMUM`] and not while its central bank funds it. Deposits move
    /// with the mortgages.
    pub fn lend_homes(&mut self, wanted: i128, overdrafts: i128) -> i128 {
        let (mut parts, mut lent) = (Vec::new(), Vec::new());
        crate::systems::split(overdrafts, self.shares().into_iter(), &mut lent);
        crate::systems::split(wanted, self.terms.iter().map(|t| t.share), &mut parts);
        let mut total = 0;
        for a in 0..N_ARCHETYPE {
            let most = self.equity[a] as f64 / MINIMUM;
            let assets = self.assets(a, i128::from(lent[a])) as f64;
            let room = ((most - assets) / HOME_WEIGHT).max(0.0).floor() as i128;
            if self.withdrawn[a] == 0 {
                let new = i128::from(parts[a]).min(room);
                self.mortgages[a] += new;
                self.deposits[a] += new;
                total += new;
            }
        }
        total
    }

    /// Takes back `repaid` of the country's mortgages, from each archetype by what it holds and never more than that. Deposits fall as much.
    pub fn repay_homes(&mut self, repaid: i128) {
        let held = self.mortgages;
        crate::systems::take_from(&mut self.mortgages, repaid, &held);
        for (a, had) in held.into_iter().enumerate() {
            self.pay_back(a, had - self.mortgages[a]);
        }
    }

    /// The largest loss archetype `a` can write off and stay at the minimum: with capital `E`, risk-weighted
    /// assets `W` and the lost loans' weight `k` in them, `(E - R) / (W - k R) >= m`.
    pub fn room(&self, capital: i128, assets: i128, weight: f64) -> i128 {
        ((capital as f64 - MINIMUM * assets as f64) / (1.0 - MINIMUM * weight))
            .max(0.0)
            .floor() as i128
    }

    /// The capital that a bank with capital `capital` and risk-weighted assets `assets` needs from outside to write
    /// off `bad`, of weight `weight` in them, and stay at the minimum, 0 where it has it.
    pub fn rescue(capital: i128, assets: i128, bad: i128, weight: f64) -> i128 {
        let needed = MINIMUM * assets as f64 + (1.0 - MINIMUM * weight) * bad as f64;
        (needed.ceil() as i128 + 1 - capital).max(0)
    }

    /// Takes the losses on their government's bonds from the banks' capital when it does not pay back `lost` of its debt, `share` of each
    /// bond, and returns them, `lost` at most: `held` bonds per unit of capital (RFC 0656).
    pub fn lose_bonds(&mut self, held: f64, share: f64, lost: i128) -> i128 {
        let losses = (self.equity).map(|e| (e.max(0) as f64 * held * share).round_ties_even());
        let total: f64 = losses.iter().sum();
        let mut parts = Vec::new();
        crate::systems::split(lost.min(total as i128), losses.into_iter(), &mut parts);
        for (equity, &part) in self.equity.iter_mut().zip(&parts) {
            *equity -= i128::from(part);
        }
        parts.iter().map(|&x| i128::from(x)).sum()
    }

    /// The capital ratio archetype `a` aims for: its own of 2000 and the regulator's buffer.
    pub fn target(&self, a: usize) -> f64 {
        self.terms[a].capital + self.buffer
    }

    /// What archetype `a` adds to its loan rate for the capital it lacks, `lent` its overdrafts, and at least for the buffer:
    /// a higher requirement goes on costing borrowers once it is met (RFC 0610).
    pub fn shortfall_premium(&self, a: usize, lent: i128) -> f64 {
        let assets = self.assets(a, lent) as f64;
        if assets > 0.0 {
            PREMIUM * (self.target(a) - self.equity[a] as f64 / assets).max(self.buffer)
        } else {
            0.0
        }
    }

    /// The country's `z_b`: its archetypes' by share of its loans.
    pub fn zombie_share(&self) -> f64 {
        (self.shares().iter().zip(&self.zombie))
            .map(|(s, z)| s * z)
            .sum()
    }

    /// The premium on the country's loans: its archetypes' by share.
    pub fn loan_premium(&self) -> f64 {
        (self.shares().iter().zip(&self.premium))
            .map(|(s, p)| s * p)
            .sum()
    }

    /// Every amount through `scale`, where the country's enterprises then owe `loans`, its households `mortgages` and its ledger
    /// account holds `account`; `None` where one does not fit. The rounding goes to the loans, the mortgages and
    /// the deposits of the largest archetype.
    pub(crate) fn scaled(
        &self,
        scale: impl Fn(i128) -> Option<i128>,
        [loans, mortgages]: [i128; 2],
        account: i128,
    ) -> Option<Self> {
        let mut book = self.clone();
        for x in [
            &mut book.loans,
            &mut book.mortgages,
            &mut book.deposits,
            &mut book.equity,
            &mut book.withdrawn,
        ] {
            for v in x.iter_mut() {
                *v = scale(*v)?;
            }
        }
        let largest = (0..N_ARCHETYPE)
            .max_by_key(|&a| (book.loans[a], N_ARCHETYPE - a))
            .expect("five archetypes");
        for (held, owed) in [(&mut book.loans, loans), (&mut book.mortgages, mortgages)] {
            let rounding = owed - held.iter().sum::<i128>();
            if held[largest] + rounding >= 0 {
                held[largest] += rounding;
            } else {
                // many small loans, each rounded down to none, can take more than the largest archetype holds
                let by = *held;
                crate::systems::take_from(held, -rounding, &by);
            }
        }
        book.deposits[largest] += account - book.account();
        Some(book)
    }
}

/// The mortgages of each province's households, empty until banks and housing are both on (RFC 0612).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mortgages {
    /// What they owe, minor units.
    pub debt: Vec<i64>,
    /// What the homes there are would carry at the prices of when the loans were made, minor units a home of the base.
    pub pledged: Vec<i64>,
    /// How much less homes are worth than then, as a share.
    pub fall: Vec<f64>,
    /// What the homes of the base carry at the base's house price, over consumer prices, numeraire; empty before the first month.
    pub ratio: Vec<f64>,
}

/// The banks of every country (`EconWorld::banks`).
#[derive(Clone, Debug, PartialEq)]
pub struct Banks {
    /// Per country: its bank account on the ledger.
    pub account: Vec<AccountId>,
    /// Per country: its books, `None` where the pack has no 2000 balance sheets (ADR 0369).
    pub books: Vec<Option<Book>>,
    /// Per enterprise: its term loan, minor units.
    pub loans: Vec<i64>,
    /// Per enterprise: its term loan over the value of its capital in the first month with `section.capital` on,
    /// which it then aims for (RFC 0597); empty before.
    pub leverage: Vec<f64>,
    /// Per country: the central bank's rate less expected inflation in that month, annual (RFC 0628); empty as `leverage` is.
    pub real_rate: Vec<f64>,
    /// Per enterprise: the investment of the quarter so far that neither its cash flow nor its loans
    /// covered, minor units; empty as `leverage` is.
    pub uncovered: Vec<i64>,
    /// Per enterprise: how much more it would owe had its banks lent at their usual rates all it asked for, minor units
    /// (RFC 0615); empty as `leverage` is.
    pub withheld: Vec<i64>,
    /// Per enterprise: what `withheld` grew by in the quarter so far, minor units; empty as `leverage` is.
    pub squeeze: Vec<i64>,
    /// What households owe on their homes.
    pub homes: Mortgages,
}

impl Banks {
    /// What enterprise `e` of country `c` can repay of its term loan ahead of time, minor units: all of it once lending for
    /// investment has begun.
    pub fn repayable(&self, c: usize, e: usize) -> i64 {
        if self.leverage.is_empty() || self.books[c].is_none() {
            0
        } else {
            self.loans[e]
        }
    }

    /// The books of the countries `mine` picks with every amount through `scale`; `account` gives the
    /// balance of a ledger account after it, `country` each enterprise's country and `home` each province's. `None` where an
    /// amount does not fit.
    pub(crate) fn scaled(
        &self,
        mine: impl Fn(usize) -> bool,
        country: impl Fn(usize) -> usize,
        home: impl Fn(usize) -> usize,
        scale: impl Fn(i128) -> Option<i128>,
        account: impl Fn(AccountId) -> Option<i128>,
    ) -> Option<Self> {
        let mut out = self.clone();
        let mut owed = vec![[0i128; 2]; self.books.len()];
        for (r, (debt, pledged)) in
            (out.homes.debt.iter_mut().zip(&mut out.homes.pledged)).enumerate()
        {
            let c = home(r);
            if mine(c) {
                *debt = i64::try_from(scale(i128::from(*debt))?).ok()?;
                *pledged = i64::try_from(scale(i128::from(*pledged))?).ok()?;
                owed[c][1] += i128::from(*debt);
            }
        }
        for (e, x) in out.loans.iter_mut().enumerate() {
            let c = country(e);
            if mine(c) {
                *x = i64::try_from(scale(i128::from(*x))?).ok()?;
                owed[c][0] += i128::from(*x);
                for x in [&mut out.uncovered, &mut out.withheld, &mut out.squeeze] {
                    if let Some(x) = x.get_mut(e) {
                        *x = i64::try_from(scale(i128::from(*x))?).ok()?;
                    }
                }
            }
        }
        for (c, book) in out.books.iter_mut().enumerate().filter(|(c, _)| mine(*c)) {
            if let Some(b) = book {
                *b = b.scaled(&scale, owed[c], account(self.account[c])?)?;
            }
        }
        Some(out)
    }

    /// Writes the snapshot section, [`SNAPSHOT_TAG`] first.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.u32s(&self.account.iter().map(|a| a.0).collect::<Vec<_>>());
        e.i64s(&self.loans);
        e.f64s(&self.leverage);
        e.f64s(&self.real_rate);
        for x in [&self.uncovered, &self.withheld, &self.squeeze] {
            e.i64s(x);
        }
        e.i64s(&self.homes.debt);
        e.i64s(&self.homes.pledged);
        e.f64s(&self.homes.fall);
        e.f64s(&self.homes.ratio);
        for book in &self.books {
            let Some(b) = book else {
                e.u32(0);
                continue;
            };
            e.u32(1);
            for t in &b.terms {
                for x in [t.share, t.capital, t.loan_rate, t.funding_rate, t.cost_rate] {
                    e.f64(x);
                }
            }
            e.f64(b.mortgage_share);
            for x in [&b.loans, &b.mortgages, &b.deposits, &b.equity, &b.withdrawn] {
                for &v in x {
                    e.i128(v);
                }
            }
            for &x in b.zombie.iter().chain(&b.premium) {
                e.f64(x);
            }
            for &x in &b.rolling {
                e.u32(x);
            }
            e.f64s(&[b.buffer, b.home_limit, b.home_size, b.home_rate]);
            e.u32(u32::from(b.base_rate.is_some()));
            if let Some(r) = b.base_rate {
                e.f64(r);
            }
        }
    }

    /// Reads the section [`Banks::encode`] wrote.
    ///
    /// # Errors
    ///
    /// Bytes that are not such a section.
    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("banks section tag".into()));
        }
        let account: Vec<AccountId> = d.u32s()?.into_iter().map(AccountId).collect();
        let loans = d.i64s()?;
        let leverage = d.f64s()?;
        let real_rate = d.f64s()?;
        let (uncovered, withheld, squeeze) = (d.i64s()?, d.i64s()?, d.i64s()?);
        let lengths = [
            leverage.len(),
            uncovered.len(),
            withheld.len(),
            squeeze.len(),
        ];
        if ![[0; 4], [loans.len(); 4]].contains(&lengths) {
            return Err(DecodeError("banks: enterprises' funding".into()));
        }
        if real_rate.len()
            != if leverage.is_empty() {
                0
            } else {
                account.len()
            }
        {
            return Err(DecodeError("banks: real rates".into()));
        }
        let homes = Mortgages {
            debt: d.i64s()?,
            pledged: d.i64s()?,
            fall: d.f64s()?,
            ratio: d.f64s()?,
        };
        let n = homes.debt.len();
        if [homes.pledged.len(), homes.fall.len()] != [n; 2] || ![0, n].contains(&homes.ratio.len())
        {
            return Err(DecodeError("banks: mortgages".into()));
        }
        let flag = |d: &mut Decoder| match d.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            x => Err(DecodeError(format!("banks flag {x}"))),
        };
        let mut books = Vec::with_capacity(account.len());
        for _ in &account {
            if !flag(d)? {
                books.push(None);
                continue;
            }
            let mut terms = [Terms::default(); N_ARCHETYPE];
            for t in &mut terms {
                *t = Terms {
                    share: d.f64()?,
                    capital: d.f64()?,
                    loan_rate: d.f64()?,
                    funding_rate: d.f64()?,
                    cost_rate: d.f64()?,
                };
            }
            let mortgage_share = d.f64()?;
            let mut amounts = [[0i128; N_ARCHETYPE]; 5];
            for v in amounts.iter_mut().flatten() {
                *v = d.i128()?;
            }
            let (mut zombie, mut premium) = ([0.0; N_ARCHETYPE], [0.0; N_ARCHETYPE]);
            for x in zombie.iter_mut().chain(&mut premium) {
                *x = d.f64()?;
            }
            let mut rolling = [0; N_ARCHETYPE];
            for x in &mut rolling {
                *x = d.u32()?;
            }
            let limits = d.f64s()?;
            let [buffer, home_limit, home_size, home_rate] = limits[..] else {
                return Err(DecodeError("bank limits".into()));
            };
            let base_rate = if flag(d)? { Some(d.f64()?) } else { None };
            let [loans, mortgages, deposits, equity, withdrawn] = amounts;
            books.push(Some(Book {
                terms,
                loans,
                mortgages,
                mortgage_share,
                deposits,
                equity,
                withdrawn,
                zombie,
                rolling,
                premium,
                buffer,
                home_limit,
                home_size,
                home_rate,
                base_rate,
            }));
        }
        Ok(Self {
            account,
            books,
            loans,
            leverage,
            real_rate,
            uncovered,
            withheld,
            squeeze,
            homes,
        })
    }
}
