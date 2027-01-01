//! Families that get smaller (RFC 0662): once a year women of the same schooling have fewer children, by as much as they did in
//! 72 poor and middle-income countries, until a country has as few as those that went before it. One that has fewer still
//! goes back up to that, slowly. What more schooling does comes on top, since each level of education has its own rate.

use crate::pop::{Cohorts, FERT_BANDS, N_EDU};

/// P303, births per woman that a country's rate falls by a year at the same schooling (Schoumaker and Sanchez-Paez 2026, the
/// median of 72 countries).
pub const PACE: f64 = 0.049;

/// P304, births per woman at which the fall ends: what women born in 1975 had in 37 countries that are through it (Myrskyla,
/// Goldstein and Cheng 2012, Table 2).
pub const FLOOR: f64 = 1.77;

/// P318, the part of a country's distance below [`FLOOR`] that is left after five years, fitted to the 21 countries whose rate had
/// turned up again by 2010 (Raftery, Alkema and Gerland 2014).
pub const LEFT_BELOW: f64 = 0.89;

/// How far the levels of education are apart at a country's `rate`, 1 where families are large: `w` of ADR 0719, by which
/// `ceteris_pack::econ::fertility::ratios` splits the rate of 2000.
pub fn apart(rate: f64) -> f64 {
    ((rate - 1.5) / 1.5).clamp(0.12, 1.0)
}

/// Births per woman of the country of `provinces`: the mean of `rates` (by province and education) over its women from 15 to 49.
fn national(rates: &[[f64; N_EDU]], women: &[[f64; N_EDU]], provinces: &[usize]) -> f64 {
    let (mut births, mut all) = (0.0, 0.0);
    for &p in provinces {
        for (x, n) in rates[p].iter().zip(&women[p]) {
            births += x * n;
            all += n;
        }
    }
    births / all
}

/// Each province's women from 15 to 49 by education.
fn women(cohorts: &Cohorts) -> Vec<[f64; N_EDU]> {
    let of = |p, e| -> u64 { FERT_BANDS.map(|a| cohorts.get(p, a, 1, e)).sum() };
    (0..cohorts.n_provinces())
        .map(|p| std::array::from_fn(|e| of(p, e) as f64))
        .collect()
}

/// The provinces of each of `n` countries, in order.
fn provinces(country: &[usize], n: usize) -> Vec<Vec<usize>> {
    let mut of = vec![Vec::new(); n];
    for (p, &c) in country.iter().enumerate().filter(|&(_, &c)| c < n) {
        of[c].push(p);
    }
    of
}

/// Births per woman of each of `n` countries, province p of `cohorts` in country `country[p]`; not a number without women.
pub fn by_country(
    rates: &[[f64; N_EDU]],
    cohorts: &Cohorts,
    country: &[usize],
    n: usize,
) -> Vec<f64> {
    let women = women(cohorts);
    (provinces(country, n).iter())
        .map(|own| national(rates, &women, own))
        .collect()
}

/// The part of a full year's fall that a country at `rate` takes: less in the last child above [`FLOOR`], none below it.
pub fn slow(rate: f64) -> f64 {
    (rate - FLOOR).clamp(0.0, 1.0)
}

