//! The tests of RFC 0589: banks that lend to enterprises and bear what those cannot repay.

use super::*;
use crate::banks::{CountryBanks, MINIMUM, N_ARCHETYPE, Terms};
use crate::edit::EditError;
use crate::inputs::CurrencyMap;
use crate::sections::switch;
use crate::sfc::{BANKS, LOANS, LedgerView};
use crate::world::{INTEREST, WRITE_OFF};

/// The United States at the start of 2000 (RFC 0589, Data): banks above and below 10 billion dollars of
/// assets, those below 1 billion with thrifts, and finance companies.
pub(crate) fn united_states() -> CountryBanks {
    let row = |share, capital, loan_rate, funding_rate, cost_rate| Terms {
        share,
        capital,
        loan_rate,
        funding_rate,
        cost_rate,
    };
    CountryBanks {
        loans: 0.16,
        archetypes: [
            row(0.52, 0.1148, 0.082, 0.0446, 0.0091),
            row(0.10, 0.1281, 0.0848, 0.042, 0.014),
            row(0.13, 0.1488, 0.0849, 0.0397, 0.0228),
            Terms::default(),
            row(0.25, 0.1281, 0.0848, 0.042, 0.014),
        ],
    }
}

/// The fixture with banks in every country but the last.
fn off(start: CountryBanks) -> EconWorld {
    let mut inputs = crate::fixture::invest_world();
    let nc = inputs.n_countries();
    let mut rows = vec![Some(start); nc];
    rows[nc - 1] = None;
    inputs.banks = Some(Arc::new(rows));
    inputs.currencies = Some(CurrencyMap {
        codes: (0..nc).map(|c| format!("C{c}")).collect(),
        of_country: (0..nc as u32).collect(),
        periods: Vec::new(),
    });
    EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    )
}

pub(crate) fn on(start: CountryBanks) -> EconWorld {
    let mut w = off(start);
    switch(&mut w, "section.banks", 1.0).unwrap();
    w
}

