//! Banks inside E4 (DESIGN 9.11, RFC 0589): interest before enterprises pay out, then losses, capital
//! and dividends once their overdrafts are known. Lending for investment is part of system 234 (RFC 0597).

use super::*;
use crate::banks::{
    ADJUSTMENT, Banks, Book, CHARGE_OFFS, CREDIT_INVESTMENT, DEBT_ADJUSTMENT, DEBT_PRICE,
    DEBT_RATE, HOME_BORROWING, HOME_CASH, HOME_LIMIT, HOME_LOSSES, HOME_RATE, HOME_RATE_SPEED,
    HOME_RENEWAL, HOME_WEIGHT, LOSS_GIVEN_DEFAULT, N_ARCHETYPE, RESCUE_MONTHS, RUN_CHANCE,
    RUN_KIND, RUN_SIZE,
};
use crate::world::{DEPOSIT, INTEREST, LOAN, RESCUE};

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
/// bank nothing (nonaccrual). Households owe the same rates on their mortgages, which they pay once they have their
/// income ([`pay_mortgages`]). Empty with banks off.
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
        let shares = book.shares();
        rate[c] = std::array::from_fn(|a| {
            let t = &book.terms[a];
            shares[a] * (t.loan_rate + moved + book.premium[a]).max(0.0)
        });
        months[c].opening = book.equity;
    }
    let mut earned = vec![0i128; banks.books.len()];
    let (loans, books, account) = (&banks.loans, &banks.books, &banks.account);
    let no_columns = std::iter::repeat(());
    let paid = in_blocks(&mut w.ledger, lay, no_columns, |provinces, (), ledger| {
        let pay = |i: usize| {
            let c = inp.country_of(i);
            if books[c].is_none() {
                return 0;
            }
            let (rate, unit) = (rate[c].iter().sum(), unit.map_or(1.0, |u| u[c]));
            let mut earned = 0;
            for e in lay.enterprises(i) {
                let ent = lay.accounts.enterprise[e];
                let overdraft = -ledger.money_wide(ent).min(0);
                let cap = i128::from(loss_cap(lay.ent_loss_cap[e], unit));
                let due = monthly(i128::from(loans[e]) + overdraft.min(cap), rate);
                ledger.settle(INTEREST, ent, account[c], to_payment(due));
                earned += due;
            }
            earned
        };
        provinces.map(pay).collect::<Vec<i128>>()
    });
    for (i, paid) in paid.into_iter().flatten().enumerate() {
        earned[inp.country_of(i)] += paid;
    }
    w.scratch.mortgage_due.clear();
    for (i, &debt) in banks.homes.debt.iter().enumerate() {
        let c = inp.country_of(i);
        let due = monthly(i128::from(debt), rate[c].iter().sum());
        w.scratch.mortgage_due.push(to_payment(due));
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
/// (ADR 0368). The firms that such an overdraft closes hold its part of their enterprise's debt; of their term loans the
/// bank loses [`LOSS_GIVEN_DEFAULT`] along with it, and those who buy their assets take over the rest (RFC 0600). On the
/// other firms' term loans it loses [`CHARGE_OFFS`] a year, more or less as more or fewer of them close (RFC 0603), and on mortgages
/// [`HOME_LOSSES`] a year per unit that homes are worth less than when the loans were made (RFC 0612). It pays the pool what leaves its capital [`ADJUSTMENT`] a year closer to its target, and
/// nothing below the minimum. With the fiscal system on, a bank that has rolled loans over for [`RESCUE_MONTHS`] gets from its
/// government the capital to write them all off (RFC 0599). What it still lacks sets next month's premium on its loans (RFC 0591).
pub(super) fn settle_banks<T: Real>(w: &mut EconWorld<T>, months: &mut [Month]) {
    let Some(banks) = &mut w.banks else { return };
    let lay = &*w.layout;
    let unit = w.currencies.as_ref().map(|c| c.unit.as_slice());
    w.scratch.lost_loans.clear();
    w.scratch.lost_loans.resize(banks.loans.len(), 0);
    w.scratch.weak_banks.clear();
    let gain = 1.0 - libm::pow(1.0 - ADJUSTMENT, 1.0 / 12.0);
    let (firms, account, loans) = (w.firms.as_ref(), &banks.account, &banks.loans);
    let (homes, monetary, fiscal) = (&banks.homes, w.monetary.as_ref(), w.fiscal.is_some());
    let columns = banks.books.iter_mut().zip(months.iter_mut());
    let done = in_countries(&mut w.ledger, lay, columns, |c, (book, month), ledger| {
        let mut done = Settled::default();
        let Some(book) = book else { return done };
        let own = || lay.country_provinces[c].iter().map(|&i| i as usize);
        let mut overdrafts = 0i128;
        // enterprise, bad overdraft, and what is lost with it on the term loan
        let mut holders: Vec<(usize, i64, i64)> = Vec::new();
        for e in own().flat_map(|i| lay.enterprises(i)) {
            let owed = to_payment(-ledger.money_wide(lay.accounts.enterprise[e]).min(0));
            let cap = loss_cap(lay.ent_loss_cap[e], unit.map_or(1.0, |u| u[c]));
            let (bad, loan) = ((owed - cap).max(0), loans[e] as f64);
            let closing = if bad > 0 {
                bad as f64 / (owed as f64 + loan)
            } else {
                0.0
            };
            let closures = firms.map_or(1.0, |f| f.cells[e].closures);
            let ordinary = (CHARGE_OFFS / 12.0 * closures).min(1.0) * (1.0 - closing);
            let lost = ((LOSS_GIVEN_DEFAULT * closing + ordinary) * loan) as i64;
            overdrafts += i128::from(owed);
            if bad > 0 || lost > 0 {
                holders.push((e, bad, lost));
            }
        }
        // province, and what is lost on its mortgages
        let on_mortgages: Vec<(usize, i64)> = own()
            .filter_map(|i| {
                let (&debt, &fall) = homes.debt.get(i).zip(homes.fall.get(i))?;
                Some((
                    i,
                    ((HOME_LOSSES / 12.0 * fall).min(1.0) * debt as f64) as i64,
                ))
            })
            .filter(|&(_, lost)| lost > 0)
            .collect();
        let mut parts = Vec::new();
        let policy = monetary.map_or(0.0, |m| m.rates[c]);
        let moved = policy - book.base_rate.expect("interest came first");
        let shares = book.shares();
        split(overdrafts, shares.into_iter(), &mut parts);
        let lent: [i128; N_ARCHETYPE] = std::array::from_fn(|a| i128::from(parts[a]));
        let on_homes: i128 = on_mortgages.iter().map(|&(_, x)| i128::from(x)).sum();
        let bad: i128 = on_homes
            + (holders.iter())
                .map(|&(_, x, y)| i128::from(x) + i128::from(y))
                .sum::<i128>();
        // the weight of the bad loans in the banks' risk-weighted assets
        let weight = if on_homes > 0 {
            1.0 - (1.0 - HOME_WEIGHT) * (on_homes as f64 / bad as f64)
        } else {
            1.0
        };
        split(bad, shares.into_iter(), &mut parts);
        let (mut losses, mut dividend, mut rescued) = ([0i128; N_ARCHETYPE], 0i128, 0i128);
        let rescues = fiscal && !lay.country_pops[c].is_empty();
        for a in 0..N_ARCHETYPE {
            let t = book.terms[a];
            let mut assets = book.assets(a, lent[a]);
            let outlay = monthly(book.deposits[a].max(0), (t.funding_rate + moved).max(0.0))
                + monthly(book.loans[a] + lent[a] + book.mortgages[a], t.cost_rate);
            month.outlay += outlay;
            let mut capital = book.equity[a] - outlay;
            let bad = i128::from(parts[a]);
            let mut loss = bad.min(book.room(capital, assets, weight));
            if loss < bad && book.rolling[a] >= RESCUE_MONTHS && rescues {
                let added = Book::rescue(capital, assets, bad, weight);
                capital += added;
                rescued += added;
                loss = bad;
            }
            book.zombie[a] = if bad > 0 {
                1.0 - loss as f64 / bad as f64
            } else {
                0.0
            };
            book.rolling[a] = if loss < bad { book.rolling[a] + 1 } else { 0 };
            let relief = (loss as f64 * (1.0 - weight)).round_ties_even() as i128;
            (capital, assets) = (capital - loss, assets - loss + relief);
            losses[a] = loss;
            let opening = month.opening[a];
            let target = book.target(a) * assets as f64;
            let kept = opening + (gain * (target - opening as f64)).round_ties_even() as i128;
            let paid = (capital - kept).min(book.room(capital, assets, 1.0)).max(0);
            dividend += paid;
            book.equity[a] = capital - paid;
            book.premium[a] = book.shortfall_premium(a, assets - book.assets(a, 0));
            if book.is_weak(a, assets, bad - loss) {
                done.weak.push((c, a));
            }
        }
        let (bank, gov) = (account[c], lay.accounts.government[c]);
        ledger.settle(RESCUE, gov, bank, to_payment(rescued));
        let weights: Vec<i64> = (holders.iter().map(|&(_, x, y)| x + y))
            .chain(on_mortgages.iter().map(|&(_, x)| x))
            .collect();
        largest_remainder(losses.iter().sum::<i128>(), &weights, &mut parts);
        let (firms, households) = parts.split_at(holders.len());
        done.homes = (on_mortgages.iter().zip(households))
            .map(|(&(i, _), &part)| (i, part))
            .collect();
        for (&(e, x, y), &part) in holders.iter().zip(firms) {
            let on_loan = (part as f64 * (y as f64 / (x + y) as f64)) as i64;
            let ent = lay.accounts.enterprise[e];
            ledger.settle(WRITE_OFF, bank, ent, part - on_loan);
            done.loans.push((e, on_loan));
        }
        let lost = |x: &[(usize, i64)]| x.iter().map(|&(_, x)| i128::from(x)).sum();
        take_from(&mut book.loans, lost(&done.loans), &losses);
        take_from(&mut book.mortgages, lost(&done.homes), &losses);
        let pool = lay.accounts.dividend[c];
        ledger.settle(DIVIDEND, bank, pool, to_payment(dividend));
        done
    });
    for done in done {
        w.scratch.weak_banks.extend(done.weak);
        for (i, lost) in done.homes {
            banks.homes.debt[i] -= lost;
        }
        for (e, lost) in done.loans {
            banks.loans[e] -= lost;
            w.scratch.lost_loans[e] = lost;
        }
    }
}

/// What a country's banks lose in [`settle_banks`].
#[derive(Default)]
struct Settled {
    /// Country and archetype of those found weak.
    weak: Vec<(usize, usize)>,
    /// Province, and what is lost on its mortgages.
    homes: Vec<(usize, i64)>,
    /// Enterprise, and what is lost on its term loan.
    loans: Vec<(usize, i64)>,
}

/// Takes `total` off what each archetype holds of one kind of loan, in proportion to `by` as far as it holds that much. The rest
/// comes off the others in proportion to what they still hold, since losses follow all of an archetype's loans.
pub(crate) fn take_from(held: &mut [i128; N_ARCHETYPE], total: i128, by: &[i128; N_ARCHETYPE]) {
    let mut parts = Vec::new();
    split(total, by.iter().map(|&x| x as f64), &mut parts);
    let mut left = 0;
    for (held, &part) in held.iter_mut().zip(&parts) {
        let part = i128::from(part);
        let taken = part.min((*held).max(0));
        *held -= taken;
        left += part - taken;
    }
    if left > 0 {
        largest_remainder(left, &held.map(|x| to_payment(x.max(0))), &mut parts);
        for (held, &part) in held.iter_mut().zip(&parts) {
            *held -= i128::from(part);
        }
    }
}

/// Runs on banks (RFC 0608), before the month's lending: of the banks that E4 found weak ([`crate::banks::Book::is_weak`]), each
/// is run with the monthly part of [`RUN_CHANCE`], one draw a country. Its depositors take out [`RUN_SIZE`] of the
/// deposits that fund loans to enterprises, not of the long-term funding of mortgages, and keep the central bank's money
/// instead, which the central bank lends to the bank. No ledger account moves: the
/// households' claim is on the central bank and the central bank's on the bank, as [`crate::sfc`] shows.
pub(super) fn bank_runs(w: &mut EconWorld, ctx: &Ctx) {
    let Some(banks) = &mut w.banks else { return };
    let chance = 1.0 - libm::pow(1.0 - RUN_CHANCE, 1.0 / 12.0);
    for (c, a) in std::mem::take(&mut w.scratch.weak_banks) {
        // the same draw for every bank of the country: a panic hits all that are weak
        if ctx.stream(RUN_KIND, EntityId(c as u32)).uniform() >= chance {
            continue;
        }
        let book = banks.books[c].as_mut().expect("only a bank is weak");
        let deposits = (book.deposits[a] - book.mortgages[a]).max(0);
        book.withdrawn[a] = (deposits as f64 * RUN_SIZE).round_ties_even() as i128;
        w.events.push(Event {
            tick: ctx.tick,
            system: ctx.system,
            kind: crate::events::BANK_RUN,
            subject: EntityId(c as u32),
            value: a as f64,
        });
    }
}

/// Lending for investment (RFC 0597), at the end of system 234 with capital and banks on; `worth` is the value of
/// each enterprise's capital and `spent` of the work it put in place this month, numeraire. An enterprise borrows or repays
/// [`DEBT_ADJUSTMENT`] a year of the gap between its term loan and its leverage of the first month times `worth`, less
/// what its banks' premium takes off, with risk appetite's on top ([`DEBT_PRICE`], RFCs 0615 and 0620), and what a rise of the
/// real policy rate does ([`DEBT_RATE`], RFC 0628). New
/// loans stop where the banks' capital does ([`crate::banks::Book::lend`]), in proportion to what each asked for. The country's
/// pops deposit what the loans grow by beyond the money the banks hold idle, out of their own money and in proportion to it, and
/// get back what the loans shrink by and what the banks hold idle, by population, so lending makes no money. What an enterprise is overdrawn by after its month, up to `spent`, is investment nobody covered
/// ([`crate::banks::Banks::uncovered`]).
pub(super) fn lend_for_investment(w: &mut EconWorld, worth: &[f64], spent: &[f64]) {
    if w.banks.is_none() {
        return;
    }
    let real_rate = super::policy::real_policy_rate(w);
    let Some(banks) = &mut w.banks else { return };
    let (inp, acc) = (&*w.inputs, &w.layout.accounts);
    let first = banks.leverage.is_empty();
    if first {
        banks.real_rate.clone_from(&real_rate);
        banks.leverage = (banks.loans.iter().zip(worth))
            .map(|(&l, &v)| if v > 0.0 { to_numeraire(l) / v } else { 0.0 })
            .collect();
        for x in [
            &mut banks.uncovered,
            &mut banks.withheld,
            &mut banks.squeeze,
        ] {
            *x = vec![0; banks.loans.len()];
        }
    }
    // the capital that each enterprise borrows against at the real policy rate
    let dearer: Vec<f64> = (real_rate.iter().zip(&banks.real_rate))
        .map(|(now, first)| libm::exp(-DEBT_RATE * (now - first)))
        .collect();
    let worth: Vec<f64> = (worth.par_iter().zip(&inp.enterprises.province))
        .with_min_len(1024)
        .map(|(v, &i)| v * dearer[inp.country_of(i as usize)])
        .collect();
    // what each enterprise owed, and the part of its debt target that its banks' premium leaves
    let owed = if first {
        Vec::new()
    } else {
        banks.loans.clone()
    };
    let kept: Vec<f64> = (banks.books.iter())
        .map(|b| b.as_ref().map_or(0.0, |b| b.loan_premium()))
        .enumerate()
        .map(|(c, premium)| premium + w.risk.as_ref().map_or(0.0, |r| r.premium(c)))
        .map(|premium| libm::exp(-DEBT_PRICE * premium))
        .collect();
    let gain = 1.0 - libm::pow(1.0 - DEBT_ADJUSTMENT, 1.0 / 12.0);
    let mut repaid = vec![0i128; inp.n_countries()];
    let mut overdrafts = repaid.clone();
    let called: Vec<i128> = (banks.books.iter())
        .map(|b| b.as_ref().map_or(0, |b| b.called().iter().sum()))
        .collect();
    let lay = &*w.layout;
    // the loans that mature and are not renewed, in proportion to what each enterprise owes (RFC 0608)
    if called.iter().any(|&x| x > 0) {
        let (loans, account) = (&banks.loans, &banks.account);
        let due = called.iter().copied();
        let repaid = in_countries(&mut w.ledger, lay, due, |c, due, ledger| {
            let (mut mine, mut parts) = (Vec::new(), Vec::new());
            if due > 0 {
                let provinces = lay.country_provinces[c].iter();
                mine.extend(provinces.flat_map(|&i| lay.enterprises(i as usize)));
                let owed: Vec<i64> = mine.iter().map(|&e| loans[e]).collect();
                largest_remainder(due, &owed, &mut parts);
                for (&e, &part) in mine.iter().zip(&parts) {
                    ledger.settle(LOAN, acc.enterprise[e], account[c], part);
                }
            }
            (mine, parts)
        });
        for (e, part) in repaid
            .into_iter()
            .flat_map(|(mine, parts)| mine.into_iter().zip(parts))
        {
            banks.loans[e] -= part;
        }
    }
    let sizes = || blocks(inp.n_provinces()).map(|r| enterprises_in(lay, &r).len());
    let columns = (split_runs(&mut banks.loans, sizes()).into_iter())
        .zip(split_runs(&mut banks.uncovered, sizes()));
    let (books, account, leverage) = (&banks.books, &banks.account, &banks.leverage);
    let (profit, kept_back) = (&w.profit, w.payouts.as_ref().map(|p| &p.kept));
    let done = in_blocks(&mut w.ledger, lay, columns, |provinces, columns, ledger| {
        let (loans, uncovered) = columns;
        let first_of = lay.enterprises(provinces.start).start;
        // those who borrow, and per province where they end, what is repaid and overdrawn
        let (mut asks, mut sums) = (Vec::new(), Vec::with_capacity(provinces.len()));
        for i in provinces {
            let c = inp.country_of(i);
            let (mut repaid, mut overdrawn) = (0i128, 0i128);
            for e in lay.enterprises(i).filter(|_| books[c].is_some()) {
                let (ent, loan) = (acc.enterprise[e], &mut loans[e - first_of]);
                uncovered[e - first_of] += to_minor((-profit[e]).clamp(0.0, spent[e]));
                if !first {
                    let target = most(kept[c] * leverage[e] * worth[e]);
                    let step = to_minor(gain * (target - to_numeraire(*loan)))
                        - kept_back.map_or(0, |k| k[e]);
                    let step = step.max(-*loan);
                    if step > 0 {
                        asks.push((e, step));
                    } else {
                        ledger.settle(LOAN, ent, account[c], -step);
                        *loan += step;
                        repaid += i128::from(-step);
                    }
                }
                overdrawn += -ledger.money_wide(ent).min(0);
            }
            sums.push((asks.len(), [repaid, overdrawn]));
        }
        (asks, sums)
    });
    let mut askers: Vec<&[(usize, i64)]> = Vec::with_capacity(inp.n_provinces());
    for (asks, sums) in &done {
        let mut from = 0;
        for &(to, [paid, overdrawn]) in sums {
            let c = inp.country_of(askers.len());
            askers.push(&asks[from..to]);
            from = to;
            repaid[c] += paid;
            overdrafts[c] += overdrawn;
        }
    }
    let account = &banks.account;
    let lent = in_countries(&mut w.ledger, lay, &mut banks.books, |c, book, ledger| {
        let Some(book) = book else {
            return (Vec::new(), Vec::new());
        };
        let askers: Vec<(usize, i64)> = (lay.country_provinces[c].iter())
            .flat_map(|&i| askers[i as usize])
            .copied()
            .collect();
        let (pops, bank) = (&lay.country_pops[c], account[c]);
        let held: Vec<i64> = (pops.iter())
            .map(|&k| to_payment(ledger.money_wide(acc.pop[k as usize]).max(0)))
            .collect();
        let savings: i128 = held.iter().map(|&x| i128::from(x)).sum();
        let wanted: i128 = askers.iter().map(|&(_, x)| i128::from(x)).sum();
        let returned = repaid[c] + called[c];
        book.repay(repaid[c], called[c]);
        let (lent, idle) = book.lend(wanted.min(savings + returned), overdrafts[c]);
        let weights: Vec<i64> = askers.iter().map(|&(_, x)| x).collect();
        let (mut loans, mut deposits) = (Vec::new(), Vec::new());
        largest_remainder(lent, &weights, &mut loans);
        for (&(e, _), &part) in askers.iter().zip(&loans) {
            ledger.settle(LOAN, bank, acc.enterprise[e], part);
        }
        let saved = lent - idle - returned;
        if saved >= 0 {
            largest_remainder(saved, &held, &mut deposits);
        } else {
            let people = pops.iter().map(|&k| inp.pops.population[k as usize]);
            split(-saved, people, &mut deposits);
            deposits.iter_mut().for_each(|x| *x = -*x);
        }
        for (&k, &part) in pops.iter().zip(&deposits) {
            let pop = acc.pop[k as usize];
            if part >= 0 {
                ledger.settle(DEPOSIT, pop, bank, part);
            } else {
                ledger.settle(DEPOSIT, bank, pop, -part);
            }
        }
        let new = askers.into_iter().map(|(e, _)| e).zip(loans);
        (new.collect::<Vec<_>>(), deposits)
    });
    for (c, (loans, deposits)) in lent.into_iter().enumerate() {
        for (e, part) in loans {
            banks.loans[e] += part;
        }
        // a pop's saving is neither spending nor income
        if let Some(rule) = &mut w.consumption {
            for (&k, part) in lay.country_pops[c].iter().zip(deposits) {
                rule.after[k as usize] -= part;
            }
        }
    }
    withhold(banks, &owed, &worth, gain);
}

/// The debt `target`, at most a quarter of what the ledger holds in one payment. It is no payment, and its price can be that of goods
/// nobody can get: what is lent is at most what the country's savers hold ([`crate::banks::Book::lend`]).
fn most(target: f64) -> f64 {
    let most = to_numeraire(i64::MAX / 4);
    if target > most { most } else { target }
}

/// What each enterprise's credit fell short by in a month in which its loans went from `owed` to today's, at the end of
/// [`lend_for_investment`] (RFC 0615): the loan it would have had at its banks' usual rates closes `gain` of the gap to the debt
/// it aims for at them.
fn withhold(banks: &mut Banks, owed: &[i64], worth: &[f64], gain: f64) {
    let (leverage, loans) = (&banks.leverage, &banks.loans);
    let terms = (banks.withheld.par_iter_mut()).zip(&mut banks.squeeze);
    (terms.zip(owed).enumerate()).for_each(|(e, ((held, squeeze), &was))| {
        let target = most(leverage[e] * worth[e]);
        let free = was + *held;
        let step = to_minor(gain * (target - to_numeraire(free))).max(-free);
        let withheld = (free + step - loans[e]).max(0);
        *squeeze += withheld - *held;
        *held = withheld;
    });
}

/// The share of its orders each enterprise can go on placing after a quarter in which it put `spent` of work in place, numeraire:
/// it gives up what [`lend_for_investment`] found uncovered, or [`CREDIT_INVESTMENT`] of the credit its banks withheld in
/// the quarter where that is more. As the credit comes back it orders more, twice as much at most. Clears the quarter. 1 with banks off.
pub(super) fn funded(w: &mut EconWorld, spent: &[f64]) -> Vec<f64> {
    let Some(banks) = &mut w.banks else {
        return vec![1.0; spent.len()];
    };
    if banks.uncovered.is_empty() {
        return vec![1.0; spent.len()];
    }
    let quarter = banks.uncovered.iter_mut().zip(&mut banks.squeeze);
    (quarter.zip(spent))
        .map(|((u, x), &s)| {
            let short = to_numeraire(std::mem::take(u));
            let squeeze = CREDIT_INVESTMENT * to_numeraire(std::mem::take(x));
            let cut = if short > 0.0 {
                short.max(squeeze)
            } else {
                squeeze
            };
            if s > 0.0 {
                (1.0 - cut / s).clamp(0.0, 2.0)
            } else {
                1.0
            }
        })
        .collect()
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

/// Every province's households pay the interest on their mortgages out of the month's income, in proportion to it ([`charge_interest`]).
pub(super) fn pay_mortgages<T: Real + Sync>(w: &mut EconWorld<T>) {
    let Some(banks) = &w.banks else { return };
    let (inp, lay, income, due) = (&*w.inputs, &*w.layout, &w.income, &w.scratch.mortgage_due);
    if due.is_empty() {
        return;
    }
    let none = blocks(inp.n_provinces()).map(|_| ());
    in_blocks(&mut w.ledger, lay, none, |provinces, (), ledger| {
        let mut parts = Vec::new();
        for i in provinces {
            let (bank, pops) = (banks.account[inp.country_of(i)], lay.pops(i));
            let income = pops.clone().map(|k| income[k].value().max(0.0));
            split(due[i], income, &mut parts);
            for (k, &part) in pops.zip(&parts) {
                ledger.settle(INTEREST, lay.accounts.pop[k], bank, part);
            }
        }
    });
}

/// A month of the mortgages (RFC 0612), after house prices have moved. `value` is each province's value of its homes over the
/// base's, with consumer prices, and `homes` the homes over the base's. Households close [`HOME_BORROWING`] a year of the gap
/// between what they owe and the debt that the homes carried at the base times `value`. What a
/// country's households borrow comes out of the deposits of all of them, in proportion to the money they hold, as with
/// loans to enterprises ([`lend_for_investment`]), and what they repay goes back to them by population. Under the
/// consumption rule the borrowers spend a loan as they spend income, and the savers spend less only as their wealth falls. Loans are made anew at
/// [`HOME_RENEWAL`] a year, and at the price of the month. Under a limit on what may be lent on a home they are
/// [`HOME_LIMIT`] times the limit smaller (RFC 0613). Households come to owe [`HOME_RATE`] times `dearer` less, each country's real
/// mortgage rate over that of the first month, at [`HOME_RATE_SPEED`] a year (RFC 0638); of that they spend [`HOME_CASH`], and the
/// rest is neither income nor spending (RFC 0643). What households owe falls with the loans in place.
pub(super) fn lend_for_homes(w: &mut EconWorld, value: &[f64], homes: &[f64], dearer: &[f64]) {
    let Some(banks) = &mut w.banks else { return };
    let (inp, acc) = (&*w.inputs, &w.layout.accounts);
    let state = &mut banks.homes;
    if state.debt.is_empty() {
        return;
    }
    if state.ratio.is_empty() {
        state.ratio = (state.debt.iter().zip(value))
            .map(|(&d, v)| to_numeraire(d) / v)
            .collect();
    }
    let monthly = |yearly: f64| 1.0 - libm::pow(1.0 - yearly, 1.0 / 12.0);
    let (gain, renewed) = (monthly(HOME_BORROWING), monthly(HOME_RENEWAL));
    let answered = monthly(HOME_RATE_SPEED);
    let nc = inp.n_countries();
    // per country: the size of the mortgages in place before and now, and of one made now under the limit alone, since
    // fewer loans at a higher rate do not make those in place safer; and what the rate alone makes of those in place
    let mut size = vec![[1.0; 4]; nc];
    for ((size, book), rise) in size.iter_mut().zip(&mut banks.books).zip(dearer) {
        let Some(book) = book else { continue };
        let limited = 1.0 - HOME_LIMIT * book.home_limit;
        let before = book.home_size * libm::exp(book.home_rate);
        book.home_size += renewed * (limited - book.home_size);
        let step = answered * (-HOME_RATE * rise - book.home_rate);
        book.home_rate += step;
        let after = book.home_size * libm::exp(book.home_rate);
        *size = [before, after, limited, libm::exp(step)];
    }
    let lay = &*w.layout;
    let sizes = || blocks(inp.n_provinces()).map(|r| r.len());
    let columns = (split_runs(&mut state.debt, sizes()).into_iter())
        .zip(split_runs(&mut state.pledged, sizes()))
        .zip(split_runs(&mut state.fall, sizes()));
    let (ratio, account, income) = (&state.ratio, &banks.account, &w.income);
    let done = in_blocks(&mut w.ledger, lay, columns, |provinces, columns, ledger| {
        let ((debts, pledged), fall) = columns;
        let (first, mut parts) = (provinces.start, Vec::new());
        let mut month = |i: usize| {
            let at = i - first;
            let c = inp.country_of(i);
            let [before, after, limited, by_rate] = size[c];
            let carried = ratio[i] * value[i];
            let now = to_minor(carried / homes[i]);
            let pledged = &mut pledged[at];
            *pledged +=
                (renewed * (now as f64 * limited - *pledged as f64)).round_ties_even() as i64;
            fall[at] = if *pledged > now {
                1.0 - now as f64 / *pledged as f64
            } else {
                0.0
            };
            let pops = || lay.pops(i);
            let overdrawn = |e| -ledger.money_wide(acc.enterprise[e]).min(0);
            let mut done = HomeLoans {
                overdrawn: lay.enterprises(i).map(overdrawn).sum(),
                ..HomeLoans::default()
            };
            let debt = to_numeraire(debts[at]);
            let step = to_minor(gain * (carried * before - debt) + debt * (after / before - 1.0));
            // what the rate moves of the loans to buy homes, which pass from the buyer to the seller
            let moved = (1.0 - HOME_CASH) * debt * (by_rate - 1.0);
            let earned = pops().map(|k| income[k].max(0.0));
            split(i128::from(to_minor(moved)), earned, &mut done.moved);
            if step > 0 {
                done.asked = step;
            } else if step < 0 {
                let held: Vec<i64> = pops()
                    .map(|k| to_payment(ledger.money_wide(acc.pop[k]).max(0)))
                    .collect();
                let most: i128 = held.iter().map(|&x| i128::from(x)).sum();
                let part = i128::from(-step).min(i128::from(debts[at])).min(most);
                largest_remainder(part, &held, &mut parts);
                for (k, &x) in pops().zip(&parts) {
                    ledger.settle(LOAN, acc.pop[k], account[c], x);
                }
                debts[at] -= to_payment(part);
                done.repaid = part;
            }
            done
        };
        provinces.map(&mut month).collect::<Vec<HomeLoans>>()
    });
    let done: Vec<HomeLoans> = done.into_iter().flatten().collect();
    let lent = in_countries(&mut w.ledger, lay, &mut banks.books, |c, book, ledger| {
        let Some(book) = book else {
            return (Vec::new(), Vec::new());
        };
        let own = || (lay.country_provinces[c].iter()).map(|&i| (i as usize, &done[i as usize]));
        let repaid: i128 = own().map(|(_, x)| x.repaid).sum();
        let overdrawn: i128 = own().map(|(_, x)| x.overdrawn).sum();
        let askers: Vec<(usize, i64)> = (own().map(|(i, x)| (i, x.asked)))
            .filter(|&(_, asked)| asked > 0)
            .collect();
        let (pops, bank) = (&lay.country_pops[c], account[c]);
        let held: Vec<i64> = (pops.iter())
            .map(|&k| to_payment(ledger.money_wide(acc.pop[k as usize]).max(0)))
            .collect();
        let savings: i128 = held.iter().map(|&x| i128::from(x)).sum();
        let wanted: i128 = askers.iter().map(|&(_, x)| i128::from(x)).sum();
        book.repay_homes(repaid);
        let lent = book.lend_homes(wanted.min(savings + repaid), overdrawn);
        let (saved, mut deposits) = (lent - repaid, Vec::new());
        if saved >= 0 {
            largest_remainder(saved, &held, &mut deposits);
        } else {
            let people = pops.iter().map(|&k| inp.pops.population[k as usize]);
            split(-saved, people, &mut deposits);
            deposits.iter_mut().for_each(|x| *x = -*x);
        }
        for (&k, &part) in pops.iter().zip(&deposits) {
            let saver = acc.pop[k as usize];
            if part >= 0 {
                ledger.settle(DEPOSIT, saver, bank, part);
            } else {
                ledger.settle(DEPOSIT, bank, saver, -part);
            }
        }
        let weights: Vec<i64> = askers.iter().map(|&(_, x)| x).collect();
        let (mut parts, mut shares) = (Vec::new(), Vec::new());
        largest_remainder(lent, &weights, &mut parts);
        let loans: Vec<(usize, i64)> = askers.iter().map(|&(i, _)| i).zip(parts).collect();
        for &(i, part) in &loans {
            let earned = lay.pops(i).map(|k| income[k].max(0.0));
            split(part, earned, &mut shares);
            for (k, &x) in lay.pops(i).zip(&shares) {
                ledger.settle(LOAN, bank, acc.pop[k], x);
            }
        }
        (loans, deposits)
    });
    for (i, part) in lent.iter().flat_map(|(loans, _)| loans) {
        state.debt[*i] = to_payment(i128::from(state.debt[*i]) + i128::from(*part));
    }
    let Some(rule) = &mut w.consumption else {
        return;
    };
    // savings are neither spending nor income
    for (pops, (_, deposits)) in lay.country_pops.iter().zip(&lent) {
        for (&k, part) in pops.iter().zip(deposits) {
            rule.after[k as usize] -= part;
        }
    }
    let moved = done.iter().flat_map(|x| &x.moved);
    for (after, part) in rule.after.iter_mut().zip(moved) {
        *after += part;
    }
}

/// A province's month in [`lend_for_homes`], minor units.
#[derive(Default)]
struct HomeLoans {
    /// What its households ask to borrow, and what they repay.
    asked: i64,
    repaid: i128,
    /// What its enterprises owe on overdraft.
    overdrawn: i128,
    /// What each pop gets of the loans that the rate moves.
    moved: Vec<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An archetype that bears losses for loans of the other kind loses no more of this kind than it holds, the others make up
    /// the rest, and where each holds enough the losses alone say who bears what.
    #[test]
    fn no_archetype_loses_more_than_it_holds() {
        let losses: [i128; N_ARCHETYPE] = std::array::from_fn(|a| if a == 0 { 900 } else { 25 });
        let mut held = [1_000i128; N_ARCHETYPE];
        held[0] = 10;
        let before: i128 = held.iter().sum();
        take_from(&mut held, 500, &losses);
        assert_eq!(held[0], 0);
        assert!(held.iter().all(|&x| x >= 0));
        assert_eq!(before - held.iter().sum::<i128>(), 500);
        let mut rich = [1_000_000i128; N_ARCHETYPE];
        take_from(&mut rich, 1_000, &losses);
        assert_eq!(rich[0], 1_000_000 - 900);
        assert_eq!(rich[1], 1_000_000 - 25);
    }
}
