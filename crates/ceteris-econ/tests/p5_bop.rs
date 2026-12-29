//! The ADR 0228 closure's border conversion (RFC 0366 build step 3): payments across a currency
//! border go through the financiers.
#[path = "common/x10_ensemble.rs"]
mod x10_ensemble;

use std::sync::Arc;

use ceteris_core::ledger::AccountId;
use ceteris_core::rows::Rows;
use ceteris_core::sim::Sim;
use ceteris_econ::fixture::small_world;
use ceteris_econ::inputs::{EconInputs, TRANSFER_YEARS};
use ceteris_econ::params::Transfers;
use ceteris_econ::systems::{self, SEED};
use ceteris_econ::world::TRADE;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::EquilibriumFile;
use ceteris_trade::TradeParams;
use ceteris_trade::goods::p2::N as N_GOODS;
use proptest::prelude::*;

/// The fixture with transfers (two payers, two receivers) and foreign owners, so every border
/// payment of the closure runs: goods legs, the transfer and the foreign dividends.
fn inputs() -> EconInputs {
    let mut inp = small_world();
    let nc = inp.n_countries();
    let share = vec![0.02, -0.012, -0.013, 0.005];
    inp.countries.transfer_path = Rows::from_rows(
        TRANSFER_YEARS,
        share.iter().map(|s| vec![*s; TRANSFER_YEARS]),
    );
    inp.countries.transfer = share;
    let f = |c: usize, g: usize| match (c, (1..=6).contains(&g)) {
        (_, false) => 0.0,
        (0, true) => 0.3,
        _ => 0.1,
    };
    inp.countries.foreign = Rows::from_flat(
        (0..nc)
            .flat_map(|c| (0..N_GOODS).map(move |g| f(c, g)))
            .collect(),
        N_GOODS,
    );
    inp.countries.owners = Rows::from_flat(
        (0..nc)
            .flat_map(|h| (0..nc).map(move |o| if o == usize::from(h == 0) { 1.0 } else { 0.0 }))
            .collect(),
        nc,
    );
    inp.validate();
    inp
}

fn world(rates: Option<&[f64]>) -> EconWorld {
    world_with(rates, TradeParams::default())
}

fn world_with(rates: Option<&[f64]>, trade: TradeParams) -> EconWorld {
    let params = EconParams {
        transfers: Transfers::FixedShares,
        ..EconParams::default()
    };
    let w = EconWorld::new(Arc::new(inputs()), params, trade);
    let Some(rates) = rates else { return w };
    // countries 0 and 1 share a currency; 2 and 3 float alone
    let mut w = w.with_currencies(vec![0, 0, 1, 2]);
    let c = w.currencies.as_mut().expect("on");
    for (e, r) in c.e.iter_mut().zip(rates) {
        *e = *r;
    }
    w
}

fn sim(w: EconWorld) -> Sim<EconWorld> {
    Sim::new(w, systems::schedule(), SEED)
}

/// With every rate at 1 and the switch on, the real allocation and every country account equal
/// the run without the closure (the E3 run); only the mints, which hold each currency's
/// issue, and the financiers differ. Each area reads its own expected inflation (ADR 0484),
/// which is the one channel by which the layer moves the real economy; with the expectation
/// gain at 0 every area's and the world's expectation stay 0, so the border conversion is the
/// only difference left between the runs.
#[test]
fn bop_at_unit_rates_matches_e3() {
    let trade = TradeParams {
        expectation_gain: 0.0,
        ..TradeParams::default()
    };
    let (mut off, mut on) = (
        sim(world_with(None, trade.clone())),
        sim(world_with(Some(&[1.0; 3]), trade)),
    );
    let n_accounts = off.world().ledger.n_accounts();
    for tick in 0..24 {
        off.step().unwrap_or_else(|v| panic!("{v}"));
        on.step().unwrap_or_else(|v| panic!("{v}"));
        let (a, b) = (off.world(), on.world());
        assert_eq!(a.output, b.output, "tick {tick}");
        assert_eq!(a.sales, b.sales, "tick {tick}");
        assert_eq!(a.price_index, b.price_index, "tick {tick}");
        assert_eq!(a.wage, b.wage, "tick {tick}");
        assert_eq!(a.income, b.income, "tick {tick}");
        let mints = &b.currencies.as_ref().expect("on").mint;
        for acc in (0..n_accounts as u32).filter(|&a| !mints.contains(&AccountId(a))) {
            assert_eq!(
                a.ledger.money_wide(AccountId(acc)),
                b.ledger.money_wide(AccountId(acc)),
                "account {acc} tick {tick}"
            );
        }
    }
}

