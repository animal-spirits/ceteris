//! Toy zoo, batch 1, population toys (`reports/toy-models-and-literature-baseline-2026-11-11.md`
//! section 2.5): Z35 Lotka stable population (Lotka 1907) and Z36 population momentum (Keyfitz
//! 1971), run through `Demography::step` on one province, no migration, no education.
//!
//! The analytic tier below is independent of `ceteris_econ::pop`: survival l(x) is the closed
//! form fed to Brass (alpha 0, beta 1 makes the Brass transform the identity), the age-specific
//! fertility schedule is the one input read from `Fertility::asfr`, and the rest is Lotka's
//! equation and reproductive values on a fine age grid. Constants of `pop.rs` that are private
//! (childbearing bands 15-49, sex ratio at birth 105:100) are restated here.
//!
//! Pass numbers, fixed before the first run: intrinsic growth within 0.003 per year of the
//! Lotka root, every band's share of the stable female population within 0.01 absolute, and the
//! momentum factor within 2% of the reproductive-value result. The cohort model's groups (0,
//! 1-4, five-year bands, 100 and over, ADR 0919) die at the closed form's life-table rates and
//! leave at its exit rates `l_{x+n} / L_x` (RFC 0556), constant within a group, so its residence
//! times are not exactly the stable population's within a group; these tolerances allow for that
//! and nothing else. (The first runs below were under ADR 0722's yearly fifth.)
//!
//! Z36 finding. Under ADR 0722's yearly fifth the ratio was 1.158 after 150 years and 1.012 after 600 against 1.238, and the
//! test was ignored. The cause was that rule (#2050): a fifth of a band left each year whatever its deaths, so fewer women
//! reached childbearing than the life table lets through, and at replacement fertility the population shrank by 0.0003 a year.
//! With the exit rates of RFC 0556 a band passes on `l_{x+n} / l_x` of those who enter it and holds them `L_x / l_x` years, both
//! exact, so a daughter replaces her mother and the ratio stays: 1.206 after 150 years and after 600, where the reproductive value
//! gives 1.221. The 1.2% left are the ages mixed within a band.

use ceteris_econ::pop::{
    Ageing, Brass, Cohorts, CountryMortality, Demography, Fertility, N_AGE, N_BANDS, N_EDU, OPEN,
    age_of,
};

const DAUGHTERS: f64 = 100.0 / 205.0;
const MU: f64 = 28.0;
const STEP: f64 = 0.1;
/// The grid's end: survival there is below 1e-9, so the open band 100+ is complete.
const MAX_AGE: f64 = 150.0;

fn survival(x: f64) -> f64 {
    libm::exp(-libm::pow(x / 70.0, 4.0))
}

/// The kernel's age group of age `x`: 0, 1-4, the five-year bands, the open group from 100.
fn band(x: f64) -> usize {
    (0..N_AGE)
        .rev()
        .find(|&a| x >= age_of(a) as f64)
        .unwrap_or(0)
}

/// Life expectancy at 100 of the closed form.
fn e100() -> f64 {
    let start = age_of(OPEN) as f64;
    grid()
        .filter(|&x| x > start)
        .map(|x| survival(x) * STEP)
        .sum::<f64>()
        / survival(start)
}

/// The closed form's life table by kernel group below the open one: its death rate
/// `(l_x - l_{x+n}) / L_x` and exit rate `l_{x+n} / L_x`, L the person-years on the grid.
fn life_table() -> ([f64; OPEN], [f64; OPEN]) {
    let group = |a: usize| {
        let (lo, hi) = (age_of(a) as f64, age_of(a + 1) as f64);
        let years: f64 = grid()
            .filter(|&x| x >= lo && x < hi)
            .map(|x| survival(x) * STEP)
            .sum();
        ((survival(lo) - survival(hi)) / years, survival(hi) / years)
    };
    (
        std::array::from_fn(|a| group(a).0),
        std::array::from_fn(|a| group(a).1),
    )
}

fn demography(tfr: f64) -> Demography {
    let mut std_l = [[1.0; N_BANDS]; 2];
    for row in &mut std_l {
        for (b, v) in row.iter_mut().enumerate() {
            *v = survival(5.0 * b as f64);
        }
    }
    let mortality = CountryMortality {
        beta: 1.0,
        national: 0.0,
        alpha: [0.0; N_EDU],
        e100: [e100(); 2],
    };
    let mut brass = Brass::one(std_l, mortality, [[1.0; N_AGE]; 2]);
    let (m, exit) = life_table();
    for s in 0..2 {
        for (a, &rate) in m.iter().enumerate() {
            let h = -12.0 * libm::log1p(-brass.monthly_q(0, a, s, 0));
            brass.factor[0][s][a] = rate / h;
        }
    }
    Demography {
        ageing: Some(Ageing::one([exit; 2])),
        mortality: Some(brass),
        fertility: Some(Fertility::uniform(1, tfr, MU)),
        education: None,
        health: None,
        own_falls: None,
        small_falls: None,
    }
}

