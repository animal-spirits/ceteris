//! RFC 0553's unit tests: the export tax (ADR 0908), the money-stock scale (ADR 0909) and the
//! growth of money with output that uses it (ADR 1011), the government purchase (ADR 0910) and
//! fixed prices (ADR 0911).

use super::*;
use crate::edit::{EditError, apply_edit, tariff_inputs};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

fn edit(kind: EditKind, target: &str, value: f64) -> Edit {
    Edit {
        tick: 0,
        source: EditSource::User,
        god: kind == EditKind::State,
        kind,
        target: target.into(),
        value,
        op: EditOp::Set,
        query: None,
    }
}

fn policy(target: &str, value: f64) -> Edit {
    edit(EditKind::Policy, target, value)
}

fn sim(w: EconWorld) -> Sim<EconWorld> {
    Sim::new(w, crate::systems::schedule(), crate::systems::SEED)
}

fn balances(w: &EconWorld) -> Vec<i128> {
    (0..w.ledger.n_accounts() as u32)
        .map(|a| w.ledger.money_wide(AccountId(a)))
        .collect()
}

fn entries(w: &EconWorld, flow: Flow) -> Vec<Entry> {
    w.ledger
        .journal()
        .iter()
        .filter(|x| x.flow == flow)
        .copied()
        .collect()
}

// ---- ADR 0908: the export tax ----

/// A tax of country 0 on its sales to country 1 in group 0 and a subsidy in group 1 post under
/// EXPORT_TAX between country 0's gateways and its rebate account, the tax out of the gateway
/// and the subsidy into it, the gateways still net to zero (the tick's invariants), and the
/// postings are the dispatch's export tax to the rounding of its legs.
#[test]
fn an_export_tax_and_a_subsidy_post_between_the_exporters_gateways_and_rebate_account() {
    let mut s = sim(world());
    s.run_until(2).unwrap();
    let w = s.world_mut();
    apply_edit(w, &policy("export_tax.0.1.0", 0.1)).unwrap();
    apply_edit(w, &policy("export_tax.0.1.1", -0.1)).unwrap();
    assert_eq!(w.inputs().wedges.export_rate(1, 0, 0), 0.1);
    assert_eq!(w.inputs().wedges.export_rate(1, 0, 1), -0.1);
    assert_eq!(w.inputs().wedges.export_rate(0, 1, 0), 0.0);
    s.step().unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    let acc = &w.layout.accounts;
    let ours: Vec<AccountId> = (0..acc.gateway.len())
        .filter(|&a| w.inputs().network.gateway_country[a] == 0)
        .map(|a| acc.gateway[a])
        .collect();
    let posted = entries(w, EXPORT_TAX);
    let tax: i64 = (posted.iter())
        .filter(|x| x.to == acc.rebate[0])
        .inspect(|x| assert!(ours.contains(&x.from), "{x:?}"))
        .map(|x| x.amount)
        .sum();
    let subsidy: i64 = (posted.iter())
        .filter(|x| x.from == acc.rebate[0])
        .inspect(|x| assert!(ours.contains(&x.to), "{x:?}"))
        .map(|x| x.amount)
        .sum();
    assert_eq!(
        posted.len(),
        (posted.iter())
            .filter(|x| x.to == acc.rebate[0] || x.from == acc.rebate[0])
            .count(),
        "only country 0's rebate account takes export taxes"
    );
    assert!(tax > 0 && subsidy > 0, "tax {tax}, subsidy {subsidy}");
    let want: f64 = (w.scratch.sourced.iter())
        .flat_map(|r| r.export_tax.iter())
        .sum::<f64>()
        * MINOR_PER_UNIT;
    let legs = (2 * acc.gateway.len() * w.scratch.sourced.len()) as f64;
    assert!(
        ((tax - subsidy) as f64 - want).abs() <= legs,
        "{tax} - {subsidy} vs {want}"
    );
    for &a in &acc.gateway {
        assert_eq!(w.ledger.money_wide(a), 0);
    }
}

