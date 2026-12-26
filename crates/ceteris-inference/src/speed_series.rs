//! Annual country series of P9 Branch E2 and their pooled statistics (spec 15.2, ADRs 0432 to
//! 0434): what a run is read as for the kappa_w, delta_w and eta moments of
//! `specs/inference/PREREGISTRATION.md` section 3, and how per-member statistics pool with their
//! Monte Carlo error.

use ceteris_econ::EconWorld;

use crate::rho::slope;
use crate::speed_shocks::median;
use crate::speeds::{band, hp_cycle};

/// One month of a run, read at the end of the tick (ADR 0432).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Month {
    /// Consumption-weighted buyer price level per country, in its own currency (system 230).
    pub price: Vec<f64>,
    /// Unemployment rate per country, percent: 100 (1 - sum L / sum LS) over its provinces.
    pub unemployment: Vec<f64>,
    /// Real output per country: each enterprise's output at its 2000 value added per unit.
    pub output: Vec<f64>,
    /// Expected inflation, percent a year: 1200 pi^e (the world expectation, ADR 0019).
    pub expected: f64,
    /// Wage per province, in its country's currency (ADR 0403).
    pub wage: Vec<f64>,
}

impl Month {
    pub fn read(w: &EconWorld) -> Self {
        let (inp, lay) = (w.inputs(), w.layout());
        let (nc, ng) = (inp.n_countries(), inp.n_goods());
        let (mut num, mut den) = (vec![0.0; nc], vec![0.0; nc]);
        for (c, (&a, &p)) in lay.index_weights.iter().zip(&w.price_index).enumerate() {
            if p.is_finite() {
                let country = inp.country_of(c / ng);
                num[country] += a * p;
                den[country] += a;
            }
        }
        let (mut employed, mut supply, mut output) = (vec![0.0; nc], vec![0.0; nc], vec![0.0; nc]);
        let ent = &inp.enterprises;
        for i in 0..inp.n_provinces() {
            let c = inp.country_of(i);
            supply[c] += w.labour_supply(i);
            for e in lay.enterprises(i) {
                employed[c] += w.employment[e];
                // va0 Y / Y0 with Y0 = A va0 / a_VA
                if ent.a[e] > 0.0 {
                    output[c] += lay.a_va[e] * w.output[e] / ent.a[e];
                }
            }
        }
        Self {
            price: num.iter().zip(&den).map(|(n, d)| n / d).collect(),
            unemployment: employed
                .iter()
                .zip(&supply)
                .map(|(l, s)| 100.0 * (1.0 - l / s))
                .collect(),
            output,
            expected: 1200.0 * w.expected_inflation,
            wage: w.wage.clone(),
        }
    }
}

/// One country's calendar-year series: means of the 12 months, output summed (ADR 0432).
#[derive(Clone, Debug, PartialEq)]
pub struct Annual {
    pub price: Vec<f64>,
    pub unemployment: Vec<f64>,
    pub output: Vec<f64>,
    pub expected: Vec<f64>,
}

impl Annual {
    /// Whole years of `months` (month 0 is January of the first year) for `country`.
    pub fn of(months: &[Month], country: usize) -> Self {
        let years: &[[Month; 12]] = months.as_chunks::<12>().0;
        let mean = |f: &dyn Fn(&Month) -> f64| -> Vec<f64> {
            years
                .iter()
                .map(|y| y.iter().map(f).sum::<f64>() / 12.0)
                .collect()
        };
        Self {
            price: mean(&|m| m.price[country]),
            unemployment: mean(&|m| m.unemployment[country]),
            output: mean(&|m| m.output[country])
                .iter()
                .map(|v| 12.0 * v)
                .collect(),
            expected: mean(&|m| m.expected),
        }
    }

    /// Phillips points from the second year: the unemployment gap (HP cycle over every year,
    /// lambda 100) and inflation on annual-mean price levels less expected inflation.
    pub fn phillips(&self) -> (Vec<f64>, Vec<f64>) {
        let ugap = hp_cycle(&self.unemployment, band::HP_LAMBDA_ANNUAL);
        let gap = self
            .price
            .windows(2)
            .zip(&self.expected[1..])
            .map(|(p, e)| 100.0 * libm::log(p[1] / p[0]) - e)
            .collect();
        (ugap[1..].to_vec(), gap)
    }

