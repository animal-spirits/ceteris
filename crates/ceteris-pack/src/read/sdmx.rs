//! SDMX-CSV files of the OECD (`format=csvfile` and `csvfilewithlabels`) and Eurostat
//! (`format=SDMX-CSV`): one row per observation, a column per dimension, then `TIME_PERIOD`,
//! `OBS_VALUE` and the attributes, all found by name.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use csv::StringRecord;

use super::{ByYear, Csv, cell, err, float, int};

/// The annual series of the rows whose columns `keep` hold the given values, by the code in
/// column `key` and then the area in column `area`. A value is its `OBS_VALUE` times ten to its
/// `UNIT_MULT`; a row without a value is left out.
///
/// # Errors
///
/// A missing column, a year or value that is not a number, and two rows for one code, area and
/// year, which mean that a dimension the caller did not fix varies.
pub fn read(
    path: &Path,
    (key, area): (&str, &str),
    keep: &[(&str, &str)],
) -> Result<BTreeMap<String, BTreeMap<String, ByYear>>, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    let mut csv = Csv::new(BufReader::new(file), path)?;
    let [key, area, time, value] =
        [key, area, "TIME_PERIOD", "OBS_VALUE"].map(|name| csv.col(name));
    let (key, area, time, value) = (key?, area?, time?, value?);
    let multiplier = csv.col("UNIT_MULT").ok();
    let keep: Vec<(usize, &str)> = keep
        .iter()
        .map(|(name, code)| Ok((csv.col(name)?, *code)))
        .collect::<Result<_, String>>()?;
    let origin = path.display().to_string();
    let mut out: BTreeMap<String, BTreeMap<String, ByYear>> = BTreeMap::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        let v = cell(&row, value);
        if v.is_empty() || keep.iter().any(|&(i, code)| cell(&row, i) != code) {
            continue;
        }
        let power = match multiplier.map(|i| cell(&row, i)) {
            None | Some("") => 0,
            Some(p) => int(p, &origin)?,
        };
        let year = int(cell(&row, time), &origin)?;
        let x = float(v, &origin)? * libm::pow(10.0, power as f64);
        let (k, a) = (cell(&row, key), cell(&row, area));
        let series = out.entry(k.to_owned()).or_default();
        if series
            .entry(a.to_owned())
            .or_default()
            .insert(year, x)
            .is_some()
        {
            return Err(err(
                path,
                format_args!("two values of {k} for {a} in {year}"),
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> tempfile::NamedTempFile {
        let f = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(f.path(), text).unwrap();
        f
    }

    #[test]
    fn rows_are_kept_by_dimension_and_scaled() {
        let f = file(
            "STRUCTURE,REF_AREA,SECTOR,EXPENDITURE,TIME_PERIOD,OBS_VALUE,OBS_STATUS,UNIT_MULT\n\
             DATAFLOW,AUS,S13,GF07,2000,31.5,A,6\n\
             DATAFLOW,AUS,S1311,GF07,2000,20,A,6\n\
             DATAFLOW,AUS,S13,GF09,1999,,M,6\n\
             DATAFLOW,NOR,S13,GF07,2000,2,A,\n",
        );
        let t = read(f.path(), ("EXPENDITURE", "REF_AREA"), &[("SECTOR", "S13")]).unwrap();
        assert_eq!(t.keys().collect::<Vec<_>>(), ["GF07"]);
        assert_eq!(t["GF07"]["AUS"], ByYear::from([(2000, 31.5e6)]));
        assert_eq!(t["GF07"]["NOR"], ByYear::from([(2000, 2.0)]));
        // a dimension left open has two values for one year
        let e = read(f.path(), ("EXPENDITURE", "REF_AREA"), &[]).unwrap_err();
        assert!(e.contains("two values of GF07 for AUS in 2000"), "{e}");
        let e = read(f.path(), ("NA_ITEM", "REF_AREA"), &[]).unwrap_err();
        assert!(e.contains("no column NA_ITEM"), "{e}");
    }

    #[test]
    fn eurostat_columns_read_the_same_way() {
        let f = file(
            "DATAFLOW,LAST UPDATE,freq,unit,sector,cofog99,na_item,geo,TIME_PERIOD,OBS_VALUE,OBS_FLAG\n\
             ESTAT:GOV_10A_EXP(1.0),10/08/26 23:00:00,A,MIO_NAC,S13,GF1002,TE,EL,2000,12.5,p\n",
        );
        let t = read(f.path(), ("cofog99", "geo"), &[("unit", "MIO_NAC")]).unwrap();
        assert_eq!(t["GF1002"]["EL"], ByYear::from([(2000, 12.5)]));
    }
}
