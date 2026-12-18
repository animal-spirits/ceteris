//! W2 effects job (specs/p3/PLAN.md Branch W): the current branch against its parent over the
//! scenario's seeds, each member with its register-prior draw shared by both (CRN), run to the
//! cursor on its own thread; the result is one paired effect per pack province of a map mode,
//! the input of the difference map. The runs are those of `ceteris effects`.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use ceteris_core::rng::Seed;
use ceteris_econ::ensemble::{Member, MemberError, run_pair_path};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_run::effects::{BOOTSTRAP_LEVEL, Effect, effect, mean, quantile};
use ceteris_run::ensemble::register_priors;
use ceteris_run::{Edit, ReplaySel};

use crate::econ::{Layout, View};
use crate::fan::Band;
use crate::inspect::Row;
use crate::modes::{Mode, fmt, series};
use crate::strings::tr;

/// A branch and its baseline (the parent), their edit logs and the seeds of the members.
#[derive(Clone, Debug, PartialEq)]
pub struct Pairing {
    pub branch: String,
    pub baseline: String,
    pub branch_log: Vec<Edit>,
    pub baseline_log: Vec<Edit>,
    pub seeds: Vec<u64>,
    /// The scenario's replay choice, whose events both runs apply.
    pub replay: ReplaySel,
}

impl Pairing {
    /// The baseline's and the branch's logs with replay's events, as the CLI runs them
    /// (RFC RFCNUM).
    pub fn logs(&self, inputs: &EconInputs) -> Result<(Vec<Edit>, Vec<Edit>), String> {
        let log = |l: &[Edit]| {
            inputs
                .with_replay(self.replay, l.iter().cloned())
                .map_err(|e| e.to_string())
        };
        Ok((log(&self.baseline_log)?, log(&self.branch_log)?))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub pairing: Pairing,
    pub mode: Mode,
    pub ticks: u32,
    /// Pack provinces.
    pub provinces: usize,
}

/// Samples along a path: about this many, whatever the horizon (W3).
pub const SAMPLES: u32 = 48;

/// One province's paths across members (W3): each branch's 5th, 50th and 95th percentiles and
/// the paired difference's 5th percentile, mean and 95th percentile, per sampled tick.
#[derive(Clone, Debug, PartialEq)]
pub struct Fan {
    pub branch: Vec<Band>,
    pub baseline: Vec<Band>,
    pub difference: Vec<Band>,
}

pub struct Diff {
    pub request: Request,
    pub title: String,
    pub unit: String,
    /// Per pack province; `None` where the economy has no province or a member has no value.
    pub effects: Vec<Option<Effect>>,
    /// Per pack province, `None` as for `effects`.
    pub fans: Vec<Option<Fan>>,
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

fn band(tick: u32, x: &[f64], mid: f64) -> Band {
    Band {
        tick: tick as f64,
        lo: quantile(x, 0.05),
        mid,
        hi: quantile(x, 0.95),
    }
}

/// The fan of each province from each member's sampled values (`[member][sample]` of
/// `(tick, values per province)`), the members of both branches sampled at the same ticks.
pub fn fans(
    branch: &[Vec<(u32, Vec<f64>)>],
    baseline: &[Vec<(u32, Vec<f64>)>],
) -> Vec<Option<Fan>> {
    let Some(first) = branch.first() else {
        return Vec::new();
    };
    let provinces = first.first().map_or(0, |s| s.1.len());
    (0..provinces)
        .map(|p| {
            let mut fan = Fan {
                branch: Vec::new(),
                baseline: Vec::new(),
                difference: Vec::new(),
            };
            for (s, &(tick, _)) in first.iter().enumerate() {
                let at = |m: &[Vec<(u32, Vec<f64>)>]| -> Vec<f64> {
                    m.iter().map(|m| m[s].1[p]).collect()
                };
                let (b, a) = (at(branch), at(baseline));
                if !b.iter().chain(&a).all(|x| x.is_finite()) {
                    return None;
                }
                let d: Vec<f64> = b.iter().zip(&a).map(|(b, a)| b - a).collect();
                fan.branch.push(band(tick, &b, quantile(&b, 0.5)));
                fan.baseline.push(band(tick, &a, quantile(&a, 0.5)));
                fan.difference.push(band(tick, &d, mean(&d)));
            }
            Some(fan)
        })
        .collect()
}

/// A member's failure in words.
pub fn member_error(e: MemberError) -> String {
    match e {
        MemberError::Edit(e) => e.to_string(),
        MemberError::Invariant(v) => v.to_string(),
        MemberError::Limits(e) => e.to_string(),
        MemberError::Calendar(e) => e.to_string(),
    }
}

/// Runs a request over `inputs` with the parameters the app's worlds use.
pub fn run(inputs: &Arc<EconInputs>, r: &Request) -> Result<Diff, String> {
    let base = (EconParams::default(), inputs.trade_params());
    let p = &r.pairing;
    let (baseline_log, branch_log) = p.logs(inputs)?;
    let mut title = None;
    let values = |w: &EconWorld| {
        let view = View::of(w, r.ticks, &Arc::new(Layout::new(w)));
        series(r.mode, r.provinces, &view).map(|s| (s.title, s.unit, s.values))
    };
    let pair = run_pair_path(
        inputs,
        &base,
        &register_priors(),
        (&baseline_log, &branch_log),
        &p.seeds,
        (r.ticks, r.ticks.div_ceil(SAMPLES)),
        values,
    )
    .map_err(member_error)?;
    type Path = Vec<(u32, Vec<f64>)>;
    type Outcome = Vec<(u32, Option<(String, String, Vec<f64>)>)>;
    let mut take = |members: Vec<Member<Outcome>>| {
        members
            .into_iter()
            .map(|m| {
                m.outcome
                    .into_iter()
                    .map(|(tick, o)| {
                        let (t, unit, v) = o.ok_or_else(|| tr("effects-no-values", &[]))?;
                        title.get_or_insert((t, unit));
                        Ok((tick, v))
                    })
                    .collect::<Result<Path, String>>()
            })
            .collect::<Result<Vec<Path>, String>>()
    };
    let (branch, baseline) = (take(pair.branch)?, take(pair.baseline)?);
    let (title, unit) = title.ok_or_else(|| tr("effects-no-seeds", &[]))?;
    let last = |m: &[Path]| -> Vec<Vec<f64>> {
        m.iter()
            .map(|p| p.last().map(|s| s.1.clone()).unwrap_or_default())
            .collect()
    };
    Ok(Diff {
        request: r.clone(),
        title,
        unit,
        effects: per_province(&last(&branch), &last(&baseline)),
        fans: fans(&branch, &baseline),
    })
}

pub fn signed(x: f64) -> String {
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
            key: tr(
                "effects-minus",
                &[("branch", &pairing.branch), ("baseline", &pairing.baseline)],
            ),
            value: String::new(),
            number: false,
            heading: true,
        },
        row(
            &tr("effects-mean", &[]),
            tr(
                "legend-range",
                &[("range", &signed(e.interval.mean)), ("unit", &d.unit)],
            ),
        ),
        row(
            &tr(
                "effects-interval",
                &[("percent", &format!("{:.0}", BOOTSTRAP_LEVEL * 100.0))],
            ),
            tr(
                "range-to",
                &[
                    ("low", &signed(e.interval.lo)),
                    ("high", &signed(e.interval.hi)),
                ],
            ),
        ),
        row(
            &tr("effects-agree", &[]),
            tr(
                "effects-share",
                &[
                    ("percent", &format!("{:.0}", e.sign_share * 100.0)),
                    ("members", &pairing.seeds.len().to_string()),
                ],
            ),
        ),
    ]
}

