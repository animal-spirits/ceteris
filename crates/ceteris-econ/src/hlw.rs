//! Endogenous neutral rate (P5 Branch B3, spec/09 9.3, ADRs 0176 and 0875): the one-sided
//! Kalman filter of Holston, Laubach and Williams' (2023) quarterly stage-3 model. Once a year a
//! central bank runs it over the year's four quarters and takes the last one's r* as its rule's
//! intercept. Parameters and the start covariance are inputs from HLW's own run ([`Estimate`],
//! ADRs 0877 and 0878); none is estimated here, and HLW's COVID terms are left out (ADR 0879).
//! Wired into the monetary system 230 (`monetary::Policy::with_hlw`), off by default until the
//! estimates are in the pack (ADR 0880, #1677).
//!
//! The model, `t` in quarters, `y` the log of real output, `pi`, `r`, `g`, `z` and `r*` annual
//! rates as fractions:
//! `y_t = y*_t + a1 (y_{t-1} - y*_{t-1}) + a2 (y_{t-2} - y*_{t-2})
//!        + a_r/2 (r_{t-1} - r*_{t-1} + r_{t-2} - r*_{t-2}) + e_y`,
//! `pi_t = b_pi pi_{t-1} + (1 - b_pi) (pi_{t-2} + pi_{t-3} + pi_{t-4}) / 3
//!         + b_y (y_{t-1} - y*_{t-1}) + e_pi`,
//! `y*_t = y*_{t-1} + g_{t-1} / 4 + e_ystar`, `g_t = g_{t-1} + e_g`, `z_t = z_{t-1} + e_z`,
//! `r*_t = c g_t + z_t`.

const N: usize = 9;
// State: [y*_t, y*_{t-1}, y*_{t-2}, g_t, g_{t-1}, g_{t-2}, z_t, z_{t-1}, z_{t-2}].
type Vector = [f64; N];
/// A covariance of the filter's state: trend output, trend growth and z, each at the quarter and
/// its two lags.
pub type Matrix = [[f64; N]; N];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HlwParams {
    pub a1: f64,
    pub a2: f64,
    /// Interest-rate sensitivity of the output gap (negative).
    pub a_r: f64,
    pub b_pi: f64,
    pub b_y: f64,
    /// Loading of r* on trend growth.
    pub c: f64,
    pub sigma_y_gap: f64,
    pub sigma_pi: f64,
    pub sigma_y_star: f64,
    pub sigma_g: f64,
    pub sigma_z: f64,
}

/// One economy's row of HLW's run: the parameters, trend growth at the start (an annual rate) and
/// the covariance of the state at the start (ADRs 0877, 0878 and 0900).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    /// The model's parameters.
    pub params: HlwParams,
    /// Trend growth at the start.
    pub g0: f64,
    /// Covariance of the state at the start.
    pub cov: Matrix,
}

/// One quarter's observation (ADR 0876): log real output against the base, annualized inflation
/// and the ex ante real policy rate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Observation {
    pub y: f64,
    pub pi: f64,
    pub r: f64,
}

