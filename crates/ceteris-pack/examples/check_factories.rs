//! `check_factories PACK CACHE`: how far the pack's manufacturing by province is from the regional accounts it was placed by, for
//! each country: half the sum of the absolute differences of the shares, in percent. Exits 1 where one is over 1 (RFC 0689, D2).
use std::path::Path;

use arrow_array::cast::AsArray;
use arrow_array::types::Float64Type;
use arrow_ipc::reader::FileReader;
use ceteris_pack::cache::Cache;
use ceteris_pack::econ::build::read_geography;
use ceteris_pack::econ::downscale::base;
use ceteris_pack::econ::factories::{self, Group};

fn numbers(p: &Path, name: &str) -> Vec<f64> {
    let f = std::fs::File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let batches = FileReader::try_new(f, None).unwrap().map(|b| b.unwrap());
    let column =
        |b: arrow_array::RecordBatch| b[name].as_primitive::<Float64Type>().values().to_vec();
    batches.flat_map(column).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [pack, cache] = &args[..] else {
        panic!("PACK CACHE")
    };
    let geo = read_geography(Path::new(pack)).unwrap();
    let econ = Path::new(pack).join("econ_provinces.arrow");
    let people = numbers(&econ, "population");
    let accounts =
        factories::load(&Cache::fixture(cache), &geo.id, &geo.country, &people, 2000).unwrap();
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
    std::process::exit(i32::from(worst > 1.0));
}
