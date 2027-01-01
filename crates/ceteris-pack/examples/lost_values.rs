//! `lost_values BASE NEW`: the countries that lose a value between two packs, by table and column (#1529).
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::Path;

use arrow_array::{Array, ArrayRef, RecordBatch};
use arrow_cast::{cast, display::array_value_to_string};
use arrow_ipc::reader::FileReader;
use arrow_schema::DataType;

fn read(p: &Path) -> Vec<RecordBatch> {
    let f = File::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    FileReader::try_new(f, None)
        .unwrap()
        .map(|b| b.unwrap())
        .collect()
}

/// A column as text, `None` where it is null or no number.
fn text(t: &[RecordBatch], name: &str) -> Option<Vec<Option<String>>> {
    let mut out = Vec::new();
    for b in t {
        let mut a: ArrayRef = b.column_by_name(name)?.clone();
        if let DataType::Dictionary(_, v) = a.data_type().clone() {
            a = cast(&a, &v).unwrap();
        }
        for i in 0..a.len() {
            let v = (!a.is_null(i)).then(|| array_value_to_string(&a, i).unwrap());
            out.push(v.filter(|s| s != "NaN"));
        }
    }
    Some(out)
}

/// Of one table and country: values that are there, flags that say imputed, and the source named.
type Cells = BTreeMap<(String, String), (usize, usize, BTreeSet<String>)>;

fn cells(dir: &Path) -> BTreeMap<String, Cells> {
    let codes = text(&read(&dir.join("countries.arrow")), "code").unwrap();
    let home = text(&read(&dir.join("provinces.arrow")), "country").unwrap();
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let mut all = BTreeMap::new();
    for f in files {
        let name = f.file_stem().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("econ_") || name.starts_with("econ_calib") {
            continue;
        }
        let t = read(&f);
        let Some(first) = t.first() else { continue };
        let rows: usize = t.iter().map(|b| b.num_rows()).sum();
        let index = |v: &[Option<String>], of: &[Option<String>]| -> Vec<Option<String>> {
            v.iter()
                .map(|x| {
                    let x = x.as_ref()?;
                    x.parse::<usize>()
                        .map_or(Some(x.clone()), |i| of.get(i).cloned().flatten())
                })
                .collect()
        };
        let who = if name == "econ_provinces" && rows == home.len() {
            home.clone()
        } else if let Some(c) = ["code", "country", "importer", "currency"]
            .iter()
            .find_map(|c| text(&t, c))
        {
            index(&c, &codes)
        } else if let Some(p) = text(&t, "province") {
            index(&p, &home)
        } else {
            println!("{name}: no country column, left out");
            continue;
        };
        let out: &mut Cells = all.entry(name).or_default();
        for field in first.schema().fields() {
            let c = field.name();
            for (w, v) in who.iter().zip(text(&t, c).unwrap()) {
                let e = out
                    .entry((c.clone(), w.clone().unwrap_or_else(|| "?".into())))
                    .or_default();
                let Some(v) = v else { continue };
                e.0 += 1;
                e.1 += usize::from(c.contains("imputed") && v == "true");
                if c.contains("source") || c == "donor" {
                    e.2.insert(v);
                }
            }
        }
    }
    all
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (base, new) = (cells(Path::new(&a[0])), cells(Path::new(&a[1])));
    let mut lines: BTreeMap<(String, String, String), BTreeSet<String>> = BTreeMap::new();
    let mut losers = BTreeSet::new();
    for (t, b) in &base {
        let Some(n) = new.get(t) else {
            println!("{t}: the table is gone");
            continue;
        };
        for ((c, w), old) in b {
            let now = n.get(&(c.clone(), w.clone())).cloned().unwrap_or_default();
            let mut put = |what: String| {
                lines
                    .entry((t.clone(), c.clone(), what))
                    .or_default()
                    .insert(w.clone());
            };
            if now.0 < old.0 {
                put("value gone".into());
                losers.insert(w.clone());
            }
            if now.1 > old.1 {
                put("measured before, imputed now".into());
                losers.insert(w.clone());
            }
            if now.0 > 0 && old.2 != now.2 {
                let show = |s: &BTreeSet<String>| s.iter().cloned().collect::<Vec<_>>().join("+");
                put(format!("source {} now {}", show(&old.2), show(&now.2)));
            }
        }
    }
    for ((t, c, what), w) in &lines {
        println!(
            "{t}.{c}: {what}: {} ({})",
            w.iter().cloned().collect::<Vec<_>>().join(" "),
            w.len()
        );
    }
    println!(
        "{} countries lose a value: {}",
        losers.len(),
        losers.iter().cloned().collect::<Vec<_>>().join(" ")
    );
}
