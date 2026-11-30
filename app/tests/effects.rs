//! W2 (specs/p3/PLAN.md Branch W): the effects job runs a branch against its parent over the
//! scenario's seeds and gives one paired effect per province; a branch with no edits of its own
//! differs from its parent by nothing.

use std::sync::Arc;

use ceteris_app::econ::Layout;
use ceteris_app::effects::{Job, Pairing, Request};
use ceteris_app::modes::Mode;
use ceteris_econ::fixture::small_world;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_run::EditKind;
use ceteris_run::commands::user_edit;
use ceteris_trade::TradeParams;

fn request(branch_log: Vec<ceteris_run::Edit>) -> Request {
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
        },
        mode: Mode::Wage,
        ticks: 24,
        provinces: Layout::new(world.world()).provinces(),
    }
}

#[test]
fn the_job_gives_a_paired_effect_per_province() {
    let job = Job::spawn(|| Ok(Arc::new(small_world())), || {});
    let same = request(vec![]);
    job.send(same.clone());
    let d = job.wait().unwrap().unwrap();
    assert_eq!(d.request, same);
    assert_eq!(d.effects.len(), same.provinces);
    for e in &d.effects {
        assert_eq!(e.as_ref().unwrap().interval.mean, 0.0);
    }

    let tariff = request(vec![user_edit(
        13,
        EditKind::Policy,
        "tariff.0.1.0",
        0.2,
        None,
    )]);
    job.send(tariff.clone());
    let d = job.wait().unwrap().unwrap();
    assert_eq!(d.request, tariff);
    assert!(
        d.effects
            .iter()
            .flatten()
            .any(|e| e.interval.mean != 0.0 && e.sign_share > 0.5),
        "a tariff moves some province's wage"
    );
}

#[test]
fn a_failed_build_is_the_result_of_every_request() {
    let job = Job::spawn(|| Err("no pack".into()), || {});
    job.send(request(vec![]));
    assert_eq!(job.wait().unwrap().err().as_deref(), Some("no pack"));
}
