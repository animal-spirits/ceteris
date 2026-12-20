//! The in-tree network of RFC 0379 (ADRs 0427, 0428): a tanh multilayer perceptron, Adam, and
//! the Gaussian-mixture density head of neural posterior estimation, each backward pass written
//! by hand and tested against central differences. Every sum runs serially in index order, and
//! initial weights come from a caller's Philox stream, so a trained network is the same bit for
//! bit on any machine and thread count.

use ceteris_core::rng::Stream;

/// A dense network: tanh on every hidden layer, the output layer linear. Weights are one flat
/// vector, layer by layer, each layer's `out x in` matrix row by row and then its biases.
#[derive(Clone, Debug, PartialEq)]
pub struct Mlp {
    sizes: Vec<usize>,
    /// The flat weights and biases.
    pub params: Vec<f64>,
}

/// Each layer's input, kept by [`Mlp::forward`] for [`Mlp::backward`]; the last entry is the
/// output.
pub struct Trace(Vec<Vec<f64>>);

impl Mlp {
    /// `sizes[0]` inputs, hidden layers, `sizes[last]` outputs. Weights are Glorot uniform
    /// (Glorot and Bengio 2010) from `s`, biases zero.
    pub fn new(sizes: &[usize], s: &mut Stream) -> Result<Self, String> {
        if sizes.len() < 2 || sizes.contains(&0) {
            return Err(format!(
                "layer sizes {sizes:?}: need two or more, none empty"
            ));
        }
        let mut params = Vec::new();
        for w in sizes.windows(2) {
            let a = (6.0 / (w[0] + w[1]) as f64).sqrt();
            params.extend((0..w[0] * w[1]).map(|_| a * (2.0 * s.uniform() - 1.0)));
            params.extend(std::iter::repeat_n(0.0, w[1]));
        }
        Ok(Self {
            sizes: sizes.to_vec(),
            params,
        })
    }

    /// The number of outputs.
    pub fn outputs(&self) -> usize {
        self.sizes[self.sizes.len() - 1]
    }

    /// The output for `x`, with the trace its backward pass needs.
    pub fn forward(&self, x: &[f64]) -> Trace {
        let mut trace = vec![x.to_vec()];
        let mut at = 0;
        let last = self.sizes.len() - 2;
        for (l, w) in self.sizes.windows(2).enumerate() {
            let (n_in, n_out) = (w[0], w[1]);
            let input = &trace[l];
            let bias = at + n_in * n_out;
            let out: Vec<f64> = (0..n_out)
                .map(|o| {
                    let row = &self.params[at + o * n_in..at + (o + 1) * n_in];
                    let mut z = self.params[bias + o];
                    for (wi, xi) in row.iter().zip(input) {
                        z += wi * xi;
                    }
                    if l == last { z } else { libm::tanh(z) }
                })
                .collect();
            trace.push(out);
            at = bias + n_out;
        }
        Trace(trace)
    }

    /// Adds to `grad` the gradient of a loss whose gradient in the output of `trace` is `dout`.
    pub fn backward(&self, trace: &Trace, dout: &[f64], grad: &mut [f64]) {
        let mut d = dout.to_vec();
        let mut at = self.params.len();
        let last = self.sizes.len() - 2;
        for (l, w) in self.sizes.windows(2).enumerate().rev() {
            let (n_in, n_out) = (w[0], w[1]);
            at -= n_in * n_out + n_out;
            let (input, output) = (&trace.0[l], &trace.0[l + 1]);
            if l != last {
                for (di, yi) in d.iter_mut().zip(output) {
                    *di *= 1.0 - yi * yi;
                }
            }
            let bias = at + n_in * n_out;
            let mut din = vec![0.0; n_in];
            for (o, &g) in d.iter().enumerate() {
                grad[bias + o] += g;
                let row = at + o * n_in..at + (o + 1) * n_in;
                for (((gw, w), x), dx) in grad[row.clone()]
                    .iter_mut()
                    .zip(&self.params[row])
                    .zip(input)
                    .zip(din.iter_mut())
                {
                    *gw += g * x;
                    *dx += g * w;
                }
            }
            d = din;
        }
    }
}

impl Trace {
    /// The network's output.
    pub fn output(&self) -> &[f64] {
        &self.0[self.0.len() - 1]
    }
}

/// Adam (Kingma and Ba 2015) with the paper's moment decays and epsilon.
#[derive(Clone, Debug)]
pub struct Adam {
    rate: f64,
    m: Vec<f64>,
    v: Vec<f64>,
    t: i32,
}

impl Adam {
    /// An optimiser for `n` parameters at learning rate `rate`.
    pub fn new(n: usize, rate: f64) -> Self {
        Self {
            rate,
            m: vec![0.0; n],
            v: vec![0.0; n],
            t: 0,
        }
    }