/// Under the currency layer, with the exporter's currency at 2, the tax a gateway pays its
/// rebate account is the dispatch's export tax in the gateway's currency: the split of the
/// gateway's receipts weighs origins and tax in one currency.
#[test]
fn an_export_tax_under_a_currency_is_split_from_the_gateway_in_one_currency() {
    let nc = world().inputs().n_countries();
    let mut w = world().with_currencies((0..nc as u32).collect());
    let cur = w.currencies.as_mut().unwrap();
    let k = cur.of_country[0] as usize;
    cur.e[k] = 2.0;
    let mut s = sim(w);
    apply_edit(s.world_mut(), &policy("export_tax.0.1.0", 0.2)).unwrap();
    s.step().unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    let acc = &w.layout.accounts;
    let e = w.currencies.as_ref().unwrap().e[k];
    let ours: Vec<usize> = (0..acc.gateway.len())
        .filter(|&a| w.inputs().network.gateway_country[a] == 0)
        .collect();
    let paid: i64 = (entries(w, EXPORT_TAX).iter())
        .filter(|x| x.to == acc.rebate[0])
        .map(|x| x.amount)
        .sum();
    let want: f64 = (w.scratch.sourced.iter())
        .map(|r| ours.iter().map(|&a| r.export_tax[a].max(0.0)).sum::<f64>())
        .sum::<f64>()
        / e
        * MINOR_PER_UNIT;
    let legs = (ours.len() * w.scratch.sourced.len()) as f64;
    assert!(want > legs, "no export tax: {want}");
    assert!((paid as f64 - want).abs() <= legs, "{paid} vs {want}");
}

/// An export-tax table of zeros moves no money and no goods: every balance, price and wage is
/// the untaxed run's, bit for bit, over a year. A world never edited writes no export-tax
/// block, and a taxed one restores its table.
#[test]
fn an_export_tax_of_zero_changes_nothing_and_the_table_round_trips() {
    let mut zeros = world();
    let mut wedges = zeros.inputs().wedges.clone();
    wedges.export_tax = vec![0.0; wedges.tariff.len()];
    zeros.set_wedges(wedges);
    let (mut a, mut b) = (sim(world()), sim(zeros));
    a.run_until(12).unwrap();
    b.run_until(12).unwrap();
    let (a, b) = (a.world(), b.world());
    assert_eq!(balances(a), balances(b));
    assert_eq!(a.markets.price, b.markets.price);
    assert_eq!(a.wage, b.wage);
    assert!(entries(b, EXPORT_TAX).iter().all(|x| x.amount == 0));

    let plain = world();
    let n = plain.inputs().wedges.tariff.len();
    let mut taxed = world();
    apply_edit(&mut taxed, &policy("export_tax.1.0.1", 0.25)).unwrap();
    // the taxed world writes 3 n wedge values, the plain one n
    let len = |w: &EconWorld| canonical(0, w).len();
    assert_eq!(len(&taxed), len(&plain) + 2 * n * 4);
    let (bytes, back) = round_trip(&taxed);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(
        back.inputs().wedges.export_tax,
        taxed.inputs().wedges.export_tax
    );
    assert!(back.inputs().wedges.ntb.is_empty());
}

