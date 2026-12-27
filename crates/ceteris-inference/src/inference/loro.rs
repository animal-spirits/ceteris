//! Leave-one-region-out validation (spec 15.7; `specs/inference/PREREGISTRATION.md` section 5;
//! RFC 0381). For each World Bank region the pack assigns, every free parameter is re-estimated
//! without that region's targets and the region is scored under the leave-out estimates; the
//! three pass rules (stability, transfer, skill) are counted over the regions. The fit and the
//! score are closures: this module never runs the simulator itself.

use super::Bounds;
use ceteris_calibrate::json::Json;

/// Regions the protocol counts over (the World Bank's seven).
pub const REGIONS: usize = 7;
/// Regions in which each rule must hold.
pub const MIN_REGIONS: usize = 6;
/// A leave-out estimate within this factor of the full-sample one is stable.
pub const STABILITY_FACTOR: f64 = 1.5;
/// A region's leave-out CRPS at most this multiple of its full-sample CRPS keeps its skill.
pub const SKILL_RATIO: f64 = 1.2;

/// Estimates every parameter from the targets of the countries marked kept.
pub type FitFn<'a> = dyn FnMut(&[bool]) -> Result<Fit, String> + 'a;
/// Scores one region's countries under a parameter vector.
pub type ScoreFn<'a> = dyn FnMut(&[f64], &[usize]) -> Result<Score, String> + 'a;

/// One estimation: an estimate per parameter and whether it was held at its full-sample value
/// (a moment observed only in the left-out region, step 1 of the protocol).
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub estimates: Vec<f64>,
    pub held: Vec<bool>,
}

/// A region's score under one parameter vector: each moment's pass, judged by the caller under
/// the pre-registration's section 2 rules, and the in-window CRPS.
#[derive(Clone, Debug, PartialEq)]
pub struct Score {
    pub moments: Vec<(String, bool)>,
    pub crps: f64,
}

/// One left-out region.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub region: String,
    pub countries: usize,
    pub fit: Fit,
    /// Per parameter: within the factor of the full-sample estimate and inside its range.
    pub stable: Vec<bool>,
    pub full: Score,
    pub left_out: Score,
    /// Moments that pass under the full-sample parameters and fail under the leave-out ones.
    pub lost: Vec<String>,
    pub skill: bool,
}

impl Row {
    pub fn transfer(&self) -> bool {
        self.lost.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    /// Fewer than [`REGIONS`] regions were scored, so no rule can be counted.
    Incomplete,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub names: Vec<String>,
    pub full: Vec<f64>,
    pub rows: Vec<Row>,
    /// Countries the pack gives no region (an aggregate): never left out.
    pub unassigned: Vec<String>,
}

impl Report {
    /// Regions in which parameter `p` is stable.
    pub fn stable_in(&self, p: usize) -> usize {
        self.rows.iter().filter(|r| r.stable[p]).count()
    }

    pub fn transfer_in(&self) -> usize {
        self.rows.iter().filter(|r| r.transfer()).count()
    }

    pub fn skill_in(&self) -> usize {
        self.rows.iter().filter(|r| r.skill).count()
    }

    /// Parameters unstable in at least one region, flagged as working only where fitted
    /// (spec 15.7), whatever the count.
    pub fn flagged_parameters(&self) -> Vec<&str> {
        (0..self.names.len())
            .filter(|&p| self.stable_in(p) < self.rows.len())
            .map(|p| self.names[p].as_str())
            .collect()
    }

    /// Regions that fail transfer or skill, flagged likewise.
    pub fn flagged_regions(&self) -> Vec<&str> {
        self.rows
            .iter()
            .filter(|r| !r.transfer() || !r.skill)
            .map(|r| r.region.as_str())
            .collect()
    }

    pub fn verdict(&self) -> Verdict {
        if self.rows.len() != REGIONS {
            return Verdict::Incomplete;
        }
        let stable = (0..self.names.len()).all(|p| self.stable_in(p) >= MIN_REGIONS);
        if stable && self.transfer_in() >= MIN_REGIONS && self.skill_in() >= MIN_REGIONS {
            Verdict::Pass
        } else {
            Verdict::Fail
        }
    }

    pub fn report(&self) -> String {
        let mut s = format!(
            "leave-one-region-out: {} regions; stability needs {MIN_REGIONS} of {REGIONS}\n",
            self.rows.len()
        );
        for r in &self.rows {
            let held: Vec<&str> = (0..self.names.len())
                .filter(|&p| r.fit.held[p])
                .map(|p| self.names[p].as_str())
                .collect();
            s += &format!(
                "{} ({} countries): CRPS {:.4} against {:.4}{}{}{}\n",
                r.region,
                r.countries,
                r.left_out.crps,
                r.full.crps,
                if r.skill { "" } else { " SKILL LOST" },
                if r.lost.is_empty() {
                    String::new()
                } else {
                    format!(" lost {}", r.lost.join(", "))
                },
                if held.is_empty() {
                    String::new()
                } else {
                    format!(" (held at full sample: {})", held.join(", "))
                },
            );
            for (p, name) in self.names.iter().enumerate() {
                s += &format!(
                    "  {name}: {:.6} against {:.6}{}\n",
                    r.fit.estimates[p],
                    self.full[p],
                    if r.stable[p] { "" } else { " UNSTABLE" },
                );
            }
        }
        if !self.unassigned.is_empty() {
            s += &format!("never left out: {}\n", self.unassigned.join(", "));
        }
        s += &format!(
            "flagged parameters: {:?}; flagged regions: {:?}; verdict {:?}\n",
            self.flagged_parameters(),
            self.flagged_regions(),
            self.verdict()
        );
        s
    }

