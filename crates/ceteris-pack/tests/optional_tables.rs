//! Reads the real files of the tables that the pack build writes only where their files are cached: the public finances (RFC 0578)
//! and the fuel taxes (RFC 0582). Their other tests read made-up files.

use std::path::PathBuf;

use ceteris_pack::cache::Cache;
use ceteris_pack::econ::{fiscal, fuels};
use ceteris_pack::read::natural_earth::{ADMIN0, iso3_by_iso2};
use ceteris_pack::sources::workspace_root;

/// `CETERIS_FILES=<folder with the files> cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture`
fn folder() -> Option<PathBuf> {
    let dir = std::env::var_os("CETERIS_FILES").map(PathBuf::from);
    if dir.is_none() {
        eprintln!("skipped: CETERIS_FILES names the folder");
    }
    dir
}

/// Prints how many economies a table has and keeps the tables with fewer than the least.
#[derive(Default)]
struct Counts(Vec<String>);

impl Counts {
    fn add(&mut self, what: &str, n: usize, least: usize) {
        println!("{what}: {n} economies");
        if n < least {
            self.0.push(format!("{what}: {n} of at least {least}"));
        }
    }
}

#[test]
#[ignore = "owner-side: reads the files of the public finances"]
fn the_public_finances_of_2000_read() {
    let Some(dir) = folder() else { return };
    let cache = Cache::fixture(&dir);
    let mut counts = Counts::default();
    let iso3 = iso3_by_iso2(&dir.join(ADMIN0)).unwrap();
    let f = fiscal::load(&cache, &iso3, 2000)
        .unwrap()
        .expect("every file of the public finances");
    for (name, codes, least) in [
        ("revenue", &f.revenue, 1),
        ("non-tax revenue", &f.non_tax, 1),
        ("Eurostat's functions", &f.functions[0], 1),
        ("the OECD's functions", &f.functions[1], 1),
        ("accounts", &f.accounts, 1),
        ("Eurostat's main aggregates", &f.main, 1),
        ("fiscal space", &f.fiscal_space, 50),
        ("development indicators", &f.wdi, 50),
    ] {
        for (code, series) in codes {
            counts.add(&format!("{name} {code}"), series.len(), least);
        }
        counts.add(&format!("{name}, codes"), codes.len(), 1);
    }
    counts.add("corporate rate", f.corporate_rate.len(), 20);
    counts.add("VAT rate", f.vat_rate.len(), 50);
    counts.add("shadow economy", f.shadow.len(), 50);
    counts.add("military spending", f.military.len(), 50);
    assert!(counts.0.is_empty(), "too few economies: {:?}", counts.0);
}

#[test]
#[ignore = "owner-side: reads the files of the fuel taxes"]
fn the_fuel_taxes_of_2000_read() {
    let Some(dir) = folder() else { return };
    let cache = Cache::fixture(&dir);
    let mut counts = Counts::default();
    let f = fuels::load(&cache, &workspace_root(), 2000)
        .unwrap()
        .expect("every file of the fuel taxes");
    for (name, price) in ["petrol", "diesel"].iter().zip(&f.price) {
        counts.add(&format!("pump price of {name}"), price.len(), 50);
        let dearest = price.values().copied().fold(0.0, f64::max);
        assert!(
            dearest > 0.3 && dearest < 3.0,
            "{name}: {dearest} dollars a litre"
        );
    }
    counts.add("fuel used", f.used.len(), 50);
    assert!(counts.0.is_empty(), "too few economies: {:?}", counts.0);
}
