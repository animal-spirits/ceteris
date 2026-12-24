//! RFC 0587's tests: a government that buys its own goods.

use super::*;
use crate::edit::apply_edit;
use crate::fiscal::{CONSUMED, PERSONAL_INCOME, VAT};
use crate::fiscal_start::{CountryStart, Revenue};
use crate::fixture::invest_world;
use crate::inputs::CurrencyMap;
use crate::sections::switch;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

/// Income taxes of 20% and VAT of 10% of GDP, all spent, `consumed` of it on what governments
/// consume.
fn country(consumed: f64) -> CountryStart {
    let mut s = CountryStart::default();
    for (i, revenue) in [(PERSONAL_INCOME, 0.2), (VAT, 0.1)] {
        s.revenue[i] = Revenue {
            revenue,
            ..Revenue::default()
        };
    }
    s.revenue[VAT].statutory_rate = 0.2;
    s.revenue[VAT].rate_published = true;
    s.spending[0] = 0.3 - consumed;
    for k in CONSUMED {
        s.spending[k] = consumed / 4.0;
    }
    s
}

/// The fixture whose government buys 15% of final demand, with fiscal tables; the last country
/// spends less on consumption than that.
fn off() -> EconWorld {
    let mut inputs = invest_world();
    let names = &mut inputs.goods.name;
    names[1] = "Crude oil, gas and refined fuels".into();
    names[2] = "Coal and other mining".into();
    let mut tables = vec![country(0.2); inputs.n_countries()];
    tables.last_mut().unwrap().spending = country(0.06).spending;
    inputs.fiscal = Some(Arc::new(tables));
    inputs.currencies = Some(CurrencyMap {
        codes: (0..4).map(|c| format!("C{c}")).collect(),
        of_country: (0..4).collect(),
        periods: Vec::new(),
    });
    EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    )
}

fn on() -> EconWorld {
    let mut w = off();
    switch(&mut w, "section.fiscal", 1.0).unwrap();
    w
}

