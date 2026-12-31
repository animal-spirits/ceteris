//! The same-tick chain of local goods (ADR 0020, Mapping to P2 as built; ADR 0093, Amendment;
//! `specs/econ/SPEC.md`, Production). Utilities, construction and services have no transit, so
//! their production, input use and rationing run as one pass inside E2: a shortage of a local
//! good cuts its users' output in the same tick. Traded inputs keep their stocks and transit lags.

use rayon::prelude::*;

use ceteris_core::ledger::{AccountId, Ledger};
use ceteris_core::real::{Dual, GoodsTangents, Real};
use ceteris_core::rows::Rows;

use crate::contract_shares;
use crate::inputs::EconInputs;
use crate::world::{EconWorld, Layout};

/// Splits `rest` units of output among users given as (need n, uncovered need u, room r),
/// writing each user's draw from output into `out`: output first, so with enough output every
/// need is met from it; short, each user gets what its stock cannot cover, u (max(n - b, 0)
/// computed without cancelling, [`Use::uncovered`]), and the rest of the output pro rata to
/// its room r, at most r, its stock covering the remainder. Under Leontief r is min(b, n), so
/// the two add up to n; under S24 a user draws at most b + F (coef cap - b)^+ (ADR 0579), so
/// its room can be less, and none where it has no stock: output beyond u and r stays with the
/// producer. Where even the uncovered needs exceed the output (never at the chain's fills),
/// they share it pro rata.
pub(crate) fn split<T: Real>(rest: T, users: &[(T, T, T)], out: &mut [T]) {
    let need: T = users.iter().map(|u| u.0).sum();
    if need.value() <= rest.value() {
        for (o, u) in out.iter_mut().zip(users) {
            *o = u.0;
        }
        return;
    }
    let uncovered: T = users.iter().map(|u| u.1).sum();
    if uncovered.value() >= rest.value() {
        // uncovered = 0 here means rest = 0: stocks cover every need and nothing is drawn
        let share = if uncovered.value() > 0.0 {
            rest / uncovered
        } else {
            T::cst(0.0)
        };
        for (o, u) in out.iter_mut().zip(users) {
            *o = u.1 * share;
        }
        return;
    }
    let usable: T = users.iter().map(|u| u.2).sum();
    if usable.value() == 0.0 {
        // under S24, users without stock and no room past what they cannot cover
        for (o, u) in out.iter_mut().zip(users) {
            *o = u.1;
        }
        return;
    }
    // at most 1: under Leontief it is, up to rounding; under S24 a user's room can be less than
    // min(b, n), and output beyond every room is left over
    let extra = ((rest - uncovered) / usable).min(T::cst(1.0));
    for (o, &(_, u, r)) in out.iter_mut().zip(users) {
        *o = u + extra * r;
    }
}

/// A province's enterprises as the chain sees them, by position in the province, over the
/// local goods in good order (index j is local good `traded + j`). Built by
/// [`Province::new`] or [`Province::from_parts`], which cache each user's floors; a province
/// whose `cap`, `coef` or `stock` is changed afterwards needs [`Province::rebuilt`]. Generic
/// over [`Real`] (ADR 0475) for the outputs and draws of a gradient run at fills whose tangents
/// [`fill_tangents`] gives; [`fills`] itself runs on `f64`.
#[derive(Clone, Debug)]
pub struct Province<T: Real = f64> {
    /// Output capped by capacity and traded input stocks.
    pub cap: Vec<T>,
    /// Coefficients of the local goods; 0 for an enterprise's own good, which its own
    /// output serves first.
    pub coef: Rows<f64>,
    pub stock: Rows<T>,
    pub producer: Vec<Option<usize>>,
    /// The producer's own coefficient of each local good.
    pub own: Vec<f64>,
    /// The units of each local good that the producer keeps for households before enterprises get any (RFC 0720); empty where it
    /// keeps none.
    kept: Vec<f64>,
    /// Each user's [`Province::floor`] of each local good, from `cap`, `coef` and `stock` when
    /// the province is built: good by good, a run of users each, 1 where it does not use the good.
    floors: Vec<T>,
    /// The users' binding weights of the local goods (ADR 0579); None under Leontief (S24 off),
    /// where every weight is 1.
    weights: Option<Weights<T>>,
}

/// The binding weights of a [`Province`]'s users under S24 (ADR 0579).
#[derive(Clone, Debug)]
struct Weights<T: Real> {
    /// Each user's phi of each local good.
    phi: Rows<f64>,
    /// Each user's [`Province::level_floor`] of each local good, from its floor and phi, in the
    /// order of the floors.
    levels: Vec<T>,
}

impl Province {
    /// The province's enterprises from the ledger, `cap` their capped outputs; their local
    /// inputs bind by the inputs' weights phi where `critical` (S24, ADR 0579), else fully.
    pub fn new(
        inp: &EconInputs,
        lay: &Layout,
        ledger: &Ledger,
        i: usize,
        cap: &[f64],
        critical: bool,
    ) -> Self {
        Province::with_holdings(inp, lay, |a, k| ledger.goods(a, k), i, cap, critical)
    }

    /// This province with its quantities as constants of `U`.
    pub fn lift<U: Real>(&self) -> Province<U> {
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect::<Vec<U>>();
        Province {
            cap: c(&self.cap),
            coef: self.coef.clone(),
            stock: Rows::from_flat(c(self.stock.as_flat()), self.stock.width()),
            producer: self.producer.clone(),
            own: self.own.clone(),
            kept: self.kept.clone(),
            floors: c(&self.floors),
            weights: self.weights.as_ref().map(|w| Weights {
                phi: w.phi.clone(),
                levels: c(&w.levels),
            }),
        }
    }

    /// The fill of good j at which user `u`'s deficit through j reaches `d`, its smallest
    /// deficit through its other goods (ADR 0093, amendment of 2026-10-30): d / (1 - s_j), s_j
    /// its stock floor ([`Province::floor`]), since it draws only what its stock and fill give
    /// (ADR 0579). None
    /// where j never binds it below 1 (its stock covers the whole need, or d is that of a level
    /// of 1) or never does (d <= 0: its stock covers it whatever j's fill).
    fn crossing(&self, u: usize, j: usize, d: f64) -> Option<f64> {
        let s = self.floor(u, j);
        (s < 1.0 && d > 0.0 && d < 1.0 - s).then(|| d / (1.0 - s))
    }

    /// Whether good j fits at fill x of it and outputs y, `other` its users'
    /// [`Province::others`]: the first of [`Province::balance`] is at most the second.
    fn fits(&self, j: usize, x: f64, y: &[f64], other: &[f64]) -> bool {
        let (uncovered, rest) = self.balance_with(j, x, y, other);
        uncovered <= rest
    }
}

impl<T: Real> Province<T> {
    /// The province's enterprises, `held(account, good)` their holdings and `cap` their capped
    /// outputs; their local inputs bind by the inputs' weights phi where `critical` (S24, ADR
    /// 0579), else fully.
    pub fn with_holdings(
        inp: &EconInputs,
        lay: &Layout,
        held: impl Fn(AccountId, usize) -> T,
        i: usize,
        cap: &[T],
        critical: bool,
    ) -> Self {
        let ents = lay.enterprises(i);
        let first = ents.start;
        let local = inp.goods.local_goods();
        let good = |e: usize| usize::from(inp.enterprises.good[e]);
        let producer: Vec<Option<usize>> = local
            .clone()
            .map(|k| ents.clone().find(|&e| good(e) == k).map(|e| e - first))
            .collect();
        let own = (0..local.len())
            .map(|j| producer[j].map_or(0.0, |p| lay.coef[p + first][local.start + j]))
            .collect();
        let n = ents.len() * local.len();
        let (mut coef, mut stock) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for e in ents.clone() {
            let account = lay.accounts.enterprise[e];
            coef.extend(
                local
                    .clone()
                    .map(|k| if k == good(e) { 0.0 } else { lay.coef[e][k] }),
            );
            stock.extend(local.clone().map(|k| held(account, k)));
        }
        let province = Province::from_parts(
            cap.to_vec(),
            Rows::from_flat(coef, local.len()),
            Rows::from_flat(stock, local.len()),
            producer,
            own,
        );
        if !critical {
            return province;
        }
        province.with_phi(Rows::from_rows(
            local.len(),
            ents.map(|e| local.clone().map(|k| inp.phi(e, k)).collect::<Vec<_>>()),
        ))
    }

    /// A province from its enterprises' capped outputs, local coefficients and stocks, the
    /// producer of each local good and its own coefficient.
    pub fn from_parts(
        cap: Vec<T>,
        coef: Rows<f64>,
        stock: Rows<T>,
        producer: Vec<Option<usize>>,
        own: Vec<f64>,
    ) -> Self {
        let mut province = Province {
            floors: vec![T::cst(1.0); cap.len() * own.len()],
            cap,
            coef,
            stock,
            producer,
            own,
            kept: Vec::new(),
            weights: None,
        };
        province.refloor();
        province
    }

    /// This province with `kept` units of each local good kept for households.
    pub fn keeping(mut self, kept: Vec<f64>) -> Self {
        assert!(kept.is_empty() || kept.len() == self.own.len());
        self.kept = kept;
        self
    }

    /// The part of its output that the producer `p` of good j leaves to the enterprises of the province: what it does not use
    /// itself, less the part that covers what is kept for households at its capped output.
    pub fn passed_on(&self, j: usize, p: usize) -> f64 {
        let left = 1.0 - self.own[j];
        match self.kept.get(j) {
            Some(&kept) if kept > 0.0 => {
                let made = left * self.cap[p].value();
                left * (1.0 - kept / made).max(0.0)
            }
            _ => left,
        }
    }

    /// This province with its users' local inputs binding by `phi` (one row per user, one
    /// column per local good; ADR 0579): each level floor becomes `1 - phi (1 - s)`.
    pub fn with_phi(mut self, phi: Rows<f64>) -> Self {
        assert_eq!(
            (phi.as_flat().len(), phi.width()),
            (self.floors.len(), self.own.len()),
            "one binding weight per user and local good"
        );
        self.weights = Some(Weights {
            phi,
            levels: self.floors.clone(),
        });
        self.relevel();
        self
    }

    /// Recomputes the floors from the capped outputs, coefficients and stocks, then the level
    /// floors.
    fn refloor(&mut self) {
        let n = self.cap.len();
        for u in 0..n {
            let (coef, stock) = (&self.coef[u], &self.stock[u]);
            for (j, (&a, &b)) in coef.iter().zip(stock).enumerate() {
                self.floors[j * n + u] = if a > 0.0 {
                    floor_of(self.cap[u], a, b)
                } else {
                    T::cst(1.0)
                };
            }
        }
        self.relevel();
    }

    /// Recomputes the level floors from the floors and phi.
    fn relevel(&mut self) {
        let n = self.cap.len();
        let Some(w) = &mut self.weights else {
            return;
        };
        for (i, (level, &s)) in w.levels.iter_mut().zip(&self.floors).enumerate() {
            *level = level_floor_of(s, w.phi[i % n][i / n]);
        }
    }

    /// Local goods of the province.
    pub fn n_local(&self) -> usize {
        self.own.len()
    }

    /// The province with its floors recomputed, after `cap`, `coef` or `stock` changed. A
    /// province under Leontief (every phi 1) stays so whatever its users; one with weights keeps
    /// them, and its users must stay those they were given for.
    pub fn rebuilt(self) -> Self {
        let p = Province::from_parts(self.cap, self.coef, self.stock, self.producer, self.own)
            .keeping(self.kept);
        match self.weights {
            None => p,
            Some(w) => p.with_phi(w.phi),
        }
    }

    /// The province with its capped outputs set to `cap` and its floors recomputed from them,
    /// its coefficients, stocks and producers kept: the same province [`Province::from_parts`]
    /// builds from these parts, without rebuilding them.
    pub fn set_cap(&mut self, cap: &[T]) {
        self.cap.copy_from_slice(cap);
        self.refloor();
    }

    /// The share s of user `u`'s need of good j at capacity that its stock covers ([`floor_of`]).
    fn floor(&self, u: usize, j: usize) -> T {
        self.floors[j * self.cap.len() + u]
    }

    /// The floor of user `u`'s level of good j, s' = 1 - phi (1 - s) with s its
    /// [`Province::floor`] (ADR 0579): s itself under Leontief (phi = 1), 1 where j does not bind
    /// it (phi = 0).
    fn level_floor(&self, u: usize, j: usize) -> T {
        self.level_floors(j)[u]
    }

    /// Every user's [`Province::level_floor`] of good j.
    fn level_floors(&self, j: usize) -> &[T] {
        let n = self.cap.len();
        let all = self.weights.as_ref().map_or(&self.floors, |w| &w.levels);
        &all[j * n..(j + 1) * n]
    }

    /// User `u`'s binding weight phi of good j.
    pub(crate) fn phi(&self, u: usize, j: usize) -> f64 {
        self.weights.as_ref().map_or(1.0, |w| w.phi[u][j])
    }

    /// User `u`'s level of good j at fill x ([`level_at`]).
    fn level(&self, u: usize, j: usize, x: T) -> T {
        level_at(self.level_floor(u, j), x)
    }

