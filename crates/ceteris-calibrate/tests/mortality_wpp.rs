//! The 2000 mortality tables against WPP 2024 (RFC 0547, ADR 0898), with the kernel as it runs.
//!
//! Criterion, fixed before the comparison (study 2026-12-22): for every country with its own
//! WPP rows, on the 2000 cohorts of the pack, the crude death rate within 0.5 per 1000 of WPP's
//! 2000 CDR, e0 by sex within 0.5 years of WPP's, and the band rates of 45-49 and 85-89 by sex
//! within 15 percent of WPP's mx. The CDR is the population kernel's over 2000 as a run steps
//! it, births included, over the year's mean persons; a country of 1 January 2000 that WPP
//! splits (`PARTS`) is held to its parts combined as the builder combines them (ADRs 0912, 0913).
//! e0 and the band rates are the kernel's own too (#1707): e0 that of the stationary population
//! of its annual death and exit rates by age group, education mixed by the cohorts, and the band
//! rate its annual death rate ([`figures`]). It runs on the committed CI pack and on the pack at
//! `CETERIS_PACK` (else `data/packs/2000`), each once it is built with RFC 0547's builder (its
//! standard keyed by country), and needs the pinned WPP files in the fetch cache; it skips
//! otherwise, as the other pack tests do. The committed CI pack predates the builder until the
//! owner-side build cuts it again (#1673).
//!
//! The synthetic tests need neither: they hold the builder's arithmetic to the kernel's and the
//! measure to a known life table.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, StringArray, UInt8Array, UInt32Array};

use ceteris_econ::migration::{ChoiceSet, Migration};
use ceteris_econ::pop::{
    Ageing, Brass, ByGroup, CELLS, Cohorts, CountryMortality as Kernel, Demography, Drivers,
    ENTRY_BAND, FERT_BANDS, Fertility, InfantStart, LifeTables as KernelLife, N_AGE, N_EDU, N_SEX,
    OPEN, PACK_CELLS, PROGRESS_BANDS, PROGRESSION_ROWS, PackTables, Progression, band_of, cell,
};
use ceteris_econ::rounding::{Split, carried_total};
use ceteris_econ_io::population::{self, MORTALITY_STANDARD};
use ceteris_geo::pack::{read_table, strings};
use ceteris_pack::econ::cohorts::Country;
use ceteris_pack::econ::mortality::{self, CountryMortality};
use ceteris_pack::read::people::PARTS;
use ceteris_pack::read::wpp::{
    BANDS, BySexBand, EDGES, INDICATORS, Infant, InfantRows, LIFE_TABLE, LifeTables, POPULATION,
    Table, read_crude_death_rates, read_infant_rows, read_life_tables, read_population,
};

/// The origin year of the packs.
const ORIGIN: i64 = 2000;
/// ADR 0898's criterion, its CDR at the nearest count where the band holds none (ADR 0940).
const CDR_TOLERANCE: f64 = 0.5;
const E0_TOLERANCE: f64 = 0.5;
const RATE_TOLERANCE: f64 = 0.15;
/// Bands 45-49 and 85-89.
const CHECKED_BANDS: [usize; 2] = [9, 17];

/// `row` as the kernel's one-country Brass table, its rate factors included (RFC 0556).
fn kernel(row: &CountryMortality) -> Brass {
    Brass::one(
        row.standard,
        Kernel {
            beta: row.beta,
            national: row.alpha,
            alpha: row.alpha_edu,
            e100: row.e100,
        },
        row.life.factor,
    )
}

/// The kernel age group whose Brass risk is pack band `b`'s: ages 1 to 4 for band 0-4 (age 0
/// has the same risk), else `b + 1`.
fn group(b: usize) -> usize {
    b + 1
}

/// The index of (band, sex, education) in a pack cohort block.
fn pack_cell(b: usize, s: usize, e: usize) -> usize {
    (b * N_SEX + s) * N_EDU + e
}

/// Rows of ages 0 and 1 for `tables`, by sex: 60 percent of band 0-4's deaths in the first
/// year, deaths at 0.3 years on average in age 0 and mid-interval from 1 to 5.
fn infant_of(tables: &[Table; 2]) -> [Infant; 2] {
    std::array::from_fn(|s| {
        let l5 = tables[s].l[1];
        let l1 = 1.0 - 0.6 * (1.0 - l5);
        let (big_l0, big_l1) = (0.3 + 0.7 * l1, 2.0 * (l1 + l5));
        Infant {
            m0: (1.0 - l1) / big_l0,
            l1,
            big_l0,
            m1: (l1 - l5) / big_l1,
            big_l1,
        }
    })
}

/// [`mortality::country`] on `national` with its rows of ages 0 and 1 and `births`.
fn built(
    national: &[Table; 2],
    births: f64,
    cohorts: &Country,
) -> Result<(CountryMortality, mortality::Checked), String> {
    mortality::country(national, &infant_of(national), births, cohorts)
}

/// A Gompertz-Makeham table on the edges; e is a placeholder but for e at 100.
fn gompertz(scale: f64, young: f64, e100: f64) -> Table {
    let cumulative = |x: f64| young * x + scale * 0.00005 * (libm::exp(0.09 * x) - 1.0) / 0.09;
    let l: [f64; EDGES] = std::array::from_fn(|i| {
        libm::exp(-cumulative(5.0 * i as f64) - if i > 0 { 0.02 } else { 0.0 })
    });
    let mut m: [f64; EDGES] = std::array::from_fn(|i| {
        let x = 5.0 * i as f64;
        (cumulative(x + 5.0) - cumulative(x)) / 5.0
    });
    m[0] += 0.02 / 5.0;
    m[EDGES - 1] = 1.0 / e100;
    let mut e = [50.0; EDGES];
    e[EDGES - 1] = e100;
    Table { l, e, m }
}

/// The builder's rows run in the kernel: every level's monthly risk is the builder's bit for bit,
/// and the kernel's education mix on the cohorts dies at the national table's monthly risk in
/// every band and sex within 1e-9 (ADR 0898's identity, checked with the kernel itself). The row's
/// `rate_gap` is the kernel's own.
#[test]
fn the_kernel_reproduces_the_built_national_risks() {
    let national = [gompertz(1.1, 0.0009, 1.7), gompertz(0.6, 0.0004, 2.3)];
    let mut counts = [[[0u64; 4]; BANDS]; 2];
    for (s, sex) in counts.iter_mut().enumerate() {
        for (a, band) in sex.iter_mut().enumerate() {
            let n = 4000 - 150 * a as u64 + 7 * s as u64;
            *band = if a < mortality::AGE_15 {
                [n, 0, 0, 0]
            } else {
                [n / 5 + 40 * a as u64, n / 3, n / 4, n / 6]
            };
        }
    }
    let cohorts = Country {
        counts,
        donor: None,
    };
    let (row, checked) = built(&national, 2000.0, &cohorts).unwrap();
    eprintln!(
        "synthetic country: band risk within {:.2e}, e15 gaps within {:.2e} years, {} rounds, \
         rate_gap {:.4}",
        checked.risk, checked.e15, checked.rounds, row.rate_gap
    );
    let brass = kernel(&row);
    for (s, by_band) in counts.iter().enumerate() {
        for (a, band) in by_band.iter().enumerate() {
            let level = |e: usize| {
                if a < mortality::AGE_15 {
                    row.alpha
                } else {
                    row.alpha_edu[e]
                }
            };
            let mut deaths = 0.0;
            for (e, &n) in band.iter().enumerate() {
                let q = brass.monthly_q(0, group(a), s, e);
                if a == 0 {
                    assert_eq!(q.to_bits(), brass.monthly_q(0, 0, s, e).to_bits(), "age 0");
                }
                let built = mortality::risk(&row.standard[s], level(e), row.beta, row.e100[s], a);
                assert_eq!(
                    q.to_bits(),
                    built.to_bits(),
                    "sex {s} band {a} education {e}"
                );
                deaths += n as f64 * q;
            }
            let n: u64 = band.iter().sum();
            let want = mortality::national_risk(&national[s].l, national[s].e[EDGES - 1], a);
            let got = deaths / n as f64;
            assert!(
                (got / want - 1.0).abs() <= 1e-9,
                "sex {s} band {a}: {got} against {want}"
            );
        }
    }
    // the row's rate gap is the largest of the kernel's own death rates against the table's
    // (ADR 0958)
    let young = infant_of(&national);
    let mut worst: f64 = 0.0;
    for (s, by_band) in counts.iter().enumerate() {
        for g in 0..N_AGE {
            let band = &by_band[band_of(g)];
            let deaths: f64 = (0..N_EDU)
                .map(|e| band[e] as f64 * brass.annual_rate(0, g, s, e))
                .sum();
            let wpp = match g {
                0 => young[s].m0,
                1 => young[s].m1,
                _ => national[s].m[g - 1],
            };
            let rate = deaths / band.iter().sum::<u64>() as f64;
            worst = worst.max((rate / wpp - 1.0).abs());
        }
    }
    assert!(
        (row.rate_gap - worst).abs() <= 1e-12,
        "{} against the kernel's {worst}",
        row.rate_gap
    );
}

/// One country's 2000 life-table figures under the kernel on its cohorts.
struct Figures {
    e0: [f64; 2],
    /// The kernel's annual death rate `m`, bands 45-49 and 85-89, by sex.
    rates: [[f64; 2]; 2],
}

