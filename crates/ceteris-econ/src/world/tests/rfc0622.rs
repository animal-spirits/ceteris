//! RFC 0622's tests: the debt that a run opens with, and what it costs.

use super::*;

/// The debt opens on the government accounts against their holders (ADR 0869): the holders keep it to the minor unit through
/// a run and a snapshot, a money scale moves it with every other balance, and interest starts on it.
#[test]
fn the_debt_holders_keep_the_debt_a_run_opens_with() {
    let nc = world().inputs().n_countries();
    let debt: Vec<i64> = (0..nc as i64).map(|c| c * 1_234_567).collect();
    let held = |w: &EconWorld| -> Vec<i64> {
        (w.fiscal.as_ref().unwrap().debt_holders.iter())
            .map(|&a| i64::try_from(w.ledger.money_wide(a)).unwrap())
            .collect()
    };
    let w = fiscal_world().with_debt(&debt);
    w.end_tick(0).unwrap();
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    for (b, &d) in s.world().scratch.fiscal.budgets.iter().zip(&debt) {
        assert_eq!(b.interest, (d as f64 * 0.004).round() as i128);
    }
    s.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(held(s.world()), debt);
    let (bytes, back) = round_trip(s.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(held(&back), debt);
    let mut scale = one_off_edit("money_scale.0", 1.5);
    scale.kind = ceteris_run::EditKind::State;
    crate::edit::apply_edit(s.world_mut(), &scale).unwrap();
    s.run_until(8).unwrap_or_else(|v| panic!("{v}"));
    // without the currency layer the world is one currency, so every country's debt scales
    let scaled = |d: &i64| (*d as f64 * 1.5).round_ties_even() as i64;
    let want: Vec<i64> = debt.iter().map(scaled).collect();
    assert_eq!(held(s.world()), want);
}

/// A government pays its rate less the growth that the run leaves out, and is paid where its rate is below that growth.
#[test]
fn growth_that_the_run_leaves_out_comes_off_the_interest() {
    let nc = world().inputs().n_countries();
    let paid = |trend: f64| {
        let mut w = fiscal_world().with_debt(&vec![1_000_000_000; nc]);
        w.fiscal.as_mut().unwrap().trend = vec![trend; nc];
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.run_until(1).unwrap_or_else(|v| panic!("{v}"));
        s.world().scratch.fiscal.budgets[0].interest
    };
    assert_eq!(
        [0.0, 0.003, 0.004, 0.005].map(paid),
        [4_000_000, 1_000_000, 0, -1_000_000]
    );
}

/// A run with population makes the growth of its workforce itself, so interest leaves only the rest out (ADR 1096).
#[test]
fn the_workforces_growth_is_left_in_the_interest() {
    let nc = world().inputs().n_countries();
    let mut w = (population_sim().world().clone())
        .with_fiscal(government(nc))
        .with_debt(&vec![1_000_000_000; nc]);
    w.fiscal.as_mut().unwrap().trend = vec![0.003; nc];
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    // the first month's workforce is the one the run opened with
    s.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    let balances: Vec<i128> = (w.layout.accounts.government.iter())
        .map(|&a| w.ledger.money_wide(a))
        .collect();
    let debt = w.fiscal.as_ref().unwrap().debt(&balances);
    s.run_until(2).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    let growth = &w.scratch.workforce_growth;
    assert!(growth.len() == nc && growth.iter().any(|&g| g != 1.0));
    for ((b, g), owed) in w.scratch.fiscal.budgets.iter().zip(growth).zip(debt) {
        let rate = 0.004 - (0.003 - libm::log(*g));
        assert_eq!(b.interest, (owed as f64 * rate).round() as i128);
    }
}
