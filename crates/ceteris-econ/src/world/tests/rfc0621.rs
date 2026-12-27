//! The tests of RFC 0621: enterprises hire for no more than they expect to sell.

use super::rfc0597::{run, world};
use super::*;
use crate::sections::switch;

fn open() -> EconWorld {
    let mut w = world();
    switch(&mut w, "section.output_target", 1.0).unwrap();
    w
}

fn jobs(w: &EconWorld) -> f64 {
    w.employment.iter().sum()
}

/// In a world with a central bank output finds its way back: sales that fall short cost jobs first, and idle workers lower
/// prices until demand returns.
#[test]
fn a_slump_ends() {
    let rule = crate::monetary::Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let n = world().inputs.n_countries();
    let mut w = world().with_monetary(crate::monetary::Policy::floating(n, rule));
    switch(&mut w, "section.consumption", 1.0).unwrap();
    let mut off = w.clone();
    switch(&mut w, "section.output_target", 1.0).unwrap();
    let gap = |w: &EconWorld, off: &EconWorld| {
        let made = |w: &EconWorld| w.output.iter().sum::<f64>();
        made(w) / made(off) - 1.0
    };
    (w, off) = (run(w, 15), run(off, 15));
    let slump = gap(&w, &off);
    // the bank moves a fifth of the way a quarter (RFC 0632), so it takes years
    (w, off) = (run(w, 33), run(off, 33));
    let later = gap(&w, &off);
    assert!((-0.12..-0.01).contains(&slump), "{slump}");
    assert!(later > 0.4 * slump, "{later} {slump}");
}

/// A stock of unsold goods costs jobs at once, where without the section only its price moves.
#[test]
fn unsold_goods_cost_jobs() {
    let after = |w: EconWorld| {
        let calm = run(w, 12);
        let mut glut = calm.clone();
        let nt = calm.inputs.goods.traded;
        let ng = calm.inputs.n_goods();
        for (i, &market) in calm.layout.accounts.market.iter().enumerate() {
            for g in 0..nt {
                let more = 0.2 * calm.markets.inventory[i * ng + g];
                glut.ledger.create(market, g, more);
                glut.markets.inventory[i * ng + g] += more;
            }
        }
        jobs(&run(glut, 1)) / jobs(&run(calm, 1)) - 1.0
    };
    let (off, on) = (after(world()), after(open()));
    assert!(off.abs() < 1e-3, "{off}");
    assert!(on < off - 2e-3, "{on} {off}");
}

/// The state survives a snapshot.
#[test]
fn forecasts_survive_a_snapshot() {
    let w = run(open(), 2);
    let (_, back) = round_trip(&w);
    assert_eq!(back.forecasts, w.forecasts);
    assert!(!w.forecasts.unwrap().orders.is_empty());
}

/// A frictionless run reads the forecasts of local goods (RFC 0652): expecting no orders of traded goods changes nothing.
#[test]
fn a_frictionless_run_reads_the_forecasts_of_local_goods() {
    let state = |blind: &dyn Fn(usize, usize) -> bool| {
        let mut w = small_frictionless();
        let (nt, ng) = (w.inputs.goods.traded, w.inputs.n_goods());
        switch(&mut w, "section.output_target", 1.0).unwrap();
        for _ in 0..24 {
            w = run(w, 1);
            for (cell, x) in w.forecasts.as_mut().unwrap().orders.iter_mut().enumerate() {
                if blind(cell % ng, nt) {
                    *x = 0.0;
                }
            }
        }
        (w.output.clone(), w.markets.price.clone(), w.wage.clone())
    };
    let open = state(&|_, _| false);
    assert_eq!(open, state(&|g, traded| g < traded));
    assert_ne!(open, state(&|g, traded| g >= traded));
}

pub(super) fn small_frictionless() -> EconWorld {
    let params = EconParams {
        frictionless: true,
        ..EconParams::default()
    };
    let inputs = Arc::new(crate::fixture::invest_world());
    EconWorld::new(inputs, params, TradeParams::default())
}