/// The kernel's 2000 life-table figures of country `c` of `brass` and `exit` (its exit rates a
/// year by sex and group, [`Ageing`]'s) on `counts` (persons by pack band, sex and education,
/// the pack's cell order), measured on the kernel's own flows (#1707). Each kernel group `a`
/// of sex `s` dies at `m_a`, [`Brass::annual_rate`] mixed over education by the persons of its
/// pack band ([`band_of`]), and leaves at `x_a`, `exit[s][a]`. A band without persons takes the
/// builder's education shares for it ([`mortality::shares`]: the nearest lower band's with
/// persons, else education 0). e0 by sex is that of the stationary population of these flows
/// ([`stationary_e0`]); the band rate compared with WPP's mx is `m` of the one kernel group
/// that makes up the band (45-49 and 85-89 are groups 10 and 18). An error names a group with
/// neither deaths nor exits, which has no stationary population.
fn figures(
    brass: &Brass,
    exit: &ByGroup<OPEN>,
    c: usize,
    counts: &[u64],
) -> Result<Figures, String> {
    let shares = mortality::shares(&Country {
        counts: std::array::from_fn(|s| {
            std::array::from_fn(|a| std::array::from_fn(|e| counts[pack_cell(a, s, e)]))
        }),
        donor: None,
    });
    let mut m = [[0.0; N_AGE]; N_SEX];
    for (s, rates) in m.iter_mut().enumerate() {
        for (a, rate) in rates.iter_mut().enumerate() {
            let b = band_of(a);
            let (mut n_band, mut d_band) = (0.0, 0.0);
            for e in 0..N_EDU {
                let n = counts[pack_cell(b, s, e)] as f64;
                n_band += n;
                d_band += n * brass.annual_rate(c, a, s, e);
            }
            *rate = if n_band > 0.0 {
                d_band / n_band
            } else {
                (0..N_EDU)
                    .map(|e| shares[s][b][e] * brass.annual_rate(c, a, s, e))
                    .sum()
            };
        }
    }
    let mut e0 = [0.0; N_SEX];
    for (s, (e0, (rates, exits))) in e0.iter_mut().zip(m.iter().zip(exit)).enumerate() {
        *e0 = stationary_e0(rates, exits).map_err(|e| format!("sex {s}: {e}"))?;
    }
    Ok(Figures {
        e0,
        rates: CHECKED_BANDS.map(|b| [0, 1].map(|s| m[s][group(b)])),
    })
}

/// Life expectancy at birth of the stationary population of a kernel's flows by age group:
/// deaths at `m[a]` and exits at `x[a]` a year, the open group dying at `m[OPEN]` with no exit.
/// From `l_0 = 1`, each group holds `L_a = l_a / (m_a + x_a)` person-years and passes on
/// `l_{a+1} = l_a x_a / (m_a + x_a)`; the open group holds `l / m`; e0 is the sum of the `L_a`.
/// Where `m_a + x_a` is not positive the group keeps everyone it receives for ever and nothing
/// divides: that arises only with no exit, and is an error naming the group, never a silent
/// infinity or zero.
fn stationary_e0(m: &[f64; N_AGE], x: &[f64; OPEN]) -> Result<f64, String> {
    let (mut l, mut e0) = (1.0, 0.0);
    for (a, &rate) in m.iter().enumerate() {
        let exit = x.get(a).copied().unwrap_or(0.0);
        let out = rate + exit;
        if out.is_nan() || out <= 0.0 {
            return Err(format!(
                "age group {a} has neither deaths nor exits (m {rate}, x {exit}): the kernel's \
                 flows have no stationary population"
            ));
        }
        e0 += l / out;
        l *= exit / out;
    }
    Ok(e0)
}

/// A stationary life table by hand on the kernel's age groups, as the kernel's own stationary
/// test builds one: Gompertz-Makeham survival at `scale` below a child mortality of `q0` in the
/// first year and `q14` from 1 to 5; person-years by the trapezoid within each group, age 0's
/// with deaths at 0.3 years, the open group `l_100 e100`; deaths at `m = d / L` (the open group
/// at `1 / e100`) and exits at `l_{x+n} / L_x`. Returns survivorship at the pack's edges and, by
/// kernel group, the person-years L, the death rates m and the exit rates.
fn known_table(
    scale: f64,
    q0: f64,
    q14: f64,
    e100: f64,
) -> ([f64; EDGES], [f64; N_AGE], [f64; N_AGE], [f64; OPEN]) {
    let g = |x: f64| libm::exp(-0.0005 * x - scale * 0.00005 * (libm::exp(0.09 * x) - 1.0) / 0.09);
    let (l1, l5) = (1.0 - q0, (1.0 - q0) * (1.0 - q14));
    let l: [f64; EDGES] = std::array::from_fn(|b| {
        if b == 0 {
            1.0
        } else {
            l5 * g(5.0 * b as f64) / g(5.0)
        }
    });
    let (mut big, mut m, mut exit) = ([0.0; N_AGE], [0.0; N_AGE], [0.0; OPEN]);
    big[0] = 0.3 + 0.7 * l1;
    big[1] = 2.0 * (l1 + l5);
    m[0] = (1.0 - l1) / big[0];
    m[1] = (l1 - l5) / big[1];
    exit[0] = l1 / big[0];
    exit[1] = l5 / big[1];
    for a in 2..OPEN {
        let b = band_of(a);
        big[a] = 2.5 * (l[b] + l[b + 1]);
        m[a] = (l[b] - l[b + 1]) / big[a];
        exit[a] = l[b + 1] / big[a];
    }
    big[OPEN] = l[EDGES - 1] * e100;
    m[OPEN] = 1.0 / e100;
    (l, big, m, exit)
}

/// #1707: the measure is the kernel's own flows. A kernel that dies at a known life table's `m`
/// (its Brass standard the table, level 0, slope 1, rate factors `m / h`) and leaves at its
/// `l_{x+n} / L_x` has as its stationary population that table, so [`figures`] gives the
/// table's e0, the sum of its person-years, within 1e-9 years by sex, and its band rates are
/// the table's `m` of groups 10 and 18; the cohorts' education mix does not matter (every level
/// dies alike), and the empty open band takes the builder's shares. The Brass risk compounded
/// over five-year bands misses this e0 by far more.
#[test]
fn a_stationary_population_of_a_known_table_gives_its_e0() {
    let sexes = [
        known_table(1.6, 0.14, 0.09, 1.6),
        known_table(1.2, 0.12, 0.085, 1.9),
    ];
    let mortality = Kernel {
        beta: 1.0,
        national: 0.0,
        alpha: [0.0; N_EDU],
        e100: [1.6, 1.9],
    };
    let mut brass = Brass::one([sexes[0].0, sexes[1].0], mortality, [[1.0; N_AGE]; N_SEX]);
    for (s, sex) in sexes.iter().enumerate() {
        for a in 0..OPEN {
            let h = -12.0 * libm::log1p(-brass.monthly_q(0, a, s, 0));
            brass.factor[0][s][a] = sex.2[a] / h;
        }
    }
    let exit = [sexes[0].3, sexes[1].3];
    let counts: Vec<u64> = (0..PACK_CELLS)
        .map(|k| {
            if k / (N_SEX * N_EDU) == EDGES - 1 {
                0
            } else {
                1000 + 37 * k as u64
            }
        })
        .collect();
    let f = figures(&brass, &exit, 0, &counts).unwrap();
    for (s, sex) in sexes.iter().enumerate() {
        let e0: f64 = sex.1.iter().sum();
        eprintln!("sex {s}: e0 {:.12} against the table's {e0:.12}", f.e0[s]);
        assert!(
            (f.e0[s] - e0).abs() <= 1e-9,
            "sex {s}: {} against {e0}",
            f.e0[s]
        );
        for (i, &b) in CHECKED_BANDS.iter().enumerate() {
            let m = sex.2[group(b)];
            assert!(
                (f.rates[i][s] / m - 1.0).abs() <= 1e-12,
                "sex {s} band {b}: {} against {m}",
                f.rates[i][s]
            );
        }
    }
}

/// #1707: a group with neither deaths nor exits keeps everyone it receives, so the kernel's
/// flows have no stationary population and the measure is an error naming the group, whether
/// it is a group below the open one with no exit or the open group at no deaths.
#[test]
fn a_group_with_neither_deaths_nor_exits_is_an_error() {
    let (mut m, mut x) = ([0.01; N_AGE], [0.2; OPEN]);
    assert!(stationary_e0(&m, &x).is_ok());
    (m[7], x[7]) = (0.0, 0.0);
    let e = stationary_e0(&m, &x).unwrap_err();
    assert!(e.starts_with("age group 7 "), "{e}");
    let mut m = [0.01; N_AGE];
    m[OPEN] = 0.0;
    let e = stationary_e0(&m, &[0.2; OPEN]).unwrap_err();
    assert!(e.starts_with("age group 21 "), "{e}");
}

