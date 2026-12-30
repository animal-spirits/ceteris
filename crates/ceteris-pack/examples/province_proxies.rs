//! `province_proxies PACK CACHE OUT`: every province's value added by good and the proxies that could place its
//! manufacturing (provinces-all.tsv), and each country's oil and gas extraction (extraction.tsv), for the check of RFC 0689.
use std::fmt::Write;
use std::fs::File;
use std::path::Path;

use arrow_array::{Array, ArrayRef, RecordBatch};
use arrow_cast::{cast, display::array_value_to_string};
use arrow_ipc::reader::FileReader;
use arrow_schema::DataType;
use ceteris_pack::cache::Cache;
use ceteris_pack::econ::build::{ADMIN0, read_geography};
use ceteris_pack::econ::downscale::{GEM, load_proxies};
use ceteris_pack::econ::icio::{ICIO, extraction_va};
use ceteris_pack::raster::population::CellOwner;
use ceteris_pack::read::icio::aggregate;
use ceteris_pack::read::natural_earth::read_codes;
use ceteris_pack::read::people::load_observed;

fn text(p: &Path, names: &[String]) -> Vec<Vec<String>> {
    let f = File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let t: Vec<RecordBatch> = FileReader::try_new(f, None)
        .unwrap()
        .map(|b| b.unwrap())
        .collect();
    let column = |name: &String| {
        let mut out = Vec::new();
        for b in &t {
            let mut a: ArrayRef = b
                .column_by_name(name)
                .unwrap_or_else(|| panic!("no {name}"))
                .clone();
            if let DataType::Dictionary(_, v) = a.data_type().clone() {
                a = cast(&a, &v).unwrap();
            }
            out.extend((0..a.len()).map(|i| array_value_to_string(&a, i).unwrap()));
        }
        out
    };
    names.iter().map(column).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [pack, cache, out] = &args[..] else {
        panic!("PACK CACHE OUT")
    };
    let (pack, out, year) = (Path::new(pack), Path::new(out), 2000);
    // the files are the ones the pack was built from; this only measures, so it checks no pins
    let cache = Cache::fixture(cache);
    let admin0 = cache.open(ADMIN0).unwrap();
    let (iso, _) = read_codes(&admin0).unwrap();
    let obs = load_observed(&cache, &admin0, year).unwrap();
    let geo = read_geography(pack).unwrap();
    let n = geo.id.len();
    let mut owner = CellOwner::read(&pack.join("cells.arrow"), n).unwrap();
    let mut names = vec!["population".to_owned(), "va_level_3".to_owned()];
    names.extend((0..10).map(|g| format!("va_{g}")));
    let econ = text(&pack.join("econ_provinces.arrow"), &names);
    let name = text(&pack.join("provinces.arrow"), &["name".to_owned()]).remove(0);
    let population: Vec<f64> = econ[0].iter().map(|x| x.parse().unwrap()).collect();
    let gem = cache
        .open_together(&GEM)
        .unwrap()
        .map(|p| (p[0].clone(), p[1].clone()));
    let (p, _) = load_proxies(
        &cache,
        &geo,
        &mut owner,
        &population,
        &obs.population,
        &iso,
        gem,
        year,
    )
    .unwrap();

    let mut t = format!(
        "country\tid\tname\t{}\tgrid\tdose\tdose_rest\n",
        names.join("\t")
    );
    for i in 0..n {
        let c = &geo.country[i];
        write!(t, "{c}\t{}\t{}", geo.id[i], name[i]).unwrap();
        for column in &econ {
            write!(t, "\t{}", column[i]).unwrap();
        }
        let of = |v: &Option<Vec<f64>>| v.as_ref().map_or(String::new(), |v| v[i].to_string());
        writeln!(
            t,
            "\t{}\t{}\t{}",
            of(&p.gdp),
            of(&p.dose),
            p.dose_rest.get(c).copied().unwrap_or(0.0)
        )
        .unwrap();
    }
    std::fs::write(out.join("provinces-all.tsv"), t).unwrap();
    let mut t = "country\textraction\tcoal_share\n".to_owned();
    for (c, x) in aggregate(&cache.open(ICIO).unwrap(), year).unwrap() {
        writeln!(t, "{c}\t{}\t{}", extraction_va(&x), x.coal_share).unwrap();
    }
    std::fs::write(out.join("extraction.tsv"), t).unwrap();
}
