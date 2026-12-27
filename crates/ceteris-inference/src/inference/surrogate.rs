//! Neural surrogate of one simulator output (ADR 0053; #764): a deep ensemble (Lakshminarayanan,
//! Pritzel and Blundell 2017) of tanh networks, each with a Gaussian head trained by its negative
//! log likelihood. It predicts what [`super::gp::Gp`] predicts, the emulated mean and the
//! variance of a run about it: the ensemble's mixture mean and variance, which carry the
//! simulator's own jitter (each member's variance) and the emulator's uncertainty (the spread of
//! the members' means). Members train in parallel, each serially on its own Philox streams, and
//! are combined in member order, so a trained ensemble is the same bit for bit on any thread
//! count.

use ceteris_core::rng::Stream;
use rayon::prelude::*;

use super::Bounds;
use super::design::{SURROGATE, stream};
use super::digest::digest;
use super::gp::Gp;
use super::nn::{Adam, Mlp};

/// What history matching needs of an emulator: at `x`, the emulated mean of the output and the
/// variance of a run about it.
pub trait Emulator {
    /// The emulated mean and the variance of a run about it at `x`, in output units.
    fn predict(&self, x: &[f64]) -> (f64, f64);
}

impl Emulator for Gp {
    fn predict(&self, x: &[f64]) -> (f64, f64) {
        Gp::predict(self, x)
    }
}

/// Floor on a member's variance, in standardised output units.
const MIN_VAR: f64 = 1e-6;

/// Training settings: the ensemble size and learning rate are the paper's defaults; the layers,
/// batch and stopping rule are those of [`super::npe::Config`].
#[derive(Clone, Debug)]
pub struct Config {
    /// Networks in the ensemble.
    pub members: usize,
    /// Hidden layer widths.
    pub hidden: Vec<usize>,
    /// Minibatch size.
    pub batch: usize,
    /// Adam's learning rate.
    pub rate: f64,
    /// Share of the design points held out for early stopping.
    pub validation: f64,
    /// Epochs without a better validation loss before a member stops.
    pub patience: usize,
    /// Epochs at most.
    pub max_epochs: usize,
    /// Seed of every stream.
    pub seed: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            members: 5,
            hidden: vec![50, 50],
            batch: 200,
            rate: 1e-3,
            validation: 0.1,
            patience: 20,
            max_epochs: 1000,
            seed: 0,
        }
    }
}

/// A trained ensemble.
#[derive(Clone, Debug)]
pub struct Ensemble {
    bounds: Bounds,
    nets: Vec<Mlp>,
    mean: f64,
    scale: f64,
    /// Each member's epochs trained.
    pub epochs: Vec<usize>,
    /// Each member's mean negative log likelihood of the held-out points at its kept weights,
    /// in standardised output units.
    pub validation_loss: Vec<f64>,
}

fn softplus(s: f64) -> f64 {
    if s > 30.0 {
        s
    } else {
        libm::log1p(libm::exp(s))
    }
}

fn sigmoid(s: f64) -> f64 {
    1.0 / (1.0 + libm::exp(-s))
}

/// The Gaussian head: output `o = (mu, s)` is the mean and, through softplus, the variance.
/// Returns the negative log likelihood of `y` without its constant; with `grad`, adds `scale`
/// times its gradient in `o`.
pub fn gaussian_nll(o: &[f64], y: f64, grad: Option<(&mut [f64], f64)>) -> f64 {
    let (mu, s) = (o[0], o[1]);
    let var = softplus(s) + MIN_VAR;
    let r = y - mu;
    if let Some((g, scale)) = grad {
        g[0] += scale * (-r / var);
        g[1] += scale * (0.5 / var - 0.5 * r * r / (var * var)) * sigmoid(s);
    }
    0.5 * libm::log(var) + 0.5 * r * r / var
}

