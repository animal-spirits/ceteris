//! W2 effects job (specs/p3/PLAN.md Branch W): the current branch against its parent over the
//! scenario's seeds, each member with its register-prior draw shared by both (CRN), run to the
//! cursor on its own thread; the result is one paired effect per pack province of a map mode,
//! the input of the difference map. The runs are those of `ceteris effects`.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use ceteris_core::rng::Seed;
use ceteris_econ::ensemble::{Member, MemberError, run_pair};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_run::Edit;
use ceteris_run::effects::{BOOTSTRAP_LEVEL, Effect, effect};
use ceteris_run::ensemble::register_priors;

use crate::econ::{Layout, View};
use crate::inspect::Row;
use crate::modes::{Mode, fmt, series};

/// A branch and its baseline (the parent), their edit logs and the seeds of the members.
#[derive(Clone, Debug, PartialEq)]
pub struct Pairing {
    pub branch: String,
    pub baseline: String,
    pub branch_log: Vec<Edit>,
    pub baseline_log: Vec<Edit>,
    pub seeds: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub pairing: Pairing,
    pub mode: Mode,
    pub ticks: u32,
    /// Pack provinces.
    pub provinces: usize,
}

pub struct Diff {
    pub request: Request,
    pub title: String,
    pub unit: &'static str,
    /// Per pack province; `None` where the economy has no province or a member has no value.
    pub effects: Vec<Option<Effect>>,
}

/// The paired effect per province from each member's values (`[member][province]`), the
/// bootstrap keyed as in `ceteris effects`.
pub fn per_province(branch: &[Vec<f64>], baseline: &[Vec<f64>]) -> Vec<Option<Effect>> {
    let provinces = branch.first().map_or(0, Vec::len);
    (0..provinces)
        .map(|p| {
            let b: Vec<f64> = branch.iter().map(|m| m[p]).collect();
            let a: Vec<f64> = baseline.iter().map(|m| m[p]).collect();
            b.iter()
                .chain(&a)
                .all(|x| x.is_finite())
                .then(|| effect(&b, &a, Seed(1)))
        })
        .collect()
}