fn grid() -> impl Iterator<Item = f64> {
    (0..(MAX_AGE / STEP) as usize).map(|i| (i as f64 + 0.5) * STEP)
}

/// Daughters per woman at age `x` for a fertility level.
fn maternity(x: f64, tfr: f64) -> f64 {
    let band = (x / 5.0) as usize;
    if (3..10).contains(&band) {
        DAUGHTERS * Fertility::asfr(tfr, MU, 0.0)[band - 3]
    } else {
        0.0
    }
}

fn nrr(tfr: f64) -> f64 {
    grid().map(|x| survival(x) * maternity(x, tfr) * STEP).sum()
}

fn lotka_r(tfr: f64) -> f64 {
    let f = |r: f64| {
        grid()
            .map(|x| libm::exp(-r * x) * survival(x) * maternity(x, tfr) * STEP)
            .sum::<f64>()
            - 1.0
    };
    let (mut lo, mut hi) = (-0.1, 0.1);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn females(c: &Cohorts) -> [f64; N_AGE] {
    std::array::from_fn(|a| (0..N_EDU).map(|e| c.get(0, a, 1, e) as f64).sum())
}

fn run(c: &mut Cohorts, d: &Demography, from: u32, years: u32) {
    for t in from..from + 12 * years {
        d.step(c, t);
    }
}

fn seeded() -> Cohorts {
    let mut c = Cohorts::new(1);
    for a in 0..N_AGE {
        for s in 0..2 {
            c.set(0, a, s, 0, 1_000_000);
        }
    }
    c
}

const TFR: f64 = 3.0;
const BURN_IN: u32 = 500;
/// Years after the switch to replacement at which momentum is read.
const HORIZON: u32 = 150;
/// Years after it at which it is read again: at replacement nothing grows or shrinks any more.
const LATER: u32 = 600;

#[test]
fn z35_lotka_stable_population() {
    let d = demography(TFR);
    let mut c = seeded();
    run(&mut c, &d, 0, BURN_IN);
    let before: f64 = females(&c).iter().sum();
    run(&mut c, &d, 12 * BURN_IN, 20);
    let f = females(&c);
    let after: f64 = f.iter().sum();

    let r = lotka_r(TFR);
    let r_sim = libm::log(after / before) / 20.0;
    assert!(
        (r_sim - r).abs() < 0.003,
        "intrinsic growth: simulator {r_sim}, Lotka {r}"
    );

    let w: Vec<f64> = (0..N_AGE)
        .map(|a| {
            grid()
                .filter(|&x| band(x) == a)
                .map(|x| libm::exp(-r * x) * survival(x) * STEP)
                .sum()
        })
        .collect();
    let wt: f64 = w.iter().sum();
    for a in 0..N_AGE {
        let (sim, exact) = (f[a] / after, w[a] / wt);
        assert!(
            (sim - exact).abs() < 0.01,
            "band {a} share: simulator {sim}, stable {exact}"
        );
    }
}

#[test]
fn z36_population_momentum() {
    let mut c = seeded();
    run(&mut c, &demography(TFR), 0, BURN_IN);
    let at_switch = females(&c);
    let start: f64 = at_switch.iter().sum();
    let r0 = lotka_r(TFR);

    let rep = TFR / nrr(TFR);
    let d = demography(rep);
    run(&mut c, &d, 12 * BURN_IN, HORIZON);
    let end: f64 = females(&c).iter().sum();
    run(&mut c, &d, 12 * (BURN_IN + HORIZON), LATER - HORIZON);
    let later: f64 = females(&c).iter().sum();

    // Reproductive value at replacement, then conservation of the cohort-weighted sum.
    let m = |x: f64| maternity(x, rep);
    let v = |x: f64| {
        grid()
            .filter(|&y| y > x)
            .map(|y| survival(y) * m(y) * STEP)
            .sum::<f64>()
            / survival(x)
    };
    let band_mass: Vec<f64> = (0..N_AGE)
        .map(|a| {
            grid()
                .filter(|&x| band(x) == a)
                .map(|x| libm::exp(-r0 * x) * survival(x) * STEP)
                .sum()
        })
        .collect();
    let n0_v: f64 = grid()
        .map(|x| {
            let a = band(x);
            at_switch[a] * libm::exp(-r0 * x) * survival(x) / band_mass[a] * v(x) * STEP
        })
        .sum();
    let l_v: f64 = grid().map(|x| survival(x) * v(x) * STEP).sum();
    let l_sum: f64 = grid().map(|x| survival(x) * STEP).sum();
    let exact = n0_v / l_v * l_sum / start;
    let sim = end / start;
    let later = later / start;
    println!("momentum: simulator {sim:.4}, {later:.4} later, reproductive value {exact:.4}");
    assert!(exact > 1.05, "a growing start must have momentum: {exact}");
    assert!(
        (sim / exact - 1.0).abs() < 0.02,
        "momentum: simulator {sim}, reproductive value {exact}"
    );
    assert!(
        (later / exact - 1.0).abs() < 0.02,
        "momentum: simulator {later} after {LATER} years, reproductive value {exact}"
    );
}