/// #1692 and #1718: a tariff that is no rate and a barrier that is no iceberg factor, in `f64` or
/// as the table's `f32`, are refused before anything changes, as an export tax is.
#[test]
fn tariff_and_ntb_edits_out_of_range_are_refused_before_anything_changes() {
    let mut w = world();
    let tables = |w: &EconWorld| {
        let x = &w.inputs().wedges;
        (x.tariff.clone(), x.ntb.clone())
    };
    let before = tables(&w);
    let not_rates = [
        -1.0,
        -1.5,
        -0.999_999_999,
        1e40,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let not_factors = [0.5, 0.0, -2.0, 1e40, f64::NAN, f64::INFINITY];
    let edits = not_rates
        .map(|v| ("tariff.0.1.0", v))
        .into_iter()
        .chain(not_factors.map(|v| ("ntb.0.1.0", v)));
    for (target, v) in edits {
        let e = policy(target, v);
        let refused = EditError::OutOfRange(target.into());
        assert_eq!(apply_edit(&mut w, &e), Err(refused.clone()), "{target} {v}");
        assert_eq!(tariff_inputs(w.inputs(), &[e]).err(), Some(refused));
    }
    assert_eq!(tables(&w), before);
    // an import subsidy is a rate, and a barrier of 1 is none
    apply_edit(&mut w, &policy("tariff.0.1.0", -0.5)).unwrap();
    apply_edit(&mut w, &policy("ntb.0.1.0", 1.0)).unwrap();
    assert_eq!(w.inputs().wedges.tariff[2], -0.5);
}

#[test]
fn export_tax_edits_out_of_range_are_refused_before_anything_changes() {
    let mut w = world();
    let nc = w.inputs().n_countries();
    let past = format!("export_tax.{nc}.0.0");
    for (target, v) in [
        ("export_tax.0.0.0", 0.1),
        (past.as_str(), 0.1),
        ("export_tax.0.1.2", 0.1),
        ("export_tax.0.1.0", -1.0),
        ("export_tax.0.1.0", -1.5),
        ("export_tax.0.1.0", -0.999_999_999),
        ("export_tax.0.1.0", f64::NAN),
        ("export_tax.0.1.0", f64::INFINITY),
        // finite in f64, infinite as the table's f32
        ("export_tax.0.1.0", 1e40),
    ] {
        assert_eq!(
            apply_edit(&mut w, &policy(target, v)),
            Err(EditError::OutOfRange(target.into())),
            "{target} {v}"
        );
    }
    assert!(w.inputs().wedges.export_tax.is_empty());
    let mul = Edit {
        op: EditOp::Mul,
        ..policy("export_tax.0.1.0", 2.0)
    };
    assert_eq!(
        apply_edit(&mut w, &mul),
        Err(EditError::MulNotSupported("export_tax.0.1.0".into()))
    );
    let query = Edit {
        query: Some("country == 0".into()),
        ..policy("export_tax.0.1.0", 0.1)
    };
    assert_eq!(apply_edit(&mut w, &query), Err(EditError::QueryNeedsState));
    assert!(w.inputs().wedges.export_tax.is_empty());
    // the long-run network carries it as it carries tariffs (14.7)
    let inputs = tariff_inputs(w.inputs(), &[policy("export_tax.0.1.1", 0.2)]).unwrap();
    assert_eq!(inputs.wedges.export_rate(1, 0, 1), 0.2);
    assert_eq!(
        tariff_inputs(w.inputs(), &[mul]).map(drop),
        Err(EditError::MulNotSupported("export_tax.0.1.0".into()))
    );
}

/// Tariff and export-tax edits at one tick share one kernel rebuild, and leave the world as
/// applying them one by one.
#[test]
fn tariff_and_export_tax_edits_at_one_tick_equal_one_by_one() {
    let log = [
        policy("tariff.0.1.0", 0.25),
        policy("export_tax.1.0.0", 0.1),
        policy("export_tax.0.1.1", -0.2),
        policy("tariff.1.0.1", 0.05),
    ];
    let mut together = world();
    crate::edit::apply_due(&mut together, &log, 0).unwrap();
    let mut apart = world();
    for e in &log {
        apply_edit(&mut apart, e).unwrap();
    }
    assert_eq!(canonical(0, &together), canonical(0, &apart));
    let (mut a, mut b) = (sim(together), sim(apart));
    a.run_until(3).unwrap();
    b.run_until(3).unwrap();
    assert_eq!(a.state_hash(), b.state_hash());
}

// ---- ADR 0909: the money-stock scale ----

fn state(target: &str, value: f64) -> Edit {
    edit(EditKind::State, target, value)
}

/// `money_scale.0` multiplies every balance but the mint's by lambda to the nearest minor
/// unit, the mint taking minus the sum, so the money identity is exact; the consumption rule's
/// carried balances and a pending one-off scale too; the sector matrices of the tick after
/// close with the scale an other change in volume.
#[test]
fn a_money_scale_multiplies_every_balance_and_keeps_the_money_identity() {
    let mut w = fiscal_world();
    crate::sections::switch(&mut w, "section.consumption", 1.0).unwrap();
    let mut s = sim(w);
    s.run_until(3).unwrap();
    let mut view = crate::sfc::LedgerView::new(s.world());
    let w = s.world_mut();
    apply_edit(w, &policy("one_off.0", 2.0)).unwrap();
    let before = balances(w);
    let after = w.consumption.as_ref().unwrap().after.clone();
    let one_off = w.fiscal.as_ref().unwrap().one_off.clone();
    let mint = w.layout.accounts.mint;
    let issued = w.money_issued();
    let lambda = 1.1;
    apply_edit(w, &state("money_scale.0", lambda)).unwrap();
    let now = balances(w);
    let exact = |x: i128| crate::exact::scale(x, lambda, 1.0).unwrap();
    for (a, (&b, &n)) in before.iter().zip(&now).enumerate() {
        if a != mint.0 as usize {
            assert_eq!(n, exact(b), "account {a}");
        }
    }
    assert_eq!(now.iter().sum::<i128>(), 0);
    assert!(
        ((w.money_issued() / issued) - lambda).abs() < 1e-9,
        "{} vs {issued}",
        w.money_issued()
    );
    let c = w.consumption.as_ref().unwrap();
    for (k, (&x, &y)) in after.iter().zip(&c.after).enumerate() {
        assert_eq!(i128::from(y), exact(i128::from(x)), "pop {k}");
    }
    let g = w.fiscal.as_ref().unwrap();
    assert!(one_off[0] > 0);
    assert_eq!(i128::from(g.one_off[0]), exact(i128::from(one_off[0])));
    assert!(entries(w, MONEY_SCALE).iter().all(|x| x.from == mint));
    s.step().unwrap_or_else(|v| panic!("{v}"));
    // the scale's postings belong to the tick after its boundary
    assert!(!entries(s.world(), MONEY_SCALE).is_empty());
    let m = view.tick(s.world()).expect("no account opened");
    assert!(m.iter().all(|m| m.closes()), "{m:?}");
    s.step().unwrap_or_else(|v| panic!("{v}"));
    assert!(entries(s.world(), MONEY_SCALE).is_empty());
    let m = view.tick(s.world()).expect("no account opened");
    assert!(m.iter().all(|m| m.closes()));
}

/// A scale's postings are carried into the tick after its boundary once: at the next boundary
/// a scale that posts nothing leaves that tick's journal with none, and two scales at one
/// boundary are both carried; the sector matrices close throughout.
#[test]
fn a_later_money_scale_carries_only_the_postings_of_its_own_boundary() {
    let mut s = sim(fiscal_world());
    s.run_until(2).unwrap();
    let mut view = crate::sfc::LedgerView::new(s.world());
    apply_edit(s.world_mut(), &state("money_scale.0", 1.1)).unwrap();
    s.step().unwrap_or_else(|v| panic!("{v}"));
    assert!(!entries(s.world(), MONEY_SCALE).is_empty());
    let m = view.tick(s.world()).expect("no account opened");
    assert!(m.iter().all(|m| m.closes()), "{m:?}");
    // a scale of 1 changes no balance and posts nothing
    apply_edit(s.world_mut(), &state("money_scale.0", 1.0)).unwrap();
    s.step().unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(entries(s.world(), MONEY_SCALE), []);
    let m = view.tick(s.world()).expect("no account opened");
    assert!(m.iter().all(|m| m.closes()), "{m:?}");
    apply_edit(s.world_mut(), &state("money_scale.0", 1.2)).unwrap();
    let one = entries(s.world(), MONEY_SCALE);
    apply_edit(s.world_mut(), &state("money_scale.0", 0.9)).unwrap();
    let both = entries(s.world(), MONEY_SCALE);
    assert!(!one.is_empty() && both.len() > one.len());
    s.step().unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(entries(s.world(), MONEY_SCALE), both);
    let m = view.tick(s.world()).expect("no account opened");
    assert!(m.iter().all(|m| m.closes()), "{m:?}");
}

/// A scale made before the run opens, whose postings the first tick takes over, is in the
/// snapshot of tick 0: stepping again from it gives the same journal, matrices and hash
/// (#1721). Without a scale waiting the snapshot has no such section.
#[test]
fn a_money_scale_before_the_run_survives_a_seek_to_its_start() {
    let plain = canonical(0, &fiscal_world());
    let mut w = fiscal_world();
    apply_edit(&mut w, &state("money_scale.0", 1.1)).unwrap();
    let posted = entries(&w, MONEY_SCALE);
    assert!(!posted.is_empty());
    let section = 4 + 3 * 4 + posted.len() * (4 + 4 + 8);
    assert!(canonical(0, &w).len() >= plain.len() + section);
    let mut s = sim(w);
    let mut first = Vec::new();
    for pass in 0..2 {
        s.seek(0).unwrap();
        // opened on the balances before the scale, whose postings are the first tick's
        let mut view = crate::sfc::LedgerView::new(&fiscal_world());
        s.step().unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(entries(s.world(), MONEY_SCALE), posted, "pass {pass}");
        let m = view.tick(s.world()).expect("no account opened");
        assert!(m.iter().all(|m| m.closes()), "pass {pass}");
        let journal: Vec<Entry> = s.world().ledger.journal().iter().copied().collect();
        let state = canonical(1, s.world());
        if pass == 0 {
            first = vec![(journal, state)];
        } else {
            assert_eq!(first, [(journal, state)]);
        }
    }
}

/// The anchored rule's I0 and M0 are not re-taken at a scale; before the first repricing the
/// scale takes them first, at the money before it.
#[test]
fn a_money_scale_leaves_the_anchors_base_and_takes_it_first_at_tick_zero() {
    let anchored = || {
        let trade = TradeParams {
            anchor: Some(ceteris_trade::PriceAnchor::default()),
            ..TradeParams::default()
        };
        EconWorld::new(Arc::new(small_world()), EconParams::default(), trade)
    };
    let mut w = anchored();
    assert_eq!(w.anchor_base, None);
    let issued = w.money_issued();
    apply_edit(&mut w, &state("money_scale.0", 2.0)).unwrap();
    let base = w.anchor_base.expect("taken before the scale");
    assert_eq!(base.1, issued);
    assert!((w.money_issued() / issued - 2.0).abs() < 1e-12);

    let mut s = sim(anchored());
    s.run_until(4).unwrap();
    let base = s.world().anchor_base;
    assert!(base.is_some());
    apply_edit(s.world_mut(), &state("money_scale.0", 1.5)).unwrap();
    assert_eq!(s.world().anchor_base, base);
    s.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(s.world().anchor_base, base);
}

#[test]
fn money_scale_edits_out_of_range_are_refused_before_anything_changes() {
    let mut w = world();
    let nc = w.inputs().n_countries();
    let before = canonical(0, &w);
    let past = format!("money_scale.{nc}");
    for (target, v) in [
        (past.as_str(), 2.0),
        ("money_scale.0", 0.0),
        ("money_scale.0", -1.0),
        ("money_scale.0", f64::NAN),
        ("money_scale.0", f64::INFINITY),
        // narrow pop balances leave i64
        ("money_scale.0", 1e300),
    ] {
        assert_eq!(
            apply_edit(&mut w, &state(target, v)),
            Err(EditError::OutOfRange(target.into())),
            "{target} {v}"
        );
    }
    let mul = Edit {
        op: EditOp::Mul,
        ..state("money_scale.0", 2.0)
    };
    assert_eq!(
        apply_edit(&mut w, &mul),
        Err(EditError::MulNotSupported("money_scale.0".into()))
    );
    let query = Edit {
        query: Some("country == 0".into()),
        ..state("money_scale.0", 2.0)
    };
    assert_eq!(apply_edit(&mut w, &query), Err(EditError::QueryNeedsState));
    assert_eq!(canonical(0, &w), before);
    assert!(w.scratch.money_scaled.is_none());
}

// ---- ADR 0910: the government purchase ----

/// The traded and the local good each country 0 buys: the first traded good and the first
/// local one.
fn bought(w: &EconWorld) -> (usize, usize) {
    (0, w.inputs().goods.traded)
}

/// `final_demand.0.<g>` makes country 0's government buy at each E3, every tick until set
/// again: it pays its destination markets under FINAL_DEMAND, at most its standing amount and
/// split over the country's provinces, consumes what it receives, and keeps what is not
/// filled; 0 ends it. The run keeps its invariants, survives a snapshot and replays.
#[test]
fn a_government_purchase_pays_its_markets_every_tick_until_set_to_zero() {
    let mut s = sim(fiscal_world());
    s.run_until(2).unwrap();
    let (traded, local) = bought(s.world());
    let (v_traded, v_local) = (50.0, 20.0);
    let w = s.world_mut();
    apply_edit(w, &policy(&format!("final_demand.0.{traded}"), v_traded)).unwrap();
    apply_edit(w, &policy(&format!("final_demand.0.{local}"), v_local)).unwrap();
    assert!(w.government_buyers());
    let total = ((v_traded + v_local) * MINOR_PER_UNIT) as i64;
    for _ in 0..3 {
        s.step().unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        let acc = &w.layout.accounts;
        let paid = entries(w, FINAL_DEMAND);
        let ours: Vec<AccountId> = (0..w.inputs().n_provinces())
            .filter(|&i| w.inputs().country_of(i) == 0)
            .map(|i| acc.market[i])
            .collect();
        assert!(!paid.is_empty());
        for x in &paid {
            assert_eq!(x.from, acc.government[0]);
            assert!(ours.contains(&x.to), "{x:?}");
        }
        let sum: i64 = paid.iter().map(|x| x.amount).sum();
        assert!(sum > 0 && sum <= total, "{sum} of {total}");
        let gov = acc.government[0];
        assert!((0..w.inputs().n_goods()).all(|g| w.ledger.goods(gov, g) == 0.0));
    }
    // a snapshot carries the standing purchases and the government buyers' pipeline
    let (bytes, back) = round_trip(s.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.fiscal, s.world().fiscal);
    assert_eq!(back.pipeline.n_buyers(), s.world().pipeline.n_buyers());
    let w = s.world_mut();
    apply_edit(w, &policy(&format!("final_demand.0.{traded}"), 0.0)).unwrap();
    apply_edit(w, &policy(&format!("final_demand.0.{local}"), 0.0)).unwrap();
    s.step().unwrap_or_else(|v| panic!("{v}"));
    assert!(entries(s.world(), FINAL_DEMAND).is_empty());
    assert!(s.world().scratch.gov_spend.is_empty());
    s.run_until(s.tick() + 4).unwrap_or_else(|v| panic!("{v}"));
}

/// #1718: a snapshot whose standing purchases the pipeline has no government buyers for, or
/// that are not amounts of these inputs' goods, does not decode.
#[test]
fn a_snapshot_with_standing_purchases_and_no_buyers_is_refused() {
    let refused = |change: &dyn Fn(&mut EconWorld)| {
        let mut w = fiscal_world();
        change(&mut w);
        let bytes = canonical(0, &w);
        decode_canonical_with(&bytes, |d| fiscal_world().restore(d))
            .err()
            .map(|e| e.0)
    };
    let cells = |w: &EconWorld| w.inputs().n_countries() * w.inputs().n_goods();
    assert_eq!(refused(&|w| w.set_final_demand(0, 0, 5)), None);
    let why = refused(&|w| {
        let mut demand = vec![0; cells(w)];
        demand[0] = 5;
        w.fiscal.as_mut().unwrap().final_demand = demand;
    });
    assert!(why.unwrap().contains("buyers of the standing purchases"));
    let why = refused(&|w| {
        w.set_final_demand(0, 0, 5);
        w.fiscal.as_mut().unwrap().final_demand[1] = -5;
    });
    assert!(why.unwrap().contains("a standing purchase of -5"));
    let why = refused(&|w| {
        w.set_final_demand(0, 0, 5);
        let twice = vec![5; 2 * cells(w)];
        w.fiscal.as_mut().unwrap().final_demand = twice;
    });
    assert!(why.unwrap().contains("standing purchases"));
}

/// A government built with a standing purchase opens the government buyers as the edit does:
/// the world is the edited one's, and runs as it does.
#[test]
fn with_fiscal_opens_the_buyers_of_a_standing_purchase() {
    let base = || {
        let nc = world().inputs().n_countries();
        (monetary_sim().world().clone(), government(nc))
    };
    let (w, g) = base();
    let ng = w.inputs().n_goods();
    let minor = (40.0 * MINOR_PER_UNIT) as i64;
    let mut edited = w.with_fiscal(g);
    edited.set_final_demand(0, 0, minor);
    let (w, mut g) = base();
    g.final_demand = vec![0; g.fiscal.len() * ng];
    g.final_demand[0] = minor;
    let built = w.with_fiscal(g);
    assert!(built.government_buyers());
    assert_eq!(canonical(0, &built), canonical(0, &edited));
    let (mut a, mut b) = (sim(built), sim(edited));
    a.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    b.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(a.state_hash(), b.state_hash());
}

/// A run with a standing purchase is the same from a snapshot as straight through, and at one
/// thread as at four.
#[test]
fn a_government_purchase_replays_across_threads_and_a_snapshot() {
    let (at, until) = (1, 10);
    let start = || {
        let mut s = sim(fiscal_world());
        s.run_until(at).unwrap();
        apply_edit(s.world_mut(), &policy("final_demand.0.0", 40.0)).unwrap();
        s
    };
    let run = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let mut s = start();
            s.run_until(until).unwrap();
            s.state_hash()
        })
    };
    assert_eq!(run(1), run(4));
    let mut through = start();
    through.run_until(4).unwrap();
    let bytes = canonical(through.tick(), through.world());
    let record = |sim: &mut Sim<EconWorld>| {
        let mut out = Vec::new();
        while sim.tick() < until {
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            out.push(sim.state_hash());
        }
        out
    };
    let continuous = record(&mut through);
    let mut back = sim(fiscal_world());
    back.load(&bytes).unwrap();
    assert_eq!(record(&mut back), continuous);
}

