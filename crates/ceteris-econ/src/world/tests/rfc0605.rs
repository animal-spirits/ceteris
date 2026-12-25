//! The tests of RFC 0605: interest rates discount what a new firm is worth.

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