    /// User `u`'s deficit of good j through j itself at fill x: what its fill gives beyond its
    /// stock, (1 - s_j) x, at its stock floor whatever phi, as it draws only what its stock and
    /// fill give (ADR 0579).
    fn deficit(&self, u: usize, j: usize, x: T) -> T {
        own_deficit(self.floor(u, j), x)
    }

    /// User `u`'s deficit of good j through its other input k at fill x ([`Province::others`]).
    fn deficit_through(&self, u: usize, j: usize, k: usize, x: T) -> T {
        let (sj, one) = (self.floor(u, j), T::cst(1.0));
        let sk = self.level_floor(u, k);
        if x.value() >= 1.0 || sk.value() >= 1.0 {
            one - sj
        } else {
            ((sk - sj) + (one - sk) * x).min(one - sj)
        }
    }

    /// Each user's smallest deficit of good j through its local inputs other than j at fills `f`
    /// into `out`: 1 - s_j where every other level is 1 or it uses no other. Its deficit through
    /// input k at fill x is its level of k less its floor of j, G_k(x) - s_j, the share of its
    /// capped output beyond what its stock of j covers where k binds it, written so that it does
    /// not cancel: (s'_k - s_j) + (1 - s'_k) x with s'_k its level floor (ADR 0579), at most
    /// 1 - s_j, which it is at a level of 1: a good at fill 1, or one the user does not use
    /// (its floor is 1), changes nothing.
    fn others(&self, j: usize, f: &[T], out: &mut Vec<T>) {
        let one = T::cst(1.0);
        let n = self.cap.len();
        let floors = &self.floors[j * n..(j + 1) * n];
        out.clear();
        out.extend(floors.iter().map(|&s| one - s));
        for (k, &x) in f.iter().enumerate() {
            if k == j || x.value() >= 1.0 {
                continue;
            }
            for ((d, &sj), &sk) in out.iter_mut().zip(floors).zip(self.level_floors(k)) {
                let through = (sk - sj) + (one - sk) * x;
                *d = if sk.value() >= 1.0 {
                    *d
                } else {
                    d.min(through)
                };
            }
        }
    }

    /// Outputs at fills `f`: Y_e = cap_e min_k G_ek(F_k) over the local goods e uses. A good at
    /// fill 1, or one e does not use (its floor is 1), is at level 1 and cuts nothing.
    pub fn outputs(&self, f: &[T], y: &mut Vec<T>) {
        y.clear();
        y.resize(self.cap.len(), T::cst(1.0));
        for (k, &x) in f.iter().enumerate() {
            if x.value() >= 1.0 {
                continue;
            }
            for (least, &s) in y.iter_mut().zip(self.level_floors(k)) {
                *least = least.min(level_at(s, x));
            }
        }
        for (y, &cap) in y.iter_mut().zip(&self.cap) {
            *y = cap * *y;
        }
    }

    /// Each enterprise's use of good j, in enterprise order.
    fn uses(&self, j: usize) -> impl Iterator<Item = Use<T>> + '_ {
        let n = self.cap.len();
        let step = self.n_local();
        self.cap
            .iter()
            .zip(self.coef.as_flat().iter().skip(j).step_by(step))
            .zip(self.stock.as_flat().iter().skip(j).step_by(step))
            .zip(&self.floors[j * n..(j + 1) * n])
            .enumerate()
            .map(move |(u, (((&cap, &coef), &stock), &floor))| Use {
                cap,
                coef: T::cst(coef),
                stock,
                floor,
                full: self.phi(u, j) == 1.0,
            })
    }

    /// Output left for the users of good j, its users as (need, uncovered need, room), at fills f
    /// and their outputs y ([`Use::need`]). The room is what the user may draw past its
    /// uncovered need: min(b, n) where j binds it fully, and under a weight below 1 its draw's
    /// bound min(n, b + F (coef cap - b)^+) (ADR 0579) less its uncovered need, at least 0.
    fn users(&self, j: usize, f: &[T], y: &[T], out: &mut Vec<(T, T, T)>) -> T {
        let mut other = Vec::new();
        self.others(j, f, &mut other);
        out.clear();
        for (user, (&yu, &other)) in self.uses(j).zip(y.iter().zip(&other)) {
            let Some((need, uncovered)) = user.need(yu, f[j], other) else {
                continue;
            };
            let b = user.stock;
            let room = if user.full {
                b.min(need)
            } else {
                let a = user.coef * user.cap;
                let bound = (b + f[j] * (a - b).max(T::cst(0.0))).min(need);
                (bound - uncovered).max(T::cst(0.0))
            };
            out.push((need, uncovered, room));
        }
        self.left(j, y)
    }

    /// Output left for the users of good j at outputs `y`.
    fn left(&self, j: usize, y: &[T]) -> T {
        self.producer[j].map_or(T::cst(0.0), |p| T::cst(self.passed_on(j, p)) * y[p])
    }

    /// What good j's users' stocks cannot cover, sum of [`Use::uncovered`], and the output
    /// its producer leaves, at fills f and their outputs y; `other` keeps
    /// [`Province::others`] of j.
    fn balance(&self, j: usize, f: &[T], y: &[T], other: &mut Vec<T>) -> (T, T) {
        self.others(j, f, other);
        self.balance_with(j, f[j], y, other)
    }

    /// [`Province::balance`] at fill `x` of good j, `other` its users' [`Province::others`],
    /// which j's own fill does not enter.
    fn balance_with(&self, j: usize, x: T, y: &[T], other: &[T]) -> (T, T) {
        let uncovered = self
            .uses(j)
            .zip(y.iter().zip(other))
            .filter_map(|(user, (&yu, &other))| user.need(yu, x, other))
            .map(|n| n.1)
            .sum();
        (uncovered, self.left(j, y))
    }

    /// [`Province::balance`] at fills `f` and their outputs: equal where good j binds.
    fn balance_at(&self, j: usize, f: &[T]) -> (T, T) {
        let (mut y, mut other) = (Vec::new(), Vec::new());
        self.outputs(f, &mut y);
        self.balance(j, f, &y, &mut other)
    }

    /// Whether every local good's producer makes more than its users need, by the part `room`, when none of them is cut.
    pub(crate) fn has_room(&self, room: f64) -> bool {
        let full = vec![T::cst(1.0); self.n_local()];
        let (mut y, mut other) = (Vec::new(), Vec::new());
        self.outputs(&full, &mut y);
        (0..self.n_local()).all(|j| {
            let (uncovered, rest) = self.balance(j, &full, &y, &mut other);
            uncovered.value() <= rest.value() * (1.0 - room)
        })
    }

    /// The first of [`Province::balance_at`] less its second.
    fn shortfall(&self, j: usize, f: &[T]) -> T {
        let (uncovered, rest) = self.balance_at(j, f);
        uncovered - rest
    }
}

/// [`Province::deficit`] of a good with stock floor `s` at fill x.
fn own_deficit<T: Real>(s: T, x: T) -> T {
    let one = T::cst(1.0);
    (one - s) * x.min(one)
}

/// An enterprise's use of one local good: its capped output, coefficient and stock, its
/// [`Province::floor`], and whether the good binds it fully (phi = 1).
struct Use<T> {
    cap: T,
    coef: T,
    stock: T,
    floor: T,
    full: bool,
}

impl<T: Real> Use<T> {
    /// What the user's stock cannot cover at fill `x` of the good, max(coef cap G - b, 0) with
    /// G the least of its levels and its stock-floor level of the good, s + (1 - s) x (its draw
    /// min(coef Y, b + x (coef cap - b)), ADR 0579; under Leontief its smallest level), as
    /// coef cap max(min_k deficit_k, 0), `other` its smallest deficit through its other goods
    /// ([`Province::others`]): coef cap G - b would cancel to
    /// the rounding of b where the user runs mostly on its stock (a small fill), and the jumps
    /// could not follow a collapse there.
    fn uncovered(&self, x: T, other: T) -> T {
        let a = self.coef * self.cap;
        if a.value() == 0.0 {
            return T::cst(0.0);
        }
        a * own_deficit(self.floor, x).min(other).max(T::cst(0.0))
    }

    /// The user's need of the good at output `y`, as (need, uncovered need): None with no need.
    /// A user without stock that the good binds fully has its whole need uncovered, as before
    /// the stock floor; any other's uncovered need is [`Use::uncovered`], at most its need.
    fn need(&self, y: T, x: T, other: T) -> Option<(T, T)> {
        let need = self.coef * y;
        (need.value() > 0.0).then(|| {
            let uncovered = if self.stock.value() == 0.0 && self.full {
                need
            } else {
                self.uncovered(x, other).min(need)
            };
            (need, uncovered)
        })
    }
}

