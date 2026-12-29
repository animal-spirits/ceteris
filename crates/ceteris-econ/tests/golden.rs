//! Golden scenarios: P2, the fixture world from the data state with default parameters, and the same world with the sections of
//! a phase gate on, which no other stored hash covers (#1455).
//! Any change to these hashes must say why in its commit; regenerate deliberately with
//! `CETERIS_BLESS=1 cargo test -p ceteris-econ --release --test golden`.

use std::sync::Arc;

use ceteris_core::sim::Sim;
use ceteris_core::snapshot::hex;
use ceteris_econ::EconParams;
use ceteris_econ::EconWorld;
use ceteris_econ::chokepoint::Chokepoints;
use ceteris_econ::fiscal_start::make_up;
use ceteris_econ::fixture::{
    TAYLOR_1993, invest_world, made_up_government, small_world, united_states_banks, with_banks,
    with_population, with_skills,
};
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::migration_start::{Migrants, Pair};
use ceteris_econ::pop::PACK_CELLS;
use ceteris_econ::sections::switch;
use ceteris_econ::settlement_start::SettlementStart;
use ceteris_trade::TradeParams;

const GOLDENS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/golden/");
const P2: &str =
    "# P2 fixture: 4 countries, 25 provinces, seed 42, 1200 ticks. Lines: tick state-hash";
const SECTIONS: &str = "# P2 fixture with a phase gate's sections on, seed 42, 240 ticks. Lines: scenario tick state-hash";

/// The sections of the P5a gate, with public budgets last, sized on what is open by then.
const MONEY: [&str; 9] = [
    "monetary",
    "currencies",
    "fx",
    "capital",
    "investment_rule",
    "local_refill",
    "full_cost",
    "consumption",
    "growth",
];

/// What the P5b gate adds to [`MONEY`], and the sections that act on it.
const BANKS: [&str; 7] = [
    "banks",
    "housing",
    "payouts",
    "dear_money",
    "risk_appetite",
    "lending_limits",
    "entry_exit",
];

/// The sections of the P4 gate.
const PEOPLE: [&str; 6] = [
    "population",
    "skills",
    "sector_switching",
    "migration",
    "settlement",
    "epidemics",
];

/// The sections that no gate's set holds.
const REST: [&str; 7] = [
    "currencies",
    "export_prices",
    "output_target",
    "contract_shares",
    "outside_option",
    "markdowns",
    "chokepoints",
];

/// Adds a line to `out` for every snapshot of `sim` after `ticks`, each behind `name`.
fn hashes(out: &mut String, name: &str, mut sim: Sim<EconWorld>, ticks: u32) {
    sim.run_until(ticks).unwrap_or_else(|v| panic!("{name}{v}"));
    for (tick, hash) in sim.snapshot_hashes() {
        out.push_str(&format!("\n{name}{tick} {}", hex(&hash)));
    }
}

/// Compares `actual` with the stored `file`, or stores it under `CETERIS_BLESS`.
fn check(file: &str, mut actual: String) {
    let path = format!("{GOLDENS}{file}");
    actual.push('\n');
    if std::env::var_os("CETERIS_BLESS").is_some() {
        std::fs::write(path, &actual).unwrap();
        return;
    }
    let expected =
        std::fs::read_to_string(path).expect("golden file missing; run with CETERIS_BLESS=1");
    let first_diff = expected.lines().zip(actual.lines()).find(|(e, a)| e != a);
    assert!(
        first_diff.is_none() && expected == actual,
        "golden mismatch, first differing line: {first_diff:?}"
    );
}

#[test]
fn p2_fixture_matches_golden_hashes() {
    let sim = EconWorld::sim(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    );
    let mut actual = String::from(P2);
    hashes(&mut actual, "", sim, 1200);
    check("p2-econ.txt", actual);
}

/// The fixture with the tables that the sections read, all but public budgets', which [`with`] makes up.
fn tables() -> EconInputs {
    let mut inputs = with_population(with_skills(with_banks(invest_world(), TAYLOR_1993)));
    let (np, nc) = (inputs.n_provinces(), inputs.n_countries());
    let construction = 8;
    inputs.goods.name[construction] = "Construction".into();
    inputs.banks = Some(Arc::new(vec![Some(united_states_banks()); nc]));
    let cells = inputs
        .population
        .as_ref()
        .unwrap()
        .cohorts
        .chunks(PACK_CELLS);
    let people: Vec<f64> = cells.map(|c| c.iter().sum::<u64>() as f64).collect();
    let pairs = (0..nc * nc).map(|k| Pair {
        origin: k / nc,
        destination: k % nc,
        stock: 100.0,
        flow: 20.0,
    });
    inputs.migrants = Some(Arc::new(Migrants {
        pairs: pairs.collect(),
        at: (0..np).map(|p| [p as f64, 10.0]).collect(),
    }));
    let spread = |shares: [f64; 3]| people.iter().map(|n| shares.map(|s| s * n)).collect();
    inputs.settlement = Some(Arc::new(SettlementStart {
        now: spread([0.5, 0.25, 0.25]),
        before: spread([0.55, 0.24, 0.21]),
        income: vec![5_000.0; nc],
        region: vec!["South Asia".into(); nc],
    }));
    let open = inputs.network.clone();
    let names = vec!["Canal".into(), "Strait".into()];
    inputs.chokepoints = Some(Chokepoints::new(names, move |_, closed| {
        let mut net = open.clone();
        let more = 300.0 * closed.iter().filter(|&&c| c).count() as f64;
        for l in &mut net.crossings {
            l.cost_per_t += more;
        }
        net
    }));
    inputs
}

/// [`tables`] with `sections` switched on in turn.
fn with(sections: &[&str]) -> Sim<EconWorld> {
    let mut sim = EconWorld::sim(
        Arc::new(tables()),
        EconParams::default(),
        TradeParams::default(),
    );
    for s in sections {
        let w = sim.world_mut();
        if *s == "fiscal" {
            make_up(w, &made_up_government(), 0.5).unwrap();
        }
        switch(w, &format!("section.{s}"), 1.0).unwrap_or_else(|e| panic!("{s}: {e:?}"));
    }
    sim
}

#[test]
fn switched_on_sections_match_golden_hashes() {
    let money = [&MONEY[..], &["fiscal"]].concat();
    let banks = [&MONEY[..], &BANKS, &["fiscal"]].concat();
    let mut actual = String::from(SECTIONS);
    for (name, sections) in [
        ("money ", &money[..]),
        ("banks ", &banks),
        ("people ", &PEOPLE),
        ("rest ", &REST),
    ] {
        hashes(&mut actual, name, with(sections), 240);
    }
    check("p2-sections.txt", actual);
}