/// Runs a request over `inputs` with the parameters the app's worlds use.
pub fn run(inputs: &Arc<EconInputs>, r: &Request) -> Result<Diff, String> {
    let base = (EconParams::default(), inputs.trade_params());
    let p = &r.pairing;
    let mut title = None;
    let values = |w: &EconWorld| {
        let view = View::of(w, r.ticks, &Arc::new(Layout::new(w)));
        series(r.mode, r.provinces, &view).map(|s| (s.title, s.unit, s.values))
    };
    let pair = run_pair(
        inputs,
        &base,
        &register_priors(),
        (&p.baseline_log, &p.branch_log),
        &p.seeds,
        r.ticks,
        values,
    )
    .map_err(|e| match e {
        MemberError::Edit(e) => e.to_string(),
        MemberError::Invariant(v) => v.to_string(),
    })?;
    type Outcome = Option<(String, &'static str, Vec<f64>)>;
    let mut take = |members: Vec<Member<Outcome>>| {
        members
            .into_iter()
            .map(|m| {
                let (t, unit, v) = m.outcome.ok_or("this map mode has no values")?;
                title.get_or_insert((t, unit));
                Ok(v)
            })
            .collect::<Result<Vec<Vec<f64>>, String>>()
    };
    let (branch, baseline) = (take(pair.branch)?, take(pair.baseline)?);
    let (title, unit) = title.ok_or("the scenario has no seeds")?;
    Ok(Diff {
        request: r.clone(),
        title,
        unit,
        effects: per_province(&branch, &baseline),
    })
}

fn signed(x: f64) -> String {
    let s = fmt(x);
    if x > 0.0 { format!("+{s}") } else { s }
}

/// The inspector's rows for pack province `p`: the mean difference, its bootstrap interval and
/// the share of members agreeing on its sign. Empty where the province has no effect.
pub fn rows(d: &Diff, p: usize) -> Vec<Row> {
    let Some(Some(e)) = d.effects.get(p) else {
        return Vec::new();
    };
    let row = |key: &str, value: String| Row {
        key: key.into(),
        value,
        number: true,
        heading: false,
    };
    let pairing = &d.request.pairing;
    vec![
        Row {
            key: format!("{} minus {}", pairing.branch, pairing.baseline),
            value: String::new(),
            number: false,
            heading: true,
        },
        row(
            "Mean difference",
            format!("{} {}", signed(e.interval.mean), d.unit),
        ),
        row(
            &format!("{:.0}% interval", BOOTSTRAP_LEVEL * 100.0),
            format!("{} to {}", signed(e.interval.lo), signed(e.interval.hi)),
        ),
        row(
            "Members agreeing on the sign",
            format!("{:.0}% of {}", e.sign_share * 100.0, pairing.seeds.len()),
        ),
    ]
}

/// The job's thread: it builds its inputs once, then runs the newest request waiting, so a
/// request overtaken by another while it waits is never run.
pub struct Job {
    requests: Sender<Request>,
    results: Receiver<Result<Diff, String>>,
}

impl Job {
    pub fn spawn(
        build: impl FnOnce() -> Result<Arc<EconInputs>, String> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (requests, input) = channel::<Request>();
        let (output, results) = channel();
        std::thread::spawn(move || {
            let mut inputs = None;
            let mut build = Some(build);
            while let Ok(first) = input.recv() {
                let request = input.try_iter().last().unwrap_or(first);
                if inputs.is_none() {
                    inputs = Some(build.take().expect("built once")());
                }
                let result = match inputs.as_ref().expect("set above") {
                    Ok(i) => run(i, &request),
                    Err(e) => Err(e.clone()),
                };
                if output.send(result).is_err() {
                    return;
                }
                wake();
            }
        });
        Self { requests, results }
    }

    pub fn send(&self, request: Request) {
        let _ = self.requests.send(request);
    }

    /// The newest result published since the last call. Never blocks.
    pub fn latest(&self) -> Option<Result<Diff, String>> {
        self.results.try_iter().last()
    }

    /// Blocks for the next result; for tests.
    pub fn wait(&self) -> Option<Result<Diff, String>> {
        self.results.recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff(effects: Vec<Option<Effect>>) -> Diff {
        Diff {
            request: Request {
                pairing: Pairing {
                    branch: "tariff".into(),
                    baseline: "main".into(),
                    branch_log: vec![],
                    baseline_log: vec![],
                    seeds: vec![1, 2, 3, 4],
                },
                mode: Mode::Wage,
                ticks: 12,
                provinces: effects.len(),
            },
            title: "Wage".into(),
            unit: "per labour unit",
            effects,
        }
    }

    #[test]
    fn inspector_rows_give_mean_interval_and_agreement() {
        let e = per_province(
            &[vec![2.0], vec![3.0], vec![1.5], vec![0.5]],
            &vec![vec![1.0]; 4],
        );
        let rows = rows(&diff(e), 0);
        let text: Vec<(String, String)> = rows.into_iter().map(|r| (r.key, r.value)).collect();
        assert_eq!(text[0], ("tariff minus main".into(), String::new()));
        assert_eq!(
            text[1],
            ("Mean difference".into(), "+0.750 per labour unit".into())
        );
        assert_eq!(text[2].0, "90% interval");
        assert_eq!(
            text[3],
            ("Members agreeing on the sign".into(), "75% of 4".into())
        );
        assert!(super::rows(&diff(vec![None]), 0).is_empty());
    }

    #[test]
    fn province_without_a_value_in_any_member_has_no_effect() {
        let branch = vec![vec![2.0, f64::NAN, 1.0], vec![4.0, 1.0, 1.0]];
        let baseline = vec![vec![1.0, 1.0, 1.0], vec![1.0, 1.0, 1.0]];
        let e = per_province(&branch, &baseline);
        assert_eq!(e[0].as_ref().map(|e| e.interval.mean), Some(2.0));
        assert!(e[1].is_none());
        let zero = e[2].as_ref().unwrap();
        assert_eq!(zero.interval.mean, 0.0);
    }
}
