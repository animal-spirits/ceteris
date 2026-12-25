//! The tests of RFC 0615: enterprises borrow less where loans are dear, and invest less where banks withhold credit.

use super::rfc0589::book;
use super::rfc0597::{run, world};
use super::*;
use crate::banks::{CREDIT_INVESTMENT, DEBT_PRICE};
use crate::edit::apply_edit;

/// The enterprises of country `c`.
fn of(w: &EconWorld, c: usize) -> Vec<usize> {
    let inp = &w.inputs;
    (0..inp.n_enterprises())
        .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == c)
        .collect()
}

/// What country `c`'s enterprises owe, and what its banks withhold from them, minor units.
fn credit(w: &EconWorld, c: usize) -> [f64; 2] {
    let b = w.banks.as_ref().unwrap();
    let sum = |x: &[i64]| of(w, c).iter().map(|&e| x[e] as f64).sum();
    [sum(&b.loans), sum(&b.withheld)]
}

/// Where banks add a point to their loan rate for good, their borrowers owe 3.5% less after a year and the whole 14% in
/// the end. What they do not owe is what the banks withhold. The neighbour's borrowers feel nothing.
#[test]
fn borrowers_owe_less_where_loans_are_dear() {
    let calm = run(world(), 6);
    let mut w = calm.clone();
    apply_edit(&mut w, &one_off_edit("capital_buffer.0", 0.062)).unwrap();
    for (months, share) in [(12, 0.25), (120, 0.944)] {
        let (dear, usual) = (run(w.clone(), months), run(calm.clone(), months));
        let premium = book(&dear, 0).loan_premium();
        assert!((premium - 0.01).abs() < 5e-4, "{premium}");
        let ([owed, withheld], [twin, none]) = (credit(&dear, 0), credit(&usual, 0));
        let fall = 1.0 - owed / twin;
        let full = 1.0 - libm::exp(-DEBT_PRICE * premium);
        println!(
            "{months}: {fall} of {full}, withheld {}, usual {}",
            withheld / twin,
            none / twin
        );
        assert!((fall / (share * full) - 1.0).abs() < 0.15, "{fall}");
        assert!((withheld / (twin - owed) - 1.0).abs() < 0.15);
        assert!(none < 0.01 * twin, "{none}");
        let near = credit(&dear, 1)[0] / credit(&usual, 1)[0] - 1.0;
        assert!(near.abs() < 1e-3, "{near}");
        let (_, back) = round_trip(&dear);
        assert_eq!(back.banks, dear.banks);
    }
}

/// An enterprise that lost credit in a quarter orders less in the next by a third of what it lost, and one that got credit back
/// orders more.
#[test]
fn lost_credit_costs_a_third_of_it_in_investment() {
    // the order rule cuts nothing in its first four quarters
    let calm = run(world(), 15);
    let c = calm.capital.as_ref().unwrap();
    let order = |w: &EconWorld, e: usize| -> f64 {
        let c = w.capital.as_ref().unwrap();
        c.order[e * c.classes..(e + 1) * c.classes].iter().sum()
    };
    let e = (of(&calm, 0).into_iter())
        .max_by(|&a, &b| order(&calm, a).total_cmp(&order(&calm, b)))
        .unwrap();
    let worth = c.rule.as_ref().unwrap().reference[e * c.classes..(e + 1) * c.classes]
        .iter()
        .sum::<f64>();
    let usual = run(calm.clone(), 3);
    for lost in [0.3, -0.3] {
        let mut w = calm.clone();
        // a part `lost` of three months of its orders at the start
        w.banks.as_mut().unwrap().squeeze[e] = to_minor(lost * 3.0 * worth);
        let next = run(w, 3);
        let change = order(&next, e) / order(&usual, e) - 1.0;
        println!("{lost}: {change}");
        assert!((change / (-CREDIT_INVESTMENT * lost) - 1.0).abs() < 0.2);
        assert_eq!(next.banks.as_ref().unwrap().squeeze[e], 0);
    }
}
