//! The buffer-stock consumption rule of 8.6 (RFC 0480, ADRs 0705 to 0709): each pop spends
//! `C = a1 (y - ye) + ye + lambda (A - w* ye)` of its balance `B = A + y`, floored at 0 and capped
//! at `B`, with `A` its balance after last month's spending, `y` its receipts since and `ye` its
//! expected income, adapting at `g` to regular receipts: `y` less the one-off transfers of RFC
//! 0481. Off by default (`section.consumption`), which is the spend-all point: the pop spends
//! `B`. A pop opens with `w*` months of its income, so a run starts at rest (RFC 0634). Shortcut: one `w*` for every country
//! until the pack has the series (#1346).

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use rayon::prelude::*;

use crate::world::{to_minor, to_numeraire, to_numeraire_wide};

/// Opens the consumption section of a snapshot, which follows the currencies one.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F2F;

/// P37 (Section 17): the impact propensity, the wealth correction per month, the speed of expected
/// income per month and the target balance in months of expected income.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// The impact propensity `a1`.
    pub a1: f64,
    /// The wealth correction `lambda`, per month.
    pub lambda: f64,
    /// The speed `g` at which expected income adapts, per month.
    pub g: f64,
    /// The target balance `w*`, in months of expected income, before a pop's own ([`Consumption::target`]).
    pub wstar: f64,
}

/// The literature start of ADR 0707: a1 and lambda fitted to Fagereng, Holm and Natvik's (2021)
/// annual iMPCs; g = 1 - exp(-0.4 / 12), Friedman's (1957) 0.4 a year as a continuous rate; w* the
/// middle of what households had in deposits in 2000 in Italy (0.83 of a year's disposable income), Germany (0.87), France
/// (0.89), the United Kingdom (0.99), the United States (0.47) and Japan (2.40), Bartiloro, Coletta and De Bonis (RFC 0634),
/// until the pack has each country's (#1346).
pub const LITERATURE: Rule = Rule {
    a1: 0.40,
    lambda: 0.035,
    g: 0.032_783_899_517_994_1,
    wstar: 10.5,
};

/// The spend-all point at which the rule spends the whole balance exactly.
pub const SPEND_ALL: Rule = Rule {
    a1: 1.0,
    lambda: 1.0,
    g: LITERATURE.g,
    wstar: 0.0,
};

impl Rule {
    /// The rule's spending out of the balance `b` with receipts `y`, carried balance `a` and
    /// expected income `ye`, all numeraire: the balance less its three deviations from the
    /// spend-all point, so that point gives `b` bit for bit.
    pub fn spend(&self, b: f64, y: f64, a: f64, ye: f64) -> f64 {
        self.wants(b, y, a, ye).clamp(0.0, b.max(0.0))
    }

    /// [`Rule::spend`] before the bounds.
    fn wants(&self, b: f64, y: f64, a: f64, ye: f64) -> f64 {
        let short =
            (1.0 - self.a1) * (y - ye) + (1.0 - self.lambda) * a + self.lambda * self.wstar * ye;
        b - short
    }

    /// Whether `a1`, `lambda` and `g` lie in [0, 1] and `w*` is finite and not negative.
    pub fn is_valid(&self) -> bool {
        let unit = |x: f64| (0.0..=1.0).contains(&x);
        unit(self.a1)
            && unit(self.lambda)
            && unit(self.g)
            && self.wstar >= 0.0
            && self.wstar.is_finite()
    }
}

/// P262, the part of what its government borrows that a country's households save in the end, and P263, the part of the gap
/// to it that they close in a month, so that they save 19% within the year: the medians of 41% and 19% in the euro area from
/// 1999 to 2019 (Checherita-Westphal and Stechert 2021; RFC 0623).
pub const DEBT_SAVING: f64 = 0.41;
/// See [`DEBT_SAVING`].
pub const DEBT_SAVING_SPEED: f64 = 0.11;

/// The rule and each pop's state.
#[derive(Clone, Debug, PartialEq)]
pub struct Consumption {
    /// The rule every pop follows.
    pub rule: Rule,
    /// Each pop's balance after its last spending, minor units; 0 before the first tick, so the
    /// first month's receipts are the opening balance.
    pub after: Vec<i64>,
    /// Each pop's expected income `ye`, numeraire per month; set from its first receipts.
    pub expected: Vec<f64>,
    /// What each pop's opening balance held beyond its month's spending, in months of its income: its target on top of `w*` (RFC 0634).
    pub target: Vec<f64>,
    /// What each pop saves a month for the debt its government takes on, numeraire; below 0 as the debt is repaid (RFC 0623).
    pub saving: Vec<f64>,
    /// The part of each pop's balance that it saved so and does not spend, minor units: money that stands for the debt it
    /// holds, for as long as nobody else buys the debt.
    pub saved: Vec<i64>,
    /// Whether `expected` has been set.
    pub started: bool,
}