/// The share s of a user's need of a good at capacity, coef cap, that its stock b covers, in
/// [0, 1] (1 where the stock covers all of it, or the need is 0). Rounded down from b / (coef cap)
/// to the largest s at which the need at output cap s, as [`Province::users`] evaluates it, is at
/// most the stock, so that at fill 0 the user's uncovered need is exactly 0: [`DESCENT`] steps of
/// one ulp, then a bisection on the bits of s (the need is monotone in s), since with a subnormal
/// cap the need moves only every 5e-324 / cap of s and the walk alone would not end (#990). Its
/// tangents are those of b / (coef cap), the rounding held.
fn floor_of<T: Real>(cap: T, coef: f64, b: T) -> T {
    let (c, bv) = (cap.value(), b.value());
    if bv >= coef * c {
        return T::cst(1.0);
    }
    let fits = |s: f64| !(s > 0.0 && coef * (c * s) > bv);
    let mut s = bv / (coef * c);
    for _ in 0..DESCENT {
        if fits(s) {
            break;
        }
        s = s.next_down();
    }
    if !fits(s) {
        // invariant: lo fits, hi does not
        let (mut lo, mut hi) = (0u64, s.to_bits());
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if fits(f64::from_bits(mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        s = f64::from_bits(lo);
    }
    if T::TANGENTS {
        (b / (T::cst(coef) * cap)).with_value(s)
    } else {
        T::cst(s)
    }
}

/// A user's level of a good at fill x, G = s' + (1 - s') x with s' its
/// [`Province::level_floor`]: the share of its capped output that the good allows, its stock
/// covering s of its need and the fill x of the rest, of which a short part cuts output by phi
/// (ADR 0579). 1 at x = 1 exactly; monotone in x as evaluated (a constant plus a constant
/// times x, then a min with 1).
fn level_at<T: Real>(s: T, x: T) -> T {
    let one = T::cst(1.0);
    if x.value() >= 1.0 || s.value() >= 1.0 {
        one
    } else {
        (s + (one - s) * x).min(one)
    }
}

/// The level floor s' = 1 - phi (1 - s) of a user's good with stock floor `s` and binding
/// weight `phi` (ADR 0579): `s` itself at phi = 1, so the chain under Leontief is the chain
/// before S24 bit for bit, and 1 at phi = 0. Its tangents are those of the expression.
fn level_floor_of<T: Real>(s: T, phi: f64) -> T {
    if phi == 1.0 {
        s
    } else if phi == 0.0 {
        T::cst(1.0)
    } else {
        T::cst(1.0) - T::cst(phi) * (T::cst(1.0) - s)
    }
}

/// Relative gap between a binding good's uncovered need and the output left for it below which
/// [`fill_tangents`] takes the two as equal: far above the rounding [`descend`] leaves (an ulp of
/// the fill) and [`FIT`].
pub(crate) const TIGHT: f64 = 1e-9;

/// Tangents of the chain's fills `f` of province `p` in a gradient run, `pt` the same province
/// with its quantities' tangents (ADR 0475), each min and max held at its primal outcome. Where
/// every good with fill strictly between 0 and 1 binds (its [`Province::shortfall`] 0 to
/// [`TIGHT`]), by the implicit function theorem on the pieces at `f`: the Jacobian of the binding
/// shortfalls in their fills comes from one-slot duals, and the fills' tangents solve
/// J dF = -dr. A good at fill 0 or 1 keeps its fill as a constant.
///
/// Where a fill stops strictly between 0 and 1 with output to spare, it is where an earlier
/// step left it, and the final fills do not give its tangents (#854): they are carried along
/// the passes that set the fills instead ([`traced_tangents`]), as they are where J is singular
/// (a binding good whose shortfall is flat in the fills, often 0 = 0 with every user covered).
/// Where the passes cannot carry them, a singular J leaves every fill a constant, as its fills
/// then move nothing, and a fill with output to spare panics, naming the reason.
pub fn fill_tangents<T: Real>(p: &Province, pt: &Province<T>, f: &[f64]) -> Vec<T> {
    let out: Vec<T> = f.iter().map(|&x| T::cst(x)).collect();
    let bind: Vec<usize> = (0..f.len()).filter(|&j| f[j] > 0.0 && f[j] < 1.0).collect();
    if bind.is_empty() {
        return out;
    }
    let tight = bind.iter().all(|&j| {
        let (uncovered, rest) = p.balance_at(j, f);
        (uncovered - rest).abs() <= TIGHT * (uncovered + rest)
    });
    let out = if tight {
        match implicit(p, pt, &bind, f, out) {
            Ok(out) => return out,
            Err(out) => out,
        }
    } else {
        out
    };
    match traced_tangents(p, pt, f) {
        Ok(traced) => traced,
        // a binding good whose shortfall is flat in the fills: its fill moves nothing, and the
        // constant serves
        Err(_) if tight => out,
        Err(why) => panic!(
            "a gradient run's chain: a local good stops with output to spare, and {why} (#854)"
        ),
    }
}

/// The fills `at` with the tangents of goods `bind` set by the implicit function theorem: each
/// binds there, its [`Province::shortfall`] 0, the other goods' fills carrying the tangents in
/// `at_t` (whose values are `at`). The Jacobian of the shortfalls in the fills of `bind` comes
/// from one-slot duals, and their tangents solve J dF = -dr, dr the shortfalls' tangents with
/// those of `bind` held. Err with `at_t` unchanged where J is singular.
fn implicit<T: Real>(
    p: &Province,
    pt: &Province<T>,
    bind: &[usize],
    at: &[f64],
    mut at_t: Vec<T>,
) -> Result<Vec<T>, Vec<T>> {
    let pd: Province<Dual<1>> = p.lift();
    let duals: Vec<Dual<1>> = at.iter().map(|&x| Dual::cst(x)).collect();
    let mut jac: Vec<Vec<f64>> = vec![vec![0.0; bind.len()]; bind.len()];
    for (c, &k) in bind.iter().enumerate() {
        let mut fd = duals.clone();
        fd[k] = Dual::var(at[k], 0);
        for (r, &j) in bind.iter().enumerate() {
            jac[r][c] = pd.shortfall(j, &fd).d[0];
        }
    }
    let mut held = at_t.clone();
    for &j in bind {
        held[j] = T::cst(at[j]);
    }
    let mut rhs: Vec<T> = bind
        .iter()
        .map(|&j| -pt.shortfall(j, &held).tangent())
        .collect();
    if !solve(&mut jac, &mut rhs) {
        return Err(at_t);
    }
    for (r, &j) in bind.iter().enumerate() {
        at_t[j] = (T::cst(at[j]) + rhs[r]).with_value(at[j]);
    }
    Ok(at_t)
}

/// What moved the fills in [`fills`], in order, as [`traced_tangents`] replays it (#854).
#[derive(Clone, Debug)]
enum Event {
    /// A pass from `start` to `end`, `cut[j]` where good j's step lowered it.
    Pass {
        start: Vec<f64>,
        end: Vec<f64>,
        cut: Vec<bool>,
    },
    /// A move to a fixed point of the last passes (a jump's limit or a settle), or of goods to 0
    /// at the pass cap ([`capped`]): the goods it moved, each binding at `end` or at 0.
    Fixed { end: Vec<f64>, moved: Vec<usize> },
    /// A jump ahead from `start` to `end`: `cycles` repeats of the passes `cycle` (oldest
    /// first) on their pieces, short of a kink.
    Ahead {
        start: Vec<f64>,
        end: Vec<f64>,
        cycle: Vec<Pass>,
        cycles: u128,
    },
}

/// Tangents of the fills of province `p` carried along the passes that set them ([`fills`] run
/// again with its moves recorded, which gives `f` again): each step that lowers a good to x > 0
/// leaves it binding at the fills of that moment, so its tangent is the implicit function
/// theorem's there ([`implicit`]), the other fills carrying the tangents their own last moves
/// gave; a move to a fixed point does the same for the goods it moves together, at the point. A
/// good lowered to 0 has no tangent. The value is the computed fill exactly; its tangent is that
/// of the closed form a step rounds and [`descend`] steps from (#854).
///
/// A jump ahead's tangents are its cycle's maps, built again with the tangents ([`pass_map`]),
/// applied as many times as the jump's cycles ([`power`]).
///
/// Err, naming the reason, where a step's root lies on a piece flat in its own fill or a fixed
/// point's Jacobian is singular.
fn traced_tangents<T: Real>(p: &Province, pt: &Province<T>, f: &[f64]) -> Result<Vec<T>, String> {
    let (out, events) = run(p, true);
    assert_eq!(
        out.fills, f,
        "the traced passes give the fills of the chain's own run"
    );
    let n = f.len();
    let mut ft: Vec<T> = vec![T::cst(1.0); n];
    for event in &events {
        match event {
            Event::Pass { start, end, cut } => {
                let mut state = start.clone();
                for j in (0..n).filter(|&j| cut[j]) {
                    state[j] = end[j];
                    ft[j] = T::cst(end[j]);
                    if end[j] == 0.0 {
                        continue;
                    }
                    ft = implicit(p, pt, &[j], &state, ft).map_err(|_| {
                        format!(
                            "the step of local good {j} to {} lies on a piece flat in its fill",
                            end[j]
                        )
                    })?;
                }
                debug_assert_eq!(state, *end);
            }
            Event::Fixed { end, moved } => {
                for &j in moved {
                    ft[j] = T::cst(end[j]);
                }
                let bind: Vec<usize> = moved.iter().copied().filter(|&j| end[j] > 0.0).collect();
                if bind.is_empty() {
                    continue;
                }
                ft = implicit(p, pt, &bind, end, ft).map_err(|_| {
                    format!("the fixed point that moved local goods {bind:?} is singular")
                })?;
            }
            Event::Ahead {
                start,
                end,
                cycle,
                cycles,
            } => {
                debug_assert!((0..n).all(|j| ft[j].value() == start[j]));
                let map = cycle.iter().fold(TangentMap::identity(n), |acc, q| {
                    pass_map(pt, q).iter().map(|o| o.after(&acc)).collect()
                });
                let moved = power(&map, *cycles, &ft);
                for j in 0..n {
                    ft[j] = if end[j] == 0.0 {
                        T::cst(0.0)
                    } else {
                        moved[j].with_value(end[j])
                    };
                }
            }
        }
    }
    Ok(ft)
}

/// A fill with its tangents as an affine function of the fills at the start of a pass, as
/// [`Affine`] is for the values: c + sum_k d_k F_k.
#[derive(Clone, Debug)]
struct TangentMap<T: Real> {
    c: T,
    d: Vec<T>,
}

impl<T: Real> TangentMap<T> {
    /// Each of `n` fills.
    fn identity(n: usize) -> Vec<Self> {
        (0..n)
            .map(|j| TangentMap {
                c: T::cst(0.0),
                d: (0..n)
                    .map(|k| T::cst(f64::from(u8::from(k == j))))
                    .collect(),
            })
            .collect()
    }

    fn at(&self, f: &[T]) -> T {
        self.d
            .iter()
            .zip(f)
            .fold(self.c, |acc, (&d, &x)| acc + d * x)
    }

    /// This function of the fills `inner` gives, each affine in the same fills.
    fn after(&self, inner: &[Self]) -> Self {
        let mut row = TangentMap {
            c: self.c,
            d: vec![T::cst(0.0); self.d.len()],
        };
        for (&dk, ik) in self.d.iter().zip(inner) {
            row.c += dk * ik.c;
            for (r, &i) in row.d.iter_mut().zip(&ik.d) {
                *r += dk * i;
            }
        }
        row
    }
}

/// The map of [`step`] for good j on `piece`, with the tangents of province `pt`: the root
/// x = (R - level) / slope, R the producer's output left for j's users and the level what the
/// users on another good's level need beyond their stocks, as [`step`] builds it.
fn step_map<T: Real>(pt: &Province<T>, j: usize, piece: &Piece) -> TangentMap<T> {
    let (zero, one) = (T::cst(0.0), T::cst(1.0));
    let mut num = TangentMap {
        c: zero,
        d: vec![zero; pt.n_local()],
    };
    if let Some(q) = pt.producer[j] {
        let share = T::cst(pt.passed_on(j, q)) * pt.cap[q];
        match piece.producer {
            Some(k) => {
                let s = pt.level_floor(q, k);
                num.d[k] += share * (one - s);
                num.c += share * s;
            }
            None => num.c += share,
        }
    }
    let mut slope = zero;
    for &(u, role) in &piece.roles {
        let a = T::cst(pt.coef[u][j]) * pt.cap[u];
        let s = pt.floor(u, j);
        match role {
            Role::OnStep => slope += a * (one - s),
            Role::On(k) => {
                let sk = pt.level_floor(u, k);
                num.d[k] = num.d[k] - a * (one - sk);
                num.c = num.c - a * (sk - s);
            }
            Role::Covered => {}
        }
    }
    TangentMap {
        c: num.c / slope,
        d: num.d.into_iter().map(|d| d / slope).collect(),
    }
}

/// The map of pass `q` with the tangents of province `pt`: each good's fill at its end as an
/// affine function of the fills at its start, as [`pass`] composes it.
fn pass_map<T: Real>(pt: &Province<T>, q: &Pass) -> Vec<TangentMap<T>> {
    let mut map = TangentMap::identity(pt.n_local());
    for (j, piece) in q.pieces.iter().enumerate() {
        if let Some(piece) = piece {
            map[j] = step_map(pt, j, piece).after(&map);
        }
    }
    map
}

/// The fills `f` after `cycles` applications of `map`, by squaring: the maps of one cycle
/// commute with each other.
fn power<T: Real>(map: &[TangentMap<T>], cycles: u128, f: &[T]) -> Vec<T> {
    let (mut base, mut out, mut left) = (map.to_vec(), f.to_vec(), cycles);
    while left > 0 {
        if left & 1 == 1 {
            out = base.iter().map(|o| o.at(&out)).collect();
        }
        left >>= 1;
        if left > 0 {
            base = base.iter().map(|o| o.after(&base)).collect();
        }
    }
    out
}

/// Solves `a x = b` in place by Gaussian elimination with partial pivoting, `b` holding the
/// tangents; false, with `b` unspecified, where a pivot is below 1e-12 of `a`'s largest entry.
fn solve<T: Real>(a: &mut [Vec<f64>], b: &mut [T]) -> bool {
    let n = b.len();
    let scale = a.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()));
    for c in 0..n {
        let p = (c..n)
            .max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))
            .expect("a column below the diagonal");
        if a[p][c].abs() <= 1e-12 * scale {
            return false;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let (top, below) = a.split_at_mut(r);
            let (pivot, row) = (&top[c], &mut below[0]);
            let m = row[c] / pivot[c];
            for (x, &y) in row[c..].iter_mut().zip(&pivot[c..]) {
                *x -= m * y;
            }
            b[r] = b[r] - T::cst(m) * b[c];
        }
    }
    for c in (0..n).rev() {
        let mut x = b[c];
        for k in c + 1..n {
            x = x - T::cst(a[c][k]) * b[k];
        }
        b[c] = x / T::cst(a[c][c]);
    }
    true
}

/// Working buffers of [`fills`].
#[derive(Default)]
struct Work {
    /// The outputs at fills `at` ([`Work::outputs`]).
    y: Vec<f64>,
    at: Vec<f64>,
    /// The users' [`Province::others`] of the good last balanced.
    other: Vec<f64>,
    kinks: Vec<f64>,
    /// The cycle's composed map squared k times, k = 0, 1, ..., in [`jump`].
    powers: Vec<Vec<Affine>>,
    /// Cycles followed and maps applied by [`jump`].
    work: usize,
    /// Fits evaluated by the last [`descend`].
    descent: usize,
    /// Whether a [`jump`] since this was cleared did not apply: the cycle's map undefined or
    /// singular, its fall within rounding, or the budget spent.
    inapplicable: bool,
}

impl Work {
    /// Brings `y` to the province's outputs at fills `f`; nothing to do where it holds them.
    fn outputs(&mut self, p: &Province, f: &[f64]) {
        if self.at != f {
            p.outputs(f, &mut self.y);
            self.at.clear();
            self.at.extend_from_slice(f);
        }
    }

    /// [`Province::balance`] of good j at fills `f` and their outputs.
    fn balance(&mut self, p: &Province, j: usize, f: &[f64]) -> (f64, f64) {
        self.outputs(p, f);
        p.balance(j, f, &self.y, &mut self.other)
    }
}

/// A fill as an affine function of the fills at the start of a pass: c + sum_k d_k F_k.
#[derive(Clone, Debug)]
struct Affine {
    c: f64,
    d: Vec<f64>,
}

impl Affine {
    /// Zero of `n` fills.
    fn zero(n: usize) -> Self {
        Affine {
            c: 0.0,
            d: vec![0.0; n],
        }
    }

    /// Fill j of `n` fills.
    fn of(j: usize, n: usize) -> Self {
        let mut a = Affine::zero(n);
        a.d[j] = 1.0;
        a
    }

    /// Each of `n` fills.
    fn identity(n: usize) -> Vec<Affine> {
        (0..n).map(|j| Affine::of(j, n)).collect()
    }

    fn at(&self, f: &[f64]) -> f64 {
        self.c + (0..self.d.len()).map(|k| self.d[k] * f[k]).sum::<f64>()
    }

    /// This function of the fills `inner` gives, each affine in the same fills.
    fn after(&self, inner: &[Affine]) -> Affine {
        let mut row = Affine {
            c: self.c,
            ..Affine::zero(self.d.len())
        };
        for (dk, ik) in self.d.iter().zip(inner) {
            row.c += dk * ik.c;
            for (r, i) in row.d.iter_mut().zip(&ik.d) {
                *r += dk * i;
            }
        }
        row
    }
}

/// How a user of the good being stepped enters U on the step's piece.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    /// Its smallest level is the step's own good's: it adds (1 - s) a x.
    OnStep,
    /// Its smallest level is good k's, above its floor of the step's good.
    On(usize),
    /// Its stock covers its need: its floor is at least its smallest other level.
    Covered,
}

