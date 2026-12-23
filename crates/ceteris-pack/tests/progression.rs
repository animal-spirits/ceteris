//! Education progression (RFC 0483 D5, ADR 0720; RFC 0488, ADRs 0730, 0731).

use std::collections::BTreeMap;

use arrow_array::{Float64Array, UInt8Array, UInt32Array};
use ceteris_pack::econ::cohorts;
use ceteris_pack::econ::mortality::CountryMortality;
use ceteris_pack::econ::progression::{
    self, FIRST, Levels, PROGRESS, Rates, STEPS, Stock, Survival, at_or_above, entry_shares,
    fit_entry, fit_rates, five_years_on, progress, ratios, step, targets,
};
use ceteris_pack::read::people::{COHORT_EDU, CohortCells};
use ceteris_pack::read::wpp::{BANDS, EDGES};
use proptest::prelude::*;

const TOLERANCE: f64 = 1e-9;

/// The largest absolute difference between `a` and `b`.
fn gap(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max)
}

/// Non-zero ratios in every band 15-19 .. 30-34 and transition.
const RHO: [Rates; PROGRESS] = [
    [0.5, 0.3, 0.1],
    [0.3, 0.25, 0.1],
    [0.15, 0.1, 0.08],
    [0.05, 0.04, 0.05],
];
/// The 2000 15-19 stock.
const ENTRANTS: Levels = [35.0, 40.0, 20.0, 5.0];

fn standard() -> [f64; EDGES] {
    let mut l = [1.0; EDGES];
    for (i, v) in l.iter_mut().enumerate().skip(1) {
        let x = 5.0 * i as f64;
        *v = libm::exp(-0.0003 * (libm::exp(0.085 * x) - 1.0) - 0.02);
    }
    l
}

/// Survival that rises with education, by sex.
fn survival() -> [Survival; 2] {
    let row = |shift: f64| CountryMortality {
        standard: [standard(); 2],
        e: [[50.0; EDGES]; 2],
        beta: 1.1,
        alpha: shift,
        alpha_edu: [shift + 1.5, shift + 1.0, shift, shift - 1.0],
        e100: [2.0; 2],
        rate_gap: 0.0,
        // progression reads the Brass survival only, never the life-table flows
        life: ceteris_pack::econ::mortality::Life {
            factor: [[1.0; EDGES + 1]; 2],
            exit: [[0.2; EDGES]; 2],
            infant: [ceteris_pack::read::wpp::Infant {
                m0: 0.0,
                l1: 1.0,
                big_l0: 1.0,
                m1: 0.0,
                big_l1: 4.0,
            }; 2],
            births: 0.0,
        },
    };
    [
        progression::survival(&row(0.5), 0),
        progression::survival(&row(0.0), 1),
    ]
}

fn stock_1995(scale: f64) -> Stock {
    let mut y: Stock = [[0.0; COHORT_EDU]; BANDS];
    y[FIRST] = [30.0, 40.0, 25.0, 5.0];
    y[FIRST + 1] = [20.0, 35.0, 30.0, 15.0];
    y[FIRST + 2] = [15.0, 30.0, 35.0, 20.0];
    y[FIRST + 3] = [12.0, 28.0, 38.0, 22.0];
    for levels in &mut y {
        for v in levels {
            *v *= scale;
        }
    }
    y
}

/// The 2000 stock whose survivors hold exactly the attainment `rho` implies for `y1995`.
fn stock_2000(y1995: &Stock, rho: &[Rates; PROGRESS], survival: &Survival) -> Stock {
    let mut y: Stock = [[0.0; COHORT_EDU]; BANDS];
    y[FIRST] = ENTRANTS;
    for i in 0..PROGRESS {
        let a = FIRST + i;
        let t = targets(&at_or_above(&y1995[a]).unwrap(), &rho[i]);
        for e in 0..COHORT_EDU {
            let share = t[e] - if e + 1 < COHORT_EDU { t[e + 1] } else { 0.0 };
            y[a + 1][e] = 900.0 * share * survival[i][e];
        }
    }
    y
}

fn fixture() -> (CohortCells, CohortCells, [Survival; 2]) {
    let s = survival();
    let y1995 = [stock_1995(1.0), stock_1995(2.5)];
    let y2000 = [0, 1].map(|x| stock_2000(&y1995[x], &RHO, &s[x]));
    (y1995, y2000, s)
}

