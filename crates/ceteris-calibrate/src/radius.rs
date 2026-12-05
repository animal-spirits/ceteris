//! Linear-stability radius of the one-tick map at the calibrated state (#776): the standing
//! diagnostic beside each gate result. The calibrated state is a fixed point of every price rule;
//! a seeded perturbation of ln p is stepped beside the unperturbed world, and the per-tick growth
//! of their ln p difference converges to the leading |eigenvalue| of the full tick map (every
//! state component moves, only ln p is measured). The run stops before the difference leaves the
//! linear range. The mode is then split by good, traded against local, and country, and by the
//! terms of the price rule: each term's share is the part of the next tick's difference that
//! switching that term off removes. Ablation radii (one term off from tick 0) and a tick-length
//! check (half the rule's gains over twice the ticks) complete it. The radius carries its
//! resolution, the standard error of the mean log growth over the windows of its second half, so
//! that a radius near 1 is read against it (RFC 0431).
//! Prior art: Blanchard and Kahn (1980) for local determinacy; Gualdi et al. (2015) for macro
//! ABM phase diagrams. Step 1 of `reports/e3-stability-design-2026-11-30.md` is its E3 case.

use ceteris_core::schedule::Schedule;
use ceteris_core::sim::State;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::world::EconWorld;
use ceteris_trade::{PriceAnchor, TradeParams};

/// Norm of the starting perturbation of ln p over the active markets.
pub const EPS: f64 = 1e-9;
/// The difference is linear while below this; the run stops on reaching it.
pub const LINEAR: f64 = 1e-4;
/// Below this the difference is round-off; the run stops on reaching it.
pub const FLOOR: f64 = 1e-14;
/// Ticks the radius is measured over at most: the second half's 300 ticks put the standard error
/// of its mean log growth under the tolerance P157 (2e-3) on the CI pack (RFC 0431).
pub const TICKS: u32 = 600;
/// Ticks of each ablation radius and of the tick-length check at most (ADR 0471).
pub const ABLATION_TICKS: u32 = 120;
/// Ticks of each window whose mean growth gives the radius's resolution.
pub const WINDOW: usize = 40;

/// One term of a price rule, switched off by zeroing its gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Term {
    /// Stock-flow rule: kappa1 (D - Q) / Q_eff.
    Flow,
    /// Both rules: the inventory term kappa2 (S' - S*) / S*_eff.
    Stock,
    /// Anchored rules: a_o (l_o - lbar_g) on traded cells.
    OriginTraded,
    /// Anchored rules: a_o (l_o - lbar_g) on local cells.
    OriginLocal,
    /// Anchored rules: kappa_b (lbar_g - lbar).
    GoodLevel,
    /// Anchored rules: kappa_m (ln I / I0 - ln M / M0).
    Nominal,
}

impl Term {
    pub fn name(self) -> &'static str {
        match self {
            Self::Flow => "flow kappa1",
            Self::Stock => "stock kappa2",
            Self::OriginTraded => "origin kappa_r traded",
            Self::OriginLocal => "origin kappa_r local",
            Self::GoodLevel => "good level kappa_b",
            Self::Nominal => "nominal kappa_m",
        }
    }

    /// The terms of the rule `trade` runs.
    pub fn of(trade: &TradeParams) -> &'static [Term] {
        if trade.anchor.is_some() {
            &[
                Self::OriginTraded,
                Self::OriginLocal,
                Self::GoodLevel,
                Self::Nominal,
                Self::Stock,
            ]
        } else {
            &[Self::Flow, Self::Stock]
        }
    }

    /// `trade` with this term's gain set to 0.
    pub fn off(self, trade: &TradeParams) -> TradeParams {
        scaled(trade, Some(self), 0.0)
    }
}

/// `trade` with the gain of `term` (every gain of the rule if None) multiplied by `k`.
fn scaled(trade: &TradeParams, term: Option<Term>, k: f64) -> TradeParams {
    let mut t = trade.clone();
    let on = |x: Term| term.is_none_or(|y| y == x);
    if on(Term::Flow) && t.anchor.is_none() {
        t.kappa1 *= k;
    }
    if on(Term::Stock) {
        t.kappa2 *= k;
    }
    if let Some(a) = &mut t.anchor {
        let PriceAnchor {
            kappa_r_traded,
            kappa_r_local,
            kappa_b,
            kappa_m,
            ..
        } = a;
        for (x, g) in [
            (Term::OriginTraded, kappa_r_traded),
            (Term::OriginLocal, kappa_r_local),
            (Term::GoodLevel, kappa_b),
            (Term::Nominal, kappa_m),
        ] {
            if on(x) {
                *g *= k;
            }
        }
    }
    t
}

