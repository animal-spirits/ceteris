//! RFC 0576's tests: `section.fiscal`, from fiscal tables to a budget that collects them.

use super::*;
use crate::edit::EditError;
use crate::fiscal::{
    CORPORATE, EXCISES, N_REVENUE, PAYROLL, PERSONAL_INCOME, ROYALTIES, SEIGNIORAGE, TARIFFS, VAT,
};
use crate::fiscal_start::{CountryStart, P366, Revenue, Unmet, invert, make_up};
use crate::sections::switch;

/// A country's 2000 finances: income tax 6% of GDP, payroll 4%, VAT 5% at a published 15% rate,
/// corporate 2%, excises 1%, royalties 0.2%, other revenue 3%, spending 25% and a debt of 60%.
fn country() -> CountryStart {
    let mut s = CountryStart {
        other_revenue: 0.03,
        spending: [0.05, 0.05, 0.04, 0.05, 0.02, 0.03, 0.0, 0.01],
        debt: 0.6,
        interest_rate: 0.05,
        ..CountryStart::default()
    };
    for (i, revenue, informality) in [
        (PERSONAL_INCOME, 0.06, 0.2),
        (PAYROLL, 0.04, 0.2),
        (VAT, 0.05, 0.2),
        (CORPORATE, 0.02, 0.2),
        (EXCISES, 0.01, 0.2),
        (ROYALTIES, 0.002, 0.0),
    ] {
        s.revenue[i] = Revenue {
            revenue,
            informality,
            ..Revenue::default()
        };
    }
    s.revenue[VAT].statutory_rate = 0.15;
    s.revenue[VAT].rate_published = true;
    s
}

/// [`country`] for each of the fixture's four; the last sells no oil or coal and has no royalties.
fn tables() -> Vec<CountryStart> {
    let mut t = vec![country(); 4];
    t[3].revenue[ROYALTIES].revenue = 0.0;
    t
}

fn with_tables(tables: Vec<CountryStart>) -> EconWorld {
    let mut inputs = world().inputs().clone();
    let names = &mut inputs.goods.name;
    names[1] = "Crude oil, gas and refined fuels".into();
    names[2] = "Coal and other mining".into();
    inputs.fiscal = Some(Arc::new(tables));
    EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    )
}

/// The first tick of a run with `section.fiscal` collects each country's 2000 revenue to the
/// unit, and later months charge the table's rate on what each government then owes. Every tick's
/// end checks the budgets and the ledger.
#[test]
fn the_first_tick_collects_the_tables_revenue() {
    let mut w = with_tables(tables());
    switch(&mut w, "section.fiscal", 1.0).unwrap();
    let gdp = w.inputs().base_gdp();
    // the debt of 2000 opens with the section, against its holders (RFC 0622)
    for (c, y) in gdp.iter().enumerate() {
        let holders = w.fiscal.as_ref().unwrap().debt_holders[c];
        let held = w.ledger.money_wide(holders) as f64;
        assert!((held - 0.6 * 12.0 * y * MINOR_PER_UNIT).abs() <= 1.0);
    }
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    for (c, y) in gdp.iter().enumerate() {
        let b = w.scratch.fiscal.budgets[c];
        let table = &tables()[c];
        for i in 0..N_REVENUE {
            if i == TARIFFS {
                continue;
            }
            let due = table.revenue[i].revenue * y * MINOR_PER_UNIT;
            let got = b.revenue[i] as f64;
            assert!((got - due).abs() <= 1.0, "country {c}, {i}: {got} of {due}");
        }
    }
    let owes =
        |w: &EconWorld, c: usize| -w.ledger.money_wide(w.layout.accounts.government[c]) as f64;
    let before: Vec<f64> = (0..4).map(|c| owes(w, c)).collect();
    s.run_until(2).unwrap_or_else(|v| panic!("{v}"));
    let rate = 1.05f64.powf(1.0 / 12.0) - 1.0;
    for (c, owed) in before.into_iter().enumerate() {
        let interest = s.world().scratch.fiscal.budgets[c].interest as f64;
        assert!(
            owed > 0.0 && (interest - rate * owed).abs() <= 1.0,
            "country {c}"
        );
    }
    s.run_until(6).unwrap_or_else(|v| panic!("{v}"));
}

