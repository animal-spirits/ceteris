//! The 2000 mortality tables against WPP 2024 (RFC 0547, ADR 0898), with the kernel as it runs.
//!
//! Criterion, fixed before the comparison (study 2026-12-22): for every country with its own
//! WPP rows, on the 2000 cohorts of the pack, the crude death rate within 0.5 per 1000 of WPP's
//! 2000 CDR, e0 by sex within 0.5 years of WPP's, and the band rates of 45-49 and 85-89 by sex
//! within 15 percent of WPP's mx. The CDR is the population kernel's over 2000 as a run steps
//! it, births included, over the year's mean persons; a country of 1 January 2000 that WPP
//! splits (`PARTS`) is held to its parts combined as the builder combines them (ADRs 0912, 0913). It
//! runs on the committed CI pack and on the pack at
//! `CETERIS_PACK` (else `data/packs/2000`), each once it is built with RFC 0547's builder (its
//! standard keyed by country), and needs the pinned WPP files in the fetch cache; it skips
//! otherwise, as the other pack tests do. The committed CI pack predates the builder until the
//! owner-side build cuts it again (#1673).
//!
//! The first test needs neither: it holds the builder's arithmetic to the kernel's on a
//! synthetic country.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, StringArray, UInt8Array, UInt32Array};

use ceteris_econ::pop::{
    Brass, CELLS, Cohorts, CountryMortality as Kernel, Demography, Drivers, ENTRY_BAND, FERT_BANDS,
    Fertility, N_AGE, N_EDU, N_SEX, PROGRESSION_ROWS, PackTables, Progression, cell,
};
use ceteris_econ_io::population::{self, MORTALITY_STANDARD};
use ceteris_geo::pack::{read_table, strings};
use ceteris_pack::econ::cohorts::Country;
use ceteris_pack::econ::mortality::{self, CountryMortality};
use ceteris_pack::read::people::PARTS;
use ceteris_pack::read::wpp::{
    BANDS, BySexBand, EDGES, INDICATORS, Infant, LIFE_TABLE, LifeTables, POPULATION, Table,
    read_crude_death_rates, read_infant_rows, read_life_tables, read_population, read_rates,
};

/// The origin year of the packs.
const ORIGIN: i64 = 2000;
/// ADR 0898's criterion.
const CDR_TOLERANCE: f64 = 0.5;
const E0_TOLERANCE: f64 = 0.5;
const RATE_TOLERANCE: f64 = 0.15;
/// Bands 45-49 and 85-89.
const CHECKED_BANDS: [usize; 2] = [9, 17];

/// `row` as the kernel's one-country Brass table.
fn kernel(row: &CountryMortality) -> Brass {
    Brass::one(
        row.standard,
        Kernel {
            beta: row.beta,
            national: row.alpha,
            alpha: row.alpha_edu,
            e100: row.e100,
        },
    )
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
/// every band and sex within 1e-9 (ADR 0898's identity, checked with the kernel itself).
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
    let (row, checked) = mortality::country(&national, &cohorts).unwrap();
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
                let q = brass.monthly_q(0, a, s, e);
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
}

/// One country's 2000 life-table figures under the kernel on its cohorts.
struct Figures {
    e0: [f64; 2],
    /// Twelve times the monthly risk, bands 45-49 and 85-89, by sex.
    rates: [[f64; 2]; 2],
}

/// The kernel's 2000 life-table figures of country `c` of `brass` on `counts` (persons by band,
/// sex and education, the kernel's cell order): e0 by sex of the life table whose band survival is the education mix's monthly risk
/// compounded over 60 months (constant hazard within a band, the open band at its rate). A band
/// without persons takes the builder's education shares for it ([`mortality::shares`]: the
/// nearest lower band's with persons, else education 0), so e0 is the builder's table's.
fn figures(brass: &Brass, c: usize, counts: &[u64]) -> Figures {
    let mut q_mix = [[0.0; N_AGE]; N_SEX];
    let shares = mortality::shares(&Country {
        counts: std::array::from_fn(|s| {
            std::array::from_fn(|a| std::array::from_fn(|e| counts[cell(a, s, e)]))
        }),
        donor: None,
    });
    for s in 0..N_SEX {
        for a in 0..N_AGE {
            let (mut n_band, mut d_band) = (0.0, 0.0);
            for e in 0..N_EDU {
                let n = counts[cell(a, s, e)] as f64;
                let q = brass.monthly_q(c, a, s, e);
                n_band += n;
                d_band += n * q;
            }
            q_mix[s][a] = if n_band > 0.0 {
                d_band / n_band
            } else {
                (0..N_EDU)
                    .map(|e| shares[s][a][e] * brass.monthly_q(c, a, s, e))
                    .sum()
            };
        }
    }
    let e0 = q_mix.map(|q| {
        let (mut l, mut years) = (1.0, 0.0);
        for (a, &qa) in q.iter().enumerate() {
            let hazard = -12.0 * libm::log1p(-qa);
            if a == N_AGE - 1 {
                years += l / hazard;
            } else {
                let p = libm::exp(-5.0 * hazard);
                years += if hazard > 0.0 {
                    l * (1.0 - p) / hazard
                } else {
                    5.0 * l
                };
                l *= p;
            }
        }
        years
    });
    Figures {
        e0,
        rates: CHECKED_BANDS.map(|a| [0, 1].map(|s| mortality::band_rate(q_mix[s][a]))),
    }
}

/// The kernel's 2000 crude death rate of country `c` of `t` on `cells`, the country's provinces'
/// cohort blocks in province order: the population kernel stepped through ticks 0 to 11 as a
/// run's sections step it (education and ageing on the ageing tick, then mortality and fertility
/// each month, province by province at the country's tables, tempo drift and the progression
/// elasticities zero), the year's deaths per 1000 of the year's mean persons (the trapezoid of
/// the thirteen month-boundary stocks), as WPP's CDR is the year's deaths over the 1 July
/// population. The newborns' deaths are in it, as in a run and in WPP's.
fn year_cdr(t: &PackTables, c: usize, cells: &[u64]) -> f64 {
    let (died, persons) = year(t, c, cells);
    1000.0 * died as f64 / persons
}

