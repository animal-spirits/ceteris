//! Neural posterior estimation (Papamakarios and Murray 2016; ADR 0053; RFC 0400, ADRs 0492 and
//! 0493): a mixture density network, trained on simulations drawn from a uniform prior, maps summaries to a Gaussian
//! mixture over the parameters. One training round serves every observation (amortised); draws
//! outside the prior box are rejected. Simulations run in parallel on their own Philox streams;
//! training is serial, so a trained network reproduces bit for bit across thread counts.

use ceteris_core::rng::Stream;
use rayon::prelude::*;

use super::Bounds;
use super::design::{NPE, stream};
use super::digest::digest;
use super::mmd::{self, Check, Null};
use super::nn::{Adam, Mixture, Mlp};

/// Training settings; the defaults are the `sbi` package's for its mixture density network.
#[derive(Clone, Debug)]
pub struct Config {
    /// Simulations drawn from the prior.
    pub simulations: usize,
    /// Hidden layer widths.
    pub hidden: Vec<usize>,
    /// Mixture components.
    pub components: usize,
    /// Minibatch size.
    pub batch: usize,
    /// Adam's learning rate.
    pub rate: f64,
    /// Share of the simulations held out for early stopping.
    pub validation: f64,
    /// Epochs without a better validation loss before training stops.
    pub patience: usize,
    /// Epochs at most.
    pub max_epochs: usize,
    /// Sd of the Gaussian error added to each simulated summary before training, the
    /// Kennedy-O'Hagan scale `sqrt(V_obs + V_md)` of each target (`Target::scale`); empty for
    /// none.
    pub noise: Vec<f64>,
    /// Seed of every stream.
    pub seed: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            simulations: 1000,
            hidden: vec![50, 50],
            components: 10,
            batch: 200,
            rate: 5e-4,
            validation: 0.1,
            patience: 20,
            max_epochs: 1000,
            noise: Vec::new(),
            seed: 0,
        }
    }
}

/// A trained estimator of `p(theta | x)`.
#[derive(Clone, Debug)]
pub struct Npe {
    net: Mlp,
    mix: Mixture,
    prior: Bounds,
    x_shift: Standard,
    t_shift: Standard,
    /// The standardised training summaries, noise included, for the misspecification check.
    summaries: Vec<Vec<f64>>,
    /// Epochs trained.
    pub epochs: usize,
    /// The epoch whose weights were kept.
    pub best_epoch: usize,
    /// Mean negative log density of the held-out simulations at the kept weights, in
    /// standardised parameter units.
    pub validation_loss: f64,
}

/// Mean and sd of each coordinate over the training simulations; a coordinate with sd 0 is
/// centred only.
#[derive(Clone, Debug)]
struct Standard {
    mean: Vec<f64>,
    sd: Vec<f64>,
}

impl Standard {
    fn of(rows: &[Vec<f64>]) -> Self {
        let n = rows.len() as f64;
        let col = |j: usize| rows.iter().map(|r| r[j]).collect::<Vec<f64>>();
        let mean: Vec<f64> = (0..rows[0].len())
            .map(|j| ceteris_core::reduce::fixed_sum(&col(j)) / n)
            .collect();
        let sd = (0..rows[0].len())
            .map(|j| {
                let sq: Vec<f64> = col(j)
                    .iter()
                    .map(|v| (v - mean[j]) * (v - mean[j]))
                    .collect();
                let sd = (ceteris_core::reduce::fixed_sum(&sq) / n).sqrt();
                if sd > 0.0 { sd } else { 1.0 }
            })
            .collect();
        Self { mean, sd }
    }

    fn apply(&self, v: &[f64]) -> Vec<f64> {
        v.iter()
            .zip(&self.mean)
            .zip(&self.sd)
            .map(|((v, m), s)| (v - m) / s)
            .collect()
    }

    fn undo(&self, v: &[f64]) -> Vec<f64> {
        v.iter()
            .zip(&self.mean)
            .zip(&self.sd)
            .map(|((v, m), s)| v * s + m)
            .collect()
    }
}