/// A made-up budget that no rate can collect opens once each tax is held to what a rate of a half collects (#1941); one
/// within reach of every country stays as it is.
#[test]
fn a_made_up_budget_is_held_to_what_a_country_can_pay() {
    let mut budget = country();
    budget.revenue[ROYALTIES].revenue = 0.0;
    let too_much = |budget: &CountryStart| {
        let mut w = with_tables(vec![budget.clone(); 4]);
        switch(&mut w, "section.fiscal", 1.0).unwrap();
        w.start_notes().iter().any(|n| n.contains("its whole base"))
    };
    let mut w = with_tables(tables());
    make_up(&mut w, &budget, 0.5).unwrap();
    assert_eq!(w.inputs().fiscal.as_deref(), Some(&vec![budget.clone(); 4]));
    // each tax alone, and all of them, far above what anyone can pay; with no VAT, the others take a country's efficiency
    // from the worst
    for taxes in [
        vec![PERSONAL_INCOME],
        vec![PAYROLL],
        vec![VAT],
        vec![CORPORATE],
        vec![EXCISES],
        vec![PERSONAL_INCOME, PAYROLL, VAT, CORPORATE, EXCISES],
    ] {
        let mut budget = budget.clone();
        for &i in &taxes {
            budget.revenue[i].revenue = 5.0;
        }
        assert!(too_much(&budget), "{taxes:?}");
        let mut w = with_tables(tables());
        make_up(&mut w, &budget, 0.5).unwrap();
        switch(&mut w, "section.fiscal", 1.0).unwrap();
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
    }
}

/// ADRs 0884, 0894, 0904, 0905 and 0974 on made-up bases of 100 a month for every instrument.
#[test]
fn the_inversion_follows_the_accepted_rules() {
    let base = [[100i128; N_REVENUE]; 3];
    let (gdp, people) = ([1000.0; 3], [1.0, 2.0, 50.0]);
    let run = |t: &[CountryStart]| invert(t, &gdp[..t.len()], &people[..t.len()], &base[..t.len()]);

    // VAT: 15% on a formal base of 80 collects 12 at efficiency 1; 6 is half
    let mut a = CountryStart::default();
    a.revenue[VAT] = Revenue {
        revenue: 0.006,
        unrated: 0.0,
        statutory_rate: 0.15,
        rate_published: true,
        informality: 0.2,
    };
    a.revenue[PAYROLL].revenue = 0.01;
    let near = |(r, k): (f64, f64), rate: f64, kappa: f64| {
        assert!(
            (r - rate).abs() < 1e-12 && (k - kappa).abs() < 1e-12,
            "{r} {k}"
        );
    };
    let (out, notes) = run(&[a.clone()]).unwrap();
    near(out[0][VAT], 0.15, 0.5);
    // the others share the VAT's efficiency
    near(out[0][PAYROLL], 0.2, 0.5);
    assert_eq!(out[0][SEIGNIORAGE], (0.0, 1.0));
    assert!(notes.is_empty());

    // a sales tax beside it: the efficiency is the rated part's, the rate covers both
    let mut u = a.clone();
    u.revenue[VAT].unrated = 0.003;
    near(run(&[u.clone()]).unwrap().0[0][VAT], 0.3, 0.25);
    // all of it unrated: the published rate is left, and with no other efficiency it is refused
    u.revenue[VAT].unrated = 0.006;
    assert!(
        run(&[u.clone()])
            .unwrap_err()
            .to_string()
            .contains("collection efficiency")
    );
    // beside a country that has one, it is that country's
    let (out, notes) = run(&[a.clone(), u.clone()]).unwrap();
    near(out[1][VAT], 0.006 * 1000.0 / (0.5 * 80.0), 0.5);
    assert_eq!(notes.len(), 1);

    // the donor: its region first, then the closest income
    let mut far = a.clone();
    far.revenue[VAT].revenue = 0.003;
    far.region = "ECS".into();
    u.region = "ECS".into();
    let (out, _) = run(&[a.clone(), u.clone(), far.clone()]).unwrap();
    assert_eq!(out[1][VAT].1, 0.25);
    u.region = "SSF".into();
    let (out, _) = run(&[a.clone(), u, far]).unwrap();
    assert_eq!(out[1][VAT].1, 0.5);

    // a corporate tax keeps its own efficiency and lends it to no other tax (ADR 1318)
    let mut us = CountryStart::default();
    us.revenue[PERSONAL_INCOME].revenue = 0.02;
    us.revenue[CORPORATE] = Revenue {
        revenue: 0.004,
        statutory_rate: 0.4,
        rate_published: true,
        ..Default::default()
    };
    let (out, _) = run(&[a.clone(), us]).unwrap();
    near(out[1][CORPORATE], 0.4, 0.1);
    near(out[1][PERSONAL_INCOME], 0.4, 0.5);

    // more than the rate can collect: efficiency 1 and the rate that meets it, noted
    let mut high = a.clone();
    high.revenue[VAT].revenue = 0.024;
    let (out, notes) = run(&[high]).unwrap();
    near(out[0][VAT], 0.3, 1.0);
    assert!(notes[0].contains("held to 1"), "{notes:?}");
    // more than the base itself is refused, and every such tax of every country is named
    let mut over = a.clone();
    over.revenue[PAYROLL].revenue = 0.06;
    let mut none = a;
    none.revenue[EXCISES] = Revenue {
        revenue: 0.01,
        informality: 1.0,
        ..Default::default()
    };
    let e = run(&[over, none]).unwrap_err();
    assert_eq!(
        e,
        Unmet::Receipts(vec![(0, PAYROLL, 1.2), (1, EXCISES, f64::INFINITY)])
    );
    let e = e.to_string();
    assert!(e.contains("country 0, instrument 1") && e.contains("country 1, instrument 5"));
}

