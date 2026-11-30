//! Paired-branch shocks for the price and inventory speeds (P9 Branch E2, spec 15.2, ADRs 0424
//! and 0425): a run is forked at January 2005, one branch takes the shock as an edit, the
//! baseline goes on unshocked under the same seed, and the gaps between them give the
//! half-lives that [`crate::speeds`] turns into the kappa1 and kappa2 statistics.

use ceteris_core::sim::Sim;
use ceteris_core::snapshot::canonical;
use ceteris_econ::EconWorld;
use ceteris_econ::edit::apply_edit;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

use crate::speeds::half_life;

/// January 2005, the fork of both shocks.
pub const FORK_TICK: u32 = 60;
/// Months recorded after the fork, to December 2010.
pub const MONTHS: u32 = 72;
/// The kappa1 shock: the household weight of one good times this (a 1% demand shift).
pub const DEMAND_SHIFT: f64 = 1.01;
/// The kappa2 shock: every shocked merchant stock times this.
pub const INVENTORY_SHOCK: f64 = 1.1;
/// Months at the end of the window whose mean is the price's new level, d_inf.
pub const SETTLED_MONTHS: usize = 12;
/// A market whose |d_inf| is below this did not respond to the shift and is left out.
pub const NO_RESPONSE: f64 = 1e-6;

/// Where and how long the branches run: the defaults are the registered design.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub fork: u32,
    pub months: u32,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            fork: FORK_TICK,
            months: MONTHS,
        }
    }
}

/// The half-life statistic of one shock and how many markets it rests on.
#[derive(Clone, Debug, PartialEq)]
pub struct HalfLife {
    /// Months; `None` where no market gave one.
    pub median: Option<f64>,
    /// Markets the statistic rests on: half-lives (kappa1) or shocked stocks (kappa2).
    pub markets: usize,
    /// kappa1: markets left out because |d_inf| < [`NO_RESPONSE`].
    pub no_response: usize,
    /// Markets whose gap did not decay monotonically ([`half_life`] gave `None`).
    pub non_decaying: usize,
    /// kappa1: the half-life of every market the median is over, for pooling over members.
    pub lives: Vec<f64>,
    /// kappa2: the gap of every shocked market by month, for pooling over members.
    pub gaps: Vec<Vec<f64>>,
}

/// A run forked at the window's start: the baseline sim and its snapshot, from which every
/// shocked branch is loaded, so the branches share the seed and every draw of untouched
/// entities (common random numbers, spec 14.4).
/// `hook` changes the world before every tick, in the baseline and every branch alike.
struct Fork<B, H> {
    build: B,
    hook: H,
    snapshot: Vec<u8>,
    window: Window,
}

impl<B: Fn() -> Sim<EconWorld>, H: Fn(&mut EconWorld, u32)> Fork<B, H> {
    fn new(build: B, hook: H, window: Window) -> Result<Self, String> {
        let mut base = build();
        while base.tick() < window.fork {
            step(&mut base, &hook)?;
        }
        let snapshot = canonical(window.fork, base.world());
        Ok(Self {
            build,
            hook,
            snapshot,
            window,
        })
    }

    /// A branch at the fork with `edits` applied, run to the window's end; `record` is called
    /// after every month.
    fn run(&self, edits: &[Edit], mut record: impl FnMut(&EconWorld)) -> Result<(), String> {
        let mut sim = (self.build)();
        sim.load(&self.snapshot).map_err(|e| e.to_string())?;
        for e in edits {
            apply_edit(sim.world_mut(), e).map_err(|e| e.to_string())?;
        }
        for _ in 0..self.window.months {
            step(&mut sim, &self.hook)?;
            record(sim.world());
        }
        Ok(())
    }
}

fn step(sim: &mut Sim<EconWorld>, hook: &impl Fn(&mut EconWorld, u32)) -> Result<(), String> {
    let t = sim.tick();
    hook(sim.world_mut(), t);
    sim.step().map_err(|v| v.to_string())
}

fn no_hook(_: &mut EconWorld, _: u32) {}

fn edit(tick: u32, kind: EditKind, op: EditOp, target: String, value: f64) -> Edit {
    Edit {
        tick,
        source: EditSource::User,
        god: kind == EditKind::State,
        kind,
        target,
        value,
        op,
        query: None,
    }
}

/// The active market cells of `country`'s provinces for `good`.
fn cells(w: &EconWorld, country: usize, good: usize) -> Vec<usize> {
    let inp = w.inputs();
    let ng = inp.n_goods();
    (0..inp.n_provinces())
        .filter(|&p| inp.country_of(p) == country)
        .map(|p| p * ng + good)
        .filter(|&c| w.markets.active[c])
        .collect()
}

/// Goods whose household weight in `country` a demand-shift edit can move: positive, and
/// sharing its category with another good with a positive weight (ADR 0422).
fn shiftable(w: &EconWorld, country: usize) -> Vec<usize> {
    let pw = &w.layout().pigl[country];
    (0..pw.within.len())
        .filter(|&g| {
            pw.within[g] > 0.0
                && (0..pw.within.len())
                    .any(|k| k != g && pw.category[k] == pw.category[g] && pw.within[k] > 0.0)
        })
        .collect()
}

/// The half-life of the per-month median of `gaps` (month rows, one column per market): the
/// kappa2 statistic of ADR 0425, also over the markets of several members pooled (ADR 0434).
pub fn median_gap_half_life(gaps: &[Vec<f64>]) -> Option<f64> {
    let series: Vec<f64> = gaps
        .iter()
        .map(|row| median(row.clone()).unwrap_or(0.0))
        .collect();
    half_life(&series)
}

