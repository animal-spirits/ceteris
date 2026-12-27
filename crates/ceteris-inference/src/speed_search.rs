//! The P9 Branch E2 calibration (spec 15.2, ADRs 0434 and 0436): ensemble members, the five
//! pooled statistics of `specs/inference/PREREGISTRATION.md` section 3, and the coordinate
//! bisection over kappa1, kappa2, kappa_w, delta_w and eta with the edge rule of section 2.

use std::sync::Arc;

use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_econ::edit::member_params;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::params::EconParams;
use ceteris_run::ensemble::{member_edits, register_priors};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use ceteris_trade::TradeParams;

use crate::speed_series::{
    Annual, Estimate, Month, calvo, pooled_cut_share, pooled_gap_half_life, pooled_median,
    pooled_slope, wage_changes,
};
use crate::speed_shocks::{Window, inventory_half_life, price_half_life};
use crate::speeds::band;

/// The calibrated parameters, in search order.
pub const TARGETS: [&str; 5] = [
    "trade.kappa1",
    "trade.kappa2",
    "econ.kappa_w",
    "econ.delta_w",
    "econ.eta",
];
/// Prior range of each parameter and whether it is bisected on a log scale (ADR 0436).
pub const PRIORS: [(f64, f64, bool); 5] = [
    (0.05, 0.5, true),
    (0.0, 0.5, false),
    (0.01, 0.15, false),
    (0.0, 1.0, false),
    (0.1, 1.0, false),
];
pub const MAX_STEPS: usize = 8;
pub const MAX_ROUNDS: usize = 3;
/// Members of a search ensemble and of the edge rule's recomputation (ADR 0107).
pub const K: usize = 32;
pub const K_LAB: usize = 256;
/// The Okun share rule: at least this many of the 20 economies inside the band (70%).
pub const OKUN_INSIDE: usize = 14;

pub type Speeds = [f64; 5];

/// The five pooled statistics of one ensemble.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moments {
    /// Calvo-equivalent monthly frequency of the pooled price half-life.
    pub kappa1: Option<Estimate>,
    /// Pooled inventory-gap half-life, months.
    pub kappa2: Option<Estimate>,
    /// Phillips slope on the US unemployment gap.
    pub kappa_w: Option<Estimate>,
    /// Share of notional US wage cuts still realised.
    pub delta_w: Option<Estimate>,
    /// US Okun coefficient.
    pub eta: Option<Estimate>,
    /// Of the 20 Okun economies, those inside the advanced band; a missing one is outside.
    pub okun_inside: usize,
}

impl Moments {
    /// Statistic `i` on the scale it is bisected on: kappa_w's is the slope's magnitude. A
    /// kappa1 gap that never decays is frequency 0, a kappa2 gap infinite half-life.
    pub fn estimate(&self, i: usize) -> Option<Estimate> {
        match i {
            0 => Some(self.kappa1.unwrap_or(Estimate {
                value: 0.0,
                se: 0.0,
            })),
            1 => Some(self.kappa2.unwrap_or(Estimate {
                value: f64::INFINITY,
                se: 0.0,
            })),
            2 => self.kappa_w.map(|e| Estimate {
                value: -e.value,
                se: e.se,
            }),
            3 => self.delta_w,
            _ => self.eta,
        }
    }

    /// Whether statistic `i` lies in its own band.
    pub fn inside(&self, i: usize) -> bool {
        self.estimate(i)
            .is_some_and(|e| e.value.is_finite() && band::inside(band_of(i), e.value))
    }

    /// The pass rule of parameter `i`: kappa2's also needs kappa1's band met, eta's also the
    /// share rule over the 20 economies.
    pub fn passes(&self, i: usize) -> bool {
        self.inside(i)
            && match i {
                1 => self.inside(0),
                4 => self.okun_inside >= OKUN_INSIDE,
                _ => true,
            }
    }

    pub fn all_pass(&self) -> bool {
        (0..5).all(|i| self.passes(i))
    }
}

/// The band of statistic `i` on its search scale (section 3).
pub fn band_of(i: usize) -> (f64, f64) {
    match i {
        0 => band::KAPPA1_FREQUENCY,
        1 => (0.0, band::KAPPA2_MAX_HALF_LIFE),
        2 => band::KAPPA_W_SLOPE_MAGNITUDE,
        3 => band::DELTA_W_CUT_SHARE,
        _ => band::ETA_OKUN_US,
    }
}

