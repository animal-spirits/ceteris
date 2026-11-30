//! Household Jacobians: the fake-news algorithm of Auclert, Bardoczy, Rognlie and Straub (2021),
//! and the brute-force Jacobian of the nonlinear transition that checks it.

use super::household::{Household, Policy, SteadyState, dot};
use super::matrix::Mat;

/// Finite-difference step of the backward iteration (RFC 0374: 1e-4 crossed the kinks of the
/// interpolation and the borrowing limit, an error of order h).
pub const H: f64 = 1e-6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    R,
    Z,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Output {
    C,
    A,
}

/// Jacobians of `C` and `A` to `r` and `z` over `T` periods.
pub struct HouseholdJacobians {
    pub c_r: Mat,
    pub c_z: Mat,
    pub a_r: Mat,
    pub a_z: Mat,
}

impl HouseholdJacobians {
    pub fn get(&self, o: Output, i: Input) -> &Mat {
        match (o, i) {
            (Output::C, Input::R) => &self.c_r,
            (Output::C, Input::Z) => &self.c_z,
            (Output::A, Input::R) => &self.a_r,
            (Output::A, Input::Z) => &self.a_z,
        }
    }
}

fn step_at(hh: &Household, ss: &SteadyState, va: &[f64], input: Option<Input>, dx: f64) -> Policy {
    let (r, z) = match input {
        Some(Input::R) => (ss.r + dx, ss.z),
        Some(Input::Z) => (ss.r, ss.z + dx),
        None => (ss.r, ss.z),
    };
    hh.step(va, r, z)
}

fn central(plus: &[f64], minus: &[f64]) -> Vec<f64> {
    plus.iter()
        .zip(minus)
        .map(|(p, m)| (p - m) / (2.0 * H))
        .collect()
}

/// Change in next period's distribution from a change `da` in the asset policy, holding the
/// steady-state distribution and lottery indices.
fn curly_d(hh: &Household, ss: &SteadyState, da: &[f64]) -> Vec<f64> {
    let (ne, na) = (hh.ne(), hh.na());
    let g = &hh.grid;
    let mut tilde = vec![0.0; ne * na];
    for e in 0..ne {
        for i in 0..na {
            let s = e * na + i;
            let j = ss.lottery.idx[s];
            let dw = -da[s] / (g[j + 1] - g[j]);
            tilde[e * na + j] += ss.d[s] * dw;
            tilde[e * na + j + 1] -= ss.d[s] * dw;
        }
    }
    hh.chain_forward(&tilde)
}

/// Fake-news Jacobians over `t_len` periods.
pub fn fake_news(hh: &Household, ss: &SteadyState, t_len: usize) -> HouseholdJacobians {
    let outputs = [Output::C, Output::A];
    let policy_of = |p: &Policy, o: Output| -> Vec<f64> {
        match o {
            Output::C => p.c.clone(),
            Output::A => p.a.clone(),
        }
    };
    // Expectation vectors E_k for each output, k = 0..T-2.
    let expectations: Vec<Vec<Vec<f64>>> = outputs
        .iter()
        .map(|&o| {
            let mut e = vec![policy_of(&ss.policy, o)];
            for _ in 1..t_len.saturating_sub(1) {
                let next = hh.expect(e.last().expect("nonempty"), &ss.lottery);
                e.push(next);
            }
            e
        })
        .collect();

    let mut mats = Vec::new();
    for input in [Input::R, Input::Z] {
        // curlyY[o][s], curlyD[s] for news of a shock s periods ahead.
        let mut curly_y = vec![Vec::with_capacity(t_len); outputs.len()];
        let mut curly_ds = Vec::with_capacity(t_len);
        let mut dva: Vec<f64> = Vec::new();
        for s in 0..t_len {
            let (plus, minus) = if s == 0 {
                let va = &ss.policy.va;
                (
                    step_at(hh, ss, va, Some(input), H),
                    step_at(hh, ss, va, Some(input), -H),
                )
            } else {
                let vp: Vec<f64> = ss
                    .policy
                    .va
                    .iter()
                    .zip(&dva)
                    .map(|(v, d)| v + H * d)
                    .collect();
                let vm: Vec<f64> = ss
                    .policy
                    .va
                    .iter()
                    .zip(&dva)
                    .map(|(v, d)| v - H * d)
                    .collect();
                (
                    step_at(hh, ss, &vp, None, 0.0),
                    step_at(hh, ss, &vm, None, 0.0),
                )
            };
            dva = central(&plus.va, &minus.va);
            for (k, &o) in outputs.iter().enumerate() {
                let dpol = central(&policy_of(&plus, o), &policy_of(&minus, o));
                curly_y[k].push(dot(&ss.d, &dpol));
            }
            let da = central(&plus.a, &minus.a);
            curly_ds.push(curly_d(hh, ss, &da));
        }
        for k in 0..outputs.len() {
            let mut j = Mat::zeros(t_len, t_len);
            for s in 0..t_len {
                let mut f = curly_y[k][s];
                for t in 0..t_len {
                    if t > 0 {
                        f = dot(&expectations[k][t - 1], &curly_ds[s]);
                    }
                    let prev = if t > 0 && s > 0 {
                        j.get(t - 1, s - 1)
                    } else {
                        0.0
                    };
                    j.set(t, s, prev + f);
                }
            }
            mats.push(j);
        }
    }
    let mut it = mats.into_iter();
    let (c_r, a_r, c_z, a_z) = (
        it.next().expect("c_r"),
        it.next().expect("a_r"),
        it.next().expect("c_z"),
        it.next().expect("a_z"),
    );
    HouseholdJacobians { c_r, c_z, a_r, a_z }
}

/// Column-by-column central differences of the nonlinear transition: `T` full transitions per
/// input and sign. Slow; for checking `fake_news` only.
pub fn brute_force(hh: &Household, ss: &SteadyState, t_len: usize, h: f64) -> HouseholdJacobians {
    let mut mats = Vec::new();
    for input in [Input::R, Input::Z] {
        let mut jc = Mat::zeros(t_len, t_len);
        let mut ja = Mat::zeros(t_len, t_len);
        for s in 0..t_len {
            let path = |dx: f64| {
                let mut r = vec![ss.r; t_len];
                let mut z = vec![ss.z; t_len];
                match input {
                    Input::R => r[s] += dx,
                    Input::Z => z[s] += dx,
                }
                hh.transition(ss, &r, &z)
            };
            let (cp, ap) = path(h);
            let (cm, am) = path(-h);
            for t in 0..t_len {
                jc.set(t, s, (cp[t] - cm[t]) / (2.0 * h));
                ja.set(t, s, (ap[t] - am[t]) / (2.0 * h));
            }
        }
        mats.push(jc);
        mats.push(ja);
    }
    let mut it = mats.into_iter();
    let (c_r, a_r, c_z, a_z) = (
        it.next().expect("c_r"),
        it.next().expect("a_r"),
        it.next().expect("c_z"),
        it.next().expect("a_z"),
    );
    HouseholdJacobians { c_r, c_z, a_r, a_z }
}
