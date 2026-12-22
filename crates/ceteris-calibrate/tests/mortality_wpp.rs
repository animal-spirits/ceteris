//! The 2000 mortality tables against WPP 2024 (RFC 0547, ADR 0898), with the kernel as it runs.
//!
//! Criterion, fixed before the comparison (study 2026-12-22): for every country with its own
//! WPP rows, on the 2000 cohorts of the pack, the crude death rate within 0.5 per 1000 of WPP's
//! 2000 CDR, e0 by sex within 0.5 years of WPP's, and the band rates of 45-49 and 85-89 by sex
//! within 15 percent of WPP's mx. It runs on the committed CI pack and on the pack at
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
    Brass, CELLS, CountryMortality as Kernel, ENTRY_BAND, N_AGE, N_EDU, N_SEX, PROGRESSION_ROWS,
    cell,
};
use ceteris_econ_io::population::{self, MORTALITY_STANDARD};
use ceteris_geo::pack::{read_table, strings};
use ceteris_pack::econ::cohorts::Country;
use ceteris_pack::econ::mortality::{self, CountryMortality};
use ceteris_pack::read::wpp::{
    BANDS, EDGES, INDICATORS, LIFE_TABLE, Table, read_crude_death_rates, read_life_tables,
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

/// One country's 2000 figures under the kernel on its cohorts.
struct Figures {
    cdr: f64,
    e0: [f64; 2],
    /// Twelve times the monthly risk, bands 45-49 and 85-89, by sex.
    rates: [[f64; 2]; 2],
}

/// The kernel's 2000 figures of country `c` of `brass` on `counts` (persons by band, sex and
/// education, the kernel's cell order): deaths over a year of monthly risk without ageing, over
/// persons; e0 by sex of the life table whose band survival is the education mix's monthly risk
/// compounded over 60 months (constant hazard within a band, the open band at its rate). A band
/// without persons takes the builder's education shares for it ([`mortality::shares`]: the
/// nearest lower band's with persons, else education 0), so e0 is the builder's table's.
fn figures(brass: &Brass, c: usize, counts: &[u64]) -> Figures {
    let (mut died, mut persons) = (0.0, 0.0);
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
                died += n * (1.0 - libm::pow(1.0 - q, 12.0));
                persons += n;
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
        cdr: 1000.0 * died / persons,
        e0,
        rates: CHECKED_BANDS.map(|a| [0, 1].map(|s| mortality::band_rate(q_mix[s][a]))),
    }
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

/// ADR 0898's criterion on the pack at `dir` against WPP's tables by ISO code (`wpp`) and crude
/// death rates (`cdr`): the countries held (those with their own WPP rows and persons) and one
/// line per country outside it.
fn criterion(
    dir: &Path,
    wpp: &BTreeMap<String, [Table; 2]>,
    cdr: &BTreeMap<String, f64>,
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
        let (Some(table), Some(&wpp_cdr)) = (wpp.get(code), cdr.get(code)) else {
            continue;
        };
        let mut counts = vec![0u64; CELLS];
        for (p, country) in province_country.iter().enumerate() {
            if country == code {
                for (k, n) in t.cohorts[p * CELLS..(p + 1) * CELLS].iter().enumerate() {
                    counts[k] += n;
                }
            }
        }
        if counts.iter().sum::<u64>() == 0 {
            continue;
        }
        held += 1;
        let f = figures(&brass, c, &counts);
        let mut fail = Vec::new();
        if (f.cdr - wpp_cdr).abs() > CDR_TOLERANCE {
            fail.push(format!("CDR {:.2} against {wpp_cdr:.2}", f.cdr));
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

#[test]
fn every_country_with_its_own_wpp_rows_meets_the_criterion() {
    let (lt, ind) = (
        ceteris_pack::fetch::path_of(LIFE_TABLE),
        ceteris_pack::fetch::path_of(INDICATORS),
    );
    if !(lt.exists() && ind.exists()) {
        eprintln!(
            "skipping: {LIFE_TABLE} and {INDICATORS} are not in the fetch cache; fetch them with \
             `ceteris pack fetch`"
        );
        return;
    }
    let tables = read_life_tables(&lt, ORIGIN).unwrap();
    let cdr = read_crude_death_rates(&ind, ORIGIN).unwrap();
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
        let (held, failures) = criterion(&dir, &tables.countries, &cdr);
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
/// WPP figures of its own national table (e0 and CDR computed from the table, not the kernel),
/// so the reading, the cohort sums by country and the kernel's figures agree; a country whose
/// levels are off fails, named.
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
    // WPP's CDR: a year of each band's constant hazard on the cohorts
    let cdr: BTreeMap<String, f64> = (0..2)
        .map(|c| {
            let (mut died, mut persons) = (0.0, 0.0);
            for (by_band, table) in cohorts[c].counts.iter().zip(&wpp[codes[c]]) {
                for (band, m) in by_band.iter().zip(table.m) {
                    let n = band.iter().sum::<u64>() as f64;
                    died += n * (1.0 - libm::exp(-m));
                    persons += n;
                }
            }
            (codes[c].to_owned(), 1000.0 * died / persons)
        })
        .collect();
    let (held, failures) = criterion(d, &wpp, &cdr);
    assert_eq!(held, 2);
    assert!(failures.is_empty(), "{failures:?}");

    let mut spoilt = rows.clone();
    spoilt[1].alpha_edu = spoilt[1].alpha_edu.map(|a| a + 1.0);
    spoilt[1].alpha += 1.0;
    write_pack(&spoilt);
    let (held, failures) = criterion(d, &wpp, &cdr);
    assert_eq!(held, 2);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].starts_with("BBB: CDR"), "{failures:?}");
}
