//! Harnesses for the parsers SECURITY.md puts in scope: a scenario file, a replay tape, the
//! interventions a scenario carries, and a store manifest. Each takes arbitrary bytes and must
//! return without panicking; an `Err` is a pass. `fuzz/` drives them with libFuzzer (nightly,
//! `cargo fuzz run <target>`); `tests/harness.rs` drives them on stable with proptest and the
//! shipped scenarios as seeds.

#![warn(missing_docs)]

use std::sync::Arc;

use ceteris_econ::edit::apply_edit;
use ceteris_econ::fixture::small_world;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_run::store::Manifest;
use ceteris_run::{ReplaySel, Scenario, replay_edits};
use ceteris_trade::TradeParams;

fn text(data: &[u8]) -> Option<&str> {
    std::str::from_utf8(data).ok()
}

/// A scenario parses or is refused; one that parses round-trips through its canonical text and
/// yields an edit log for every branch.
pub fn scenario(data: &[u8]) {
    let Some(s) = text(data).and_then(|t| Scenario::parse(t).ok()) else {
        return;
    };
    let again = Scenario::parse(&s.to_toml()).expect("canonical text parses");
    assert_eq!(
        again.to_toml(),
        s.to_toml(),
        "canonical text is a fixed point"
    );
    for b in &s.branches {
        s.edits_of(&b.id).expect("a validated branch has a lineage");
    }
}

fn fixture() -> EconWorld {
    EconWorld::new(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    )
}

/// A replay tape is read into edits or refused; the edits it yields apply to the fixture world
/// or are refused.
pub fn tape(data: &[u8]) {
    let Some(t) = text(data) else { return };
    let Ok(edits) = replay_edits(ReplaySel::All, 2000, || Ok(t.to_string())) else {
        return;
    };
    let mut w = fixture();
    for e in &edits {
        let _ = apply_edit(&mut w, e);
    }
}

/// Every intervention of a scenario that parses applies to the fixture world or is refused.
pub fn interventions(data: &[u8]) {
    let Some(s) = text(data).and_then(|t| Scenario::parse(t).ok()) else {
        return;
    };
    let mut w = fixture();
    for b in &s.branches {
        for e in s.edits_of(&b.id).unwrap_or_default() {
            let _ = apply_edit(&mut w, &e);
        }
    }
}

/// A store manifest parses or is refused; one that parses round-trips.
pub fn manifest(data: &[u8]) {
    let Some(m) = text(data).and_then(|t| Manifest::from_text(t).ok()) else {
        return;
    };
    let again = Manifest::from_text(&m.to_text()).expect("manifest text parses");
    assert_eq!(again.to_text(), m.to_text());
}
