//! Integer moves that carry their margins (RFC 0562, `specs/pop/SPEC.md`, Migration): the
//! carried split of an integer total over weighted entries (ADR 0929) and the unbiased
//! controlled rounding of a table to integer margins (ADR 0930). Migration (system 227), its
//! capped admissions (ADR 0931) and settlement (system 229, ADR 0932) share them; the departures
//! of a cell or a class round with `pop::carried` and a carry of their own (ADR 0928).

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
/// So `|r_d - R w_d| < 1` after the split whenever the targets below zero sum to more than -1;
/// below that no bound is proven (#1729).
pub fn carried_split(
    total: u64,
    exact: f64,
    weight: &[f64],
    cap: Option<&[u64]>,
    carry: &mut [f64],
    out: &mut [u64],
) {
    let n = weight.len();
    assert!(
        carry.len() == n && out.len() == n && cap.is_none_or(|c| c.len() == n),
        "one weight, carry, cap and allocation per entry"
    );
    let big_r: f64 = carry.iter().sum();
    let target: Vec<f64> = (0..n)
        .map(|d| total as f64 * weight[d] + carry[d] - big_r * weight[d])
        .collect();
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
            // with the surplus loop bounded by `n * total` whatever a carry holds (#1732).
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
            .expect("the caps hold the total");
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
            .expect("a surplus has a positive allocation to come from");
        out[d] -= 1;
        given -= 1;
    }
    for d in 0..n {
        carry[d] += exact * weight[d] - out[d] as f64;
    }
}

/// Unbiased controlled rounding of a table with integer margins (ADR 0930; Cox 1987; dependent
/// rounding on the bipartite graph, Gandhi, Khuller, Parthasarathy and Srinivasan 2006). The
/// buffers are kept between calls.
#[derive(Clone, Debug, Default)]
pub struct Controlled {
    /// Each entry's fraction `f` of `x_cd = floor + f / U`, row-major.
    frac: Vec<u64>,
    /// Per column, the rows it had a fraction with at the start (CSR, ascending).
    col_start: Vec<usize>,
    col_rows: Vec<u32>,
    /// Per column, its first row in `col_rows` that may still be fractional.
    cur: Vec<usize>,
    /// The walk: rows `0..m`, then columns `m..m + k`.
    path: Vec<usize>,
    /// Each vertex's place on the walk, `usize::MAX` off it.
    pos: Vec<usize>,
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
        out.fill(0);
        if u == 0 {
            return 0;
        }
        let uu = u128::from(u);
        let f = &mut self.frac;
        f.clear();
        f.resize(m * k, 0);
        self.col_start.clear();
        self.col_start.resize(k + 1, 0);
        for c in 0..m {
            for d in 0..k {
                let p = u128::from(rows[c]) * u128::from(cols[d]);
                out[c * k + d] = u64::try_from(p / uu).expect("an entry within its margins");
                f[c * k + d] = u64::try_from(p % uu).expect("a fraction below the total");
                if f[c * k + d] > 0 {
                    self.col_start[d + 1] += 1;
                }
            }
        }
        for d in 0..k {
            self.col_start[d + 1] += self.col_start[d];
        }
        self.col_rows.clear();
        self.col_rows.resize(self.col_start[k], 0);
        self.cur.clear();
        self.cur.extend_from_slice(&self.col_start[..k]);
        for c in 0..m {
            for d in 0..k {
                if f[c * k + d] > 0 {
                    self.col_rows[self.cur[d]] = u32::try_from(c).expect("rows fit u32");
                    self.cur[d] += 1;
                }
            }
        }
        self.cur.copy_from_slice(&self.col_start[..k]);
        let path = &mut self.path;
        path.clear();
        self.pos.clear();
        self.pos.resize(m + k, usize::MAX);
        let pos = &mut self.pos;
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
                let list = &self.col_rows[self.cur[d]..self.col_start[d + 1]];
                let dead = list
                    .iter()
                    .take_while(|&&c| f[c as usize * k + d] == 0)
                    .count();
                self.cur[d] += dead;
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::entity::{EntityId, Kind};
    use ceteris_core::rng::Seed;
    use ceteris_core::schedule::SystemId;
    use proptest::prelude::*;

    /// ADR 0928: a cell expecting `e` departures a month with carry `k` departs
    /// `min(N, max(0, round(e + k)))` and keeps the rest held to [-0.5, 0.5].
    fn depart(e: f64, n: u64, k: &mut f64) -> u64 {
        let x = e + *k;
        let r = crate::pop::carried(x, n);
        *k = (x - r as f64).clamp(-0.5, 0.5);
        r
    }

    /// The review's example of PR #1727: a cell expecting 0.5 departures a month departs 1 and
    /// 0 in turn, and a destination's weight is 0.1 in the months with a departure and 0.9 in
    /// the others. Its exact flow is 30 over 120 months; carrying against the rounded
    /// departures gave it 6. Each entry's cumulative flow stays within `1 + |R| w_d` of its
    /// exact flow, `|r_d - R w_d| < 1` each month, `R` the cell's departure gap (ADRs 0928,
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
    /// beyond one, and no bound is proven for such months: this reports the largest
    /// `|r_d - R w_d|` and asserts only what holds, the margin exact, no entry negative and
    /// every carry finite. The bound is #1729's to set.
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
        let worst = (0..8)
            .map(|d| (carry[d] - big_r * w[d]).abs())
            .fold(0.0, f64::max);
        println!("#1729 eight-entry state: allocation {c:?}, largest |r_d - R w_d| {worst:.4}");
        assert_eq!(c, [0, 0, 0, 1, 0, 0, 0, 0]);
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
