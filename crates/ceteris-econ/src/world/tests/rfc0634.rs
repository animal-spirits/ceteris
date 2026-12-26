//! The test of RFC 0634: households that save open a run at rest.

use super::*;
use crate::sections::switch;

/// Households that follow the consumption rule open with months of income and spend in the first month what they spend without
/// the rule, also where enterprises invest and households leave that part unspent.
#[test]
fn households_that_save_open_at_rest() {
    let run = |saves: bool| {
        let mut w = invest_world();
        for s in ["section.capital", "section.investment_rule"] {
            switch(&mut w, s, 1.0).unwrap();
        }
        if saves {
            switch(&mut w, "section.consumption", 1.0).unwrap();
        }
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(1).unwrap_or_else(|v| panic!("{v}"));
        sim.world().clone()
    };
    let (off, on) = (run(false), run(true));
    let n_pops = off.inputs.n_pops();
    for k in 0..n_pops {
        let after = |w: &EconWorld| {
            w.scratch.pop_spend[k * w.inputs.n_goods()..][..w.inputs.n_goods()]
                .iter()
                .sum::<f64>()
        };
        let (a, b) = (after(&off), after(&on));
        assert!((b / a - 1.0).abs() < 1e-9, "pop {k}: {b} for {a}");
    }
    let money = |w: &EconWorld| {
        (0..n_pops)
            .map(|k| to_numeraire(w.ledger.money(w.layout.accounts.pop[k])))
            .sum::<f64>()
    };
    assert!(money(&on) > 8.0 * money(&off));
}