/// The kernel's 2000 crude death rate of country `c` of `t` on `cells`, the country's provinces'
/// pack cohort blocks in province order: the population kernel started from them as a run starts
/// it (band 0 split by the country's births, ADR 0919) and stepped through ticks 0 to 11 as a
/// run's sections step it (education on the education tick, then deaths and ageing on the
/// month-start stock and fertility each month, province by province at the country's tables,
/// rate factors and exit rates, tempo drift and the progression elasticities zero), the year's deaths per 1000 of the year's mean persons (the trapezoid of
/// the thirteen month-boundary stocks), as WPP's CDR is the year's deaths over the 1 July
/// population. The newborns' deaths are in it, as in a run and in WPP's.
fn year_cdr(t: &PackTables, c: usize, cells: &[u64]) -> f64 {
    let (died, persons) = year(t, c, cells);
    1000.0 * died as f64 / persons
}

/// [`year_cdr`]'s deaths and mean persons.
fn year(t: &PackTables, c: usize, cells: &[u64]) -> (u64, f64) {
    let (demography, mut cohorts, country) = start(t, c, cells);
    let (died, persons) = kernel_year(&demography, &mut cohorts, &country, 0);
    (died, persons)
}

/// Country `c` of `t` at the start of a run on `cells`: its demography, its cohorts and each
/// province's country.
fn start(t: &PackTables, c: usize, cells: &[u64]) -> (Demography, Cohorts, Vec<usize>) {
    let np = cells.len() / PACK_CELLS;
    let life = t
        .life
        .as_ref()
        .expect("econ_mortality has its life-table columns (RFC 0556)");
    let demography = Demography {
        ageing: Some(Ageing {
            exit: life.exit.clone(),
        }),
        mortality: Some(Brass {
            std_l: t.std_l.clone(),
            country: t.mortality.clone(),
            factor: life.factor.clone(),
        }),
        fertility: Some(Fertility {
            tfr: vec![t.tfr[c]; np],
            mu: vec![t.mu[c]; np],
            mu_rate: vec![[0.0; N_EDU]; np],
        }),
        education: Some(Progression {
            rate: t.progression.clone(),
            eps_spend: 0.0,
            eps_income: 0.0,
            drivers: Drivers::default(),
            rise: Vec::new(),
        }),
        health: None,
        own_falls: None,
        small_falls: None,
    };
    let country = vec![c; np];
    let cohorts = Cohorts::from_bands(cells, &country, &life.start);
    (demography, cohorts, country)
}

/// The kernel's deaths over year `year` (0 the first) and the year's mean persons, the
/// trapezoid of the thirteen month-boundary stocks.
fn kernel_year(
    demography: &Demography,
    cohorts: &mut Cohorts,
    country: &[usize],
    year: u32,
) -> (u64, f64) {
    let (mut died, mut years) = (0, cohorts.total() as f64 / 2.0);
    for month in 0..12 {
        died += demography
            .step_in(cohorts, 12 * year + month, country, None)
            .total_deaths();
        years += if month == 11 { 0.5 } else { 1.0 } * cohorts.total() as f64;
    }
    (died, years / 12.0)
}

/// Whether `died` deaths over `persons` mean persons meet WPP's crude death rate `wpp`: within
/// [`CDR_TOLERANCE`] of it, or, where the band `(wpp -/+ 0.5) persons / 1000` holds no whole
/// number of deaths, at the whole number nearest the band, both on an exact tie (ADR 0940).
fn meets_cdr(died: u64, persons: f64, wpp: f64) -> bool {
    let lo = (wpp - CDR_TOLERANCE) * persons / 1000.0;
    let hi = (wpp + CDR_TOLERANCE) * persons / 1000.0;
    if libm::ceil(lo) <= libm::floor(hi) {
        return (1000.0 * died as f64 / persons - wpp).abs() <= CDR_TOLERANCE;
    }
    let (below, above) = (libm::floor(lo), libm::ceil(hi));
    let died = died as f64;
    (died == below && lo - below <= above - hi) || (died == above && above - hi <= lo - below)
}

/// ADR 0940: the Holy See's band, 12.23 -/+ 0.5 per 1000 of 696 persons, is 8.16 to 8.86
/// deaths: 9 is nearest and passes, 8 and 10 fail. A tie passes both, and a band with a whole
/// number in it keeps the limit.
#[test]
fn a_band_without_a_whole_count_takes_the_nearest() {
    let passing = |persons: f64, wpp: f64| -> Vec<u64> {
        (0..40).filter(|&d| meets_cdr(d, persons, wpp)).collect()
    };
    assert_eq!(passing(696.0, 12.23), [9]);
    // 500 persons at 5 per 1000: 2.25 to 2.75 deaths, 0.25 from 2 and from 3
    assert_eq!(passing(500.0, 5.0), [2, 3]);
    // 500 persons at 4.75: 2.125 to 2.625 deaths, nearest 2
    assert_eq!(passing(500.0, 4.75), [2]);
    // 4,000 persons at 5.0: 18 to 22 deaths
    assert_eq!(passing(4000.0, 5.0), [18, 19, 20, 21, 22]);
}

/// WPP's 2000 tables and CDR for pack country `code`: its own rows, or for a country of
/// `PARTS` its parts' tables and rows of ages 0 and 1 (`rows`) combined as the builder combines
/// them ([`mortality::country_tables`], RFC 0564) and their CDRs weighted by each part's 1 July
/// persons; `None` where WPP has neither.
fn wpp_of(
    code: &str,
    tables: &LifeTables,
    rows: &InfantRows,
    cdr: &BTreeMap<String, f64>,
    population: &BTreeMap<String, BySexBand>,
) -> Option<([Table; 2], f64)> {
    let Some((_, parts)) = PARTS.iter().find(|(c, _)| *c == code) else {
        return Some((tables.countries.get(code)?.clone(), *cdr.get(code)?));
    };
    let parts: Vec<String> = parts.iter().map(|p| (*p).to_owned()).collect();
    let (table, _) = mortality::country_tables(&parts, tables, rows, population).ok()?;
    let (mut deaths, mut persons) = (0.0, 0.0);
    for p in &parts {
        if let (Some(_), Some(&rate), Some(pop)) =
            (tables.countries.get(p), cdr.get(p), population.get(p))
        {
            let n: f64 = pop.iter().flatten().sum();
            deaths += rate * n;
            persons += n;
        }
    }
    (persons > 0.0).then(|| (table, deaths / persons))
}

/// The packs to hold to WPP: the committed CI pack and the one at `CETERIS_PACK` (else
/// `data/packs/2000`), each where it exists.
fn packs() -> Vec<PathBuf> {
    let ci = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    let mut out = vec![ci];
    let full = ceteris_geo::pack::default_dir();
    if full.join(population::COHORTS).exists() {
        out.push(full);
    }
    out
}

/// Whether the pack at `dir` was built with RFC 0547's builder: its standard keyed by country.
fn built_per_country(dir: &Path) -> bool {
    read_table(&dir.join(MORTALITY_STANDARD))
        .map(|t| t.column_by_name("country").is_some())
        .unwrap_or(false)
}

/// Country `code`'s persons in `t` by cell, summed over its provinces, and its provinces' cohort
/// blocks in province order.
fn cohorts_of(t: &PackTables, province_country: &[String], code: &str) -> (Vec<u64>, Vec<u64>) {
    let mut counts = vec![0u64; PACK_CELLS];
    let mut cells = Vec::new();
    for (p, country) in province_country.iter().enumerate() {
        if country == code {
            let block = &t.cohorts[p * PACK_CELLS..(p + 1) * PACK_CELLS];
            for (k, n) in block.iter().enumerate() {
                counts[k] += n;
            }
            cells.extend_from_slice(block);
        }
    }
    (counts, cells)
}

/// ADR 0898's criterion on the pack at `dir` against WPP's tables by ISO code (`tables`, with
/// their rows of ages 0 and 1 `rows` for a `PARTS` country), crude death rates (`cdr`) and 1 July persons (`population`, for the parts of a `PARTS` country):
/// the countries held (those with their own WPP rows and persons) and one line per country
/// outside it.
fn criterion(
    dir: &Path,
    tables: &LifeTables,
    rows: &InfantRows,
    cdr: &BTreeMap<String, f64>,
    population: &BTreeMap<String, BySexBand>,
) -> (usize, Vec<String>) {
    let codes = strings(
        &read_table(&dir.join("econ_countries.arrow")).unwrap(),
        "code",
    )
    .unwrap();
    let province_country = strings(
        &read_table(&dir.join("provinces.arrow")).unwrap(),
        "country",
    )
    .unwrap();
    let n_pack = province_country.len();
    let economy: Vec<u32> = (0..n_pack as u32).collect();
    let t = population::read(dir, n_pack, &economy, codes.len())
        .unwrap()
        .expect("a pack with econ_cohorts");
    let life = t
        .life
        .as_ref()
        .expect("econ_mortality has its life-table columns (RFC 0556)");
    let brass = Brass {
        std_l: t.std_l.clone(),
        country: t.mortality.clone(),
        factor: life.factor.clone(),
    };
    let mut failures = Vec::new();
    let mut held = 0;
    for (c, code) in codes.iter().enumerate() {
        let Some((table, wpp_cdr)) = wpp_of(code, tables, rows, cdr, population) else {
            continue;
        };
        let (counts, cells) = cohorts_of(&t, &province_country, code);
        if counts.iter().sum::<u64>() == 0 {
            continue;
        }
        held += 1;
        let f = match figures(&brass, &life.exit[c], c, &counts) {
            Ok(f) => f,
            Err(e) => {
                failures.push(format!("{code}: {e}"));
                continue;
            }
        };
        let (died, persons) = year(&t, c, &cells);
        let mut fail = Vec::new();
        if !meets_cdr(died, persons, wpp_cdr) {
            let rate = 1000.0 * died as f64 / persons;
            fail.push(format!(
                "CDR {rate:.2} ({died} deaths of {persons:.0} persons) against {wpp_cdr:.2}"
            ));
        }
        for (s, wpp_sex) in table.iter().enumerate() {
            if (f.e0[s] - wpp_sex.e[0]).abs() > E0_TOLERANCE {
                fail.push(format!(
                    "e0 sex {s} {:.2} against {:.2}",
                    f.e0[s], wpp_sex.e[0]
                ));
            }
            for (i, &a) in CHECKED_BANDS.iter().enumerate() {
                let ratio = f.rates[i][s] / wpp_sex.m[a];
                if (ratio - 1.0).abs() > RATE_TOLERANCE {
                    fail.push(format!("band {a} sex {s} at {ratio:.3} of mx"));
                }
            }
        }
        if !fail.is_empty() {
            failures.push(format!("{code}: {}", fail.join(", ")));
        }
    }
    (held, failures)
}

