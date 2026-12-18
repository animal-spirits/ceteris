//! Gaussian-process emulator of one simulator output (Sacks et al. 1989; Rasmussen and
//! Williams 2006, algorithm 2.1): constant mean, Matern 5/2 kernel (Stein 1999; Rasmussen and
//! Williams 2006, eq. 4.17) with one length scale per input on the unit cube, a nugget,
//! hyperparameters at the maximum of the log
//! marginal likelihood. Predicts a simulator output: the emulated mean and the variance of a run
//! about it, the latent variance plus the nugget, which carries the simulator's own jitter.

use super::Bounds;
use super::digest::digest;
use super::nelder_mead::minimise;

const LN_2PI: f64 = 1.837_877_066_409_345_3;
/// Hyperparameter box in logs: length scales, signal variance (standardised output), nugget.
const LOG_LEN: (f64, f64) = (-4.6, 2.3);
const LOG_SF2: (f64, f64) = (-6.9, 6.9);
const LOG_SN2: (f64, f64) = (-23.0, 0.0);

#[derive(Clone, Debug)]
pub struct Gp {
    bounds: Bounds,
    /// Training inputs on the unit cube.
    x: Vec<Vec<f64>>,
    mean: f64,
    scale: f64,
    /// `ln l_1 .. ln l_d, ln sf2, ln sn2`.
    theta: Vec<f64>,
    /// Lower Cholesky factor of K + sn2 I, row-major.
    chol: Vec<f64>,
    /// (K + sn2 I)^-1 y on the standardised output.
    alpha: Vec<f64>,
    pub log_likelihood: f64,
}

fn clamp_theta(theta: &[f64]) -> Vec<f64> {
    let d = theta.len() - 2;
    theta
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            let (lo, hi) = if i < d {
                LOG_LEN
            } else if i == d {
                LOG_SF2
            } else {
                LOG_SN2
            };
            t.clamp(lo, hi)
        })
        .collect()
}

fn kernel(a: &[f64], b: &[f64], theta: &[f64]) -> f64 {
    let d = a.len();
    let mut r2 = 0.0;
    for i in 0..d {
        let z = (a[i] - b[i]) / libm::exp(theta[i]);
        r2 += z * z;
    }
    let r = libm::sqrt(5.0 * r2);
    libm::exp(theta[d]) * (1.0 + r + r * r / 3.0) * libm::exp(-r)
}

/// In-place lower Cholesky factor of the `n` by `n` row-major `a`; `None` if not positive.
fn cholesky(a: &mut [f64], n: usize) -> Option<()> {
    for j in 0..n {
        let mut s = a[j * n + j];
        for k in 0..j {
            s -= a[j * n + k] * a[j * n + k];
        }
        if s.is_nan() || s <= 0.0 {
            return None;
        }
        let ljj = libm::sqrt(s);
        a[j * n + j] = ljj;
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = s / ljj;
        }
        for k in j + 1..n {
            a[j * n + k] = 0.0;
        }
    }
    Some(())
}

/// Solves L z = b.
fn forward(l: &[f64], n: usize, b: &[f64]) -> Vec<f64> {
    let mut z = b.to_vec();
    for i in 0..n {
        for k in 0..i {
            z[i] -= l[i * n + k] * z[k];
        }
        z[i] /= l[i * n + i];
    }
    z
}

/// Solves L^T z = b.
fn backward(l: &[f64], n: usize, b: &[f64]) -> Vec<f64> {
    let mut z = b.to_vec();
    for i in (0..n).rev() {
        for k in i + 1..n {
            z[i] -= l[k * n + i] * z[k];
        }
        z[i] /= l[i * n + i];
    }
    z
}

/// Factor, alpha and log marginal likelihood at `theta`; `None` if K is not positive.
fn condition(x: &[Vec<f64>], y: &[f64], theta: &[f64]) -> Option<(Vec<f64>, Vec<f64>, f64)> {
    let n = x.len();
    let d = x[0].len();
    let sn2 = libm::exp(theta[d + 1]);
    let mut k = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let v = kernel(&x[i], &x[j], theta);
            k[i * n + j] = v;
            k[j * n + i] = v;
        }
        k[i * n + i] += sn2;
    }
    cholesky(&mut k, n)?;
    let alpha = backward(&k, n, &forward(&k, n, y));
    let mut lml = -0.5 * n as f64 * LN_2PI;
    for i in 0..n {
        lml -= 0.5 * y[i] * alpha[i] + libm::log(k[i * n + i]);
    }
    Some((k, alpha, lml))
}

