//! `calib_moves A B PACK`: where two calibrations of one map differ, by province and good: every row over 5% and the ten largest of
//! each column (#1529).
use std::collections::BTreeMap;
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

fn text(t: &[RecordBatch], name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for b in t {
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
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (old, new, pack) = (Path::new(&a[0]), Path::new(&a[1]), Path::new(&a[2]));
    let p = read(&pack.join("provinces.arrow"));
    let (id, name, country) = (text(&p, "id"), text(&p, "name"), text(&p, "country"));
    let goods = text(&read(&pack.join("econ_goods.arrow")), "name");
    for (table, columns) in [
        (
            "econ_calib",
            vec![
                "price", "a", "output", "sales", "coef_0", "coef_1", "coef_2", "coef_3", "stock_1",
                "stock_2",
            ],
        ),
        (
            "econ_calib_cells",
            vec![
                "price",
                "consumer_price",
                "lead",
                "demand_hh",
                "gamma",
                "demand_elasticity",
            ],
        ),
    ] {
        let (x, y) = (
            read(&old.join(format!("{table}.arrow"))),
            read(&new.join(format!("{table}.arrow"))),
        );
        let (prov, good) = (text(&x, "province"), text(&x, "good"));
        assert!(
            prov == text(&y, "province") && good == text(&y, "good"),
            "{table}: other rows"
        );
        for c in columns {
            // rows that hold a number above 0 on both sides, with the change in percent
            let (u, v) = (text(&x, c), text(&y, c));
            let mut moves: Vec<(f64, usize)> = Vec::new();
            for i in 0..u.len() {
                let (m, n): (f64, f64) = (
                    u[i].parse().unwrap_or(f64::NAN),
                    v[i].parse().unwrap_or(f64::NAN),
                );
                if m > 0.0 && n > 0.0 && m.is_finite() && n.is_finite() {
                    moves.push((100.0 * (n / m - 1.0), i));
                }
            }
            if moves.is_empty() {
                continue;
            }
            moves.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
            let q = |f: f64| moves[((moves.len() - 1) as f64 * f) as usize].0.abs();
            println!(
                "== {table}.{c}: {} rows; size of the change in %: half under {:.3}, 90% under {:.3}, 99% under {:.3}, 99.9% under {:.3}, largest {:.3}; above 1%: {}, above 5%: {}",
                moves.len(),
                q(0.5),
                q(0.9),
                q(0.99),
                q(0.999),
                q(1.0),
                moves.iter().filter(|m| m.0.abs() > 1.0).count(),
                moves.iter().filter(|m| m.0.abs() > 5.0).count()
            );
            let g = |i: usize| goods[good[i].parse::<usize>().unwrap()].as_str();
            for &(m, i) in moves
                .iter()
                .rev()
                .enumerate()
                .filter(|(k, m)| *k < 10 || m.0.abs() > 5.0)
                .map(|(_, m)| m)
            {
                let k: usize = prov[i].parse().unwrap();
                println!(
                    "   {m:+8.3}  {} {} ({}), {}: {} to {}",
                    id[k],
                    name[k],
                    country[k],
                    g(i),
                    u[i],
                    v[i]
                );
            }
            if c == "price" || c == "consumer_price" || c == "lead" {
                let mut by: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
                let mut land: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
                for &(m, i) in &moves {
                    by.entry(g(i)).or_default().push(m);
                    land.entry(country[prov[i].parse::<usize>().unwrap()].as_str())
                        .or_default()
                        .push(m);
                }
                for (g, v) in by {
                    let mean = v.iter().sum::<f64>() / v.len() as f64;
                    let top = v
                        .iter()
                        .fold(0.0f64, |a, b| if b.abs() > a.abs() { *b } else { a });
                    println!(
                        "   good {g}: mean {mean:+.3}, largest {top:+.3}, above 1%: {}",
                        v.iter().filter(|m| m.abs() > 1.0).count()
                    );
                }
                let mut land: Vec<(f64, &str, usize)> = land
                    .into_iter()
                    .map(|(c, v)| {
                        (
                            v.iter().sum::<f64>() / v.len() as f64,
                            c,
                            v.iter().filter(|m| m.abs() > 1.0).count(),
                        )
                    })
                    .collect();
                land.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
                let top: Vec<String> = land
                    .iter()
                    .take(15)
                    .map(|(m, c, n)| format!("{c} {m:+.2} ({n})"))
                    .collect();
                println!(
                    "   countries, mean change and rows above 1%: {}",
                    top.join(", ")
                );
            }
        }
    }
}
