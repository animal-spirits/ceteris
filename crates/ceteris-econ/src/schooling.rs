//! Schooling rises with time (RFC 0736). In 2000 the share of each country's people who finished secondary school was higher the younger
//! they were, by an even pace in logs of the odds. With `section.school_trend` pupils after 2000 go on at it. Higher education shows no
//! such pace of its own: more go there since more finish secondary school.

use crate::pop::{N_EDU, PACK_CELLS, ProgressionRates};

/// The steps that rise, into primary and into secondary school.
pub const RISING: usize = 2;
/// The pack's age bands whose schooling tells the pace, people aged 30 to 64.
const TOLD_BY: core::ops::Range<usize> = 6..13;
/// A share nearer to none or all than this tells no pace.
const EDGE: f64 = 0.005;
/// The fewest age bands that tell one.
const FEWEST: usize = 3;
/// Years that a pupil spends in an age band.
const BAND: f64 = 5.0;

/// Persons of each country by age band and education, from the counts of its provinces in the pack's order.
pub fn by_band(cells: &[u64], country: &[usize], countries: usize) -> Vec<Vec<[f64; N_EDU]>> {
    let bands = PACK_CELLS / (2 * N_EDU);
    let mut out = vec![vec![[0.0; N_EDU]; bands]; countries];
    for (province, &c) in cells.as_chunks::<PACK_CELLS>().0.iter().zip(country) {
        for (i, &n) in province.iter().enumerate() {
            out[c][i / (2 * N_EDU)][i % N_EDU] += n as f64;
        }
    }
    out
}

/// The share of those who finished the school before step `k` that took it.
pub fn went_on(people: &[f64; N_EDU], k: usize) -> f64 {
    let of = |from: usize| people[from..].iter().sum::<f64>();
    of(k + 1) / of(k)
}

/// By how much a year the log odds of step `k` rose from older to younger people of the bands `told_by`, the least squares line through
/// them; 0 where too few ages tell.
pub fn pace(bands: &[[f64; N_EDU]], told_by: core::ops::Range<usize>, k: usize) -> f64 {
    let points: Vec<(f64, f64)> = told_by
        .map(|b| (-BAND * b as f64, went_on(&bands[b], k)))
        .filter(|(_, share)| (EDGE..=1.0 - EDGE).contains(share))
        .map(|(born, share)| (born, libm::log(share / (1.0 - share))))
        .collect();
    if points.len() < FEWEST {
        return 0.0;
    }
    let n = points.len() as f64;
    let (x, y) = (points.iter()).fold((0.0, 0.0), |(x, y), p| (x + p.0 / n, y + p.1 / n));
    let (xy, xx) = points.iter().fold((0.0, 0.0), |(xy, xx), p| {
        (xy + (p.0 - x) * (p.1 - y), xx + (p.0 - x) * (p.0 - x))
    });
    xy / xx
}

/// Each country's pace into primary and into secondary school from its people of 2000.
pub fn paces(cells: &[u64], country: &[usize], countries: usize) -> Vec<[f64; RISING]> {
    (by_band(cells, country, countries).iter())
        .map(|bands| core::array::from_fn(|k| pace(bands, TOLD_BY, k)))
        .collect()
}

/// A year of it: the odds that a pupil who passes all ages at the rates of a country takes a step rise by its pace. The chance of not
/// taking it is the product of those at entry and in each year after, so each goes to the same power.
pub fn year(rates: &mut [ProgressionRates], paces: &[[f64; RISING]]) {
    for (rates, paces) in rates.iter_mut().zip(paces) {
        for rows in rates {
            for (k, &pace) in paces.iter().enumerate() {
                let stay = rows[1..].iter().fold(libm::log1p(-rows[0][k]), |sum, r| {
                    sum + BAND * libm::log1p(-r[k])
                });
                let stays = libm::exp(stay);
                if !(stays > 0.0 && stays < 1.0) {
                    continue;
                }
                let power = libm::log(stays / (stays + (1.0 - stays) * libm::exp(pace))) / stay;
                for r in rows.iter_mut() {
                    r[k] = -libm::expm1(power * libm::log1p(-r[k]));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: ProgressionRates = [
        [
            [0.9, 0.5, 0.1],
            [0.0, 0.2, 0.05],
            [0.0, 0.0, 0.05],
            [0.0; 3],
            [0.0; 3],
        ],
        [
            [1.0, 0.0, 0.1],
            [0.0, 0.0, 0.05],
            [0.0, 0.0, 0.05],
            [0.0; 3],
            [0.0; 3],
        ],
    ];

    /// The odds of taking step `k` at some age.
    fn odds(rows: &[[f64; 3]; 5], k: usize) -> f64 {
        let years = |r: &[f64; 3]| (1.0 - r[k]).powi(5);
        let stays = (1.0 - rows[0][k]) * rows[1..].iter().map(years).product::<f64>();
        (1.0 - stays) / stays
    }

    #[test]
    fn the_odds_of_a_step_rise_by_the_pace() {
        let mut rates = [RATES];
        for _ in 0..20 {
            year(&mut rates, &[[0.03, 0.08]]);
        }
        for (k, pace) in [0.03, 0.08].into_iter().enumerate() {
            let rose = libm::log(odds(&rates[0][0], k) / odds(&RATES[0], k));
            assert!((rose - 20.0 * pace).abs() < 1e-9, "{k}: {rose}");
        }
        assert_eq!(rates[0][0].map(|r| r[2]), RATES[0].map(|r| r[2]));
        assert_eq!(rates[0][1], RATES[1], "all and none stay all and none");
        let p = rates[0][0].as_flattened();
        assert!(p.iter().all(|x| (0.0..=1.0).contains(x)), "{p:?}");
    }

    #[test]
    fn the_pace_is_that_of_the_ages() {
        // the odds of secondary school rise by 0.06 a year, everyone had primary school
        let bands: Vec<[f64; N_EDU]> = (0..21)
            .map(|b| {
                let odds = libm::exp(-0.06 * 5.0 * b as f64 + 2.0);
                let share = odds / (1.0 + odds);
                [0.0, 1.0 - share, 0.7 * share, 0.3 * share]
            })
            .collect();
        assert_eq!(pace(&bands, TOLD_BY, 0), 0.0, "no one left to tell");
        let found = pace(&bands, TOLD_BY, 1);
        assert!((found - 0.06).abs() < 1e-9, "{found}");
        assert_eq!(pace(&[[0.0; N_EDU]; 21], TOLD_BY, 1), 0.0);
    }
}