/// Trains on simulator outputs `y` at inputs `x` inside `bounds`. Each member holds out the same
/// last `validation` share, runs Adam on minibatches of the rest in its own order each epoch, and
/// keeps the weights with the least held-out loss.
pub fn train(bounds: &Bounds, x: &[Vec<f64>], y: &[f64], cfg: &Config) -> Result<Ensemble, String> {
    let n = x.len();
    let held = (cfg.validation * n as f64).round() as usize;
    if n != y.len() || held == 0 || held >= n || cfg.members == 0 || cfg.batch == 0 {
        return Err(format!(
            "{n} inputs and {} outputs: need equal counts, a held-out and a training point, a member and a batch",
            y.len()
        ));
    }
    if cfg.max_epochs == 0 || !(cfg.rate.is_finite() && cfg.rate > 0.0) {
        return Err(format!(
            "max_epochs {} and rate {}: need an epoch and a finite positive learning rate",
            cfg.max_epochs, cfg.rate
        ));
    }
    if let Some(i) = (0..n).find(|&i| x[i].len() != bounds.dim() || !y[i].is_finite()) {
        return Err(format!(
            "point {i}: not {} inputs and a finite output",
            bounds.dim()
        ));
    }
    let us: Vec<Vec<f64>> = x.iter().map(|v| bounds.to_unit(v)).collect();
    let mean = ceteris_core::reduce::fixed_sum(y) / n as f64;
    let sq: Vec<f64> = y.iter().map(|v| (v - mean) * (v - mean)).collect();
    let sd = (ceteris_core::reduce::fixed_sum(&sq) / n as f64).sqrt();
    let scale = if sd > 0.0 { sd } else { 1.0 };
    let ys: Vec<f64> = y.iter().map(|v| (v - mean) / scale).collect();
    let mut sizes = vec![bounds.dim()];
    sizes.extend(&cfg.hidden);
    sizes.push(2);
    let members: Vec<(Mlp, usize, f64)> = (0..cfg.members)
        .into_par_iter()
        .map(|m| member(&sizes, &us, &ys, held, m, cfg))
        .collect::<Result<_, String>>()?;
    let mut nets = Vec::new();
    let mut epochs = Vec::new();
    let mut validation_loss = Vec::new();
    for (net, e, v) in members {
        nets.push(net);
        epochs.push(e);
        validation_loss.push(v);
    }
    Ok(Ensemble {
        bounds: bounds.clone(),
        nets,
        mean,
        scale,
        epochs,
        validation_loss,
    })
}

/// Member `m`: initial weights from stage 0, index `m`; epoch `e`'s order from stage `1 + m`,
/// index `e`.
fn member(
    sizes: &[usize],
    us: &[Vec<f64>],
    ys: &[f64],
    held: usize,
    m: usize,
    cfg: &Config,
) -> Result<(Mlp, usize, f64), String> {
    let n = us.len();
    let train_n = n - held;
    let mut net = Mlp::new(sizes, &mut stream(cfg.seed, SURROGATE, 0, m as u32))?;
    let mut adam = Adam::new(net.params.len(), cfg.rate);
    let mut best = (f64::INFINITY, net.params.clone());
    let mut epochs = 0;
    let mut since = 0;
    for epoch in 0..cfg.max_epochs {
        epochs = epoch + 1;
        let order = shuffled(
            train_n,
            &mut stream(cfg.seed, SURROGATE, 1 + m as u32, epoch as u32),
        );
        for chunk in order.chunks(cfg.batch) {
            let mut grad = vec![0.0; net.params.len()];
            let scale = 1.0 / chunk.len() as f64;
            for &i in chunk {
                let trace = net.forward(&us[i]);
                let mut g_out = [0.0; 2];
                gaussian_nll(trace.output(), ys[i], Some((&mut g_out, scale)));
                net.backward(&trace, &g_out, &mut grad);
            }
            adam.step(&mut net.params, &grad);
        }
        let losses: Vec<f64> = (train_n..n)
            .map(|i| gaussian_nll(net.forward(&us[i]).output(), ys[i], None))
            .collect();
        let val = ceteris_core::reduce::fixed_sum(&losses) / held as f64;
        if val < best.0 {
            best = (val, net.params.clone());
            since = 0;
        } else {
            since += 1;
            if since >= cfg.patience {
                break;
            }
        }
    }
    net.params = best.1;
    Ok((net, epochs, best.0))
}

