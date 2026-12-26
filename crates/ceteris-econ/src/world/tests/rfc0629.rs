//! The tests of RFC 0629: a run opens with the goods in stock and the payments abroad that investment by
//! enterprises needs.

use super::*;

/// The investment fixture with transfers between two paying and two receiving countries and foreign owners:
/// countries 0 and 1 own 30% and 10% of each other's traded goods makers.
fn open_economies() -> EconWorld {
    let mut inp = crate::fixture::invest_world();
    let (nc, ng, nt) = (inp.n_countries(), inp.n_goods(), inp.goods.traded);
    inp.countries.transfer = (0..nc)
        .map(|c| [0.02, -0.012, -0.013, 0.005][c % 4])
        .collect();
    let share = |c: usize, g: usize| {
        [0.3, 0.1]
            .get(c)
            .map_or(0.0, |&f| if g < nt { f } else { 0.0 })
    };
    let flat = (0..nc)
        .flat_map(|c| (0..ng).map(move |g| share(c, g)))
        .collect();
    inp.countries.foreign = ceteris_core::rows::Rows::from_flat(flat, ng);
    let flat = (0..nc)
        .flat_map(|h| (0..nc).map(move |o| f64::from(u8::from(o == usize::from(h == 0)))))
        .collect();
    inp.countries.owners = ceteris_core::rows::Rows::from_flat(flat, nc);
    inp.validate();
    EconWorld::new(Arc::new(inp), EconParams::default(), TradeParams::default())
}

/// `w` after its first month.
fn a_month(w: EconWorld) -> EconWorld {
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap_or_else(|v| panic!("{v}"));
    sim.world().clone()
}

/// In the first month an enterprise orders the traded goods of one month's work, not those of the months it
/// stocks as well.
#[test]
fn the_first_order_is_a_months_work() {
    let off = a_month(invest_world());
    let mut w = invest_world();
    w.open_capital(2, 4.0, 0.01, 1);
    let ng = w.inputs.n_goods();
    let mut need = vec![0.0; w.inputs.n_enterprises() * ng];
    for (e, need) in need.chunks_mut(ng).enumerate() {
        w.capital.as_ref().unwrap().need(e, need);
    }
    let on = a_month(w);
    let mut seen = 0;
    for c in (0..need.len()).filter(|&c| c % ng < on.inputs.goods.traded && need[c] > 0.0) {
        let more = on.scratch.ent_order[c] - off.scratch.ent_order[c];
        assert!(
            (more / need[c] - 1.0).abs() < 0.02,
            "{more} for {}",
            need[c]
        );
        seen += 1;
    }
    assert!(seen > 0);
}

/// What each country receives from abroad under `flow` in the last month, net.
fn from_abroad(w: &EconWorld, flow: Flow) -> Vec<f64> {
    let (acc, lay) = (&w.layout.accounts, &w.layout);
    let world = if flow == TRANSFER {
        acc.transfer
    } else {
        acc.foreign
    };
    let mut of = std::collections::BTreeMap::new();
    for (c, pops) in lay.country_pops.iter().enumerate() {
        of.insert(acc.dividend[c].0, c);
        of.extend(pops.iter().map(|&k| (acc.pop[k as usize].0, c)));
    }
    for (e, &i) in w.inputs.enterprises.province.iter().enumerate() {
        of.insert(acc.enterprise[e].0, w.inputs.country_of(i as usize));
    }
    let mut net = vec![0.0; w.inputs.n_countries()];
    for x in w.ledger.journal().iter().filter(|x| x.flow == flow) {
        let (home, sign) = if Some(x.to) == world {
            (x.from, -1.0)
        } else {
            (x.to, 1.0)
        };
        net[of[&home.0]] += sign * x.amount as f64;
    }
    net
}

/// What comes from abroad under each of `flows` in the first month is the same in `off` and `on`.
fn same_from_abroad(off: &EconWorld, on: &EconWorld, flows: &[Flow], within: f64) {
    for &flow in flows {
        let (was, is) = (from_abroad(off, flow), from_abroad(on, flow));
        let most = was.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        assert!(most > 0.0);
        for (c, (a, b)) in was.iter().zip(&is).enumerate() {
            assert!((a - b).abs() < within * most, "country {c}: {a} and {b}");
        }
    }
}

/// What each country receives from abroad in the first month is the same whether its households or its
/// enterprises pay for its investment.
#[test]
fn who_invests_changes_no_payment_abroad() {
    let mut w = open_economies();
    w.open_capital(2, 4.0, 0.01, 1);
    same_from_abroad(
        &a_month(open_economies()),
        &a_month(w),
        &[TRANSFER, FOREIGN_DIVIDEND],
        0.03,
    );
}

/// The transfers are the same whether or not a government takes its part of profits, sales and trade before the
/// households are paid (RFC 0639).
#[test]
fn a_tax_on_profits_changes_no_transfer() {
    let w = open_economies();
    let nc = w.inputs.n_countries();
    let taxed = a_month(w.clone().with_fiscal(government(nc)));
    same_from_abroad(&a_month(w), &taxed, &[TRANSFER], 2e-3);
}