/// Trains on `cfg.simulations` draws `theta` uniform in `prior` and `simulate(theta, stream)`.
/// The last `validation` share is held out; Adam runs on minibatches of the rest in an order
/// shuffled each epoch, and the weights with the least held-out loss are kept.
pub fn train<S>(simulate: S, prior: &Bounds, cfg: &Config) -> Result<Npe, String>
where
    S: Fn(&[f64], &mut Stream) -> Vec<f64> + Sync,
{
    let n = cfg.simulations;
    let held = (cfg.validation * n as f64).round() as usize;
    if held == 0 || held >= n || cfg.batch == 0 || cfg.components == 0 || cfg.max_epochs == 0 {
        return Err("need a held-out and a training simulation, a batch and a component".into());
    }
    if !(cfg.rate.is_finite() && cfg.rate > 0.0) {
        return Err(format!(
            "rate {}: need a finite positive learning rate",
            cfg.rate
        ));
    }
    let d = prior.dim();
    let sims: Vec<(Vec<f64>, Vec<f64>)> = (0..n)
        .into_par_iter()
        .map(|i| {
            let mut s = stream(cfg.seed, NPE, 0, i as u32);
            let u: Vec<f64> = (0..d).map(|_| s.uniform()).collect();
            let theta = prior.from_unit(&u);
            let mut x = simulate(&theta, &mut stream(cfg.seed, NPE, 1, i as u32));
            let mut e = stream(cfg.seed, NPE, 4, i as u32);
            for (v, sd) in x.iter_mut().zip(&cfg.noise) {
                *v += sd * e.normal();
            }
            (theta, x)
        })
        .collect();
    let width = sims[0].1.len();
    if !cfg.noise.is_empty()
        && (cfg.noise.len() != width || cfg.noise.iter().any(|s| !(*s >= 0.0 && s.is_finite())))
    {
        return Err(format!("noise needs {width} finite sds of 0 or more"));
    }
    if let Some(i) = sims
        .iter()
        .position(|(_, x)| x.len() != width || x.iter().any(|v| !v.is_finite()))
    {
        return Err(format!(
            "simulation {i}: summaries not {width} finite values"
        ));
    }
    let (thetas, xs): (Vec<_>, Vec<_>) = sims.into_iter().unzip();
    let x_shift = Standard::of(&xs);
    let t_shift = Standard::of(&thetas);
    let xs: Vec<Vec<f64>> = xs.iter().map(|x| x_shift.apply(x)).collect();
    let ts: Vec<Vec<f64>> = thetas.iter().map(|t| t_shift.apply(t)).collect();

    let mix = Mixture {
        k: cfg.components,
        d,
    };
    let mut sizes = vec![width];
    sizes.extend(&cfg.hidden);
    sizes.push(mix.outputs());
    let mut net = Mlp::new(&sizes, &mut stream(cfg.seed, NPE, 2, 0))?;
    let mut adam = Adam::new(net.params.len(), cfg.rate);
    let train_n = n - held;
    let loss = |net: &Mlp, i: usize| -mix.log_density(net.forward(&xs[i]).output(), &ts[i], None);

    let mut best = (f64::INFINITY, net.params.clone(), 0);
    let mut epochs = 0;
    for epoch in 0..cfg.max_epochs {
        epochs = epoch + 1;
        let order = shuffled(train_n, &mut stream(cfg.seed, NPE, 3, epoch as u32));
        for chunk in order.chunks(cfg.batch) {
            let mut grad = vec![0.0; net.params.len()];
            let scale = -1.0 / chunk.len() as f64;
            for &i in chunk {
                let trace = net.forward(&xs[i]);
                let mut g_out = vec![0.0; mix.outputs()];
                mix.log_density(trace.output(), &ts[i], Some((&mut g_out, scale)));
                net.backward(&trace, &g_out, &mut grad);
            }
            adam.step(&mut net.params, &grad);
        }
        let losses: Vec<f64> = (train_n..n).map(|i| loss(&net, i)).collect();
        let val = ceteris_core::reduce::fixed_sum(&losses) / held as f64;
        if val < best.0 {
            best = (val, net.params.clone(), epoch);
        } else if epoch - best.2 >= cfg.patience {
            break;
        }
    }
    if !best.0.is_finite() {
        return Err("no epoch gave a finite held-out loss".into());
    }
    net.params = best.1;
    Ok(Npe {
        net,
        mix,
        prior: prior.clone(),
        x_shift,
        t_shift,
        summaries: xs,
        epochs,
        best_epoch: best.2,
        validation_loss: best.0,
    })
}