/// The piece on which a step found its root: the role of each user and the good whose fill
/// bounds the producer's output (None where it uses no local good).
#[derive(Clone, Debug, Default, PartialEq)]
struct Piece {
    roles: Vec<(usize, Role)>,
    producer: Option<usize>,
}

/// The good whose level is user `u`'s smallest at fills `f` among its local inputs other than
/// `but`, the lowest on a tie; None if it uses none.
fn binding(p: &Province, u: usize, f: &[f64], but: Option<usize>) -> Option<usize> {
    (0..p.n_local())
        .filter(|&k| p.coef[u][k] > 0.0 && Some(k) != but)
        .fold(None, |best: Option<usize>, k| match best {
            Some(b) if p.level(u, b, f[b]) <= p.level(u, k, f[k]) => Some(b),
            _ => Some(k),
        })
}

/// Whether the step of good j that sets its fill to `x` from fills `f` (the other goods'
/// current values, `other` the users' [`Province::others`] of j there) lies on `piece`. Comparisons are not strict: on a tie, or where a user's
/// smallest other level meets its floor, both sides give the same U.
fn on_piece(p: &Province, j: usize, piece: &Piece, f: &[f64], other: &[f64], x: f64) -> bool {
    let level = |u: usize, k: usize| p.level(u, k, f[k]);
    let smallest = |u: usize, k: usize| {
        (0..p.n_local()).all(|i| i == j || p.coef[u][i] == 0.0 || level(u, k) <= level(u, i))
    };
    let producer = match (p.producer[j], piece.producer) {
        (Some(q), Some(k)) => smallest(q, k),
        _ => true,
    };
    producer
        && piece.roles.iter().all(|&(u, role)| {
            let d = other[u];
            let at = p.deficit(u, j, x);
            match role {
                Role::OnStep => d >= at,
                Role::On(k) => {
                    let dk = p.deficit_through(u, j, k, f[k]);
                    dk <= at && smallest(u, k) && dk >= 0.0
                }
                Role::Covered => at.min(d) <= 0.0,
            }
        })
}

/// One step of the fill iteration for good j: the largest x <= f_j at which j fits, the other
/// fills as they stand. What the users' stocks cannot cover, U(x) = sum_e max(a_e cap_e
/// min(G_e(x), m_e) - b_e, 0) with G_e the user's level of j and m_e its smallest other level,
/// is continuous, nondecreasing and piecewise linear in x (a user j binds adds (a_e cap_e - b_e)
/// x), and the producer's output does not depend on x (its own good is not its input): the
/// root lies on one piece, found from its kinks, where a user's level of j meets m_e.
///
/// Returns None where j already fits. Otherwise the piece and the root on it as an affine
/// function of the other fills, x = (R - level) / slope; the affine has NaN coefficients where
/// rounding put the root on a kink.
fn step(p: &Province, j: usize, f: &mut [f64], w: &mut Work) -> Option<(Affine, Piece)> {
    let (short, rest) = w.balance(p, j, f);
    if short <= rest {
        return None;
    }
    let users = || (0..p.cap.len()).filter(|&u| p.coef[u][j] > 0.0);
    let uncovered = |x: f64| -> f64 {
        users()
            .map(|u| {
                let d = p.deficit(u, j, x).min(w.other[u]);
                p.coef[u][j] * p.cap[u] * d.max(0.0)
            })
            .sum()
    };
    w.kinks.clear();
    for u in users() {
        if let Some(x) = p.crossing(u, j, w.other[u]) {
            w.kinks.push(x);
        }
    }
    w.kinks.retain(|&x| x > 0.0 && x < f[j]);
    w.kinks.sort_by(|a, b| b.total_cmp(a));
    // the piece (lo, hi) on which U crosses R: lo the largest kink with U(lo) <= R
    let rest_now = p.producer[j].map_or(0.0, |q| p.passed_on(j, q) * w.y[q]);
    let mut hi = f[j];
    let mut lo = 0.0;
    for &x in &w.kinks {
        if uncovered(x) <= rest_now {
            lo = x;
            break;
        }
        hi = x;
    }
    // R - level on the piece, as an affine function of the other fills
    let mut num = Affine::zero(p.n_local());
    let mut piece = Piece::default();
    if let Some(q) = p.producer[j] {
        let share = p.passed_on(j, q) * p.cap[q];
        piece.producer = binding(p, q, f, None);
        match piece.producer {
            Some(k) => {
                let s = p.level_floor(q, k);
                num.d[k] += share * (1.0 - s);
                num.c += share * s;
            }
            None => num.c += share,
        }
    }
    // No kink lies inside (lo, hi), so each user's crossing, where its level of j meets its
    // smallest other level m, lies at or below lo or at or above hi: its role on the piece
    // follows from comparing it with the ends, with no midpoint to round onto an end. A user
    // whose stock covers its need (s = 1), or whose m is at most s, is covered on every piece.
    let mut slope = 0.0;
    for u in users() {
        let a = p.coef[u][j] * p.cap[u];
        let d = w.other[u];
        let s = p.floor(u, j);
        let crossing = p.crossing(u, j, d);
        let role = if s < 1.0 && d > 0.0 && crossing.is_none_or(|x| x >= hi) {
            slope += a * (1.0 - s);
            Role::OnStep
        } else if crossing.is_some_and(|x| x <= lo) {
            // d < 1 - s, so another of the user's levels is below 1
            let k = binding(p, u, f, Some(j)).expect("a smaller level than j's");
            let sk = p.level_floor(u, k);
            num.d[k] -= a * (1.0 - sk);
            num.c -= a * (sk - s);
            Role::On(k)
        } else {
            Role::Covered
        };
        piece.roles.push((u, role));
    }
    let root = num.at(f) / slope;
    let inside = slope > 0.0 && root >= lo && root <= hi;
    // U is flat on the piece only where rounding put the crossing at its upper kink
    let mut x = if slope > 0.0 { root.clamp(lo, hi) } else { hi };
    // a fill falling geometrically to 0 would otherwise crawl through the subnormals
    if x < f64::MIN_POSITIVE {
        x = 0.0;
    }
    f[j] = descend(p, j, f, x, w);
    if f[j] < f64::MIN_POSITIVE {
        f[j] = 0.0;
    }
    let map = if inside {
        Affine {
            c: num.c / slope,
            d: num.d.iter().map(|d| d / slope).collect(),
        }
    } else {
        Affine {
            c: f64::NAN,
            d: vec![f64::NAN; p.n_local()],
        }
    };
    Some((map, piece))
}

/// Units in the last place [`descend`] steps down one at a time before it searches.
const DESCENT: usize = 8;

/// The largest fill at most `x` at which good j fits as [`Province::fits`] evaluates it, the
/// other fills `f` as they stand and `w.other` the users' [`Province::others`] of j there;
/// leaves f\[j\] at an unspecified value. The closed form of
/// [`step`] rounds, so its root may not fit: the fill steps down a unit in the last place at a
/// time, and after [`DESCENT`] units searches the bit patterns of [0, x] by bisection. The
/// search returns what stepping down would: the evaluated fit is monotone in the fill (each
/// user's uncovered need is a product of a min over its levels or deficits, each a constant plus
/// a constant times the fill, and rounded products, sums, minima and maxima are monotone; the
/// producer's output does not depend on its own good), 0 always fits (every uncovered need is
/// then 0: the deficit through j is 0) and positive f64 order as their bits. A root above a flat
/// piece, where U - R is rounding, could otherwise take up to 2^62 steps.
fn descend(p: &Province, j: usize, f: &mut [f64], x: f64, w: &mut Work) -> f64 {
    debug_assert!(
        p.producer[j].is_none_or(|q| p.coef[q][j] == 0.0),
        "good {j}'s producer takes its own good as an input: the fit is not monotone"
    );
    w.descent = 0;
    let fits = |x: f64, f: &mut [f64], w: &mut Work| {
        w.descent += 1;
        debug_assert!(w.descent <= DESCENT + 65, "descent unbounded");
        f[j] = x;
        w.outputs(p, f);
        x == 0.0 || p.fits(j, x, &w.y, &w.other)
    };
    let mut x = x;
    for _ in 0..DESCENT {
        if fits(x, f, w) {
            return x;
        }
        x = x.next_down().max(0.0);
    }
    if fits(x, f, w) {
        return x;
    }
    // invariant: lo fits, hi does not
    let (mut lo, mut hi) = (0u64, x.to_bits());
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if fits(f64::from_bits(mid), f, w) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    f64::from_bits(lo)
}

/// What a pass did: each good's fill at its end as an affine function of the fills at its
/// start, and the piece of each step that cut.
#[derive(Clone, Debug)]
struct Pass {
    map: Vec<Affine>,
    pieces: Vec<Option<Piece>>,
}

/// One pass of the fill iteration over the goods in order; None where every good fits, the
/// fills left as they are.
fn pass(p: &Province, f: &mut [f64], w: &mut Work) -> Option<Pass> {
    let n = p.n_local();
    let mut done: Option<Pass> = None;
    for j in 0..n {
        if let Some((s, piece)) = step(p, j, f, w) {
            let Pass { map, pieces } = done.get_or_insert_with(|| Pass {
                map: Affine::identity(n),
                pieces: vec![None; n],
            });
            map[j] = s.after(map);
            pieces[j] = Some(piece);
        }
    }
    done
}

/// A fall of a fill, per pass or cycle, of more than [`RESOLVABLE`] units in the last place of
/// the fill. A smaller fall is taken as no fall, whatever its source: rounding, or a real loop
/// whose gain is within about 9e-13 of 1.
fn resolvable(before: f64, after: f64) -> bool {
    before - after > RESOLVABLE * f64::EPSILON * before
}

/// Units in the last place a fill must fall by, per pass or cycle, for [`jump`] or the stall
/// rule of [`fills`] to extrapolate the fall: the maps sum a few rounded terms and a step's
/// descent moves its fill by a few units, so 4,096 (relative 9.1e-13) is three orders above
/// what rounding gives and still below the 1e-12 the fills are compared at.
const RESOLVABLE: f64 = 4096.0;

/// How far below the fills, relative, a stop moves to a cycle's fixed point: the rest of a fall
/// below the margin per pass at a gain up to 1 - 1/1024 (1,024 margins, relative 9.3e-10).
const TAIL: f64 = 1024.0 * RESOLVABLE * f64::EPSILON;

/// The longest cycle of passes [`jump`] looks for.
pub const PERIOD: usize = 3;
/// Relative rounding of the affine maps that [`jump`] allows where a good fits with equality.
const ROUNDING: f64 = 1e-12;
/// How far beyond [0, f] the solve of [`jump`] may put a fixed point by rounding.
const SOLVE_ROUNDING: f64 = 1e-14;
/// Distance to the fixed point, relative to the distance from the start, at which the
/// trajectory of [`jump`] has reached it.
const REACHED: f64 = 1e-15;
/// How close, relative to the largest fill, the cycle's passes from a fixed point must return
/// it for [`jump`] to take it.
const CONFIRMED: f64 = 1e-12;
/// Passes after which [`fills`] moves the goods still falling to the last pass's fixed point
/// (ADR 0093, bounded work).
pub const STALL_PASSES: usize = 256;
/// The bound on the passes of [`fills`], a jump's confirming passes included: at
/// `PASS_CAP - PERIOD` passes it ends on its fallback ([`capped`]), the stall reported.
pub const PASS_CAP: usize = 4 * STALL_PASSES;
/// The fit the fills keep where the passes stop short of their end: 1e-12 of a good's flows,
/// which the Leontief invariant allows for local draws (ADR 0093, bounded work and amendment of
/// 2026-10-30).
pub(crate) const FIT: f64 = 1e-12;
/// Moves to a pass's fixed point after which [`fills`] takes the fills as they are.
const MAX_MOVES: usize = 3;
/// Cycles followed and maps applied by the jumps within one [`fills`], all jumps together.
const CYCLE_BUDGET: usize = 4096;
/// The most work of one [`fills`] call ([`Fills::work`]): a doubling applies a map and follows
/// one cycle for one unit of the budget.
pub const WORK_BOUND: usize = 2 * CYCLE_BUDGET;
/// Cycles one [`jump`] follows one at a time before it doubles.
const SEQUENTIAL: usize = 64;
/// Doublings of the cycles [`jump`] takes at once: 2^64 cycles is beyond any fall.
const DOUBLINGS: usize = 64;

/// Where [`jump`] takes the passes.
enum Jump {
    /// The limit, confirmed by running the cycle's passes from it.
    Limit(Vec<f64>),
    /// The fills after the last whole cycle that stays on the cycle's pieces (short of it where
    /// the jumps' shared budget runs out), and how many cycles they are from the start.
    Ahead(Vec<f64>, u128),
}