/// ADR 1320: a tax above its whole base is held to P366 of it, the rest counts as revenue outside the
/// instruments, a note names it, and the run starts.
#[test]
fn a_tax_above_its_base_is_held_and_named() {
    let mut poor = tables();
    poor[2].revenue[PERSONAL_INCOME].revenue = 5.0;
    let mut w = with_tables(poor);
    switch(&mut w, "section.fiscal", 1.0).unwrap();
    let held: Vec<&String> = (w.start_notes().iter())
        .filter(|n| n.contains("its whole base"))
        .collect();
    assert_eq!(held.len(), 1);
    assert!(held[0].contains("country 2, instrument 0"), "{held:?}");
    let rate = w.fiscal.as_ref().unwrap().fiscal[2].instruments[PERSONAL_INCOME].rate;
    assert!((rate - P366).abs() < 1e-12, "{rate}");
}

/// The switch is refused by name without tables and before another section, and changes nothing.
#[test]
fn the_fiscal_switch_needs_its_tables_and_goes_last() {
    let mut w = world();
    let before = canonical(0, &w);
    let got = switch(&mut w, "section.fiscal", 1.0);
    assert!(matches!(got, Err(EditError::NoTable { .. })), "{got:?}");
    let mut poor = tables();
    // more royalties than anyone digs
    poor[2].revenue[ROYALTIES].revenue = 5.0;
    let mut t = with_tables(poor);
    let got = switch(&mut t, "section.fiscal", 1.0);
    assert!(matches!(&got, Err(EditError::NoStart { detail, .. }) if detail.contains("country 2")));
    assert_eq!(canonical(0, &w), before);
    let mut t = with_tables(tables());
    switch(&mut t, "section.fiscal", 0.0).unwrap();
    assert!(t.fiscal.is_none());
    switch(&mut t, "section.fiscal", 1.0).unwrap();
    let on = canonical(0, &t);
    switch(&mut t, "section.fiscal", 1.0).unwrap();
    assert_eq!(canonical(0, &t), on);
    assert_eq!(
        switch(&mut t, "section.consumption", 1.0),
        Err(EditError::AfterFiscal("section.consumption".into()))
    );
}
