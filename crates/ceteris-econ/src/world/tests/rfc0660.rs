//! The tests of RFC 0660: governments limit mortgages by themselves.

use super::rfc0597::world;
use super::rfc0612::mortgaged;
use super::*;
use crate::edit::{EditError, apply_edit};
use crate::events::LENDING_LIMIT;
use crate::sections::switch;

fn limiting() -> EconWorld {
    let mut w = mortgaged();
    switch(&mut w, "section.lending_limits", 1.0).unwrap();
    w
}

fn limit(w: &EconWorld, c: usize) -> f64 {
    let books = &w.banks.as_ref().unwrap().books;
    books[c].as_ref().unwrap().home_limit
}

fn run(w: &EconWorld, seed: u64, ticks: u32) -> EconWorld {
    let mut s = Sim::new(w.clone(), crate::systems::schedule(), Seed(seed));
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// The moves of country `c`'s limit: when and by how much.
fn moves(w: &EconWorld, c: u32) -> Vec<(u32, f64)> {
    let log = w.events().events().iter();
    log.filter(|e| {
        e.kind == LENDING_LIMIT
            && e.system == ceteris_core::schedule::SystemId(236)
            && e.subject.0 == c
    })
    .map(|e| (e.tick, e.value))
    .collect()
}

/// Over ten years in several runs some countries tighten and some loosen, every move is in the log, and the moves add up to
/// the limit in place.
#[test]
fn governments_move_their_limits() {
    let w = limiting();
    let (mut tighter, mut looser) = (0, 0);
    for seed in 0..8 {
        let end = run(&w, seed, 120);
        for c in 0..w.inputs.n_countries() {
            let moved = moves(&end, c as u32);
            let sum: f64 = moved.iter().map(|m| m.1).sum();
            assert!((sum - limit(&end, c)).abs() < 1e-12);
            tighter += moved.iter().filter(|m| m.1 > 0.0).count();
            looser += moved.iter().filter(|m| m.1 < 0.0).count();
        }
    }
    println!("{tighter} tighter, {looser} looser");
    assert!(tighter > looser && looser > 0);
}

/// Where an edit has set the limit, the government leaves it, and the other countries draw as they did (ADR 0242).
#[test]
fn a_limit_that_an_edit_set_stays() {
    let w = limiting();
    let mut set = w.clone();
    apply_edit(&mut set, &one_off_edit("mortgage_limit.0", 0.1)).unwrap();
    let mut others = 0;
    for seed in 0..4 {
        let (free, held) = (run(&w, seed, 60), run(&set, seed, 60));
        assert_eq!(limit(&held, 0), 0.1);
        assert!(moves(&held, 0).is_empty());
        let when = |w: &EconWorld| moves(w, 1).iter().map(|m| m.0).collect::<Vec<_>>();
        assert_eq!(when(&free), when(&held));
        others += when(&held).len();
    }
    assert!(others > 0);
}

#[test]
fn limits_need_banks_and_homes() {
    let mut w = world();
    let refused = |w: &mut EconWorld| switch(w, "section.lending_limits", 1.0).unwrap_err();
    assert!(
        matches!(refused(&mut w), EditError::NeedsSection { needs, .. } if needs == "section.housing")
    );
    switch(&mut w, "section.housing", 1.0).unwrap();
    w.banks = None;
    assert!(
        matches!(refused(&mut w), EditError::NeedsSection { needs, .. } if needs == "section.banks")
    );
}

/// What the rule remembers survives a snapshot.
#[test]
fn the_records_survive_a_snapshot() {
    let mut w = run(&limiting(), 1, 14);
    w.lending_limits.as_mut().unwrap().held[1] = true;
    let (_, back) = round_trip(&w);
    assert_eq!(back.lending_limits, w.lending_limits);
    assert_eq!(back.lending_limits.unwrap().past[0].len(), 14);
}
