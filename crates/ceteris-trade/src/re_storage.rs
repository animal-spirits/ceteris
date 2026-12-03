//! The rational-expectations storage policy of Deaton and Laroque (1992) (ADR 0111, RFC 0419),
//! solved by the endogenous grid method on a normalised market: inverse demand `q^(-1 / E)`,
//! normal supply 1, i.i.d. lognormal supply shocks of mean 1 and log sd `sigma` per tick,
//! storage loss `delta` and carrying cost `k` per tick as a share of the price. Competitive
//! storers carry `I >= 0`, with `(1 + k) p = (1 - delta) E[p']` where `I > 0`.

use ceteris_core::real::{Dual, Real};
use rayon::prelude::*;

/// Points of the storage grid, Gauss-Hermite nodes, and the relative change of every grid price
/// below which the iteration stops (RFC 0419 D6).
pub const GRID: usize = 200;
pub const NODES: usize = 32;
pub const TOL: f64 = 1e-12;
const MAX_ITER: usize = 100_000;
/// Largest storage grid, in ticks of normal supply.
const MAX_STOCK: f64 = 1e6;
/// Ratio of neighbouring elasticities in a [`Table`].
pub const E_RATIO: f64 = 1.1;

/// Gauss-Hermite nodes and weights for `n` points, weight `exp(-t^2)`, by Newton's method on
/// the orthonormal recurrence (Press et al., Numerical Recipes, `gauher`).
pub fn gauss_hermite(n: usize) -> (Vec<f64>, Vec<f64>) {
    const PIM4: f64 = 0.751_125_544_464_942_5; // pi^(-1/4)
    let (mut t, mut w) = (vec![0.0; n], vec![0.0; n]);
    let nf = n as f64;
    let mut z = 0.0;
    for i in 0..n.div_ceil(2) {
        z = match i {
            0 => (2.0 * nf + 1.0).sqrt() - 1.85575 * libm::pow(2.0 * nf + 1.0, -1.0 / 6.0),
            1 => z - 1.14 * libm::pow(nf, 0.426) / z,
            2 => 1.86 * z - 0.86 * t[0],
            3 => 1.91 * z - 0.91 * t[1],
            _ => 2.0 * z - t[i - 2],
        };
        let mut pp = 0.0;
        let mut converged = false;
        for _ in 0..100 {
            let (mut p1, mut p2) = (PIM4, 0.0);
            for j in 0..n {
                let p3 = p2;
                p2 = p1;
                let jf = j as f64;
                p1 = z * (2.0 / (jf + 1.0)).sqrt() * p2 - (jf / (jf + 1.0)).sqrt() * p3;
            }
            pp = (2.0 * nf).sqrt() * p2;
            let z1 = z;
            z = z1 - p1 / pp;
            if (z - z1).abs() <= 3e-14 {
                converged = true;
                break;
            }
        }
        assert!(converged, "Gauss-Hermite node {i} of {n}");
        t[i] = z;
        t[n - 1 - i] = -z;
        w[i] = 2.0 / (pp * pp);
        w[n - 1 - i] = w[i];
    }
    (t, w)
}

/// The inputs of a solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Market {
    /// E, the own-price elasticity of demand.
    pub elasticity: f64,
    /// delta, storage loss per tick (P56).
    pub loss: f64,
    /// k, carrying cost per tick as a share of the price (P56).
    pub cost: f64,
    /// sigma, log sd of the supply shock per tick.
    pub sigma: f64,
}

/// One market's policy: carry-out `I(x)` at availability `x`, both in units of normal supply.
#[derive(Clone, Debug, PartialEq)]
pub struct Policy {
    /// Availability at the storage grid's points, increasing; below `x[0]` nothing is carried.
    pub x: Vec<f64>,
    /// Carry-out at `x`, from 0.
    pub carry: Vec<f64>,
    /// Price at `x`, in units of the price at normal supply with no stock.
    pub price: Vec<f64>,
}

impl Policy {
    /// Carry-out at availability `x`: 0 at or below `x[0]`, linear between the grid's points and
    /// on the last segment's line beyond them.
    pub fn carry_at<T: Real>(&self, x: T) -> T {
        if x.value() <= self.x[0] {
            return T::cst(0.0);
        }
        let j = segment(&self.x, x.value());
        let s = (self.carry[j + 1] - self.carry[j]) / (self.x[j + 1] - self.x[j]);
        T::cst(self.carry[j]) + (x - T::cst(self.x[j])) * s
    }