    /// One step of `params` down `grad`.
    pub fn step(&mut self, params: &mut [f64], grad: &[f64]) {
        const B1: f64 = 0.9;
        const B2: f64 = 0.999;
        self.t += 1;
        let (c1, c2) = (1.0 - B1.powi(self.t), 1.0 - B2.powi(self.t));
        for (((p, g), m), v) in params
            .iter_mut()
            .zip(grad)
            .zip(&mut self.m)
            .zip(&mut self.v)
        {
            *m = B1 * *m + (1.0 - B1) * g;
            *v = B2 * *v + (1.0 - B2) * g * g;
            *p -= self.rate * (*m / c1) / ((*v / c2).sqrt() + 1e-8);
        }
    }
}

/// A mixture of `k` full-covariance Gaussians in `d` dimensions read from a network's output
/// (Bishop 1994; the parametrisation of Papamakarios and Murray 2016): `k` logits, then `k`
/// means, then for each component the upper triangle, row by row, of `U` with `U'U` its
/// precision; `U`'s diagonal is the exponential of its entry, so the precision stays positive
/// definite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mixture {
    /// Components.
    pub k: usize,
    /// Dimensions.
    pub d: usize,
}

impl Mixture {
    fn tri(&self) -> usize {
        self.d * (self.d + 1) / 2
    }

    /// The network outputs the head reads.
    pub fn outputs(&self) -> usize {
        self.k * (1 + self.d + self.tri())
    }

    fn mean<'a>(&self, o: &'a [f64], c: usize) -> &'a [f64] {
        &o[self.k + c * self.d..self.k + (c + 1) * self.d]
    }

    fn factor_at(&self, c: usize) -> usize {
        self.k * (1 + self.d) + c * self.tri()
    }

    /// `U` of component `c` as a dense upper-triangular `d x d` matrix, row by row.
    fn factor(&self, o: &[f64], c: usize) -> Vec<f64> {
        let d = self.d;
        let mut u = vec![0.0; d * d];
        let mut at = self.factor_at(c);
        for i in 0..d {
            for j in i..d {
                u[i * d + j] = if i == j { libm::exp(o[at]) } else { o[at] };
                at += 1;
            }
        }
        u
    }

    fn log_weights(&self, o: &[f64]) -> Vec<f64> {
        let logits = &o[..self.k];
        let lse = log_sum_exp(logits);
        logits.iter().map(|l| l - lse).collect()
    }

    /// `ln p(theta)` under the mixture `o`; with `grad`, adds its gradient in `o` times `scale`.
    pub fn log_density(&self, o: &[f64], theta: &[f64], grad: Option<(&mut [f64], f64)>) -> f64 {
        let (k, d) = (self.k, self.d);
        let log_w = self.log_weights(o);
        let mut parts = Vec::with_capacity(k);
        let mut zs = Vec::with_capacity(k);
        for (c, lw) in log_w.iter().enumerate() {
            let u = self.factor(o, c);
            let delta: Vec<f64> = theta
                .iter()
                .zip(self.mean(o, c))
                .map(|(t, m)| t - m)
                .collect();
            let mut log_n = -0.5 * d as f64 * libm::log(2.0 * std::f64::consts::PI);
            let z: Vec<f64> = (0..d)
                .map(|i| {
                    log_n += libm::log(u[i * d + i]);
                    (i..d).fold(0.0, |acc, j| acc + u[i * d + j] * delta[j])
                })
                .collect();
            for zi in &z {
                log_n -= 0.5 * zi * zi;
            }
            parts.push(lw + log_n);
            zs.push((u, delta, z));
        }
        let total = log_sum_exp(&parts);
        if let Some((g, scale)) = grad {
            for (c, (u, delta, z)) in zs.iter().enumerate() {
                let r = libm::exp(parts[c] - total);
                g[c] += scale * (r - libm::exp(log_w[c]));
                let mean_at = k + c * d;
                let mut at = self.factor_at(c);
                for i in 0..d {
                    for j in i..d {
                        let du = -z[i] * delta[j];
                        g[at] += scale * r * if i == j { du * u[i * d + i] + 1.0 } else { du };
                        g[mean_at + j] += scale * r * u[i * d + j] * z[i];
                        at += 1;
                    }
                }
            }
        }
        total
    }

    /// A draw from the mixture `o`: a component by its weight, then `mean + U^-1 e`, `e` standard
    /// normal.
    pub fn sample(&self, o: &[f64], s: &mut Stream) -> Vec<f64> {
        let d = self.d;
        let u01 = s.uniform();
        let mut acc = 0.0;
        let log_w = self.log_weights(o);
        let c = log_w
            .iter()
            .position(|lw| {
                acc += libm::exp(*lw);
                u01 < acc
            })
            .unwrap_or(self.k - 1);
        let e: Vec<f64> = (0..d).map(|_| s.normal()).collect();
        let u = self.factor(o, c);
        let mut x = vec![0.0; d];
        for i in (0..d).rev() {
            let tail = (i + 1..d).fold(0.0, |acc, j| acc + u[i * d + j] * x[j]);
            x[i] = (e[i] - tail) / u[i * d + i];
        }
        x.iter()
            .zip(self.mean(o, c))
            .map(|(xi, m)| xi + m)
            .collect()
    }
}

