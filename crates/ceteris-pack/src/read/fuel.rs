//! Road fuels: pump prices from the World Development Indicators' archive (`wdi`, GTZ's survey)
//! and yearly use from the EIA's international bulk file (`eia`).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

use super::{WINDOW, eia, err, latest_year, with_member};

/// Gasoline and diesel.
pub const FUELS: usize = 2;

/// Litres in a thousand barrels.
const LITRES: f64 = 158_987.294_928;

/// One series of one release of the archive, the World Bank API's `sources/57` answer: values by
/// economy (ISO 3166 alpha-3), those without one left out.
pub fn read_archive(path: &Path, series: &str) -> Result<BTreeMap<String, f64>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| err(path, e))?;
    let body: Value = serde_json::from_str(&text).map_err(|e| err(path, e))?;
    // the source is an object, or a list of one
    let source = &body["source"];
    let source = source.get(0).unwrap_or(source);
    let rows = source["data"]
        .as_array()
        .ok_or_else(|| err(path, "no source.data"))?;
    if body["pages"].as_u64().is_some_and(|n| n > 1) {
        return Err(err(path, "more than one page"));
    }
    let mut out = BTreeMap::new();
    for row in rows {
        let of = |concept: &str| {
            let v = row["variable"].as_array()?;
            v.iter().find(|x| x["concept"] == concept)?["id"].as_str()
        };
        if of("Series") != Some(series) {
            return Err(err(path, format_args!("a row that is not {series}: {row}")));
        }
        if let (Some(code), Some(v)) = (of("Country"), row["value"].as_f64()) {
            out.insert(code.to_owned(), v);
        }
    }
    Ok(out)
}

/// Litres of motor gasoline and of distillate fuel oil each country used in the latest year within
/// five years before `year` (ADR 0812), by the EIA's code.
pub fn read_use(path: &Path, year: i64) -> Result<BTreeMap<String, [f64; FUELS]>, String> {
    let days = if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
        366.0
    } else {
        365.0
    };
    with_member(
        path,
        |n| n.ends_with("INTL.txt"),
        |r| {
            let mut out: BTreeMap<String, [f64; FUELS]> = BTreeMap::new();
            for line in BufReader::new(r).lines() {
                let line = line.map_err(|e| err(path, e))?;
                if !line.contains("-TBPD.A\"") {
                    continue;
                }
                let row: Value = serde_json::from_str(&line).map_err(|e| err(path, e))?;
                let Some(id) = row["series_id"].as_str() else {
                    continue;
                };
                let parts: Vec<&str> = id.strip_prefix("INTL.").unwrap_or(id).split('-').collect();
                let fuel = match parts[..] {
                    ["62", "2", _, "TBPD.A"] => 0,
                    ["65", "2", _, "TBPD.A"] => 1,
                    _ => continue,
                };
                if parts[2].len() != 3 || eia::WORLD.contains(&parts[2]) {
                    continue;
                }
                if let Some(v) = latest_year(&eia::points(&row), year, WINDOW) {
                    out.entry(parts[2].to_owned()).or_default()[fuel] = v * LITRES * days;
                }
            }
            Ok(out)
        },
    )
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn the_archive_gives_each_economys_value_of_one_series() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prices.json");
        let row = |code: &str, value: &str| {
            format!(
                r#"{{"variable":[{{"concept":"Country","id":"{code}"}},
                {{"concept":"Series","id":"EP.PMP.SGAS.CD"}},{{"concept":"Time","id":"YR2000"}}],
                "value":{value}}}"#
            )
        };
        let body = |pages: u32| {
            let rows = [row("DEU", "0.91"), row("AFG", "null"), row("IRN", "0.05")];
            let rows = rows.join(",");
            format!(r#"{{"page":1,"pages":{pages},"source":{{"id":"57","data":[{rows}]}}}}"#)
        };
        std::fs::write(&path, body(1)).unwrap();
        let got = read_archive(&path, "EP.PMP.SGAS.CD").unwrap();
        assert_eq!(
            got,
            BTreeMap::from([("DEU".into(), 0.91), ("IRN".into(), 0.05)])
        );
        assert!(
            read_archive(&path, "EP.PMP.DESL.CD")
                .unwrap_err()
                .contains("not EP.PMP.DESL.CD")
        );
        std::fs::write(&path, body(2)).unwrap();
        assert!(
            read_archive(&path, "EP.PMP.SGAS.CD")
                .unwrap_err()
                .contains("more than one page")
        );
    }

    #[test]
    fn use_is_litres_of_the_two_fuels_in_the_origin_year() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("INTL.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file("INTL.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        for (id, v) in [
            ("62-2-DEU-TBPD.A", 10.0),
            ("65-2-DEU-TBPD.A", 20.0),
            ("65-2-IRN-TBPD.A", 3.0),
            // production, another product, a world row and another unit
            ("62-1-DEU-TBPD.A", 7.0),
            ("63-2-DEU-TBPD.A", 7.0),
            ("62-2-WLD-TBPD.A", 7.0),
            ("62-2-DEU-MT.A", 7.0),
        ] {
            writeln!(
                zip,
                r#"{{"series_id":"INTL.{id}","data":[["2001",99.0],["2000",{v}]]}}"#
            )
            .unwrap();
        }
        zip.finish().unwrap();
        let litres = |v: f64| v * LITRES * 366.0;
        assert_eq!(
            read_use(&path, 2000).unwrap(),
            BTreeMap::from([
                ("DEU".into(), [litres(10.0), litres(20.0)]),
                ("IRN".into(), [0.0, litres(3.0)]),
            ])
        );
    }
}
