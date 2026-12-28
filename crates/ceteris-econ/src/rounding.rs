//! Integer moves that carry their margins (RFC 0562, `specs/pop/SPEC.md`, Migration): the
//! carried split of an integer total over weighted entries (ADR 0929), the carried total of a
//! group of members shared over them by that split (RFC 0563, ADRs 0934 to 0938) and the
//! unbiased controlled rounding of a table to integer margins (ADR 0930). Migration (system
//! 227), its capped admissions (ADR 0931) and settlement (system 229, ADR 0932) share them; an
//! origin province's departures are one carried total over its cells (ADR 0937), and a
//! settlement class departs with `pop::carried` and a carry of its own (ADR 0932).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use ceteris_core::rng::Stream;

/// An integer uniform on `[0, n)`, exactly, by rejection on [`Stream::next_u64`] (ADR 0930):
/// draws above the largest multiple of `n` are refused and drawn again. `n` must be positive.
pub fn below(stream: &mut Stream, n: u64) -> u64 {
    assert!(n > 0, "a uniform integer below zero");
    let limit = u64::MAX - u64::MAX % n;
    loop {
        let x = stream.next_u64();
        if x < limit {
            return x % n;
        }
    }
}

/// The carried split of ADR 0929: `total` integer persons over the entries of `weight` (summing
/// to one), `exact` their exact total, `carry` each entry's exact cumulative flow less its
/// integer cumulative flow. With `R` the carries' sum, the targets `total w_d + r_d - R w_d`
/// sum to `total`; each entry takes its target's floor, none below zero and none above its
/// `cap`, then the units left go one at a time to the largest residual among entries below
/// their cap, and any surplus comes back one at a time from the smallest residual among entries
/// with a positive allocation, ties to the lowest index. Each carry then becomes
/// `r_d + exact w_d - C_d`. The caps, where given, must sum to at least `total`.
///
/// So `|r_d - R w_d| < 1` after the split whenever the targets below zero sum to more than -1.
/// Without a cap that binds, and with `|R| <= g` from a zero start, it is always within `(1 + g)
/// (H_n - 1) + g (H_(n-1) + 1)` above and `1 + 2 g` below, `H_n = 1 + 1/2 + ... + 1/n` over the `n`
/// entries, however long the run (ADR 0964): the units go one at a time to the largest residual.
///
/// The carries' absolute values must sum to at most [`CARRY_LIMIT`], as a decode holds them;
/// a target of `total` or more takes `total` before it is converted to persons (#1745).
pub fn carried_split(
    total: u64,
    exact: f64,
    weight: &[f64],
    cap: Option<&[u64]>,
    carry: &mut [f64],
    out: &mut [u64],
) {
    carried_split_with(
        total,
        exact,
        weight,
        cap,
        carry,
        out,
        &mut Targets::default(),
    );
}

/// An entry of a split and its residual, its target less what it has: the next unit goes to the
/// greatest, the larger residual and on a tie the lower index.
#[derive(Clone, Copy, Debug)]
struct Residual {
    left: f64,
    entry: usize,
}

impl Ord for Residual {
    fn cmp(&self, other: &Self) -> Ordering {
        self.left
            .total_cmp(&other.left)
            .then(other.entry.cmp(&self.entry))
    }
}