#[test]
fn final_demand_edits_need_the_fiscal_system_and_a_finite_amount() {
    assert_eq!(
        apply_edit(&mut world(), &policy("final_demand.0.0", 1.0)),
        Err(EditError::NeedsSection {
            target: "final_demand.0.0".into(),
            needs: "fiscal policy".into(),
        })
    );
    let mut w = fiscal_world();
    let (nc, ng) = (w.inputs().n_countries(), w.inputs().n_goods());
    let (country, good) = (
        format!("final_demand.{nc}.0"),
        format!("final_demand.0.{ng}"),
    );
    for (target, v) in [
        (country.as_str(), 1.0),
        (good.as_str(), 1.0),
        ("final_demand.0.0", -1.0),
        ("final_demand.0.0", f64::NAN),
        ("final_demand.0.0", f64::INFINITY),
        ("final_demand.0.0", 1e300),
    ] {
        assert_eq!(
            apply_edit(&mut w, &policy(target, v)),
            Err(EditError::OutOfRange(target.into())),
            "{target} {v}"
        );
    }
    let mul = Edit {
        op: EditOp::Mul,
        ..policy("final_demand.0.0", 2.0)
    };
    assert_eq!(
        apply_edit(&mut w, &mul),
        Err(EditError::MulNotSupported("final_demand.0.0".into()))
    );
    let query = Edit {
        query: Some("country == 0".into()),
        ..policy("final_demand.0.0", 1.0)
    };
    assert_eq!(apply_edit(&mut w, &query), Err(EditError::QueryNeedsState));
    assert!(!w.fiscal.as_ref().unwrap().buys());
    assert!(!w.government_buyers());
    // 0 is a standing amount of nothing: accepted, and opens nothing
    apply_edit(&mut w, &policy("final_demand.0.0", 0.0)).unwrap();
    assert!(!w.government_buyers());
}