fn run(w: EconWorld, ticks: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

pub(crate) fn book(w: &EconWorld, c: usize) -> &crate::banks::Book {
    w.banks.as_ref().unwrap().books[c].as_ref().unwrap()
}

/// Moves `caps` times its loss cap from country `c`'s first enterprise to its first pop.
pub(crate) fn lose(w: &mut EconWorld, c: usize, caps: i64) -> i64 {
    let inp = Arc::clone(&w.inputs);
    let e = (0..inp.n_enterprises())
        .find(|&e| inp.country_of(inp.enterprises.province[e] as usize) == c)
        .unwrap();
    let k = w.layout.country_pops[c][0] as usize;
    let amount = caps * w.layout.ent_loss_cap[e];
    let (from, to) = (w.layout.accounts.enterprise[e], w.layout.accounts.pop[k]);
    w.ledger.transfer(SALE, from, to, amount);
    amount
}

pub(crate) fn paid(w: &EconWorld, flow: Flow, from: AccountId) -> i128 {
    let journal = w.ledger.journal();
    let mine = journal.iter().filter(|x| x.flow == flow && x.from == from);
    mine.map(|x| i128::from(x.amount)).sum()
}

#[test]
fn banks_open_on_their_2000_books_and_move_no_money() {
    let mut w = off(united_states());
    let before: Vec<i128> = (0..w.ledger.n_accounts())
        .map(|a| w.ledger.money_wide(AccountId(a as u32)))
        .collect();
    switch(&mut w, "section.banks", 0.0).unwrap();
    assert!(w.banks.is_none());
    switch(&mut w, "section.banks", 1.0).unwrap();
    for (a, x) in before.iter().enumerate() {
        assert_eq!(w.ledger.money_wide(AccountId(a as u32)), *x);
    }
    let gdp = w.inputs.base_gdp();
    let b = book(&w, 0);
    let loans = b.loans.iter().sum::<i128>() as f64;
    assert!((loans / (0.16 * 12.0 * gdp[0] * MINOR_PER_UNIT) - 1.0).abs() < 1e-6);
    for a in 0..N_ARCHETYPE {
        let ratio = b.equity[a] as f64 / b.loans[a] as f64;
        assert!(b.loans[a] == 0 || (ratio - b.terms[a].capital).abs() < 1e-3);
    }
    assert!(w.banks.as_ref().unwrap().books.last().unwrap().is_none());

    let mut inputs = crate::fixture::invest_world();
    inputs.banks = None;
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let mut bare = EconWorld::new(Arc::new(inputs), params, trade);
    assert_eq!(
        switch(&mut bare, "section.banks", 1.0),
        Err(EditError::NoTable {
            target: "section.banks".into(),
            table: "econ_banks".into(),
        })
    );
}

/// Banks off, and banks on in no country, run the world without them.
#[test]
fn banks_off_equals_status_quo() {
    let moved = |w: &EconWorld| (w.output.clone(), w.markets.price.clone(), w.income.clone());
    let plain = run(off(united_states()), 12);
    let mut nowhere = off(united_states());
    nowhere.open_banks(&vec![None; nowhere.inputs.n_countries()]);
    assert_eq!(moved(&run(nowhere, 12)), moved(&plain));
}

#[test]
fn bank_balance_sheets_close_every_tick() {
    let mut w = on(united_states());
    lose(&mut w, 0, 3);
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    let mut view = LedgerView::new(s.world());
    assert!(view.sheets()[0].positions[LOANS][BANKS] > 0);
    for _ in 0..24 {
        s.step().unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        let matrices = view.tick(w).expect("no account opened");
        assert!(matrices.iter().all(|m| m.closes()));
        for (c, book) in w.banks.as_ref().unwrap().books.iter().enumerate() {
            // equity is assets less liabilities, overdrafts included, on both records
            let account = w.ledger.money_wide(w.banks.as_ref().unwrap().account[c]);
            assert_eq!(account, book.as_ref().map_or(0, |b| b.account()));
        }
    }
}

/// With an unchanged policy rate each bank keeps its opening capital, less what it need not hold against the loans it
/// lost in an ordinary month (RFC 0603), and hands on everything else it earns.
#[test]
fn a_calm_month_leaves_capital_at_its_target() {
    let w = run(on(united_states()), 1);
    let (b, start) = (book(&w, 0), on(united_states()));
    let account = w.banks.as_ref().unwrap().account[0];
    let interest: i128 = (w.ledger.journal().iter())
        .filter(|x| x.flow == INTEREST && x.to == account)
        .map(|x| i128::from(x.amount))
        .sum();
    assert!(interest > 0);
    let out = paid(&w, INTEREST, account) + paid(&w, DIVIDEND, account);
    let then = book(&start, 0);
    let total = |x: &[i128]| x.iter().sum::<i128>();
    let lost = total(&then.loans) - total(&b.loans);
    let kept = total(&b.equity) - total(&then.equity);
    assert!((interest - out - lost - kept).abs() <= N_ARCHETYPE as i128 * 2);
    assert_eq!(b.zombie, [0.0; N_ARCHETYPE]);
    for (now, then) in b.equity.iter().zip(&then.equity) {
        assert!(*now <= then + 2 && now + lost / 50 >= *then);
    }
}

/// A well-capitalized bank writes the loss off out of its own capital, and nobody else pays; a country
/// without banks still charges it to its owners (ADR 0112).
#[test]
fn a_strong_bank_bears_the_loss_and_a_thin_one_rolls_it_over() {
    let step = |start: CountryBanks| {
        let mut w = on(start);
        let c = 0;
        let lost = lose(&mut w, c, 2);
        crate::systems::distribute(&mut w, 0);
        (w, i128::from(lost))
    };
    let (w, _) = step(united_states());
    let account = w.banks.as_ref().unwrap().account[0];
    let strong = paid(&w, WRITE_OFF, account);
    assert!(strong > 0);
    assert_eq!(book(&w, 0).zombie_share(), 0.0);
    let capital = |w: &EconWorld| book(w, 0).equity.iter().sum::<i128>();
    assert!(capital(&w) < capital(&on(united_states())));
    for &k in &w.layout.country_pops[0] {
        assert_eq!(paid(&w, WRITE_OFF, w.layout.accounts.pop[k as usize]), 0);
    }

    let mut thin = united_states();
    for t in &mut thin.archetypes {
        t.capital = if t.share > 0.0 { MINIMUM + 1e-4 } else { 0.0 };
    }
    let (w, _) = step(thin);
    let account = w.banks.as_ref().unwrap().account[0];
    assert!(paid(&w, WRITE_OFF, account) < strong / 2);
    let z = book(&w, 0).zombie_share();
    assert!(z > 0.5 && z < 1.0, "{z}");
    let b = book(&w, 0);
    assert!((0..N_ARCHETYPE).all(|a| b.equity[a] as f64 >= MINIMUM * b.loans[a] as f64 * 0.999));

    // capital restored, the bank writes the rest off
    let mut restored = w;
    let banks = restored.banks.as_mut().unwrap();
    let book0 = banks.books[0].as_mut().unwrap();
    let added = 2 * strong;
    book0.equity[0] += added;
    book0.equity[4] += added;
    book0.equity[1] += added;
    book0.equity[2] += added;
    let pop = restored.layout.accounts.pop[restored.layout.country_pops[0][0] as usize];
    let to = banks.account[0];
    restored
        .ledger
        .transfer(SALE, pop, to, i64::try_from(4 * added).unwrap());
    crate::systems::distribute(&mut restored, 1);
    assert_eq!(book(&restored, 0).zombie_share(), 0.0);
}

/// Loan and funding rates move one for one with the policy rate since the books opened.
/// The second month also charges the interest that the first left unpaid, 0.7% of the loans.
#[test]
fn bank_rates_follow_the_policy_rate() {
    let interest = |rates: &[f64]| {
        let mut w = on(united_states());
        let nc = w.inputs.n_countries();
        let policy = crate::monetary::Policy::floating(
            nc,
            crate::monetary::Rule {
                r_star: 0.02,
                a_pi: 0.5,
                a_y: 0.5,
                pi_star: 0.02,
                lower_bound: 0.0,
            },
        );
        w.monetary = Some(policy);
        let mut out = 0;
        for &r in rates {
            w.monetary.as_mut().unwrap().rates = vec![r; nc];
            w.ledger.begin_tick();
            crate::systems::distribute(&mut w, 0);
            let account = w.banks.as_ref().unwrap().account[0];
            let journal = w.ledger.journal();
            let mine = (journal.iter()).filter(|x| x.flow == INTEREST && x.to == account);
            out = mine.map(|x| i128::from(x.amount)).sum::<i128>();
        }
        (out as f64, book(&w, 0).loans.iter().sum::<i128>() as f64)
    };
    let (held, loans) = interest(&[0.04, 0.04]);
    let (raised, _) = interest(&[0.04, 0.05]);
    assert!(((raised - held) / loans * 12.0 - 0.01).abs() < 1e-4);
}

#[test]
fn banks_survive_a_snapshot_and_a_change_of_unit() {
    let mut thin = united_states();
    thin.archetypes[0].capital = MINIMUM + 1e-4;
    for currencies_first in [false, true] {
        let mut w = off(thin);
        let sections = ["section.banks", "section.currencies"];
        for i in [
            usize::from(currencies_first),
            usize::from(!currencies_first),
        ] {
            switch(&mut w, sections[i], 1.0).unwrap();
        }
        lose(&mut w, 1, 3);
        let mut w = run(w, 3);
        let (_, back) = round_trip(&w);
        assert_eq!(back.banks, w.banks);

        // the book is the ledger's in the new unit too, whatever the rounding
        let ratio = book(&w, 1).equity[0] as f64 / book(&w, 1).loans[0] as f64;
        assert!(w.scale_money(1, 1.37));
        let cur = w.currencies.as_mut().unwrap();
        cur.e[1] = 0.73;
        assert!(w.union_entry_fits(1, 0));
        w.enter_union(1, 0);
        let b = book(&w, 1);
        let account = w.banks.as_ref().unwrap().account[1];
        assert_eq!(w.ledger.money_wide(account), b.account());
        assert!((b.equity[0] as f64 / b.loans[0] as f64 / ratio - 1.0).abs() < 1e-6);
        let owed: i128 = (w.banks.as_ref().unwrap().loans.iter().enumerate())
            .filter(|(e, _)| {
                w.inputs
                    .country_of(w.inputs.enterprises.province[*e] as usize)
                    == 1
            })
            .map(|(_, &x)| i128::from(x))
            .sum();
        assert_eq!(owed, b.loans.iter().sum::<i128>());
    }
}