impl PartialOrd for Residual {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Residual {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Residual {}

/// The targets of a split and the heap its units are given from, kept between calls so that a
/// split allocates nothing (#1745).
#[derive(Clone, Debug, Default)]
pub struct Targets {
    /// Each entry's target `U w_i + k_i - R w_i`.
    pub target: Vec<f64>,
    heap: Vec<Residual>,
}

/// Whether `units` units go to as many different entries of `open`, one each, which `open` is then
/// cut to: the greatest `units` entries, each with a residual after its unit, `next` (`None` at
/// its cap), below the last of them. Without the order that a heap would find them in, which a
/// group of thousands of cells pays for every month (#1944).
fn one_each(
    open: &mut Vec<Residual>,
    units: u128,
    next: impl Fn(&Residual) -> Option<Residual>,
) -> bool {
    let Some(last) = usize::try_from(units)
        .ok()
        .filter(|&u| u <= open.len())
        .and_then(|u| u.checked_sub(1))
    else {
        return false;
    };
    let (_, &mut least, _) = open.select_nth_unstable_by(last, |a, b| b.cmp(a));
    let alone = (open[..=last].iter().filter_map(next)).all(|r| r < least);
    if alone {
        open.truncate(last + 1);
    }
    alone
}

/// [`carried_split`] with its buffers in `scratch`, kept between calls (#1745): the same
/// arithmetic in the same order, so the same split and carries bit for bit. The units left after
/// the floors go to the largest residuals at once where no entry gets two ([`one_each`]), and
/// come from a heap elsewhere: a unit changes the residual of its own entry alone, so each is
/// the one a scan of every entry would pick (#1755).
pub fn carried_split_with(
    total: u64,
    exact: f64,
    weight: &[f64],
    cap: Option<&[u64]>,
    carry: &mut [f64],
    out: &mut [u64],
    scratch: &mut Targets,
) {
    let n = weight.len();
    assert!(
        carry.len() == n && out.len() == n && cap.is_none_or(|c| c.len() == n),
        "one weight, carry, cap and allocation per entry"
    );
    let big_r: f64 = carry.iter().sum();
    let Targets { target, heap } = scratch;
    target.clear();
    target.extend((0..n).map(|d| total as f64 * weight[d] + carry[d] - big_r * weight[d]));
    let target = &target[..];
    assert!(
        target.iter().all(|t| t.is_finite()),
        "a split target is not finite: {target:?}"
    );
    let cap_of = |d: usize| cap.map_or(u64::MAX, |c| c[d]);
    let mut given = 0u128;
    for d in 0..n {
        out[d] = if target[d] <= 0.0 {
            0
        } else {
            // No entry ends above `total`, and a unit above it is always given back (each
            // entry's own lower units outrank it), so the floor stops there: the same split,
            // with the surplus loop bounded by `n * total` whatever a carry holds (#1732). A
            // floor beyond `u64`, from a carry of any finite size, saturates rather than
            // halting (#1745); it is held to `total` as an integer, since `total as f64` can
            // round below `total` and a float comparison would then give it units above its
            // floor.
            let floor = libm::floor(target[d]);
            let whole = if floor >= 2f64.powi(64) {
                u64::MAX
            } else {
                crate::pop::persons(floor)
            };
            whole.min(cap_of(d)).min(total)
        };
        given += u128::from(out[d]);
    }
    // the units short go one at a time to the largest residual, the units over come back from
    // the smallest: the largest of the residuals' negatives
    let key = |d: usize, has: u64, sign: f64| Residual {
        left: sign * (target[d] - has as f64),
        entry: d,
    };
    heap.clear();
    if given < u128::from(total) {
        heap.extend(
            (0..n)
                .filter(|&d| out[d] < cap_of(d))
                .map(|d| key(d, out[d], 1.0)),
        );
        if one_each(heap, u128::from(total) - given, |r| {
            (out[r.entry] + 1 < cap_of(r.entry)).then(|| key(r.entry, out[r.entry] + 1, 1.0))
        }) {
            for r in heap.iter() {
                out[r.entry] += 1;
            }
            given = u128::from(total);
            heap.clear();
        }
        let mut open = BinaryHeap::from(std::mem::take(heap));
        while given < u128::from(total) {
            let d = open.pop().expect("the caps hold the total").entry;
            out[d] += 1;
            given += 1;
            if out[d] < cap_of(d) {
                open.push(key(d, out[d], 1.0));
            }
        }
        *heap = open.into_vec();
    } else if given > u128::from(total) {
        heap.extend((0..n).filter(|&d| out[d] > 0).map(|d| key(d, out[d], -1.0)));
        let mut held = BinaryHeap::from(std::mem::take(heap));
        while given > u128::from(total) {
            let d = held
                .pop()
                .expect("a surplus has a positive allocation to come from")
                .entry;
            out[d] -= 1;
            given -= 1;
            if out[d] > 0 {
                held.push(key(d, out[d], -1.0));
            }
        }
        *heap = held.into_vec();
    }
    for d in 0..n {
        carry[d] += exact * weight[d] - out[d] as f64;
    }
}

/// A carried total over a group of members (RFC 0563, ADRs 0934 to 0938; `specs/pop/SPEC.md`,
/// Equations, carried totals). Member `i` expects `expected[i]` this month, holds at most
/// `cap[i]` (no cap where `cap` is `None`) and carries `carry[i]`, its exact cumulative flow less
/// its integer cumulative flow, not clamped. With `E = sum_i expected[i]` and `R = sum_i
/// carry[i]` in member order, the group takes `U = min(sum_i cap[i], max(0, round(E + R)))`,
/// `round` half away from zero, and shares it over the members by [`carried_split`] with
/// weights `expected[i] / E`, each member capped, ties to the lowest index; each carry becomes
/// `carry[i] + E w_i - out[i]`. A group with `E = 0` takes nothing and keeps its carries.
/// `weight` is scratch. Returns `(U, E)`.
///
/// So the members' carries sum to `E + R - U`: within [-0.5, 0.5] while the cap does not bind,
/// and never pushed above its old value by the cap while `E` is at most the cap, so the group's
/// cumulative flow stays within one half of its exact flow from a zero start while `E` has
/// never exceeded the cap. A total's carry is that sum and is not stored (ADR 0938). The
/// carries' absolute values must sum to at most [`CARRY_LIMIT`] (#1745).
pub fn carried_total(
    expected: &[f64],
    cap: Option<&[u64]>,
    carry: &mut [f64],
    scratch: &mut Split,
    out: &mut [u64],
) -> (u64, f64) {
    let n = expected.len();
    assert!(
        carry.len() == n && out.len() == n && cap.is_none_or(|c| c.len() == n),
        "one expectation, carry, cap and allocation per member"
    );
    let exact: f64 = expected.iter().sum();
    let big_r: f64 = carry.iter().sum();
    let room = cap.map_or(u64::MAX, |c| {
        u64::try_from(c.iter().map(|&x| u128::from(x)).sum::<u128>()).unwrap_or(u64::MAX)
    });
    let total = if exact == 0.0 {
        0
    } else {
        crate::pop::carried(exact + big_r, room)
    };
    carried_share(total, expected, cap, carry, scratch, out);
    (total, exact)
}

/// A total already taken, shared over the members that expect it as [`carried_total`] shares its
/// own: the second step of a country's deaths, each (age group, sex)'s over its cells (ADR
/// 0955). Members expecting nothing in all take nothing and keep their carries; `total` is then
/// zero.
pub fn carried_share(
    total: u64,
    expected: &[f64],
    cap: Option<&[u64]>,
    carry: &mut [f64],
    scratch: &mut Split,
    out: &mut [u64],
) {
    let exact: f64 = expected.iter().sum();
    assert!(
        exact.is_finite() && expected.iter().all(|&e| e >= 0.0),
        "a member's expected flow is negative or not finite: {exact}"
    );
    if exact == 0.0 {
        assert_eq!(total, 0, "a total for members that expect nothing");
        out.fill(0);
        return;
    }
    let Split { weight, targets } = scratch;
    weight.clear();
    weight.extend(expected.iter().map(|&e| e / exact));
    carried_split_with(total, exact, weight, cap, carry, out, targets);
}

/// The start of a run's carries for the members at `at` of the carry column `carry`, group
/// `group` of its kind (ADR 0956): the midpoints `(rank + 0.5) / m - 0.5` of [-0.5, 0.5], which
/// sum to zero, `rank` a member's place by the phase `frac((j + 1) a1 + (group + 1) a2)`, `j` its
/// place in `at`, ties to the lower `j`. `a1` and `a2`, the reciprocal and the squared
/// reciprocal of the real root of `x^3 = x + 1`, spread the phases evenly over the members of a
/// group and, for one member's place, over the groups (Roberts 2018).
pub fn spread_start(at: &[usize], group: usize, carry: &mut [f64]) {
    const A1: f64 = 0.754_877_666_246_692_7;
    const A2: f64 = 0.569_840_290_998_053_3;
    let mut order: Vec<(f64, usize)> = at
        .iter()
        .enumerate()
        .map(|(j, &i)| {
            let x = (j + 1) as f64 * A1 + (group + 1) as f64 * A2;
            (x - libm::floor(x), i)
        })
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let m = order.len() as f64;
    for (rank, &(_, i)) in order.iter().enumerate() {
        carry[i] = (rank as f64 + 0.5) / m - 0.5;
    }
}

/// The weights and targets of a [`carried_total`], kept between calls so that a group's
/// split allocates nothing (#1745).
#[derive(Clone, Debug, Default)]
pub struct Split {
    /// Each member's weight `expected[i] / E`.
    pub weight: Vec<f64>,
    /// The split's targets and heap.
    pub targets: Targets,
}

/// The largest sum of a carry column's absolute values a decode accepts (#1745), `f64::MAX /
/// 4`. Every group a carried total or split sums is part of one column, so with `S` its sum of
/// `|r_d|`, `|R| <= S`, each target `U w_d + r_d - R w_d` is within `2 S + U` of zero and each
/// new carry within `S + e + U`, finite while `U` and `e` are person counts; a target beyond
/// `u64` is held to `U` before it is converted (see [`carried_split`]). A month moves a
/// column's sum by at most its exact and integer flows, under `2^90` persons (`2^64` in each of
/// fewer than `2^25` entries), so a run from zero carries reaches the limit only after more
/// than `10^280` months: the bound refuses no snapshot a run writes, and ADR 0938's carries
/// stay unclamped.
pub const CARRY_LIMIT: f64 = f64::MAX / 4.0;

/// No entry: the end of a list of fractional entries.
const NONE: u32 = u32::MAX;

/// The fractional entries of a `m x k` table, per row in ascending column order and per column
/// in ascending row order: each list's first, and per entry (row-major) the next and previous,
/// [`NONE`] at the ends. An entry leaves both its lists when it becomes whole, so the walk's
/// next step is a list's first or second.
#[derive(Clone, Debug, Default)]
struct Lists {
    row_head: Vec<u32>,
    /// Columns, per entry.
    row_next: Vec<u32>,
    row_prev: Vec<u32>,
    col_head: Vec<u32>,
    /// Rows, per entry.
    col_next: Vec<u32>,
    col_prev: Vec<u32>,
}

impl Lists {
    /// Empty lists for a `m x k` table. The links of whole entries are never read, so they are
    /// left as they were.
    fn reset(&mut self, m: usize, k: usize) {
        for v in [
            &mut self.row_next,
            &mut self.row_prev,
            &mut self.col_next,
            &mut self.col_prev,
        ] {
            if v.len() < m * k {
                v.resize(m * k, NONE);
            }
        }
        self.row_head.clear();
        self.row_head.resize(m, NONE);
        self.col_head.clear();
        self.col_head.resize(k, NONE);
    }

    /// Row `r`'s first fractional column other than `skip`.
    fn in_row(&self, r: usize, k: usize, skip: usize) -> Option<usize> {
        let mut d = self.row_head[r];
        if d != NONE && d as usize == skip {
            d = self.row_next[r * k + d as usize];
        }
        (d != NONE).then_some(d as usize)
    }

    /// Column `d`'s first fractional row other than `skip`.
    fn in_col(&self, d: usize, k: usize, skip: usize) -> Option<usize> {
        let mut r = self.col_head[d];
        if r != NONE && r as usize == skip {
            r = self.col_next[r as usize * k + d];
        }
        (r != NONE).then_some(r as usize)
    }

