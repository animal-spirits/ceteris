//! The tests of RFC 0620: what lenders everywhere ask on top of the losses they expect.

use super::rfc0597::{run, world};
use super::*;
use crate::edit::EditError;
use crate::events::RISK_SURPRISE;
use crate::risk::{POLICY, Risk};
use crate::sections::switch;
use crate::systems::real_cost_of_capital;

fn open() -> EconWorld {
    let mut w = world();
    switch(&mut w, "section.risk_appetite", 1.0).unwrap();
    w
}

/// Without the order rule nothing reads the premium, so the section is refused by name.
#[test]
fn risk_appetite_needs_the_order_rule() {
    let mut w = world();
    w.capital.as_mut().unwrap().rule = None;
    assert!(matches!(
        switch(&mut w, "section.risk_appetite", 1.0),
        Err(EditError::NeedsSection { needs, .. }) if needs == "section.investment_rule"
    ));
}

/// Every month draws one surprise for the world and logs it, and the state survives a snapshot.
#[test]
fn surprises_go_to_the_event_log() {
    let w = run(open(), 12);
    let logged: Vec<f64> = (w.events().events().iter())
        .filter(|e| e.system == ceteris_core::schedule::SystemId(238) && e.kind == RISK_SURPRISE)
        .map(|e| e.value)
        .collect();
    assert_eq!(logged.len(), 12);
    let mood = (logged.iter()).fold(0.0, |m, x| crate::risk::PERSISTENCE * m + x);
    assert_eq!(w.risk.unwrap().mood, mood);
    let (_, back) = round_trip(&w);
    assert_eq!(back.risk, w.risk);
}

/// The premium moves the cost of capital of every country alike. What the centre's banks ask reaches the others through
/// it, and the centre once, through its own banks.
#[test]
fn the_premium_reaches_every_country() {
    let calm = run(open(), 3);
    let cost = |r: Risk| {
        let mut w = calm.clone();
        w.risk = Some(r);
        real_cost_of_capital(&w)
    };
    let rest = Risk::new(0);
    let base = cost(rest);
    let more = cost(Risk { mood: 0.01, ..rest });
    let rises: Vec<f64> = more.iter().zip(&base).map(|(a, b)| a - b).collect();
    assert!(
        rises.iter().all(|x| (0.003..=0.005).contains(x)),
        "{rises:?}"
    );
    let losses = cost(Risk {
        losses: 0.01,
        ..rest
    });
    assert_eq!(losses[0], base[0]);
    assert!((losses[1] - more[1]).abs() < 1e-12);
}

/// A surprise rise of the centre's policy rate raises the premium for as long as it lasts; one elsewhere does not.
#[test]
fn policy_surprises_at_the_centre_raise_it() {
    let mut w = world();
    let n = w.inputs.n_countries();
    let rule = crate::monetary::Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    w = w.with_monetary(crate::monetary::Policy::floating(n, rule));
    switch(&mut w, "section.risk_appetite", 1.0).unwrap();
    // the banks' first month only records what they saw
    w = run(w, 3);
    let centre = w.risk.unwrap().centre;
    for (country, size) in [(centre, 0.01), ((centre + 1) % n, 0.0)] {
        let mut hit = w.clone();
        hit.monetary.as_mut().unwrap().shock(country, 0.01);
        assert_eq!(run(hit.clone(), 1).risk.unwrap().policy, POLICY * size);
        let later = run(hit, 12).risk.unwrap().policy;
        assert!(later <= 0.6 * POLICY * size, "{later}");
    }
}

/// Dearer risk takes a part off the debt that every enterprise aims for.
#[test]
fn dearer_risk_means_less_debt() {
    let owed = |mood: f64| {
        let mut w = run(open(), 3);
        w.risk.as_mut().unwrap().mood += mood;
        let w = run(w, 6);
        w.banks.as_ref().unwrap().loans.iter().sum::<i64>()
    };
    let (calm, dear) = (owed(0.0), owed(0.05));
    assert!(dear < calm, "{dear} {calm}");
}
