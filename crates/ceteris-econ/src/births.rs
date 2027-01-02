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

/// Years from the first figure of the pack's `econ_fertility_trend` to the origin.
pub const BEFORE: f64 = 10.0;

/// P365, the part of a country's own pace that is left after a year, fitted to the births of 197 countries from 1950 to 2000 (World
/// Population Prospects 2024).
pub const OWN_LEFT: f64 = 0.82;

/// P368, the same for the fall of a country below [`FLOOR`] ([`small_falls`]), fitted to those of 197 countries that were below it
/// from 1960 to 2000.
pub const SMALL_LEFT: f64 = 0.59;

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

/// By how much more than the middle country each one's births fell a year, from its rate [`BEFORE`] years ago and its rate now: the
/// pace of its own that it goes on with (RFC 0722). None without figures, and where families were small already.
pub fn own_falls(known: &[Option<[f64; 2]>]) -> Vec<f64> {
    let fell = |x: &[f64; 2]| {
        let part = 0.5 * (slow(x[0]) + slow(x[1]));
        (part >= 0.5).then(|| (x[0] - x[1]) / BEFORE / part)
    };
    let falls: Vec<Option<f64>> = (known.iter()).map(|x| x.as_ref().and_then(fell)).collect();
    let mut order: Vec<f64> = falls.iter().flatten().copied().collect();
    order.sort_by(f64::total_cmp);
    let n = order.len();
    let middle = if n == 0 {
        0.0
    } else {
        0.5 * (order[(n - 1) / 2] + order[n / 2])
    };
    (falls.iter())
        .map(|x| x.map_or(0.0, |x| x - middle))
        .collect()
}

/// By how much more a year the births of each country that is below [`FLOOR`] now fell in the last [`BEFORE`] years than [`PACE`]
/// makes of it: what it goes on with (RFC 0731). None for the others and without figures.
pub fn small_falls(known: &[Option<[f64; 2]>]) -> Vec<f64> {
    let beyond = |[before, now]: [f64; 2]| {
        let by_rule = (0..BEFORE as usize).fold(before, |rate, _| rate - PACE * slow(rate));
        if now < FLOOR {
            (by_rule - now) / BEFORE
        } else {
            0.0
        }
    };
    known.iter().map(|x| x.map_or(0.0, beyond)).collect()
}

/// A year on: [`OWN_LEFT`] of each country's `own` pace is left (empty for none), its rate falls by that and by [`PACE`], less in the
/// last child above [`FLOOR`], or rises towards it from below ([`LEFT_BELOW`]), and its levels of education come closer as [`apart`]
/// says. Below the floor what is left of its `small` fall comes off too (empty for none).
pub fn year(
    rates: &mut [[f64; N_EDU]],
    cohorts: &Cohorts,
    country: &[usize],
    own: &mut [f64],
    small: &mut [f64],
) {
    for x in own.iter_mut() {
        *x *= OWN_LEFT;
    }
    for x in small.iter_mut() {
        *x *= SMALL_LEFT;
    }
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
            let back = FLOOR - (FLOOR - now) * libm::pow(LEFT_BELOW, 0.2);
            back - small.get(c).unwrap_or(&0.0)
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
            year(&mut rates, &c, &COUNTRY, &mut [], &mut []);
        }
        let now = by_country(&rates, &c, &COUNTRY, 2);
        assert!((now[0] - (6.0 - 10.0 * PACE)).abs() < 1e-9, "{now:?}");
        let back = FLOOR - (FLOOR - 1.3) * 0.89 * 0.89;
        assert!((now[1] - back).abs() < 1e-9, "{now:?}");
        for _ in 0..300 {
            year(&mut rates, &c, &COUNTRY, &mut [], &mut []);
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
        year(&mut rates, &unschooled, &COUNTRY, &mut [], &mut []);
        let before = by_country(&rates, &unschooled, &COUNTRY, 2)[0];
        assert!((before - (5.0 - PACE)).abs() < 1e-9);
        let after = by_country(&rates, &schooled, &COUNTRY, 2)[0];
        assert!(after < before - 1.0, "{before} {after}");
        assert!(rates.iter().flatten().all(|x| x.is_finite()));
    }

    /// A country whose births fell faster than the middle one's goes on faster, less every year, and one with small families or
    /// without figures goes at the pace of all.
    #[test]
    fn a_country_goes_on_at_its_own_pace() {
        let known = [[6.0, 5.5], [5.0, 4.0], [6.0, 5.8], [1.5, 1.4]].map(Some);
        let mut own = own_falls(&[&known[..], &[None]].concat());
        for (x, y) in own.iter().zip([0.0, 0.05, -0.03, 0.0, 0.0]) {
            assert!((x - y).abs() < 1e-12, "{own:?}");
        }
        let c = cohorts([[0, 0, 100, 0], [0; 4], [0; 4]]);
        let mut rates = vec![[5.0; N_EDU]; 3];
        own.truncate(2);
        own.swap(0, 1);
        year(&mut rates, &c, &COUNTRY, &mut own, &mut []);
        let now = by_country(&rates, &c, &COUNTRY, 2)[0];
        assert!((now - (5.0 - PACE - 0.05 * OWN_LEFT)).abs() < 1e-9, "{now}");
        assert!((own[0] - 0.05 * OWN_LEFT).abs() < 1e-12 && own[1] == 0.0);
    }

    /// Where families are below the floor their own fall goes on too, less every year, beside the way back (RFC 0731).
    #[test]
    fn small_families_go_on_at_their_own_fall() {
        let known = [[1.6, 1.4], [2.77, 1.6], [3.0, 1.8]].map(Some);
        let mut small = small_falls(&[&known[..], &[None]].concat());
        // 2.77 children would have come down to 1.77 + 0.951^10
        let by_rule = FLOOR + (0..10).fold(1.0, |x, _| x * (1.0 - PACE));
        for (x, y) in small.iter().zip([0.02, (by_rule - 1.6) / 10.0, 0.0, 0.0]) {
            assert!((x - y).abs() < 1e-12, "{small:?}");
        }
        small.truncate(2);
        let c = cohorts([[0, 0, 100, 0], [0, 0, 100, 0], [0; 4]]);
        let mut rates = vec![[1.4; N_EDU]; 3];
        for left in [SMALL_LEFT, SMALL_LEFT * SMALL_LEFT] {
            let before = by_country(&rates, &c, &COUNTRY, 2)[0];
            year(&mut rates, &c, &COUNTRY, &mut [], &mut small);
            let now = by_country(&rates, &c, &COUNTRY, 2)[0];
            let back = FLOOR - (FLOOR - before) * libm::pow(LEFT_BELOW, 0.2);
            assert!((now - (back - 0.02 * left)).abs() < 1e-9, "{now}");
        }
    }
}