    /// The deterministic steady state with the shock at its mean: the fixed point of
    /// `x = 1 + (1 - delta) I(x)`, as `(x_n, I_n)`.
    pub fn steady(&self, loss: f64) -> (f64, f64) {
        let mut x = 1.0;
        for _ in 0..MAX_ITER {
            let next = 1.0 + (1.0 - loss) * self.carry_at(x);
            if (next - x).abs() <= 1e-15 * next {
                return (next, self.carry_at(next));
            }
            x = next;
        }
        panic!("no steady state");
    }
}

/// The segment `[x[j], x[j + 1]]` holding `v >= x[0]`, the last one beyond.
fn segment(x: &[f64], v: f64) -> usize {
    x.partition_point(|&a| a <= v).clamp(1, x.len() - 1) - 1
}

/// The rational-expectations policy of `m` (RFC 0419 D6): storage grid
/// `I_j = I_max (j / (GRID - 1))^2`, `I_max` doubled from 1 until a shock 6 sd above the mean of
/// its log cannot carry availability past the grid (the span of Kleppe and Oglend 2017).
pub fn solve(m: Market) -> Policy {
    assert!(
        m.elasticity > 0.0
            && m.sigma > 0.0
            && (0.0..1.0).contains(&m.loss)
            && m.cost + m.loss > 0.0,
        "storage policy of {m:?}"
    );
    let (t, w) = gauss_hermite(NODES);
    let root_pi = core::f64::consts::PI.sqrt();
    let s2 = core::f64::consts::SQRT_2 * m.sigma;
    let half = 0.5 * m.sigma * m.sigma;
    let z: Vec<f64> = t.iter().map(|&t| libm::exp(s2 * t - half)).collect();
    let w: Vec<f64> = w.iter().map(|&w| w / root_pi).collect();
    let z_max = libm::exp(6.0 * m.sigma - half);
    let beta = (1.0 - m.loss) / (1.0 + m.cost);
    let mut i_max = 1.0;
    loop {
        let p = solve_on(m, i_max, beta, &z, &w);
        let last = GRID - 1;
        // consumption at the largest stock exceeds the largest inflow net of the loss
        if p.x[last] - p.carry[last] > z_max - m.loss * i_max {
            return p;
        }
        i_max *= 2.0;
        assert!(
            i_max <= MAX_STOCK,
            "storage policy of {m:?}: no bounded grid"
        );
    }
}

fn solve_on(m: Market, i_max: f64, beta: f64, z: &[f64], w: &[f64]) -> Policy {
    let carry: Vec<f64> = (0..GRID)
        .map(|j| {
            let u = j as f64 / (GRID - 1) as f64;
            i_max * u * u
        })
        .collect();
    let inv = -1.0 / m.elasticity;
    let demand = |x: f64| libm::pow(x, inv);
    let (mut x, mut price): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    for _ in 0..MAX_ITER {
        let p_at = |a: f64| {
            if x.is_empty() || a <= x[0] {
                return demand(a);
            }
            let j = segment(&x, a);
            let s = (price[j + 1] - price[j]) / (x[j + 1] - x[j]);
            (price[j] + s * (a - x[j])).max(demand(a))
        };
        let new_price: Vec<f64> = carry
            .iter()
            .map(|&i| {
                let next = (1.0 - m.loss) * i;
                beta * z
                    .iter()
                    .zip(w)
                    .map(|(&z, &w)| w * p_at(next + z))
                    .sum::<f64>()
            })
            .collect();
        let new_x: Vec<f64> = new_price
            .iter()
            .zip(&carry)
            .map(|(&p, &i)| libm::pow(p, -m.elasticity) + i)
            .collect();
        let done = !price.is_empty()
            && new_price
                .iter()
                .zip(&price)
                .all(|(a, b)| (a - b).abs() <= TOL * b);
        x = new_x;
        price = new_price;
        if done {
            return Policy { x, carry, price };
        }
    }
    panic!("storage policy of {m:?}: no convergence in {MAX_ITER} iterations");
}

/// One good's policies on a log grid of elasticities, neighbours [`E_RATIO`] apart, covering
/// `[e_lo, e_hi]` (RFC 0419 D5).
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    log_e: Vec<f64>,
    policies: Vec<Policy>,
}