/// A year on: each country's rate falls by [`PACE`] and its `own` ([`crate::paces`]; empty for none), less in the last child above
/// [`FLOOR`], or rises towards it from below ([`LEFT_BELOW`]), and its levels of education come closer as [`apart`] says.
pub fn year(rates: &mut [[f64; N_EDU]], cohorts: &Cohorts, country: &[usize], own: &[f64]) {
    let n = country.iter().max().map_or(0, |c| c + 1);
    let women = women(cohorts);
    for (c, of) in provinces(country, n).into_iter().enumerate() {
        let now = national(rates, &women, &of);
        // not a number where nobody lives
        if now.is_nan() {
            continue;
        }
        let next = if now > FLOOR {
            now - (PACE + own.get(c).unwrap_or(&0.0)) * slow(now)
        } else {
            FLOOR - (FLOOR - now) * libm::pow(LEFT_BELOW, 0.2)
        };
        let closer = apart(next) / apart(now);
        for &p in &of {
            let secondary = rates[p][2];
            for x in &mut rates[p] {
                *x = secondary + (*x - secondary) * closer;
            }
        }
        let scale = next / national(rates, &women, &of);
        for p in of {
            rates[p] = rates[p].map(|x| x * scale);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pop::N_SEX;

    /// Two provinces of one country and one of another, `women[p][e]` in each fertile group.
    fn cohorts(women: [[u64; N_EDU]; 3]) -> Cohorts {
        let mut c = Cohorts::new(3);
        for (p, women) in women.iter().enumerate() {
            for a in FERT_BANDS {
                for s in 0..N_SEX {
                    for (e, &n) in women.iter().enumerate() {
                        c.set(p, a, s, e, n);
                    }
                }
            }
        }
        c
    }

    const COUNTRY: [usize; 3] = [0, 0, 1];

    /// The rates of a country at `rate` with `women` by education, by the rule of 2000.
    fn split(rate: f64, women: [f64; N_EDU]) -> [f64; N_EDU] {
        let w = apart(rate);
        let r = [1.0 + 0.85 * w, 1.0 + 0.5 * w, 1.0, 1.0];
        let all: f64 = women.iter().sum();
        let mean = (0..N_EDU).map(|e| r[e] * women[e]).sum::<f64>() / all;
        r.map(|x| x * rate / mean)
    }

    /// At the same schooling a country falls by the pace while families are large, stops at the floor, and keeps the split of its
    /// levels; one that is below the floor goes back to it.
    #[test]
    fn families_get_smaller_until_the_floor() {
        let women = [[40, 30, 20, 10], [80, 60, 40, 20], [5, 20, 60, 15]];
        let c = cohorts(women);
        let of = |p: usize| women[p].map(|n| n as f64);
        let low = split(1.3, of(2));
        let mut rates = vec![split(6.0, of(0)), split(6.0, of(0)), low];
        for _ in 0..10 {
            year(&mut rates, &c, &COUNTRY, &[]);
        }
        let now = by_country(&rates, &c, &COUNTRY, 2);
        assert!((now[0] - (6.0 - 10.0 * PACE)).abs() < 1e-9, "{now:?}");
        let back = FLOOR - (FLOOR - 1.3) * 0.89 * 0.89;
        assert!((now[1] - back).abs() < 1e-9, "{now:?}");
        for _ in 0..300 {
            year(&mut rates, &c, &COUNTRY, &[]);
        }
        let now = by_country(&rates, &c, &COUNTRY, 2)[0];
        assert!(now > FLOOR && now < FLOOR + 1e-3, "{now}");
        for (x, y) in rates[0].iter().zip(split(now, of(0))) {
            assert!((x - y).abs() < 1e-9, "{:?}", rates[0]);
        }
    }

    /// Schooling lowers births on top of the fall, and a country where nobody lives does no harm.
    #[test]
    fn schooling_comes_on_top() {
        let unschooled = cohorts([[90, 10, 0, 0], [0; 4], [0; 4]]);
        let schooled = cohorts([[10, 10, 80, 0], [0; 4], [0; 4]]);
        let mut rates = vec![split(5.0, [90.0, 10.0, 0.0, 0.0]); 3];
        year(&mut rates, &unschooled, &COUNTRY, &[]);
        let before = by_country(&rates, &unschooled, &COUNTRY, 2)[0];
        assert!((before - (5.0 - PACE)).abs() < 1e-9);
        let after = by_country(&rates, &schooled, &COUNTRY, 2)[0];
        assert!(after < before - 1.0, "{before} {after}");
        assert!(rates.iter().flatten().all(|x| x.is_finite()));
    }
}