#[test]
fn ratios_remove_survival_by_education() {
    let (y1995, y2000, s) = fixture();
    assert!(s[0][0][3] > s[0][0][0], "{s:?}");
    for x in 0..2 {
        let got = ratios(&y1995[x], &y2000[x], &s[x]);
        assert_eq!(got.clamped, 0);
        assert!(
            gap(got.rho[1..].as_flattened(), RHO.as_flattened()) < 1e-12,
            "{got:?}"
        );
        // 10-14: the 2000 15-19 stock's S_k / S_{k-1}.
        assert!(
            gap(&got.rho[0], &[0.65, 25.0 / 65.0, 5.0 / 25.0]) < 1e-12,
            "{got:?}"
        );
        // Without the correction the survivors' higher education reads as progression.
        let raw = ratios(&y1995[x], &y2000[x], &[[1.0; COHORT_EDU]; PROGRESS]);
        assert!(raw.rho[1][0] > RHO[0][0] + 1e-4, "{raw:?}");
    }
}

#[test]
fn fitted_rates_reproduce_the_five_year_change() {
    let (y1995, y2000, s) = fixture();
    let got = progression::country(&y1995, &y2000, &s);
    assert_eq!((got.clamped, got.out_of_reach), (0, 0));
    for (y1995, sex) in y1995.iter().zip(&got.sexes) {
        let rates: [Rates; PROGRESS] = std::array::from_fn(|i| sex.rate[i + 1]);
        assert!(
            rates.iter().flatten().all(|&m| m > 0.0 && m < 1.0),
            "{rates:?}"
        );
        for (i, rho) in RHO.iter().enumerate() {
            let a = FIRST + i;
            let want = targets(&at_or_above(&y1995[a]).unwrap(), rho);
            let have = five_years_on(&y1995[a], a, &rates).unwrap();
            assert!(gap(&have, &want) < TOLERANCE, "{a}: {have:?} {want:?}");
        }
    }
    // The fit is on shares: the sexes differ in scale and survival only and fit the same rates.
    let [male, female] = [0, 1].map(|x| got.sexes[x].rate);
    assert!(
        gap(male.as_flattened(), female.as_flattened()) < TOLERANCE,
        "{got:?}"
    );
}

/// The 15-19 stock after `years` ageing ticks of a constant inflow split by `r`.
fn stationary(r: &Rates, m: &Rates, years: usize) -> Levels {
    let enter = entry_shares(r);
    let mut n = [1.0, 0.0, 0.0, 0.0];
    for _ in 0..years {
        progress(&mut n, m);
        for (v, e) in n.iter_mut().zip(enter) {
            *v = 0.8 * *v + 0.2 * e;
        }
    }
    n
}

#[test]
fn the_entry_split_reproduces_15_19() {
    let (y1995, y2000, s) = fixture();
    let got = progression::country(&y1995, &y2000, &s);
    let want = at_or_above(&ENTRANTS).unwrap();
    for x in 0..2 {
        let (r, m) = (got.sexes[x].rate[0], got.sexes[x].rate[1]);
        assert!(r.iter().all(|&v| v > 0.0 && v < 1.0), "{r:?}");
        let have = at_or_above(&stationary(&r, &m, 400)).unwrap();
        for k in 0..COHORT_EDU {
            assert!((have[k] - want[k]).abs() < TOLERANCE, "{have:?} {want:?}");
        }
        // The 10-14 ratios themselves as the split would hold more than the data (ADR 0726).
        let old = at_or_above(&stationary(&got.sexes[x].rho[0], &m, 400)).unwrap();
        assert!(old[1] > want[1] + 1e-3, "{old:?}");
    }
    let shares = entry_shares(&[0.5, 0.5, 0.5]);
    assert_eq!(shares, [0.5, 0.25, 0.125, 0.125]);
}

