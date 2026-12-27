//! P5a gate item 1 (RFC 0453, ADRs 0623 to 0626, #1196): each state's balance-sheet and
//! transactions-flow matrices, derived from the ledger and its journal, close across rows and
//! columns every tick, and the agents' claims aggregate to them exactly. Run on the fixture with
//! the layer off, and with every border payment, a currency union, a peg, the rate rule, the
//! fiscal system and capital on.

use std::sync::Arc;

use ceteris_core::rows::Rows;
use ceteris_core::sim::Sim;
use ceteris_econ::fiscal::{
    CORPORATE, Fiscal, Government, Instrument, N_REVENUE, PERSONAL_INCOME, VAT,
};
use ceteris_econ::fixture::small_world;
use ceteris_econ::inputs::{EconInputs, TRANSFER_YEARS};
use ceteris_econ::monetary::{CentralBank, Policy, Regime, Rule};
use ceteris_econ::params::Transfers;
use ceteris_econ::sfc::{
    BalanceSheets, CAPITAL_TRANSFERS, CONSUMPTION, CURRENCY, DIVIDENDS, ENTERPRISES, FX_RESERVES,
    GOVERNMENT, HOUSEHOLDS, INTEREST, LedgerView, N_FLOW, N_INSTRUMENT, N_SECTOR, NET_EXPORTS,
    TAXES, TRANSFERS, WAGES,
};
use ceteris_econ::systems::{self, SEED};
use ceteris_econ::world::{ONE_OFF, WRITE_OFF};
use ceteris_econ::{EconParams, EconWorld};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use ceteris_trade::TradeParams;
use ceteris_trade::goods::p2::N as N_GOODS;

const TICKS: u32 = 36;

const RULE: Rule = Rule {
    r_star: 0.02,
    a_pi: 0.5,
    a_y: 0.5,
    pi_star: 0.02,
    lower_bound: 0.0,
};

/// The fixture with transfers (two payers, two receivers) and foreign owners, as in `p5_bop`.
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

fn plain() -> EconWorld {
    let params = EconParams {
        transfers: Transfers::FixedShares,
        ..EconParams::default()
    };
    EconWorld::new(Arc::new(inputs()), params, TradeParams::default())
}

fn government(nc: usize) -> Government {
    let mut instruments = [Instrument {
        rate: 0.0,
        base: 0,
        informality: 0.0,
        capacity: 0.0,
    }; N_REVENUE];
    for (i, rate) in [(PERSONAL_INCOME, 0.2), (VAT, 0.15), (CORPORATE, 0.25)] {
        instruments[i] = Instrument {
            rate,
            base: 0,
            informality: 0.2,
            capacity: 0.6,
        };
    }
    let fiscal = Fiscal {
        instruments,
        compliance: 0.9,
        depreciation: 0.001,
        build_rate: 0.5,
    };
    let mut capacity = [0.0; N_REVENUE];
    capacity[VAT] = 0.02;
    Government::uniform(
        nc,
        fiscal,
        [0.3, 0.2, 0.2, 0.2, 0.1, 0.05, 0.05, 0.0],
        capacity,
        0.004,
    )
}

/// Countries 0 and 1 share a currency; country 3's currency is pegged to country 2's, defended
/// from ample reserves, so its bank absorbs the financier's position every tick.
fn full() -> EconWorld {
    let w = plain();
    let nc = w.inputs().n_countries();
    let mut policy = Policy::floating(nc, RULE);
    policy.banks[3] = CentralBank {
        regime: Regime::HardPeg {
            anchor: 2,
            fallback: RULE,
        },
        short_term_external_debt: 1.0,
    };
    let mut w = w
        .with_monetary(policy)
        .with_fiscal(government(nc))
        .with_debt(&vec![5_000_000; nc])
        .with_currencies(vec![0, 0, 1, 2])
        .with_fx(1.0, 12.0)
        .with_reserves(3, i64::MAX);
    w.open_capital(2, 4.0, 0.01, 1);
    w
}

/// Runs `w` for [`TICKS`] ticks, checking every state's matrices after each, and returns the
/// sum over the run of each flow row's absolute entries and of the reserve leg.
fn run(w: EconWorld) -> ([i128; N_FLOW], i128) {
    let mut sim = Sim::new(w, systems::schedule(), SEED);
    let mut view = LedgerView::new(sim.world());
    let (mut used, mut reserves) = ([0i128; N_FLOW], 0i128);
    for tick in 1..=TICKS {
        sim.step().unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        let ticks = view.tick(w).expect("no account opened in the run");
        for (c, m) in ticks.iter().enumerate() {
            assert!(m.closes(), "state {c}, tick {tick}: {m:?}");
            for (u, row) in used.iter_mut().zip(&m.flows.flows) {
                *u += row.iter().map(|x| x.abs()).sum::<i128>();
            }
            reserves += m.acquired[FX_RESERVES]
                .iter()
                .map(|x| x.abs())
                .sum::<i128>();
            assert!(m.after.positions[CURRENCY].iter().any(|&x| x != 0));
            let zero = [0i128; N_SECTOR];
            for i in (0..N_INSTRUMENT).filter(|&i| i != CURRENCY && i != FX_RESERVES) {
                assert_eq!(
                    m.after.positions[i], zero,
                    "instrument {i} has no holdings yet"
                );
            }
        }
        for c in 0..ticks.len() {
            let claims = view.claims(&w.ledger, c);
            assert_eq!(
                BalanceSheets::from_claims(&claims).positions[CURRENCY],
                view.sheets()[c].positions[CURRENCY],
                "state {c}, tick {tick}"
            );
        }
    }
    (used, reserves)
}