    /// Okun points over every year: the output gap (percent) and the unemployment gap
    /// (percentage points), both HP cycles at lambda 100.
    pub fn okun(&self) -> (Vec<f64>, Vec<f64>) {
        let lny: Vec<f64> = self.output.iter().map(|v| 100.0 * libm::log(*v)).collect();
        (
            hp_cycle(&lny, band::HP_LAMBDA_ANNUAL),
            hp_cycle(&self.unemployment, band::HP_LAMBDA_ANNUAL),
        )
    }
}

/// December-to-December log wage changes of `provinces`, from the second whole year, province
/// by province within each year (ADR 0433).
pub fn wage_changes(months: &[Month], provinces: &[usize]) -> Vec<f64> {
    let decembers: Vec<&Month> = months.as_chunks::<12>().0.iter().map(|y| &y[11]).collect();
    decembers
        .windows(2)
        .flat_map(|d| {
            provinces
                .iter()
                .map(|&i| libm::log(d[1].wage[i] / d[0].wage[i]))
        })
        .collect()
}

/// A pooled statistic and its Monte Carlo standard error (ADR 0434): batch means with one
/// batch per member, or binomial for a share. `se` is NaN with fewer than two members.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub value: f64,
    pub se: f64,
}

impl Estimate {
    /// Whether a band edge lies within two standard errors (the edge rule, section 2).
    pub fn near_edge(&self, (lo, hi): (f64, f64)) -> bool {
        (self.value - lo).abs() <= 2.0 * self.se || (self.value - hi).abs() <= 2.0 * self.se
    }
}

/// Standard deviation of the per-member statistics over the square root of their number.
fn batch_se(per_member: &[f64]) -> f64 {
    let k = per_member.len() as f64;
    if per_member.len() < 2 {
        return f64::NAN;
    }
    let m = per_member.iter().sum::<f64>() / k;
    let var = per_member.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (k - 1.0);
    (var / k).sqrt()
}

/// One least-squares slope of `y` on `x` over every member's points pooled.
pub fn pooled_slope(members: &[(Vec<f64>, Vec<f64>)]) -> Option<Estimate> {
    let x: Vec<f64> = members.iter().flat_map(|m| m.0.iter().copied()).collect();
    let y: Vec<f64> = members.iter().flat_map(|m| m.1.iter().copied()).collect();
    let (value, _) = slope(&x, &y)?;
    let per: Vec<f64> = members
        .iter()
        .filter_map(|(x, y)| slope(x, y).map(|s| s.0))
        .collect();
    Some(Estimate {
        value,
        se: batch_se(&per),
    })
}

/// The share of notional cuts (negative in the delta_w = 0 branch) still negative in the run,
/// over every member's observations `(notional, actual)`, with its binomial error.
pub fn pooled_cut_share(members: &[(Vec<f64>, Vec<f64>)]) -> Option<Estimate> {
    let (cuts, kept) = members
        .iter()
        .flat_map(|(n, a)| n.iter().zip(a))
        .filter(|(n, _)| **n < 0.0)
        .fold((0usize, 0usize), |(c, k), (_, a)| {
            (c + 1, k + usize::from(*a < 0.0))
        });
    (cuts > 0).then(|| {
        let p = kept as f64 / cuts as f64;
        Estimate {
            value: p,
            se: (p * (1.0 - p) / cuts as f64).sqrt(),
        }
    })
}

/// The median over every member's market half-lives (kappa1).
pub fn pooled_median(members: &[Vec<f64>]) -> Option<Estimate> {
    let value = median(members.concat())?;
    let per: Vec<f64> = members.iter().filter_map(|l| median(l.clone())).collect();
    Some(Estimate {
        value,
        se: batch_se(&per),
    })
}

/// The half-life of the per-month median gap over every member's markets (kappa2); each
/// member's gaps are month rows with one column per market.
pub fn pooled_gap_half_life(members: &[Vec<Vec<f64>>]) -> Option<Estimate> {
    let months = members.iter().map(Vec::len).min()?;
    let pooled: Vec<Vec<f64>> = (0..months)
        .map(|t| members.iter().flat_map(|m| m[t].iter().copied()).collect())
        .collect();
    let value = crate::speed_shocks::median_gap_half_life(&pooled)?;
    let per: Vec<f64> = members
        .iter()
        .filter_map(|m| crate::speed_shocks::median_gap_half_life(m))
        .collect();
    Some(Estimate {
        value,
        se: batch_se(&per),
    })
}

