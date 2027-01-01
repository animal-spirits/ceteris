//! `check_factories PACK CACHE [OLD]`: how far the pack's manufacturing by province is from the regional accounts it was placed by, for
//! each country: half the sum of the absolute differences of the shares, in percent. Exits 1 where one is over 1 (RFC 0690, D2).
//! Where DOSE places them it lists each province whose region has under half or over twice the people of what the region stands on:
//! a region that stands on one of its towns shows up there. With OLD, an earlier pack of the same provinces, it lists the part of each
//! country's factories that moved to another province.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float64Type, UInt8Type};
use arrow_array::{ArrowPrimitiveType, RecordBatch};
use arrow_ipc::reader::FileReader;
use ceteris_pack::cache::Cache;
use ceteris_pack::econ::build::read_geography;
use ceteris_pack::econ::downscale::{Level, base, match_dose};
use ceteris_pack::econ::factories::{self, Group};
use ceteris_pack::read::WINDOW;
use ceteris_pack::read::downscale::{DOSE, read_dose};
use ceteris_pack::read::natural_earth::{ADMIN0, ADMIN1, province_names, read_codes};

fn column<T: ArrowPrimitiveType>(p: &Path, name: &str) -> Vec<T::Native> {
    let f = std::fs::File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let batches = FileReader::try_new(f, None).unwrap().map(|b| b.unwrap());
    let column = |b: RecordBatch| b[name].as_primitive::<T>().values().to_vec();
    batches.flat_map(column).collect()
}

fn numbers(p: &Path, name: &str) -> Vec<f64> {
    column::<Float64Type>(p, name)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [pack, cache, old @ ..] = &args[..] else {
        panic!("PACK CACHE [OLD]")
    };
    let geo = read_geography(Path::new(pack)).unwrap();
    let econ = Path::new(pack).join("econ_provinces.arrow");
    let people = numbers(&econ, "population");
    let cache = Cache::fixture(cache);
    let accounts = factories::load(&cache, &geo.id, &geo.country, &people, 2000).unwrap();
    let table = factories::table().unwrap();
    let mut worst: f64 = 0.0;
    for good in 3..7 {
        let va = numbers(&econ, &format!("va_{good}"));
        for (c, (source, year)) in &accounts.source {
            let groups = &table[c].iter().find(|(s, _)| s == source).unwrap().1;
            // over the groups of provinces that a source's regions make up
            let sum = |of: &[f64], g: &Group| {
                let inside = |i: &usize| {
                    let id = geo.id[*i].as_str();
                    g.provinces.iter().any(|p| p == id || p == base(id))
                };
                (0..geo.id.len()).filter(inside).map(|i| of[i]).sum::<f64>()
            };
            let rows: Vec<(f64, f64)> = groups
                .iter()
                .map(|g| (sum(&va, g), sum(&accounts.value, g)))
                .collect();
            let (x, y) = rows.iter().fold((0.0, 0.0), |s, r| (s.0 + r.0, s.1 + r.1));
            let error = 50.0 * rows.iter().map(|r| (r.0 / x - r.1 / y).abs()).sum::<f64>();
            worst = worst.max(error);
            if good == 3 {
                println!("{c} {source} {year}: {} groups, {error:.4}%", rows.len());
            }
        }
    }
    println!("worst of goods 3 to 6: {worst:.4}%");

    // DOSE's people a person of the provinces that each of its regions stands on; read_dose gives a column times the people
    let mut dose = read_dose(
        &cache.open(DOSE).unwrap(),
        "pop",
        &BTreeMap::new(),
        2000,
        WINDOW,
    )
    .unwrap();
    for (_, v) in dose.values_mut().flat_map(|d| &mut d.values) {
        *v = v.sqrt();
    }
    let names = province_names(&cache.open(ADMIN1).unwrap()).unwrap();
    let groups = factories::dose_groups().unwrap();
    let (iso, _) = read_codes(&cache.open(ADMIN0).unwrap()).unwrap();
    let (counted, _) = match_dose(&dose, &geo.id, &geo.country, &names, &people, &iso, &groups);
    let va = numbers(&econ, "va_3");
    let level = column::<UInt8Type>(&econ, "va_level_3");
    let of = |x: &[f64], c: &str| -> f64 {
        (0..x.len())
            .filter(|&i| geo.country[i] == c)
            .map(|i| x[i])
            .sum()
    };
    let mut named = BTreeSet::new();
    let mut odd = Vec::new();
    for i in 0..geo.id.len() {
        let ratio = counted.value[i] / people[i];
        let by_dose = level[i] == Level::Dose as u8 || level[i] == Level::DoseOutput as u8;
        if by_dose
            && !(0.5..=2.0).contains(&ratio)
            && !ratio.is_nan()
            && named.insert(base(&geo.id[i]))
        {
            let c = &geo.country[i];
            let share = |x: &[f64]| 100.0 * x[i] / of(x, c);
            odd.push((
                share(&va) - share(&people),
                i,
                ratio,
                share(&va),
                share(&people),
            ));
        }
    }
    odd.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "{} provinces placed by DOSE with under half or over twice their region's people:",
        odd.len()
    );
    for (_, i, ratio, made, live) in odd {
        println!(
            "  {} {}: {made:.1}% of the country's factories, {live:.1}% of its people, DOSE counts {ratio:.2} times these",
            geo.id[i],
            names[base(&geo.id[i])][0]
        );
    }
    if let [old] = old {
        let before = Path::new(old).join("econ_provinces.arrow");
        let lands: BTreeSet<&String> = geo.country.iter().collect();
        for good in 3..7 {
            let (x, y) = (
                numbers(&before, &format!("va_{good}")),
                numbers(&econ, &format!("va_{good}")),
            );
            assert_eq!(x.len(), y.len(), "OLD has other provinces");
            let part = |c: &&String| {
                let (a, b) = (of(&x, c), of(&y, c));
                let here = (0..x.len()).filter(|&i| geo.country[i] == **c);
                let sum: f64 = here.map(|i| (x[i] / a - y[i] / b).abs()).sum();
                (50.0 * sum > 1e-9 || (a - b).abs() > 1e-9 * a)
                    .then(|| format!("{c} {:.1}% (total {:+.1e})", 50.0 * sum, b / a - 1.0))
            };
            let parts: Vec<String> = lands.iter().filter_map(part).collect();
            println!("moved since OLD, good {good}: {}", parts.join(", "));
        }
    }
    std::process::exit(i32::from(worst > 1.0));
}
