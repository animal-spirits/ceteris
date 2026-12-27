//! RFC 0575's tests: tax rates, spending shares and monthly transfers as scenario edits.

use super::*;
use crate::edit::{EditError, apply_edit};
use crate::fiscal::{EDUCATION, VAT};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

fn policy(target: &str, value: f64) -> Edit {
    Edit {
        tick: 0,
        source: EditSource::User,
        god: false,
        kind: EditKind::Policy,
        target: target.into(),
        value,
        op: EditOp::Set,
        query: None,
    }
}

fn sim(w: EconWorld) -> Sim<EconWorld> {
    Sim::new(w, crate::systems::schedule(), crate::systems::SEED)
}

/// The fiscal run's world after tick 4, without and with `edit` applied at tick 3.
fn beside(edit: &Edit) -> [EconWorld; 2] {
    [false, true].map(|edited| {
        let mut s = sim(fiscal_world());
        s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        if edited {
            apply_edit(s.world_mut(), edit).unwrap();
        }
        s.run_until(4).unwrap_or_else(|v| panic!("{v}"));
        s.world().clone()
    })
}

fn budget(w: &EconWorld, c: usize) -> crate::fiscal::Budget {
    w.scratch.fiscal.budgets[c]
}

fn account(w: &EconWorld, c: usize) -> i128 {
    w.ledger.money_wide(w.layout.accounts.government[c])
}

/// Halving country 1's VAT halves its receipts that month, leaves spending as it was, and the
/// government account takes the difference; the other countries' budgets do not move.
#[test]
fn a_tax_rate_edit_moves_the_deficit_and_not_spending() {
    let [base, cut] = beside(&policy(&format!("tax_rate.1.{VAT}"), 0.075));
    let (b, a) = (budget(&base, 1), budget(&cut, 1));
    let less = b.revenue[VAT] - a.revenue[VAT];
    assert!(b.revenue[VAT] > 0);
    assert!((2 * a.revenue[VAT] - b.revenue[VAT]).abs() <= 1);
    assert_eq!((a.spending, a.education), (b.spending, b.education));
    assert_eq!(account(&base, 1) - account(&cut, 1), less);
    for c in [0, 2, 3] {
        assert_eq!(budget(&base, c), budget(&cut, c));
    }
}

/// A share edit sets that category's spending of the revenue at the reference rates and leaves
/// the others and every tax.
#[test]
fn a_spending_edit_sets_its_category() {
    let [base, more] = beside(&policy(&format!("spending.1.{EDUCATION}"), 0.5));
    let (b, a) = (budget(&base, 1), budget(&more, 1));
    let total = b.revenue.iter().sum::<i128>() as f64;
    assert_eq!(a.revenue, b.revenue);
    assert_eq!(a.education, (0.5 * total).round() as i128);
    assert_eq!(a.spending - b.spending, a.education - b.education);
}

/// A monthly transfer pays each pop its population share on top of the budget every month until
/// it is set to 0, through a snapshot as straight through. Each tick's end checks the budget
/// against the ledger.
#[test]
fn a_monthly_transfer_stands_until_it_is_set_to_zero() {
    let [base, paid] = beside(&policy("transfer.1", 0.25));
    let (inp, lay) = (base.inputs(), &base.layout);
    let people: f64 = (lay.country_pops[1].iter())
        .map(|&k| inp.pops.population[k as usize])
        .sum();
    let due = (0.25 * people * MINOR_PER_UNIT).round_ties_even() as i128;
    assert!(due > 0);
    assert_eq!(budget(&paid, 1).spending - budget(&base, 1).spending, due);
    assert_eq!(account(&base, 1) - account(&paid, 1), due);
    for &k in &lay.country_pops[1] {
        let a = lay.accounts.pop[k as usize];
        let share = due as f64 * inp.pops.population[k as usize] / people;
        let got = (paid.ledger.money(a) - base.ledger.money(a)) as f64;
        // the split of the budget and the transfer together rounds once
        assert!((got - share).abs() <= 2.0, "pop {k}: {got} of {share}");
    }

    let (_, back) = round_trip(&paid);
    let mut ends = [paid, back].map(|w| {
        let mut s = sim(w);
        s.run_until(4).unwrap_or_else(|v| panic!("{v}"));
        s
    });
    let [a, b] = &mut ends;
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.world().fiscal.as_ref().unwrap().transfer[1] as i128, due);
    apply_edit(a.world_mut(), &policy("transfer.1", 0.0)).unwrap();
    assert_eq!(a.world().fiscal.as_ref().unwrap().transfer, [0; 4]);
}

/// Every refusal comes before anything changes, and the fiscal system is needed.
#[test]
fn fiscal_edits_out_of_range_are_refused_before_anything_changes() {
    let mut w = fiscal_world();
    let before = canonical(0, &w);
    for (target, v) in [
        ("tax_rate.4.2", 0.1),
        ("tax_rate.0.8", 0.1),
        ("tax_rate.0.4", 0.1),
        ("tax_rate.0.7", 0.1),
        ("tax_rate.0.2", 1.1),
        ("tax_rate.0.2", -0.1),
        ("tax_rate.0.2", f64::NAN),
        ("spending.4.0", 0.1),
        ("spending.0.8", 0.1),
        ("spending.0.6", 0.1),
        ("spending.0.0", -0.1),
        ("spending.0.0", f64::INFINITY),
        ("transfer.4", 0.1),
        ("transfer.0", -0.1),
        ("transfer.0", f64::NAN),
        ("transfer.0", 1e300),
    ] {
        let got = apply_edit(&mut w, &policy(target, v));
        assert_eq!(got, Err(EditError::OutOfRange(target.into())), "{v}");
    }
    assert_eq!(canonical(0, &w), before);
    let mut off = world();
    for target in ["tax_rate.0.2", "spending.0.0", "transfer.0"] {
        let got = apply_edit(&mut off, &policy(target, 0.1));
        assert!(
            matches!(got, Err(EditError::NeedsSection { .. })),
            "{target}"
        );
    }
}

/// A country that enters a currency union at another rate keeps the real size of its monthly
/// transfer and standing purchases, both amounts of its old money.
#[test]
fn a_union_entry_converts_the_standing_amounts() {
    let nc = world().inputs().n_countries();
    let mut w = world()
        .with_fiscal(government(nc))
        .with_currencies((0..nc as u32).collect());
    apply_edit(&mut w, &policy("transfer.1", 0.25)).unwrap();
    apply_edit(&mut w, &policy("final_demand.1.0", 40.0)).unwrap();
    apply_edit(&mut w, &policy("final_demand.0.0", 40.0)).unwrap();
    let was = w.fiscal.clone().unwrap();
    w.currencies.as_mut().unwrap().e[1] = 0.5;
    w.enter_union(1, 0);
    let g = w.fiscal.as_ref().unwrap();
    let ng = w.inputs().n_goods();
    let half = |x: i64| (x as f64 * 0.5).round_ties_even() as i64;
    assert_eq!(g.transfer[1], half(was.transfer[1]));
    assert_eq!(g.final_demand[ng], half(was.final_demand[ng]));
    assert_eq!(g.final_demand[0], was.final_demand[0]);
}