    /// Entry `(r, d)` made whole: out of its row's and its column's lists.
    fn unlink(&mut self, r: usize, d: usize, k: usize) {
        let e = r * k + d;
        let (pv, nx) = (self.row_prev[e], self.row_next[e]);
        if pv == NONE {
            self.row_head[r] = nx;
        } else {
            self.row_next[r * k + pv as usize] = nx;
        }
        if nx != NONE {
            self.row_prev[r * k + nx as usize] = pv;
        }
        let (pv, nx) = (self.col_prev[e], self.col_next[e]);
        if pv == NONE {
            self.col_head[d] = nx;
        } else {
            self.col_next[pv as usize * k + d] = nx;
        }
        if nx != NONE {
            self.col_prev[nx as usize * k + d] = pv;
        }
    }
}

/// Unbiased controlled rounding of a table with integer margins (ADR 0930; Cox 1987; dependent
/// rounding on the bipartite graph, Gandhi, Khuller, Parthasarathy and Srinivasan 2006). The
/// buffers are kept between calls.
#[derive(Clone, Debug, Default)]
pub struct Controlled {
    /// Each entry's fraction `f` of `x_cd = floor + f / U`, row-major.
    frac: Vec<u64>,
    lists: Lists,
    /// The walk: rows `0..m`, then columns `m..m + k`.
    path: Vec<usize>,
    /// Each vertex's place on the walk, `usize::MAX` off it.
    pos: Vec<usize>,
    /// The walk's entries, row-major: entry `i` joins its vertices `i` and `i + 1`.
    edges: Vec<usize>,
}

impl Controlled {
    /// Rounds `x_cd = rows_c cols_d / U` (`U` both margins' common total) into `out`, row-major,
    /// so that each entry is its floor or ceiling, both margins are exact and each entry's
    /// expectation is `x_cd`. Exact in integers: each entry is `floor + f / U`, `f` in
    /// `[0, U)`. While an entry is fractional, a cycle of fractional entries is walked from the
    /// lowest-index row with one, each step to the lowest-index fractional entry other than the
    /// one just used (every row and column with a fractional entry has a second), and around it
    /// `alpha` is added to and subtracted from the entries in turn, or `beta` the other way,
    /// `alpha` and `beta` the largest moves keeping every entry within its floor and ceiling.
    /// `up(alpha, beta)` chooses the first and must be true with probability
    /// `beta / (alpha + beta)`. Every step keeps each entry's expectation and both margins and
    /// makes at least one entry whole. Returns the number of steps (one draw each).
    pub fn round(
        &mut self,
        rows: &[u64],
        cols: &[u64],
        out: &mut [u64],
        mut up: impl FnMut(u64, u64) -> bool,
    ) -> u64 {
        let (m, k) = (rows.len(), cols.len());
        assert_eq!(out.len(), m * k, "one entry per row and column");
        let u: u64 = rows.iter().sum();
        assert_eq!(u, cols.iter().sum::<u64>(), "both margins have one total");
        if u == 0 {
            out.fill(0);
            return 0;
        }
        assert!(m.max(k) < NONE as usize, "rows and columns fit u32");
        // every entry's fraction is written below
        let f = &mut self.frac;
        if f.len() < m * k {
            f.resize(m * k, 0);
        }
        let lists = &mut self.lists;
        lists.reset(m, k);
        // each column's last row so far, in the walk's buffer before the walk needs it
        let col_tail = &mut self.pos;
        col_tail.clear();
        col_tail.resize(k, usize::MAX);
        for (c, &row) in rows.iter().enumerate() {
            let mut row_tail = usize::MAX;
            for (d, &col) in cols.iter().enumerate() {
                let e = c * k + d;
                // the u64 product where it fits: the same floor and fraction as in u128
                let (whole, x) = match row.checked_mul(col) {
                    Some(p) => (p / u, p % u),
                    None => {
                        let (p, uu) = (u128::from(row) * u128::from(col), u128::from(u));
                        (
                            u64::try_from(p / uu).expect("an entry within its margins"),
                            u64::try_from(p % uu).expect("a fraction below the total"),
                        )
                    }
                };
                out[e] = whole;
                f[e] = x;
                if x == 0 {
                    continue;
                }
                if row_tail == usize::MAX {
                    lists.row_head[c] = d as u32;
                    lists.row_prev[e] = NONE;
                } else {
                    lists.row_next[c * k + row_tail] = d as u32;
                    lists.row_prev[e] = row_tail as u32;
                }
                row_tail = d;
                if col_tail[d] == usize::MAX {
                    lists.col_head[d] = c as u32;
                    lists.col_prev[e] = NONE;
                } else {
                    lists.col_next[col_tail[d] * k + d] = c as u32;
                    lists.col_prev[e] = col_tail[d] as u32;
                }
                col_tail[d] = c;
            }
            if row_tail != usize::MAX {
                lists.row_next[c * k + row_tail] = NONE;
            }
        }
        for (d, &c) in col_tail.iter().enumerate() {
            if c != usize::MAX {
                lists.col_next[c * k + d] = NONE;
            }
        }
        let (path, edges) = (&mut self.path, &mut self.edges);
        path.clear();
        edges.clear();
        self.pos.clear();
        self.pos.resize(m + k, usize::MAX);
        let pos = &mut self.pos;
        let mut start = 0usize;
        let mut steps = 0u64;
        loop {
            if path.is_empty() {
                while start < m && lists.row_head[start] == NONE {
                    start += 1;
                }
                if start == m {
                    break;
                }
                path.push(start);
                pos[start] = 0;
            }
            let top = path[path.len() - 1];
            let prev = if path.len() >= 2 {
                path[path.len() - 2]
            } else {
                usize::MAX
            };
            // the walk alternates rows and columns, so `prev` is a column after a row
            let next = if top < m {
                let d = lists.in_row(top, k, prev.wrapping_sub(m));
                d.map(|d| (m + d, top * k + d))
            } else {
                let d = top - m;
                lists.in_col(d, k, prev).map(|r| (r, r * k + d))
            };
            let Some((next, entry)) = next else {
                assert_eq!(
                    path.len(),
                    1,
                    "a fractional entry's row and column each have a second"
                );
                pos[top] = usize::MAX;
                path.clear();
                continue;
            };
            edges.push(entry);
            if pos[next] == usize::MAX {
                pos[next] = path.len();
                path.push(next);
                continue;
            }
            // the cycle from `next` round to `top` and back to `next`
            let p = pos[next];
            let cycle = &edges[p..];
            debug_assert!(cycle.len() % 2 == 0, "a cycle of a bipartite graph is even");
            let (mut alpha, mut beta) = (u64::MAX, u64::MAX);
            for &[a, b] in cycle.as_chunks::<2>().0 {
                let (x, y) = (f[a], f[b]);
                alpha = alpha.min(u - x).min(y);
                beta = beta.min(x).min(u - y);
            }
            // `alpha` onto the even entries and off the odd, or `beta` the other way
            let (delta, gain) = if up(alpha, beta) {
                (alpha, 0)
            } else {
                (beta, 1)
            };
            let mut first_whole = usize::MAX;
            for (i, &e) in cycle.iter().enumerate() {
                let whole = if i % 2 == gain {
                    f[e] += delta;
                    let whole = f[e] == u;
                    if whole {
                        f[e] = 0;
                        out[e] += 1;
                    }
                    whole
                } else {
                    f[e] -= delta;
                    f[e] == 0
                };
                if whole {
                    lists.unlink(e / k, e % k, k);
                    first_whole = first_whole.min(i);
                }
            }
            steps += 1;
            // the walk keeps its vertices up to the first entry made whole
            let keep = p + first_whole + 1;
            for &v in &path[keep..] {
                pos[v] = usize::MAX;
            }
            path.truncate(keep);
            edges.truncate(keep - 1);
        }
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::entity::{EntityId, Kind};
    use ceteris_core::rng::Seed;
    use ceteris_core::schedule::SystemId;
    use proptest::prelude::*;

    /// ADR 0937 for an origin of one cell: expecting `e` departures a month with carry `k`, it
    /// departs `min(N, max(0, round(e + k)))` and keeps `e + k` less those, not clamped.
    fn depart(e: f64, n: u64, k: &mut f64) -> u64 {
        let (mut weight, mut out, mut carry) = (Split::default(), [0u64], [*k]);
        let (r, _) = carried_total(&[e], Some(&[n]), &mut carry, &mut weight, &mut out);
        *k = carry[0];
        r
    }

    /// The review's example of PR #1727: a cell expecting 0.5 departures a month departs 1 and
    /// 0 in turn, and a destination's weight is 0.1 in the months with a departure and 0.9 in
    /// the others. Its exact flow is 30 over 120 months; carrying against the rounded
    /// departures gave it 6. Each entry's cumulative flow stays within `1 + |R| w_d` of its
    /// exact flow, `|r_d - R w_d| < 1` each month, `R` the cell's departure gap (ADRs 0937,
    /// 0929); so with constant weights.
    #[test]
    fn each_destination_total_follows_its_expectation() {
        for alternating in [true, false] {
            let (mut k, mut carry) = (0.0f64, [0.0f64; 2]);
            let (mut got, mut exact) = ([0u64; 2], [0.0f64; 2]);
            for month in 0..120 {
                let u = depart(0.5, 10, &mut k);
                let w = if alternating && u == 0 {
                    [0.9, 0.1]
                } else {
                    [0.1, 0.9]
                };
                let mut c = [0u64; 2];
                carried_split(u, 0.5, &w, None, &mut carry, &mut c);
                let big_r: f64 = carry.iter().sum();
                assert!((big_r - k).abs() < 1e-12, "R is the departure carry");
                for d in 0..2 {
                    got[d] += c[d];
                    exact[d] += 0.5 * w[d];
                    assert!(
                        (carry[d] - big_r * w[d]).abs() < 1.0,
                        "month {month} entry {d}"
                    );
                    let gap = (got[d] as f64 - exact[d]).abs();
                    assert!(gap < 1.0 + big_r.abs() * w[d], "month {month} entry {d}");
                    assert!((exact[d] - got[d] as f64 - carry[d]).abs() < 1e-9);
                }
            }
            let want = if alternating {
                [30.0, 30.0]
            } else {
                [6.0, 54.0]
            };
            assert_eq!(exact.map(libm::round), want);
            assert_eq!(got.map(|g| g as f64), want, "alternating {alternating}");
        }
    }

    /// The review's five-entry example of PR #1727: from zero carries, two persons over five
    /// equal weights, then two over `(0.0125, 0.0125, 0.325, 0.325, 0.325)`: the floors give
    /// three, and the surplus unit comes from an entry with one, never from an entry at zero.
    /// A corrupt carry of any size splits in bounded work, and the floors capped at the total
    /// give the split the uncapped floors would (#1732).
    #[test]
    fn a_huge_carry_splits_as_a_small_one_would() {
        let w = [0.5, 0.5];
        let (mut huge, mut out) = ([1e12, -1e12], [0u64; 2]);
        carried_split(3, 3.0, &w, None, &mut huge, &mut out);
        assert_eq!(out, [3, 0]);
        let (mut small, mut out2) = ([4.6, -4.6], [0u64; 2]);
        carried_split(3, 3.0, &w, None, &mut small, &mut out2);
        assert_eq!(out2, [3, 0]);
        // a total of zero gives nothing back from nowhere
        let (mut c, mut z) = ([2.4, -2.4], [9u64; 2]);
        carried_split(0, 0.0, &w, None, &mut c, &mut z);
        assert_eq!(z, [0, 0]);
    }

    /// #1745: a finite carry whose target lies beyond `u64` takes the total before it is
    /// converted to persons, the split a carry just past the total gives, rather than halting;
    /// a member capped at nobody still takes none. A carried total whose empty member carries
    /// 1e300 takes every person its cap allows, all from the member with persons.
    #[test]
    fn a_target_beyond_u64_takes_the_total() {
        let w = [0.5, 0.5];
        for k in [1e300, 2f64.powi(64), 4.0] {
            let (mut carry, mut out) = ([k, -k], [0u64; 2]);
            carried_split(3, 3.0, &w, None, &mut carry, &mut out);
            assert_eq!(out, [3, 0], "carry {k}");
            assert!(carry.iter().all(|r| r.is_finite()));
        }
        let (mut carry, mut out) = ([1e300, 0.0, 0.0], [0u64; 3]);
        carried_split(
            4,
            4.0,
            &[0.25, 0.25, 0.5],
            Some(&[0, 3, 4]),
            &mut carry,
            &mut out,
        );
        assert_eq!(out.iter().sum::<u64>(), 4);
        assert_eq!(out[0], 0, "a cap of nobody holds");
        let (mut s, mut out, mut carry) = (Split::default(), [0u64; 2], [1e300, 0.0]);
        let (u, e) = carried_total(&[0.0, 1.0], Some(&[0, 10]), &mut carry, &mut s, &mut out);
        assert_eq!((u, e, out), (10, 1.0, [0, 10]));
        assert_eq!(carry, [1e300, -9.0]);
        // A total above 2^53 converts to a float below it: the integer hold keeps the floor.
        let total = (1u64 << 53) + 1;
        let (mut carry, mut out, mut old) = ([0.0, 0.25, 0.0], [0u64; 3], [0u64; 3]);
        let mut carry_old = carry;
        carried_split(
            total,
            total as f64,
            &[1.0, 0.0, 0.0],
            None,
            &mut carry,
            &mut out,
        );
        split_before_1745(
            total,
            total as f64,
            &[1.0, 0.0, 0.0],
            None,
            &mut carry_old,
            &mut old,
        );
        assert_eq!(out, [1u64 << 53, 1, 0]);
        assert_eq!(
            (out, carry.map(f64::to_bits)),
            (old, carry_old.map(f64::to_bits))
        );
    }

    /// The carried split as it was before #1745, the targets in a fresh vector and every floor
    /// converted to persons before it is held to the total: the oracle the kept scratch and
    /// the held floor must match bit for bit wherever it did not halt.
    fn split_before_1745(
        total: u64,
        exact: f64,
        weight: &[f64],
        cap: Option<&[u64]>,
        carry: &mut [f64],
        out: &mut [u64],
    ) {
        let n = weight.len();
        let big_r: f64 = carry.iter().sum();
        let target: Vec<f64> = (0..n)
            .map(|d| total as f64 * weight[d] + carry[d] - big_r * weight[d])
            .collect();
        let cap_of = |d: usize| cap.map_or(u64::MAX, |c| c[d]);
        let mut given = 0u128;
        for d in 0..n {
            out[d] = if target[d] <= 0.0 {
                0
            } else {
                crate::pop::persons(libm::floor(target[d]))
                    .min(cap_of(d))
                    .min(total)
            };
            given += u128::from(out[d]);
        }
        let residual = |d: usize, out: &[u64]| target[d] - out[d] as f64;
        while given < u128::from(total) {
            let d = (0..n)
                .filter(|&d| out[d] < cap_of(d))
                .max_by(|&i, &j| {
                    residual(i, out)
                        .total_cmp(&residual(j, out))
                        .then(j.cmp(&i))
                })
                .unwrap();
            out[d] += 1;
            given += 1;
        }
        while given > u128::from(total) {
            let d = (0..n)
                .filter(|&d| out[d] > 0)
                .min_by(|&i, &j| {
                    residual(i, out)
                        .total_cmp(&residual(j, out))
                        .then(i.cmp(&j))
                })
                .unwrap();
            out[d] -= 1;
            given -= 1;
        }
        for d in 0..n {
            carry[d] += exact * weight[d] - out[d] as f64;
        }
    }

    proptest! {
        /// #1745: over months of carried totals of members of 0 to 40 persons, one scratch
        /// kept across groups of different sizes gives the allocations and carries, bit for
        /// bit, of a fresh one and of the split before #1745.
        #[test]
        fn the_kept_scratch_and_the_held_floor_change_no_split(
            groups in proptest::collection::vec(
                proptest::collection::vec((0u64..40, 0.0f64..0.6), 1..12),
                1..6,
            ),
        ) {
            let mut kept = Split::default();
            for (g, members) in groups.iter().enumerate() {
                let cap: Vec<u64> = members.iter().map(|m| m.0).collect();
                let expected: Vec<f64> = members.iter().map(|m| m.0 as f64 * m.1).collect();
                let n = cap.len();
                let (mut a, mut b, mut c) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
                for month in 0..24 {
                    let (mut oa, mut ob, mut oc) = (vec![0; n], vec![0; n], vec![0; n]);
                    let ra = carried_total(&expected, Some(&cap), &mut a, &mut kept, &mut oa);
                    let rb = carried_total(
                        &expected,
                        Some(&cap),
                        &mut b,
                        &mut Split::default(),
                        &mut ob,
                    );
                    let e: f64 = expected.iter().sum();
                    if e > 0.0 {
                        let r: f64 = c.iter().sum();
                        let u = crate::pop::carried(e + r, cap.iter().sum());
                        let w: Vec<f64> = expected.iter().map(|&x| x / e).collect();
                        split_before_1745(u, e, &w, Some(&cap), &mut c, &mut oc);
                    }
                    prop_assert_eq!((ra.0, ra.1.to_bits()), (rb.0, rb.1.to_bits()));
                    prop_assert_eq!(&oa, &ob, "group {} month {}", g, month);
                    prop_assert_eq!(&oa, &oc, "group {} month {}", g, month);
                    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                    prop_assert_eq!(bits(&a), bits(&b));
                    prop_assert_eq!(bits(&a), bits(&c));
                }
            }
        }
    }

    proptest! {
        /// #1755: the heap gives each unit left after the floors, and takes each one over, where
        /// the scan of every entry does, bit for bit, on weights and carries drawn from few
        /// values so that residuals tie, with and without caps, one scratch kept throughout.
        #[test]
        fn the_heap_picks_what_the_scan_picks(
            entries in proptest::collection::vec((0u32..4, -12i32..=12, 0u64..6), 1..40),
            total in 0u64..60,
            capped in any::<bool>(),
        ) {
            let sum = f64::from(entries.iter().map(|e| e.0).sum::<u32>()).max(1.0);
            let weight: Vec<f64> = entries.iter().map(|e| f64::from(e.0) / sum).collect();
            let carry: Vec<f64> = entries.iter().map(|e| f64::from(e.1) * 0.25).collect();
            let cap: Vec<u64> = entries.iter().map(|e| e.2).collect();
            let cap = capped.then_some(&cap[..]);
            let total = cap.map_or(total, |c| total.min(c.iter().sum()));
            let mut kept = Targets::default();
            let (mut a, mut b) = (carry.clone(), carry);
            for month in 0..6 {
                let exact = total as f64 + 0.25;
                let (mut oa, mut ob) = (vec![0; weight.len()], vec![0; weight.len()]);
                carried_split_with(total, exact, &weight, cap, &mut a, &mut oa, &mut kept);
                split_before_1745(total, exact, &weight, cap, &mut b, &mut ob);
                prop_assert_eq!(&oa, &ob, "month {}", month);
                let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                prop_assert_eq!(bits(&a), bits(&b));
            }
        }
    }

    /// The seconds of a split over the 41,184 cells of Great Britain on the CI pack, by the
    /// heap and by the scan it replaces, on the same state (#1755).
    #[test]
    #[ignore = "a timing: prints, asserts only that both give one split; run with --release"]
    fn a_country_sized_split_by_heap_and_by_scan() {
        let n = 41_184usize;
        let mut r = Seed(1).stream(0, SystemId(220), Kind(1), EntityId(0));
        let mut weight: Vec<f64> = (0..n).map(|_| below(&mut r, 1000) as f64).collect();
        let sum: f64 = weight.iter().sum();
        weight.iter_mut().for_each(|w| *w /= sum);
        let mut kept = Targets::default();
        let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
        let (mut heap, mut scan) = (0.0, 0.0);
        for _ in 0..3 {
            let (mut oa, mut ob) = (vec![0; n], vec![0; n]);
            let t = std::time::Instant::now();
            carried_split_with(50_000, 5e4, &weight, None, &mut a, &mut oa, &mut kept);
            heap += t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            split_before_1745(50_000, 5e4, &weight, None, &mut b, &mut ob);
            scan += t.elapsed().as_secs_f64();
            assert_eq!(oa, ob);
            assert_eq!(a, b);
        }
        println!(
            "{n} entries: {:.6} s by heap, {:.3} s by scan",
            heap / 3.0,
            scan / 3.0
        );
    }

    #[test]
    fn the_surplus_never_takes_from_an_entry_at_zero() {
        let mut carry = [0.0f64; 5];
        let mut c = [0u64; 5];
        carried_split(2, 2.0, &[0.2; 5], None, &mut carry, &mut c);
        assert_eq!(c, [1, 1, 0, 0, 0]);
        let w = [0.0125, 0.0125, 0.325, 0.325, 0.325];
        carried_split(2, 2.0, &w, None, &mut carry, &mut c);
        assert_eq!(c, [0, 0, 0, 1, 1]);
    }

    /// #1729: the review's eight-entry state of PR #1727, reached from zero carries, where the
    /// targets below zero sum to -1.21 with `U = e = 1` and `R = 0`. The rule leaves an entry
    /// beyond one. ADR 0964 bounds it by the number of entries: `H_n - 1` while `R` is zero,
    /// reached by spreading each month's unit over the entries not yet served, and `(1 + g)
    /// (H_n - 1) + g (H_(n-1) + 1)` for `|R| <= g`, here on random weights and flows; `1 + 2 g`
    /// below.
    #[test]
    fn the_split_stays_bounded_when_negative_targets_sum_below_minus_one() {
        let mut carry = [-0.50, 0.46, 0.14, 0.77, -0.19, -0.28, -0.34, -0.06];
        let w = [0.04, 0.55, 0.01, 0.28, 0.0, 0.03, 0.08, 0.01];
        let negative: f64 = (0..8).map(|d| w[d] + carry[d]).filter(|&t| t < 0.0).sum();
        assert!(negative <= -1.0, "targets below zero sum to {negative}");
        let mut c = [0u64; 8];
        carried_split(1, 1.0, &w, None, &mut carry, &mut c);
        assert_eq!(c.iter().sum::<u64>(), 1);
        let big_r: f64 = carry.iter().sum();
        assert!(carry.iter().all(|r| r.is_finite()));
        assert_eq!(c, [0, 0, 0, 1, 0, 0, 0, 0]);
        let harmonic = |n: usize| (1..=n).map(|i| 1.0 / i as f64).sum::<f64>();
        let worst = (0..8)
            .map(|d| (carry[d] - big_r * w[d]).abs())
            .fold(0.0, f64::max);
        assert!(worst > 1.0 && worst <= harmonic(8) - 1.0, "{worst}");

        for n in [2usize, 3, 8, 50, 200] {
            let (mut carry, mut c) = (vec![0.0; n], vec![0u64; n]);
            let mut unserved = vec![true; n];
            let mut most = 0.0f64;
            for _ in 0..5 * n {
                let left = unserved.iter().filter(|&&u| u).count();
                if left == 1 {
                    unserved.fill(true);
                }
                let left = if left == 1 { n } else { left };
                let w: Vec<f64> = unserved
                    .iter()
                    .map(|&u| if u { 1.0 / left as f64 } else { 0.0 })
                    .collect();
                carried_split(1, 1.0, &w, None, &mut carry, &mut c);
                for (u, &k) in unserved.iter_mut().zip(&c) {
                    *u &= k == 0;
                }
                most = carry.iter().fold(most, |m, &r| m.max(r));
                assert!(carry.iter().all(|&r| r > -1.0 - 1e-9));
            }
            let bound = harmonic(n) - 1.0;
            assert!(
                (most - bound).abs() < 1e-9,
                "{n} entries: {most} against {bound}"
            );
        }

        for n in [3usize, 20, 64] {
            let mut stream = Seed(1729).stream(0, SystemId(227), Kind(1), EntityId(n as u32));
            let (mut carry, mut c) = (vec![0.0; n], vec![0u64; n]);
            let bound = 1.5 * (harmonic(n) - 1.0) + 0.5 * (harmonic(n - 1) + 1.0);
            for month in 0..2_000 {
                let draw: Vec<f64> = (0..n)
                    .map(|_| [0.0, 0.0, 0.01, 1.0, 5.0][(stream.next_u64() % 5) as usize])
                    .collect();
                let sum: f64 = draw.iter().sum();
                if sum == 0.0 {
                    continue;
                }
                let w: Vec<f64> = draw.iter().map(|x| x / sum).collect();
                let exact = (stream.next_u64() % 40) as f64 / 10.0;
                let total = crate::pop::carried(exact + carry.iter().sum::<f64>(), u64::MAX);
                carried_split(total, exact, &w, None, &mut carry, &mut c);
                let big_r: f64 = carry.iter().sum();
                assert!(big_r.abs() <= 0.5 + 1e-9);
                for (r, w) in carry.iter().zip(&w) {
                    let x = r - big_r * w;
                    assert!(
                        x > -2.0 - 1e-9 && x <= bound + 1e-9,
                        "{n} month {month}: {x}"
                    );
                }
            }
        }
    }

    /// ADR 0929 under caps: no entry above its cap, the total exact, units only below a cap.
    #[test]
    fn a_capped_split_holds_every_cap() {
        let mut carry = [0.0f64; 3];
        let mut c = [0u64; 3];
        for _ in 0..50 {
            carried_split(
                4,
                4.0,
                &[0.7, 0.2, 0.1],
                Some(&[1, 3, 3]),
                &mut carry,
                &mut c,
            );
            assert_eq!(c.iter().sum::<u64>(), 4);
            assert!(c[0] <= 1 && c[1] <= 3 && c[2] <= 3);
        }
    }

    /// One month of a carried total read against its rule: the targets `U w_i + k_i - R w_i`
    /// before the split, whether those below zero sum to more than -1 and whether any member's
    /// target exceeds its cap, and after it the largest `|k_i - R w_i|`.
    struct Month {
        total: u64,
        exact: f64,
        negative: f64,
        capped: bool,
        deviation: f64,
    }

    fn month(expected: &[f64], cap: &[u64], carry: &mut [f64], out: &mut [u64]) -> Month {
        let e: f64 = expected.iter().sum();
        let r0: f64 = carry.iter().sum();
        let u = if e == 0.0 {
            0
        } else {
            crate::pop::carried(e + r0, cap.iter().sum())
        };
        let w: Vec<f64> = expected
            .iter()
            .map(|&x| if e == 0.0 { 0.0 } else { x / e })
            .collect();
        let target: Vec<f64> = (0..w.len())
            .map(|i| u as f64 * w[i] + carry[i] - r0 * w[i])
            .collect();
        let negative = target.iter().filter(|&&t| t < 0.0).sum();
        let capped = target.iter().zip(cap).any(|(&t, &c)| t > c as f64);
        let mut weight = Split::default();
        let (total, exact) = carried_total(expected, Some(cap), carry, &mut weight, out);
        assert_eq!(total, u, "the total is min(cap, max(0, round(E + R)))");
        assert_eq!(
            out.iter().sum::<u64>(),
            total,
            "the members share the total"
        );
        assert!(
            out.iter().zip(cap).all(|(o, c)| o <= c),
            "no member above its cap"
        );
        let r: f64 = carry.iter().sum();
        let deviation = (0..w.len())
            .map(|i| (carry[i] - r * w[i]).abs())
            .fold(0.0, f64::max);
        Month {
            total,
            exact,
            negative,
            capped,
            deviation,
        }
    }

    /// RFC 0563 D6 criterion 4 for a carried total (ADRs 0937, 0938): from a zero start, 1,000
    /// members each expecting 0.001 a month record their group's cumulative expectation within
    /// one half every month for 120 months, though no member alone expects one half; each
    /// member's carry stays within one of `R w_i` while the targets below zero sum to more than
    /// -1 and no member's cap binds, and the group's carry is the members' sum, within one half.
    /// Then members of 0 to 4 persons at 0.3 a month, where caps bind: the same total bound, the
    /// largest member deviation reported where a cap bound or the negative targets reached -1.
    #[test]
    fn a_carried_total_of_small_members_stays_within_one_half() {
        let cases: [(&str, Vec<u64>, f64); 2] = [
            ("1,000 members of 0.001", vec![1; 1000], 0.001),
            (
                "1,000 members of 0 to 4 persons at 0.3",
                (0..1000u64).map(|i| (i * 7 + i / 13) % 5).collect(),
                0.3,
            ),
        ];
        for (name, persons, rate) in cases {
            let n = persons.len();
            let expected: Vec<f64> = persons.iter().map(|&p| rate * p as f64).collect();
            let (mut carry, mut out) = (vec![0.0f64; n], vec![0u64; n]);
            let (mut got, mut want) = (0u64, 0.0f64);
            let (mut held, mut free) = (0.0f64, 0.0f64);
            let (mut capped, mut negative) = (0u32, 0u32);
            for t in 0..120 {
                let m = month(&expected, &persons, &mut carry, &mut out);
                got += m.total;
                want += m.exact;
                let gap = got as f64 - want;
                assert!(
                    gap.abs() <= 0.5 + 1e-9,
                    "{name} month {t}: {got} against {want}"
                );
                let r: f64 = carry.iter().sum();
                assert!(
                    (r + gap).abs() < 1e-9,
                    "{name}: the group's carry is the sum"
                );
                if m.negative > -1.0 && !m.capped {
                    assert!(m.deviation < 1.0, "{name} month {t}: {}", m.deviation);
                    held = held.max(m.deviation);
                } else {
                    free = free.max(m.deviation);
                    capped += u32::from(m.capped);
                    negative += u32::from(m.negative <= -1.0);
                }
            }
            println!(
                "{name}: {got} against {want:.3} over 120 months; largest |k_i - R w_i| {held:.4} \
                 while bounded, {free:.4} otherwise (a target above its cap in {capped} months, \
                 the negative targets at -1 or below in {negative})"
            );
        }
    }

    /// RFC 0563 D5's case: two members of 100 expecting 10 each, with caps 0 and 100, take 0
    /// and 20 and keep carries of 10 and -10: the group's carry is 0, a member's is not bounded
    /// where its cap binds (reported), and a group expecting nothing keeps its carries.
    #[test]
    fn a_binding_member_cap_leaves_the_total_bounded() {
        let (mut carry, mut out) = ([0.0f64; 2], [0u64; 2]);
        let m = month(&[10.0, 10.0], &[0, 100], &mut carry, &mut out);
        assert!(m.capped);
        assert_eq!((m.total, out), (20, [0, 20]));
        assert_eq!(carry, [10.0, -10.0]);
        println!(
            "D5's case: largest |k_i - R w_i| {} where a cap bound",
            m.deviation
        );
        let mut weight = Split::default();
        let kept = carry;
        let (u, e) = carried_total(
            &[0.0, 0.0],
            Some(&[5, 5]),
            &mut carry,
            &mut weight,
            &mut out,
        );
        assert_eq!((u, e, out, carry), (0, 0.0, [0, 0], kept));
    }

    /// `alpha` or `beta` from the Philox stream with probability `beta / (alpha + beta)`.
    fn philox(seed: u64, t: u32) -> impl FnMut(u64, u64) -> bool {
        let mut r = Seed(seed).stream(t, SystemId(227), Kind(1), EntityId(0));
        move |a, b| below(&mut r, a + b) < b
    }

    fn floor_or_ceiling(rows: &[u64], cols: &[u64], out: &[u64]) {
        let (m, k) = (rows.len(), cols.len());
        let u: u64 = rows.iter().sum();
        for c in 0..m {
            assert_eq!(
                (0..k).map(|d| out[c * k + d]).sum::<u64>(),
                rows[c],
                "row {c}"
            );
            for d in 0..k {
                let p = u128::from(rows[c]) * u128::from(cols[d]);
                let fl = (p / u128::from(u)) as u64;
                let x = out[c * k + d];
                assert!(
                    x == fl || (p % u128::from(u) != 0 && x == fl + 1),
                    "({c}, {d}) {x} is neither floor nor ceiling of {p} / {u}"
                );
            }
        }
        for d in 0..k {
            assert_eq!(
                (0..m).map(|c| out[c * k + d]).sum::<u64>(),
                cols[d],
                "col {d}"
            );
        }
    }

    proptest! {
        /// ADR 0930: on Philox draws every entry ends at its floor or ceiling of
        /// `R_c C_d / U`, with both margins exact.
        #[test]
        fn the_drawn_split_keeps_both_margins(
            rows in proptest::collection::vec(0u64..40, 1..12),
            k in 1usize..8,
            picks in proptest::collection::vec(0u64..1_000_000, 0..400),
            t in 0u32..1000,
        ) {
            let u: u64 = rows.iter().sum();
            let mut cols = vec![0u64; k];
            for i in 0..u {
                cols[(picks.get(i as usize).copied().unwrap_or(i) % k as u64) as usize] += 1;
            }
            let mut out = vec![0u64; rows.len() * k];
            Controlled::default().round(&rows, &cols, &mut out, philox(0x1725, t));
            if u > 0 {
                floor_or_ceiling(&rows, &cols, &out);
            } else {
                prop_assert!(out.iter().all(|&x| x == 0));
            }
        }
    }

    /// The walk as first built (PR #1731), before the lists of #1728: the oracle the faster walk
    /// must match draw for draw.
    fn first_walk(
        rows: &[u64],
        cols: &[u64],
        out: &mut [u64],
        mut up: impl FnMut(u64, u64) -> bool,
    ) -> u64 {
        let (mut col_start, mut col_rows) = (Vec::<usize>::new(), Vec::<u32>::new());
        let (mut cur, mut path, mut pos) = (Vec::<usize>::new(), Vec::new(), Vec::new());
        let (m, k) = (rows.len(), cols.len());
        assert_eq!(out.len(), m * k, "one entry per row and column");
        let u: u64 = rows.iter().sum();
        assert_eq!(u, cols.iter().sum::<u64>(), "both margins have one total");
        out.fill(0);
        if u == 0 {
            return 0;
        }
        let uu = u128::from(u);
        let mut frac = Vec::new();
        let f = &mut frac;
        f.clear();
        f.resize(m * k, 0);
        col_start.clear();
        col_start.resize(k + 1, 0);
        for c in 0..m {
            for d in 0..k {
                let p = u128::from(rows[c]) * u128::from(cols[d]);
                out[c * k + d] = u64::try_from(p / uu).expect("an entry within its margins");
                f[c * k + d] = u64::try_from(p % uu).expect("a fraction below the total");
                if f[c * k + d] > 0 {
                    col_start[d + 1] += 1;
                }
            }
        }
        for d in 0..k {
            col_start[d + 1] += col_start[d];
        }
        col_rows.clear();
        col_rows.resize(col_start[k], 0);
        cur.clear();
        cur.extend_from_slice(&col_start[..k]);
        for c in 0..m {
            for d in 0..k {
                if f[c * k + d] > 0 {
                    col_rows[cur[d]] = u32::try_from(c).expect("rows fit u32");
                    cur[d] += 1;
                }
            }
        }
        cur.copy_from_slice(&col_start[..k]);
        let path = &mut path;
        path.clear();
        pos.clear();
        pos.resize(m + k, usize::MAX);
        let pos = &mut pos;
        let mut start = 0usize;
        let mut steps = 0u64;
        loop {
            if path.is_empty() {
                while start < m && (0..k).all(|d| f[start * k + d] == 0) {
                    start += 1;
                }
                if start == m {
                    break;
                }
                path.push(start);
                pos[start] = 0;
            }
            let top = path[path.len() - 1];
            let prev = if path.len() >= 2 {
                path[path.len() - 2]
            } else {
                usize::MAX
            };
            let next = if top < m {
                (0..k)
                    .find(|&d| f[top * k + d] > 0 && m + d != prev)
                    .map(|d| m + d)
            } else {
                let d = top - m;
                let list = &col_rows[cur[d]..col_start[d + 1]];
                let dead = list
                    .iter()
                    .take_while(|&&c| f[c as usize * k + d] == 0)
                    .count();
                cur[d] += dead;
                list[dead..]
                    .iter()
                    .map(|&c| c as usize)
                    .find(|&c| f[c * k + d] > 0 && c != prev)
            };
            let Some(next) = next else {
                assert_eq!(
                    path.len(),
                    1,
                    "a fractional entry's row and column each have a second"
                );
                pos[top] = usize::MAX;
                path.clear();
                continue;
            };
            if pos[next] == usize::MAX {
                pos[next] = path.len();
                path.push(next);
                continue;
            }
            let p = pos[next];
            let len = path.len() - p;
            let edge = |i: usize| -> usize {
                let a = path[p + i];
                let b = if i + 1 == len {
                    path[p]
                } else {
                    path[p + i + 1]
                };
                let (r, c) = if a < m { (a, b - m) } else { (b, a - m) };
                r * k + c
            };
            let (mut alpha, mut beta) = (u64::MAX, u64::MAX);
            for i in 0..len {
                let x = f[edge(i)];
                if i % 2 == 0 {
                    alpha = alpha.min(u - x);
                    beta = beta.min(x);
                } else {
                    alpha = alpha.min(x);
                    beta = beta.min(u - x);
                }
            }
            let plus = up(alpha, beta);
            let delta = if plus { alpha } else { beta };
            let mut first_whole = usize::MAX;
            for i in 0..len {
                let e = edge(i);
                if (i % 2 == 0) == plus {
                    f[e] += delta;
                } else {
                    f[e] -= delta;
                }
                if f[e] == u {
                    f[e] = 0;
                    out[e] += 1;
                }
                if f[e] == 0 && first_whole == usize::MAX {
                    first_whole = i;
                }
            }
            steps += 1;
            if first_whole + 1 < len {
                for &v in &path[p + first_whole + 1..] {
                    pos[v] = usize::MAX;
                }
                path.truncate(p + first_whole + 1);
            }
        }
        steps
    }

    proptest! {
        /// #1728: the walk on lists makes the same steps, draws and table as the first walk,
        /// on tables up to the CI pack's size, with margins whose products need u128 too.
        #[test]
        fn the_walk_matches_the_first_walk(
            rows in proptest::collection::vec(0u64..60, 1..40),
            k in 1usize..17,
            picks in proptest::collection::vec(0u64..1_000_000, 0..400),
            scale in prop_oneof![Just(1u64), Just(1u64 << 33)],
            t in 0u32..1000,
            shape in (0usize..40, 0usize..17),
        ) {
            let rows: Vec<u64> = rows.iter().map(|&r| r * scale).collect();
            let u: u64 = rows.iter().sum();
            let mut cols = vec![0u64; k];
            for i in 0..u / scale {
                cols[(picks.get(i as usize).copied().unwrap_or(i) % k as u64) as usize] += scale;
            }
            let (mut a, mut b) = (vec![0u64; rows.len() * k], vec![0u64; rows.len() * k]);
            let (mut da, mut db) = (Vec::new(), Vec::new());
            let (mut ra, mut rb) = (philox(0x1728, t), philox(0x1728, t));
            let mut cr = Controlled::default();
            // twice on one buffer, so the second table reads none of the first's links
            for _ in 0..2 {
                da.clear();
                db.clear();
                let sa = cr.round(&rows, &cols, &mut a, |x, y| {
                    da.push((x, y));
                    ra(x, y)
                });
                let sb = first_walk(&rows, &cols, &mut b, |x, y| {
                    db.push((x, y));
                    rb(x, y)
                });
                prop_assert_eq!(sa, sb);
                prop_assert_eq!(&da, &db);
                prop_assert_eq!(&a, &b);
            }
            // then a table of another shape on the same buffer, fewer rows or columns (or the
            // same), against the first walk on fresh buffers: the reused links, fractions and
            // walk of the larger table must not leak into it
            let rows2 = &rows[..1 + shape.0 % rows.len()];
            let k2 = 1 + shape.1 % k;
            let u2: u64 = rows2.iter().sum();
            let mut cols2 = vec![0u64; k2];
            for i in 0..u2 / scale {
                let at = picks.get(i as usize).copied().unwrap_or(i) % k2 as u64;
                cols2[at as usize] += scale;
            }
            let (mut a, mut b) = (vec![0u64; rows2.len() * k2], vec![0u64; rows2.len() * k2]);
            da.clear();
            db.clear();
            let (mut ra, mut rb) = (philox(0x1742, t), philox(0x1742, t));
            let sa = cr.round(rows2, &cols2, &mut a, |x, y| {
                da.push((x, y));
                ra(x, y)
            });
            let sb = first_walk(rows2, &cols2, &mut b, |x, y| {
                db.push((x, y));
                rb(x, y)
            });
            prop_assert_eq!(sa, sb);
            prop_assert_eq!(&da, &db);
            prop_assert_eq!(&a, &b);
        }
    }

    /// The review of #1741: one buffer rounds the largest table the proptest makes, then a
    /// smaller one of another shape, then a larger one again, each matching the first walk on
    /// fresh buffers draw for draw.
    #[test]
    fn a_reused_buffer_rounds_a_table_of_another_shape() {
        let mut cr = Controlled::default();
        let shapes: [(usize, usize); 4] = [(40, 16), (3, 2), (7, 11), (40, 16)];
        for (n, &(m, k)) in shapes.iter().enumerate() {
            let rows: Vec<u64> = (0..m as u64).map(|i| (i * 37 + 11) % 59).collect();
            let u: u64 = rows.iter().sum();
            let mut cols = vec![0u64; k];
            for i in 0..u {
                cols[((i * 2_654_435_761) % k as u64) as usize] += 1;
            }
            let (mut a, mut b) = (vec![0u64; m * k], vec![0u64; m * k]);
            let (mut da, mut db) = (Vec::new(), Vec::new());
            let (mut ra, mut rb) = (philox(0x1742, n as u32), philox(0x1742, n as u32));
            let sa = cr.round(&rows, &cols, &mut a, |x, y| {
                da.push((x, y));
                ra(x, y)
            });
            let sb = first_walk(&rows, &cols, &mut b, |x, y| {
                db.push((x, y));
                rb(x, y)
            });
            assert!(sa > 0, "shape {m} x {k} rounds something");
            assert_eq!((sa, &da, &a), (sb, &db, &b), "shape {m} x {k}");
        }
    }

    fn gcd(a: u128, b: u128) -> u128 {
        if b == 0 { a } else { gcd(b, a % b) }
    }

    /// An exact rational, reduced.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Q(u128, u128);

    impl Q {
        fn new(n: u128, d: u128) -> Q {
            let g = gcd(n, d).max(1);
            Q(n / g, d / g)
        }
        fn mul(self, o: Q) -> Q {
            Q::new(self.0 * o.0, self.1 * o.1)
        }
        fn add(self, o: Q) -> Q {
            let l = self.1 / gcd(self.1, o.1) * o.1;
            Q::new(self.0 * (l / self.1) + o.0 * (l / o.1), l)
        }
    }

    /// Every branch of the rounding with its exact probability: each step's choice is followed
    /// both ways, the first with probability `beta / (alpha + beta)`.
    fn enumerate(rows: &[u64], cols: &[u64]) -> Vec<(Q, Vec<u64>)> {
        let mut leaves = Vec::new();
        let mut todo = vec![(Vec::<bool>::new(), Q(1, 1))];
        let mut cr = Controlled::default();
        while let Some((prefix, p)) = todo.pop() {
            let mut i = 0usize;
            let mut branch = None;
            let mut out = vec![0u64; rows.len() * cols.len()];
            cr.round(rows, cols, &mut out, |a, b| {
                let r = if i < prefix.len() {
                    prefix[i]
                } else {
                    if i == prefix.len() {
                        branch = Some((a, b));
                    }
                    false
                };
                i += 1;
                r
            });
            match branch {
                None => leaves.push((p, out)),
                Some((a, b)) => {
                    let s = u128::from(a + b);
                    let mut t = prefix.clone();
                    t.push(true);
                    todo.push((t, p.mul(Q::new(u128::from(b), s))));
                    let mut f = prefix;
                    f.push(false);
                    todo.push((f, p.mul(Q::new(u128::from(a), s))));
                }
            }
        }
        leaves
    }

    /// The small tables of the RFC 0562 study, then a fixed pseudo-random family.
    fn tables() -> Vec<(Vec<u64>, Vec<u64>)> {
        let mut v = vec![
            (vec![1, 2], vec![1, 2]),
            (vec![1, 1, 1], vec![1, 2]),
            (vec![2, 3, 1], vec![1, 4, 1]),
            (vec![1, 3], vec![2, 1, 1]),
            (vec![3, 5, 2, 1], vec![4, 3, 3, 1]),
            (vec![0, 2, 0, 5], vec![3, 0, 4]),
        ];
        let mut s = Seed(0x1727).stream(0, SystemId(227), Kind(8), EntityId(0));
        for _ in 0..40 {
            let m = 1 + (s.next_u64() % 4) as usize;
            let k = 1 + (s.next_u64() % 4) as usize;
            let rows: Vec<u64> = (0..m).map(|_| s.next_u64() % 4).collect();
            let u: u64 = rows.iter().sum();
            if u == 0 {
                continue;
            }
            let mut cols = vec![0u64; k];
            for _ in 0..u {
                cols[(s.next_u64() % k as u64) as usize] += 1;
            }
            v.push((rows, cols));
        }
        v
    }

    /// ADR 0930: the exact enumeration of every branch, in rational arithmetic, gives each
    /// entry's expectation `R_c C_d / U` on small tables, among them margins (1, 2) and
    /// (1, 2), where the fix-up of the first draft gave 8/27 for 1/3; on every branch both
    /// margins are exact and every entry is its floor or ceiling.
    #[test]
    fn controlled_rounding_is_exactly_unbiased_on_small_tables() {
        let (mut cases, mut branches) = (0, 0);
        for (rows, cols) in tables() {
            let (m, k) = (rows.len(), cols.len());
            let u: u64 = rows.iter().sum();
            let leaves = enumerate(&rows, &cols);
            branches += leaves.len();
            let total = leaves.iter().fold(Q(0, 1), |a, (p, _)| a.add(*p));
            assert_eq!(total, Q(1, 1), "probabilities sum to one");
            for (_, out) in &leaves {
                floor_or_ceiling(&rows, &cols, out);
            }
            for c in 0..m {
                for d in 0..k {
                    let e = leaves.iter().fold(Q(0, 1), |a, (p, out)| {
                        a.add(p.mul(Q(u128::from(out[c * k + d]), 1)))
                    });
                    assert_eq!(
                        e,
                        Q::new(u128::from(rows[c] * cols[d]), u128::from(u)),
                        "{rows:?} {cols:?} ({c}, {d})"
                    );
                }
            }
            cases += 1;
        }
        let first = enumerate(&[1, 2], &[1, 2]);
        let e00 = first.iter().fold(Q(0, 1), |a, (p, out)| {
            a.add(p.mul(Q(u128::from(out[0]), 1)))
        });
        assert_eq!(e00, Q(1, 3));
        assert!(cases >= 40, "{cases} tables");
        println!("exact: {cases} tables, {branches} branches, every expectation R_c C_d / U");
    }

    /// The Philox draws agree with the exact expectation: margins (1, 2) and (1, 2) over many
    /// streams give `E[X_00]` within four standard errors of 1/3.
    #[test]
    fn philox_draws_give_the_expectation() {
        let n = 40_000u32;
        let mut cr = Controlled::default();
        let mut out = [0u64; 4];
        let mut sum = 0u64;
        for t in 0..n {
            cr.round(&[1, 2], &[1, 2], &mut out, philox(0x1722, t));
            sum += out[0];
        }
        let p = 1.0 / 3.0;
        let se = libm::sqrt(p * (1.0 - p) / f64::from(n));
        let mean = sum as f64 / f64::from(n);
        assert!((mean - p).abs() < 4.0 * se, "{mean} against {p}, se {se}");
    }

    #[test]
    fn below_is_within_range() {
        let mut r = Seed(3).stream(0, SystemId(227), Kind(1), EntityId(0));
        assert!((0..1000).all(|_| below(&mut r, 3) < 3));
        assert_eq!(below(&mut r, 1), 0);
    }
}
