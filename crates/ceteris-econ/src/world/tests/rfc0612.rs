//! The tests of RFC 0612: households owe mortgages to the banks, borrow as their homes gain value, and default as homes
//! fall below what they were bought for.

use super::rfc0597::{run, world};
use super::*;
use crate::banks::{HOME_BORROWING, HOME_LOSSES};
use crate::sections::switch;
use crate::sfc::{BANKS, CENTRAL_BANK, DEPOSITS, HOUSEHOLDS, LOANS, LedgerView};

pub(super) fn mortgaged() -> EconWorld {
    let mut w = world();
    switch(&mut w, "section.housing", 1.0).unwrap();
    w
}

/// Country `c`'s mortgages in the books of its banks, which its provinces' households owe.
pub(super) fn owed(w: &EconWorld, c: usize) -> i128 {
    let banks = w.banks.as_ref().unwrap();
    let held: i128 = banks.books[c].as_ref().unwrap().mortgages.iter().sum();
    let debt: i128 = (banks.homes.debt.iter().enumerate())
        .filter(|&(i, _)| w.inputs.country_of(i) == c)
        .map(|(_, &x)| i128::from(x))
        .sum();
    assert_eq!(held, debt);
    held
}

/// Homes in country 0 are worth `times` as much from now on: prices move at once and the income that carries them with them.
pub(super) fn worth(w: &mut EconWorld, times: f64) {
    let inp = Arc::clone(&w.inputs);
    let housing = w.housing.as_mut().unwrap();
    for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == 0) {
        housing.price[i] += times.ln();
        housing.income[i] /= times.powf(1.0 / crate::housing::INCOME);
    }
}

fn money(w: &EconWorld) -> i128 {
    (0..w.ledger.n_accounts())
        .map(|a| w.ledger.money_wide(AccountId(a as u32)))
        .sum()
}

/// The mortgages of 2000 are a share of output, in whichever order the sections open, and every month the books close with
/// households owing them.
#[test]
fn households_owe_the_mortgages_of_2000() {
    let w = mortgaged();
    let gdp = w.inputs.base_gdp();
    for (c, gdp) in gdp.iter().enumerate() {
        let share = to_numeraire(owed(&w, c) as i64) / (12.0 * gdp);
        assert!((share - 0.674).abs() < 1e-6, "{share}");
    }
    let mut other = w.clone();
    other.banks = None;
    switch(&mut other, "section.banks", 1.0).unwrap();
    let homes = |w: &EconWorld| w.banks.as_ref().unwrap().homes.clone();
    assert_eq!(homes(&other), homes(&w));
    let had = money(&w);
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    for _ in 0..24 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        assert!(view.tick(w).unwrap().iter().all(|m| m.closes()));
        assert_eq!(money(w), had);
        for c in 0..gdp.len() {
            let sheet = &view.sheets()[c].positions;
            assert_eq!(sheet[LOANS][HOUSEHOLDS], -owed(w, c));
            assert_eq!(sheet[LOANS].iter().sum::<i128>(), 0);
            assert_eq!(sheet[DEPOSITS].iter().sum::<i128>(), 0);
            assert!(sheet[LOANS][BANKS] + sheet[LOANS][CENTRAL_BANK] > 0);
        }
    }
    let (_, back) = round_trip(sim.world());
    assert_eq!(back.banks, sim.world().banks);
}

/// Households whose homes gain a tenth in value close 6.6% of the gap to a tenth more debt in a year, and spend it.
#[test]
fn dearer_homes_are_borrowed_against() {
    let calm = run(mortgaged(), 6);
    let mut dear = calm.clone();
    worth(&mut dear, 1.1);
    let before = owed(&calm, 0) as f64;
    let (calm, dear) = (run(calm, 12), run(dear, 12));
    let more = (owed(&dear, 0) - owed(&calm, 0)) as f64 / before;
    println!("mortgages {more}");
    assert!(
        (0.08 * HOME_BORROWING..0.12 * HOME_BORROWING).contains(&more),
        "{more}"
    );
    let far = (owed(&dear, 1) - owed(&calm, 1)) as f64 / before;
    assert!(far.abs() < 0.1 * more, "{far}");
    let spent = |w: &EconWorld| -> f64 { w.sales.iter().sum() };
    println!("sales {}", spent(&dear) / spent(&calm) - 1.0);
}

/// Where homes lose a third of their value banks lose about 4% of the mortgages in two years, out of their own capital; the
/// losses fade as loans are made anew at the lower price.
#[test]
fn banks_lose_on_homes_worth_less_than_their_loans() {
    let calm = run(mortgaged(), 6);
    let mut poor = calm.clone();
    worth(&mut poor, 0.67);
    let mut lost = [0.0; 6];
    let mut sim = Sim::new(poor, crate::systems::schedule(), crate::systems::SEED);
    for month in 0..72 {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        let homes = &sim.world().banks.as_ref().unwrap().homes;
        lost[month / 12] += HOME_LOSSES / 12.0 * homes.fall[0];
    }
    let w = sim.world();
    println!("lost a year {lost:?}");
    let two: f64 = lost[..2].iter().sum();
    assert!((0.05..0.09).contains(&two), "{two}");
    assert!(lost[5] < 0.35 * lost[0]);
    let calm = run(calm, 72);
    let fall = |w: &EconWorld| w.banks.as_ref().unwrap().homes.fall[0];
    assert!(fall(&calm) < 0.05, "{}", fall(&calm));
    assert!(owed(w, 0) < owed(&calm, 0));
}

/// A scale of money doubles what is owed wherever the country's currency runs, here everywhere, and costs banks nothing on
/// homes while prices follow it.
#[test]
fn mortgages_scale_with_money() {
    let mut w = run(mortgaged(), 3);
    let before_owed = [owed(&w, 0), owed(&w, 1)];
    let calm = w.clone();
    assert!(w.scale_money(0, 2.0));
    for (c, x) in before_owed.into_iter().enumerate() {
        // each province's debt to the nearest unit
        assert!((owed(&w, c) - 2 * x).abs() <= 25);
    }
    let homes = |w: &EconWorld| w.banks.as_ref().unwrap().homes.clone();
    let (later, calm) = (homes(&run(w, 12)), homes(&run(calm, 12)));
    for (x, y) in later.fall.iter().zip(&calm.fall) {
        assert!(x - y < 0.02, "{x} against {y}");
    }
}
