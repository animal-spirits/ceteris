//! The equilibrium comparison of a tariff branch (design 14.7; ADRs 0584, 0608; #1147): the
//! branch against its parent and against the reference model, run as a background job through
//! the code `ceteris explain --reference` runs, so the panel and the `reference_comparison` table
//! cannot disagree. The panel shows each outcome's verdict at the graded horizon and at the
//! ten-year mark.

use std::path::PathBuf;
use std::sync::Arc;

use ceteris_calibrate::compare;
use ceteris_calibrate::comparison::{PAIR_OUTCOMES, Row, horizon, verdict};
use ceteris_econ::{EconInputs, EconParams};
use ceteris_run::Edit;
use ceteris_run::ensemble::register_priors;

use crate::clock;
use crate::effects::Pairing;
use crate::strings::tr;

/// The branch to compare, read at the cursor `ticks`, on the pack in `pack`.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub pairing: Pairing,
    pub ticks: u32,
    /// The pack the inputs came from; the reference is solved at its own point when the pack
    /// is calibrated, as the CLI does.
    pub pack: Option<PathBuf>,
}

pub struct Comparison {
    pub request: Request,
    /// The rows `reference_comparison.arrow` holds for the same run (ADR 0609).
    pub rows: Vec<Row>,
}

/// The branch's own edits beyond its parent.
fn own(p: &Pairing) -> Vec<&Edit> {
    p.branch_log
        .iter()
        .filter(|e| !p.baseline_log.contains(e))
        .collect()
}

/// Whether the branch sets one tariff of its own, the experiment the comparison reads.
pub fn available(p: &Pairing) -> bool {
    compare::tariff_pair(&own(p)).is_ok()
}

/// Runs the comparison with the parameters the app's worlds use. The reference's exports go
/// to a folder of this process under the system's temporary folder, removed afterwards.
pub fn run(inputs: &Arc<EconInputs>, r: &Request) -> Result<Comparison, String> {
    let base = (EconParams::default(), inputs.trade_params());
    let p = &r.pairing;
    let (baseline_log, branch_log) = p.logs(inputs)?;
    let logs = (baseline_log.as_slice(), branch_log.as_slice());
    let pack = r.pack.as_deref().filter(|_| inputs.steady.is_some());
    let edit = compare::edit_month(logs.0, logs.1, None);
    let pair = compare::check(inputs, logs, edit, pack)?;
    let request = compare::Request {
        inputs,
        base: &base,
        priors: &register_priors(),
        logs,
        seeds: &p.seeds,
        ticks: r.ticks,
        edit,
        pair,
        pack,
    };
    let dir = std::env::temp_dir()
        .join(env!("CARGO_PKG_NAME"))
        .join(std::process::id().to_string());
    let rows = compare::run(&request, &dir, &mut |line| tracing::debug!("{line}"));
    let _ = std::fs::remove_dir_all(&dir);
    Ok(Comparison {
        request: r.clone(),
        rows: rows?,
    })
}

/// One outcome of the panel: its verdict at the graded horizon and at the ten-year mark.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub outcome: String,
    pub graded: String,
    pub ten_year: String,
    /// The outcome does not agree at the graded horizon (ADR 0584).
    pub flagged: bool,
}

/// ADR 0584's verdict at the graded horizon, or at the ten-year mark with ADR 0608's.
fn verdict_text(v: &str, ten_year: bool) -> String {
    let id = match (v, ten_year) {
        (verdict::AGREES, false) => "comparison-agrees",
        (verdict::AGREES, true) => "comparison-ten-agrees",
        (verdict::STILL_ADJUSTING, _) => "comparison-ten-adjusting",
        (_, false) => "comparison-flagged",
        (_, true) => "comparison-ten-flagged",
    };
    tr(id, &[])
}

/// The outcomes' names, in [`PAIR_OUTCOMES`] order.
const OUTCOMES: [&str; PAIR_OUTCOMES.len()] = [
    "comparison-importer-output",
    "comparison-exporter-output",
    "comparison-flow",
    "comparison-importer-price",
    "comparison-mean-wage",
];