pub(crate) fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    })
}

/// kappa1's statistic (ADR 0424): one branch per shiftable good of `country`, its household
/// weight times [`DEMAND_SHIFT`] at the fork. For each active market of the shocked good in
/// the country, d_t is the shocked less the baseline log price, d_inf its mean over the last
/// [`SETTLED_MONTHS`], and the half-life that of d_t - d_inf; the median is over all of them.
pub fn price_half_life(
    build: impl Fn() -> Sim<EconWorld>,
    country: usize,
    window: Window,
) -> Result<HalfLife, String> {
    price_half_life_with(build, no_hook, country, window)
}

/// [`price_half_life`] with `hook` applied to the world before every tick of the baseline and
/// of every branch (SPIKE #779: business-cycle shocks, RFC 0391).
pub fn price_half_life_with(
    build: impl Fn() -> Sim<EconWorld>,
    hook: impl Fn(&mut EconWorld, u32),
    country: usize,
    window: Window,
) -> Result<HalfLife, String> {
    let fork = Fork::new(build, hook, window)?;
    let mut probe = (fork.build)();
    probe.load(&fork.snapshot).map_err(|e| e.to_string())?;
    let goods = shiftable(probe.world(), country);
    let watched: Vec<usize> = goods
        .iter()
        .flat_map(|&g| cells(probe.world(), country, g))
        .collect();
    let log_prices = |w: &EconWorld, out: &mut Vec<Vec<f64>>| {
        out.push(watched.iter().map(|&c| w.markets.price[c].ln()).collect());
    };
    let mut base = Vec::new();
    fork.run(&[], |w| log_prices(w, &mut base))?;
    let (mut lives, mut no_response, mut non_decaying) = (Vec::new(), 0, 0);
    let mut offset = 0;
    for g in goods {
        let n = cells(probe.world(), country, g).len();
        let shift = edit(
            window.fork,
            EditKind::Param,
            EditOp::Mul,
            format!("econ.alpha.{country}.{g}"),
            DEMAND_SHIFT,
        );
        let mut shocked = Vec::new();
        fork.run(&[shift], |w| log_prices(w, &mut shocked))?;
        for j in offset..offset + n {
            let d: Vec<f64> = shocked
                .iter()
                .zip(&base)
                .map(|(s, b)| s[j] - b[j])
                .collect();
            let tail = &d[d.len().saturating_sub(SETTLED_MONTHS)..];
            let d_inf = tail.iter().sum::<f64>() / tail.len() as f64;
            if d_inf.abs() < NO_RESPONSE {
                no_response += 1;
                continue;
            }
            let gap: Vec<f64> = d.iter().map(|x| x - d_inf).collect();
            match half_life(&gap) {
                Some(h) => lives.push(h),
                None => non_decaying += 1,
            }
        }
        offset += n;
    }
    Ok(HalfLife {
        markets: lives.len(),
        median: median(lives.clone()),
        no_response,
        non_decaying,
        lives,
        gaps: Vec::new(),
    })
}

/// The inventory gap (S - S*) / S* of a cell, S* = coverage times last demand (`reprice`).
fn inventory_gap(w: &EconWorld, cell: usize) -> f64 {
    let g = cell % w.inputs().n_goods();
    let target = w.trade().coverage[g] * w.markets.demand[cell];
    (w.markets.inventory[cell] - target) / target
}

/// kappa2's statistic (ADR 0425): one branch setting the merchant stock of every active
/// traded market of `country` whose good keeps a stock target (coverage above 0, not stored)
/// to [`INVENTORY_SHOCK`] times its value at the fork. The gap of each market is its inventory
/// gap in the branch less the baseline's; the half-life is that of the per-month median gap.
pub fn inventory_half_life(
    build: impl Fn() -> Sim<EconWorld>,
    country: usize,
    window: Window,
) -> Result<HalfLife, String> {
    let fork = Fork::new(build, no_hook, window)?;
    let mut probe = (fork.build)();
    probe.load(&fork.snapshot).map_err(|e| e.to_string())?;
    let w = probe.world();
    let (ng, trade) = (w.inputs().n_goods(), w.trade());
    let watched: Vec<usize> = (0..ng)
        .filter(|&g| w.inputs().goods.is_traded(g) && trade.coverage[g] > 0.0 && !trade.stores(g))
        .flat_map(|g| cells(w, country, g))
        .filter(|&c| w.markets.inventory[c] > 0.0 && w.markets.demand[c] > 0.0)
        .collect();
    let shocks: Vec<Edit> = watched
        .iter()
        .map(|&c| {
            edit(
                window.fork,
                EditKind::State,
                EditOp::Set,
                format!("inventory.{}.{}", c / ng, c % ng),
                INVENTORY_SHOCK * w.markets.inventory[c],
            )
        })
        .collect();
    let gaps = |w: &EconWorld, out: &mut Vec<Vec<f64>>| {
        out.push(watched.iter().map(|&c| inventory_gap(w, c)).collect());
    };
    let (mut base, mut shocked) = (Vec::new(), Vec::new());
    fork.run(&[], |w| gaps(w, &mut base))?;
    fork.run(&shocks, |w| gaps(w, &mut shocked))?;
    let gaps: Vec<Vec<f64>> = shocked
        .iter()
        .zip(&base)
        .map(|(s, b)| s.iter().zip(b).map(|(s, b)| s - b).collect())
        .collect();
    let median = median_gap_half_life(&gaps);
    Ok(HalfLife {
        markets: watched.len(),
        non_decaying: usize::from(median.is_none() && !watched.is_empty()),
        median,
        no_response: 0,
        lives: Vec::new(),
        gaps,
    })
}