/// A world and its tick, stepped as `Sim::step` steps it (no snapshots, no interventions).
#[derive(Clone)]
struct Run {
    world: EconWorld,
    tick: u32,
}

impl Run {
    fn step(&mut self, s: &Schedule<EconWorld>) -> Result<(), String> {
        self.world.begin_tick();
        s.run_tick(&mut self.world, SEED, self.tick);
        self.world
            .end_tick(self.tick)
            .map_err(|v| format!("tick {}: {v}", self.tick))?;
        self.tick += 1;
        Ok(())
    }

    fn set_trade(&mut self, trade: TradeParams) {
        self.world.set_trade_params(trade);
    }
}

/// ln p of `a` less ln p of `b` on the markets active in both, 0 elsewhere.
fn diff(a: &EconWorld, b: &EconWorld) -> Vec<f64> {
    let (ma, mb) = (&a.markets, &b.markets);
    (0..ma.price.len())
        .map(|i| {
            if ma.active[i] && mb.active[i] {
                libm::log(ma.price[i] / mb.price[i])
            } else {
                0.0
            }
        })
        .collect()
}

fn norm(v: &[f64]) -> f64 {
    libm::sqrt(v.iter().map(|x| x * x).sum())
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// A seeded perturbation of norm `eps` over the active markets of `w`.
fn perturbation(w: &EconWorld, eps: f64) -> Vec<f64> {
    let mut s: u64 = 0x2545_f491_4f6c_dd1d;
    let mut v: Vec<f64> = w
        .markets
        .active
        .iter()
        .map(|&on| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            if on {
                (s >> 11) as f64 / (1u64 << 53) as f64 - 0.5
            } else {
                0.0
            }
        })
        .collect();
    let n = norm(&v);
    v.iter_mut().for_each(|x| *x *= eps / n);
    v
}

fn perturb(w: &mut EconWorld, v: &[f64]) {
    for (p, x) in w.markets.price.iter_mut().zip(v) {
        *p *= libm::exp(*x);
    }
}

/// The measured growth of one run.
#[derive(Clone, Debug)]
pub struct Growth {
    /// ||d_t|| / ||d_{t-1}|| per measured tick.
    pub ratios: Vec<f64>,
    /// Geometric mean of the ratios over the second half of the window: the leading
    /// |eigenvalue| once the transient has passed.
    pub radius: f64,
    /// Standard error of the radius: the spread of the mean log growth of the WINDOW-tick windows
    /// of the second half over the square root of their count, as a factor; `None` with fewer
    /// than two windows.
    pub resolution: Option<f64>,
    /// d_t . d_{t-1} < 0 on most ticks of that half: a real negative mode (overshoot).
    pub alternates: bool,
    /// Why the run stopped.
    pub stop: &'static str,
}

/// Steps `base` and `base` perturbed by [`EPS`] side by side; returns their growth and the two
/// runs where it stopped.
fn grow(base: &EconWorld, ticks: u32) -> Result<(Growth, Run, Run), String> {
    let s = schedule();
    let mut reference = Run {
        world: base.clone(),
        tick: 0,
    };
    let mut perturbed = reference.clone();
    perturb(&mut perturbed.world, &perturbation(base, EPS));
    let mut prev = diff(&perturbed.world, &reference.world);
    let (mut ratios, mut dots) = (vec![], vec![]);
    let mut stop = "tick budget";
    for _ in 0..ticks {
        reference.step(&s)?;
        perturbed.step(&s)?;
        let d = diff(&perturbed.world, &reference.world);
        let n = norm(&d);
        ratios.push(n / norm(&prev));
        dots.push(dot(&d, &prev));
        prev = d;
        if n >= LINEAR {
            stop = "left the linear range";
            break;
        }
        if n <= FLOOR {
            stop = "reached round-off";
            break;
        }
    }
    let half = ratios.len() / 2;
    let window = &ratios[half..];
    let radius = libm::exp(window.iter().map(|r| libm::log(*r)).sum::<f64>() / window.len() as f64);
    let resolution = resolution(window);
    let alternates = 2 * dots[half..].iter().filter(|&&x| x < 0.0).count() > window.len();
    Ok((
        Growth {
            ratios,
            radius,
            resolution,
            alternates,
            stop,
        },
        reference,
        perturbed,
    ))
}

/// [`Growth::resolution`] of the ratios `window`.
fn resolution(window: &[f64]) -> Option<f64> {
    let means: Vec<f64> = window
        .as_chunks::<WINDOW>()
        .0
        .iter()
        .map(|c| c.iter().map(|r| libm::log(*r)).sum::<f64>() / WINDOW as f64)
        .collect();
    let k = means.len();
    if k < 2 {
        return None;
    }
    let mean = means.iter().sum::<f64>() / k as f64;
    let var = means.iter().map(|m| (m - mean) * (m - mean)).sum::<f64>() / (k - 1) as f64;
    Some(libm::exp(libm::sqrt(var / k as f64)))
}