/// WPP's 2000 life tables, their rows of ages 0 and 1, crude death rates and 1 July persons.
type Wpp2000 = (
    LifeTables,
    InfantRows,
    BTreeMap<String, f64>,
    BTreeMap<String, BySexBand>,
);

/// [`Wpp2000`] from the fetch cache; `None`, saying so, where a pinned file is not there.
fn wpp_2000() -> Option<Wpp2000> {
    let files = [LIFE_TABLE, INDICATORS, POPULATION].map(ceteris_pack::fetch::path_of);
    if !files.iter().all(|f| f.exists()) {
        eprintln!(
            "skipping: {LIFE_TABLE}, {INDICATORS} and {POPULATION} are not all in the fetch \
             cache; fetch them with `ceteris pack fetch`"
        );
        return None;
    }
    let [lt, ind, pop] = files;
    Some((
        read_life_tables(&lt, ORIGIN).unwrap(),
        read_infant_rows(&lt, ORIGIN).unwrap(),
        read_crude_death_rates(&ind, ORIGIN).unwrap(),
        read_population(&pop, ORIGIN).unwrap(),
    ))
}

/// The CDR measured three ways for every country held on each pack, owner-side and on request
/// (#1695): the year of monthly risk on the 1 January stock without ageing or births over that
/// stock (the measure before ADR 0912), the same deaths over the year's mean persons, and the
/// kernel's year as a run steps it ([`year_cdr`]), each beside WPP's.
#[test]
#[ignore = "a diagnostic: prints the CDR decomposition, asserts nothing"]
fn cdr_decomposition() {
    let Some((tables, rows, cdr, population)) = wpp_2000() else {
        return;
    };
    for dir in packs().into_iter().filter(|d| built_per_country(d)) {
        let codes = strings(
            &read_table(&dir.join("econ_countries.arrow")).unwrap(),
            "code",
        )
        .unwrap();
        let province_country = strings(
            &read_table(&dir.join("provinces.arrow")).unwrap(),
            "country",
        )
        .unwrap();
        let n_pack = province_country.len();
        let economy: Vec<u32> = (0..n_pack as u32).collect();
        let t = population::read(&dir, n_pack, &economy, codes.len())
            .unwrap()
            .unwrap();
        let brass = Brass {
            std_l: t.std_l.clone(),
            country: t.mortality.clone(),
            factor: t.life.as_ref().map_or_else(Vec::new, |l| l.factor.clone()),
        };
        println!("{}: code stock_jan stock_mean run wpp", dir.display());
        for (c, code) in codes.iter().enumerate() {
            let Some((_, wpp_cdr)) = wpp_of(code, &tables, &rows, &cdr, &population) else {
                continue;
            };
            let (counts, cells) = cohorts_of(&t, &province_country, code);
            let persons: u64 = counts.iter().sum();
            if persons == 0 {
                continue;
            }
            let (mut died, mut mean) = (0.0, 0.0);
            for (k, &n) in counts.iter().enumerate() {
                let (a, rest) = (k / (N_SEX * N_EDU), k % (N_SEX * N_EDU));
                let q = brass.monthly_q(c, group(a), rest / N_EDU, rest % N_EDU);
                let n = n as f64;
                died += n * (1.0 - libm::pow(1.0 - q, 12.0));
                mean += (0..=12)
                    .map(|m| {
                        let w = if m == 0 || m == 12 { 0.5 } else { 1.0 };
                        w * n * libm::pow(1.0 - q, m as f64)
                    })
                    .sum::<f64>()
                    / 12.0;
            }
            println!(
                "{code} {:.2} {:.2} {:.2} {wpp_cdr:.2}",
                1000.0 * died / persons as f64,
                1000.0 * died / mean,
                year_cdr(&t, c, &cells)
            );
        }
    }
}

#[test]
fn every_country_with_its_own_wpp_rows_meets_the_criterion() {
    let Some((tables, rows, cdr, population)) = wpp_2000() else {
        return;
    };
    let mut checked_any = false;
    for dir in packs() {
        if !built_per_country(&dir) {
            eprintln!(
                "skipping {}: its econ_mortality_standard predates RFC 0547 (not keyed by \
                 country); cut it again with the new builder (#1673)",
                dir.display()
            );
            continue;
        }
        checked_any = true;
        let (held, failures) = criterion(&dir, &tables, &rows, &cdr, &population);
        eprintln!(
            "{}: {held} countries with their own WPP rows held to WPP 2000, {} outside the \
             criterion",
            dir.display(),
            failures.len()
        );
        assert!(
            held > 0,
            "{}: no country with its own WPP rows",
            dir.display()
        );
        assert!(
            failures.is_empty(),
            "{}:\n{}",
            dir.display(),
            failures.join("\n")
        );
    }
    if !checked_any {
        eprintln!("skipping: no pack built with RFC 0547's builder");
    }
}

fn put(dir: &Path, name: &str, cols: Vec<(&str, ArrayRef)>) {
    let batch =
        ceteris_pack::table::batch(cols.into_iter().map(|(n, a)| (n.to_owned(), a)).collect())
            .unwrap();
    ceteris_pack::table::write(&dir.join(name), &batch, &Default::default()).unwrap();
}

/// The life table of the band risks of `l` (constant hazard within a band, the open band at
/// `1 / e100`), with its e0 and its band death rates: what WPP reports for the table.
fn as_wpp(l: &[f64; EDGES], e100: f64) -> Table {
    let mut m = [0.0; EDGES];
    let mut years = l[EDGES - 1] * e100;
    m[EDGES - 1] = 1.0 / e100;
    for a in 0..EDGES - 1 {
        let h = -libm::log(l[a + 1] / l[a]) / 5.0;
        m[a] = h;
        years += l[a] * (1.0 - l[a + 1] / l[a]) / h;
    }
    let mut e = [0.0; EDGES];
    e[0] = years;
    e[EDGES - 1] = e100;
    Table { l: *l, e, m }
}