/// The fixed point g of the cycle of passes `cycle` (oldest first) from the fills `f` at the
/// end of its last pass: on the goods the cycle lowers, the composed map's fixed point, the
/// others held at f. None where a step's map is undefined or the system is singular.
fn fixed_point(cycle: &[Pass], f: &[f64]) -> Option<FixedPoint> {
    let l = f.len();
    let cut: Vec<usize> = (0..l)
        .filter(|&j| cycle.iter().any(|q| q.pieces[j].is_some()))
        .collect();
    let map = cycle.iter().fold(Affine::identity(l), |acc, q| {
        q.map.iter().map(|o| o.after(&acc)).collect()
    });
    let n = cut.len();
    // (I - M_CC) g_C = c_C + M_CN f_N, the right-hand side in column l
    let mut a = vec![vec![0.0f64; l + 1]; l];
    for (r, &j) in cut.iter().enumerate() {
        let row = &map[j];
        if !row.c.is_finite() || !row.d.iter().all(|d| d.is_finite()) {
            return None;
        }
        a[r][l] = row.c
            + (0..l)
                .filter(|k| !cut.contains(k))
                .map(|k| row.d[k] * f[k])
                .sum::<f64>();
        for (s, &k) in cut.iter().enumerate() {
            a[r][s] = f64::from(u8::from(r == s)) - row.d[k];
        }
    }
    for c in 0..n {
        let pivot = (c..n).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs()))?;
        if a[pivot][c] == 0.0 {
            return None;
        }
        a.swap(c, pivot);
        let top = a[c].clone();
        for row in a.iter_mut().take(n).skip(c + 1) {
            let ratio = row[c] / top[c];
            for (x, t) in row.iter_mut().zip(&top).skip(c) {
                *x -= ratio * t;
            }
        }
    }
    let mut x = vec![0.0; l];
    for c in (0..n).rev() {
        let s: f64 = (c + 1..n).map(|k| a[c][k] * x[k]).sum();
        x[c] = (a[c][l] - s) / a[c][c];
    }
    // the solve rounds: a limit at 0 or at f may come out just beyond it
    let mut g = f.to_vec();
    let mut limit = true;
    for (v, &j) in cut.iter().enumerate() {
        limit &= x[v] >= -SOLVE_ROUNDING && x[v] <= f[j] + SOLVE_ROUNDING;
        // + 0.0 turns a -0.0 into 0.0
        g[j] = x[v].clamp(0.0, f[j]) + 0.0;
    }
    Some(FixedPoint { cut, map, g, limit })
}

/// What [`fixed_point`] returns.
struct FixedPoint {
    /// The goods the cycle lowers.
    cut: Vec<usize>,
    /// The cycle's composed map.
    map: Vec<Affine>,
    g: Vec<f64>,
    /// Whether g lies in [0, f] up to the solve's rounding.
    limit: bool,
}

/// The passes repeating the cycle of the last passes `cycle` (oldest first), from the fills
/// `f` at the end of the last, as the cycle's affine maps give them ([`follow`]): each step on
/// the same piece, every fill not raised, every good the cycle does not lower still fitting.
/// Their limit is the fixed point g of the composed map on the goods the cycle lowers, the
/// others held: taken where the passes reach it on the pieces and running the cycle from g
/// returns g. The passes are followed one cycle at a time up to [`SEQUENTIAL`] cycles (and
/// `budget` within the call to [`fills`]), then 2^k cycles at once, checked at those points.
/// Where they leave a piece first, the fills after the last whole cycle on the pieces, which the
/// passes reach in exact arithmetic: between the last two checked points it is found by
/// bisection of the cycles (as the doubling, the cycles that stay on the pieces taken to be the
/// first ones), so the next pass crosses a kink. None where the first cycle already leaves.
fn jump(p: &Province, cycle: &[Pass], f: &[f64], budget: &mut usize, w: &mut Work) -> Option<Jump> {
    if *budget == 0 {
        w.inapplicable = true;
        return None;
    }
    let Some(FixedPoint { cut, map, g, limit }) = fixed_point(cycle, f) else {
        w.inapplicable = true;
        return None;
    };
    // a fall the map gives only to rounding is no fall: no jump extrapolates it (its first
    // cycle allows the maps' rounding on shortages, as the cycles followed one at a time do)
    *budget -= 1;
    let next = follow(p, cycle, f, ROUNDING, w)?;
    if !cut.iter().all(|&j| resolvable(f[j], next[j])) {
        w.inapplicable = true;
        return None;
    }
    let mut now = f.to_vec();
    let ahead = |now: Vec<f64>, cycles: u128| (now != f).then_some(Jump::Ahead(now, cycles));
    // cycles from f to `now`
    let mut done: u128 = 0;
    let scale = cut
        .iter()
        .fold(f64::MIN_POSITIVE, |s, &j| s.max((f[j] - g[j]).abs()));
    let reached = |s: &[f64]| limit && cut.iter().all(|&j| (s[j] - g[j]).abs() <= REACHED * scale);
    let confirm = |w: &mut Work| {
        let mut h = g.clone();
        for _ in cycle {
            pass(p, &mut h, w);
        }
        let size = g.iter().fold(0.0f64, |s, &v| s.max(v));
        (0..g.len())
            .all(|k| (h[k] - g[k]).abs() <= CONFIRMED * size)
            .then_some(Jump::Limit(h))
    };
    // the passes the maps give, one cycle at a time, up to the shared budget
    for _ in 0..SEQUENTIAL {
        if reached(&now) {
            return confirm(w).or_else(|| ahead(now, done));
        }
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        match follow(p, cycle, &now, ROUNDING, w) {
            Some(next) if next != now => {
                now = next;
                done += 1;
            }
            _ => return ahead(now, done),
        }
    }
    // then 2^k cycles at once (the composed map squared k times), checked at those points
    // with no rounding allowance on the shortages: a fall too slow to follow cycle by cycle,
    // typically a collapse towards 0 at a rate near 1
    // the fills `power` gives from `from`, where they lie in [0, below] and on the pieces
    let on = |from: &[f64], power: &[Affine], below: &[f64], w: &mut Work| {
        let mut at = from.to_vec();
        for &j in &cut {
            at[j] = power[j].at(from);
        }
        let valid = cut.iter().all(|&j| at[j] >= 0.0 && at[j] <= below[j])
            && follow(p, cycle, &at, 0.0, w).is_some();
        valid.then_some(at)
    };
    w.powers.clear();
    w.powers.push(map);
    let mut last = now.clone();
    // cycles from f to `last`
    let mut ran = done;
    let mut left = false;
    for k in 0..DOUBLINGS {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        w.work += 1;
        let power = w.powers[k].clone();
        let Some(at) = on(&now, &power, &last, w) else {
            left = true;
            break;
        };
        let hit = reached(&at);
        last = at;
        ran = done + (1u128 << k);
        if hit {
            return confirm(w).or_else(|| ahead(last, ran));
        }
        w.powers
            .push(power.iter().map(|o| o.after(&power)).collect());
    }
    // The passes left the pieces between the last two checked points, 2^(k-1) and 2^k cycles
    // on: the last point before from which a cycle stays on them, by bisection of the cycles in
    // between (adding 2^i cycles for i from k - 2 down to 0 where the cycle from there stays on
    // the pieces; the cycles that do are the first ones), then that last whole cycle.
    if left {
        let checked = w.powers.len() - 1;
        for i in (0..checked.saturating_sub(1)).rev() {
            if *budget == 0 {
                return ahead(last, ran);
            }
            *budget -= 1;
            w.work += 1;
            let power = w.powers[i].clone();
            if let Some(at) = on(&last, &power, &last, w) {
                let hit = reached(&at);
                last = at;
                ran += 1u128 << i;
                if hit {
                    return confirm(w).or_else(|| ahead(last, ran));
                }
            }
        }
        if *budget > 0 {
            *budget -= 1;
            if let Some(next) = follow(p, cycle, &last, 0.0, w) {
                last = next;
                ran += 1;
            }
        }
    }
    ahead(last, ran)
}

/// One cycle of passes from fills `from` as the cycle's maps give them: the fills at its end,
/// or None where a step leaves its piece, a fill would rise or fall below 0, a good a pass
/// leaves does not fit where its step comes (up to [`ROUNDING`] of its flows, the maps'
/// rounding), or a good it lowers is not short there by more than `short` of its flows.
fn follow(
    p: &Province,
    cycle: &[Pass],
    from: &[f64],
    short: f64,
    w: &mut Work,
) -> Option<Vec<f64>> {
    w.work += 1;
    let mut through = from.to_vec();
    for q in cycle {
        let mut state = through.clone();
        for j in 0..p.n_local() {
            let (uncovered, rest) = w.balance(p, j, &state);
            let slack = ROUNDING * (uncovered + rest);
            let on = match &q.pieces[j] {
                None => uncovered <= rest + slack,
                Some(piece) => {
                    let next = q.map[j].at(&through);
                    let on = uncovered + short * (uncovered + rest) > rest
                        && next <= state[j]
                        && next >= 0.0
                        && on_piece(p, j, piece, &state, &w.other, next);
                    state[j] = next;
                    on
                }
            };
            if !on {
                return None;
            }
        }
        through = state;
    }
    Some(through)
}

/// The fill of each local good (ADR 0093, Amendment): the limit of the fill iteration from
/// F = 1, passes over the goods in order, each setting F_k to the largest value at most F_k
/// at which k fits ([`step`]). Where the last passes, repeated, would fall to a fixed point
/// without leaving their pieces, the passes jump there ([`jump`], cycles of up to [`PERIOD`]
/// passes) where the fall is resolvable. The work is bounded (ADR 0093, bounded work): a pass
/// whose falls are all within rounding, or the [`STALL_PASSES`]th pass, settles at a fixed
/// point of the last passes ([`settle`]), or stops there (where it is at what f64 resolves,
/// every good fitting to 1e-12 of its flows), or reports a stall; a fill below the smallest
/// normal f64 is 0.
pub fn fills(p: &Province) -> Fills {
    run(p, false).0
}

/// [`fills`], with the moves of the fills recorded where `trace` ([`traced_tangents`]).
fn run(p: &Province, trace: bool) -> (Fills, Vec<Event>) {
    let mut events = Vec::new();
    let mut w = Work::default();
    let mut f = vec![1.0; p.n_local()];
    let mut passes = 0;
    let mut recent: Vec<Pass> = Vec::new();
    // the last passes, kept across jumps: the cycle whose fixed point a stop moves to
    let mut tail: Vec<Pass> = Vec::new();
    let mut budget = CYCLE_BUDGET;
    let mut since = 0;
    let mut moves = 0;
    let mut stalled = false;
    let mut uncovered = 0;
    // `uncovered` at the last move: a stall charges every pass since
    let mut mark = 0;
    // the pieces of the passes since the last jump ahead, and of those before it: a pass back
    // on pieces the fall had left is a switch the kink accounting does not count
    let mut here: Vec<Vec<Option<Piece>>> = Vec::new();
    let mut left: Vec<Vec<Option<Piece>>> = Vec::new();
    loop {
        passes += 1;
        since += 1;
        let start = f.clone();
        let last = pass(p, &mut f, &mut w);
        let Some(last) = last.filter(|_| f != start) else {
            let out = Fills {
                fills: f,
                passes,
                work: w.work,
                stalled,
                uncovered,
            };
            return (out, events);
        };
        if trace {
            events.push(Event::Pass {
                start: start.clone(),
                end: f.clone(),
                cut: last.pieces.iter().map(Option::is_some).collect(),
            });
        }
        // a jump's confirming passes come after this check, at most PERIOD of them
        if passes + PERIOD >= PASS_CAP {
            let end = capped(p, f.clone(), &mut w);
            if trace {
                let moved = (0..end.len()).filter(|&j| end[j] != f[j]).collect();
                events.push(Event::Fixed {
                    end: end.clone(),
                    moved,
                });
            }
            let out = Fills {
                fills: end,
                passes,
                work: w.work,
                stalled: true,
                uncovered,
            };
            return (out, events);
        }
        if tail.len() == PERIOD {
            tail.remove(0);
        }
        tail.push(last.clone());
        // A pass whose falls are all within rounding has reached what f64 resolves, and a pass
        // past the stall bound is falling too slowly to follow: either way the cycle of the
        // last one to three passes ends at its fixed point, clamped to [0, f], and the goods it
        // would lower by more than rounding move there, where the cycle's passes from there
        // return it. Where none would after a rounding pass (the fills are at the fixed point
        // to rounding, or the map falls to 0 by less than the margin: no constant, so the fixed point
        // is 0, and no resolvable fall), the fills are taken as they are; after a stall, the
        // plain passes go on and the stall is reported.
        let lowered: Vec<usize> = (0..f.len()).filter(|&j| f[j] != start[j]).collect();
        let rounding = lowered.iter().all(|&j| !resolvable(start[j], f[j]));
        // what this pass adds to `uncovered`, None once counted: a good cut by rounding alone
        // while another falls changes the pieces where no kink lies, and costs two passes as a
        // kink does (this one and the one whose jump it ends)
        let returned = left.contains(&last.pieces);
        if !here.contains(&last.pieces) {
            here.push(last.pieces.clone());
        }
        let mut charge = if !rounding && lowered.iter().any(|&j| !resolvable(start[j], f[j])) {
            Some(2)
        } else {
            Some(usize::from(stalled || returned))
        };
        if rounding || (since >= STALL_PASSES && !stalled) {
            if !rounding {
                let this = charge.take().expect("a pass's charge is counted once");
                uncovered = mark + since.max(uncovered + this - mark);
            }
            since = 0;
            recent.clear();
            moves += 1;
            let to = (moves <= MAX_MOVES)
                .then(|| settle(p, &tail, &f, rounding, &mut w))
                .flatten();
            tail.clear();
            if let Some(to) = to {
                uncovered += usize::from(rounding);
                mark = uncovered;
                if trace {
                    let moved = (0..to.len()).filter(|&j| to[j] != f[j]).collect();
                    events.push(Event::Fixed {
                        end: to.clone(),
                        moved,
                    });
                }
                f = to;
                continue;
            }
            mark = uncovered;
            if rounding {
                let out = Fills {
                    fills: f,
                    passes,
                    work: w.work,
                    stalled,
                    uncovered,
                };
                return (out, events);
            }
            stalled = true;
        }
        if recent.len() == PERIOD {
            recent.remove(0);
        }
        recent.push(last);
        // a limit from the shortest cycle that reaches one, else the first cycle that runs ahead
        let mut ahead = None;
        // the period and cycles of the jump ahead taken
        let mut ran = None;
        let mut limit = false;
        w.inapplicable = false;
        for period in 1..=recent.len() {
            let cycle = &recent[recent.len() - period..];
            match jump(p, cycle, &f, &mut budget, &mut w) {
                Some(Jump::Limit(h)) => {
                    passes += period;
                    ahead = Some(h);
                    limit = true;
                    break;
                }
                Some(Jump::Ahead(h, cycles)) if ahead.is_none() => {
                    ahead = Some(h);
                    ran = Some((period, cycles));
                }
                Some(Jump::Ahead(..)) | None => {}
            }
        }
        if let Some(c) = charge {
            let missed = (ahead.is_none() && w.inapplicable) || budget == 0;
            uncovered += c.max(usize::from(missed));
        }
        if let Some(h) = ahead {
            let h: Vec<f64> = h
                .into_iter()
                .map(|x| if x < f64::MIN_POSITIVE { 0.0 } else { x })
                .collect();
            if trace {
                events.push(if limit {
                    let moved = (0..h.len()).filter(|&j| h[j] != f[j]).collect();
                    Event::Fixed {
                        end: h.clone(),
                        moved,
                    }
                } else {
                    let (period, cycles) = ran.expect("a jump ahead's cycles");
                    Event::Ahead {
                        start: f.clone(),
                        end: h.clone(),
                        cycle: recent[recent.len() - period..].to_vec(),
                        cycles,
                    }
                });
            }
            f = h;
            if limit {
                recent.clear();
            } else {
                left.append(&mut here);
            }
        }
    }
}

