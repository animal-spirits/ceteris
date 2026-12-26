//! The tests of RFC 0465: prices that clear every market (S01).

use super::*;
use crate::clearing::TOLERANCE;
use crate::edit::{EditError, apply_edit};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

fn pick(tick: u32, value: f64) -> Edit {
    Edit {
        tick,
        source: EditSource::User,
        god: false,
        kind: EditKind::Switch,
        target: "econ.price_formation".into(),
        value,
        op: EditOp::Set,
        query: None,
    }
}

fn clearing_world() -> EconWorld {
    let mut w = invest_world();
    apply_edit(&mut w, &pick(0, 1.0)).unwrap();
    w
}

/// A year with clearing prices, then wages `raised` times what they were and one more month on `threads`: the prices before that
/// month's search, and the world after it.
fn a_month_after(raised: f64, threads: usize) -> (Vec<f64>, EconWorld) {
    let systems = crate::systems::schedule;
    let mut s = Sim::new(clearing_world(), systems(), crate::systems::SEED);
    s.run_until(12).unwrap_or_else(|v| panic!("{v}"));
    s.world_mut().wage.iter_mut().for_each(|x| *x *= raised);
    let before = s.world().markets.price.clone();
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build();
    pool.unwrap()
        .install(|| s.run_until(13))
        .unwrap_or_else(|v| panic!("{v}"));
    (before, s.world().clone())
}

/// Wages up by a tenth: the search clears every market, prices rise and none by more than wages, and any number of threads finds
/// the same bits.
#[test]
fn prices_clear_after_wages_rise() {
    let (before, w) = a_month_after(1.1, 1);
    let (search, price) = (w.scratch.clearing, &w.markets.price);
    assert!(search.gap <= TOLERANCE && search.bound == 0, "{search:?}");
    let other = a_month_after(1.1, 4).1;
    assert_eq!(
        (other.scratch.clearing, &other.markets.price),
        (search, price)
    );
    let up: Vec<f64> = (before.iter().zip(price))
        .filter(|(a, _)| **a > 0.0)
        .map(|(a, b)| b / a)
        .collect();
    let mean = up.iter().sum::<f64>() / up.len() as f64;
    assert!(mean > 1.02 && mean < 1.1 + 1e-3, "{mean}");
}

/// Two years with clearing prices: the books balance, prices move, and the switch survives a snapshot.
#[test]
fn a_run_with_clearing_prices_keeps_its_books() {
    let mut s = Sim::new(
        clearing_world(),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    s.run_until(24).unwrap_or_else(|v| panic!("{v}"));
    let (bytes, back) = round_trip(s.world());
    assert_eq!(canonical(12, &back), bytes);
    assert!(back.params().clearing_prices && !back.params().fixed_prices);
}

/// Wages ten times what they were: no market can clear within the month's clip, and every price still goes up to it. Before
/// #1869 the search kept the first trial, last month's prices, since every trial's widest gap was the same.
#[test]
fn prices_move_when_no_market_can_clear() {
    let (before, w) = a_month_after(10.0, 1);
    let up: Vec<f64> = (before.iter().zip(&w.markets.price))
        .filter(|(a, _)| **a > 0.0)
        .map(|(a, b)| b / a)
        .collect();
    let mean = up.iter().sum::<f64>() / up.len() as f64;
    assert!(mean > 1.2, "{mean} {:?}", w.scratch.clearing);
}

/// A province where nobody works still finds its prices, and hires again.
#[test]
fn prices_clear_where_nobody_works() {
    let mut s = Sim::new(
        clearing_world(),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
    let pops = s.world().layout().pops(0);
    s.world_mut().employed[pops.clone()].fill(0.0);
    s.run_until(4).unwrap_or_else(|v| panic!("{v}"));
    assert!(s.world().employed[pops].iter().sum::<f64>() > 0.0);
}

#[test]
fn clearing_prices_are_refused_beside_what_sets_prices_another_way() {
    let other = |target: &str| {
        let mut w = invest_world();
        let edit = Edit {
            target: target.into(),
            ..pick(0, 1.0)
        };
        apply_edit(&mut w, &edit).unwrap();
        let refused = apply_edit(&mut w, &pick(0, 1.0));
        let edit = Edit {
            target: target.into(),
            ..pick(0, 1.0)
        };
        assert_eq!(
            apply_edit(&mut clearing_world(), &edit),
            Err(EditError::Excludes {
                target: target.into(),
                other: "econ.price_formation".into(),
            })
        );
        refused
    };
    for target in ["econ.fixed_prices", "section.output_target"] {
        assert_eq!(
            other(target),
            Err(EditError::Excludes {
                target: "econ.price_formation".into(),
                other: target.into(),
            })
        );
    }
    let mut w = invest_world();
    assert_eq!(
        apply_edit(&mut w, &pick(0, 0.5)),
        Err(EditError::OutOfRange("econ.price_formation".into()))
    );
    assert_eq!(
        apply_edit(&mut w, &pick(1, 1.0)),
        Err(EditError::SwitchAfterStart { tick: 1 })
    );
}