/// The panel from the comparison's rows: a note giving the graded horizon and the ten-year
/// mark, and a line per outcome in [`PAIR_OUTCOMES`] order. No headline score (#902).
pub fn panel(rows: &[Row], members: usize) -> (String, Vec<Line>) {
    let at = |horizons: &[&str]| -> Vec<&Row> {
        PAIR_OUTCOMES
            .iter()
            .filter_map(|o| {
                rows.iter()
                    .find(|r| r.outcome == *o && horizons.contains(&r.horizon))
            })
            .collect()
    };
    let graded = at(&[horizon::GRADED, horizon::CAP_UNSETTLED]);
    let ten = at(&[horizon::TEN_YEAR]);
    let (Some(g), Some(t)) = (graded.first(), ten.first()) else {
        return (String::new(), Vec::new());
    };
    let id = if g.horizon == horizon::GRADED {
        "comparison-settled"
    } else {
        "comparison-unsettled"
    };
    let note = tr(
        id,
        &[
            ("date", &clock::date(g.month, 0)),
            ("ten", &clock::date(t.month, 0)),
            ("members", &members.to_string()),
        ],
    );
    let lines = graded
        .iter()
        .zip(&ten)
        .zip(OUTCOMES)
        .map(|((g, t), name)| Line {
            outcome: tr(name, &[]),
            graded: verdict_text(g.verdict, false),
            ten_year: verdict_text(t.verdict, true),
            flagged: g.verdict == verdict::FLAGGED,
        })
        .collect();
    (note, lines)
}

#[cfg(test)]
mod tests {
    use ceteris_calibrate::comparison::{Graded, Reading, rows};
    use ceteris_run::effects::Interval;

    use super::*;

    fn reading(mean: f64, reference: f64) -> Reading {
        Reading {
            simulated: Interval {
                mean,
                lo: mean * 0.9,
                hi: mean * 1.1,
            },
            reference,
        }
    }

    /// Planted readings: importer output agrees throughout, exporter output is flagged at the
    /// graded horizon, the flow agrees there but not at the ten-year mark.
    pub(crate) fn planted(settled: bool) -> Vec<Row> {
        let at = |flow: f64, exporter: f64| {
            vec![
                reading(1.0, 1.0),
                reading(1.0, exporter),
                reading(1.0, flow),
                reading(-1.0, -1.0),
                reading(0.5, 0.5),
            ]
        };
        let graded = Graded {
            reads: vec![(64, at(3.0, 1.0)), (124, at(3.0, 1.0)), (184, at(1.0, 3.0))],
            settled,
        };
        rows((8, &at(1.0, 1.0)), (28, &at(1.0, 1.0)), &graded)
    }

    #[test]
    fn the_panel_shows_each_verdict_at_the_graded_horizon_and_the_ten_year_mark() {
        let (note, lines) = panel(&planted(true), 8);
        assert_eq!(lines.len(), PAIR_OUTCOMES.len());
        let text: Vec<(&str, &str, &str, bool)> = lines
            .iter()
            .map(|l| {
                (
                    l.outcome.as_str(),
                    l.graded.as_str(),
                    l.ten_year.as_str(),
                    l.flagged,
                )
            })
            .collect();
        assert_eq!(
            text[..3],
            [
                ("Importer output", "Agrees", "Ten years: agrees", false),
                ("Exporter output", "Flagged", "Ten years: agrees", true),
                (
                    "Exporter to importer trade",
                    "Agrees",
                    "Ten years: still adjusting",
                    false
                ),
            ]
        );
        assert!(note.starts_with("Graded at "), "{note}");
        assert!(note.contains("8 members"), "{note}");
        let (note, _) = panel(&planted(false), 8);
        assert!(note.starts_with("No settled horizon"), "{note}");
        assert_eq!(panel(&[], 8), (String::new(), Vec::new()));
    }

    #[test]
    fn a_branch_without_one_tariff_of_its_own_has_no_comparison() {
        use ceteris_run::EditKind;
        use ceteris_run::commands::user_edit;
        let tariff = user_edit(4, EditKind::Policy, "tariff.0.1.0", 0.25, None);
        let mut p = Pairing {
            branch: "tariff".into(),
            baseline: "main".into(),
            branch_log: vec![tariff.clone()],
            baseline_log: vec![],
            seeds: vec![1],
            replay: Default::default(),
        };
        assert!(available(&p));
        p.baseline_log = vec![tariff];
        assert!(!available(&p));
    }
}