/// The criterion on a pack of two countries built with the builder: each meets it against the
/// WPP figures of its own national table (e0 from the table, not the kernel) and the kernel's
/// year on the built rows, so the reading, the cohort sums by country and the kernel's figures
/// agree; a country whose levels are off fails, named.
#[test]
fn a_built_pack_meets_the_criterion_and_a_spoilt_one_does_not() {
    let codes = ["AAA", "BBB"];
    let national = [
        [gompertz(1.1, 0.0009, 1.7), gompertz(0.6, 0.0004, 2.3)],
        [gompertz(2.5, 0.002, 1.5), gompertz(1.8, 0.0015, 1.9)],
    ];
    let cohorts: [Country; 2] = std::array::from_fn(|c| {
        let mut counts = [[[0u64; 4]; BANDS]; 2];
        for (s, sex) in counts.iter_mut().enumerate() {
            for (a, band) in sex.iter_mut().enumerate() {
                let n = (4000 - 150 * a as u64 + 7 * s as u64) * (c as u64 + 1);
                *band = if a < mortality::AGE_15 {
                    [n, 0, 0, 0]
                } else {
                    [n / 5 + 40 * a as u64, n / 3, n / 4, n / 6]
                };
            }
        }
        Country {
            counts,
            donor: None,
        }
    });
    let rows: Vec<CountryMortality> = (0..2)
        .map(|c| {
            built(&national[c], 2500.0 * (c + 1) as f64, &cohorts[c])
                .unwrap()
                .0
        })
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let write_pack = |rows: &[CountryMortality]| {
        put(
            d,
            "econ_countries.arrow",
            vec![(
                "code",
                Arc::new(StringArray::from(codes.to_vec())) as ArrayRef,
            )],
        );
        put(
            d,
            "provinces.arrow",
            vec![(
                "country",
                Arc::new(StringArray::from(codes.to_vec())) as ArrayRef,
            )],
        );
        let counts: Vec<[[[u64; 4]; BANDS]; 2]> = cohorts.iter().map(|c| c.counts).collect();
        let cols = ceteris_pack::econ::cohorts::columns(&counts).unwrap();
        put(
            d,
            population::COHORTS,
            cols.iter().map(|(n, a)| (n.as_str(), a.clone())).collect(),
        );
        let cols = mortality::columns(rows);
        put(
            d,
            MORTALITY_STANDARD,
            cols.iter().map(|(n, a)| (n.as_str(), a.clone())).collect(),
        );
        let cols = mortality::country_columns(rows);
        put(
            d,
            population::MORTALITY,
            cols.iter().map(|(n, a)| (n.as_str(), a.clone())).collect(),
        );
        let k = |n: usize, f: &dyn Fn(usize) -> usize| -> ArrayRef {
            Arc::new(UInt8Array::from_iter_values((0..n).map(|r| f(r) as u8)))
        };
        let c = |n: usize, per: usize| -> ArrayRef {
            Arc::new(UInt32Array::from_iter_values(
                (0..n).map(|r| (r / per) as u32),
            ))
        };
        put(
            d,
            population::FERTILITY,
            vec![
                ("country", c(8, 4)),
                ("edu", k(8, &|r| r % 4)),
                ("tfr", Arc::new(Float64Array::from(vec![2.0; 8]))),
                ("mu", Arc::new(Float64Array::from(vec![28.0; 8]))),
            ],
        );
        let rows = 2 * N_SEX * PROGRESSION_ROWS;
        let mut prog = vec![
            ("country", c(rows, N_SEX * PROGRESSION_ROWS)),
            ("sex", k(rows, &|r| r / PROGRESSION_ROWS % N_SEX)),
            (
                "band",
                k(rows, &|r| band_of(ENTRY_BAND) + r % PROGRESSION_ROWS),
            ),
        ];
        for name in ["rate_1", "rate_2", "rate_3"] {
            prog.push((
                name,
                Arc::new(Float64Array::from(vec![0.1; rows])) as ArrayRef,
            ));
        }
        put(d, population::PROGRESSION, prog);
    };
    write_pack(&rows);
    assert!(built_per_country(d));
    let wpp: BTreeMap<String, [Table; 2]> = (0..2)
        .map(|c| {
            let t = &national[c];
            (
                codes[c].to_owned(),
                [
                    as_wpp(&t[0].l, t[0].e[EDGES - 1]),
                    as_wpp(&t[1].l, t[1].e[EDGES - 1]),
                ],
            )
        })
        .collect();
    // WPP's CDR: the kernel's year on the built rows, so the spoilt levels below depart from it
    let t = population::read(d, 2, &[0, 1], 2).unwrap().unwrap();
    let cdr: BTreeMap<String, f64> = (0..2)
        .map(|c| {
            let cells = &t.cohorts[c * PACK_CELLS..(c + 1) * PACK_CELLS];
            (codes[c].to_owned(), year_cdr(&t, c, cells))
        })
        .collect();
    let tables = LifeTables {
        world: None,
        countries: wpp,
    };
    let (none, no_rows) = (
        BTreeMap::new(),
        InfantRows {
            world: None,
            countries: BTreeMap::new(),
        },
    );
    let (held, failures) = criterion(d, &tables, &no_rows, &cdr, &none);
    assert_eq!(held, 2);
    assert!(failures.is_empty(), "{failures:?}");

    let mut spoilt = rows.clone();
    spoilt[1].alpha_edu = spoilt[1].alpha_edu.map(|a| a + 1.0);
    spoilt[1].alpha += 1.0;
    write_pack(&spoilt);
    let (held, failures) = criterion(d, &tables, &no_rows, &cdr, &none);
    assert_eq!(held, 2);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with("BBB: CDR"), "{failures:?}");
}

/// The kernel's year counts the deaths of the year's newborns, which the year of monthly risk on
/// the 1 January stock leaves out: on one synthetic country with a high child mortality, a TFR
/// of 6 adds to the deaths of the same cohorts without births each month's births times what a
/// newborn is expected to lose over the rest of the year, born after the month's deaths, dying
/// at age 0's rate and leaving for ages 1 to 4 (then 5 to 9) at their exit rates, a twelfth a
/// month (RFC 0556).
#[test]
fn the_kernel_year_counts_the_newborns_deaths() {
    let child = |mut t: Table| {
        for l in &mut t.l[1..] {
            *l *= libm::exp(-0.18);
        }
        t.m[0] += 0.18 / 5.0;
        t
    };
    let national = [
        child(gompertz(1.0, 0.0005, 2.0)),
        child(gompertz(0.8, 0.0004, 2.2)),
    ];
    let mut counts = [[[0u64; 4]; BANDS]; 2];
    for (s, sex) in counts.iter_mut().enumerate() {
        for (a, band) in sex.iter_mut().enumerate() {
            let n = 400_000u64.saturating_sub(18_000 * a as u64) + 70 * s as u64;
            *band = if a < mortality::AGE_15 {
                [n, 0, 0, 0]
            } else {
                [n / 2, n / 4, n / 8, n / 8]
            };
        }
    }
    let (row, _) = built(
        &national,
        160_000.0,
        &Country {
            counts,
            donor: None,
        },
    )
    .unwrap();
    let cells: Vec<u64> = (0..PACK_CELLS)
        .map(|k| {
            let (a, rest) = (k / (N_SEX * N_EDU), k % (N_SEX * N_EDU));
            counts[rest / N_EDU][a][rest % N_EDU]
        })
        .collect();
    let start = InfantStart {
        births: row.life.births,
        big_l0: [row.life.infant[0].big_l0, row.life.infant[1].big_l0],
    };
    let tables = |tfr: f64| PackTables {
        cohorts: cells.clone(),
        outside: 0,
        std_l: vec![row.standard],
        mortality: vec![Kernel {
            beta: row.beta,
            national: row.alpha,
            alpha: row.alpha_edu,
            e100: row.e100,
        }],
        life: Some(KernelLife {
            factor: vec![row.life.factor],
            exit: vec![row.life.exit],
            start: vec![start],
        }),
        tfr: vec![[tfr; N_EDU]],
        mu: vec![[28.0; N_EDU]],
        progression: vec![[[[0.0; N_EDU - 1]; PROGRESSION_ROWS]; N_SEX]],
        headship: None,
        fertility_trend: None,
    };
    let (without, _) = year(&tables(0.0), 0, &cells);
    let (with, _) = year(&tables(6.0), 0, &cells);
    let mut born = Cohorts::from_bands(&cells, &[0], &[start]);
    let fertile = Demography {
        fertility: Some(Fertility::uniform(1, 6.0, 28.0)),
        ..Demography::default()
    };
    let births: Vec<u64> = (0..12)
        .map(|m| fertile.step(&mut born, m).total_births())
        .collect();
    // a newborn's deaths over `months` months: groups 0, 1 and 2 at their rates and exits
    let brass = kernel(&row);
    let lost = |months: usize| -> f64 {
        (0..N_SEX)
            .map(|s| {
                let rate: [f64; 3] = std::array::from_fn(|a| brass.annual_rate(0, a, s, 0) / 12.0);
                let exit: [f64; 3] = std::array::from_fn(|a| row.life.exit[s][a] / 12.0);
                let mut n = [1.0, 0.0, 0.0];
                let mut dead = 0.0;
                for _ in 0..months {
                    let start = n;
                    for a in 0..3 {
                        dead += start[a] * rate[a];
                        n[a] -= start[a] * (rate[a] + exit[a]);
                        if a < 2 {
                            n[a + 1] += start[a] * exit[a];
                        }
                    }
                }
                [105.0 / 205.0, 100.0 / 205.0][s] * dead
            })
            .sum()
    };
    let expected: f64 = births
        .iter()
        .enumerate()
        .map(|(m, &b)| b as f64 * lost(11 - m))
        .sum();
    let added = (with - without) as f64;
    let total: u64 = births.iter().sum();
    eprintln!("{total} births, {added} newborn deaths against {expected:.0}");
    assert!(
        (added / expected - 1.0).abs() < 0.05,
        "{added} against {expected}"
    );
}

/// A country of 1 January 2000 that WPP splits is held to its parts combined: the builder's
/// table, the life table of the parts' pooled rates (RFC 0564), whose e0 is the e0 of its own l
/// and m, and the CDR of the parts' deaths over their persons.
#[test]
fn a_split_country_is_held_to_its_parts_combined() {
    let (sdn, ssd) = (
        [gompertz(1.1, 0.002, 1.7), gompertz(0.9, 0.0015, 2.0)],
        [gompertz(2.0, 0.006, 1.5), gompertz(1.7, 0.005, 1.8)],
    );
    let tables = LifeTables {
        world: None,
        countries: [
            ("SDN".to_owned(), sdn.clone()),
            ("SSD".to_owned(), ssd.clone()),
        ]
        .into(),
    };
    let rows = InfantRows {
        world: None,
        countries: [
            ("SDN".to_owned(), infant_of(&sdn)),
            ("SSD".to_owned(), infant_of(&ssd)),
        ]
        .into(),
    };
    let pop = |scale: f64| -> BySexBand { [[scale; BANDS], [scale * 1.02; BANDS]] };
    let population: BTreeMap<String, BySexBand> =
        [("SDN".to_owned(), pop(4.0)), ("SSD".to_owned(), pop(1.0))].into();
    let cdr: BTreeMap<String, f64> = [("SDN".to_owned(), 10.0), ("SSD".to_owned(), 17.0)].into();
    let (table, rate) = wpp_of("SDN", &tables, &rows, &cdr, &population).unwrap();
    assert!((rate - (4.0 * 10.0 + 17.0) / 5.0).abs() < 1e-12, "{rate}");
    let (built, _) = mortality::country_tables(
        &["SDN".to_owned(), "SSD".to_owned()],
        &tables,
        &rows,
        &population,
    )
    .unwrap();
    for s in 0..2 {
        assert_eq!(table[s], built[s]);
        assert!(
            table[s].l[13] < sdn[s].l[13],
            "sex {s}: South Sudan lowers survival to 65"
        );
        let gap = table[s].e[0] - mortality::implied_e0(&table[s]);
        assert!(gap.abs() < 1e-9, "sex {s}: e0 {gap} off its own l and m");
    }
}