/// What the search runs: the five statistics at `speeds` over `k` members.
pub trait Evaluate {
    fn moments(&mut self, speeds: &Speeds, k: usize) -> Result<Moments, String>;
}

/// The result of a search: where it stopped, the statistics there, the edge rule's
/// recomputation when it ran, and which parameters pass.
#[derive(Clone, Debug)]
pub struct Search {
    pub speeds: Speeds,
    pub moments: Moments,
    pub lab: Option<Moments>,
    pub passed: [bool; 5],
    pub evaluations: usize,
}

impl Search {
    pub fn misses(&self) -> Vec<&'static str> {
        (0..5)
            .filter(|&i| !self.passed[i])
            .map(|i| TARGETS[i])
            .collect()
    }
}

/// Coordinate bisection from `start` (ADR 0436).
pub fn search(eval: &mut impl Evaluate, start: Speeds) -> Result<Search, String> {
    let mut n = 0;
    let mut run = |x: &Speeds, k: usize| {
        n += 1;
        eval.moments(x, k)
    };
    let mut x = start;
    let mut m = run(&x, K)?;
    for round in 0..MAX_ROUNDS {
        if m.all_pass() {
            break;
        }
        for i in 0..5 {
            if m.passes(i) {
                continue;
            }
            if i == 1 && round == 0 && x[1] != 0.0 {
                let mut y = x;
                y[1] = 0.0;
                let my = run(&y, K)?;
                if my.passes(1) {
                    (x, m) = (y, my);
                    continue;
                }
            }
            (x, m) = coordinate(&mut run, x, m, i)?;
        }
    }
    let near: Vec<bool> = (0..5)
        .map(|i| {
            m.estimate(i)
                .is_some_and(|e| e.value.is_finite() && e.near_edge(band_of(i)))
        })
        .collect();
    let lab = if near.contains(&true) {
        Some(run(&x, K_LAB)?)
    } else {
        None
    };
    let mut passed = [false; 5];
    for i in 0..5 {
        passed[i] = match &lab {
            Some(l) if near[i] => l.passes(i),
            _ => m.passes(i),
        };
    }
    Ok(Search {
        speeds: x,
        moments: m,
        lab,
        passed,
        evaluations: n,
    })
}

/// Bisects parameter `i` on its statistic against its band's midpoint inside its prior; leaves
/// it at the nearer end when the ends do not straddle the band.
fn coordinate(
    run: &mut impl FnMut(&Speeds, usize) -> Result<Moments, String>,
    x: Speeds,
    m: Moments,
    i: usize,
) -> Result<(Speeds, Moments), String> {
    let (lo, hi, log) = PRIORS[i];
    let (blo, bhi) = band_of(i);
    let target = 0.5 * (blo + bhi);
    let score = |m: &Moments| m.estimate(i).map(|e| e.value - target);
    let mut at = |v: f64| -> Result<(Speeds, Moments), String> {
        let mut y = x;
        y[i] = v;
        Ok((y, run(&y, K)?))
    };
    let (ya, ma) = at(lo)?;
    if ma.inside(i) {
        return Ok((ya, ma));
    }
    let (yb, mb) = at(hi)?;
    if mb.inside(i) {
        return Ok((yb, mb));
    }
    let (Some(mut sa), Some(sb)) = (score(&ma), score(&mb)) else {
        return Ok((x, m));
    };
    let mut best = if sa.abs() <= sb.abs() {
        (ya, ma, sa.abs())
    } else {
        (yb, mb, sb.abs())
    };
    if sa.signum() == sb.signum() {
        return Ok((best.0, best.1));
    }
    let (mut a, mut b) = (lo, hi);
    for _ in 0..MAX_STEPS {
        let v = if log { (a * b).sqrt() } else { 0.5 * (a + b) };
        let (y, my) = at(v)?;
        if my.inside(i) {
            return Ok((y, my));
        }
        let Some(s) = score(&my) else {
            break;
        };
        if s.abs() < best.2 {
            best = (y, my, s.abs());
        }
        if s.signum() == sa.signum() {
            (a, sa) = (v, s);
        } else {
            b = v;
        }
    }
    Ok((best.0, best.1))
}

/// Lengths of an E2 ensemble: the months of the run read for the series (January 2000 to
/// December 2010) and the window of the shock branches.
#[derive(Clone, Copy, Debug)]
pub struct Design {
    pub months: u32,
    pub window: Window,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            months: 132,
            window: Window::default(),
        }
    }
}