fn run(w: EconWorld, ticks: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// What each government paid for goods in the last tick.
fn bought(w: &EconWorld) -> Vec<i128> {
    let mut out = vec![0; w.inputs().n_countries()];
    for x in w.ledger.journal().iter().filter(|x| x.flow == FINAL_DEMAND) {
        let gov = &w.layout.accounts.government;
        out[gov.iter().position(|a| *a == x.from).unwrap()] += i128::from(x.amount);
    }
    out
}

/// Whether `paid` spends what was set `aside`, but for the orders short markets leave open.
fn filled(paid: i128, aside: i128) -> bool {
    (0.9..=1.0 + 1e-9).contains(&(paid as f64 / aside as f64))
}

fn money(w: &EconWorld, c: usize) -> f64 {
    let pops = w.layout.country_pops[c].iter();
    pops.map(|&k| w.ledger.money(w.layout.accounts.pop[k as usize]) as f64)
        .sum()
}

/// The first month buys what it buys without the section, good by good and place by place, and a
/// government pays for its share of it, or for as much as it spends on consumption.
#[test]
fn the_first_month_buys_the_same_and_governments_pay_their_share() {
    let (without, with) = (off(), on());
    let last = with.inputs().n_countries() - 1;
    let notes = with.start_notes();
    let held: Vec<_> = notes.iter().filter(|n| n.contains("held to its")).collect();
    assert!(
        held.len() == 1 && held[0].contains(&format!("country {last}:")),
        "{notes:?}"
    );
    let p = with.fiscal.as_ref().unwrap().purchases.clone().unwrap();
    let all = |w: &EconWorld| -> i128 {
        let accounts = 0..w.ledger.n_accounts() as u32;
        accounts.map(|a| w.ledger.money_wide(AccountId(a))).sum()
    };
    assert_eq!(all(&with), all(&without));
    for c in 0..=last {
        assert_eq!(money(&without, c) - money(&with, c), p.reserve[c] as f64);
        let gdp = with.inputs().base_gdp()[c] * MINOR_PER_UNIT;
        let spent = if c < last { 0.2 } else { 0.06 } * gdp;
        assert!((p.reserve[c] as f64 / (p.share[c] * spent) - 1.0).abs() < 1e-9);
        assert_eq!(c < last, p.taken[c] == 1.0);
        assert_eq!(c == last, p.share[c] == 1.0);
    }
    let (a, b) = (run(without, 1), run(with, 1));
    for (cell, (x, y)) in a.markets.demand.iter().zip(&b.markets.demand).enumerate() {
        assert!((x - y).abs() <= 1e-9 * x.abs(), "cell {cell}: {x} and {y}");
    }
    for (paid, aside) in bought(&b).into_iter().zip(p.reserve) {
        assert!(filled(paid, aside), "{paid} of {aside}");
    }
}

/// Every month a government sets aside a held part of its spending on consumption, pays pops the
/// rest, and buys goods with it in the next; what short markets leave unspent stays set aside, and
/// none of it counts against the debt.
#[test]
fn a_budget_buys_next_months_goods_and_pays_pops_the_rest() {
    let start = on();
    let w = run(start.clone(), 1);
    let aside = |w: &EconWorld| {
        w.fiscal
            .as_ref()
            .unwrap()
            .purchases
            .clone()
            .unwrap()
            .reserve
    };
    let paid = bought(&w);
    for (c, b) in w.scratch.fiscal.budgets.iter().enumerate() {
        assert_eq!(b.interest, 0);
        assert!(b.purchases > 0 && b.transfers() > 0);
        let unspent = aside(&start)[c] - paid[c];
        assert!((aside(&w)[c] - b.purchases - unspent).abs() <= 1, "{c}");
    }
    let later = run(on(), 12);
    let next = run(on(), 13);
    let aside = &later
        .fiscal
        .as_ref()
        .unwrap()
        .purchases
        .as_ref()
        .unwrap()
        .reserve;
    for (paid, &aside) in bought(&next).into_iter().zip(aside) {
        assert!(filled(paid, aside), "{paid} of {aside}");
    }
}

/// More defence spending buys goods; more pensions reach pops, who spend them.
#[test]
fn defence_buys_goods_and_pensions_reach_pops() {
    let after = |category: usize| {
        let mut s = Sim::new(on(), crate::systems::schedule(), crate::systems::SEED);
        s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        let share = s.world().fiscal.as_ref().unwrap().spending_share[0][category];
        let edit = Edit {
            tick: 0,
            source: EditSource::User,
            god: false,
            kind: EditKind::Policy,
            target: format!("spending.0.{category}"),
            value: share + 0.1,
            op: EditOp::Set,
            query: None,
        };
        apply_edit(s.world_mut(), &edit).unwrap();
        s.run_until(4).unwrap_or_else(|v| panic!("{v}"));
        s.world().scratch.fiscal.budgets[0]
    };
    let base = run(on(), 4).scratch.fiscal.budgets[0];
    let extra = 0.1 * base.revenue.iter().sum::<i128>() as f64;
    let (defence, pensions) = (after(4), after(0));
    assert_eq!(pensions.purchases, base.purchases);
    assert!(((pensions.transfers() - base.transfers()) as f64 / extra - 1.0).abs() < 1e-6);
    let share = on()
        .fiscal
        .as_ref()
        .unwrap()
        .purchases
        .as_ref()
        .unwrap()
        .share[0];
    assert!(share > 0.5 && share < 1.0, "{share}");
    let more = (defence.purchases - base.purchases) as f64;
    assert!(
        (more / (share * extra) - 1.0).abs() < 1e-6,
        "{more} of {extra}"
    );
}

/// The consumption rule and capital keep the first month's demand too, and what is set aside
/// survives a snapshot and follows a change of unit.
#[test]
fn purchases_stand_with_the_other_sections_and_in_a_snapshot() {
    let sections = |mut w: EconWorld| {
        for s in [
            "section.currencies",
            "section.capital",
            "section.consumption",
        ] {
            switch(&mut w, s, 1.0).unwrap();
        }
        w
    };
    let without = sections(off());
    let mut with = without.clone();
    switch(&mut with, "section.fiscal", 1.0).unwrap();
    let (a, b) = (run(without, 1), run(with.clone(), 1));
    for (cell, (x, y)) in a.markets.demand.iter().zip(&b.markets.demand).enumerate() {
        assert!((x - y).abs() <= 1e-9 * x.abs(), "cell {cell}: {x} and {y}");
    }
    let mut w = run(with, 12);
    let (bytes, mut back) = round_trip(&w);
    assert_eq!(back.fiscal, w.fiscal);
    assert_eq!(canonical(12, &back), bytes);
    let aside = |w: &EconWorld| {
        w.fiscal
            .as_ref()
            .unwrap()
            .purchases
            .clone()
            .unwrap()
            .reserve
    };
    let before = aside(&w);
    w.restate_local(1, 2.0, 1.0);
    assert_eq!(aside(&w)[1], 2 * before[1]);
    assert_eq!(aside(&w)[0], before[0]);
    assert!(back.scale_money(0, 3.0));
    assert_eq!(aside(&back)[0], 3 * before[0]);
}

/// A world whose final demand has no government share pays all spending to pops, as before.
#[test]
fn without_a_government_share_nothing_is_bought() {
    let mut inputs = off().inputs().clone();
    inputs.countries.gov = Rows::new(inputs.n_goods());
    inputs.countries.inv = Rows::new(inputs.n_goods());
    let mut w = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    switch(&mut w, "section.fiscal", 1.0).unwrap();
    assert!(w.fiscal.as_ref().unwrap().purchases.is_none());
    assert_eq!(bought(&run(w, 2)), [0; 4]);
}