/// Sourcing reads the exchange rate (coupling register row 3): with country 3's currency worth
/// twice the numeraire, its goods cost foreign buyers twice as much and imports cost its own
/// buyers half, so after the first tick (whose sales are the opening orders) its enterprises sell less than at
/// unit rates.
#[test]
fn a_dearer_currency_sells_less() {
    let trade = TradeParams {
        expectation_gain: 0.0,
        ..TradeParams::default()
    };
    let sold = |rates: &[f64]| -> Vec<f64> {
        let mut s = sim(world_with(Some(rates), trade.clone()));
        (0..4)
            .map(|_| {
                s.step().unwrap_or_else(|v| panic!("{v}"));
                let w = s.world();
                let inp = w.inputs();
                (0..w.sales.len())
                    .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == 3)
                    .map(|e| w.sales[e])
                    .sum::<f64>()
            })
            .collect()
    };
    let (unit, dear) = (sold(&[1.0; 3]), sold(&[1.0, 1.0, 2.0]));
    assert!(dear[3] < unit[3], "{dear:?} not below {unit:?}");
}

/// Every currency's balances sum to zero after every tick, at rates other than 1, and the
/// financiers do carry the border flows (the switch-on behaviour).
#[test]
fn bop_money_conserved_per_currency() {
    let mut s = sim(world(Some(&[1.0, 1.25, 0.8])));
    let numeraire = s.world().currencies.as_ref().expect("on").numeraire;
    let mut financier_moved = false;
    for tick in 0..24 {
        s.step().unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        let c = w.currencies.as_ref().expect("on");
        assert_eq!(c.numeraire, numeraire);
        assert!(c.balances(&w.ledger).iter().all(|&b| b == 0), "tick {tick}");
        financier_moved |= c.financier.iter().any(|&f| w.ledger.money_wide(f) != 0);
    }
    assert!(financier_moved);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// #911: a payment across any pair of accounts at any rates keeps every currency's balances
    /// summing to zero; the payer gives `amount`, the payee gets `convert` of it, and the
    /// rounding stays with the financiers. A financier at either end nets its own leg, so the
    /// payer and payee identities hold for the other accounts and the balances for every pair.
    #[test]
    fn cross_conserves_money_per_currency(
        rates in proptest::collection::vec(0.05f64..20.0, 3),
        pair in (any::<proptest::sample::Index>(), any::<proptest::sample::Index>()),
        amount in -1_000_000_000i64..1_000_000_000,
    ) {
        let mut w = world(Some(&rates));
        let c = w.currencies.clone().expect("on");
        let n = c.of_account.len();
        let (from, to) = (AccountId(pair.0.index(n) as u32), AccountId(pair.1.index(n) as u32));
        prop_assume!(from != to && w.ledger.is_open(from) && w.ledger.is_open(to));
        let before = (w.ledger.money_wide(from), w.ledger.money_wide(to));
        let got = c.cross_by(from, to, amount, |from, to, amount| {
            if amount != 0 {
                w.ledger.transfer(TRADE, from, to, amount);
            }
        });
        let (cf, ct) = (c.of_account[from.0 as usize], c.of_account[to.0 as usize]);
        prop_assert_eq!(got, c.convert(cf, ct, amount));
        if !c.financier.contains(&from) && !c.financier.contains(&to) {
            prop_assert_eq!(w.ledger.money_wide(from), before.0 - i128::from(amount));
            prop_assert_eq!(w.ledger.money_wide(to), before.1 + i128::from(got));
        }
        prop_assert!(c.balances(&w.ledger).iter().all(|&b| b == 0));
        w.ledger.check(0).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }
}