/// The E2 ensemble over a pack's inputs: member k is seed k, drawing every register prior but
/// the five calibrated speeds, which are set at tick 0 (ADR 0434).
pub struct Ensemble {
    pub inputs: Arc<EconInputs>,
    pub base: (EconParams, TradeParams),
    /// The US country index.
    pub us: usize,
    /// The 20 Okun economies (ADR 0435); `None` where the pack lacks one.
    pub advanced: Vec<Option<usize>>,
    pub design: Design,
}

/// One member's raw outputs, kept for pooling.
struct Member {
    months: Vec<Month>,
    flexible: Vec<Month>,
    lives: Vec<f64>,
    gaps: Vec<Vec<f64>>,
}

impl Ensemble {
    fn edits(seed: u64, speeds: &Speeds) -> Vec<Edit> {
        let priors: Vec<_> = register_priors()
            .into_iter()
            .filter(|p| !TARGETS.contains(&p.target.as_str()))
            .collect();
        let mut edits = member_edits(Seed(seed), &priors);
        edits.extend(TARGETS.iter().zip(speeds).map(|(t, &v)| Edit {
            tick: 0,
            source: EditSource::User,
            god: false,
            kind: EditKind::Param,
            target: (*t).to_string(),
            value: v,
            op: EditOp::Set,
            query: None,
        }));
        edits
    }

    fn months(&self, p: &EconParams, t: &TradeParams) -> Result<Vec<Month>, String> {
        let mut sim = EconWorld::sim(Arc::clone(&self.inputs), p.clone(), t.clone());
        (0..self.design.months)
            .map(|_| {
                sim.step().map_err(|v| v.to_string())?;
                Ok(Month::read(sim.world()))
            })
            .collect()
    }

    fn member(&self, seed: u64, speeds: &Speeds) -> Result<Member, String> {
        let (p, t) =
            member_params(&self.base, &Self::edits(seed, speeds)).map_err(|e| e.to_string())?;
        let flexible_p = EconParams {
            delta_w: 0.0,
            ..p.clone()
        };
        let build =
            || -> Sim<EconWorld> { EconWorld::sim(Arc::clone(&self.inputs), p.clone(), t.clone()) };
        Ok(Member {
            months: self.months(&p, &t)?,
            flexible: self.months(&flexible_p, &t)?,
            lives: price_half_life(build, self.us, self.design.window)?.lives,
            gaps: inventory_half_life(build, self.us, self.design.window)?.gaps,
        })
    }
}

