#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The pack's econ tables against their held-out sources (RFC 0314; #741): the real GDP check
//! against WDI GDP at PPP (R) and the wealth proxy check against WID (H). Each file opens through
//! `ceteris_score::files`; the checks score the `econ_countries.arrow` that this revision's
//! builder writes from the fetch cache into a scratch directory, so a stale table in the pack never
//! passes for the current builder. Skipped without the pack's cells, the builder's inputs or the
//! file in the fetch cache, and in debug builds (summing WorldPop takes over 10 minutes).

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use ceteris_pack::econ::build::{build, worldpop};
use ceteris_pack::econ::downscale::{GEM, kummu};
use ceteris_pack::econ::factors::wealth_proxy;
use ceteris_pack::econ::goods::TEN;
use ceteris_pack::econ::icio::ICIO;
use ceteris_pack::read::natural_earth::{ADMIN0, iso3_by_iso2};
use ceteris_pack::read::tariffs::{DTA, GRAVITY};
use ceteris_pack::read::wdi::read_wdi;
use ceteris_score::files;
use common::{cache, cached, fetched, floats, optional_strings, pack_table, root, strings};

/// `econ_countries.arrow` as this revision's builder writes it, built once into a scratch
/// directory from the pack's cells and the fetch cache; None (with a note) without them.
fn econ_countries() -> Option<PathBuf> {
    static OUT: OnceLock<Option<tempfile::TempDir>> = OnceLock::new();
    OUT.get_or_init(|| {
        if cfg!(debug_assertions) {
            eprintln!(
                "skipping: summing WorldPop takes over 10 minutes unoptimised; run with --release"
            );
            return None;
        }
        let pack = pack_table("cells.arrow")?.parent()?.to_owned();
        let year = ceteris_pack::manifest::config_year(&pack).expect("the pack's config year");
        if year != 2000 {
            eprintln!("skipping: the held-out references and expectations are 2000's, the pack is {year}'s");
            return None;
        }
        let (worldpop, kummu) = (worldpop(year), kummu(year));
        for name in [
            worldpop.as_str(),
            ICIO,
            GRAVITY,
            DTA,
            GEM[0],
            GEM[1],
            kummu.as_str(),
        ] {
            cached(name)?;
        }
        let out = tempfile::TempDir::new().unwrap();
        build(&TEN, &pack, out.path(), &ceteris_pack::cache::Cache::workspace(&root()).unwrap()).unwrap();
        Some(out)
    })
    .as_ref()
    .map(|out| out.path().join("econ_countries.arrow"))
}

/// P160: the real GDP check's tolerance on the economies whose PWT price level of 2000 is a
/// benchmark (RFC 0282 D8, ADR 0290).
const BENCHMARK_TOLERANCE: f64 = 0.10;

