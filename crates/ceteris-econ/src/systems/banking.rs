//! Banks inside E4 (DESIGN 9.11, RFC 0589): interest before enterprises pay out, then losses, capital
//! and dividends once their overdrafts are known.

use super::*;
use crate::banks::{ADJUSTMENT, N_ARCHETYPE};
use crate::world::INTEREST;

/// What one country's banks earned and pay out this tick, by archetype.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Month {
    /// Capital when the tick opened.
    opening: [i128; N_ARCHETYPE],
    /// What the country's banks pay depositors and spend on running, for its profit pool.
    pub(super) outlay: i128,
}

/// A yearly amount `x rate` over a month, minor units.
fn monthly(x: i128, rate: f64) -> i128 {
    (x as f64 * rate / 12.0).round_ties_even() as i128
}

/// Every enterprise of a country with a book pays a month's interest on its term loan and its overdraft, at
/// the archetypes' rates of 2000 moved by the policy rate's change since the book opened, with last
/// month's premium for the capital a bank lacks. An enterprise short
/// of cash borrows the interest. What it cannot repay, its overdraft beyond its loss cap, earns the
/// bank nothing (nonaccrual). Empty with banks off.
pub(super) fn charge_interest<T: Real>(w: &mut EconWorld<T>) -> Vec<Month> {
    let Some(banks) = &mut w.banks else {
        return Vec::new();
    };
    assert!(!T::TANGENTS, "banks carry no tangents (lift rejects them)");
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let unit = w.currencies.as_ref().map(|c| c.unit.as_slice());
    let mut months = vec![Month::default(); banks.books.len()];
    let mut rate = vec![[0.0; N_ARCHETYPE]; banks.books.len()];
    for (c, book) in banks.books.iter_mut().enumerate() {
        let Some(book) = book else { continue };
        let policy = w.monetary.as_ref().map_or(0.0, |m| m.rates[c]);
        let moved = policy - *book.base_rate.get_or_insert(policy);
        // what each archetype earns on one unit of the country's loans
        rate[c] = std::array::from_fn(|a| {
            let t = &book.terms[a];
            t.share * (t.loan_rate + moved + book.premium[a]).max(0.0)
        });
        months[c].opening = book.equity;
    }
    let mut earned = vec![0i128; banks.books.len()];
    for (e, &loan) in banks.loans.iter().enumerate() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        if banks.books[c].is_none() {
            continue;
        }
        let ent = lay.accounts.enterprise[e];
        let overdraft = -w.ledger.money(ent).min(0);
        let cap = loss_cap(lay.ent_loss_cap[e], unit.map_or(1.0, |u| u[c]));
        let sound = i128::from(loan) + i128::from(overdraft.min(cap));
        let due = monthly(sound, rate[c].iter().sum());
        pay(
            &mut w.ledger,
            INTEREST,
            ent,
            banks.account[c],
            to_payment(due),
        );
        earned[c] += due;
    }
    let mut parts = Vec::new();
    for ((book, rate), earned) in banks.books.iter_mut().zip(&rate).zip(earned) {
        let Some(book) = book else { continue };
        split(earned, rate.iter().copied(), &mut parts);
        for (equity, &part) in book.equity.iter_mut().zip(&parts) {
            *equity += i128::from(part);
        }
    }
    months
}

fn to_payment(x: i128) -> i64 {
    i64::try_from(x)
        .unwrap_or_else(|_| overflow("ledger overflow: a bank's payment beyond i64".into()))
}

/// Each bank's month after its country's enterprises have paid out. It sets aside its funding and running costs
/// ([`Month::outlay`], paid once the profit pool has paid its tax). It writes off the overdrafts beyond their
/// owners' limited liability, `Layout::ent_loss_cap`, as far as its capital stays at the minimum, and rolls the rest over
/// (ADR 0368). It pays the pool what leaves its capital [`ADJUSTMENT`] a year closer to its target, and
/// nothing below the minimum. What it still lacks sets next month's premium on its loans (RFC 0591).
pub(super) fn settle_banks<T: Real>(w: &mut EconWorld<T>, months: &mut [Month]) {
    let Some(banks) = &mut w.banks else { return };
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let unit = w.currencies.as_ref().map(|c| c.unit.as_slice());
    let nc = inp.n_countries();
    let mut overdrafts = vec![0i128; nc];
    let mut holders: Vec<Vec<(AccountId, i64)>> = vec![Vec::new(); nc];
    for (e, &ent) in lay.accounts.enterprise.iter().enumerate() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        let owed = -w.ledger.money(ent).min(0);
        overdrafts[c] += i128::from(owed);
        let cap = loss_cap(lay.ent_loss_cap[e], unit.map_or(1.0, |u| u[c]));
        if owed > cap {
            holders[c].push((ent, owed - cap));
        }
    }
    let gain = 1.0 - libm::pow(1.0 - ADJUSTMENT, 1.0 / 12.0);
    let mut parts = Vec::new();
    for (c, book) in banks.books.iter_mut().enumerate() {
        let Some(book) = book else { continue };
        let policy = w.monetary.as_ref().map_or(0.0, |m| m.rates[c]);
        let moved = policy - book.base_rate.expect("interest came first");
        let shares = book.terms.map(|t| t.share);
        split(overdrafts[c], shares.into_iter(), &mut parts);
        let lent: [i128; N_ARCHETYPE] = std::array::from_fn(|a| i128::from(parts[a]));
        let bad: i128 = holders[c].iter().map(|&(_, x)| i128::from(x)).sum();
        split(bad, shares.into_iter(), &mut parts);
        let (mut written_off, mut dividend) = (0i128, 0i128);
        for a in 0..N_ARCHETYPE {
            let t = book.terms[a];
            let mut assets = book.loans[a] + lent[a];
            let outlay = monthly(book.deposits[a], (t.funding_rate + moved).max(0.0))
                + monthly(assets, t.cost_rate);
            months[c].outlay += outlay;
            let mut capital = book.equity[a] - outlay;
            let bad = i128::from(parts[a]);
            let loss = bad.min(book.room(capital, assets));
            book.zombie[a] = if bad > 0 {
                1.0 - loss as f64 / bad as f64
            } else {
                0.0
            };
            (capital, assets) = (capital - loss, assets - loss);
            written_off += loss;
            let opening = months[c].opening[a];
            let target = t.capital * assets as f64;
            let kept = opening + (gain * (target - opening as f64)).round_ties_even() as i128;
            let paid = (capital - kept).min(book.room(capital, assets)).max(0);
            dividend += paid;
            book.equity[a] = capital - paid;
            book.premium[a] = book.shortfall_premium(a, lent[a] - loss);
        }
        let account = banks.account[c];
        let weights: Vec<i64> = holders[c].iter().map(|&(_, x)| x).collect();
        largest_remainder(written_off, &weights, &mut parts);
        for (&(ent, _), &part) in holders[c].iter().zip(&parts) {
            pay(&mut w.ledger, WRITE_OFF, account, ent, part);
        }
        let pool = lay.accounts.dividend[c];
        pay(&mut w.ledger, DIVIDEND, account, pool, to_payment(dividend));
    }
}

/// Pays each country's [`Month::outlay`] into its profit pool, which hands it to its households.
pub(super) fn pay_depositors<T: Real>(w: &mut EconWorld<T>, months: &[Month]) {
    let Some(banks) = &w.banks else { return };
    for (c, month) in months.iter().enumerate() {
        let pool = w.layout.accounts.dividend[c];
        let outlay = to_payment(month.outlay);
        pay(&mut w.ledger, INTEREST, banks.account[c], pool, outlay);
    }
}