#[test]
fn a_target_out_of_reach_takes_the_bound_and_is_counted() {
    // 15-19 gains nothing while 20-24 gains much: the part of the 15-19 stock that ages into
    // 20-24 overshoots under any 15-19 rate.
    let y1995 = stock_1995(1.0);
    let mut rho = [[0.0; STEPS]; PROGRESS];
    rho[1] = [0.9, 0.0, 0.0];
    let (rates, missed) = fit_rates(&y1995, &rho);
    assert!(rates[1][0] > 0.0);
    assert_eq!(rates[0], [0.0; STEPS]);
    assert_eq!(missed, 1);
    let from = at_or_above(&y1995[FIRST]).unwrap();
    let have = five_years_on(&y1995[FIRST], FIRST, &rates).unwrap();
    assert!(have[1] > from[1] + 1e-3, "{have:?}");
    // The other targets, zero gain with nobody passing through, are met at rate 0.
    assert_eq!(
        fit_rates(&y1995, &[[0.0; STEPS]; PROGRESS]),
        ([[0.0; STEPS]; PROGRESS], 0)
    );

    // A 15-19 rate that alone lifts the stock above the data leaves no entry share to fit.
    let at = at_or_above(&[90.0, 10.0, 0.0, 0.0]).unwrap();
    let (r, missed) = fit_entry(&at, &[0.9, 0.0, 0.0]);
    assert_eq!((r, missed), ([0.0; STEPS], 1));

    // A cohort that holds less in 2000 than in 1995 has a negative ratio: clamped, counted.
    let ones = [[1.0; COHORT_EDU]; PROGRESS];
    let mut y2000: Stock = [[0.0; COHORT_EDU]; BANDS];
    y2000[FIRST + 1] = [50.0, 40.0, 9.0, 1.0];
    let got = ratios(&y1995, &y2000, &ones);
    assert_eq!(got.rho[1], [0.0; STEPS]);
    assert_eq!(got.clamped, 3);
    // More than everyone below moving up: clamped to 1.
    y2000[FIRST + 1] = [0.0, 0.0, 0.0, 10.0];
    let got = ratios(&y1995, &y2000, &ones);
    assert_eq!((got.rho[1], got.clamped), ([1.0; STEPS], 2));
    // Empty stocks give zero ratios and rates and count nothing.
    let empty: CohortCells = [[[0.0; COHORT_EDU]; BANDS]; 2];
    let got = progression::country(&empty, &empty, &[ones; 2]);
    assert_eq!((got.clamped, got.out_of_reach), (0, 0));
    assert!(
        got.sexes
            .iter()
            .all(|s| s.rate == [[0.0; STEPS]; PROGRESS + 1])
    );
}

#[test]
fn a_person_moves_one_level_a_year_and_a_fifth_of_a_band_ages() {
    let mut stock: Stock = [[0.0; COHORT_EDU]; BANDS];
    stock[FIRST] = [10.0, 0.0, 0.0, 0.0];
    stock[2] = [5.0, 0.0, 0.0, 0.0];
    stock[BANDS - 1] = [0.0, 0.0, 0.0, 4.0];
    step(&mut stock, &[[1.0; STEPS]; PROGRESS]);
    assert_eq!(stock[FIRST], [1.0, 8.0, 0.0, 0.0]);
    assert_eq!(stock[FIRST + 1], [0.0, 2.0, 0.0, 0.0]);
    assert_eq!(stock[2], [4.0, 0.0, 0.0, 0.0]);
    assert_eq!(stock[BANDS - 1], [0.0, 0.0, 0.0, 4.0]);
    // Attainment above 34 is fixed.
    let mut old: Stock = [[0.0; COHORT_EDU]; BANDS];
    old[FIRST + PROGRESS] = [1.0, 2.0, 3.0, 4.0];
    let before = at_or_above(&old[FIRST + PROGRESS]).unwrap();
    let after = five_years_on(
        &old[FIRST + PROGRESS],
        FIRST + PROGRESS,
        &[[1.0; STEPS]; PROGRESS],
    );
    assert_eq!(after.unwrap(), before);
}

#[test]
fn a_country_takes_its_parts_rows_or_its_donors() {
    // Female rows of two countries, ALB three times AFG; maps as `read_wic_cohorts` returns them.
    let year = |cells: &[(usize, Levels)]| -> BTreeMap<String, CohortCells> {
        [("AFG", 1.0), ("ALB", 3.0)]
            .into_iter()
            .map(|(iso, scale)| {
                let mut c: CohortCells = [[[0.0; COHORT_EDU]; BANDS]; 2];
                for (band, levels) in cells {
                    c[1][*band] = levels.map(|v| v * scale);
                }
                (iso.to_owned(), c)
            })
            .collect()
    };
    let wic = [
        year(&[(FIRST + 1, [10.0, 20.0, 30.0, 40.0])]),
        year(&[(FIRST + 2, [5.0, 15.0, 30.0, 50.0]), (FIRST, ENTRANTS)]),
    ];
    let rows = |parts: &[&str], donor: Option<&str>| {
        let parts: Vec<String> = parts.iter().map(|p| (*p).to_owned()).collect();
        let [y1995, y2000] = [0, 1].map(|i| cohorts::structure(&parts, &wic[i], donor));
        let ones = [[[1.0; COHORT_EDU]; PROGRESS]; 2];
        Ok::<_, String>(progression::country(&y1995?, &y2000?, &ones).sexes[1])
    };
    let own = rows(&["AFG"], None).unwrap();
    // 20-24 in 1995 (10, 20, 30, 40) to 25-29 in 2000 (5, 15, 30, 50).
    assert!(gap(&own.rho[2], &[0.5, 0.5, 1.0 / 3.0]) < 1e-12, "{own:?}");
    assert!(
        gap(&own.rho[0], &[0.65, 25.0 / 65.0, 5.0 / 25.0]) < 1e-12,
        "{own:?}"
    );
    // A split country sums its parts; a country outside takes its donor's rows.
    assert_eq!(rows(&["AFG", "ALB"], None).unwrap(), own);
    let donor = rows(&["XXX"], Some("ALB")).unwrap();
    assert!(
        gap(donor.rho.as_flattened(), own.rho.as_flattened()) < 1e-12,
        "{donor:?}"
    );
    assert!(
        gap(donor.rate.as_flattened(), own.rate.as_flattened()) < 1e-12,
        "{donor:?}"
    );
    assert!(rows(&["XXX"], None).unwrap_err().contains("XXX"));
    assert!(rows(&["XXX"], Some("ZZZ")).unwrap_err().contains("ZZZ"));
}

