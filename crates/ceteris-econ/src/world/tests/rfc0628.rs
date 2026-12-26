//! The tests of RFC 0628: enterprises owe less where the real policy rate is higher.

use super::rfc0597::{run, world};
use super::*;
use crate::banks::{DEBT_ADJUSTMENT, DEBT_RATE};

/// What country `c`'s enterprises owe, and what its banks withhold from them, minor units.
fn credit(w: &EconWorld, c: usize) -> [f64; 2] {
    let (b, inp) = (w.banks.as_ref().unwrap(), &w.inputs);
    let sum = |x: &[i64]| {
        (x.iter().zip(&inp.enterprises.province))
            .filter(|&(_, &i)| inp.country_of(i as usize) == c)
            .map(|(&x, _)| x as f64)
            .sum()
    };
    [sum(&b.loans), sum(&b.withheld)]
}

/// Where the real rate is a point above that of the first month for good, enterprises owe 0.7% less after a year and nearly the
/// whole 2.8% after ten, by their own choice: hardly any of it is credit that the banks withhold. The neighbour's owe as before.
#[test]
fn enterprises_owe_less_at_a_higher_real_rate() {
    let calm = run(world(), 6);
    let mut w = calm.clone();
    w.banks.as_mut().unwrap().real_rate[0] -= 0.01;
    for months in [12, 120] {
        let (dear, usual) = (run(w.clone(), months), run(calm.clone(), months));
        let share = 1.0 - libm::pow(1.0 - DEBT_ADJUSTMENT, f64::from(months) / 12.0);
        let ([owed, withheld], [twin, none]) = (credit(&dear, 0), credit(&usual, 0));
        let (fall, full) = (1.0 - owed / twin, 1.0 - libm::exp(-DEBT_RATE * 0.01));
        println!("{months}: {fall} of {full}, withheld {}", withheld / twin);
        assert!((fall / (share * full) - 1.0).abs() < 0.15, "{fall}");
        assert!((withheld - none).abs() < 0.2 * (twin - owed));
        let near = credit(&dear, 1)[0] / credit(&usual, 1)[0] - 1.0;
        assert!(near.abs() < 1e-3, "{near}");
        let (_, back) = round_trip(&dear);
        assert_eq!(back.banks, dear.banks);
    }
}

/// A surprise rise of the policy rate by a point is a rise of the real rate: enterprises owe less the next month.
#[test]
fn a_policy_rate_rise_lowers_debt() {
    let w = world();
    let rule = crate::monetary::Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.0,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let n = w.inputs.n_countries();
    let calm = run(
        w.with_monetary(crate::monetary::Policy::floating(n, rule)),
        6,
    );
    let mut hit = calm.clone();
    hit.monetary.as_mut().unwrap().shock(0, 0.01);
    let (hit, calm) = (run(hit, 1), run(calm, 1));
    let fall = 1.0 - credit(&hit, 0)[0] / credit(&calm, 0)[0];
    let gain = 1.0 - libm::pow(1.0 - DEBT_ADJUSTMENT, 1.0 / 12.0);
    assert!(
        (fall / (gain * DEBT_RATE * 0.01) - 1.0).abs() < 0.1,
        "{fall}"
    );
}
