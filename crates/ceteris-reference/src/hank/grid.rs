//! Discretization of the household problem: the Rouwenhorst income chain and the asset grid.

/// Income chain: states `e` with mean 1 under `stationary`, transition `pi` row-major
/// (`pi[i * n + j]` is the probability of moving from state i to j).
pub struct IncomeChain {
    pub e: Vec<f64>,
    pub pi: Vec<f64>,
    pub stationary: Vec<f64>,
}

impl IncomeChain {
    pub fn n(&self) -> usize {
        self.e.len()
    }

    /// One state with `e = 1`: no idiosyncratic risk.
    pub fn degenerate() -> Self {
        Self {
            e: vec![1.0],
            pi: vec![1.0],
            stationary: vec![1.0],
        }
    }

    /// Rouwenhorst (1995) chain for log income with persistence `rho` and unconditional
    /// standard deviation `sd`, on `n >= 2` states, scaled so that mean income is 1.
    pub fn rouwenhorst(n: usize, rho: f64, sd: f64) -> Self {
        assert!(n >= 2, "Rouwenhorst needs at least two states");
        let p = (1.0 + rho) / 2.0;
        let mut pi = vec![p, 1.0 - p, 1.0 - p, p];
        for m in 3..=n {
            let k = m - 1;
            let mut next = vec![0.0; m * m];
            for i in 0..k {
                for j in 0..k {
                    let x = pi[i * k + j];
                    next[i * m + j] += p * x;
                    next[i * m + j + 1] += (1.0 - p) * x;
                    next[(i + 1) * m + j] += (1.0 - p) * x;
                    next[(i + 1) * m + j + 1] += p * x;
                }
            }
            for i in 1..k {
                for j in 0..m {
                    next[i * m + j] /= 2.0;
                }
            }
            pi = next;
        }
        // Stationary law of the symmetric chain is binomial(n - 1, 1/2).
        let mut stationary = vec![1.0];
        for _ in 1..n {
            let mut b = vec![0.0; stationary.len() + 1];
            for (i, x) in stationary.iter().enumerate() {
                b[i] += x / 2.0;
                b[i + 1] += x / 2.0;
            }
            stationary = b;
        }
        let half = sd * ((n - 1) as f64).sqrt();
        let step = 2.0 * half / (n - 1) as f64;
        let raw: Vec<f64> = (0..n).map(|i| libm::exp(-half + step * i as f64)).collect();
        let mean: f64 = raw.iter().zip(&stationary).map(|(x, w)| x * w).sum();
        let e = raw.iter().map(|x| x / mean).collect();
        Self { e, pi, stationary }
    }
}

/// Double-exponential grid on `[amin, amax]` with `n` points, dense near `amin`.
pub fn asset_grid(amin: f64, amax: f64, n: usize) -> Vec<f64> {
    let top = libm::log(1.0 + libm::log(1.0 + amax - amin));
    let mut g: Vec<f64> = (0..n)
        .map(|i| {
            let u = top * i as f64 / (n - 1) as f64;
            amin + libm::exp(libm::exp(u) - 1.0) - 1.0
        })
        .collect();
    g[0] = amin;
    g[n - 1] = amax;
    g
}