impl Consumption {
    /// The rule with `n_pops` pops, none started.
    pub fn new(rule: Rule, n_pops: usize) -> Self {
        Consumption {
            rule,
            after: vec![0; n_pops],
            expected: vec![0.0; n_pops],
            target: vec![0.0; n_pops],
            saving: vec![0.0; n_pops],
            saved: vec![0; n_pops],
            started: false,
        }
    }

    /// Opens pop `k`, whose balance `minor` is a month's receipts and the part `kept` of it that it does not spend: `w*` months of
    /// those receipts to add to it, minor units. It then carries both, and aims to go on carrying them (RFC 0634).
    pub fn open(&mut self, k: usize, minor: i64, kept: f64) -> i64 {
        let kept = if minor > 0 { kept } else { 0.0 };
        let receipts = (1.0 - kept) * to_numeraire(minor).max(0.0);
        self.target[k] = kept / (1.0 - kept);
        let held = to_minor(self.rule.wstar * receipts);
        self.after[k] = to_minor(kept * to_numeraire(minor)) + held;
        held
    }

    /// Every pop's month: updates its expected income from its balance at E3, of which one-off minor units came this tick as
    /// one-off transfers (ADR 0711), `income` giving both, and returns what `spend` makes of its spending.
    pub fn step(
        &mut self,
        income: impl Fn(usize) -> (i64, i64) + Sync,
        spend: impl Fn(usize, f64) -> f64 + Sync,
    ) -> Vec<f64> {
        let (rule, started, after, target, saving) = (
            self.rule,
            self.started,
            &self.after,
            &self.target,
            &self.saving,
        );
        (self.expected.par_iter_mut().zip(&mut self.saved))
            .enumerate()
            .map(|(k, (expected, saved))| {
                let (minor, one_off) = income(k);
                let b = to_numeraire(minor);
                let receipts = i128::from(minor) - i128::from(after[k]);
                let y = to_numeraire_wide(receipts);
                let regular = to_numeraire_wide(receipts - i128::from(one_off));
                *expected = if started {
                    *expected + rule.g * (regular - *expected)
                } else {
                    regular
                };
                let after = to_numeraire(after[k]);
                // the pop's own target
                let rule = Rule {
                    wstar: rule.wstar + target[k],
                    ..rule
                };
                if saving[k] == 0.0 && *saved == 0 {
                    return spend(k, rule.spend(b, y, after, *expected));
                }
                let held = to_numeraire(*saved);
                let wants = rule.wants(b - held, y, after - held, *expected);
                let (without, with) = (
                    wants.clamp(0.0, b.max(0.0)),
                    (wants - saving[k]).clamp(0.0, b.max(0.0)),
                );
                *saved += to_minor(without - with);
                spend(k, with)
            })
            .collect()
    }

    /// A month of `borrowed` by the government of pop `k`, its share, numeraire: what the pop saves of it closes
    /// [`DEBT_SAVING_SPEED`] of its gap to [`DEBT_SAVING`] of it.
    pub fn save_for_debt(&mut self, k: usize, borrowed: f64) {
        self.saving[k] += DEBT_SAVING_SPEED * (DEBT_SAVING * borrowed - self.saving[k]);
    }