/// Whether fills `at` lie on the pieces of `pass`: each step that cut is on its piece with its
/// map's value at least 0, and each good the pass leaves fits up to [`ROUNDING`] of its flows.
/// Unlike [`follow`], no shortage is required: at a fixed point of the pass they vanish.
fn on_pieces(p: &Province, pass: &Pass, at: &[f64], w: &mut Work) -> bool {
    let mut state = at.to_vec();
    for j in 0..p.n_local() {
        let (uncovered, rest) = w.balance(p, j, &state);
        let on = match &pass.pieces[j] {
            None => uncovered <= rest + ROUNDING * (uncovered + rest),
            Some(piece) => {
                let next = pass.map[j].at(at);
                let on = next >= 0.0 && on_piece(p, j, piece, &state, &w.other, next);
                state[j] = next;
                on
            }
        };
        if !on {
            return false;
        }
    }
    true
}

/// Where the passes stop or stall at fills `f`, the fixed point of a cycle of the last passes
/// `tail` (oldest first), clamped to [0, f], where it lowers some good resolvably and the
/// cycle's passes from it return it to [`CONFIRMED`]. The last pass's fixed point is taken
/// within [`TAIL`] of f, or beyond where it lies on that pass's pieces ([`on_pieces`]): a
/// threshold on one fill (a user's floor against its other levels, a covered user's min) that
/// holds at f and at g
/// holds on any path falling monotonely from f to g, so the passes from f run on the pieces to
/// it, to first order. Not exactly: the passes follow g + M^k (f - g), not the segment, but
/// along one near-unit direction (as at a stop; at the stall rule two slow directions may
/// coexist), and the comparisons between two fills (which fill binds a user or the producer, a
/// step's root against a user's smallest other fill) are not kept by a monotone fall; they hold
/// trivially at ties, as at a collapse to 0. Off the pieces, every good may fit there and the
/// passes return it, though no pass from f goes there. At a stop (`rounding`) the cycles of two and three passes
/// are tried next, their fixed points only within [`TAIL`] of f (the rest of a fall already
/// below the margin per pass), since a cycle across pieces may have fixed points the passes
/// never reach. A map that falls to 0 only by rounding at a stop (no constant: every fixed
/// point of the goods it lowers is 0) is not followed. None where no cycle moves.
fn settle(
    p: &Province,
    tail: &[Pass],
    f: &[f64],
    rounding: bool,
    w: &mut Work,
) -> Option<Vec<f64>> {
    let periods = if rounding { 1..=tail.len() } else { 1..=1 };
    for period in periods.filter(|&n| n <= tail.len()) {
        let cycle = &tail[tail.len() - period..];
        // a fixed point outside [0, f] beyond the solve's rounding is not where the passes go
        let Some(fp) = fixed_point(cycle, f).filter(|fp| fp.limit) else {
            continue;
        };
        if rounding && fp.cut.iter().all(|&j| fp.g[j] == 0.0) {
            continue;
        }
        let near = |j: usize| f[j] - fp.g[j] <= TAIL * f[j];
        let reached =
            period == 1 && (fp.cut.iter().all(|&j| near(j)) || on_pieces(p, &cycle[0], &fp.g, w));
        let mut to = f.to_vec();
        for &j in &fp.cut {
            let g = fp.g[j];
            if g.is_finite() && resolvable(f[j], g) && (reached || near(j)) {
                to[j] = g;
            }
        }
        if to == f {
            continue;
        }
        let mut h = to.clone();
        for _ in cycle {
            pass(p, &mut h, w);
        }
        let size = to.iter().fold(0.0f64, |s, &v| s.max(v));
        if (0..to.len()).all(|k| (h[k] - to[k]).abs() <= CONFIRMED * size) {
            return Some(to);
        }
    }
    None
}

/// The fills [`fills`] returns at [`PASS_CAP`]: the current ones, where every good fits to
/// [`FIT`] of its flows, else with the goods that do not set to 0 one at a time in good order
/// until every good does (all fills 0 always fit: no user of a local good then runs).
fn capped(p: &Province, mut f: Vec<f64>, w: &mut Work) -> Vec<f64> {
    loop {
        let short = (0..f.len()).find(|&j| {
            let (uncovered, rest) = w.balance(p, j, &f);
            uncovered > rest + FIT * (uncovered + rest)
        });
        match short {
            Some(j) => f[j] = 0.0,
            None => return f,
        }
    }
}

/// What [`fills`] returns.
#[derive(Clone, Debug, PartialEq)]
pub struct Fills {
    /// One per local good, in good order.
    pub fills: Vec<f64>,
    /// Passes run, a jump's confirming passes included.
    pub passes: usize,
    /// Cycles followed and maps applied by the jumps.
    pub work: usize,
    /// Whether the stall rule found no fixed point to move to and left the fall to the plain
    /// passes (a diagnostic).
    pub stalled: bool,
    /// Passes outside the kink accounting of the pass bound (ADR 0093; `specs/econ/SPEC.md`,
    /// Production), which holds where every jump applies: a pass after which no jump moved and
    /// one did not apply (its cycle's map undefined or singular, its fall within rounding, or
    /// the jumps' budget spent); two for a pass that cuts a good by rounding alone while another
    /// falls resolvably; a pass on pieces the fall left at an earlier jump ahead (a binding fill
    /// switching back); a pass a stop moves on from; every pass since the last move when the
    /// stall rule acts, and every pass after a stall (a diagnostic).
    pub uncovered: usize,
}

/// Runs the chain for the enterprises of province `i`. On entry `Scratch::produced` holds
/// each enterprise's output capped by capacity and traded input stocks; on return it holds
/// the output at the province's [`fills`], and `Scratch::from_output` the units of each local
/// good the enterprise draws from this tick's output ([`split`]; the rest of its use comes from
/// its stock, the buffer). Returns the passes run and whether the stall rule left a fall
/// unresolved ([`Fills::stalled`]).
///
/// `produced` and `from_output` are the province's rows of `Scratch::produced` and
/// `Scratch::from_output`; no other province's state is read or written. In a gradient run
/// (`goods_t` the goods shadow) the fills are those of the values and their tangents
/// [`fill_tangents`], and the outputs and draws carry them.
#[allow(clippy::too_many_arguments)]
pub fn chain<T: Real>(
    inp: &EconInputs,
    lay: &Layout,
    ledger: &Ledger,
    goods_t: Option<&GoodsTangents<T>>,
    i: usize,
    produced: &mut [T],
    from_output: &mut [T],
    critical: bool,
    by_contract: bool,
    kept: Vec<f64>,
) -> (usize, bool) {
    let province =
        Province::new(inp, lay, ledger, i, &T::values(produced), critical).keeping(kept.clone());
    let Fills {
        fills: f,
        passes,
        stalled,
        ..
    } = fills(&province);
    let ng = inp.n_goods();
    let held = |a, k| GoodsTangents::held(goods_t, a, k, ledger.goods(a, k));
    let mut unsettled = false;
    if by_contract && f.iter().any(|&x| x < 1.0) {
        let pt =
            Province::with_holdings(inp, lay, held, i, produced, critical).keeping(kept.clone());
        if let Some(shares) = contract_shares::share(&pt, &opening(inp, lay, i)) {
            for (j, k) in inp.goods.local_goods().enumerate() {
                for (u, &yu) in shares.outputs.iter().enumerate() {
                    from_output[u * ng + k] = if Some(u) == pt.producer[j] {
                        T::cst(pt.own[j]) * yu
                    } else {
                        shares.draws[u * pt.n_local() + j]
                    };
                }
            }
            produced.copy_from_slice(&shares.outputs);
            return (passes, false);
        }
        unsettled = true;
    }
    if T::TANGENTS {
        let pt =
            Province::with_holdings(inp, lay, held, i, produced, critical).keeping(kept.clone());
        let ft = fill_tangents(&province, &pt, &f);
        draw(&pt, &ft, inp, ng, produced, from_output, |x| x);
    } else {
        draw(&province, &f, inp, ng, produced, from_output, T::cst);
    }
    (passes, stalled || unsettled)
}

/// Each enterprise's output at the opening in province `i`, Y0 = A VA0 / a_VA.
pub fn opening(inp: &EconInputs, lay: &Layout, i: usize) -> Vec<f64> {
    let ent = &inp.enterprises;
    (lay.enterprises(i))
        .map(|e| ent.a[e] * ent.va0[e] / lay.a_va[e])
        .collect()
}

/// The outputs of province `p` at fills `f` into `produced`, and each user's draw of each local
/// good from this tick's output ([`split`]) into `from_output`, through `to`.
fn draw<U: Real, T: Real>(
    p: &Province<U>,
    f: &[U],
    inp: &EconInputs,
    ng: usize,
    produced: &mut [T],
    from_output: &mut [T],
    to: impl Fn(U) -> T,
) {
    let mut y = Vec::new();
    p.outputs(f, &mut y);
    let mut users = Vec::new();
    let mut draws = Vec::new();
    for (j, k) in inp.goods.local_goods().enumerate() {
        let rest = p.users(j, f, &y, &mut users);
        draws.resize(users.len(), U::cst(0.0));
        split(rest, &users, &mut draws);
        let mut d = draws.iter();
        for (u, &yu) in y.iter().enumerate() {
            from_output[u * ng + k] = to(if Some(u) == p.producer[j] {
                U::cst(p.own[j]) * yu
            } else if (U::cst(p.coef[u][j]) * yu).value() > 0.0 {
                *d.next().expect("one draw per user")
            } else {
                U::cst(0.0)
            });
        }
    }
    for (o, yu) in produced.iter_mut().zip(y) {
        *o = to(yu);
    }
}