/// The population kernel's year in `f64`, nothing rounded: the oracle of
/// [`cdr_integer_against_float`]. Counts are by province in the kernel's cell order.
struct Unrounded<'a> {
    demography: &'a Demography,
    country: usize,
    n: Vec<f64>,
}

impl Unrounded<'_> {
    /// Education progression on the pre-step counts, from the top level down (ADR 0730).
    fn progress(&mut self) {
        let shares = self
            .demography
            .education
            .as_ref()
            .unwrap()
            .shares(self.country);
        for n in self.n.as_chunks_mut::<CELLS>().0 {
            for a in PROGRESS_BANDS {
                for (s, rows) in shares.iter().enumerate() {
                    for k in (1..N_EDU).rev() {
                        let moved = n[cell(a, s, k - 1)] * rows[a - ENTRY_BAND][k - 1];
                        n[cell(a, s, k - 1)] -= moved;
                        n[cell(a, s, k)] += moved;
                    }
                }
            }
        }
    }

    /// A month's deaths and exits on the month-start stock, then births. Returns the deaths.
    fn month(&mut self) -> f64 {
        let (d, c) = (self.demography, self.country);
        let (brass, fert) = (d.mortality.as_ref().unwrap(), d.fertility.as_ref().unwrap());
        let exit = &d.ageing.as_ref().unwrap().exit[c];
        let entry = d.education.as_ref().unwrap().entry(c);
        let mut died = 0.0;
        for (p, n) in self.n.as_chunks_mut::<CELLS>().0.iter_mut().enumerate() {
            let old = *n;
            for a in 0..N_AGE {
                for s in 0..N_SEX {
                    for e in 0..N_EDU {
                        let k = cell(a, s, e);
                        let dead = old[k] * (brass.annual_rate(c, a, s, e) / 12.0).min(1.0);
                        died += dead;
                        n[k] -= dead;
                        if a == OPEN {
                            continue;
                        }
                        let moved = (old[k] * exit[s][a] / 12.0).min(old[k] - dead);
                        n[k] -= moved;
                        if a == ENTRY_BAND && e == 0 {
                            for (to, share) in entry[s].iter().enumerate() {
                                n[cell(a + 1, s, to)] += moved * share;
                            }
                        } else {
                            n[cell(a + 1, s, e)] += moved;
                        }
                    }
                }
            }
            let mut born = 0.0;
            for e in 0..N_EDU {
                let rates = Fertility::asfr(fert.tfr[p][e], fert.mu[p][e], fert.mu_rate[p][e]);
                for (r, a) in rates.iter().zip(FERT_BANDS) {
                    born += r / 12.0 * n[cell(a, 1, e)];
                }
            }
            n[cell(0, 0, 0)] += born * 105.0 / 205.0;
            n[cell(0, 1, 0)] += born * 100.0 / 205.0;
        }
        died
    }

    /// The year's crude death rate per 1000 of its mean persons.
    fn year(&mut self) -> f64 {
        let (mut died, mut years) = (0.0, self.n.iter().sum::<f64>() / 2.0);
        self.progress();
        for month in 0..12 {
            died += self.month();
            years += if month == 11 { 0.5 } else { 1.0 } * self.n.iter().sum::<f64>();
        }
        1000.0 * died / (years / 12.0)
    }
}

/// A float year of one country whose provinces are summed, under one way to age it, for
/// [`cdr_gap_sources`].
struct Variant {
    /// Each boundary's exit rate over the life table's, by sex, from the month-start stock.
    exits: fn(&[f64], &Stationary) -> [[f64; OPEN]; N_SEX],
    /// Net migrants a month per kernel cell, empty for none.
    arrivals: Vec<f64>,
}

/// The stock a closed stationary population would hold in each age group per person in the first
/// one, by sex, at the kernel's death and exit rates.
type Stationary = [[f64; N_AGE]; N_SEX];

/// Every person of (age group, sex) in `n`.
fn of_group(n: &[f64], a: usize, s: usize) -> f64 {
    (0..N_EDU).map(|e| n[cell(a, s, e)]).sum()
}

/// The life table's exits, as the kernel ages.
fn life_table_exits(_: &[f64], _: &Stationary) -> [[f64; OPEN]; N_SEX] {
    [[1.0; OPEN]; N_SEX]
}

fn no_exits(_: &[f64], _: &Stationary) -> [[f64; OPEN]; N_SEX] {
    [[0.0; OPEN]; N_SEX]
}

/// The persons passing each boundary interpolated between the two groups beside it, in proportion to
/// their stationary stocks and geometrically, as variable-r methods do (Preston, Heuveline and Guillot
/// 2001, ch. 8); age 0 leaves at the life table's rate, since births fill it.
fn interpolated_exits(n: &[f64], stationary: &Stationary) -> [[f64; OPEN]; N_SEX] {
    std::array::from_fn(|s| {
        std::array::from_fn(|a| {
            let filled = |a: usize| of_group(n, a, s) / stationary[s][a];
            let (here, next) = (filled(a), filled(a + 1));
            if a > 0 && here > 0.0 {
                (next / here).sqrt()
            } else {
                1.0
            }
        })
    })
}

/// The deaths of a year of `n` under `v`, and its mean persons per cell.
fn variant_year(
    demography: &Demography,
    c: usize,
    n: &[f64],
    stationary: &Stationary,
    v: &Variant,
) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let base = demography.ageing.as_ref().unwrap().exit[c];
    let mut own = Demography {
        ageing: demography.ageing.clone(),
        mortality: demography.mortality.clone(),
        fertility: demography.fertility.clone(),
        education: demography.education.clone(),
        health: None,
        own_falls: None,
        small_falls: None,
    };
    let mut died = vec![0.0; CELLS];
    let mut mean = n.iter().map(|x| x / 24.0).collect::<Vec<_>>();
    let mut stock = n.to_vec();
    for month in 0..12 {
        let factor = (v.exits)(&stock, stationary);
        own.ageing.as_mut().unwrap().exit[c] =
            std::array::from_fn(|s| std::array::from_fn(|a| base[s][a] * factor[s][a]));
        let brass = own.mortality.as_ref().unwrap();
        let mut run = Unrounded {
            demography: &own,
            country: c,
            n: stock,
        };
        if month == 0 {
            run.progress();
        }
        for a in 0..N_AGE {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    let k = cell(a, s, e);
                    died[k] += run.n[k] * (brass.annual_rate(c, a, s, e) / 12.0).min(1.0);
                }
            }
        }
        run.month();
        for (x, m) in run.n.iter_mut().zip(&v.arrivals) {
            *x = (*x + m).max(0.0);
        }
        let weight = if month == 11 { 24.0 } else { 12.0 };
        for (sum, x) in mean.iter_mut().zip(&run.n) {
            *sum += x / weight;
        }
        stock = run.n;
    }
    (died, mean, stock)
}

