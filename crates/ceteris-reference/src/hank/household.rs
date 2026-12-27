//! One-asset household block: endogenous grid method backward, lottery forward. State arrays are
//! row-major `[e][a]`.

use super::grid::IncomeChain;

pub struct Household {
    pub beta: f64,
    pub eis: f64,
    pub chain: IncomeChain,
    pub grid: Vec<f64>,
}

/// Policies of one period: marginal value of assets, end-of-period assets, consumption.
#[derive(Clone)]
pub struct Policy {
    pub va: Vec<f64>,
    pub a: Vec<f64>,
    pub c: Vec<f64>,
}

/// Lottery of each state onto the asset grid: mass `w` to `idx`, `1 - w` to `idx + 1`.
pub struct Lottery {
    pub idx: Vec<usize>,
    pub w: Vec<f64>,
}

pub struct SteadyState {
    pub r: f64,
    pub z: f64,
    pub policy: Policy,
    pub lottery: Lottery,
    pub d: Vec<f64>,
}

impl SteadyState {
    pub fn aggregate(&self, x: &[f64]) -> f64 {
        dot(&self.d, x)
    }
}

pub(super) fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut s = 0.0;
    for (x, y) in a.iter().zip(b) {
        s += x * y;
    }
    s
}

impl Household {
    pub fn ne(&self) -> usize {
        self.chain.n()
    }

    pub fn na(&self) -> usize {
        self.grid.len()
    }

    /// Marginal value of assets with consumption `c` in every state.
    pub fn va_from_c(&self, r: f64, c: &[f64]) -> Vec<f64> {
        c.iter()
            .map(|x| (1.0 + r) * libm::pow(*x, -1.0 / self.eis))
            .collect()
    }

    /// One backward step: policies today given tomorrow's `va_next`, today's return `r` on assets
    /// held from yesterday and today's income scale `z`.
    pub fn step(&self, va_next: &[f64], r: f64, z: f64) -> Policy {
        let (ne, na) = (self.ne(), self.na());
        let pi = &self.chain.pi;
        let mut a = vec![0.0; ne * na];
        let mut c = vec![0.0; ne * na];
        let mut coh_endog = vec![0.0; na];
        for e in 0..ne {
            for (j, x) in coh_endog.iter_mut().enumerate() {
                let mut w = 0.0;
                for e2 in 0..ne {
                    w += pi[e * ne + e2] * va_next[e2 * na + j];
                }
                *x = self.grid[j] + libm::pow(self.beta * w, -self.eis);
            }
            let income = z * self.chain.e[e];
            let mut k = 0;
            for i in 0..na {
                let coh = (1.0 + r) * self.grid[i] + income;
                while k + 2 < na && coh_endog[k + 1] < coh {
                    k += 1;
                }
                let s = (coh - coh_endog[k]) / (coh_endog[k + 1] - coh_endog[k]);
                let ap = (self.grid[k] + s * (self.grid[k + 1] - self.grid[k])).max(self.grid[0]);
                a[e * na + i] = ap;
                c[e * na + i] = coh - ap;
            }
        }
        let va = self.va_from_c(r, &c);
        Policy { va, a, c }
    }

    pub fn lottery(&self, a: &[f64]) -> Lottery {
        let na = self.na();
        let g = &self.grid;
        let mut idx = Vec::with_capacity(a.len());
        let mut w = Vec::with_capacity(a.len());
        for &x in a {
            let j = g.partition_point(|&y| y <= x).clamp(1, na - 1) - 1;
            idx.push(j);
            w.push(((g[j + 1] - x) / (g[j + 1] - g[j])).clamp(0.0, 1.0));
        }
        Lottery { idx, w }
    }

    /// Next period's distribution: lottery within each income state, then the income chain.
    pub fn forward(&self, d: &[f64], lot: &Lottery) -> Vec<f64> {
        let (ne, na) = (self.ne(), self.na());
        let mut tilde = vec![0.0; ne * na];
        for e in 0..ne {
            for i in 0..na {
                let s = e * na + i;
                let j = lot.idx[s];
                tilde[e * na + j] += lot.w[s] * d[s];
                tilde[e * na + j + 1] += (1.0 - lot.w[s]) * d[s];
            }
        }
        self.chain_forward(&tilde)
    }

    pub(super) fn chain_forward(&self, tilde: &[f64]) -> Vec<f64> {
        let (ne, na) = (self.ne(), self.na());
        let pi = &self.chain.pi;
        let mut out = vec![0.0; ne * na];
        for e2 in 0..ne {
            for e in 0..ne {
                let p = pi[e * ne + e2];
                for k in 0..na {
                    out[e2 * na + k] += p * tilde[e * na + k];
                }
            }
        }
        out
    }

