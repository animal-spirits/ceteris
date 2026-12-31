//! The tests of RFC 0706: enterprises that let no more of their workers go in a month than left in the worst month of the record.

use super::*;
use crate::systems::MOST_LEAVE;

/// The least that is left of an enterprise's jobs after a month in which every price of the first good halves, where enterprises close
/// `eta` of their gap in a month.
fn left(on: &[&str], eta: f64) -> f64 {
    let params = EconParams {
        eta,
        ..EconParams::default()
    };
    let mut w = EconWorld::new(Arc::new(small_world()), params, TradeParams::default());
    for s in on {
        crate::sections::switch(&mut w, s, 1.0).unwrap();
    }
    let ng = w.inputs.n_goods();
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap();
    let before = sim.world().employment.clone();
    for p in sim.world_mut().markets.price.iter_mut().step_by(ng) {
        *p *= 0.5;
    }
    sim.step().unwrap();
    (sim.world().employment.iter().zip(&before))
        .map(|(l, b)| l / b)
        .fold(f64::INFINITY, f64::min)
}

/// A price that halves empties enterprises that close most of their gap at once. With the section each keeps what the worst month leaves,
/// with the workers of a province in one market or by sector, and one that is slower than that anyway is as before.
#[test]
fn a_bad_month_does_not_empty_a_factory() {
    let slow = "section.slow_layoffs";
    for on in [&[][..], &["section.sector_switching"]] {
        let kept = [on, &[slow]].concat();
        assert!(left(on, 0.8) < 0.5, "{on:?}: {}", left(on, 0.8));
        let least = left(&kept, 0.8);
        assert!((least - (1.0 - MOST_LEAVE)).abs() < 1e-6, "{on:?}: {least}");
        assert_eq!(left(&kept, 0.09), left(on, 0.09));
    }
}