// ---- ADR 0911: fixed prices ----

fn switch(target: &str, value: f64) -> Edit {
    edit(EditKind::Switch, target, value)
}

/// Under `econ.fixed_prices` no posted price, wage or pi^e moves over 120 ticks, while
/// employment follows demand; the switch survives a snapshot.
#[test]
fn fixed_prices_hold_every_price_wage_and_expectation_for_120_ticks() {
    let mut w = world();
    apply_edit(&mut w, &switch("econ.fixed_prices", 1.0)).unwrap();
    assert!(w.params().fixed_prices);
    let (price, wage) = (w.markets.price.clone(), w.wage.clone());
    let mut s = sim(w);
    let mut employment = Vec::new();
    for t in 1..=120 {
        s.run_until(t).unwrap_or_else(|v| panic!("tick {t}: {v}"));
        let w = s.world();
        assert_eq!(w.markets.price, price, "tick {t}");
        assert_eq!(w.wage, wage, "tick {t}");
        assert_eq!(w.expected_inflation, 0.0, "tick {t}");
        assert!(w.markets.expectation.iter().all(|&x| x == 0.0));
        employment.push(w.employment.clone());
    }
    assert_ne!(employment[0], employment[119], "employment never moved");
    let (bytes, back) = round_trip(s.world());
    assert_eq!(canonical(12, &back), bytes);
    assert!(back.params().fixed_prices);
    // a run without the switch reprices
    let mut free = sim(world());
    free.run_until(3).unwrap();
    assert_ne!(free.world().markets.price, price);
}

