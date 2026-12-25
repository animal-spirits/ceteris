//! RFC 0623's tests: households save part of what their government borrows.

use super::*;
use crate::consumption::{Consumption, DEBT_SAVING, DEBT_SAVING_SPEED, LITERATURE};

fn savers(mut w: EconWorld) -> EconWorld {
    let n = w.inputs.pops.population.len();
    w.consumption = Some(Consumption::new(LITERATURE, n));
    w
}

/// After a month each country's pops together plan to save the first month's part of what the government borrowed in it, and
/// what they have saved survives a snapshot and moves with a money scale.
#[test]
fn a_countrys_pops_save_part_of_its_governments_borrowing() {
    let mut s = Sim::new(
        savers(fiscal_world()),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    let debt = |w: &EconWorld| -> Vec<i128> {
        let f = w.fiscal.as_ref().unwrap();
        let balances: Vec<i128> = (w.layout.accounts.government.iter())
            .map(|&a| w.ledger.money_wide(a))
            .collect();
        f.debt(&balances)
    };
    let before = debt(s.world());
    s.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    let rule = w.consumption.as_ref().unwrap();
    let mut borrowed = 0;
    for (c, (now, was)) in debt(w).iter().zip(&before).enumerate() {
        let want = DEBT_SAVING_SPEED * DEBT_SAVING * to_numeraire_wide(now - was);
        let got: f64 = (w.layout.country_pops[c].iter())
            .map(|&k| rule.saving[k as usize])
            .sum();
        assert!((got - want).abs() <= 1e-9 * want.abs(), "{c}: {got} {want}");
        borrowed += (now - was).abs();
    }
    assert!(borrowed > 0);
    s.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    let saved = s.world().consumption.as_ref().unwrap().saved.clone();
    assert!(saved.iter().any(|&x| x != 0));
    let (bytes, back) = round_trip(s.world());
    assert_eq!(canonical(12, &back), bytes);
    let mut scale = one_off_edit("money_scale.0", 1.5);
    scale.kind = ceteris_run::EditKind::State;
    crate::edit::apply_edit(s.world_mut(), &scale).unwrap();
    s.run_until(7).unwrap_or_else(|v| panic!("{v}"));
}

/// Without the fiscal system nothing is borrowed, so nothing is saved for it.
#[test]
fn households_save_for_no_debt_without_the_fiscal_system() {
    let w = savers(monetary_sim().world().clone());
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(2).unwrap_or_else(|v| panic!("{v}"));
    let rule = s.world().consumption.as_ref().unwrap();
    assert!(rule.saving.iter().all(|&x| x == 0.0) && rule.saved.iter().all(|&x| x == 0));
}