    pub fn json(&self) -> Json {
        let flag = |b: bool| Json::Int(i64::from(b));
        let floats = |v: &[f64]| Json::List(v.iter().map(|x| Json::Float(*x)).collect());
        let flags = |v: &[bool]| Json::List(v.iter().map(|b| flag(*b)).collect());
        let texts = |v: &[&str]| Json::List(v.iter().map(|t| Json::Str((*t).into())).collect());
        let rows = self
            .rows
            .iter()
            .map(|r| {
                let lost: Vec<&str> = r.lost.iter().map(String::as_str).collect();
                Json::object([
                    ("region", Json::Str(r.region.clone())),
                    ("countries", Json::Int(r.countries as i64)),
                    ("estimates", floats(&r.fit.estimates)),
                    ("held", flags(&r.fit.held)),
                    ("stable", flags(&r.stable)),
                    ("crps_full", Json::Float(r.full.crps)),
                    ("crps_left_out", Json::Float(r.left_out.crps)),
                    ("lost", texts(&lost)),
                    ("skill", flag(r.skill)),
                ])
            })
            .collect();
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let unassigned: Vec<&str> = self.unassigned.iter().map(String::as_str).collect();
        Json::object([
            ("parameters", texts(&names)),
            ("full", floats(&self.full)),
            ("regions", Json::List(rows)),
            ("never_left_out", texts(&unassigned)),
            ("flagged_parameters", texts(&self.flagged_parameters())),
            ("flagged_regions", texts(&self.flagged_regions())),
            ("verdict", Json::Str(format!("{:?}", self.verdict()))),
        ])
    }
}

fn check_fit(fit: &Fit, n: usize, what: &str) -> Result<(), String> {
    if fit.estimates.len() != n || fit.held.len() != n {
        return Err(format!(
            "{what}: {} estimates and {} held flags for {n} parameters",
            fit.estimates.len(),
            fit.held.len()
        ));
    }
    if let Some(p) = fit.estimates.iter().position(|x| !x.is_finite()) {
        return Err(format!("{what}: parameter {p} is {}", fit.estimates[p]));
    }
    Ok(())
}

fn check_score(s: &Score, what: &str) -> Result<(), String> {
    if !(s.crps.is_finite() && s.crps > 0.0) {
        return Err(format!("{what}: CRPS {} is not positive", s.crps));
    }
    Ok(())
}

/// Runs the protocol. `regions[i]` is country `i`'s region (empty for none) and `codes[i]` its
/// code; `bounds` are the parameters' register ranges. `fit(kept)` estimates every parameter
/// from the targets of the countries with `kept[i]`; `score(params, members)` scores the
/// countries `members` (one region) under `params`. Regions are taken in name order.
pub fn run(
    codes: &[String],
    regions: &[String],
    names: &[String],
    bounds: &Bounds,
    fit: &mut FitFn,
    score: &mut ScoreFn,
) -> Result<Report, String> {
    let n = names.len();
    if codes.len() != regions.len() || bounds.dim() != n {
        return Err(format!(
            "{} codes, {} regions, {n} parameters and {} bounds",
            codes.len(),
            regions.len(),
            bounds.dim()
        ));
    }
    let full = fit(&vec![true; codes.len()])?;
    check_fit(&full, n, "full sample")?;
    if full.held.iter().any(|h| *h) {
        return Err("full sample: no parameter can be held".into());
    }
    if let Some(p) = full.estimates.iter().position(|x| *x == 0.0) {
        return Err(format!(
            "{}: full-sample estimate 0 leaves the factor band undefined",
            names[p]
        ));
    }
    let mut distinct: Vec<&str> = regions
        .iter()
        .filter(|r| !r.is_empty())
        .map(String::as_str)
        .collect();
    distinct.sort_unstable();
    distinct.dedup();
    let mut rows = Vec::with_capacity(distinct.len());
    for region in distinct {
        let members: Vec<usize> = (0..codes.len()).filter(|&i| regions[i] == region).collect();
        let kept: Vec<bool> = regions.iter().map(|r| r != region).collect();
        let left = fit(&kept)?;
        check_fit(&left, n, region)?;
        let stable = (0..n)
            .map(|p| {
                let (x, f) = (left.estimates[p], full.estimates[p]);
                let ratio = x / f;
                left.held[p]
                    || ((1.0 / STABILITY_FACTOR..=STABILITY_FACTOR).contains(&ratio)
                        && bounds.lo[p] <= x
                        && x <= bounds.hi[p])
            })
            .collect();
        let full_score = score(&full.estimates, &members)?;
        let left_score = score(&left.estimates, &members)?;
        check_score(&full_score, region)?;
        check_score(&left_score, region)?;
        let mut lost = Vec::new();
        for (m, pass) in &full_score.moments {
            let after = left_score
                .moments
                .iter()
                .find(|(k, _)| k == m)
                .ok_or_else(|| {
                    format!("{region}: moment {m} not scored under the leave-out fit")
                })?;
            if *pass && !after.1 {
                lost.push(m.clone());
            }
        }
        rows.push(Row {
            region: region.to_owned(),
            countries: members.len(),
            skill: left_score.crps <= SKILL_RATIO * full_score.crps,
            fit: left,
            stable,
            full: full_score,
            left_out: left_score,
            lost,
        });
    }
    Ok(Report {
        names: names.to_vec(),
        full: full.estimates,
        rows,
        unassigned: (0..codes.len())
            .filter(|&i| regions[i].is_empty())
            .map(|i| codes[i].clone())
            .collect(),
    })
}