#[test]
fn fixed_prices_are_refused_with_the_anchor_or_frictionless_settings_either_way() {
    let excludes = |other: &str| EditError::Excludes {
        target: "econ.fixed_prices".into(),
        other: other.into(),
    };
    let trade = TradeParams {
        anchor: Some(ceteris_trade::PriceAnchor::default()),
        ..TradeParams::default()
    };
    let mut anchored = EconWorld::new(Arc::new(small_world()), EconParams::default(), trade);
    assert_eq!(
        apply_edit(&mut anchored, &switch("econ.fixed_prices", 1.0)),
        Err(excludes("trade.anchor"))
    );
    let mut w = world();
    apply_edit(&mut w, &switch("frictionless", 1.0)).unwrap();
    assert_eq!(
        apply_edit(&mut w, &switch("econ.fixed_prices", 1.0)),
        Err(excludes("frictionless"))
    );
    assert!(!w.params().fixed_prices);
    let mut w = world();
    apply_edit(&mut w, &switch("econ.fixed_prices", 1.0)).unwrap();
    assert_eq!(
        apply_edit(&mut w, &switch("frictionless", 1.0)),
        Err(EditError::Excludes {
            target: "frictionless".into(),
            other: "econ.fixed_prices".into(),
        })
    );
    assert!(!w.params().frictionless);
    assert_eq!(
        apply_edit(&mut world(), &switch("econ.fixed_prices", 0.5)),
        Err(EditError::OutOfRange("econ.fixed_prices".into()))
    );
    let late = Edit {
        tick: 1,
        ..switch("econ.fixed_prices", 1.0)
    };
    assert_eq!(
        apply_edit(&mut world(), &late),
        Err(EditError::SwitchAfterStart { tick: 1 })
    );
    // off is accepted with anything
    apply_edit(&mut anchored, &switch("econ.fixed_prices", 0.0)).unwrap();
}