impl Table {
    /// The policies of a good with storage loss `loss`, carrying cost `cost` and shock `sigma`
    /// over `[e_lo, e_hi]`, solved in parallel; the result does not depend on the thread count.
    pub fn build(loss: f64, cost: f64, sigma: f64, e_lo: f64, e_hi: f64) -> Self {
        assert!(0.0 < e_lo && e_lo <= e_hi, "elasticities {e_lo} to {e_hi}");
        let (lo, hi) = (libm::log(e_lo), libm::log(e_hi));
        // one policy where every cell has the same elasticity
        let steps = ((hi - lo) / libm::log(E_RATIO)).ceil() as usize;
        let log_e: Vec<f64> = (0..=steps)
            .map(|j| lo + (hi - lo) * j as f64 / steps.max(1) as f64)
            .collect();
        let policies = log_e
            .par_iter()
            .map(|&l| {
                solve(Market {
                    elasticity: libm::exp(l),
                    loss,
                    cost,
                    sigma,
                })
            })
            .collect();
        Self { log_e, policies }
    }

    /// Carry-out at elasticity `e` inside the table's range and availability `x`: linear in
    /// `ln E` between the two neighbouring policies.
    pub fn carry_at<T: Real>(&self, e: f64, x: T) -> T {
        let l = libm::log(e);
        let (lo, hi) = (self.log_e[0], self.log_e[self.log_e.len() - 1]);
        assert!(
            l >= lo - 1e-12 && l <= hi + 1e-12,
            "elasticity {e} outside the table"
        );
        if self.policies.len() == 1 {
            return self.policies[0].carry_at(x);
        }
        let j = segment(&self.log_e, l);
        let u = ((l - self.log_e[j]) / (self.log_e[j + 1] - self.log_e[j])).clamp(0.0, 1.0);
        self.policies[j].carry_at(x) * (1.0 - u) + self.policies[j + 1].carry_at(x) * u
    }

    /// The deterministic steady state at elasticity `e` and storage loss `loss`: the fixed point
    /// `x_n` of `x = 1 + (1 - delta) I(x)`, the carry-out `I_n` there and the slope `I'(x_n)`
    /// of [`Table::carry_at`] (RFC 0419 D3, D7).
    pub fn steady(&self, e: f64, loss: f64) -> Steady {
        let mut x = 1.0;
        for _ in 0..MAX_ITER {
            let next = 1.0 + (1.0 - loss) * self.carry_at(e, x);
            if (next - x).abs() <= 1e-15 * next {
                let c = self.carry_at(e, Dual::<1>::seed(next, 0));
                return Steady {
                    x: next,
                    carry: c.v,
                    slope: c.d[0],
                };
            }
            x = next;
        }
        panic!("elasticity {e}: no steady state");
    }
}