/// Shares of the mode's squared norm.
#[derive(Clone, Debug)]
pub struct Composition {
    pub by_good: Vec<f64>,
    /// Traded goods' share; local goods hold the rest.
    pub traded: f64,
    pub by_country: Vec<f64>,
}

fn composition(w: &EconWorld, d: &[f64]) -> Composition {
    let inp = w.inputs();
    let (ng, nt) = (inp.goods.n(), inp.goods.traded);
    let mut by_good = vec![0.0; ng];
    let mut by_country = vec![0.0; inp.n_countries()];
    for (i, x) in d.iter().enumerate() {
        by_good[i % ng] += x * x;
        by_country[inp.country_of(i / ng)] += x * x;
    }
    let total: f64 = by_good.iter().sum();
    let share = |v: &mut Vec<f64>| v.iter_mut().for_each(|x| *x /= total);
    share(&mut by_good);
    share(&mut by_country);
    Composition {
        traded: by_good[..nt].iter().sum(),
        by_good,
        by_country,
    }
}

/// The diagnostic of one world.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub growth: Growth,
    pub mode: Composition,
    /// Per term, its share of the next tick's difference at the mode: ||c_k||^2 / sum ||c_j||^2,
    /// c_k the part of the difference that switching term k off removes.
    pub terms: Vec<(Term, f64)>,
    /// Per term, the radius with that term off from tick 0.
    pub ablations: Vec<(Term, Growth)>,
    /// Largest ||d_half(2t) - d(t)|| / ||d(t)|| over the ticks both measured: the rule at half
    /// its gains over twice the ticks against the rule as it is.
    pub tick_length: f64,
}

/// The radius, mode, term shares, ablations and tick-length check of `base`, a calibrated world
/// at its steady state.
pub fn diagnose(base: &EconWorld) -> Result<Diagnostic, String> {
    let s = schedule();
    let trade = base.trade().clone();
    let (growth, reference, perturbed) = grow(base, TICKS)?;
    let d = diff(&perturbed.world, &reference.world);
    let mode = composition(base, &d);

    let next = |term: Option<Term>| -> Result<Vec<f64>, String> {
        let (mut r, mut p) = (reference.clone(), perturbed.clone());
        if let Some(t) = term {
            r.set_trade(t.off(&trade));
            p.set_trade(t.off(&trade));
        }
        r.step(&s)?;
        p.step(&s)?;
        Ok(diff(&p.world, &r.world))
    };
    let full = next(None)?;
    let mut parts = vec![];
    for &t in Term::of(&trade) {
        let off = next(Some(t))?;
        let c: Vec<f64> = full.iter().zip(&off).map(|(a, b)| a - b).collect();
        parts.push((t, dot(&c, &c)));
    }
    let total: f64 = parts.iter().map(|(_, x)| x).sum();
    let terms = parts
        .into_iter()
        .map(|(t, x)| (t, if total > 0.0 { x / total } else { 0.0 }))
        .collect();

    let mut ablations = vec![];
    for &t in Term::of(&trade) {
        let mut w = base.clone();
        w.set_trade_params(t.off(&trade));
        ablations.push((t, grow(&w, ABLATION_TICKS)?.0));
    }

    let mut half = base.clone();
    half.set_trade_params(scaled(&trade, None, 0.5));
    let ticks = ABLATION_TICKS.min(growth.ratios.len() as u32);
    let tick_length = tick_length(base, &half, ticks)?;

    Ok(Diagnostic {
        growth,
        mode,
        terms,
        ablations,
        tick_length,
    })
}

/// Largest relative distance between the differences of `full` at tick t and of `half` at tick
/// 2t, for t up to `ticks`, from the same perturbation.
fn tick_length(full: &EconWorld, half: &EconWorld, ticks: u32) -> Result<f64, String> {
    let s = schedule();
    let path = |w: &EconWorld, n: u32, every: u32| -> Result<Vec<Vec<f64>>, String> {
        let mut r = Run {
            world: w.clone(),
            tick: 0,
        };
        let mut p = r.clone();
        perturb(&mut p.world, &perturbation(w, EPS));
        let mut out = vec![];
        for t in 1..=n {
            r.step(&s)?;
            p.step(&s)?;
            if t % every == 0 {
                out.push(diff(&p.world, &r.world));
            }
        }
        Ok(out)
    };
    let a = path(full, ticks, 1)?;
    let b = path(half, 2 * ticks, 2)?;
    Ok(a.iter()
        .zip(&b)
        .map(|(x, y)| {
            let e: Vec<f64> = x.iter().zip(y).map(|(p, q)| p - q).collect();
            norm(&e) / norm(x)
        })
        .fold(0.0, f64::max))
}