/// ADR 0098's real GDP check (ADRs 0285, 0290): GDP over p_c against WDI NY.GDP.MKTP.PP.CD 2000,
/// totals, so that no population enters (WDI counts all of Cyprus, its GDP the south only), for
/// the ICIO economies WDI reports. With the pack's GDP equal to WDI's, the ratio is WDI's price
/// level over PWT's. Gated at `BENCHMARK_TOLERANCE` where `price_level_basis` (PWT's i_cig of 2000,
/// RFC 0380) is Benchmark, reported with it elsewhere.
#[test]
fn real_gdp_against_wdi_ppp() {
    let Some(path) = econ_countries() else {
        return;
    };
    let Some(pop) = cached("wdi_SP.POP.TOTL.zip") else {
        return;
    };
    let Some(ppp) = fetched(files::wdi_ppp(&root(), &cache())) else {
        return;
    };
    let basis_of = optional_strings(&path, "price_level_basis");
    let (code, va_basis) = (strings(&path, "code"), strings(&path, "va_basis"));
    let gdp = floats(&path, "gdp");
    let level = floats(&path, "price_level");
    let pop = read_wdi(&pop).unwrap();
    let (mut ln_y, mut ln_r) = (Vec::new(), Vec::new());
    let (mut gated, mut reported) = (Vec::new(), Vec::new());
    for i in (0..code.len()).filter(|&i| va_basis[i] == "icio") {
        let Some(w) = ppp.get(&code[i]).and_then(|s| s.get(&2000)) else {
            continue;
        };
        let r = gdp[i] / level[i] / w;
        let basis = basis_of[i].as_deref().unwrap_or("none");
        if basis == "Benchmark" {
            gated.push((code[i].as_str(), r));
        } else {
            reported.push((code[i].as_str(), basis, r));
        }
        ln_r.push(r.ln());
        // Income for the tilt only: GDP per person at market rates.
        ln_y.push((gdp[i] / pop[&code[i]][&2000]).ln());
    }
    let n = ln_y.len() as f64;
    let mean = |v: &[f64]| v.iter().sum::<f64>() / n;
    let (my, mr) = (mean(&ln_y), mean(&ln_r));
    let sxy: f64 = ln_y
        .iter()
        .zip(&ln_r)
        .map(|(y, r)| (y - my) * (r - mr))
        .sum();
    let sxx: f64 = ln_y.iter().map(|y| (y - my).powi(2)).sum();
    let srr: f64 = ln_r.iter().map(|r| (r - mr).powi(2)).sum();
    let (slope, corr) = (sxy / sxx, sxy / (sxx * srr).sqrt());
    let within = |r: f64, t: f64| (r - 1.0).abs() <= t;
    let all: Vec<f64> = ln_r.iter().map(|r| r.exp()).collect();
    let mut sorted = all.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    eprintln!(
        "real GDP check: {} economies, {} within 5%, {} within 10%, median {median:.4}, {:.4} to \
         {:.4}, slope {slope:.4}, correlation {corr:.4}",
        all.len(),
        all.iter().filter(|r| within(**r, 0.05)).count(),
        all.iter().filter(|r| within(**r, 0.10)).count(),
        sorted[0],
        sorted[sorted.len() - 1],
    );
    let worst = gated
        .iter()
        .copied()
        .max_by(|a, b| (a.1 - 1.0).abs().total_cmp(&(b.1 - 1.0).abs()))
        .unwrap();
    eprintln!(
        "benchmark economies: {} of {} within 10%, {} within 5%, largest gap {} {:.4}",
        gated
            .iter()
            .filter(|g| within(g.1, BENCHMARK_TOLERANCE))
            .count(),
        gated.len(),
        gated.iter().filter(|g| within(g.1, 0.05)).count(),
        worst.0,
        worst.1,
    );
    for (c, r) in &gated {
        eprintln!("  gated {c} {r:.4}");
    }
    for (c, b, r) in &reported {
        eprintln!("  reported {c} {b} {r:.4}");
    }
    for (c, r) in &gated {
        assert!(within(*r, BENCHMARK_TOLERANCE), "{c} {r}");
    }
    assert_eq!((gated.len(), reported.len()), (31, 48));
    assert_eq!(gated.iter().filter(|g| within(g.1, 0.05)).count(), 23);
    assert_eq!(worst.0, "GBR");
    assert!((worst.1 - 1.093).abs() < 5e-4, "{}", worst.1);
    // All 79, reported only.
    assert_eq!(all.iter().filter(|r| within(**r, 0.05)).count(), 35);
    assert!((median - 0.9552).abs() < 5e-5, "{median}");
    assert!((slope - 0.0523).abs() < 5e-5, "{slope}");
    assert!((corr - 0.2674).abs() < 5e-5, "{corr}");
}

/// ADR 0312's check, reported only: the proxy's top-10% wealth share (ADR 0311) against WID's
/// `shweal992j` 2000, and the lognormal-from-Gini top-10% income share (tau = 0) against WID's
/// pre-tax `sptinc992j` (the Gini is disposable income, so the income ratio sits below 1). Needs
/// WID in the fetch cache, a research profile.
#[test]
fn wealth_proxy_against_wid() {
    let Some(path) = econ_countries() else {
        return;
    };
    let Some(admin0) = cached(ADMIN0) else {
        return;
    };
    let Some((wealth, income)) = fetched(files::wid(&root(), &cache())) else {
        return;
    };
    let iso3: BTreeMap<String, String> = iso3_by_iso2(&admin0)
        .unwrap()
        .into_iter()
        .map(|(a2, a3)| (a3, a2))
        .collect();
    let code = strings(&path, "code");
    let (top, gini) = (floats(&path, "wealth_2"), floats(&path, "gini"));
    let summary = |name: &str, r: &[f64]| {
        if r.is_empty() {
            return eprintln!("{name}: no countries in WID");
        }
        let mut s = r.to_vec();
        s.sort_by(f64::total_cmp);
        eprintln!(
            "{name}: {} countries, median ratio {:.3}, {:.3} to {:.3}, {} within 20%",
            s.len(),
            s[s.len() / 2],
            s[0],
            s[s.len() - 1],
            s.iter().filter(|r| (**r - 1.0).abs() <= 0.2).count(),
        );
    };
    let (mut rw, mut ri) = (Vec::new(), Vec::new());
    eprintln!("code  proxy_w  wid_w  ratio  proxy_y  wid_y  ratio");
    for i in 0..code.len() {
        let Some(a2) = iso3.get(&code[i]) else {
            continue;
        };
        let w = wealth.get(a2).map(|s| s[2]);
        let y = income.get(a2).map(|s| s[2]);
        if w.is_none() && y.is_none() {
            continue;
        }
        let py = wealth_proxy(gini[i], 0.0)[2];
        let cell = |p: f64, v: Option<f64>, out: &mut Vec<f64>| match v {
            Some(v) => {
                out.push(p / v);
                format!("{p:.3}  {v:.3}  {:.3}", p / v)
            }
            None => format!("{p:.3}  -  -"),
        };
        let cw = cell(top[i], w, &mut rw);
        let cy = cell(py, y, &mut ri);
        eprintln!("{}  {cw}  {cy}", code[i]);
    }
    summary("top-10% wealth, proxy over WID", &rw);
    summary("top-10% income, Gini lognormal over WID pre-tax", &ri);
}
