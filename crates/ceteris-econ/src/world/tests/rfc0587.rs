//! The tests of RFCs 0587 and 0588: a government that buys its own goods, for consumption and for
//! investment.

use super::*;
use crate::edit::apply_edit;
use crate::fiscal::{BUYING, INFRASTRUCTURE, PERSONAL_INCOME, Purchases, VAT};
use crate::fiscal_start::{CountryStart, Revenue};
use crate::fixture::invest_world;
use crate::inputs::CurrencyMap;
use crate::sections::switch;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

/// Income taxes of 20% and VAT of 10% of GDP, all spent, `consumed` of it on what governments
/// consume and 3% on infrastructure.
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
    s.spending[0] = 0.27 - consumed;
    s.spending[INFRASTRUCTURE] = 0.03;
    for &k in BUYING[0] {
        s.spending[k] = consumed / 4.0;
    }
    s
}

/// The fixture whose government buys 15% of final demand, with fiscal tables; the last country
/// spends less on consumption than that.
pub(super) fn off() -> EconWorld {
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

pub(super) fn on() -> EconWorld {
    let mut w = off();
    switch(&mut w, "section.fiscal", 1.0).unwrap();
    w
}

fn run(w: EconWorld, ticks: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

fn purchases(w: &EconWorld) -> &Purchases {
    w.fiscal.as_ref().unwrap().purchases.as_ref().unwrap()
}

/// What each account holds for the next month's purchases.
fn aside(w: &EconWorld) -> Vec<i128> {
    let reserve = purchases(w).reserve.iter();
    reserve.map(|r| r.iter().sum()).collect()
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
    let (p, held) = (purchases(&with).clone(), aside(&with));
    let all = |w: &EconWorld| -> i128 {
        let accounts = 0..w.ledger.n_accounts() as u32;
        accounts.map(|a| w.ledger.money_wide(AccountId(a))).sum()
    };
    assert_eq!(all(&with), all(&without));
    for (c, &held) in held.iter().enumerate() {
        assert_eq!(money(&without, c) - money(&with, c), held as f64);
        let gdp = with.inputs().base_gdp()[c] * MINOR_PER_UNIT;
        let consumed = if c < last { 0.2 } else { 0.06 };
        for (b, spent) in [consumed, 0.03].into_iter().enumerate() {
            let want = p.share[c][b] * spent * gdp;
            assert!((p.reserve[c][b] as f64 / want - 1.0).abs() < 1e-9);
        }
        // the investment share is larger than what any of them spends on infrastructure
        assert_eq!(
            (c < last, c == last),
            (p.taken[c][0] == 1.0, p.share[c][0] == 1.0)
        );
        assert!(p.taken[c][1] > 0.0 && p.taken[c][1] < 1.0 && p.share[c][1] == 1.0);
    }
    let (a, b) = (run(without, 1), run(with, 1));
    for (cell, (x, y)) in a.markets.demand.iter().zip(&b.markets.demand).enumerate() {
        assert!((x - y).abs() <= 1e-9 * x.abs(), "cell {cell}: {x} and {y}");
    }
    for (paid, aside) in bought(&b).into_iter().zip(held) {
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
    let paid = bought(&w);
    for (c, b) in w.scratch.fiscal.budgets.iter().enumerate() {
        assert_eq!(b.interest, 0);
        assert!(b.purchases > 0 && b.transfers() > 0);
        let unspent = aside(&start)[c] - paid[c];
        assert!((aside(&w)[c] - b.purchases - unspent).abs() <= 1, "{c}");
    }
    let later = run(on(), 12);
    let next = run(on(), 13);
    for (paid, aside) in bought(&next).into_iter().zip(aside(&later)) {
        assert!(filled(paid, aside), "{paid} of {aside}");
    }
}

/// More spending on defence or infrastructure buys goods; more pensions reach pops, who spend them. The budget rule (RFC 0617)
/// is off, since it spreads its adjustment over all categories.
#[test]
fn defence_buys_goods_and_pensions_reach_pops() {
    let on = || {
        let mut w = on();
        w.fiscal.as_mut().unwrap().rule.clear();
        w
    };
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
    let (defence, pensions, roads) = (after(4), after(0), after(INFRASTRUCTURE));
    assert_eq!(pensions.purchases, base.purchases);
    assert!(((pensions.transfers() - base.transfers()) as f64 / extra - 1.0).abs() < 1e-6);
    let share = purchases(&on()).share[0][0];
    assert!(share > 0.5 && share < 1.0, "{share}");
    let more = (defence.purchases - base.purchases) as f64;
    assert!(
        (more / (share * extra) - 1.0).abs() < 1e-6,
        "{more} of {extra}"
    );
    let more = (roads.purchases - base.purchases) as f64;
    assert!((more / extra - 1.0).abs() < 1e-6, "{more} of {extra}");
}

/// The consumption rule keeps the first month's demand too. With capital on, enterprises hand over
/// the government's part of their orders and capital, and what they make stays. What is set aside
/// survives a snapshot and follows a change of unit.
#[test]
fn purchases_stand_with_the_other_sections_and_in_a_snapshot() {
    let sections = |w: EconWorld, names: &[&str]| {
        let mut without = w;
        for s in names {
            switch(&mut without, s, 1.0).unwrap();
        }
        let mut with = without.clone();
        switch(&mut with, "section.fiscal", 1.0).unwrap();
        (without, with)
    };
    let (without, with) = sections(off(), &["section.currencies", "section.consumption"]);
    let (a, b) = (run(without, 1), run(with, 1));
    for (cell, (x, y)) in a.markets.demand.iter().zip(&b.markets.demand).enumerate() {
        assert!((x - y).abs() <= 1e-9 * x.abs(), "cell {cell}: {x} and {y}");
    }
    let names = [
        "section.currencies",
        "section.capital",
        "section.investment_rule",
    ];
    let (without, with) = sections(off(), &names);
    let (inp, ng) = (with.inputs(), with.inputs().n_goods());
    let [mut all, mut left] = [vec![0.0; ng], vec![0.0; ng]];
    for e in 0..inp.n_enterprises() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        let own = 1.0 - purchases(&with).taken[c][1];
        let (before, after) = (
            without.capital.as_ref().unwrap(),
            with.capital.as_ref().unwrap(),
        );
        before.need(e, &mut all);
        after.need(e, &mut left);
        for (x, y) in all.iter().zip(&left) {
            assert!(
                (x * own - y).abs() <= 1e-12 * x,
                "enterprise {e}: {x} and {y}"
            );
        }
        assert!((after.factor(e, 0.6) - 1.0).abs() < 1e-12);
    }
    let mut w = run(with, 12);
    let (bytes, mut back) = round_trip(&w);
    assert_eq!(back.fiscal, w.fiscal);
    assert_eq!(canonical(12, &back), bytes);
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

/// Where the government buys its own goods and enterprises buy their investment goods, what a pop buys is its
/// households' demand for the whole of what the consumption rule lets it spend, and nothing at fixed shares (RFC 0480 D4,
/// #1348). A government that buys less than its share leaves the rest to its pops.
#[test]
fn the_consumption_rule_covers_households_alone() {
    let mut w = off();
    for s in [
        "section.currencies",
        "section.consumption",
        "section.capital",
        "section.fiscal",
    ] {
        switch(&mut w, s, 1.0).unwrap();
    }
    let mut w = run(w, 6);
    let (balance, mut rule): (Vec<i64>, _) = (
        (w.layout.accounts.pop.iter())
            .map(|&a| w.ledger.money(a))
            .collect(),
        w.consumption.clone().unwrap(),
    );
    crate::systems::demand(&mut w);
    let (inp, ng) = (w.inputs().clone(), w.inputs().n_goods());
    let price = |i: usize| &w.price_index[i * ng..(i + 1) * ng];
    let allowed = rule.step(|k| (balance[k], 0), |_, x| x);
    let mut households = 0;
    for k in 0..balance.len() {
        let i = inp.pops.province[k] as usize;
        let allowed = allowed[k];
        let bought = &w.scratch.pop_demand[k * ng..(k + 1) * ng];
        let spent: f64 = bought.iter().zip(price(i)).map(|(x, p)| x * p).sum();
        assert!(
            (spent - allowed).abs() <= 1e-9 * allowed,
            "pop {k}: {spent} of {allowed}"
        );
        if purchases(&w).taken[inp.country_of(i)][0] < 1.0 {
            continue;
        }
        households += usize::from(allowed > 0.0);
        let people = w.people.population[k];
        let c = inp.country_of(i);
        let mut alone = vec![0.0; ng];
        let at = w.layout.pigl_at(&inp, &w.params, i, price(i));
        at.demand(
            &w.layout.pigl[c],
            price(i),
            allowed / people,
            w.layout.sigma_income[c],
            &mut alone,
        );
        for (g, (x, y)) in bought.iter().zip(&alone).enumerate() {
            assert!(
                (x - y * people).abs() <= 1e-9 * x.abs(),
                "pop {k}, good {g}: {x} and {}",
                y * people
            );
        }
    }
    assert!(households > 0 && households < inp.n_pops());
}