/// [`year_cdr`]'s deaths and mean persons.
fn year(t: &PackTables, c: usize, cells: &[u64]) -> (u64, f64) {
    let np = cells.len() / CELLS;
    let demography = Demography {
        mortality: Some(Brass {
            std_l: t.std_l.clone(),
            country: t.mortality.clone(),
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
        }),
    };
    let country = vec![c; np];
    let mut cohorts = Cohorts::from_counts(cells.to_vec());
    let (mut died, mut years) = (0, cohorts.total() as f64 / 2.0);
    for tick in 0..12 {
        died += demography
            .step_in(&mut cohorts, tick, &country, None)
            .total_deaths();
        let weight = if tick == 11 { 0.5 } else { 1.0 };
        years += weight * cohorts.total() as f64;
    }
    (died, years / 12.0)
}

/// WPP's 2000 tables and CDR for pack country `code`: its own rows, or for a country of
/// `PARTS` its parts' tables combined as the builder combines them
/// ([`mortality::country_tables`]) and their CDRs weighted by each part's 1 July persons; `None`
/// where WPP has neither.
fn wpp_of(
    code: &str,
    tables: &LifeTables,
    cdr: &BTreeMap<String, f64>,
    population: &BTreeMap<String, BySexBand>,
) -> Option<([Table; 2], f64)> {
    let Some((_, parts)) = PARTS.iter().find(|(c, _)| *c == code) else {
        return Some((tables.countries.get(code)?.clone(), *cdr.get(code)?));
    };
    let parts: Vec<String> = parts.iter().map(|p| (*p).to_owned()).collect();
    let table = mortality::country_tables(&parts, tables, population).ok()?;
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
    let mut counts = vec![0u64; CELLS];
    let mut cells = Vec::new();
    for (p, country) in province_country.iter().enumerate() {
        if country == code {
            let block = &t.cohorts[p * CELLS..(p + 1) * CELLS];
            for (k, n) in block.iter().enumerate() {
                counts[k] += n;
            }
            cells.extend_from_slice(block);
        }
    }
    (counts, cells)
}