/// A background job: its thread builds its inputs on the first request, then runs the newest
/// request waiting, so a request overtaken by another while it waits is never run.
pub struct Job<Q, R> {
    requests: Sender<Q>,
    results: Receiver<Result<R, String>>,
}

impl<Q: Send + 'static, R: Send + 'static> Job<Q, R> {
    pub fn spawn(
        build: impl FnOnce() -> Result<Arc<EconInputs>, String> + Send + 'static,
        run: impl Fn(&Arc<EconInputs>, &Q) -> Result<R, String> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (requests, input) = channel::<Q>();
        let (output, results) = channel();
        std::thread::spawn(move || {
            let mut inputs = None;
            let mut build = Some(build);
            while let Ok(first) = input.recv() {
                let request = input.try_iter().last().unwrap_or(first);
                let inputs = inputs.get_or_insert_with(|| build.take().expect("built once")());
                let result = match inputs {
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

    pub fn send(&self, request: Q) {
        let _ = self.requests.send(request);
    }

    /// The newest result published since the last call. Never blocks.
    pub fn latest(&self) -> Option<Result<R, String>> {
        self.results.try_iter().last()
    }

    /// Blocks for the next result; for tests.
    pub fn wait(&self) -> Option<Result<R, String>> {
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
                    replay: Default::default(),
                },
                mode: Mode::Wage,
                ticks: 12,
                provinces: effects.len(),
            },
            title: "Wage".into(),
            unit: "per labour unit".into(),
            effects,
            fans: Vec::new(),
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
    fn fans_give_percentiles_per_branch_and_the_mean_difference_per_tick() {
        let path = |a: f64, b: f64| vec![(0, vec![1.0, a]), (12, vec![b, 1.0])];
        let branch = [path(1.0, 2.0), path(1.0, 4.0), path(f64::NAN, 3.0)];
        let baseline = [path(1.0, 1.0), path(1.0, 1.0), path(1.0, 1.0)];
        let f = fans(&branch, &baseline);
        let fan = f[0].as_ref().unwrap();
        assert_eq!(fan.branch[1].tick, 12.0);
        assert_eq!(fan.branch[1].mid, 3.0);
        assert!(fan.branch[1].lo < 3.0 && fan.branch[1].hi > 3.0);
        assert_eq!(fan.baseline[1].mid, 1.0);
        assert_eq!(fan.difference[0].mid, 0.0);
        assert_eq!(fan.difference[1].mid, 2.0);
        assert!(f[1].is_none());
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