/// What the filter's next quarter reads of the past, the last quarter first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lags {
    y: [f64; 2],
    r: [f64; 2],
    pi: [f64; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct NeutralRateFilter {
    params: HlwParams,
    state: Vector,
    cov: Matrix,
    /// The covariance a start or restart takes (ADRs 0878 and 0881).
    cov0: Matrix,
    lags: Lags,
    frozen: bool,
}

impl NeutralRateFilter {
    /// A start from `r_star0` (P35) after the four quarters `past`, the last one first, with
    /// trend output at the output of the last three (a zero gap): the state is that of the last
    /// quarter, so the first update predicts the next (ADRs 0878, 0881 and 0882).
    pub fn new(estimate: &Estimate, r_star0: f64, past: &[Observation; 4]) -> Self {
        let Estimate { params, g0, cov } = *estimate;
        let z0 = r_star0 - params.c * g0;
        let [y0, y1, y2] = [past[0].y, past[1].y, past[2].y];
        Self {
            params,
            state: [y0, y1, y2, g0, g0, g0, z0, z0, z0],
            cov,
            cov0: cov,
            lags: Lags {
                y: [y0, y1],
                r: [past[0].r, past[1].r],
                pi: past.map(|o| o.pi),
            },
            frozen: false,
        }
    }

    /// A filter that ignores observations and keeps its initial estimate (status-quo path).
    pub fn frozen(estimate: &Estimate, r_star0: f64) -> Self {
        let estimate = Estimate {
            g0: 0.0,
            ..*estimate
        };
        Self::new(&estimate, r_star0, &[Observation::default(); 4]).freeze()
    }

    /// The same filter, ignoring observations until [`NeutralRateFilter::restart`].
    pub fn freeze(mut self) -> Self {
        self.frozen = true;
        self
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    /// Starts updating again from `r_star0` at the filter's trend growth and the start
    /// covariance, with the quarters `past`, the last one first, as its lags (a broken peg's
    /// fallback rule, #1308, ADR 0881).
    pub fn restart(&mut self, r_star0: f64, past: &[Observation; 4]) {
        let estimate = Estimate {
            params: self.params,
            g0: self.trend_growth(),
            cov: self.cov0,
        };
        *self = Self::new(&estimate, r_star0, past);
    }

    /// Flat snapshot form: params, state, covariance, start covariance, lags, frozen flag.
    pub fn encode(&self) -> Vec<f64> {
        let p = &self.params;
        let mut v = vec![
            p.a1,
            p.a2,
            p.a_r,
            p.b_pi,
            p.b_y,
            p.c,
            p.sigma_y_gap,
            p.sigma_pi,
            p.sigma_y_star,
            p.sigma_g,
            p.sigma_z,
        ];
        v.extend(self.state);
        v.extend(self.cov.iter().flatten());
        v.extend(self.cov0.iter().flatten());
        v.extend(self.lags.y);
        v.extend(self.lags.r);
        v.extend(self.lags.pi);
        v.push(f64::from(u8::from(self.frozen)));
        v
    }

    pub const ENCODED_LEN: usize = 11 + N + 2 * N * N + 8 + 1;

    pub fn decode(v: &[f64; Self::ENCODED_LEN]) -> Self {
        let params = HlwParams {
            a1: v[0],
            a2: v[1],
            a_r: v[2],
            b_pi: v[3],
            b_y: v[4],
            c: v[5],
            sigma_y_gap: v[6],
            sigma_pi: v[7],
            sigma_y_star: v[8],
            sigma_g: v[9],
            sigma_z: v[10],
        };
        let matrix =
            |at: usize| std::array::from_fn(|i| std::array::from_fn(|j| v[at + i * N + j]));
        let o = 11 + N + 2 * N * N;
        Self {
            params,
            state: std::array::from_fn(|i| v[11 + i]),
            cov: matrix(11 + N),
            cov0: matrix(11 + N + N * N),
            lags: Lags {
                y: [v[o], v[o + 1]],
                r: [v[o + 2], v[o + 3]],
                pi: std::array::from_fn(|k| v[o + 4 + k]),
            },
            frozen: v[o + 8] != 0.0,
        }
    }

    /// Current estimate of r* (the rule's intercept).
    pub fn r_star(&self) -> f64 {
        self.params.c * self.state[3] + self.state[6]
    }

    pub fn trend_growth(&self) -> f64 {
        self.state[3]
    }

    /// Filtered output gap at the last update.
    pub fn output_gap(&self) -> f64 {
        self.lags.y[0] - self.state[0]
    }

    /// Advances one quarter with its observation; returns the new r* estimate.
    pub fn update(&mut self, obs: Observation) -> f64 {
        if self.frozen {
            return self.r_star();
        }
        let p = &self.params;
        let lag = self.lags;

        // Predict.
        let mut f = [[0.0; N]; N];
        f[0][0] = 1.0; // y*_t = y*_{t-1} + g_{t-1} / 4; the old state's index 3 is last quarter's g
        f[0][3] = 0.25;
        f[1][0] = 1.0;
        f[2][1] = 1.0;
        f[3][3] = 1.0;
        f[4][3] = 1.0;
        f[5][4] = 1.0;
        f[6][6] = 1.0;
        f[7][6] = 1.0;
        f[8][7] = 1.0;
        let x_pred = mat_vec(&f, &self.state);
        let mut q = [[0.0; N]; N];
        q[0][0] = p.sigma_y_star.powi(2);
        q[3][3] = p.sigma_g.powi(2);
        q[6][6] = p.sigma_z.powi(2);
        let mut p_pred = mat_mul(&mat_mul(&f, &self.cov), &transpose(&f));
        for i in 0..N {
            p_pred[i][i] += q[i][i];
        }

        // Observation equations as v = H x + e.
        let mut h = [[0.0; N]; 2];
        h[0][0] = 1.0;
        h[0][1] = -p.a1;
        h[0][2] = -p.a2;
        let half_ar = p.a_r / 2.0;
        h[0][4] = -half_ar * p.c;
        h[0][7] = -half_ar;
        h[0][5] = -half_ar * p.c;
        h[0][8] = -half_ar;
        h[1][1] = -p.b_y;
        let v = [
            obs.y - p.a1 * lag.y[0] - p.a2 * lag.y[1] - half_ar * (lag.r[0] + lag.r[1]),
            obs.pi
                - p.b_pi * lag.pi[0]
                - (1.0 - p.b_pi) * (lag.pi[1] + lag.pi[2] + lag.pi[3]) / 3.0
                - p.b_y * lag.y[0],
        ];
        let r_diag = [p.sigma_y_gap.powi(2), p.sigma_pi.powi(2)];

        // Innovation covariance S = H P H' + R (2x2) and gain K = P H' S^-1.
        let ph_t: [[f64; 2]; N] = std::array::from_fn(|i| {
            std::array::from_fn(|j| (0..N).map(|k| p_pred[i][k] * h[j][k]).sum())
        });
        let mut s = [[0.0; 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                s[i][j] = (0..N).map(|k| h[i][k] * ph_t[k][j]).sum();
            }
            s[i][i] += r_diag[i];
        }
        let det = s[0][0] * s[1][1] - s[0][1] * s[1][0];
        let s_inv = [
            [s[1][1] / det, -s[0][1] / det],
            [-s[1][0] / det, s[0][0] / det],
        ];
        let k: [[f64; 2]; N] = std::array::from_fn(|i| {
            std::array::from_fn(|j| (0..2).map(|m| ph_t[i][m] * s_inv[m][j]).sum())
        });
        let innov: [f64; 2] =
            std::array::from_fn(|i| v[i] - (0..N).map(|j| h[i][j] * x_pred[j]).sum::<f64>());

        self.state = std::array::from_fn(|i| x_pred[i] + k[i][0] * innov[0] + k[i][1] * innov[1]);
        // P = (I - K H) P_pred
        let mut cov = p_pred;
        for i in 0..N {
            for j in 0..N {
                let kh: f64 = (0..2)
                    .map(|m| k[i][m] * (0..N).map(|l| h[m][l] * p_pred[l][j]).sum::<f64>())
                    .sum();
                cov[i][j] -= kh;
            }
        }
        self.cov = cov;
        self.lags = Lags {
            y: [obs.y, lag.y[0]],
            r: [obs.r, lag.r[0]],
            pi: [obs.pi, lag.pi[0], lag.pi[1], lag.pi[2]],
        };
        self.r_star()
    }
}

fn mat_vec(a: &Matrix, x: &Vector) -> Vector {
    std::array::from_fn(|i| (0..N).map(|j| a[i][j] * x[j]).sum())
}

fn mat_mul(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..N).map(|k| a[i][k] * b[k][j]).sum()))
}