/// `0..n` in an order drawn from `s` (Fisher and Yates).
fn shuffled(n: usize, s: &mut Stream) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let j = ((s.uniform() * (i + 1) as f64) as usize).min(i);
        v.swap(i, j);
    }
    v
}

impl Npe {
    /// `ln q(theta | x)` of the untruncated mixture, in parameter units.
    pub fn log_prob(&self, theta: &[f64], x: &[f64]) -> f64 {
        let o = self.net.forward(&self.x_shift.apply(x));
        let jacobian: f64 = self.t_shift.sd.iter().map(|s| libm::log(*s)).sum();
        self.mix
            .log_density(o.output(), &self.t_shift.apply(theta), None)
            - jacobian
    }

    /// `n` posterior draws given summaries `x`, those outside the prior rejected; an error when
    /// fewer than one draw in 1000 lands inside.
    pub fn sample(&self, x: &[f64], n: usize, s: &mut Stream) -> Result<Vec<Vec<f64>>, String> {
        let o = self.net.forward(&self.observed(x)?);
        let mut out = Vec::with_capacity(n);
        let tries = 1000 * n.max(1);
        for _ in 0..tries {
            if out.len() == n {
                break;
            }
            let theta = self.t_shift.undo(&self.mix.sample(o.output(), s));
            if self.prior.contains(&theta) {
                out.push(theta);
            }
        }
        if out.len() < n {
            return Err(format!(
                "{} of {tries} posterior draws fell inside the prior",
                out.len()
            ));
        }
        Ok(out)
    }

    /// The MMD null over the training summaries (noise included), in standardised units.
    pub fn null(&self, cfg: &mmd::Config) -> Result<Null, String> {
        Null::new(&self.summaries, cfg)
    }

    /// Whether summaries `x` lie outside what the model produces, by `null` (from [`Npe::null`]).
    pub fn check(&self, null: &Null, x: &[f64]) -> Result<Check, String> {
        null.test(&self.observed(x)?)
    }

    /// Summaries `x` standardised, or an error unless they are as many finite values as the
    /// training summaries.
    fn observed(&self, x: &[f64]) -> Result<Vec<f64>, String> {
        let width = self.x_shift.mean.len();
        if x.len() != width || x.iter().any(|v| !v.is_finite()) {
            return Err(format!("summaries are not {width} finite values"));
        }
        Ok(self.x_shift.apply(x))
    }

    /// [`Npe::sample`] after [`Npe::check`]; an error when the check flags `x`.
    pub fn sample_checked(
        &self,
        null: &Null,
        x: &[f64],
        n: usize,
        s: &mut Stream,
    ) -> Result<Vec<Vec<f64>>, String> {
        let check = self.check(null, x)?;
        if check.misspecified() {
            return Err(format!(
                "summaries outside the model: MMD p-value {:.4} below {}",
                check.p_value,
                mmd::LEVEL
            ));
        }
        self.sample(x, n, s)
    }

    /// Digest of the weights and standardisation.
    pub fn digest(&self) -> String {
        digest(&[
            &self.net.params,
            &self.x_shift.mean,
            &self.x_shift.sd,
            &self.t_shift.mean,
            &self.t_shift.sd,
            &[
                self.epochs as f64,
                self.best_epoch as f64,
                self.validation_loss,
            ],
        ])
    }
}