/// A policy's deterministic steady state ([`Table::steady`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steady {
    /// x_n, availability in units of normal supply.
    pub x: f64,
    /// I_n, the carry-out at `x_n`.
    pub carry: f64,
    /// I'(x_n).
    pub slope: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQRT_2: f64 = core::f64::consts::SQRT_2;

    fn market(e: f64, sigma: f64) -> Market {
        Market {
            elasticity: e,
            loss: 0.003,
            cost: 0.009,
            sigma,
        }
    }

    /// The markets of the tests: agriculture's P56 values at the tick shock of RFC 0419 D2
    /// (sqrt(12) 0.021) over E from 0.3 to 2, and smaller shocks.
    const CASES: [(f64, f64); 5] = [
        (0.3, 0.0727),
        (0.6, 0.0727),
        (2.0, 0.0727),
        (0.6, 0.02),
        (11.0, 0.02),
    ];

    #[test]
    fn hermite_integrates_the_normal_moments() {
        let (t, w) = gauss_hermite(NODES);
        let root_pi = core::f64::consts::PI.sqrt();
        let m = |k: i32| t.iter().zip(&w).map(|(&t, &w)| w * t.powi(k)).sum::<f64>() / root_pi;
        assert!((m(0) - 1.0).abs() < 1e-14);
        assert!(m(1).abs() < 1e-14);
        assert!((m(2) - 0.5).abs() < 1e-14);
        assert!((m(4) - 0.75).abs() < 1e-13);
    }

    /// Price falls and carry-out rises with availability, carry-out by less than one for one.
    #[test]
    fn policy_is_monotone_with_slope_below_one() {
        for (e, s) in CASES {
            let p = solve(market(e, s));
            for j in 1..GRID {
                assert!(p.x[j] > p.x[j - 1], "E {e}: x at {j}");
                assert!(p.price[j] < p.price[j - 1], "E {e}: price at {j}");
                let slope = (p.carry[j] - p.carry[j - 1]) / (p.x[j] - p.x[j - 1]);
                assert!((0.0..1.0).contains(&slope), "E {e}: slope {slope} at {j}");
            }
        }
    }

    /// ADR 0540 (RFC 0419 D6): between the grid's points, up to the grid's middle, the policy
    /// meets the arbitrage condition within 2e-3 of the price, by a 150-node rule; and where it
    /// carries nothing the price is at least the discounted expected price.
    #[test]
    fn euler_residual_between_the_grid_points_is_within_the_bound() {
        let (t, w) = gauss_hermite(150);
        let root_pi = core::f64::consts::PI.sqrt();
        for (e, s) in CASES {
            let m = market(e, s);
            let p = solve(m);
            let price = |x: f64| libm::pow(x - p.carry_at(x), -1.0 / e);
            let expected = |x: f64| {
                let next = (1.0 - m.loss) * p.carry_at(x);
                t.iter()
                    .zip(&w)
                    .map(|(&t, &w)| w * price(next + libm::exp(SQRT_2 * s * t - 0.5 * s * s)))
                    .sum::<f64>()
                    / root_pi
            };
            let mut worst: f64 = 0.0;
            for j in 0..GRID / 2 {
                let x = 0.5 * (p.x[j] + p.x[j + 1]);
                let r = ((1.0 + m.cost) * price(x) - (1.0 - m.loss) * expected(x)) / price(x);
                worst = worst.max(r.abs());
            }
            let below = 0.9 * p.x[0];
            assert!((1.0 + m.cost) * price(below) >= (1.0 - m.loss) * expected(below));
            println!("E {e} sigma {s}: worst Euler residual {worst:e}");
            assert!(worst <= 2e-3, "E {e} sigma {s}: {worst}");
        }
    }

    /// A larger shock raises the stock carried at normal supply; at a shock near zero nothing is
    /// carried; and the carry-out at the steady state is a fixed point.
    #[test]
    fn steady_stock_rises_with_the_shock() {
        let mut last = 0.0;
        for s in [0.005, 0.02, 0.0727, 0.15] {
            let p = solve(market(0.6, s));
            let (x_n, i_n) = p.steady(0.003);
            assert!((x_n - 1.0 - 0.997 * i_n).abs() < 1e-12);
            assert!(i_n >= last, "sigma {s}: {i_n} below {last}");
            println!("sigma {s}: x0 {:.4}, steady stock {i_n:.4}", p.x[0]);
            last = i_n;
        }
        let p = solve(market(0.6, 0.005));
        assert!(p.steady(0.003).1 < 1e-3);
    }

    /// ADR 0540: interpolation in ln E between the table's neighbours is within 1e-3 of normal
    /// supply of the exact policy, at the elasticity halfway between, over availability from
    /// where storage starts to 1.5.
    #[test]
    fn table_interpolates_between_elasticities_within_the_bound() {
        let t = Table::build(0.003, 0.009, 0.0727, 0.2, 5.0);
        let mut worst: f64 = 0.0;
        for j in 0..t.log_e.len() - 1 {
            let e = libm::exp(0.5 * (t.log_e[j] + t.log_e[j + 1]));
            let exact = solve(market(e, 0.0727));
            for k in 0..=100 {
                let x = 0.9 + 0.6 * k as f64 / 100.0;
                worst = worst.max((t.carry_at(e, x) - exact.carry_at(x)).abs());
            }
        }
        println!(
            "{} policies, worst interpolation gap {worst:e}",
            t.log_e.len()
        );
        assert!(worst <= 1e-3, "{worst}");
    }

    /// The table's policies are the solves at its nodes whatever the thread count.
    #[test]
    fn table_is_the_same_on_one_thread() {
        let many = Table::build(0.003, 0.009, 0.0727, 0.5, 1.0);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let one = pool.install(|| Table::build(0.003, 0.009, 0.0727, 0.5, 1.0));
        assert_eq!(many, one);
        assert_eq!(many.policies[0], solve(market(0.5, 0.0727)));
    }

    /// The carry-out's tangent is the segment's slope, 0 where nothing is carried.
    #[test]
    fn carry_has_the_slope_as_tangent() {
        let p = solve(market(0.6, 0.0727));
        let x = Dual::<1>::seed(1.05, 0);
        let c = p.carry_at(x);
        let h = 1e-7;
        let d = (p.carry_at(1.05 + h) - p.carry_at(1.05 - h)) / (2.0 * h);
        assert!((c.d[0] - d).abs() < 1e-6, "{} against {d}", c.d[0]);
        assert_eq!(p.carry_at(Dual::<1>::seed(0.5, 0)).d[0], 0.0);
    }
}