fn shuffled(n: usize, s: &mut Stream) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let j = ((s.uniform() * (i + 1) as f64) as usize).min(i);
        v.swap(i, j);
    }
    v
}

impl Ensemble {
    /// The mixture's mean and variance at `x`, in output units.
    pub fn predict(&self, x: &[f64]) -> (f64, f64) {
        let u = self.bounds.to_unit(x);
        let k = self.nets.len() as f64;
        let mut mus = Vec::with_capacity(self.nets.len());
        let mut seconds = Vec::with_capacity(self.nets.len());
        for net in &self.nets {
            let t = net.forward(&u);
            let o = t.output();
            let var = softplus(o[1]) + MIN_VAR;
            mus.push(o[0]);
            seconds.push(var + o[0] * o[0]);
        }
        let m = ceteris_core::reduce::fixed_sum(&mus) / k;
        let var = (ceteris_core::reduce::fixed_sum(&seconds) / k - m * m).max(MIN_VAR);
        (m * self.scale + self.mean, var * self.scale * self.scale)
    }

    /// SHA-256 of the weights and the output's standardisation.
    pub fn digest(&self) -> String {
        let mut parts: Vec<&[f64]> = self.nets.iter().map(|n| n.params.as_slice()).collect();
        let shift = [self.mean, self.scale];
        parts.push(&shift);
        digest(&parts)
    }
}

impl Emulator for Ensemble {
    fn predict(&self, x: &[f64]) -> (f64, f64) {
        Ensemble::predict(self, x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gaussian_head_gradient_matches_central_differences() {
        for (o, y) in [([0.3, -0.7], 1.1), ([-1.2, 2.0], -0.4), ([0.0, 0.0], 0.0)] {
            let mut g = [0.0; 2];
            gaussian_nll(&o, y, Some((&mut g, 1.0)));
            for j in 0..2 {
                let h = 1e-6;
                let (mut a, mut b) = (o, o);
                a[j] += h;
                b[j] -= h;
                let fd = (gaussian_nll(&a, y, None) - gaussian_nll(&b, y, None)) / (2.0 * h);
                assert!((g[j] - fd).abs() < 1e-7, "o {o:?} y {y} coordinate {j}");
            }
        }
    }

    /// No epoch, or a learning rate that is not finite and positive, would return the initial
    /// weights as trained (#1514).
    #[test]
    fn training_refuses_no_epoch_and_a_bad_learning_rate() {
        let b = Bounds::new(vec![0.0], vec![1.0]).unwrap();
        let x: Vec<Vec<f64>> = (0..20).map(|i| vec![i as f64 / 19.0]).collect();
        let y: Vec<f64> = x.iter().map(|v| v[0]).collect();
        let bad = [
            Config {
                max_epochs: 0,
                ..Config::default()
            },
            Config {
                rate: 0.0,
                ..Config::default()
            },
            Config {
                rate: -1e-3,
                ..Config::default()
            },
            Config {
                rate: f64::NAN,
                ..Config::default()
            },
        ];
        for cfg in &bad {
            let e = train(&b, &x, &y, cfg).unwrap_err();
            assert!(e.contains("learning rate"), "{e}");
        }
    }

    #[test]
    fn the_mixture_variance_includes_the_spread_of_the_members() {
        let b = Bounds::new(vec![0.0], vec![1.0]).unwrap();
        let x: Vec<Vec<f64>> = (0..60).map(|i| vec![i as f64 / 59.0]).collect();
        let y: Vec<f64> = x.iter().map(|v| v[0]).collect();
        let cfg = Config {
            max_epochs: 5,
            ..Config::default()
        };
        let e = train(&b, &x, &y, &cfg).unwrap();
        let u = [0.5];
        let k = e.nets.len() as f64;
        let mus: Vec<f64> = e.nets.iter().map(|n| n.forward(&u).output()[0]).collect();
        let m = mus.iter().sum::<f64>() / k;
        let spread = mus.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / k;
        let (_, var) = e.predict(&[0.5]);
        assert!(var / (e.scale * e.scale) >= spread - 1e-12);
    }
}
