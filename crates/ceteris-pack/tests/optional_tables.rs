//! Reads the real files of the tables that the pack build writes only where their files are cached: the public finances (RFC 0578),
//! the fuel taxes (RFC 0582), the settlement classes (RFC 0581) and the migrants (RFC 0689). Their other tests read made-up files.
//!
//! `CETERIS_FILES=<folder with the files> cargo test --release -p ceteris-pack --test optional_tables -- --ignored --nocapture`,
//! with `settlement`, `migrants` or `finances` at the end for one of them.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ceteris_pack::cache::Cache;
use ceteris_pack::econ::{fiscal, fuels, migrants, settlement};
use ceteris_pack::raster::geotiff;
use ceteris_pack::raster::population::Grid;
use ceteris_pack::read::natural_earth::{ADMIN0, iso3_by_iso2, read_codes};
use ceteris_pack::sources::workspace_root;

fn files() -> Option<PathBuf> {
    let dir = std::env::var_os("CETERIS_FILES").map(PathBuf::from);
    if dir.is_none() {
        eprintln!("skipped: CETERIS_FILES names the folder");
    }
    dir
}

/// The persons of each settlement class on the whole grid, of 1995 and 2000. The limits were set before the files were read: the
/// United Nations counts 5.7 and 6.1 billion people, and by this rule somewhat under half of them live in cities.
#[test]
#[ignore = "owner-side: reads the four grids of the settlement classes"]
fn the_settlement_grids_read() {
    let Some(dir) = files() else { return };
    let mut cities = Vec::new();
    for (year, people) in [(1995, 5.7e9), (2000, 6.1e9)] {
        let [mut persons, mut codes] =
            settlement::layers(year).map(|f| geotiff::open(&dir.join(f)).unwrap());
        assert_eq!(
            (persons.width(), persons.height()),
            (codes.width(), codes.height())
        );
        let (width, height) = (persons.width(), persons.height());
        let mut sum = BTreeMap::<i64, f64>::new();
        for row in (0..height).step_by(256) {
            let n = 256.min(height - row);
            let (p, c) = (persons.rows(row, n).unwrap(), codes.rows(row, n).unwrap());
            assert_eq!((p.len(), c.len()), (n * width, n * width));
            for (p, c) in p.into_iter().zip(c).filter(|(p, _)| *p > 0.0) {
                *sum.entry(c as i64).or_default() += f64::from(p);
            }
        }
        let all: f64 = sum.values().sum();
        let share = |codes: &[i64]| codes.iter().filter_map(|c| sum.get(c)).sum::<f64>() / all;
        let [city, town] = [share(&[30]), share(&[21, 22, 23])];
        println!(
            "{year}: {:.3} billion, {:.1}% in cities, {:.1}% in towns; by code {sum:?}",
            all / 1e9,
            100.0 * city,
            100.0 * town
        );
        assert!((all / people - 1.0).abs() < 0.03, "{all} persons in {year}");
        assert!((0.35..0.55).contains(&city), "{city} in cities");
        assert!((0.2..0.4).contains(&town), "{town} in towns");
        cities.push(city);
    }
    assert!(cities[1] > cities[0], "cities grew: {cities:?}");
}

/// The moves of 1995 to 2000 beside the published ones. The limits were set before the files were read. Azose and Raftery (2019),
/// periods of five years from 1990 to 2015: 67 to 87 million moves, of which 26 to 31% back to the country of birth and at most 9%
/// between two others; 34 to 46 million at the least. Abel and Cohen (2019): fewest from 1995 to 2000.
#[test]
#[ignore = "owner-side: reads the UN's migrant stocks and population prospects"]
fn the_migrants_of_1995_to_2000_read() {
    let Some(dir) = files() else { return };
    let (_, codes) = read_codes(&dir.join(ADMIN0)).unwrap();
    let m49 = codes.into_iter().map(|(code, m49)| (m49, code)).collect();
    let m = migrants::load(&Cache::fixture(&dir), &m49, 2000)
        .unwrap()
        .expect("the UN's two files");
    println!("{}", migrants::counts(&m.moves));
    let all = m.moves.all.values().sum::<f64>() / 1e6;
    assert!((55.0..90.0).contains(&all), "{all} million");
    let [least, back, between] = [m.moves.least, m.moves.back, m.moves.between].map(|x| x / 1e6);
    assert!(
        (28.0..50.0).contains(&least),
        "{least} million at the least"
    );
    assert!((0.2..0.37).contains(&(back / all)), "{back} million back");
    assert!(between / all < 0.12, "{between} million between others");
    let pair = |o: &str, d: &str| m.moves.all[&(o.to_owned(), d.to_owned())] / 1e6;
    let (to, from) = (pair("MEX", "USA"), pair("USA", "MEX"));
    println!("Mexico to the United States {to:.2} million, back {from:.2}");
    assert!(to > from && to > 1.0);
}

#[test]
#[ignore = "owner-side: reads the files of the public finances and the fuel taxes"]
fn the_finances_of_2000_read() {
    let Some(dir) = files() else { return };
    let cache = Cache::fixture(&dir);
    let mut thin = Vec::new();
    let mut count = |what: String, n: usize, least: usize| {
        println!("{what}: {n} economies");
        if n < least {
            thin.push(format!("{what}: {n} of at least {least}"));
        }
    };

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
            count(format!("{name} {code}"), series.len(), least);
        }
        count(format!("{name}, codes"), codes.len(), 1);
    }
    count("corporate rate".into(), f.corporate_rate.len(), 20);
    // the rates of RFC 0578 D2, 28 of the OECD and 8 of the European Commission
    count("VAT rate".into(), f.vat_rate.len(), 36);
    count("shadow economy".into(), f.shadow.len(), 50);
    count("military spending".into(), f.military.len(), 50);

    let f = fuels::load(&cache, &workspace_root(), 2000)
        .unwrap()
        .expect("every file of the fuel taxes");
    for (name, price) in ["petrol", "diesel"].iter().zip(&f.price) {
        count(format!("pump price of {name}"), price.len(), 50);
        let dearest = price.values().copied().fold(0.0, f64::max);
        assert!(
            dearest > 0.3 && dearest < 3.0,
            "{name}: {dearest} dollars a litre"
        );
    }
    count("fuel used".into(), f.used.len(), 50);
    assert!(thin.is_empty(), "too few economies: {thin:?}");
}