impl Gp {
    /// Fits the emulator to simulator outputs `y` at inputs `x` inside `bounds`.
    pub fn fit(bounds: &Bounds, x: &[Vec<f64>], y: &[f64]) -> Result<Self, String> {
        let (n, d) = (x.len(), bounds.dim());
        if n < 2 || n != y.len() {
            return Err(format!("{n} inputs and {} outputs", y.len()));
        }
        if let Some(i) = (0..n).find(|&i| x[i].len() != d || !y[i].is_finite()) {
            return Err(format!("training point {i} is malformed or not finite"));
        }
        let unit: Vec<Vec<f64>> = x.iter().map(|p| bounds.to_unit(p)).collect();
        let mean = y.iter().sum::<f64>() / n as f64;
        let var = y.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n as f64;
        let scale = if var > 0.0 { libm::sqrt(var) } else { 1.0 };
        let ys: Vec<f64> = y.iter().map(|v| (v - mean) / scale).collect();
        let objective = |t: &[f64]| {
            let t = clamp_theta(t);
            condition(&unit, &ys, &t).map_or(f64::INFINITY, |(_, _, lml)| -lml)
        };
        let mut best: Option<(Vec<f64>, f64)> = None;
        for &(len, sn2) in &[(0.3, 1e-6), (1.0, 1e-6), (0.1, 1e-3)] {
            let mut x0 = vec![libm::log(len); d];
            x0.extend([0.0, libm::log(sn2)]);
            let (t, f) = minimise(objective, &x0, 1.0, 400 * (d + 2));
            if best.as_ref().is_none_or(|(_, bf)| f < *bf) {
                best = Some((t, f));
            }
        }
        let theta = clamp_theta(&best.expect("three starts").0);
        let (chol, alpha, log_likelihood) =
            condition(&unit, &ys, &theta).ok_or("no positive-definite fit")?;
        Ok(Self {
            bounds: bounds.clone(),
            x: unit,
            mean,
            scale,
            theta,
            chol,
            alpha,
            log_likelihood,
        })
    }

    /// Emulated simulator output at `x` and the variance of a run there about it (latent
    /// variance plus nugget; Rasmussen and Williams 2006, eq. 2.24 with the noise term), in
    /// output units.
    pub fn predict(&self, x: &[f64]) -> (f64, f64) {
        let u = self.bounds.to_unit(x);
        let n = self.x.len();
        let k: Vec<f64> = self
            .x
            .iter()
            .map(|xi| kernel(xi, &u, &self.theta))
            .collect();
        let m: f64 = k.iter().zip(&self.alpha).map(|(a, b)| a * b).sum();
        let v = forward(&self.chol, n, &k);
        let d = self.bounds.dim();
        let (sf2, sn2) = (libm::exp(self.theta[d]), libm::exp(self.theta[d + 1]));
        let var = (sf2 - v.iter().map(|z| z * z).sum::<f64>()).max(0.0) + sn2;
        (self.mean + self.scale * m, self.scale * self.scale * var)
    }

    /// Length scales on the unit cube, one per input.
    pub fn length_scales(&self) -> Vec<f64> {
        self.theta[..self.bounds.dim()]
            .iter()
            .map(|&t| libm::exp(t))
            .collect()
    }

    pub fn digest(&self) -> String {
        digest(&[&self.theta, &self.alpha, &[self.mean, self.scale]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference::design::latin_hypercube;

    #[test]
    fn interpolates_its_training_points() {
        let b = Bounds::new(vec![0.0], vec![1.0]).unwrap();
        let x: Vec<Vec<f64>> = (0..8).map(|i| vec![i as f64 / 7.0]).collect();
        let y: Vec<f64> = x.iter().map(|p| libm::sin(6.0 * p[0])).collect();
        let gp = Gp::fit(&b, &x, &y).unwrap();
        for (p, v) in x.iter().zip(&y) {
            let (m, var) = gp.predict(p);
            assert!((m - v).abs() < 1e-3, "{m} vs {v}");
            assert!(var < 1e-4, "{var}");
        }
    }

    #[test]
    fn predicts_a_smooth_function_off_the_design() {
        let b = Bounds::new(vec![-1.0, 0.0], vec![1.0, 2.0]).unwrap();
        let f = |p: &[f64]| libm::exp(p[0]) * libm::cos(p[1]);
        let x = latin_hypercube(&b, 30, 7, 0);
        let y: Vec<f64> = x.iter().map(|p| f(p)).collect();
        let gp = Gp::fit(&b, &x, &y).unwrap();
        // Recorded on the first run: one edge point missed at 4.2 sd (error 1.3e-3, sd 3.1e-4);
        // the squared-exponential kernel is known to be overconfident near the box edges. Under
        // the Matern 5/2 kernel (RFC RFCNUM) the largest error is 0.026 at an edge point, so the
        // bound moved from 0.02, set for the squared-exponential kernel, to 0.04.
        let mut inside = 0;
        for p in latin_hypercube(&b, 20, 8, 0) {
            let (m, var) = gp.predict(&p);
            assert!((m - f(&p)).abs() < 0.04, "{p:?}: {m} vs {}", f(&p));
            if (m - f(&p)).abs() < 3.0 * libm::sqrt(var) + 1e-6 {
                inside += 1;
            }
        }
        assert!(inside >= 18, "{inside} of 20 inside 3 sd");
    }
}
