//! W4 (specs/p3/PLAN.md Branch W): the why job splits a province's effect over the channels by
//! Shapley value under CRN; the parts are shares of the effect and add up to all of it.

use std::sync::Arc;

use ceteris_app::econ::Layout;
use ceteris_app::effects::{Job, Pairing};
use ceteris_app::modes::Mode;
use ceteris_app::why::{self, Request};
use ceteris_econ::fixture::small_world;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_run::EditKind;
use ceteris_run::commands::user_edit;
use ceteris_trade::TradeParams;

fn request(branch_log: Vec<ceteris_run::Edit>, province: usize) -> Request {
    let world = EconWorld::sim(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    );
    Request {
        pairing: Pairing {
            branch: "tariff".into(),
            baseline: "main".into(),
            branch_log,
            baseline_log: vec![],
            seeds: vec![1, 2, 3],
            replay: Default::default(),
        },
        mode: Mode::Wage,
        ticks: 18,
        provinces: Layout::new(world.world()).provinces(),
        province,
    }
}

#[test]
fn the_parts_of_an_effect_are_shares_that_add_up_to_it() {
    let job = Job::spawn(|| Ok(Arc::new(small_world())), why::run, || {});
    job.send(request(vec![], 0));
    let none = job.wait().unwrap().unwrap();
    assert_eq!(none.total, 0.0);
    assert!(none.channels.is_empty());

    let tariff = vec![user_edit(13, EditKind::Policy, "tariff.0.1.0", 0.2, None)];
    job.send(request(tariff, 0));
    let w = job.wait().unwrap().unwrap();
    assert_eq!(w.title, "Wage");
    assert_ne!(w.total, 0.0);
    let names: Vec<&str> = w.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["direct", "prices", "wages", "trade shares"]);
    let sum: f64 = w.channels.iter().map(|c| c.share).sum();
    assert!((sum - 1.0).abs() < 1e-9, "shares sum to {sum}");
    assert!(why::unexplained(&w.channels).abs() < 1e-9);
    for c in &w.channels {
        assert!(c.lo <= c.share && c.share <= c.hi, "{c:?}");
    }
}