#[test]
fn matrices_sum_to_zero_across_rows_and_columns_every_tick() {
    let (used, reserves) = run(plain());
    for r in [CONSUMPTION, WAGES, NET_EXPORTS, TAXES, TRANSFERS, DIVIDENDS] {
        assert!(used[r] > 0, "row {r} never moved");
    }
    assert_eq!(reserves, 0);

    let (used, reserves) = run(full());
    for r in [
        CONSUMPTION,
        WAGES,
        NET_EXPORTS,
        TAXES,
        TRANSFERS,
        DIVIDENDS,
        INTEREST,
    ] {
        assert!(used[r] > 0, "row {r} never moved");
    }
    assert!(reserves > 0, "the peg never absorbed");
}

/// Per state, the currency row is its agents' claims on their mint, summed by sector, in any
/// order; the rest of the world holds what the state's own sectors and mint do not.
#[test]
fn agent_claims_aggregate_to_sector_matrices_exactly() {
    for w in [plain(), full()] {
        let view = LedgerView::new(&w);
        for (c, sheet) in view.sheets().iter().enumerate() {
            let claims = view.claims(&w.ledger, c);
            let b = BalanceSheets::from_claims(&claims);
            assert_eq!(
                b.positions[CURRENCY], sheet.positions[CURRENCY],
                "state {c}"
            );
            assert!(sheet.rows_close(), "state {c}");
        }
        let reversed: Vec<_> = view.claims(&w.ledger, 0).into_iter().rev().collect();
        assert_eq!(
            BalanceSheets::from_claims(&reversed),
            BalanceSheets::from_claims(&view.claims(&w.ledger, 0))
        );
    }
}

/// A loss beyond an enterprise's cap is written off against its owners' money in the next tick:
/// a capital transfer from households to enterprises, and the matrices still close.
#[test]
fn a_write_off_is_a_capital_transfer() {
    let mut w = plain();
    let acc = &w.layout().accounts;
    let (ent, pop) = (acc.enterprise[0], acc.pop[0]);
    let loss = 3 * w.layout().ent_loss_cap[0];
    w.ledger.transfer(WRITE_OFF, ent, pop, loss);
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, systems::schedule(), SEED);
    sim.step().unwrap_or_else(|v| panic!("{v}"));
    let ticks = view.tick(sim.world()).expect("no account opened");
    let state = sim
        .world()
        .inputs()
        .country_of(sim.world().inputs().enterprises.province[0] as usize);
    let m = &ticks[state];
    assert!(m.closes());
    assert!(m.flows.flows[CAPITAL_TRANSFERS][ENTERPRISES] > 0);
    assert!(m.flows.flows[CAPITAL_TRANSFERS][HOUSEHOLDS] < 0);
}

/// RFC 0481 test 2: a one-off transfer paid by `one_off.0` mid-run, in the world with every
/// layer on, is a transfer from government to households in country 0's transactions-flow
/// matrix, and every state's matrices close at its tick and after.
#[test]
fn a_one_off_transfer_is_a_transfer_from_government_to_households() {
    const AT: u32 = 3;
    let edit = Edit {
        tick: AT,
        source: EditSource::User,
        god: false,
        kind: EditKind::Policy,
        target: "one_off.0".into(),
        value: 50.0,
        op: EditOp::Set,
        query: None,
    };
    // country 0's transfers row at the edit's tick and the one-off total paid
    let run = |pay: bool| -> ([i128; N_SECTOR], i64) {
        let mut sim = Sim::new(full(), systems::schedule(), SEED);
        let mut view = LedgerView::new(sim.world());
        let (mut row, mut paid) = ([0; N_SECTOR], 0);
        for tick in 0..AT + 3 {
            if pay && tick == AT {
                ceteris_econ::edit::apply_edit(sim.world_mut(), &edit).unwrap();
            }
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            let ticks = view
                .tick(sim.world())
                .expect("no account opened in the run");
            for (c, m) in ticks.iter().enumerate() {
                assert!(m.closes(), "state {c}, tick {tick}: {m:?}");
            }
            if tick == AT {
                row = ticks[0].flows.flows[TRANSFERS];
                paid = (sim.world().ledger.journal().iter())
                    .filter(|x| x.flow == ONE_OFF)
                    .map(|x| x.amount)
                    .sum();
            }
        }
        (row, paid)
    };
    let (without, none) = run(false);
    let (with, paid) = run(true);
    assert_eq!(none, 0);
    assert!(paid > 0);
    let paid = i128::from(paid);
    assert!(
        with[HOUSEHOLDS] - without[HOUSEHOLDS] > paid / 2,
        "{with:?} vs {without:?}"
    );
    assert!(
        without[GOVERNMENT] - with[GOVERNMENT] > paid / 2,
        "{with:?} vs {without:?}"
    );
}