#[test]
fn columns_are_country_sex_band_major() {
    let (y1995, y2000, s) = fixture();
    let row = progression::country(&y1995, &y2000, &s);
    let cols = progression::columns(&[row.clone(), row.clone()]).unwrap();
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "country", "sex", "band", "rho_1", "rho_2", "rho_3", "rate_1", "rate_2", "rate_3"
        ]
    );
    assert!(cols.iter().all(|(_, c)| c.len() == 2 * 2 * (PROGRESS + 1)));
    let col = |i: usize| cols[i].1.as_any();
    let country = col(0).downcast_ref::<UInt32Array>().unwrap();
    let sex = col(1).downcast_ref::<UInt8Array>().unwrap();
    let band = col(2).downcast_ref::<UInt8Array>().unwrap();
    // The second country's female 20-24 row.
    let r = 10 + 5 + 2;
    assert_eq!((country.value(r), sex.value(r), band.value(r)), (1, 1, 4));
    assert_eq!(band.values()[..5], [2, 3, 4, 5, 6]);
    let rho_2 = col(4).downcast_ref::<Float64Array>().unwrap();
    let rate_3 = col(8).downcast_ref::<Float64Array>().unwrap();
    assert_eq!(rho_2.value(r), row.sexes[1].rho[2][1]);
    assert_eq!(rate_3.value(r), row.sexes[1].rate[2][2]);
    // Band 2 carries the entry split.
    assert_eq!(rate_3.value(5), row.sexes[1].rate[0][2]);
    let line = progression::report(&[row.clone(), row]);
    assert!(
        line.contains("2 countries, 0 of 48 ratios clamped"),
        "{line}"
    );
    assert!(line.contains("0 of 60 rates and entry shares"), "{line}");
}

fn levels() -> impl Strategy<Value = Levels> {
    prop::array::uniform4(0.0..1000.0f64)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Ratios and rates lie in [0, 1], and every target the fit misses is counted.
    #[test]
    fn every_missed_target_is_counted(
        from in prop::array::uniform4(levels()),
        to in prop::array::uniform5(levels()),
    ) {
        let mut y1995: Stock = [[0.0; COHORT_EDU]; BANDS];
        let mut y2000: Stock = [[0.0; COHORT_EDU]; BANDS];
        y1995[FIRST..FIRST + PROGRESS].copy_from_slice(&from);
        y2000[FIRST..=FIRST + PROGRESS].copy_from_slice(&to);
        let s = survival();
        let got = ratios(&y1995, &y2000, &s[0]);
        prop_assert!(got.rho.iter().flatten().all(|r| (0.0..=1.0).contains(r)));
        let rho: [Rates; PROGRESS] = std::array::from_fn(|i| got.rho[i + 1]);
        let (rates, out_of_reach) = fit_rates(&y1995, &rho);
        prop_assert!(rates.iter().flatten().all(|m| (0.0..=1.0).contains(m)));
        let mut missed = 0;
        for (i, rho) in rho.iter().enumerate() {
            let a = FIRST + i;
            let (Some(at), Some(have)) =
                (at_or_above(&y1995[a]), five_years_on(&y1995[a], a, &rates))
            else {
                continue;
            };
            let want = targets(&at, rho);
            missed += (1..COHORT_EDU)
                .filter(|&k| (have[k] - want[k]).abs() >= TOLERANCE)
                .count();
        }
        prop_assert!(missed <= out_of_reach, "{missed} missed, {out_of_reach} counted");
        if let Some(at) = at_or_above(&y2000[FIRST]) {
            let (r, out_of_reach) = fit_entry(&at, &rates[0]);
            prop_assert!(r.iter().all(|x| (0.0..=1.0).contains(x)));
            let have = at_or_above(&stationary(&r, &rates[0], 400)).unwrap();
            let missed = (1..COHORT_EDU)
                .filter(|&k| (have[k] - at[k]).abs() >= TOLERANCE)
                .count();
            prop_assert!(missed <= out_of_reach, "{missed} missed, {out_of_reach} counted");
        }
    }
}