impl Evaluate for Ensemble {
    fn moments(&mut self, speeds: &Speeds, k: usize) -> Result<Moments, String> {
        let members: Vec<Member> = (0..k as u64)
            .map(|seed| self.member(seed, speeds))
            .collect::<Result<_, _>>()?;
        let inp = &self.inputs;
        let us_provinces: Vec<usize> = (0..inp.n_provinces())
            .filter(|&i| inp.country_of(i) == self.us)
            .collect();
        let okun_of = |c: usize| {
            let pts: Vec<_> = members
                .iter()
                .map(|m| Annual::of(&m.months, c).okun())
                .collect();
            pooled_slope(&pts)
        };
        let okun_inside = self
            .advanced
            .iter()
            .filter(|c| {
                c.and_then(okun_of)
                    .is_some_and(|e| band::inside(band::ETA_OKUN_ADVANCED, e.value))
            })
            .count();
        let lives: Vec<Vec<f64>> = members.iter().map(|m| m.lives.clone()).collect();
        let gaps: Vec<Vec<Vec<f64>>> = members.iter().map(|m| m.gaps.clone()).collect();
        let phillips: Vec<_> = members
            .iter()
            .map(|m| Annual::of(&m.months, self.us).phillips())
            .collect();
        let cuts: Vec<_> = members
            .iter()
            .map(|m| {
                (
                    wage_changes(&m.flexible, &us_provinces),
                    wage_changes(&m.months, &us_provinces),
                )
            })
            .collect();
        Ok(Moments {
            kappa1: pooled_median(&lives).map(calvo),
            kappa2: pooled_gap_half_life(&gaps),
            kappa_w: pooled_slope(&phillips),
            delta_w: pooled_cut_share(&cuts),
            eta: okun_of(self.us),
            okun_inside,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each statistic a monotone function of its own parameter, with kappa_w's slope negative.
    struct Toy {
        calls: Vec<usize>,
        okun_inside: usize,
    }

    impl Evaluate for Toy {
        fn moments(&mut self, x: &Speeds, k: usize) -> Result<Moments, String> {
            self.calls.push(k);
            let est = |value| Some(Estimate { value, se: 1e-9 });
            let h = 0.7 / x[0];
            Ok(Moments {
                kappa1: est(crate::speeds::calvo_frequency(h)),
                kappa2: (x[1] > 0.0).then(|| Estimate {
                    value: 3.0 / x[1],
                    se: 0.1,
                }),
                kappa_w: est(-2.0 * x[2]),
                delta_w: est(0.2 * (1.0 - x[3])),
                eta: est(-0.8 * x[4]),
                okun_inside: self.okun_inside,
            })
        }
    }

    #[test]
    fn coordinate_bisection_reaches_every_band() {
        let mut toy = Toy {
            calls: Vec::new(),
            okun_inside: 20,
        };
        let s = search(&mut toy, [0.3, 0.0, 0.3, 0.1, 0.9]).unwrap();
        assert!(s.passed.iter().all(|&p| p), "{s:?}");
        assert!(s.moments.all_pass());
        // kappa2 = 0 never decays here, so it was raised to a half-life of at most 24 months
        assert!(s.speeds[1] >= 3.0 / 24.0);
        // delta_w lands on a band edge, so the edge rule recomputes once
        assert_eq!(toy.calls.iter().filter(|&&k| k == K_LAB).count(), 1);
        assert!(s.evaluations <= 1 + MAX_ROUNDS * 5 * (MAX_STEPS + 3));
    }

    #[test]
    fn a_band_out_of_reach_is_a_miss_at_the_nearer_end() {
        struct Flat;
        impl Evaluate for Flat {
            fn moments(&mut self, x: &Speeds, _: usize) -> Result<Moments, String> {
                let est = |value| Some(Estimate { value, se: 0.0 });
                Ok(Moments {
                    kappa1: est(0.1),
                    kappa2: est(10.0),
                    kappa_w: est(-0.3),
                    delta_w: est(0.5 - 0.1 * x[3]),
                    eta: est(-0.4),
                    okun_inside: 20,
                })
            }
        }
        let s = search(&mut Flat, [0.1, 0.1, 0.1, 0.5, 0.3]).unwrap();
        assert_eq!(s.misses(), vec!["econ.delta_w"]);
        assert_eq!(s.speeds[3], 1.0);
    }

    #[test]
    fn eta_fails_when_the_share_rule_fails() {
        let mut toy = Toy {
            calls: Vec::new(),
            okun_inside: 13,
        };
        let s = search(&mut toy, [0.3, 0.2, 0.3, 0.1, 0.5]).unwrap();
        assert_eq!(s.misses(), vec!["econ.eta"]);
    }

    #[test]
    fn the_edge_rule_recomputes_once_at_k_256() {
        struct Edge;
        impl Evaluate for Edge {
            fn moments(&mut self, _: &Speeds, k: usize) -> Result<Moments, String> {
                let est = |value, se| Some(Estimate { value, se });
                Ok(Moments {
                    kappa1: est(if k == K { 0.119 } else { 0.125 }, 0.002),
                    kappa2: est(10.0, 1.0),
                    kappa_w: est(-0.3, 0.01),
                    delta_w: est(0.07, 0.005),
                    eta: est(-0.4, 0.02),
                    okun_inside: 20,
                })
            }
        }
        let s = search(&mut Edge, [0.1; 5]).unwrap();
        assert!(s.moments.all_pass());
        let lab = s.lab.as_ref().unwrap();
        assert_eq!(lab.kappa1.unwrap().value, 0.125);
        assert_eq!(s.misses(), vec!["trade.kappa1"]);
    }

    #[test]
    fn member_edits_hold_the_calibrated_speeds_and_draw_the_rest() {
        let e = Ensemble::edits(3, &[0.1, 0.0, 0.2, 0.4, 0.5]);
        let targets: Vec<&str> = e.iter().map(|e| e.target.as_str()).collect();
        assert_eq!(
            targets,
            [
                "trade.gain_share",
                "trade.kappa1",
                "trade.kappa2",
                "econ.kappa_w",
                "econ.delta_w",
                "econ.eta"
            ]
        );
        assert_eq!(e[3].value, 0.2);
    }
}