/// ADR 1011: each country's pops' money grows by its own factor from its currency's mint, with
/// what the consumption rule carried over; the anchor's money moves with it and its index holds.
#[test]
fn money_grows_with_each_countrys_output() {
    let nc = world().inputs().n_countries();
    let mut w = world().with_currencies((0..nc as u32).collect());
    crate::sections::switch(&mut w, "section.consumption", 1.0).unwrap();
    let mut s = sim(w);
    s.run_until(3).unwrap();
    let w = s.world_mut();
    let cur = w.currencies.as_mut().unwrap();
    cur.base_index = vec![1.0; cur.mint.len()];
    cur.base_money = vec![200.0; cur.mint.len()];
    let mint =
        |w: &EconWorld, c: usize| w.ledger.money_wide(w.currencies.as_ref().unwrap().mint[c]);
    let before = balances(w);
    let after = w.consumption.as_ref().unwrap().after.clone();
    let issued: Vec<i128> = (0..nc).map(|c| mint(w, c)).collect();
    let growth: Vec<f64> = (0..nc).map(|c| 1.0 + 0.01 * c as f64).collect();
    w.grow_money(&growth);
    let now = balances(w);
    for (k, a) in w.layout.accounts.pop.iter().enumerate() {
        let by = growth[w.inputs.country_of(w.inputs.pops.province[k] as usize)];
        let want = |x: f64| (x * by).round_ties_even();
        let a = a.0 as usize;
        assert!((now[a] as f64 - want(before[a] as f64)).abs() <= 1.0, "{k}");
        let c = w.consumption.as_ref().unwrap();
        assert!(
            (c.after[k] as f64 - want(after[k] as f64)).abs() <= 1.0,
            "{k}"
        );
    }
    assert_eq!(now.iter().sum::<i128>(), before.iter().sum::<i128>());
    let cur = w.currencies.as_ref().unwrap();
    for (c, &issued) in issued.iter().enumerate() {
        let by = mint(w, c) as f64 / issued as f64;
        assert!((cur.base_money[c] / 200.0 - by).abs() < 1e-12, "{c}");
        assert!(by >= 1.0 && (c == 0) == (by == 1.0), "{c}: {by}");
    }
    assert_eq!(cur.base_index, vec![1.0; nc]);
}