    /// Writes the snapshot section: tag, rule, carried balances, expected incomes, started flag.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        let Rule {
            a1,
            lambda,
            g,
            wstar,
        } = self.rule;
        e.f64s(&[a1, lambda, g, wstar]);
        e.i64s(&self.after);
        e.f64s(&self.expected);
        e.f64s(&self.target);
        e.f64s(&self.saving);
        e.i64s(&self.saved);
        e.bools(&[self.started]);
    }

    /// Reads the section `encode` writes.
    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("consumption section tag".into()));
        }
        let p = d.f64s()?;
        let [a1, lambda, g, wstar] = p[..] else {
            return Err(DecodeError(format!(
                "consumption rule: {} entries, want 4",
                p.len()
            )));
        };
        let rule = Rule {
            a1,
            lambda,
            g,
            wstar,
        };
        if !rule.is_valid() {
            return Err(DecodeError(format!(
                "consumption rule out of range: {rule:?}"
            )));
        }
        let after = d.i64s()?;
        let expected = d.f64s()?;
        let target = d.f64s()?;
        let saving = d.f64s()?;
        let saved = d.i64s()?;
        let started = match d.bools()?[..] {
            [s] => s,
            _ => return Err(DecodeError("consumption started flag".into())),
        };
        let lengths = [expected.len(), target.len(), saving.len(), saved.len()];
        if lengths != [after.len(); 4] {
            return Err(DecodeError(format!(
                "consumption pops: {} balances, {lengths:?} expectations and savings",
                after.len()
            )));
        }
        Ok(Consumption {
            rule,
            after,
            expected,
            target,
            saving,
            saved,
            started,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monthly spending out of a one-off unit transfer at month 0 that bypasses `ye`, with no
    /// other income.
    fn response(rule: Rule, months: usize) -> Vec<f64> {
        let (mut a, mut out) = (0.0, Vec::with_capacity(months));
        for t in 0..months {
            let y = if t == 0 { 1.0 } else { 0.0 };
            let c = rule.spend(a + y, y, a, 0.0);
            a += y - c;
            out.push(c);
        }
        out
    }

    /// Annual sums averaged over 12 uniform arrival months (Fagereng, Holm and Natvik 2021).
    fn annual(c: &[f64], years: usize) -> Vec<f64> {
        (0..years)
            .map(|k| {
                (0..12)
                    .map(|s| {
                        let lo = (12 * k).saturating_sub(s);
                        let hi = 12 * k + 12 - s;
                        c[lo..hi].iter().sum::<f64>() / 12.0
                    })
                    .sum()
            })
            .collect()
    }

    #[test]
    fn the_spend_all_point_spends_the_balance_bit_for_bit() {
        for (b, y, a, ye) in [
            (10.3, 7.1, 3.2, 5.9),
            (1e9, -4.0, 1e9 + 4.0, 0.3),
            (0.0, 0.0, 0.0, 0.0),
        ] {
            assert_eq!(SPEND_ALL.spend(b, y, a, ye).to_bits(), b.to_bits());
        }
    }

    #[test]
    fn a_transfer_is_spent_on_the_closed_form_of_rfc_0480() {
        let rule = LITERATURE;
        let c = response(rule, 600);
        assert!((c[0] - rule.a1).abs() < 1e-12);
        for (t, &ct) in c.iter().enumerate().skip(1).take(120) {
            let want = rule.lambda * (1.0 - rule.a1) * (1.0 - rule.lambda).powi(t as i32 - 1);
            assert!((ct - want).abs() < 1e-12, "month {t}: {ct} vs {want}");
        }
        assert!((c.iter().sum::<f64>() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_literature_start_matches_the_target_impcs() {
        let got = annual(&response(LITERATURE, 120), 5);
        for (g, want) in got.iter().zip([0.503, 0.173, 0.113, 0.074, 0.048]) {
            assert!((g - want).abs() < 0.005, "{got:?}");
        }
    }

    #[test]
    fn the_balance_converges_to_the_target_ratio() {
        let rule = Rule {
            wstar: 6.0,
            ..LITERATURE
        };
        let mut c = Consumption::new(rule, 1);
        let income = 1_000_000i64;
        let mut balance = 0i64;
        for _ in 0..2_000 {
            balance += income;
            let spend = c.step(|_| (balance, 0), |_, x| x)[0];
            balance -= (spend * crate::world::MINOR_PER_UNIT).round() as i64;
            c.after[0] = balance;
            c.started = true;
        }
        let ye = c.expected[0];
        assert!((ye - to_numeraire(income)).abs() < 1e-9 * ye);
        assert!(
            (to_numeraire(balance) / ye - 6.0).abs() < 1e-3,
            "{}",
            to_numeraire(balance) / ye
        );
    }

    /// RFC 0481 test 1: a one-off transfer is spent `a1` at impact and leaves `ye` where the
    /// run without it has it; counted as regular, it is spent `a1 + g (1 - a1 - lambda w*)`.
    #[test]
    fn a_one_off_transfer_is_spent_a1_at_impact_and_leaves_expected_income() {
        let rule = Rule {
            wstar: 6.0,
            ..LITERATURE
        };
        let mut c = Consumption::new(rule, 1);
        let income = 1_000_000i64;
        let mut balance = 0i64;
        for _ in 0..24 {
            balance += income;
            let spend = c.step(|_| (balance, 0), |_, x| x)[0];
            balance -= (spend * crate::world::MINOR_PER_UNIT).round() as i64;
            c.after[0] = balance;
            c.started = true;
        }
        let o = crate::world::MINOR_PER_UNIT as i64;
        // the month's spending and expected income with `extra` received, `one_off` of it one-off
        let month = |extra: i64, one_off: i64| {
            let mut c = c.clone();
            let spend = c.step(|_| (balance + income + extra, one_off), |_, x| x)[0];
            (spend, c.expected[0])
        };
        let (base, ye) = month(0, 0);
        let (paid, ye_paid) = month(o, o);
        assert_eq!(ye_paid.to_bits(), ye.to_bits());
        assert!((paid - base - rule.a1).abs() < 1e-12, "{}", paid - base);
        let (regular, _) = month(o, 0);
        let want = rule.a1 + rule.g * (1.0 - rule.a1 - rule.lambda * rule.wstar);
        assert!((regular - base - want).abs() < 1e-12, "{}", regular - base);
    }

    /// RFC 0623: of a deficit that starts and stays, households save 19% in the first year and 41% in the end. A surplus
    /// of the same size takes what they saved back out.
    #[test]
    fn households_save_the_estimated_part_of_a_deficit() {
        let (income, deficit) = (1_000_000_000i64, 10_000_000i64);
        let rule = Rule {
            wstar: 0.0,
            ..LITERATURE
        };
        let mut c = Consumption::new(rule, 1);
        let mut balance = 0i64;
        let mut month = |c: &mut Consumption, deficit: i64| {
            let before = c.saved[0];
            c.save_for_debt(0, to_numeraire(deficit));
            // what the deficit pays goes to others, so this pop's income stands
            balance += income;
            balance -= to_minor(c.step(|_| (balance, 0), |_, x| x)[0]);
            c.after[0] = balance;
            c.started = true;
            (c.saved[0] - before) as f64 / 10_000_000.0
        };
        let saved: Vec<f64> = (0..120).map(|_| month(&mut c, deficit)).collect();
        let year = saved[..12].iter().sum::<f64>() / 12.0;
        assert!((year - 0.19).abs() < 0.02, "{year}");
        assert!((saved[119] - DEBT_SAVING).abs() < 1e-3, "{}", saved[119]);
        let most = c.saved[0];
        assert!(most > 0);
        for _ in 0..240 {
            month(&mut c, -deficit);
        }
        // a pop with nothing left to draw on cannot spend more than it is paid
        assert!(c.saved[0].abs() < most / 50, "{} of {most}", c.saved[0]);
    }

    /// RFC 0634: a pop opens with `w*` months of its receipts on top of what it does not spend of them, and on a steady income keeps
    /// both for good.
    #[test]
    fn what_a_pop_opens_with_beyond_a_months_spending_stays() {
        let (income, kept) = (3_000_000_000i64, 0.25);
        let mut c = Consumption::new(LITERATURE, 1);
        let mut balance = 4_000_000_000i64;
        let held = c.open(0, balance, kept);
        assert_eq!(held, (LITERATURE.wstar * income as f64) as i64);
        balance += held;
        for month in 0..240 {
            let spend = to_minor(c.step(|_| (balance, 0), |_, x| x)[0]);
            assert!((spend - income).abs() <= 1, "month {month}: {spend}");
            balance += income - spend;
            c.after[0] = balance - income;
            c.started = true;
        }
        // a pop in debt opens with nothing
        assert_eq!(c.open(0, -5, kept), 0);
    }

    #[test]
    fn a_section_round_trips() {
        let mut c = Consumption::new(LITERATURE, 3);
        c.after = vec![1, -2, 3];
        c.expected = vec![0.5, 0.25, 0.125];
        c.target = vec![0.0, 0.25, 6.0];
        c.saving = vec![0.0, -1.5, 2.5];
        c.saved = vec![4, -5, 6];
        c.started = true;
        let mut e = Encoder::default();
        c.encode(&mut e);
        let bytes = e.into_bytes();
        let mut d = Decoder::new(&bytes);
        let back = Consumption::decode(&mut d).unwrap();
        d.finish().unwrap();
        assert_eq!(back, c);
    }
}
