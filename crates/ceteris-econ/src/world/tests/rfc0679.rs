//! The tests of RFC 0679: canals and straits close by chance.

use super::*;
use crate::chokepoint::Chokepoints;
use crate::sections::switch;

/// The world with two chokepoints, each of which every crossing passes and pays 300 dollars a tonne more to go round.
fn passages() -> EconWorld {
    let w = world();
    let mut inputs = w.inputs().clone();
    let open = inputs.network.clone();
    let names = vec!["Canal".to_string(), "Strait".to_string()];
    inputs.chokepoints = Some(Chokepoints::new(names, move |_, closed| {
        let mut net = open.clone();
        let more = 300.0 * closed.iter().filter(|&&c| c).count() as f64;
        for l in &mut net.crossings {
            l.cost_per_t += more;
        }
        for l in net.bulk.iter_mut().flat_map(|b| &mut b.crossings) {
            l.cost_per_t += more;
        }
        net
    }));
    EconWorld::new(Arc::new(inputs), w.params().clone(), w.trade().clone())
}

fn on() -> EconWorld {
    let mut w = passages();
    switch(&mut w, "section.chokepoints", 1.0).unwrap();
    w
}

/// A run of a seed under which nothing closes in two years.
fn sim(w: EconWorld) -> Sim<EconWorld> {
    Sim::new(w, crate::systems::schedule(), ceteris_core::rng::Seed(1))
}

fn after(w: EconWorld, months: u32) -> EconWorld {
    let mut s = sim(w);
    s.run_until(months).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// While every passage is open, a run is the same bits with the section on.
#[test]
fn an_open_sea_changes_nothing() {
    let (off, open) = (after(passages(), 24), after(on(), 24));
    assert!(open.events().events().is_empty());
    assert_eq!(off.output, open.output);
    assert_eq!(off.markets.price, open.markets.price);
}

/// A closure makes trade dearer, and once it ends the world has the network and the digest it began with.
#[test]
fn a_closure_moves_trade_and_ends() {
    let mut w = on();
    let first = w.digest();
    w.close_chokepoints(vec![true, false]);
    assert_ne!(w.digest(), first);
    assert_ne!(
        after(w.clone(), 12).markets.price,
        after(on(), 12).markets.price
    );
    w.close_chokepoints(vec![false, false]);
    assert_eq!(w.digest(), first);
    assert_eq!(after(w, 12).markets.price, after(on(), 12).markets.price);
}

/// Passages close and open again by themselves, and the log says which.
#[test]
fn passages_close_by_chance() {
    let mut s = sim(on());
    let mut closed = vec![false; 2];
    for month in 0..3600 {
        s.step().unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        let log = w.events().events().to_vec();
        for e in log.iter().filter(|e| e.tick == month) {
            closed[e.subject.0 as usize] = e.value == 1.0;
        }
        assert_eq!(w.chokepoints.as_ref().unwrap().closed, closed);
    }
    // 2.4 closures are due in three centuries of two passages
    let n = s.world().events().events().len();
    assert!((1..=12).contains(&n), "{n} closures and openings");
}

/// A run that never had the network of a snapshot builds it from the passages that the snapshot says are closed.
#[test]
fn a_closure_survives_a_snapshot() {
    let mut w = on();
    w.close_chokepoints(vec![false, true]);
    let bytes = ceteris_core::snapshot::canonical(0, &w);
    let (_, back) =
        ceteris_core::snapshot::decode_canonical_with(&bytes, |d| on().restore(d)).unwrap();
    assert_eq!(back.chokepoints, w.chokepoints);
    assert_eq!(back.digest(), w.digest());
    assert_eq!(ceteris_core::snapshot::canonical(0, &back), bytes);
}

#[test]
fn chokepoints_need_a_graph() {
    let refused = switch(&mut world(), "section.chokepoints", 1.0).unwrap_err();
    assert!(matches!(refused, crate::edit::EditError::NoTable { .. }));
}