/// Where a country's gap to WPP's 2000 crude death rate comes from, in `f64` (#1695, #1703). Per country its CDR
/// with the kernel's ageing (`life`), without ageing (`still`), with exits interpolated from the stocks
/// (`interp`), with the kernel's ageing and the net migrants that take each age group from WPP's 1 January 2000 to
/// its 1 January 2001 (`migr`), and at the kernel's rates on WPP's own 1 July stock (`july`). For the countries that
/// `MORTALITY_COUNTRIES` names, the stocks and deaths by age group.
#[test]
#[ignore = "a diagnostic: prints, asserts nothing; owner-side, needs the WPP files"]
fn cdr_gap_sources() {
    let Some((tables, rows, cdr, population)) = wpp_2000() else {
        return;
    };
    let years = ceteris_pack::read::wpp::read_population_years(
        &ceteris_pack::fetch::path_of(POPULATION),
        ORIGIN - 1..=ORIGIN + 1,
    )
    .unwrap()
    .persons;
    let named = only().unwrap_or_default();
    for dir in packs().into_iter().filter(|d| built_per_country(d)) {
        let (t, codes, province_country) = tables_of(&dir);
        println!(
            "{}: code persons wpp | life still interp migr july",
            dir.display()
        );
        let names = ["life", "still", "interp", "migr", "july"];
        let mut outside: Vec<Vec<String>> = vec![Vec::new(); names.len()];
        for (c, code) in codes.iter().enumerate() {
            let Some((_, wpp)) = wpp_of(code, &tables, &rows, &cdr, &population) else {
                continue;
            };
            let (whole, _) = cohorts_of(&t, &province_country, code);
            if whole.iter().sum::<u64>() == 0 {
                continue;
            }
            let (demography, cohorts, _) = start(&t, c, &whole);
            let n: Vec<f64> = cohorts.counts().iter().map(|&x| x as f64).collect();
            let brass = demography.mortality.as_ref().unwrap();
            let exit = &demography.ageing.as_ref().unwrap().exit[c];
            // the country's rate of each group at its cohorts' education mix
            let rate = |a: usize, s: usize| {
                let persons = of_group(&n, a, s);
                (0..N_EDU)
                    .map(|e| {
                        brass.annual_rate(c, a, s, e)
                            * if persons > 0.0 {
                                n[cell(a, s, e)] / persons
                            } else {
                                0.25
                            }
                    })
                    .sum::<f64>()
            };
            let mut stationary = [[1.0; N_AGE]; N_SEX];
            for (s, l) in stationary.iter_mut().enumerate() {
                for a in 1..N_AGE {
                    let leaves = rate(a, s) + if a < OPEN { exit[s][a] } else { 0.0 };
                    l[a] = l[a - 1] * exit[s][a - 1] / leaves;
                }
            }
            // WPP's stock of a year by kernel group, band 0 split as the cohorts split it
            let parts: Vec<&str> = (PARTS.iter().find(|(p, _)| p == code))
                .map_or_else(|| vec![code.as_str()], |(_, parts)| parts.to_vec());
            let wpp_stock = |year: i64| -> Option<Vec<f64>> {
                let mut out = vec![0.0; N_AGE * N_SEX];
                for p in &parts {
                    let bands = years.get(&((*p).to_owned(), year))?;
                    for s in 0..N_SEX {
                        let (zero, rest) = (of_group(&n, 0, s), of_group(&n, 1, s));
                        let share = if zero + rest > 0.0 {
                            zero / (zero + rest)
                        } else {
                            0.2
                        };
                        out[s] += bands[s][0] * share;
                        out[N_SEX + s] += bands[s][0] * (1.0 - share);
                        for b in 1..BANDS {
                            out[(b + 1) * N_SEX + s] += bands[s][b];
                        }
                    }
                }
                Some(out)
            };
            let (Some(before), Some(july), Some(after)) = (
                wpp_stock(ORIGIN - 1),
                wpp_stock(ORIGIN),
                wpp_stock(ORIGIN + 1),
            ) else {
                continue;
            };
            let run = |exits, arrivals| {
                let v = Variant { exits, arrivals };
                variant_year(&demography, c, &n, &stationary, &v)
            };
            let (life, still, interp) = (
                run(life_table_exits, Vec::new()),
                run(no_exits, Vec::new()),
                run(interpolated_exits, Vec::new()),
            );
            let mut arrivals = vec![0.0; CELLS];
            for a in 0..N_AGE {
                for s in 0..N_SEX {
                    let i = a * N_SEX + s;
                    let (jan, next) = ((before[i] + july[i]) / 2.0, (july[i] + after[i]) / 2.0);
                    let had = of_group(&n, a, s);
                    let wanted = if jan > 0.0 { had * next / jan } else { next };
                    let closed = of_group(&life.2, a, s);
                    for e in 0..N_EDU {
                        let k = cell(a, s, e);
                        let mix = if closed > 0.0 {
                            life.2[k] / closed
                        } else {
                            0.25
                        };
                        arrivals[k] = (wanted - closed) * mix / 12.0;
                    }
                }
            }
            let migrants = 12.0 * arrivals.iter().sum::<f64>();
            let migr = run(life_table_exits, arrivals);
            let of = |r: &(Vec<f64>, Vec<f64>, Vec<f64>)| {
                1000.0 * r.0.iter().sum::<f64>() / r.1.iter().sum::<f64>()
            };
            let july_deaths: f64 = (0..N_AGE * N_SEX)
                .map(|i| july[i] * rate(i / N_SEX, i % N_SEX))
                .sum();
            let on_july = 1000.0 * july_deaths / july.iter().sum::<f64>();
            let all = [of(&life), of(&still), of(&interp), of(&migr), on_july];
            for (list, x) in outside.iter_mut().zip(all) {
                if (x - wpp).abs() > CDR_TOLERANCE {
                    list.push(format!("{code} {:+.2}", x - wpp));
                }
            }
            let line: Vec<String> = all.iter().map(|x| format!("{x:.3}")).collect();
            println!(
                "{code} {:.0} {wpp:.3} | {}",
                n.iter().sum::<f64>(),
                line.join(" ")
            );
            if !named.contains(code) {
                continue;
            }
            println!("  net migrants of the year {migrants:.1}");
            println!("  group rate start wpp_jan wpp_july wpp_next | deaths life interp migr july");
            for a in 0..N_AGE {
                let both = |v: &[f64]| (0..N_SEX).map(|s| of_group(v, a, s)).sum::<f64>();
                let wpp = |v: &[f64]| v[a * N_SEX] + v[a * N_SEX + 1];
                let own: f64 = (0..N_SEX).map(|s| of_group(&n, a, s) * rate(a, s)).sum();
                println!(
                    "  {a} {:.5} {:.0} {:.0} {:.0} {:.0} | {:.2} {:.2} {:.2} {:.2}",
                    if both(&n) > 0.0 { own / both(&n) } else { 0.0 },
                    both(&n),
                    (wpp(&before) + wpp(&july)) / 2.0,
                    wpp(&july),
                    (wpp(&july) + wpp(&after)) / 2.0,
                    both(&life.0),
                    both(&interp.0),
                    both(&migr.0),
                    (0..N_SEX)
                        .map(|s| july[a * N_SEX + s] * rate(a, s))
                        .sum::<f64>(),
                );
            }
        }
        for (name, list) in names.iter().zip(&outside) {
            println!(
                "outside by more than {CDR_TOLERANCE}, {name}: {} {}",
                list.len(),
                list.join(", ")
            );
        }
    }
}

/// The countries `MORTALITY_COUNTRIES` keeps, codes separated by commas; `None` where it is not
/// set, every country.
fn only() -> Option<Vec<String>> {
    let list = std::env::var("MORTALITY_COUNTRIES").ok()?;
    Some(list.split(',').map(str::to_owned).collect())
}

/// What a run that measured nobody fails with.
const NO_COUNTRY: &str = "MORTALITY_COUNTRIES names no country with persons in the packs";

/// The population tables of the pack at `dir`, its countries' codes and each province's country.
fn tables_of(dir: &Path) -> (PackTables, Vec<String>, Vec<String>) {
    let column =
        |file: &str, name: &str| strings(&read_table(&dir.join(file)).unwrap(), name).unwrap();
    let codes = column("econ_countries.arrow", "code");
    let province_country = column("provinces.arrow", "country");
    let economy: Vec<u32> = (0..province_country.len() as u32).collect();
    let t = population::read(dir, economy.len(), &economy, codes.len())
        .unwrap()
        .expect("a pack with econ_cohorts");
    (t, codes, province_country)
}