fn transpose(a: &Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|j| a[j][i]))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// HLW (2023) Table 1's United States values in the filter's units (RFC 0543 D3), with
    /// stand-ins for the three it leaves out: a1 and a2 of its sum 0.936, and b_pi.
    pub(crate) const UNITED_STATES: HlwParams = HlwParams {
        a1: 1.53,
        a2: -0.594,
        a_r: -0.079,
        b_pi: 0.69,
        b_y: 0.073,
        c: 1.128,
        sigma_y_gap: 0.00452,
        sigma_pi: 0.00787,
        sigma_y_star: 0.005,
        sigma_g: 0.00145,
        sigma_z: 0.00118,
    };

    /// [`UNITED_STATES`] at trend growth `g0`, from a stand-in covariance: correlations falling
    /// with distance, standard deviations of 0.6% on trend output, 0.4 points on g and 0.5 on z.
    pub(crate) fn estimate(g0: f64) -> Estimate {
        let sd = |i: usize| [0.006, 0.004, 0.005][i / 3];
        let cov = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let rho = if i == j {
                    1.0
                } else {
                    0.3 / (1 + i.abs_diff(j)) as f64
                };
                rho * sd(i) * sd(j)
            })
        });
        Estimate {
            params: UNITED_STATES,
            g0,
            cov,
        }
    }

    fn obs(y: f64, pi: f64, r: f64) -> Observation {
        Observation { y, pi, r }
    }

    /// Four quarters of growth `g`, inflation 2% and real rate `r`, ending at output 0.
    fn steady_past(g: f64, r: f64) -> [Observation; 4] {
        std::array::from_fn(|k| obs(-(k as f64) * g / 4.0, 0.02, r))
    }

    /// The filter against an independent writing of the same model (equations by name, generic
    /// inverse, Joseph-form covariance; `docs/research/spikes/hlw-quarterly/reference.py`) over
    /// 24 quarters: r*, trend growth and the output gap at each fourth quarter.
    #[test]
    fn the_filter_equals_an_independent_writing_of_the_model() {
        let past = [
            obs(0.004, 0.021, 0.030),
            obs(0.001, 0.024, 0.027),
            obs(-0.002, 0.019, 0.0),
            obs(-0.006, 0.022, 0.0),
        ];
        let mut f = NeutralRateFilter::new(&estimate(0.03), 0.028, &past);
        let want = [
            [
                0.028860029077340203,
                0.030525141725358907,
                0.0021216503742132187,
            ],
            [
                0.027622319682926843,
                0.029776108413958256,
                -0.0015615678437594649,
            ],
            [
                0.02490617865926857,
                0.027644402348758267,
                -0.006120144749428277,
            ],
            [
                0.023580330935356532,
                0.02661122130721156,
                -0.0070529273556597105,
            ],
            [
                0.023956999681191124,
                0.027225147170423937,
                -0.002375408167180487,
            ],
            [
                0.024135098703623528,
                0.027027673123140396,
                0.008302149479005927,
            ],
        ];
        let six = |x: f64| (x * 1e6).round() / 1e6;
        for t in 0..24 {
            let u = f64::from(t);
            f.update(obs(
                six(0.004 + 0.0065 * (u + 1.0) + 0.01 * libm::sin(u / 3.0)),
                six(0.022 + 0.006 * libm::cos(u / 2.0)),
                six(0.03 - 0.0008 * u + 0.004 * libm::sin(u)),
            ));
            if t % 4 == 3 {
                let got = [f.r_star(), f.trend_growth(), f.output_gap()];
                for (g, w) in got.iter().zip(want[t as usize / 4]) {
                    assert!((g - w).abs() < 1e-12, "quarter {t}: {got:?}");
                }
            }
        }
    }

    #[test]
    fn frozen_filter_leaves_hashes_unchanged() {
        let mut f = NeutralRateFilter::frozen(&estimate(0.03), 0.02);
        for t in 0..30 {
            let o = obs(f64::from(t) * 0.01, 0.05, -0.01);
            assert_eq!(f.update(o).to_bits(), 0.02f64.to_bits());
        }
    }

    /// Output at trend, inflation at a constant rate and the real rate at r*: nothing to learn.
    #[test]
    fn steady_quarters_hold_the_estimate() {
        let mut f = NeutralRateFilter::new(&estimate(0.03), 0.025, &steady_past(0.03, 0.025));
        for t in 1..=80 {
            f.update(obs(f64::from(t) * 0.03 / 4.0, 0.02, 0.025));
        }
        assert!((f.r_star() - 0.025).abs() < 1e-12, "{}", f.r_star());
        assert!(f.output_gap().abs() < 1e-12);
    }

    /// Output that keeps growing at trend while the bank holds the real rate two points above
    /// the estimate says that r* is higher than thought.
    #[test]
    fn a_harmless_high_rate_raises_the_estimate() {
        let mut f = NeutralRateFilter::new(&estimate(0.03), 0.025, &steady_past(0.03, 0.025));
        let mut last = f.r_star();
        for year in 1..=10 {
            for q in 1..=4 {
                let t = f64::from(4 * (year - 1) + q);
                f.update(obs(t * 0.03 / 4.0, 0.02, 0.045));
            }
            assert!(f.r_star() > last, "year {year}");
            last = f.r_star();
        }
        assert!(last < 0.045, "{last}");
    }

    /// A restart is a start: the same filter as a new one at that rate, with the trend growth
    /// held and the start covariance, whatever it had learnt (ADR 0881).
    #[test]
    fn a_restart_is_a_new_start_with_the_growth_held() {
        let mut f = NeutralRateFilter::new(&estimate(0.03), 0.025, &steady_past(0.03, 0.025));
        for t in 1..=8 {
            f.update(obs(f64::from(t) * 0.004, 0.03, 0.01));
        }
        let past = [
            obs(0.04, 0.03, 0.01),
            obs(0.03, 0.025, 0.02),
            obs(0.02, 0.01, 0.03),
            obs(0.01, 0.04, 0.04),
        ];
        let held = f.trend_growth();
        let mut f = f.freeze();
        f.restart(0.031, &past);
        assert_eq!(f, NeutralRateFilter::new(&estimate(held), 0.031, &past));
        assert!((f.r_star() - 0.031).abs() < 1e-15);
        assert_eq!(f.output_gap(), 0.0);
    }

    #[test]
    fn a_filter_survives_its_flat_form() {
        let mut f = NeutralRateFilter::new(&estimate(0.03), 0.025, &steady_past(0.03, 0.025));
        for t in 1..=5 {
            f.update(obs(f64::from(t) * 0.004, 0.03, 0.01));
        }
        let flat: [f64; NeutralRateFilter::ENCODED_LEN] = f.encode().try_into().unwrap();
        assert_eq!(NeutralRateFilter::decode(&flat), f);
    }
}
