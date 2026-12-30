//! Value added of manufacturing (ISIC Rev 4 section C) by region from national and regional accounts (#1974).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use flate2::read::MultiGzDecoder;

use super::err;

/// Section C of one country's regions in one year.
#[derive(Debug, Clone, PartialEq)]
pub struct Factories {
    /// The latest year up to the origin in which every region asked for has a value.
    pub year: i64,
    /// Value added by region code, in the source's unit.
    pub values: BTreeMap<String, f64>,
}

/// Eurostat's `nama_10r_3gva` (gzipped TSV): section C in million euro of `regions`, one country's NUTS codes, in the
/// latest year from `year - window` to `year` that has them all (ADR 0812). None where no year has.
pub fn read_eurostat(
    path: &Path,
    regions: &BTreeMap<String, Vec<String>>,
    year: i64,
    window: i64,
) -> Result<BTreeMap<String, Factories>, String> {
    let file = BufReader::new(File::open(path).map_err(|e| err(path, e))?);
    let mut lines = BufReader::new(MultiGzDecoder::new(file)).lines();
    let head = lines
        .next()
        .ok_or_else(|| err(path, "empty"))?
        .map_err(|e| err(path, e))?;
    let mut head = head.split('\t');
    let keys: Vec<&str> = head
        .next()
        .and_then(|k| k.split('\\').next())
        .unwrap_or_default()
        .split(',')
        .collect();
    let at = |name: &str| {
        keys.iter()
            .position(|k| *k == name)
            .ok_or_else(|| err(path, format!("no dimension {name}")))
    };
    let (unit, nace, geo) = (at("currency")?, at("nace_r2")?, at("geo")?);
    let years: Vec<Option<i64>> = head.map(|y| y.trim().parse().ok()).collect();
    let mut found: BTreeMap<String, BTreeMap<i64, f64>> = BTreeMap::new();
    for line in lines {
        let line = line.map_err(|e| err(path, e))?;
        let mut cells = line.split('\t');
        let key: Vec<&str> = cells.next().unwrap_or_default().split(',').collect();
        if key.len() != keys.len() || key[unit] != "MIO_EUR" || key[nace] != "C" {
            continue;
        }
        let series = found.entry(key[geo].to_owned()).or_default();
        for (y, cell) in years.iter().zip(cells) {
            // a value may carry flags after a space; ":" is a missing one
            let number = cell.split_whitespace().next().unwrap_or(":");
            if let Some(y) = y
                && !number.starts_with(':')
            {
                series.insert(
                    *y,
                    number
                        .parse()
                        .map_err(|e| err(path, format!("{number}: {e}")))?,
                );
            }
        }
    }
    Ok(regions
        .iter()
        .filter_map(|(country, codes)| {
            let value = |c: &String, y: i64| found.get(c)?.get(&y).copied();
            let year = (year - window..=year)
                .rev()
                .find(|&y| !codes.is_empty() && codes.iter().all(|c| value(c, y).is_some()))?;
            let values = codes
                .iter()
                .filter_map(|c| Some((c.clone(), value(c, year)?)))
                .collect();
            Some((country.clone(), Factories { year, values }))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn the_latest_year_with_every_region_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.tsv.gz");
        let mut gz = flate2::write::GzEncoder::new(
            File::create(&path).unwrap(),
            flate2::Compression::fast(),
        );
        gz.write_all(
            b"freq,currency,nace_r2,geo\\TIME_PERIOD\t1999 \t2000 \t2001 \n\
              A,MIO_EUR,C,HU110\t1 \t2.5 b\t9 \n\
              A,MIO_EUR,C,HU120\t3 \t4 \t9 \n\
              A,MIO_EUR,F,HU110\t7 \t7 \t7 \n\
              A,MIO_NAC,C,HU110\t8 \t8 \t8 \n\
              A,MIO_EUR,C,LT011\t5 \t: \t9 \n\
              A,MIO_EUR,C,BE100\t: \t: \t9 \n",
        )
        .unwrap();
        gz.finish().unwrap();
        let regions: BTreeMap<String, Vec<String>> = [
            ("HUN", vec!["HU110", "HU120"]),
            ("LTU", vec!["LT011"]),
            ("BEL", vec!["BE100"]),
        ]
        .into_iter()
        .map(|(c, r)| (c.to_owned(), r.into_iter().map(str::to_owned).collect()))
        .collect();
        let got = read_eurostat(&path, &regions, 2000, 5).unwrap();
        assert_eq!(got["HUN"].year, 2000);
        assert_eq!(
            got["HUN"].values.values().copied().collect::<Vec<_>>(),
            [2.5, 4.0]
        );
        assert_eq!((got["LTU"].year, got["LTU"].values["LT011"]), (1999, 5.0));
        assert!(
            !got.contains_key("BEL"),
            "a year after the origin fills nothing"
        );
    }
}