fn log_sum_exp(xs: &[f64]) -> f64 {
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    max + libm::log(xs.iter().fold(0.0, |acc, x| acc + libm::exp(x - max)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference::design::stream;

    /// Largest error of `analytic` against central differences of `f`, relative to max(1, |fd|),
    /// with the SPEC's step `h = 1e-6 max(1, |p|)`.
    fn worst(params: &[f64], analytic: &[f64], f: impl Fn(&[f64]) -> f64) -> f64 {
        let mut worst: f64 = 0.0;
        for i in 0..params.len() {
            let h = 1e-6 * params[i].abs().max(1.0);
            let (mut up, mut down) = (params.to_vec(), params.to_vec());
            up[i] += h;
            down[i] -= h;
            let fd = (f(&up) - f(&down)) / (2.0 * h);
            worst = worst.max((analytic[i] - fd).abs() / fd.abs().max(1.0));
        }
        worst
    }

    #[test]
    fn mlp_backward_matches_central_differences() {
        let mut s = stream(1, 0xC1FF, 0, 0);
        let mut net = Mlp::new(&[3, 5, 4, 2], &mut s).unwrap();
        for p in net.params.iter_mut() {
            *p += 0.3 * s.normal();
        }
        let x = [0.4, -1.1, 0.7];
        let dout = [0.9, -0.6];
        let loss = |p: &[f64]| {
            let n = Mlp {
                sizes: net.sizes.clone(),
                params: p.to_vec(),
            };
            let y = n.forward(&x);
            y.output()[0] * dout[0] + y.output()[1] * dout[1]
        };
        let mut grad = vec![0.0; net.params.len()];
        net.backward(&net.forward(&x), &dout, &mut grad);
        let e = worst(&net.params, &grad, loss);
        assert!(e < 1e-6, "{e}");
    }

    #[test]
    fn mixture_gradient_matches_central_differences() {
        let mix = Mixture { k: 3, d: 3 };
        let mut s = stream(2, 0xC1FF, 0, 0);
        let o: Vec<f64> = (0..mix.outputs()).map(|_| 0.5 * s.normal()).collect();
        let theta = [0.3, -0.8, 1.2];
        let mut grad = vec![0.0; o.len()];
        mix.log_density(&o, &theta, Some((&mut grad, 1.0)));
        let e = worst(&o, &grad, |p| mix.log_density(p, &theta, None));
        assert!(e < 1e-6, "{e}");
    }

    #[test]
    fn one_component_is_the_gaussian_its_factor_names() {
        let mix = Mixture { k: 1, d: 2 };
        // U = [[2, 0.5], [0, 1]]: precision U'U = [[4, 1], [1, 1.25]].
        let o = [0.7, 1.0, -2.0, libm::log(2.0), 0.5, 0.0];
        let theta = [1.5, -1.0];
        let q = 4.0 * 0.25 + 2.0 * 0.5 + 1.25;
        let expect = -libm::log(2.0 * std::f64::consts::PI) + libm::log(2.0) - 0.5 * q;
        assert!((mix.log_density(&o, &theta, None) - expect).abs() < 1e-14);

        let mut s = stream(3, 0xC1FF, 0, 0);
        let n = 20_000;
        let draws: Vec<Vec<f64>> = (0..n).map(|_| mix.sample(&o, &mut s)).collect();
        let mean = |i: usize| draws.iter().map(|x| x[i]).sum::<f64>() / n as f64;
        let (m0, m1) = (mean(0), mean(1));
        let cov = |i: usize, j: usize, mi: f64, mj: f64| {
            draws.iter().map(|x| (x[i] - mi) * (x[j] - mj)).sum::<f64>() / n as f64
        };
        // Covariance (U'U)^-1 = [[1.25, -1], [-1, 4]] / 4.
        assert!(
            (m0 - 1.0).abs() < 0.02 && (m1 + 2.0).abs() < 0.04,
            "{m0} {m1}"
        );
        assert!((cov(0, 0, m0, m0) - 0.3125).abs() < 0.02);
        assert!((cov(0, 1, m0, m1) + 0.25).abs() < 0.02);
        assert!((cov(1, 1, m1, m1) - 1.0).abs() < 0.04);
    }

    #[test]
    fn adam_minimises_a_quadratic() {
        let mut p = vec![3.0, -2.0];
        let mut adam = Adam::new(2, 0.05);
        for _ in 0..2000 {
            let g = [2.0 * (p[0] - 1.0), 8.0 * (p[1] + 0.5)];
            adam.step(&mut p, &g);
        }
        assert!(
            (p[0] - 1.0).abs() < 1e-3 && (p[1] + 0.5).abs() < 1e-3,
            "{p:?}"
        );
    }
}