/// RFC 0563 D6 criteria 2 and 3 (ADR 0939), fixed before the code: each country's crude death
/// rate of 2000, the integer kernel's against the same year in `f64`, within 0.05 per 1000 on
/// the CI pack; and copies of Malta, Slovenia, Latvia, Cyprus and Luxembourg with every cell
/// divided by 36 and by 100 within 0.5. Years 2 and 3 and the copies by 300 are printed, not
/// held. On the pack at `CETERIS_PACK` every country is printed and none held (criterion 8 holds
/// that pack to WPP); `MORTALITY_COUNTRIES`, codes separated by commas, keeps only those.
#[test]
#[ignore = "minutes in a debug build; run with --release"]
fn cdr_integer_against_float() {
    let only = only();
    let mut failures = Vec::new();
    let mut run = 0;
    for (k, dir) in packs().into_iter().enumerate() {
        let ci = k == 0;
        let (t, codes, province_country) = tables_of(&dir);
        println!(
            "{}: place provinces persons | integer, f64 and gap per 1000 for years 1, 2, 3",
            dir.display()
        );
        for (c, code) in codes.iter().enumerate() {
            if only.as_ref().is_some_and(|o| !o.contains(code)) {
                continue;
            }
            let (_, whole) = cohorts_of(&t, &province_country, code);
            let copied = ["MLT", "SVN", "LVA", "CYP", "LUX"].contains(&code.as_str());
            let scales: &[u64] = if ci && copied {
                &[1, 36, 100, 300]
            } else {
                &[1]
            };
            for &by in scales {
                let cells: Vec<u64> = whole.iter().map(|n| (n + by / 2) / by).collect();
                let persons: u64 = cells.iter().sum();
                if persons == 0 {
                    continue;
                }
                run += 1;
                let (demography, mut cohorts, country) = start(&t, c, &cells);
                let mut exact = Unrounded {
                    demography: &demography,
                    country: c,
                    n: cohorts.counts().iter().map(|&n| n as f64).collect(),
                };
                let mut line = format!("{code}/{by} {} {persons} |", country.len());
                for y in 0..3 {
                    let (died, mean) = kernel_year(&demography, &mut cohorts, &country, y);
                    let (got, want) = (1000.0 * died as f64 / mean, exact.year());
                    line += &format!(" {got:.3} {want:.3} {:+.3}", got - want);
                    let limit = match by {
                        1 => 0.05,
                        36 | 100 => 0.5,
                        _ => f64::INFINITY,
                    };
                    if ci && y == 0 && (got - want).abs() > limit {
                        failures.push(format!("{code}/{by}: {got:.3} against {want:.3}"));
                    }
                }
                println!("{line}");
            }
        }
    }
    assert!(run > 0, "{NO_COUNTRY}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The age ranges RFC 0566 D3 holds, by the first kernel group of each.
const RANGES: [(&str, usize); 5] = [
    ("0-14", 0),
    ("15-49", 4),
    ("50-69", 11),
    ("70-89", 15),
    ("90+", 19),
];

/// The range of [`RANGES`] cell `k` of a province is in.
fn range_of(k: usize) -> usize {
    RANGES.partition_point(|&(_, first)| first <= k / (N_SEX * N_EDU)) - 1
}

/// Whether each province is in the smaller half of them, by persons, ties to the lower index.
fn smaller_half(cohorts: &Cohorts) -> Vec<bool> {
    let persons = cohorts.province_totals();
    let mut order: Vec<usize> = (0..persons.len()).collect();
    order.sort_by_key(|&p| persons[p]);
    let mut small = vec![false; persons.len()];
    for &p in &order[..persons.len() / 2] {
        small[p] = true;
    }
    small
}

/// A flow's recorded less expected persons and its expected persons, summed over the run: by age
/// range and over the smaller half of the provinces.
#[derive(Default)]
struct Gaps {
    range: [f64; 5],
    small: f64,
    small_expected: f64,
}

impl Gaps {
    fn add(&mut self, k: usize, small: bool, taken: u64, expected: f64) {
        let gap = taken as f64 - expected;
        self.range[range_of(k)] += gap;
        if small {
            self.small += gap;
            self.small_expected += expected;
        }
    }
}

/// Steps country `c`'s `cohorts` a year as [`kernel_year`] does, adding each month's deaths to
/// `deaths` against their expectation on the month-start stock. Returns the year's deaths and
/// mean persons.
fn measured_year(
    demography: &Demography,
    cohorts: &mut Cohorts,
    country: &[usize],
    small: &[bool],
    deaths: &mut Gaps,
) -> (u64, f64) {
    let brass = demography.mortality.as_ref().unwrap();
    let rate: Vec<f64> = (0..CELLS)
        .map(|k| {
            let (a, s, e) = (k / (N_SEX * N_EDU), k / N_EDU % N_SEX, k % N_EDU);
            brass.annual_rate(country[0], a, s, e) / 12.0
        })
        .collect();
    let (mut died, mut years) = (0, cohorts.total() as f64 / 2.0);
    demography.year_in(cohorts, country);
    for month in 0..12 {
        // the month's deaths by cell, from the same carries
        let mut dead = cohorts.clone();
        dead.die_with(brass, country, None);
        for (i, (&n, &left)) in cohorts.counts().iter().zip(dead.counts()).enumerate() {
            let (p, k) = (i / CELLS, i % CELLS);
            deaths.add(k, small[p], n - left, n as f64 * rate[k].min(1.0));
        }
        died += demography.month_with(cohorts, country, None).total_deaths();
        years += if month == 11 { 0.5 } else { 1.0 } * cohorts.total() as f64;
    }
    (died, years / 12.0)
}

/// RFC 0566 D3 criteria 1 to 3 (ADR 0957), fixed before the code, on the CI pack: in six
/// countries, and in five of them with every cell divided by 36 and by 100, the deaths of each
/// age range within 5 persons of expected after each of years 1 to 5, and the crude death rate of
/// each year within 0.02 per 1000 or two deaths of the same run in `f64`; unscaled, the deaths of
/// the smaller half of the provinces within the square root of their expected number after five
/// years. The same half from carries at zero is printed beside it. On the pack at `CETERIS_PACK`
/// every country is printed and none held (criterion 7); `MORTALITY_COUNTRIES`, codes separated by
/// commas, keeps only those.
#[test]
#[ignore = "minutes in a debug build; run with --release"]
fn deaths_fall_on_the_right_ages_and_provinces() {
    let only = only();
    let held = ["MLT", "SVN", "LVA", "CYP", "LUX", "IRL"];
    let mut failures = Vec::new();
    let mut run = 0;
    println!("place | gap by age range | small provinces | CDR less f64, after five years");
    for (k, dir) in packs().into_iter().enumerate() {
        let ci = k == 0;
        println!("{}", dir.display());
        let (t, codes, province_country) = tables_of(&dir);
        for (c, code) in codes.iter().enumerate() {
            let code = code.as_str();
            if only.as_ref().is_some_and(|o| !o.contains(&codes[c])) || ci && !held.contains(&code)
            {
                continue;
            }
            let (_, whole) = cohorts_of(&t, &province_country, code);
            let copied = ci && code != "IRL";
            for by in if copied { vec![1, 36, 100] } else { vec![1] } {
                let cells: Vec<u64> = whole.iter().map(|n| (n + by / 2) / by).collect();
                if cells.iter().sum::<u64>() == 0 {
                    continue;
                }
                run += 1;
                let (demography, mut cohorts, country) = start(&t, c, &cells);
                let small = smaller_half(&cohorts);
                let mut exact = Unrounded {
                    demography: &demography,
                    country: c,
                    n: cohorts.counts().iter().map(|&n| n as f64).collect(),
                };
                let mut unspread = Cohorts::from_counts(cohorts.counts().to_vec());
                let (mut gaps, mut from_zero) = (Gaps::default(), Gaps::default());
                let mut rates = String::new();
                for y in 1..=5 {
                    let (died, mean) =
                        measured_year(&demography, &mut cohorts, &country, &small, &mut gaps);
                    measured_year(&demography, &mut unspread, &country, &small, &mut from_zero);
                    for ((range, _), gap) in RANGES.iter().zip(gaps.range) {
                        if ci && gap.abs() > 5.0 {
                            failures
                                .push(format!("{code}/{by} year {y}: {gap:+.1} deaths at {range}"));
                        }
                    }
                    let gap = 1000.0 * died as f64 / mean - exact.year();
                    rates += &format!(" {gap:+.3}");
                    if ci && gap.abs() > f64::max(0.02, 2000.0 / mean) {
                        failures.push(format!("{code}/{by} year {y}: CDR {gap:+.3} from f64"));
                    }
                }
                println!(
                    "{code}/{by} | {:+.1?} | {:+.1} of {:.0} (from zero {:+.1}) |{rates}",
                    gaps.range, gaps.small, gaps.small_expected, from_zero.small
                );
                if ci && by == 1 && gaps.small.abs() > gaps.small_expected.sqrt() {
                    failures.push(format!("{code}: small provinces {:+.1} deaths", gaps.small));
                }
            }
        }
    }
    assert!(run > 0, "{NO_COUNTRY}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// RFC 0566 D3 criterion 4 (ADR 0957), fixed before the code: every cell of Slovenia's and of
/// Malta's provinces leaving at a constant share a month from a stock refilled monthly, each
/// origin one carried total over its cells, the age ranges' absolute gaps over the first year
/// sum to at most half of those from carries at zero, and every origin stays within one half
/// person of its exact departures.
#[test]
#[ignore = "seconds in release; run with the other CI-pack criteria"]
fn departures_leave_from_the_right_ages() {
    let (t, codes, province_country) = tables_of(&packs()[0]);
    let mut failures = Vec::new();
    for code in ["MLT", "SVN"] {
        let c = codes.iter().position(|x| x == code).unwrap();
        let (_, cells) = cohorts_of(&t, &province_country, code);
        let (_, cohorts, country) = start(&t, c, &cells);
        let np = country.len();
        for share in [0.002, 0.0002] {
            let sums = [false, true].map(|spread| {
                let mut migration = Migration::new(
                    ChoiceSet::dense(&vec![0.0; np * np], np),
                    codes.len(),
                    0.0,
                    1.0,
                    share,
                );
                if spread {
                    migration.spread_carries(&cohorts);
                }
                let mut gaps = Gaps::default();
                let blocks = cohorts.counts().as_chunks::<CELLS>().0.iter();
                for (n, carry) in blocks.zip(migration.departure.as_chunks_mut::<CELLS>().0) {
                    let expected = n.map(|n| n as f64 * share);
                    let mut out = [0; CELLS];
                    let mut origin = 0.0;
                    for _ in 0..12 {
                        carried_total(&expected, Some(n), carry, &mut Split::default(), &mut out);
                        for (k, (&taken, &e)) in out.iter().zip(&expected).enumerate() {
                            gaps.add(k, false, taken, e);
                            origin += taken as f64 - e;
                        }
                        if origin.abs() > 0.5 + 1e-9 {
                            failures.push(format!("{code} at {share}: an origin {origin:+.3}"));
                        }
                    }
                }
                println!("{code} at {share}, spread {spread}: {:+.1?}", gaps.range);
                gaps.range.iter().map(|x| x.abs()).sum::<f64>()
            });
            if sums[1] > sums[0] / 2.0 {
                failures.push(format!(
                    "{code} at {share}: {:.1} against {:.1}",
                    sums[1], sums[0]
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