/// The Calvo frequency of a pooled half-life, its error carried by the delta method.
pub fn calvo(h: Estimate) -> Estimate {
    let f = crate::speeds::calvo_frequency(h.value);
    // df/dh = (1 - f) ln 0.5 / h^2 in magnitude
    let slope = (1.0 - f) * libm::log(0.5f64).abs() / (h.value * h.value);
    Estimate {
        value: f,
        se: slope * h.se,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn month(price: f64, u: f64, y: f64, expected: f64, wage: f64) -> Month {
        Month {
            price: vec![price],
            unemployment: vec![u],
            output: vec![y],
            expected,
            wage: vec![wage],
        }
    }

    #[test]
    fn annual_series_are_calendar_year_means_and_output_sums() {
        let months: Vec<Month> = (0..30)
            .map(|t| month(1.0 + t as f64, 5.0, 2.0, 1.5, 1.0))
            .collect();
        let a = Annual::of(&months, 0);
        assert_eq!(a.price, vec![6.5, 18.5]);
        assert_eq!(a.output, vec![24.0, 24.0]);
        assert_eq!(a.unemployment, vec![5.0, 5.0]);
        assert_eq!(a.expected, vec![1.5, 1.5]);
    }

    #[test]
    fn phillips_points_are_inflation_less_expectation_from_the_second_year() {
        let years = 6;
        let months: Vec<Month> = (0..12 * years)
            .map(|t| {
                let y = (t / 12) as f64;
                month(
                    libm::pow(1.02f64, y),
                    5.0 + libm::sin(y * 1.3),
                    1.0,
                    1.0,
                    1.0,
                )
            })
            .collect();
        let (ugap, gap) = Annual::of(&months, 0).phillips();
        assert_eq!(ugap.len(), years - 1);
        for g in gap {
            assert!((g - (100.0 * libm::log(1.02f64) - 1.0)).abs() < 1e-9, "{g}");
        }
    }

    #[test]
    fn wage_changes_are_december_to_december() {
        let months: Vec<Month> = (0..36)
            .map(|t| month(1.0, 5.0, 1.0, 0.0, if t < 23 { 1.0 } else { 0.9 }))
            .collect();
        let d = wage_changes(&months, &[0]);
        assert_eq!(d.len(), 2);
        assert!((d[0] - libm::log(0.9f64)).abs() < 1e-12);
        assert_eq!(d[1], 0.0);
    }

    #[test]
    fn pooled_slope_pools_points_and_its_error_is_over_members() {
        let x: Vec<f64> = (0..10).map(|t| t as f64).collect();
        let a = (x.clone(), x.iter().map(|v| -0.4 * v).collect());
        let b = (x.clone(), x.iter().map(|v| -0.6 * v).collect());
        let e = pooled_slope(&[a, b]).unwrap();
        assert!((e.value + 0.5).abs() < 1e-12);
        assert!((e.se - 0.1).abs() < 1e-12);
    }

    #[test]
    fn pooled_cut_share_is_binomial() {
        let m = (vec![-0.1, -0.2, 0.1, -0.3], vec![-0.01, 0.0, 0.1, 0.02]);
        let e = pooled_cut_share(&[m]).unwrap();
        assert!((e.value - 1.0 / 3.0).abs() < 1e-12);
        assert!((e.se - (2.0f64 / 27.0).sqrt()).abs() < 1e-12);
    }

    #[test]
    fn pooled_kappa2_gap_recovers_a_common_decay() {
        let member = |n: usize| -> Vec<Vec<f64>> {
            (0..40).map(|t| vec![0.1 * 0.8f64.powi(t); n]).collect()
        };
        let e = pooled_gap_half_life(&[member(2), member(3)]).unwrap();
        assert!((e.value - libm::log(0.5f64) / libm::log(0.8f64)).abs() < 1e-9);
        assert!(e.se.abs() < 1e-12);
    }

    #[test]
    fn the_edge_rule_flags_an_estimate_within_two_errors_of_an_edge() {
        let e = Estimate {
            value: 0.115,
            se: 0.003,
        };
        assert!(e.near_edge(band::KAPPA1_FREQUENCY));
        assert!(
            !Estimate {
                value: 0.105,
                se: 0.003
            }
            .near_edge(band::KAPPA1_FREQUENCY)
        );
    }

    #[test]
    fn calvo_of_a_pooled_half_life_matches_the_point_formula() {
        let h = Estimate {
            value: 6.0,
            se: 0.0,
        };
        assert_eq!(calvo(h).value, crate::speeds::calvo_frequency(6.0));
    }
}