    /// Expectation one period ahead of `f` from each state: the transpose of `forward`.
    pub fn expect(&self, f: &[f64], lot: &Lottery) -> Vec<f64> {
        let (ne, na) = (self.ne(), self.na());
        let pi = &self.chain.pi;
        let mut x = vec![0.0; ne * na];
        for e in 0..ne {
            for e2 in 0..ne {
                let p = pi[e * ne + e2];
                for k in 0..na {
                    x[e * na + k] += p * f[e2 * na + k];
                }
            }
        }
        (0..ne * na)
            .map(|s| {
                let row = s / na * na;
                let j = lot.idx[s];
                lot.w[s] * x[row + j] + (1.0 - lot.w[s]) * x[row + j + 1]
            })
            .collect()
    }

    /// Steady-state policies by iterating `step` from `va0` until assets move less than `tol`.
    pub fn policy_ss(&self, r: f64, z: f64, va0: Vec<f64>, tol: f64) -> Result<Policy, String> {
        let mut va = va0;
        let mut a_old: Option<Vec<f64>> = None;
        for _ in 0..100_000 {
            let p = self.step(&va, r, z);
            if let Some(old) = &a_old
                && max_abs_diff(old, &p.a) < tol
            {
                return Ok(p);
            }
            a_old = Some(p.a);
            va = p.va;
        }
        Err("household policy did not converge".into())
    }

    /// Generic first guess: consume a tenth of cash on hand above the borrowing limit.
    pub fn va_guess(&self, r: f64, z: f64) -> Vec<f64> {
        let na = self.na();
        let c: Vec<f64> = (0..self.ne() * na)
            .map(|s| {
                let coh = (1.0 + r) * self.grid[s % na] + z * self.chain.e[s / na];
                (0.1 * (coh - self.grid[0])).max(1e-8)
            })
            .collect();
        self.va_from_c(r, &c)
    }

    /// Steady state from policies and a first distribution `d0`, iterated to `tol`.
    pub fn steady_state(
        &self,
        r: f64,
        z: f64,
        policy: Policy,
        d0: Vec<f64>,
        tol: f64,
    ) -> Result<SteadyState, String> {
        let lottery = self.lottery(&policy.a);
        let mut d = d0;
        for _ in 0..1_000_000 {
            let next = self.forward(&d, &lottery);
            let done = max_abs_diff(&d, &next) < tol;
            d = next;
            if done {
                return Ok(SteadyState {
                    r,
                    z,
                    policy,
                    lottery,
                    d,
                });
            }
        }
        Err("distribution did not converge".into())
    }

    /// Uniform over assets, stationary over income: the default first distribution.
    pub fn d_guess(&self) -> Vec<f64> {
        let na = self.na();
        (0..self.ne() * na)
            .map(|s| self.chain.stationary[s / na] / na as f64)
            .collect()
    }

    /// All mass at assets `a` (lottery between grid points), income at its stationary law.
    pub fn d_at(&self, a: f64) -> Vec<f64> {
        let na = self.na();
        let lot = self.lottery(&vec![a; self.ne() * na]);
        let mut d = vec![0.0; self.ne() * na];
        for (e, p) in self.chain.stationary.iter().enumerate() {
            let s = e * na;
            d[s + lot.idx[s]] += p * lot.w[s];
            d[s + lot.idx[s] + 1] += p * (1.0 - lot.w[s]);
        }
        d
    }

    /// Aggregate `C` and `A` paths of the nonlinear perfect-foresight transition from the steady
    /// state, given input paths `r` and `z` (back at the steady state after the last date).
    pub fn transition(&self, ss: &SteadyState, r: &[f64], z: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let t_len = r.len();
        let mut policies = Vec::with_capacity(t_len);
        let mut va = ss.policy.va.clone();
        for t in (0..t_len).rev() {
            let p = self.step(&va, r[t], z[t]);
            va = p.va.clone();
            policies.push(p);
        }
        policies.reverse();
        let mut d = ss.d.clone();
        let mut c_path = Vec::with_capacity(t_len);
        let mut a_path = Vec::with_capacity(t_len);
        for p in &policies {
            c_path.push(dot(&d, &p.c));
            a_path.push(dot(&d, &p.a));
            d = self.forward(&d, &self.lottery(&p.a));
        }
        (c_path, a_path)
    }
}

pub(super) fn max_abs_diff(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).fold(0.0, |m, (x, y)| m.max((x - y).abs()))
}
