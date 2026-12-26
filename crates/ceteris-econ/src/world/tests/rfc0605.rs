//! The tests of RFC 0605, interest rates discount what a new firm is worth, and RFC 0606, prices at rest are inflation at the
//! target.

use super::*;
use crate::sections::switch;

fn run(w: EconWorld, ticks: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// After a policy-rate shock fewer firms start in the shocked country, by what the rate takes off their value, and
/// they are as many as before in the others.
#[test]
fn a_rate_shock_lowers_entry_where_it_hits() {
    let mut w = floating(world());
    switch(&mut w, "section.entry_exit", 1.0).unwrap();
    // the first quarter sets the rate the others are measured against
    let after = |size: f64| {
        let mut s = Sim::new(w.clone(), crate::systems::schedule(), crate::systems::SEED);
        s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        if size > 0.0 {
            s.world_mut().monetary.as_mut().unwrap().shock(0, size);
        }
        s.run_until(6).unwrap_or_else(|v| panic!("{v}"));
        s.world().clone()
    };
    let (base, shocked) = (after(0.0), after(0.05));
    let mut hit = 0;
    let inp = base.inputs();
    let (a, b) = (
        base.firms.as_ref().unwrap(),
        shocked.firms.as_ref().unwrap(),
    );
    for (e, (x, y)) in a.cells.iter().zip(&b.cells).enumerate() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        if c == 0 {
            hit += 1;
            assert!(y.worth < 0.99 * x.worth, "enterprise {e}: {x:?} {y:?}");
            assert!(y.entrants() < x.entrants(), "enterprise {e}: {x:?} {y:?}");
        } else {
            assert!(
                (y.worth / x.worth - 1.0).abs() < 0.005,
                "enterprise {e}: {x:?} {y:?}"
            );
        }
    }
    assert!(hit > 0);
}

/// With neither a central bank nor banks the rate never moves, and neither does an entrant's value.
#[test]
fn without_interest_rates_an_entrants_value_stays() {
    let mut w = world();
    switch(&mut w, "section.entry_exit", 1.0).unwrap();
    assert!((run(w, 12).firms.unwrap().cells.iter()).all(|c| c.worth == 1.0));
}

#[test]
fn entrants_rates_survive_a_snapshot() {
    let mut w = floating(world());
    switch(&mut w, "section.entry_exit", 1.0).unwrap();
    for ticks in [2, 4, 7] {
        let w = run(w.clone(), ticks);
        let (_, back) = round_trip(&w);
        assert_eq!(back.firms, w.firms);
    }
}

/// Two currencies at rest whose banks have targets of 2% and 6%: each keeps its opening rate, the real cost of capital is
/// the same in both, and neither currency falls against the other (RFC 0606).
#[test]
fn an_economy_at_rest_keeps_its_rates_and_its_currency() {
    let mut w = floating(world()).with_currencies(vec![0, 1, 2, 3]);
    if let crate::monetary::Regime::Float(rule) = &mut w.monetary.as_mut().unwrap().banks[1].regime
    {
        rule.pi_star = 0.06;
    }
    w = w.with_fx(0.1, 12.0);
    let opening = [0.04, 0.08];
    // prices held at the level the first month sees, so only the rules move the rates
    let level = vec![1.0; w.inputs().n_countries()];
    let m = w.monetary.as_mut().unwrap();
    m.rates[1] = opening[1];
    for _ in 0..24 {
        m.step(&level, &level, &level);
        for (c, want) in opening.iter().enumerate() {
            assert!(
                (m.rates[c] - want).abs() < 1e-12 || m.months == 0,
                "{:?}",
                m.rates
            );
        }
    }
    let real = |c: usize| crate::systems::real_cost_of_capital(&w)[c];
    assert!((real(0) - real(1)).abs() < 1e-12);
    crate::fx::step(&mut w);
    for (c, e) in w.currencies.as_ref().unwrap().e.iter().enumerate() {
        assert!((e - 1.0).abs() < 1e-9, "currency {c}: {e}");
    }
}