/// ADR 0898's criterion on the pack at `dir` against WPP's tables by ISO code (`tables`), crude
/// death rates (`cdr`) and 1 July persons (`population`, for the parts of a `PARTS` country):
/// the countries held (those with their own WPP rows and persons) and one line per country
/// outside it.
fn criterion(
    dir: &Path,
    tables: &LifeTables,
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
    let brass = Brass {
        std_l: t.std_l.clone(),
        country: t.mortality.clone(),
    };
    let mut failures = Vec::new();
    let mut held = 0;
    for (c, code) in codes.iter().enumerate() {
        let Some((table, wpp_cdr)) = wpp_of(code, tables, cdr, population) else {
            continue;
        };
        let (counts, cells) = cohorts_of(&t, &province_country, code);
        if counts.iter().sum::<u64>() == 0 {
            continue;
        }
        held += 1;
        let f = figures(&brass, c, &counts);
        let rate = year_cdr(&t, c, &cells);
        let mut fail = Vec::new();
        if (rate - wpp_cdr).abs() > CDR_TOLERANCE {
            fail.push(format!("CDR {rate:.2} against {wpp_cdr:.2}"));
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

/// WPP's 2000 life tables, crude death rates and 1 July persons.
type Wpp2000 = (
    LifeTables,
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
    let Some((tables, cdr, population)) = wpp_2000() else {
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
        };
        println!("{}: code stock_jan stock_mean run wpp", dir.display());
        for (c, code) in codes.iter().enumerate() {
            let Some((_, wpp_cdr)) = wpp_of(code, &tables, &cdr, &population) else {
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
                let q = brass.monthly_q(c, a, rest / N_EDU, rest % N_EDU);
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

/// When the float kernel of [`kernel_effects`] ages its cohorts.
#[derive(Clone, Copy)]
enum Ageing {
    /// A fifth of each band at month 0, as the kernel does (system 223).
    January,
    /// A sixtieth of each band every month.
    Monthly,
    /// Not at all.
    Never,
    /// Every month, each cell at the rate a band's stationary population leaves it under the
    /// cell's constant hazard h: `h / (e^(5h) - 1)` a year (a fifth as h goes to 0).
    Hazard,
    /// Every month, each band at the density of persons at its upper edge, the geometric mean
    /// of its and the next band's persons per year of age (by sex), over its persons.
    Boundary,
}

/// The 2000 CDR of country `c` of `brass` on `counts` (persons by cell, summed over provinces)
/// under a float copy of the kernel's monthly step, so no cell is rounded (#1696): ageing as
/// `ageing` says (no education entry split), then each cell's monthly risk, then births at the
/// country's TFR and mean age by education (tempo drift zero) split 105 to 100 as the kernel
/// splits them. With `infant` (WPP's IMR, deaths per 1000 births) band 0 is split into age 0
/// and ages 1 to 4 with its five-year survival kept: age 0 dies at the hazard
/// `h_i = -ln(1 - IMR / 1000)`, ages 1 to 4 at `(5 h_0 - h_i) / 4` (h_0 band 0's hazard), the
/// January infants are the year's births at the first month's rate less half the IMR, newborns
/// join age 0, age 0 moves to ages 1 to 4 at a twelfth a month, and ages 1 to 4 leave as
/// `ageing` says for a four-year band. Deaths per 1000 of the year's mean persons, as
/// [`year_cdr`].
fn float_cdr(
    brass: &Brass,
    c: usize,
    counts: &[u64],
    fertility: ([f64; N_EDU], [f64; N_EDU]),
    ageing: Ageing,
    infant: Option<f64>,
) -> f64 {
    const STRIDE: usize = N_SEX * N_EDU;
    let mut n: Vec<f64> = counts.iter().map(|&x| x as f64).collect();
    let mut q: Vec<f64> = (0..CELLS)
        .map(|k| brass.monthly_q(c, k / STRIDE, k % STRIDE / N_EDU, k % N_EDU))
        .collect();
    let births_of = |n: &[f64]| -> f64 {
        let mut births = 0.0;
        for e in 0..N_EDU {
            let rates = Fertility::asfr(fertility.0[e], fertility.1[e], 0.0);
            for (i, a) in FERT_BANDS.enumerate() {
                births += rates[i] / 12.0 * n[cell(a, 1, e)];
            }
        }
        births
    };
    let ratio = [105.0 / 205.0, 100.0 / 205.0];
    let hazard = |q: f64| -12.0 * libm::log1p(-q);
    let mut babies = [0.0; N_SEX];
    let mut q_baby = 0.0;
    if let Some(imr) = infant {
        let q0 = imr / 1000.0;
        let h_i = -libm::log1p(-q0);
        q_baby = -libm::expm1(-h_i / 12.0);
        let year = 12.0 * births_of(&n);
        for s in 0..N_SEX {
            let h_0 = hazard(q[cell(0, s, 0)]);
            let h_14 = ((5.0 * h_0 - h_i) / 4.0).max(0.0);
            for e in 0..N_EDU {
                q[cell(0, s, e)] = -libm::expm1(-h_14 / 12.0);
            }
            let k = cell(0, s, 0);
            babies[s] = (year * ratio[s] * (1.0 - q0 / 2.0)).min(n[k]);
            n[k] -= babies[s];
        }
    }
    let width = |a: usize| if a == 0 && infant.is_some() { 4.0 } else { 5.0 };
    let total = |n: &[f64], b: &[f64; N_SEX]| n.iter().sum::<f64>() + b.iter().sum::<f64>();
    let (mut died, mut years) = (0.0, total(&n, &babies) / 2.0);
    for month in 0..12 {
        let band =
            |n: &[f64], a: usize, s: usize| -> f64 { (0..N_EDU).map(|e| n[cell(a, s, e)]).sum() };
        let shares: Vec<f64> = (0..CELLS - STRIDE)
            .map(|k| {
                let w = width(k / STRIDE);
                match ageing {
                    Ageing::January if month == 0 => 1.0 / w,
                    Ageing::Monthly => 1.0 / (12.0 * w),
                    Ageing::Hazard => {
                        let h = hazard(q[k]);
                        if h > 1e-12 {
                            h / libm::expm1(w * h) / 12.0
                        } else {
                            1.0 / (12.0 * w)
                        }
                    }
                    Ageing::Boundary => {
                        let (a, s) = (k / STRIDE, k % STRIDE / N_EDU);
                        let (here, next) = (band(&n, a, s), band(&n, a + 1, s));
                        if here > 0.0 && next > 0.0 {
                            libm::sqrt(here / w * next / 5.0) / here / 12.0
                        } else {
                            1.0 / (12.0 * w)
                        }
                    }
                    _ => 0.0,
                }
            })
            .collect();
        for k in (0..CELLS - STRIDE).rev() {
            let out = n[k] * shares[k];
            n[k] -= out;
            n[k + STRIDE] += out;
        }
        if infant.is_some() && !matches!(ageing, Ageing::Never) {
            for (s, b) in babies.iter_mut().enumerate() {
                let out = *b / 12.0;
                *b -= out;
                n[cell(0, s, 0)] += out;
            }
        }
        for (x, qk) in n.iter_mut().zip(&q) {
            died += *x * qk;
            *x -= *x * qk;
        }
        for b in &mut babies {
            died += *b * q_baby;
            *b -= *b * q_baby;
        }
        let births = births_of(&n);
        for (s, r) in ratio.into_iter().enumerate() {
            if infant.is_some() {
                babies[s] += births * r;
            } else {
                n[cell(0, s, 0)] += births * r;
            }
        }
        let weight = if month == 11 { 0.5 } else { 1.0 };
        years += weight * total(&n, &babies);
    }
    1000.0 * died / (years / 12.0)
}

/// Cells of one band: its sexes and educations, in [`cell`] order.
const BAND_CELLS: usize = N_SEX * N_EDU;
/// The sex shares of births, 105 boys to 100 girls, as the kernel splits them.
const SEX_RATIO: [f64; N_SEX] = [105.0 / 205.0, 100.0 / 205.0];

/// How [`lt_year`] turns an annual rate into a month's share of the month-start stock.
#[derive(Clone, Copy)]
enum Monthly {
    /// A twelfth of the rate, as for the exits: deaths are the rate times the month's
    /// person-years at the start stock, WPP's `m = d / L`, and a stationary population stays one.
    Rate,
    /// `1 - exp(-rate / 12)`, the kernel's conversion of a hazard.
    Exp,
}

/// The births of [`lt_year`].
enum Born {
    /// The kernel's: TFR and mean age by education (tempo drift zero) on the month's women.
    Kernel([f64; N_EDU], [f64; N_EDU]),
    /// This many a year, a twelfth a month.
    Fixed(f64),
}

/// The month's births on `n` at TFR `tfr` and mean age `mu` by education, as the kernel bears
/// them (the float copy of [`float_cdr`]'s).
fn kernel_births(n: &[f64], tfr: &[f64; N_EDU], mu: &[f64; N_EDU]) -> f64 {
    let mut births = 0.0;
    for e in 0..N_EDU {
        let rates = Fertility::asfr(tfr[e], mu[e], 0.0);
        for (i, a) in FERT_BANDS.enumerate() {
            births += rates[i] / 12.0 * n[cell(a, 1, e)];
        }
    }
    births
}

/// Age 0 as its own group of [`LtInputs`], by band-0 cell (sex and education).
struct InfantGroup {
    /// Persons of age 0 on 1 January.
    n: [f64; BAND_CELLS],
    /// Annual death rate.
    rate: [f64; BAND_CELLS],
    /// Annual exit rate to ages 1 to 4 by sex, `l_1 / L_0`.
    exit: [f64; N_SEX],
}

/// The life-table year's inputs (#1695): stocks, death rates and exit rates.
struct LtInputs {
    /// Persons by cell on 1 January; band 0 holds ages 1 to 4 where `infant` is set.
    n: Vec<f64>,
    /// Each cell's annual death rate.
    rate: Vec<f64>,
    /// Each sex's annual exit rate from bands 0 to 19, `l_{x+5} / L_x` (band 0's from ages 1
    /// to 4, `l_5 / L_{1-4}`, where `infant` is set).
    exit: [[f64; N_AGE - 1]; N_SEX],
    infant: Option<InfantGroup>,
}

/// How [`lt_inputs`] starts age 0 on 1 January.
#[derive(Clone, Copy)]
enum InfantStart {
    /// Each band-0 cell split between age 0 and ages 1 to 4 as `L_0 : L_{1-4}`.
    Stationary,
    /// Age 0 the year's births of each sex times `L_0`, capped at the sex's band-0 persons and
    /// taken from each band-0 cell in proportion.
    Births([f64; N_SEX]),
}

/// [`lt_year`]'s inputs on `counts` (persons by cell) from WPP's tables `national` by sex and,
/// with `infant`, its rows of ages 0 and 1 and the start of age 0. `cell_rate(a, s, e)` is the
/// kernel's annual hazard of a cell; bands 0 to 19 die at it times `m / h` of the band and sex,
/// m WPP's band death rate and h the hazard of the table's l as the kernel's national level
/// takes it ([`mortality::national_risk`]), so the education gaps are kept; the open band at
/// the cell's own rate (the kernel's `1 / e100`). Band x ages out at `l_{x+5} / L_x` a year,
/// `L_x = (l_x - l_{x+5}) / m_x`. With `infant`, age 0 dies at `m_0` and ages 1 to 4 at
/// `m_{1-4}` (each times band 0's `m / h` factor's cell part, `rate / h`), and they age out at
/// `l_1 / L_0` and `l_5 / L_{1-4}`.
fn lt_inputs(
    cell_rate: &dyn Fn(usize, usize, usize) -> f64,
    national: &[Table; 2],
    counts: &[f64],
    infant: Option<(&[Infant; 2], InfantStart)>,
) -> LtInputs {
    let mut rate = vec![0.0; CELLS];
    let mut exit = [[0.0; N_AGE - 1]; N_SEX];
    // each band-0 cell's hazard over the national hazard of band 0
    let mut relative0 = [0.0; BAND_CELLS];
    for (s, t) in national.iter().enumerate() {
        for a in 0..N_AGE {
            let h = -12.0 * libm::log1p(-mortality::national_risk(&t.l, t.e[EDGES - 1], a));
            for e in 0..N_EDU {
                let k = cell(a, s, e);
                rate[k] = if a == N_AGE - 1 {
                    cell_rate(a, s, e)
                } else {
                    assert!(h > 0.0, "sex {s} band {a}: no hazard in the table");
                    cell_rate(a, s, e) * t.m[a] / h
                };
                if a == 0 {
                    relative0[k] = cell_rate(a, s, e) / h;
                }
            }
        }
        for (a, x) in exit[s].iter_mut().enumerate() {
            let big_l = (t.l[a] - t.l[a + 1]) / t.m[a];
            *x = t.l[a + 1] / big_l;
        }
    }
    let mut n = counts.to_vec();
    let infant = infant.map(|(rows, start)| {
        let mut group = InfantGroup {
            n: [0.0; BAND_CELLS],
            rate: [0.0; BAND_CELLS],
            exit: [0.0; N_SEX],
        };
        for (s, r) in rows.iter().enumerate() {
            group.exit[s] = r.l1 / r.big_l0;
            exit[s][0] = national[s].l[1] / r.big_l1;
            let band: f64 = (0..N_EDU).map(|e| counts[cell(0, s, e)]).sum();
            let share = match start {
                InfantStart::Stationary => r.big_l0 / (r.big_l0 + r.big_l1),
                InfantStart::Births(b) if band > 0.0 => (b[s] * r.big_l0).min(band) / band,
                InfantStart::Births(_) => 0.0,
            };
            for e in 0..N_EDU {
                let k = cell(0, s, e);
                group.rate[k] = relative0[k] * r.m0;
                rate[k] = relative0[k] * r.m1;
                group.n[k] = counts[k] * share;
                n[k] = counts[k] - group.n[k];
            }
        }
        group
    });
    LtInputs {
        n,
        rate,
        exit,
        infant,
    }
}

/// [`lt_year`]'s CDR and the deaths under 5 of its first month.
struct LtYear {
    /// Deaths per 1000 of the year's mean persons.
    cdr: f64,
    /// Deaths of ages 0 to 4 in January.
    under5_january: f64,
}

/// The 2000 year of `inputs` in floats (#1695): each month, every cell dies and ages out on its
/// month-start stock at once (`monthly` of its rates), the outflow joining the next band (age 0
/// joining ages 1 to 4), then `born` are born after the month's deaths and split 105 to 100,
/// joining age 0 (band 0 without the infant group). Deaths per 1000 of the year's mean persons,
/// the trapezoid of the thirteen month-boundary stocks, as [`year_cdr`].
fn lt_year(inputs: &LtInputs, born: &Born, monthly: Monthly) -> LtYear {
    let share = |rate: f64| match monthly {
        Monthly::Rate => rate / 12.0,
        Monthly::Exp => -libm::expm1(-rate / 12.0),
    };
    let q: Vec<f64> = inputs.rate.iter().map(|&r| share(r)).collect();
    let q0 = inputs.infant.as_ref().map(|g| g.rate.map(share));
    let mut n = inputs.n.clone();
    let mut babies = inputs.infant.as_ref().map(|g| g.n);
    let total = |n: &[f64], b: &Option<[f64; BAND_CELLS]>| {
        n.iter().sum::<f64>() + b.as_ref().map_or(0.0, |b| b.iter().sum::<f64>())
    };
    let (mut died, mut years) = (0.0, total(&n, &babies) / 2.0);
    let mut under5_january = 0.0;
    for month in 0..12 {
        let start = n.clone();
        let mut under5 = 0.0;
        for (k, &x) in start.iter().enumerate() {
            let (a, s) = (k / BAND_CELLS, k % BAND_CELLS / N_EDU);
            let dead = x * q[k];
            died += dead;
            n[k] -= dead;
            if a == 0 {
                under5 += dead;
            }
            if a < N_AGE - 1 {
                let out = x * inputs.exit[s][a] / 12.0;
                n[k] -= out;
                n[k + BAND_CELLS] += out;
            }
        }
        if let (Some(b), Some(g), Some(q0)) = (babies.as_mut(), inputs.infant.as_ref(), &q0) {
            for (j, x) in b.iter_mut().enumerate() {
                let dead = *x * q0[j];
                let out = *x * g.exit[j / N_EDU] / 12.0;
                died += dead;
                under5 += dead;
                *x -= dead + out;
                n[j] += out;
            }
        }
        if month == 0 {
            under5_january = under5;
        }
        let births = match born {
            Born::Kernel(tfr, mu) => kernel_births(&n, tfr, mu),
            Born::Fixed(per_year) => per_year / 12.0,
        };
        for (s, r) in SEX_RATIO.into_iter().enumerate() {
            match babies.as_mut() {
                Some(b) => b[cell(0, s, 0)] += births * r,
                None => n[cell(0, s, 0)] += births * r,
            }
        }
        let weight = if month == 11 { 0.5 } else { 1.0 };
        years += weight * total(&n, &babies);
    }
    LtYear {
        cdr: 1000.0 * died / (years / 12.0),
        under5_january,
    }
}

/// The kernel's 2000 CDR on each pack, owner-side and on request (#1695): for every country
/// held, WPP's; the kernel as a run steps it ([`year`], with its deaths); and the float kernel
/// of [`float_cdr`] with January ageing, no ageing, and monthly ageing at a fixed fifth, at the
/// hazard rate and at the edge density, then with band 0 split at WPP's IMR under no ageing,
/// the hazard rate and the edge density. The differences measure the per-cell rounding (#1696),
/// the January ageing (#1671), the within-band ageing rate and band 0's single risk. Then the
/// life-table year of [`lt_year`] (rates `Monthly::Rate`, births as the kernel bears them):
/// `lt_rates` with WPP's band death rates and exit rates, `lt_split_stationary` and
/// `lt_split_births` with age 0 its own group started at `L_0 : L_{1-4}` or at the year's births
/// (WPP's `Births`) times `L_0`; `u5_model_start` and `u5_wpp`, twelve times the January deaths
/// under 5 of `lt_split_births` beside WPP's `Under5Deaths`; and `lt_split_births_exp`, that
/// variant at the kernel's conversion `Monthly::Exp`. A country of `PARTS`, or one without
/// WPP's rows of ages 0 and 1 or its births, prints `-` for the split columns.
#[test]
#[ignore = "a diagnostic: prints the kernel's CDR under variants, asserts nothing"]
fn kernel_effects() {
    let Some((tables, cdr, population)) = wpp_2000() else {
        return;
    };
    let imr = read_rates(&ceteris_pack::fetch::path_of(INDICATORS), ORIGIN, "IMR").unwrap();
    let infant_rows = read_infant_rows(&ceteris_pack::fetch::path_of(LIFE_TABLE), ORIGIN).unwrap();
    let indicator = |column: &str| {
        read_rates(&ceteris_pack::fetch::path_of(INDICATORS), ORIGIN, column).unwrap_or_else(|e| {
            println!("no {column}: {e}");
            BTreeMap::new()
        })
    };
    // WPP's counts in thousands
    let (births, under5) = (indicator("Births"), indicator("Under5Deaths"));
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
        };
        println!(
            "{}: code persons wpp run run_deaths exact_jan exact_never exact_monthly \
             exact_hazard exact_boundary split_never split_hazard split_boundary lt_rates \
             lt_split_stationary lt_split_births u5_model_start u5_wpp lt_split_births_exp",
            dir.display()
        );
        for (c, code) in codes.iter().enumerate() {
            let Some((table, wpp_cdr)) = wpp_of(code, &tables, &cdr, &population) else {
                continue;
            };
            let (counts, cells) = cohorts_of(&t, &province_country, code);
            let persons: u64 = counts.iter().sum();
            if persons == 0 {
                continue;
            }
            let (deaths, mean) = year(&t, c, &cells);
            let fert = (t.tfr[c], t.mu[c]);
            let f = |ageing, infant| float_cdr(&brass, c, &counts, fert, ageing, infant);
            let infant = match PARTS.iter().find(|(p, _)| p == code) {
                Some(_) => None,
                None => imr.get(code).copied(),
            };
            let split =
                |ageing| infant.map_or("-".to_owned(), |i| format!("{:.2}", f(ageing, Some(i))));
            let counts_f: Vec<f64> = counts.iter().map(|&n| n as f64).collect();
            let cell_rate =
                |a: usize, s: usize, e: usize| -12.0 * libm::log1p(-brass.monthly_q(c, a, s, e));
            let born = Born::Kernel(t.tfr[c], t.mu[c]);
            let own_rows = PARTS
                .iter()
                .all(|(p, _)| p != code)
                .then(|| infant_rows.get(code.as_str()))
                .flatten();
            let lt = |start: Option<InfantStart>, monthly| {
                let infant = match (own_rows, start) {
                    (Some(rows), Some(start)) => Some((rows, start)),
                    (_, None) => None,
                    (None, Some(_)) => return None,
                };
                let inputs = lt_inputs(&cell_rate, &table, &counts_f, infant);
                Some(lt_year(&inputs, &born, monthly))
            };
            let show = |y: Option<LtYear>| y.map_or("-".to_owned(), |y| format!("{:.2}", y.cdr));
            let year_births = births
                .get(code.as_str())
                .map(|b| SEX_RATIO.map(|r| 1000.0 * b * r));
            let by_births =
                |monthly| year_births.and_then(|b| lt(Some(InfantStart::Births(b)), monthly));
            let births_rate = by_births(Monthly::Rate);
            let u5_model = births_rate.as_ref().map_or("-".to_owned(), |y| {
                format!("{:.0}", 12.0 * y.under5_january)
            });
            let u5_wpp = under5
                .get(code.as_str())
                .filter(|_| births_rate.is_some())
                .map_or("-".to_owned(), |d| format!("{:.0}", 1000.0 * d));
            println!(
                "{code} {persons} {wpp_cdr:.2} {:.2} {deaths} {:.2} {:.2} {:.2} {:.2} {:.2} {} {} {} \
                 {} {} {} {u5_model} {u5_wpp} {}",
                1000.0 * deaths as f64 / mean,
                f(Ageing::January, None),
                f(Ageing::Never, None),
                f(Ageing::Monthly, None),
                f(Ageing::Hazard, None),
                f(Ageing::Boundary, None),
                split(Ageing::Never),
                split(Ageing::Hazard),
                split(Ageing::Boundary),
                show(lt(None, Monthly::Rate)),
                show(lt(Some(InfantStart::Stationary), Monthly::Rate)),
                show(births_rate),
                show(by_births(Monthly::Exp)),
            );
        }
    }
}

/// A stationary life table by hand with its rows of ages 0 and 1, and its person-years by band:
/// survival at the edges from [`gompertz`] at `scale` below a child mortality of `q0` in the
/// first year and `q14` from 1 to 5, person-years by the trapezoid within each band (age 0's
/// with deaths at 0.3 years on average), m = d / L in every band, the open band at `1 / e100`,
/// e0 the sum of the person-years.
fn stationary(scale: f64, q0: f64, q14: f64, e100: f64) -> (Table, Infant, [f64; EDGES]) {
    let g = gompertz(scale, 0.0005, e100);
    let l1 = 1.0 - q0;
    let l5 = l1 * (1.0 - q14);
    let l: [f64; EDGES] = std::array::from_fn(|i| if i == 0 { 1.0 } else { l5 * g.l[i] / g.l[1] });
    let (big_l0, big_l1) = (0.3 + 0.7 * l1, 2.0 * (l1 + l5));
    let mut big = [0.0; EDGES];
    let mut m = [0.0; EDGES];
    big[0] = big_l0 + big_l1;
    for a in 1..EDGES - 1 {
        big[a] = 2.5 * (l[a] + l[a + 1]);
    }
    big[EDGES - 1] = l[EDGES - 1] * e100;
    for a in 0..EDGES - 1 {
        m[a] = (l[a] - l[a + 1]) / big[a];
    }
    m[EDGES - 1] = 1.0 / e100;
    let mut e = [50.0; EDGES];
    e[0] = big.iter().sum();
    e[EDGES - 1] = e100;
    let infant = Infant {
        m0: (1.0 - l1) / big_l0,
        l1,
        big_l0,
        m1: (l1 - l5) / big_l1,
        big_l1,
    };
    (Table { l, e, m }, infant, big)
}

/// The life-table year of [`kernel_effects`] keeps a stationary population stationary: on a
/// table's own person-years by band (radix 105 to 100 by sex, one birth a year), with WPP's
/// band death rates, exit rates `l_{x+5} / L_x` and, split, age 0 at `l_1 / L_0`, its CDR is the
/// table's `1 / e0` within 1e-6, unsplit and split at the stationary start. Ageing at a fixed
/// fifth of a band a year (a quarter from ages 1 to 4, all of age 0) moves it off.
#[test]
fn the_life_table_year_keeps_a_stationary_population() {
    let sexes = [
        stationary(1.6, 0.14, 0.09, 1.6),
        stationary(1.2, 0.12, 0.085, 1.9),
    ];
    let national = [sexes[0].0.clone(), sexes[1].0.clone()];
    let rows = [sexes[0].1, sexes[1].1];
    let mut counts = vec![0.0; CELLS];
    for (s, (_, _, big)) in sexes.iter().enumerate() {
        for (a, &years) in big.iter().enumerate() {
            counts[cell(a, s, 0)] = SEX_RATIO[s] * years;
        }
    }
    let want = 1000.0
        / (0..N_SEX)
            .map(|s| SEX_RATIO[s] * national[s].e[0])
            .sum::<f64>();
    let cell_rate = |a: usize, s: usize, _: usize| {
        -12.0
            * libm::log1p(-mortality::national_risk(
                &national[s].l,
                national[s].e[EDGES - 1],
                a,
            ))
    };
    let born = Born::Fixed(1.0);
    let gap = |inputs: &LtInputs, monthly| lt_year(inputs, &born, monthly).cdr / want - 1.0;
    let plain = lt_inputs(&cell_rate, &national, &counts, None);
    let split = lt_inputs(
        &cell_rate,
        &national,
        &counts,
        Some((&rows, InfantStart::Stationary)),
    );
    for (name, inputs) in [("unsplit", &plain), ("split", &split)] {
        let (exact, exp) = (gap(inputs, Monthly::Rate), gap(inputs, Monthly::Exp));
        eprintln!("{name}: CDR {want:.6} per 1000, off by {exact:.2e}; {exp:.2e} at exp(-m / 12)");
        assert!(exact.abs() <= 1e-6, "{name}: off by {exact}");
    }
    let mut fifth = plain;
    fifth.exit = [[0.2; N_AGE - 1]; N_SEX];
    let mut split_fifth = split;
    for s in 0..N_SEX {
        split_fifth.exit[s] = [0.2; N_AGE - 1];
        split_fifth.exit[s][0] = 0.25;
    }
    if let Some(g) = split_fifth.infant.as_mut() {
        g.exit = [1.0; N_SEX];
    }
    for (name, inputs) in [("unsplit", &fifth), ("split", &split_fifth)] {
        let off = gap(inputs, Monthly::Rate);
        eprintln!("{name} at a fixed share: off by {off:.2e}");
        assert!(
            off.abs() > 1e-4,
            "{name}: fixed-share ageing off by only {off}"
        );
    }
}

#[test]
fn every_country_with_its_own_wpp_rows_meets_the_criterion() {
    let Some((tables, cdr, population)) = wpp_2000() else {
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
        let (held, failures) = criterion(&dir, &tables, &cdr, &population);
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
        .map(|c| mortality::country(&national[c], &cohorts[c]).unwrap().0)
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
            ("band", k(rows, &|r| ENTRY_BAND + r % PROGRESSION_ROWS)),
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
            let cells = &t.cohorts[c * CELLS..(c + 1) * CELLS];
            (codes[c].to_owned(), year_cdr(&t, c, cells))
        })
        .collect();
    let tables = LifeTables {
        world: None,
        countries: wpp,
    };
    let none = BTreeMap::new();
    let (held, failures) = criterion(d, &tables, &cdr, &none);
    assert_eq!(held, 2);
    assert!(failures.is_empty(), "{failures:?}");

    let mut spoilt = rows.clone();
    spoilt[1].alpha_edu = spoilt[1].alpha_edu.map(|a| a + 1.0);
    spoilt[1].alpha += 1.0;
    write_pack(&spoilt);
    let (held, failures) = criterion(d, &tables, &cdr, &none);
    assert_eq!(held, 2);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with("BBB: CDR"), "{failures:?}");
}

/// The kernel's year counts the deaths of the year's newborns, which the year of monthly risk on
/// the 1 January stock leaves out: on one synthetic country with a high child mortality, a TFR
/// of 6 adds the births times band 0's monthly risk over the months they live in 2000 (5.5 on
/// average, born after the month's deaths) to the deaths of the same cohorts without births.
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
    let (row, _) = mortality::country(
        &national,
        &Country {
            counts,
            donor: None,
        },
    )
    .unwrap();
    let cells: Vec<u64> = (0..CELLS)
        .map(|k| {
            let (a, rest) = (k / (N_SEX * N_EDU), k % (N_SEX * N_EDU));
            counts[rest / N_EDU][a][rest % N_EDU]
        })
        .collect();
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
        tfr: vec![[tfr; N_EDU]],
        mu: vec![[28.0; N_EDU]],
        progression: vec![[[[0.0; N_EDU - 1]; PROGRESSION_ROWS]; N_SEX]],
        headship: None,
    };
    let (without, _) = year(&tables(0.0), 0, &cells);
    let (with, _) = year(&tables(6.0), 0, &cells);
    let mut born = Cohorts::from_counts(cells.clone());
    let fertile = Demography {
        fertility: Some(Fertility::uniform(1, 6.0, 28.0)),
        ..Demography::default()
    };
    let births: u64 = (0..12)
        .map(|m| fertile.step(&mut born, m).total_births())
        .sum();
    let q0 = kernel(&row).monthly_q(0, 0, 0, 0);
    let expected = births as f64 * q0 * 5.5;
    let added = (with - without) as f64;
    eprintln!("{births} births, {added} newborn deaths against {expected:.0}");
    assert!(
        (added / expected - 1.0).abs() < 0.05,
        "{added} against {expected}"
    );
    // the float kernel of the diagnostic is the kernel's year without its rounding
    let six = tables(6.0);
    let brass = Brass {
        std_l: six.std_l.clone(),
        country: six.mortality.clone(),
    };
    let float = float_cdr(
        &brass,
        0,
        &cells,
        (six.tfr[0], six.mu[0]),
        Ageing::January,
        None,
    );
    let run = year_cdr(&six, 0, &cells);
    eprintln!("CDR {run:.4} as run, {float:.4} in floats");
    assert!((float - run).abs() < 0.01, "{float} against {run}");
    // band 0 split at an infant hazard equal to band 0's own (males') is band 0 unsplit, but for
    // the females' band 0 hazard, which differs from the one IMR for both sexes
    let h0 = -12.0 * libm::log1p(-brass.monthly_q(0, 0, 0, 0));
    let imr = -1000.0 * libm::expm1(-h0);
    let fert = (six.tfr[0], six.mu[0]);
    let plain = float_cdr(&brass, 0, &cells, fert, Ageing::Never, None);
    let split = float_cdr(&brass, 0, &cells, fert, Ageing::Never, Some(imr));
    assert!((plain - split).abs() < 0.01, "{split} against {plain}");
}

