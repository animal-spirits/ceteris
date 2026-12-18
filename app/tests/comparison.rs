//! #1147 (design 14.7; ADRs 0584, 0608, 0609): the app's equilibrium comparison of a tariff
//! branch runs the code `ceteris explain --reference` runs, and the panel's verdicts are the
//! rows of `reference_comparison` at the graded horizon and the ten-year mark.

use std::sync::Arc;

use ceteris_app::comparison::{self, Request};
use ceteris_app::effects::{Job, Pairing};
use ceteris_calibrate::comparison::PAIR_OUTCOMES;
use ceteris_econ::fixture::small_world;
use ceteris_run::EditKind;
use ceteris_run::commands::user_edit;

#[test]
fn the_panel_gives_the_verdicts_of_the_comparison_rows() {
    let job = Job::spawn(|| Ok(Arc::new(small_world())), comparison::run, || {});
    let request = Request {
        pairing: Pairing {
            branch: "tariff".into(),
            baseline: "main".into(),
            branch_log: vec![user_edit(4, EditKind::Policy, "tariff.0.1.0", 0.25, None)],
            baseline_log: vec![],
            seeds: vec![1, 2],
            replay: Default::default(),
        },
        ticks: 8,
        pack: None,
    };
    job.send(request.clone());
    let c = job.wait().unwrap().unwrap();
    assert_eq!(c.request, request);
    // the horizons count from the edit at month 4: the ten-year mark is month 124 (ADR 0606)
    let at = |horizons: &[&str]| -> Vec<_> {
        c.rows
            .iter()
            .filter(|r| horizons.contains(&r.horizon))
            .collect()
    };
    let (graded, ten) = (at(&["graded", "cap_unsettled"]), at(&["ten_year"]));
    assert_eq!(graded.len(), PAIR_OUTCOMES.len());
    assert!(ten.iter().all(|r| r.month == 124));
    let (note, lines) = comparison::panel(&c.rows, 2);
    assert!(note.contains("2 members"), "{note}");
    assert_eq!(lines.len(), PAIR_OUTCOMES.len());
    for ((line, g), t) in lines.iter().zip(&graded).zip(&ten) {
        assert_eq!(line.flagged, g.verdict == "flagged", "{line:?} {g:?}");
        let graded = if g.verdict == "agrees" {
            "Agrees"
        } else {
            "Flagged"
        };
        assert_eq!(line.graded, graded);
        let ten = match t.verdict {
            "agrees" => "Ten years: agrees",
            "still_adjusting" => "Ten years: still adjusting",
            _ => "Ten years: flagged",
        };
        assert_eq!(line.ten_year, ten);
    }

    // a branch without a tariff of its own is refused before any member runs
    job.send(Request {
        pairing: Pairing {
            branch_log: vec![],
            ..request.pairing
        },
        ..request
    });
    let e = job.wait().unwrap().err().unwrap();
    assert!(e.contains("no tariff edit of its own"), "{e}");
}