/// The diagnostic as the lines the flagship report reads: one `stability radius:` line, then the
/// mode, terms, ablations and tick-length check. `rule` names the switch set; `goods` and
/// `countries` label the composition.
pub fn report(rule: &str, d: &Diagnostic, goods: &[String], countries: &[String]) -> String {
    let g = &d.growth;
    let mut out = format!(
        "stability radius: {rule} {:.4} per tick ({}, {} ticks, {}, resolution {})\n",
        g.radius,
        if g.alternates {
            "alternating"
        } else {
            "same sign"
        },
        g.ratios.len(),
        g.stop,
        g.resolution
            .map_or_else(|| "n/a".into(), |r| format!("x/ {r:.4}"))
    );
    let windows: Vec<String> = g
        .ratios
        .chunks(WINDOW)
        .map(|c| {
            let m = c.iter().map(|r| libm::log(*r)).sum::<f64>() / c.len() as f64;
            format!("{:.4}", libm::exp(m))
        })
        .collect();
    out += &format!(
        "  growth per tick, {WINDOW}-tick windows: {}\n",
        windows.join(" ")
    );
    out += &format!(
        "  mode: traded {:.3}, local {:.3}\n",
        d.mode.traded,
        1.0 - d.mode.traded
    );
    let mut top = |label: &str, shares: &[f64], names: &[String]| {
        let mut v: Vec<(usize, f64)> = shares.iter().copied().enumerate().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        let parts: Vec<String> = v
            .iter()
            .take(8)
            .map(|&(i, s)| {
                let n = names.get(i).map_or_else(|| i.to_string(), Clone::clone);
                format!("{n} {s:.3}")
            })
            .collect();
        out += &format!("  mode by {label}: {}\n", parts.join(", "));
    };
    top("good", &d.mode.by_good, goods);
    top("country", &d.mode.by_country, countries);
    for (t, s) in &d.terms {
        out += &format!("  term {}: {s:.3} of the next step\n", t.name());
    }
    for (t, a) in &d.ablations {
        out += &format!(
            "  {} off: radius {:.4} ({})\n",
            t.name(),
            a.radius,
            if a.alternates {
                "alternating"
            } else {
                "same sign"
            }
        );
    }
    out += &format!(
        "  tick length: half gains over twice the ticks differ by {:.3} of the path at most\n",
        d.tick_length
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaled_touches_only_the_named_gain() {
        let a = TradeParams {
            anchor: Some(PriceAnchor::default()),
            ..TradeParams::default()
        };
        let off = Term::GoodLevel.off(&a);
        let (x, y) = (a.anchor.unwrap(), off.anchor.unwrap());
        assert_eq!(y.kappa_b, 0.0);
        assert_eq!(
            (y.kappa_m, y.kappa_r_traded, y.kappa_r_local),
            (x.kappa_m, x.kappa_r_traded, x.kappa_r_local)
        );
        assert_eq!((off.kappa1, off.kappa2), (a.kappa1, a.kappa2));
        let half = scaled(&a, None, 0.5);
        assert_eq!(half.anchor.unwrap().kappa_m, x.kappa_m / 2.0);
        assert_eq!(half.kappa2, a.kappa2 / 2.0);
        assert_eq!(
            half.kappa1, a.kappa1,
            "kappa1 is not a term of the anchored rule"
        );
        let off_rule = Term::Flow.off(&TradeParams::default());
        assert_eq!(off_rule.kappa1, 0.0);
        assert_eq!(
            Term::of(&TradeParams::default()),
            &[Term::Flow, Term::Stock]
        );
    }

    #[test]
    fn resolution_is_the_standard_error_of_the_window_means() {
        assert_eq!(resolution(&[1.01; WINDOW]), None, "one window");
        let (a, b) = (1.002, 0.998);
        let mut window = vec![a; WINDOW];
        window.extend(vec![b; WINDOW]);
        window.extend(vec![1.0; WINDOW - 1]);
        let (la, lb) = (libm::log(a), libm::log(b));
        let mean = 0.5 * (la + lb);
        let se = libm::sqrt(((la - mean).powi(2) + (lb - mean).powi(2)) / 2.0);
        let r = resolution(&window).unwrap();
        assert!(
            (libm::log(r) - se).abs() < 1e-15,
            "{r}: an incomplete window is dropped"
        );
        assert_eq!(resolution(&[1.003; 3 * WINDOW]), Some(1.0));
    }
}