/// A country of 1 January 2000 that WPP splits is held to its parts combined: the builder's
/// population-weighted table and the CDR of the parts' deaths over their persons.
#[test]
fn a_split_country_is_held_to_its_parts_combined() {
    let (sdn, ssd) = (
        [gompertz(1.1, 0.002, 1.7), gompertz(0.9, 0.0015, 2.0)],
        [gompertz(2.0, 0.006, 1.5), gompertz(1.7, 0.005, 1.8)],
    );
    let tables = LifeTables {
        world: None,
        countries: [("SDN".to_owned(), sdn.clone()), ("SSD".to_owned(), ssd)].into(),
    };
    let pop = |scale: f64| -> BySexBand { [[scale; BANDS], [scale * 1.02; BANDS]] };
    let population: BTreeMap<String, BySexBand> =
        [("SDN".to_owned(), pop(4.0)), ("SSD".to_owned(), pop(1.0))].into();
    let cdr: BTreeMap<String, f64> = [("SDN".to_owned(), 10.0), ("SSD".to_owned(), 17.0)].into();
    let (table, rate) = wpp_of("SDN", &tables, &cdr, &population).unwrap();
    assert!((rate - (4.0 * 10.0 + 17.0) / 5.0).abs() < 1e-12, "{rate}");
    let built =
        mortality::country_tables(&["SDN".to_owned(), "SSD".to_owned()], &tables, &population)
            .unwrap();
    for s in 0..2 {
        assert_eq!(table[s], built[s]);
        assert!(
            table[s].l[13] < sdn[s].l[13],
            "sex {s}: South Sudan lowers survival to 65"
        );
    }
}