/// [`chain`] for every province, in parallel: `Scratch::produced` from the capped outputs to
/// the outputs, `Scratch::from_output`, `Scratch::chain_iterations` and `Scratch::chain_stalled`.
pub fn chain_all<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (inp, lay, ledger) = (&*w.inputs, &*w.layout, &w.ledger);
    let goods_t = w.goods_t.as_ref();
    let (critical, by_contract) = (w.params.critical_inputs, w.contract_shares);
    let kept: Vec<_> = (0..inp.n_provinces())
        .map(|i| w.kept_for_homes(i))
        .collect();
    let sc = &mut w.scratch;
    let mut produced: &mut [T] = &mut sc.produced;
    let mut from_output: &mut [T] = &mut sc.from_output;
    let mut rows = Vec::with_capacity(inp.n_provinces());
    for i in 0..inp.n_provinces() {
        let n = lay.enterprises(i).len();
        let (p, rest) = std::mem::take(&mut produced).split_at_mut(n);
        let (f, rest_f) = std::mem::take(&mut from_output).split_at_mut(n * inp.n_goods());
        (produced, from_output) = (rest, rest_f);
        rows.push((p, f));
    }
    (
        sc.chain_iterations.par_iter_mut(),
        sc.chain_stalled.par_iter_mut(),
        rows,
        kept,
    )
        .into_par_iter()
        .enumerate()
        .for_each(|(i, (iterations, stalled, (p, f), kept))| {
            let (passes, stall) = chain(
                inp,
                lay,
                ledger,
                goods_t,
                i,
                p,
                f,
                critical,
                by_contract,
                kept,
            );
            (*iterations, *stalled) = (passes as u32, stall);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use ceteris_trade::goods::p2::{N as N_GOODS, TRADED as N_TRADED};

    fn parts<const L: usize>(
        cap: Vec<f64>,
        coef: Vec<[f64; L]>,
        stock: Vec<[f64; L]>,
        producer: [Option<usize>; L],
        own: [f64; L],
    ) -> Province {
        Province::from_parts(
            cap,
            Rows::from_rows(L, coef.iter().map(|r| r.as_slice())),
            Rows::from_rows(L, stock.iter().map(|r| r.as_slice())),
            producer.to_vec(),
            own.to_vec(),
        )
    }

    #[test]
    fn split_draws_output_first_and_stock_for_the_rest() {
        let mut out = [0.0; 2];
        split(20.0, &[(6.0, 3.0, 3.0), (4.0, 4.0, 0.0)], &mut out);
        assert_eq!(out, [6.0, 4.0]);
        // short: the user without stock gets its whole need, the other the rest of output
        split(5.0, &[(4.0, 0.0, 4.0), (4.0, 4.0, 0.0)], &mut out);
        assert_eq!(out, [1.0, 4.0]);
        // stocks cover the residues exactly
        split(4.0, &[(4.0, 0.0, 6.0), (4.0, 4.0, 0.0)], &mut out);
        assert_eq!(out, [0.0, 4.0]);
        // no output and stocks covering every need: nothing drawn, not 0 * (0 / 0)
        split(0.0, &[(4.0, 0.0, 6.0), (2.0, 0.0, 2.0)], &mut out);
        assert_eq!(out, [0.0, 0.0]);
        // under S24 users with no room draw what they cannot cover, not 0 / 0, and the rest of
        // the output is left over
        split(3.0, &[(4.0, 1.0, 0.0), (2.0, 0.5, 0.0)], &mut out);
        assert_eq!(out, [1.0, 0.5]);
        // a room below min(b, n) caps the draw at u + r
        split(3.5, &[(4.0, 2.0, 1.0)], &mut out[..1]);
        assert_eq!(out[0], 3.0);
    }

    /// Under S24 every user's draw from output is finite and within its uncovered need and its
    /// room, and the draws do not exceed the output left (#1220): users without stock whose
    /// input binds partly, at fills frozen with output to spare (#854) and at tight ones.
    #[test]
    fn partial_binding_draws_stay_within_each_users_bound() {
        let province = |coef: Vec<[f64; 2]>, stock: Vec<[f64; 2]>| {
            parts(
                vec![10.0, 8.0, 30.0],
                coef,
                stock,
                [Some(0), Some(1)],
                [0.0, 0.0],
            )
            .with_phi(Rows::from_rows(2, [[0.5, 0.5]; 3].iter()))
        };
        let frozen = vec![[0.0, 0.2], [0.3, 0.0], [0.5, 0.4]];
        let provinces = [
            province(frozen.clone(), vec![[0.0, 0.5], [0.4, 0.0], [2.0, 1.0]]),
            province(frozen, vec![[0.0; 2]; 3]),
            // good 0's fill frozen at 0.926 with 0.249 to spare past the uncovered needs, and
            // 0.2 of room: the draws stop at u + r
            province(
                vec![[0.0, 0.05], [0.25, 0.0], [0.3, 0.4]],
                vec![[0.0, 0.3], [0.2, 0.0], [0.0, 0.0]],
            ),
            partial_binding_province().with_phi(Rows::from_rows(
                2,
                [[1.0, 1.0], [0.5, 1.0], [1.0, 1.0]].iter(),
            )),
        ];
        for p in provinces {
            let f = fills(&p).fills;
            let mut y = Vec::new();
            p.outputs(&f, &mut y);
            let (mut users, mut draws) = (Vec::new(), Vec::new());
            for j in 0..p.n_local() {
                let rest = p.users(j, &f, &y, &mut users);
                draws.resize(users.len(), 0.0);
                split(rest, &users, &mut draws);
                for (&d, &(n, u, r)) in draws.iter().zip(&users) {
                    assert!(
                        d.is_finite() && d >= u && d <= u + r && d <= n,
                        "{d} of {:?}",
                        (n, u, r)
                    );
                }
                assert!(
                    draws.iter().sum::<f64>() <= rest * (1.0 + 1e-12),
                    "{draws:?} of {rest}"
                );
            }
        }
    }

    /// `set_cap` gives the province `from_parts` builds from the same parts, bit for bit (#1092):
    /// a stock of 0, a stock covering the need, a partial stock, and a subnormal and a zero cap.
    #[test]
    fn set_cap_matches_from_parts() {
        let coef = vec![[0.5, 0.25], [0.75, 0.0]];
        let stock = vec![[0.0, 10.0], [1.0, 0.0]];
        let (producer, own) = ([Some(1), None], [0.1, 0.2]);
        let mut p = parts(vec![0.0, 0.0], coef.clone(), stock.clone(), producer, own);
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for cap in [
            vec![3.0, 2.0],
            vec![f64::from_bits(0x2a5a0e), 5.0],
            vec![0.0, 1e-300],
        ] {
            p.set_cap(&cap);
            let q = parts(cap, coef.clone(), stock.clone(), producer, own);
            assert_eq!(bits(&p.cap), bits(&q.cap));
            assert_eq!(bits(&p.floors), bits(&q.floors));
        }
    }

    /// #990: with a subnormal capacity the need coef (cap s) moves only every 5e-324 / cap of s,
    /// so a walk of one ulp at a time took over an hour. Inputs from the CI pack at border x3
    /// (tick 116) and from a random search. The floor is the largest s whose need fits.
    #[test]
    fn floor_ends_on_a_subnormal_capacity() {
        let b = f64::from_bits;
        for (cap, coef, stock) in [
            (b(0x2a5a0e), b(0x3fec46b4b8506c5d), b(0x200000)),
            (3.22380774e-316, 6.690737677416643e-1, 1.44064666e-316),
        ] {
            let t = std::time::Instant::now();
            let s: f64 = floor_of(cap, coef, stock);
            assert!(t.elapsed().as_secs() < 1, "floor took {:?}", t.elapsed());
            assert!(s > 0.0 && coef * (cap * s) <= stock);
            assert!(coef * (cap * s.next_up()) > stock);
        }
        // wherever the walk of one ulp at a time ends, the same share
        let walk = |cap: f64, coef: f64, stock: f64| {
            let mut s = stock / (coef * cap);
            while s > 0.0 && coef * (cap * s) > stock {
                s = s.next_down();
            }
            s
        };
        for (cap, coef, stock) in [(3.0, 0.1, 0.1), (7.3e5, 0.37, 1.1e5), (1e-300, 0.9, 3e-301)] {
            assert_eq!(
                floor_of::<f64>(cap, coef, stock).to_bits(),
                walk(cap, coef, stock).to_bits()
            );
        }
    }

    /// A province of the installed pack under the B6 split rule, frictionless, where good 8's
    /// producer has no capacity (R = 0) and, at fills [0.9776, 1, 1], user 3 sat exactly at its
    /// stock threshold of good 8 before the stock floor: (coef cap) F_7 - b was 0, while
    /// coef (cap F_7) - b, as `Province::fits` evaluated it, was 1.8e-12. The closed form put the
    /// root at 1 on a piece where U was flat at 0 and the evaluated fit failed by rounding, so the
    /// fill had to cross the whole piece down to F_7. Stepping down one unit at a time took about
    /// 2e14 steps (over 40 minutes).
    fn flat_piece_province() -> Province {
        let b = f64::from_bits;
        parts(
            vec![
                b(0x412ca1b14416c37a),
                b(0x0),
                b(0x0),
                b(0x413b6304bf9fe3d9),
                b(0x0),
                b(0x0),
                b(0x0),
                b(0x41843e5a458416d9),
            ],
            vec![
                [
                    b(0x3f85a6f0b9b3de98),
                    b(0x3f7e92ae222c96b8),
                    b(0x3fc63815566005fa),
                ],
                [
                    b(0x3f9598f71129cc52),
                    b(0x3f79d47b198be467),
                    b(0x3fdfab0aed7215a1),
                ],
                [
                    b(0x3f8ce1e978c9b3c6),
                    b(0x3f817caeb6d4c865),
                    b(0x3fcfe8ac55ea2841),
                ],
                [
                    b(0x3f9fc40dc68be582),
                    b(0x3f7f8bd01844bef0),
                    b(0x3fdc141a3f614221),
                ],
                [
                    b(0x3f95d4d30cb01947),
                    b(0x3f8a7e4722eaf7c8),
                    b(0x3fe43550d69303c6),
                ],
                [b(0x0), b(0x3f9f7ffeb7ac1bc6), b(0x3fbd7e85874df7ef)],
                [b(0x3f6e4a140d81724a), b(0x0), b(0x3fc4d72654a714d9)],
                [b(0x3f890a0d967c814b), b(0x3f8e3b0f260305de), b(0x0)],
            ],
            vec![
                [
                    b(0x40d421b1e80faeb2),
                    b(0x40f18cd85b25b322),
                    b(0x414163a049f2f949),
                ],
                [
                    b(0x40e78644fc76e453),
                    b(0x40cc22755f56162d),
                    b(0x41313f2f15bbe47f),
                ],
                [
                    b(0x40e81a6cb4b96176),
                    b(0x40e6538a32796eb6),
                    b(0x41345e9e2d5b1bd6),
                ],
                [
                    b(0x40ea93e85f71d36e),
                    b(0x40ca64da27b1b2a8),
                    b(0x4149df4744fbe9dd),
                ],
                [
                    b(0x40cec03480ddd4b8),
                    b(0x40c2a8a10b6fffb4),
                    b(0x411c76ef7a254b22),
                ],
                [
                    b(0x4132e6633c80f92c),
                    b(0x411b5a116c5dd448),
                    b(0x41399c3671587619),
                ],
                [
                    b(0x41043dfd0a783826),
                    b(0x41611b52aecc713f),
                    b(0x4169c4178bd0d50e),
                ],
                [
                    b(0x41406b3fc97b9847),
                    b(0x415a6620efa51dfa),
                    b(0x41a0c1d444f73464),
                ],
            ],
            [Some(5), Some(6), Some(7)],
            [
                b(0x3fb5c42c41795521),
                b(0x3fbbac4c897bd664),
                b(0x3fcf61ba23120be3),
            ],
        )
    }

    /// Construction and services inputs of each other at a loop gain of 0.995 per pass, and a
    /// third user of construction which also takes utilities, of which nobody makes any (fill
    /// 0), and holds a thousandth of its need of them: it runs at 1e-3 of its capacity on that
    /// stock, and construction binds it below fill 1e-3. The fall reaches that kink after about
    /// 1,500 cycles, past the 64 followed one at a time and between two points the doubling
    /// checks (1,088 and 2,112 cycles). Before the stock floor (ADR 0093, amendment of
    /// 2026-10-30) the kink was the third user's own stock covering its need below fill 1e-3.
    fn slow_fall_province() -> Province {
        parts(
            vec![1.0, 1.0, 1.0],
            vec![[0.0, 0.0, 0.5], [0.0, 0.50151, 0.0], [0.001, 0.001, 0.0]],
            vec![[0.0; 3], [0.0; 3], [1e-6, 0.0, 0.0]],
            [None, Some(0), Some(1)],
            [0.0, 0.5, 0.5],
        )
    }

    /// `Jump::Ahead` ends after the last whole cycle on the cycle's pieces: one more cycle from
    /// there leaves them, and the next pass crosses the kink. Ending at the doubling's last
    /// check, about 400 cycles short, it took 7 passes.
    #[test]
    fn a_jump_ahead_ends_after_the_last_whole_cycle_on_the_pieces() {
        let p = slow_fall_province();
        let mut w = Work::default();
        let mut f = [1.0; 3];
        let mut cut = || pass(&p, &mut f, &mut w).expect("a pass that cuts");
        let cycle = [cut(), cut()];
        let cycle = &cycle[1..];
        let mut budget = CYCLE_BUDGET;
        let Some(Jump::Ahead(h, _)) = jump(&p, cycle, &f, &mut budget, &mut w) else {
            panic!("no jump ahead from {f:?}");
        };
        let kink = 1e-6 / 0.001;
        assert!(h[1] > kink, "{h:?} past the kink");
        assert!(
            follow(&p, cycle, &h, 0.0, &mut w).is_none(),
            "a whole cycle from {h:?} stays on the pieces"
        );
        // the pass from F = 1 (every good short, utilities cut to 0), one more on the cycle's
        // pieces so that its map repeats, a jump to the kink, the pass across it, a jump to the
        // limit and its confirming pass, and the pass that changes nothing (4 before the floor,
        // where the third good was never cut)
        let out = fills(&p);
        assert_eq!(
            (out.fills.as_slice(), out.passes),
            (&[0.0; 3][..], 5),
            "{out:?}"
        );
    }

    /// The stock floor (ADR 0093, amendment of 2026-10-30): good 7's producer (0) makes
    /// nothing. User 1 holds two months of every local input, user 2 half its need of good 7,
    /// user 3 none; 8 and 9 come from producers 4 and 5 with no local inputs. Good 7's fill is 0:
    /// user 1 runs at its cap, user 2 on its stock at half, user 3 not at all, and nobody draws
    /// good 7 from output.
    #[test]
    fn stock_is_a_floor_under_the_fill() {
        let c = 0.1;
        let p = parts(
            vec![0.0, 10.0, 10.0, 10.0, 100.0, 100.0],
            vec![
                [0.0, c, c],
                [c, c, c],
                [c, 0.0, 0.0],
                [c, c, 0.0],
                [0.0; 3],
                [0.0; 3],
            ],
            vec![
                [0.0; 3],
                [2.0, 2.0, 2.0],
                [0.5, 0.0, 0.0],
                [0.0; 3],
                [0.0; 3],
                [0.0; 3],
            ],
            [Some(0), Some(4), Some(5)],
            [0.0; 3],
        );
        let out = fills(&p);
        assert_eq!(out.fills, [0.0, 1.0, 1.0], "{out:?}");
        let mut y = Vec::new();
        p.outputs(&out.fills, &mut y);
        assert_eq!(y, [0.0, 10.0, 5.0, 0.0, 100.0, 100.0]);
        let (mut users, mut draws) = (Vec::new(), Vec::new());
        let rest = p.users(0, &out.fills, &y, &mut users);
        draws.resize(users.len(), 0.0);
        split(rest, &users, &mut draws);
        assert_eq!(rest, 0.0);
        assert!(draws.iter().all(|&d| d == 0.0), "{draws:?}");
    }

    /// S24 nests Leontief (ADR 0580): binding weights of 1 leave every level floor the stock
    /// floor itself, so the chain's fills, passes and outputs are those without weights, bit
    /// for bit.
    #[test]
    fn weights_of_one_leave_the_chain_as_under_leontief() {
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for p in [slow_fall_province(), partial_binding_province()] {
            let n = p.cap.len() * p.n_local();
            let q = p
                .clone()
                .with_phi(Rows::from_flat(vec![1.0; n], p.n_local()));
            assert_eq!(
                bits(&q.weights.as_ref().expect("weights").levels),
                bits(&p.floors)
            );
            let (a, b) = (fills(&p), fills(&q));
            assert_eq!((bits(&a.fills), a.passes), (bits(&b.fills), b.passes));
            let (mut ya, mut yb) = (Vec::new(), Vec::new());
            p.outputs(&a.fills, &mut ya);
            q.outputs(&b.fills, &mut yb);
            assert_eq!(bits(&ya), bits(&yb));
        }
    }

    /// Goods 7 and 8: 0 makes good 7 and makes nothing; 1 makes good 8 from good 7 and holds
    /// none; 2 uses good 8.
    fn partial_binding_province() -> Province {
        let c = 0.1;
        parts(
            vec![0.0, 10.0, 100.0],
            vec![[0.0; 2], [c, 0.0], [0.0, c]],
            vec![[0.0; 2]; 3],
            [Some(0), Some(1)],
            [0.0; 2],
        )
    }

    /// A local input binds partly under S24 (ADR 0579, #1024): where good 7 binds 1 by half,
    /// its level floor is 1 - 0.5 (1 - 0) = 0.5, so with good 7's fill 0 it makes half its cap
    /// of good 8 (none under Leontief), draws no good 7, and 2 runs on that: good 8's fill is
    /// 5 / 10.
    #[test]
    fn a_local_input_binds_by_its_weight() {
        let p = partial_binding_province();
        let leontief = fills(&p);
        assert_eq!(leontief.fills, [0.0, 0.0], "{leontief:?}");
        let p = p.with_phi(Rows::from_rows(
            2,
            [[1.0, 1.0], [0.5, 1.0], [1.0, 1.0]].iter(),
        ));
        let out = fills(&p);
        assert_eq!(out.fills, [0.0, 0.5], "{out:?}");
        let mut y = Vec::new();
        p.outputs(&out.fills, &mut y);
        assert_eq!(y, [0.0, 5.0, 50.0]);
        let (mut users, mut draws) = (Vec::new(), Vec::new());
        let rest = p.users(0, &out.fills, &y, &mut users);
        draws.resize(users.len(), 0.0);
        split(rest, &users, &mut draws);
        assert!(draws.iter().all(|&d| d == 0.0), "{draws:?}");
        let rest = p.users(1, &out.fills, &y, &mut users);
        draws.resize(users.len(), 0.0);
        split(rest, &users, &mut draws);
        assert_eq!(draws.iter().sum::<f64>(), 5.0, "{draws:?}");
    }

    /// The stop refuses a fixed point off its pass's pieces (ADR 0093, bounded work): a two-good
    /// cycle of gain 1 - 1e-13 (0 makes good 7 from good 8, 1 good 8 from good 7, 2 uses good
    /// 7) and a small user 3 of goods 7 and 8 with floors s_8 = 0.1 < s_7 = 0.46, good 8 binding
    /// it. Its deficit of good 7 through good 8, (s_8 - s_7) + (1 - s_8) F_8, is the only
    /// constant of the cycle's map, which puts the fixed point at F_8 = 0.3, below the user's
    /// cover point (s_7 - s_8) / (1 - s_8) = 0.4. The first pass cuts good 8 to 0.625; the second
    /// falls by rounding alone, so the passes stop. Below the cover point the user's stock covers
    /// its need and the constant is gone: the cycle has no fixed point there but 0, and the passes
    /// from f never reach F_8 = 0.3. The user is small enough (A = 8.3e-14) that the confirming
    /// pass returns that point to 1e-12 nonetheless, so only the deficit's sign in `on_piece`
    /// (the user covered there) keeps the stop at f.
    #[test]
    fn the_stop_refuses_a_fixed_point_past_a_cover_point() {
        let eps = 1e-13;
        let (s7, s8) = (0.46, 0.1);
        let a7 = 0.3 * eps / (s7 - s8);
        let a8 = 1e-13;
        let d = 1.0 - a7 * (1.0 - s8);
        let b = 0.5 + a8 * (1.0 - s8);
        let cap1 = (1.0 - eps) * b / 1.6;
        let p = parts(
            vec![1.0, cap1, 1.0, 1.0],
            vec![
                [0.0, 0.5, 0.0],
                [1.0, 0.0, 0.0],
                [d / 1.6 - cap1, 0.0, 0.0],
                [a7, a8, 0.0],
            ],
            vec![[0.0; 3], [0.0; 3], [0.0; 3], [s7 * a7, s8 * a8, 0.0]],
            [Some(0), Some(1), None],
            [0.0; 3],
        );
        let cover = (s7 - s8) / (1.0 - s8);
        // the second pass's fixed point, off its pieces
        let mut w = Work::default();
        let mut f = [1.0; 3];
        pass(&p, &mut f, &mut w);
        let start = f;
        let last = pass(&p, &mut f, &mut w).expect("a pass that cuts");
        assert!(
            f[1] < start[1] && !resolvable(start[1], f[1]),
            "{start:?} {f:?}"
        );
        let fp = fixed_point(std::slice::from_ref(&last), &f).expect("a fixed point");
        assert!(fp.limit && fp.g[1] < cover, "{:?}", fp.g);
        assert!(!on_pieces(&p, &last, &fp.g, &mut w), "{:?}", fp.g);
        let out = fills(&p);
        assert!(out.fills[1] > cover, "{out:?}");
        assert!((out.fills[1] - 0.625).abs() < 1e-9, "{out:?}");
        let mut y = Vec::new();
        p.outputs(&out.fills, &mut y);
        for j in 0..3 {
            let (uncovered, rest) = p.balance(j, &out.fills, &y, &mut w.other);
            assert!(
                uncovered <= rest + FIT * (uncovered + rest),
                "good {j}: {out:?}"
            );
        }
    }

    /// Bounded descent from a fill far above where the good fits: the captured province's good 8
    /// at fills [0.9776, 1, 1], its producer without capacity (R = 0). Before the stock floor the
    /// closed form put the root at 1 on a flat piece and the descent had to cross it; under the
    /// floor (ADR 0093, amendment of 2026-10-30) the step's root is exact to a few units, so the
    /// descent is called here from 1 directly.
    #[test]
    fn a_root_above_a_flat_piece_descends_in_bounded_work() {
        let p = flat_piece_province();
        let mut w = Work::default();
        let mut f = [0.9776130665525171, 1.0, 1.0];
        w.balance(&p, 1, &f);
        let x = descend(&p, 1, &mut f, 1.0, &mut w);
        let fits_at = |x: f64| {
            let mut g = f;
            g[1] = x;
            let mut y = Vec::new();
            p.outputs(&g, &mut y);
            let (uncovered, rest) = p.balance(1, &g, &y, &mut Vec::new());
            uncovered <= rest
        };
        // the largest f64 at most 1 at which good 8 fits, far below 1
        assert!(x < 0.99 && fits_at(x) && !fits_at(x.next_up()), "{x}");
        // DESCENT steps and the check after them, then at most 64 bisections; one unit at a time
        // took about 2e14
        assert!(
            w.descent <= DESCENT + 1 + 64,
            "{} fits evaluated",
            w.descent
        );
        let out = fills(&p);
        assert!(out.passes <= PASS_CAP, "{out:?}");
    }

    /// [`fill_tangents`] against central differences of [`fills`] in each capped output and
    /// each nonzero stock of a province with local goods 0 and 1, both made with no own use.
    fn check_fill_tangents(cap: Vec<f64>, coef: Vec<[f64; 2]>, stock: Vec<[f64; 2]>) {
        let build = |cap: &[f64], stock: &[[f64; 2]]| {
            parts(
                cap.to_vec(),
                coef.clone(),
                stock.to_vec(),
                [Some(0), Some(1)],
                [0.0, 0.0],
            )
        };
        let p = build(&cap, &stock);
        let f = fills(&p).fills;
        assert!(f.iter().all(|&x| x > 0.0 && x < 1.0), "{f:?}");
        let n = cap.len();
        for which in 0..3 * n {
            fn slot<'a>(which: usize, c: &'a mut [f64], s: &'a mut [[f64; 2]]) -> &'a mut f64 {
                let n = c.len();
                if which < n {
                    &mut c[which]
                } else {
                    &mut s[(which - n) / 2][(which - n) % 2]
                }
            }
            let x = *slot(which, &mut cap.clone(), &mut stock.clone());
            if x == 0.0 {
                continue;
            }
            let bumped = |h: f64| {
                let (mut c, mut s) = (cap.clone(), stock.clone());
                *slot(which, &mut c, &mut s) += h;
                fills(&build(&c, &s)).fills
            };
            let h = 1e-6 * x;
            let (up, dn) = (bumped(h), bumped(-h));
            let seed =
                |v: f64, at: bool| -> Dual<1> { if at { Dual::var(v, 0) } else { Dual::cst(v) } };
            let cap_d = cap
                .iter()
                .enumerate()
                .map(|(u, &v)| seed(v, u == which))
                .collect();
            let stock_d = stock
                .iter()
                .enumerate()
                .flat_map(|(u, r)| r.iter().enumerate().map(move |(j, &v)| (u, j, v)))
                .map(|(u, j, v)| seed(v, which >= n && which - n == 2 * u + j))
                .collect();
            let pt = Province::from_parts(
                cap_d,
                Rows::from_rows(2, coef.iter().map(|r| r.as_slice())),
                Rows::from_flat(stock_d, 2),
                vec![Some(0), Some(1)],
                vec![0.0, 0.0],
            );
            let ft = fill_tangents(&p, &pt, &f);
            for j in 0..2 {
                let fd = (up[j] - dn[j]) / (2.0 * h);
                assert_eq!(ft[j].v.to_bits(), f[j].to_bits());
                assert!(
                    (ft[j].d[0] - fd).abs() <= 1e-6 * (1.0 + fd.abs()),
                    "input {which} good {j}: dual {} fd {fd}",
                    ft[j].d[0]
                );
            }
        }
    }

    /// Both goods bind tight: good 1's producer uses good 0, so good 1's fill moves with good
    /// 0's, and each good has a user of its own.
    #[test]
    fn fill_tangents_match_central_differences() {
        check_fill_tangents(
            vec![10.0, 8.0, 30.0, 30.0],
            vec![[0.0, 0.0], [0.3, 0.0], [0.5, 0.0], [0.0, 0.4]],
            vec![[0.0, 0.0], [0.4, 0.0], [2.0, 0.0], [0.0, 1.0]],
        );
    }

    /// Each producer uses the other's good and a third enterprise uses both: good 0's fill stops
    /// at 0.398 with output to spare once good 1's fill falls below it, so its tangents are
    /// those of the step that set it, carried along the passes (#854).
    #[test]
    fn fill_tangents_follow_a_fill_frozen_above_its_balance() {
        check_fill_tangents(
            vec![10.0, 8.0, 30.0],
            vec![[0.0, 0.2], [0.3, 0.0], [0.5, 0.4]],
            vec![[0.0, 0.5], [0.4, 0.0], [2.0, 1.0]],
        );
    }
}