#[test]
fn bop_snapshot_replays() {
    let run = || {
        let mut s = sim(world(Some(&[1.0, 1.25, 0.8])));
        s.run_until(12).unwrap_or_else(|v| panic!("{v}"));
        s
    };
    let (a, b) = (run(), run());
    assert_eq!(a.state_hash(), b.state_hash());
}

/// The gate of RFC 0366 D5 (ADR 0407): `small_world`, `frictionless`, the E3 package, every
/// country floating its own currency under the rate rule (P184 = 1, P185 = 12 months, set
/// 2026-11-28 before the run), ntb 10 on every pair. The world price index, buyer prices in the
/// numeraire, stays within 1.07 of base at every tick of 1,500 and output above 0.9 of base
/// after tick 20, in every member of the RFC 0378 ensemble.
fn gate_world() -> EconWorld {
    use ceteris_econ::equilibrium::Equilibrium;
    use ceteris_trade::PriceAnchor;
    let trade = TradeParams {
        anchor: Some(PriceAnchor {
            kappa_r_traded: 0.25,
            kappa_r_local: 0.05,
            kappa_b: 0.3,
            kappa_m: 0.2,
            e3: true,
        }),
        ..TradeParams::default()
    };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/p2-fixture/reference");
    let mut w = EconWorld::new(Arc::new(small_world()), EconParams::frictionless(), trade);
    w.settle(&Equilibrium::read(&dir).unwrap());
    w.with_currencies(vec![0, 1, 2, 3]).with_fx(1.0, 12.0)
}

fn gate_run() -> (f64, f64, f64, f64) {
    let w = gate_world();
    let (i0, y0) = (w.world_price_index(), w.output.iter().sum::<f64>());
    let mut sim = Sim::new(w, systems::schedule(), SEED);
    let (mut imax, mut ymin, mut edev) = (1.0f64, f64::INFINITY, 0.0f64);
    let mut qmax = 0.0f64;
    for t in 1..=1500 {
        sim.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        imax = imax.max(w.world_price_index() / i0);
        if t > 20 {
            ymin = ymin.min(w.output.iter().sum::<f64>() / y0);
        }
        let c = w.currencies.as_ref().expect("on");
        edev = edev.max(c.e.iter().map(|e| (e - 1.0).abs()).fold(0.0, f64::max));
        for (&f, &e) in c.financier.iter().zip(&c.e) {
            qmax = qmax
                .max((ceteris_econ::world::to_numeraire_wide(w.ledger.money_wide(f)) * e).abs());
        }
    }
    (imax, ymin, edev, qmax)
}

/// RFC 0378 D2: the gate holds when every member of the ensemble meets it (C3).
#[test]
#[ignore = "recorded no-go, docs/research/p5-bop-gate-2026-11-28.md and RFC 0378 result; on demand, CETERIS_X10_K sets K"]
fn bop_x10_border_shock_holds_1500_ticks() {
    let members = x10_ensemble::run(x10_ensemble::k_from_env(), gate_world);
    let n = x10_ensemble::count(&members, x10_ensemble::Member::gate);
    assert_eq!(n, members.len(), "C3 met by {n} of {}", members.len());
}

#[test]
fn bop_unshocked_base_holds_its_steady_state_1500_ticks() {
    let (imax, _, edev, qmax) = gate_run();
    eprintln!("gate ntb1: index max {imax:.6}, max |e-1| {edev:.2e}, max |Q| {qmax:.3}");
    assert!(edev < 1e-9, "a rate moved {edev:.2e} from 1");
    assert!(qmax < 1.0, "a financier holds {qmax}");
}