/// The countries [`deaths_by_age`] prints by band: `CETERIS_DEATHS_BY_AGE` (comma-separated
/// codes), else the 20 outside under every split variant of run 3 and four for reference.
fn deaths_by_age_codes() -> Vec<String> {
    match std::env::var("CETERIS_DEATHS_BY_AGE") {
        Ok(v) => v.split(',').map(|c| c.trim().to_owned()).collect(),
        Err(_) => "AFG AGO BDI BFA CAF COD GIN GNB LBR MLI MOZ MWI NER NGA RWA SLE SOM TCD UGA \
                   VAT DEU JPN USA IND"
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
    }
}

/// Deaths by age and sex against WPP's, owner-side and on request (#1695). For every country
/// held, one line: WPP's CDR, then 1000 times deaths over persons of four products, WPP's band
/// rate m or the model's (the annual hazard `-12 ln(1 - q)` of each cell's monthly risk,
/// weighted by the band's education mix) on WPP's 1 July persons or the pack's cohorts. For
/// the countries of [`deaths_by_age_codes`], one line per sex and band with both persons, both
/// rates and both products. WPP's m on WPP's persons against WPP's CDR checks the data; the
/// model's rate on WPP's persons against WPP's m there places a gap by band. A `split` line
/// per country sets WPP's own deaths, under-5 deaths and infant deaths (its single-age
/// projection's, from the indicators) beside both products for band 0 and for the other bands.
#[test]
#[ignore = "a diagnostic: prints deaths by age and sex against WPP's, asserts nothing"]
fn deaths_by_age() {
    let Some((tables, cdr, population)) = wpp_2000() else {
        return;
    };
    let wanted = deaths_by_age_codes();
    // WPP's own deaths in thousands, where the indicator file has the column.
    let indicators = ceteris_pack::fetch::path_of(INDICATORS);
    let counted = |column: &str| match read_rates(&indicators, ORIGIN, column) {
        Ok(v) => Some(v),
        Err(e) => {
            println!("no {column}: {e}");
            None
        }
    };
    let (deaths, under5, infant) = (
        counted("Deaths"),
        counted("Under5Deaths"),
        counted("InfantDeaths"),
    );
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
        };
        println!(
            "{}: country code wpp_cdr m_on_wpp h_on_wpp m_on_pack h_on_pack wpp_persons \
             pack_persons",
            dir.display()
        );
        let mut bands = Vec::new();
        for (c, code) in codes.iter().enumerate() {
            let (Some((table, wpp_cdr)), Some(wpp_pop)) = (
                wpp_of(code, &tables, &cdr, &population),
                population.get(code.as_str()),
            ) else {
                continue;
            };
            let (counts, _) = cohorts_of(&t, &province_country, code);
            if counts.iter().sum::<u64>() == 0 {
                continue;
            }
            let mut sums = [0.0; 6];
            // m and the model's rate on WPP's persons, band 0 and the rest.
            let mut split = [0.0; 4];
            for s in 0..N_SEX {
                for a in 0..N_AGE.min(BANDS) {
                    let pack: f64 = (0..N_EDU).map(|e| counts[cell(a, s, e)] as f64).sum();
                    let h = |e: usize| -12.0 * libm::log1p(-brass.monthly_q(c, a, s, e));
                    let model = if pack > 0.0 {
                        (0..N_EDU)
                            .map(|e| counts[cell(a, s, e)] as f64 * h(e))
                            .sum::<f64>()
                            / pack
                    } else {
                        h(0)
                    };
                    let (m, wpp) = (table[s].m[a], wpp_pop[s][a]);
                    for (i, v) in [m * wpp, model * wpp, m * pack, model * pack, wpp, pack]
                        .into_iter()
                        .enumerate()
                    {
                        sums[i] += v;
                    }
                    let rest = usize::from(a > 0) * 2;
                    split[rest] += m * wpp;
                    split[rest + 1] += model * wpp;
                    if wanted.iter().any(|w| w == code) {
                        bands.push(format!(
                            "{code} {s} {a} {wpp:.0} {pack:.0} {m:.6} {model:.6} {:.1} {:.1} \
                             {:.1}",
                            m * wpp,
                            model * wpp,
                            model * pack
                        ));
                    }
                }
            }
            println!(
                "country {code} {wpp_cdr:.2} {:.2} {:.2} {:.2} {:.2} {:.0} {:.0}",
                1000.0 * sums[0] / sums[4],
                1000.0 * sums[1] / sums[4],
                1000.0 * sums[2] / sums[5],
                1000.0 * sums[3] / sums[5],
                sums[4],
                sums[5],
            );
            let got = |v: &Option<BTreeMap<String, f64>>| {
                v.as_ref()
                    .and_then(|v| v.get(code.as_str()))
                    .map_or("-".to_owned(), |d| format!("{:.0}", 1000.0 * d))
            };
            println!(
                "split {code} {} {} {} {:.0} {:.0} {:.0} {:.0}",
                got(&deaths),
                got(&under5),
                got(&infant),
                split[0],
                split[1],
                split[2],
                split[3],
            );
        }
        println!(
            "{}: band code sex band wpp_persons pack_persons wpp_m model_h m_x_wpp h_x_wpp \
             h_x_pack",
            dir.display()
        );
        println!(
            "{}: split code wpp_deaths wpp_under5_deaths wpp_infant_deaths m_x_wpp_band0 \
             h_x_wpp_band0 m_x_wpp_rest h_x_wpp_rest",
            dir.display()
        );
        for line in bands {
            println!("band {line}");
        }
    }
}
