//! Manufacturing by region from regional accounts, one reader per source, each to a table of regions by year (RFC 0689).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use flate2::read::MultiGzDecoder;

use super::err;

/// Values by region code and year, in the source's unit.
pub type ByRegion = BTreeMap<String, BTreeMap<i64, f64>>;

/// Eurostat's regional accounts, value added by NUTS 3 region (`nama_10r_3gva`).
pub const EUROSTAT: &str = "eurostat_nama_10r_3gva.tsv.gz";
/// The rows of [`EUROSTAT`] read: section C in million euro.
pub const EUROSTAT_ROWS: &[(&str, &str)] = &[("currency", "MIO_EUR"), ("nace_r2", "C")];
/// Eurostat's structural business statistics by NUTS 2 region (`sbs_r_nuts03`).
pub const SBS: &str = "eurostat_sbs_r_nuts03.tsv.gz";
/// The rows of [`SBS`] read: wages and salaries in section D of NACE Rev 1.1, the only regional figure for factories that
/// Belgium has before 2003.
pub const SBS_ROWS: &[(&str, &str)] = &[("nace_r1", "D"), ("indic_sb", "V13320")];
/// The US Bureau of Economic Analysis's GDP by state.
pub const BEA: &str = "bea_SAGDP.zip";
/// The Office for National Statistics's value added by industry and local authority.
pub const ONS: &str = "ons_gva_by_industry_by_local_authority_v1.csv";
/// Statistics Canada's GDP by industry and province, table 36-10-0402-01.
pub const STATCAN: &str = "statcan_36100402-eng.zip";
/// INEGI's scan that `config/inegi_manufacturing.tsv` was typed from.
pub const INEGI: &str = "inegi_textil_vestido_2005_cap1.pdf";

/// A Eurostat table (gzipped TSV): the rows whose dimensions hold `keep`, by their `geo`.
pub fn read_eurostat(path: &Path, keep: &[(&str, &str)]) -> Result<ByRegion, String> {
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
    let geo = at("geo")?;
    let keep = keep
        .iter()
        .map(|(name, value)| Ok((at(name)?, *value)))
        .collect::<Result<Vec<_>, String>>()?;
    let years: Vec<Option<i64>> = head.map(|y| y.trim().parse().ok()).collect();
    let mut found = ByRegion::new();
    for line in lines {
        let line = line.map_err(|e| err(path, e))?;
        let mut cells = line.split('\t');
        let key: Vec<&str> = cells.next().unwrap_or_default().split(',').collect();
        if key.len() != keys.len() || keep.iter().any(|(k, v)| key[*k] != *v) {
            continue;
        }
        let series = found.entry(key[geo].to_owned()).or_default();
        for (y, cell) in years.iter().zip(cells) {
            // a value may carry flags after a space; ":" is a missing one
            let number = cell.split_whitespace().next().unwrap_or(":");
            if let Some(y) = y
                && !number.starts_with(':')
            {
                series.insert(*y, parse(path, number)?);
            }
        }
    }
    Ok(found)
}

fn parse(path: &Path, number: &str) -> Result<f64, String> {
    number
        .parse()
        .map_err(|e| err(path, format!("{number}: {e}")))
}

/// The columns `names` of a CSV's header.
fn columns<const N: usize>(
    path: &Path,
    head: &csv::ByteRecord,
    names: [&str; N],
) -> Result<[usize; N], String> {
    let mut at = [0; N];
    for (slot, name) in at.iter_mut().zip(names) {
        *slot = head
            .iter()
            .position(|h| h.strip_prefix(b"\xef\xbb\xbf").unwrap_or(h) == name.as_bytes())
            .ok_or_else(|| err(path, format!("no column {name}")))?;
    }
    Ok(at)
}

fn cell(row: &csv::ByteRecord, k: usize) -> &str {
    let bytes = row.get(k).unwrap_or_default();
    std::str::from_utf8(bytes)
        .unwrap_or_default()
        .trim_matches([' ', '"'])
}

/// GDP by state (million current dollars), manufacturing (line 12 of table SAGDP2), by the state's FIPS code.
pub fn read_bea(path: &Path) -> Result<ByRegion, String> {
    let mut zip = zip::ZipArchive::new(File::open(path).map_err(|e| err(path, e))?)
        .map_err(|e| err(path, e))?;
    let name = zip
        .file_names()
        .filter_map(|n| Some(n.ok()?.into_owned()))
        .find(|n| n.starts_with("SAGDP2__ALL_AREAS") && n.ends_with(".csv"))
        .ok_or_else(|| err(path, "no table SAGDP2 of all areas"))?;
    let mut text = Vec::new();
    zip.by_name(&name)
        .map_err(|e| err(path, e))?
        .read_to_end(&mut text)
        .map_err(|e| err(path, e))?;
    let mut rows = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(&text[..]);
    let head = rows.byte_headers().map_err(|e| err(path, e))?.clone();
    let [fips, line] = columns(path, &head, ["GeoFIPS", "LineCode"])?;
    let years: Vec<(usize, i64)> = (0..head.len())
        .filter_map(|k| Some((k, cell(&head, k).parse().ok()?)))
        .collect();
    let mut found = ByRegion::new();
    for row in rows.byte_records() {
        let row = row.map_err(|e| err(path, e))?;
        if cell(&row, line) != "12" {
            continue;
        }
        let series = found.entry(cell(&row, fips).to_owned()).or_default();
        for &(k, y) in &years {
            // "(NA)" and "(D)" are missing values
            if let Ok(v) = cell(&row, k).parse() {
                series.insert(y, v);
            }
        }
    }
    Ok(found)
}

/// Value added by local authority (million pounds, current prices), section C, by the authority's code.
pub fn read_ons(path: &Path) -> Result<ByRegion, String> {
    let mut rows = csv::Reader::from_path(path).map_err(|e| err(path, e))?;
    let head = rows.byte_headers().map_err(|e| err(path, e))?.clone();
    let [value, year, region, industry, prices] = columns(
        path,
        &head,
        [
            "v4_1",
            "calendar-years",
            "administrative-geography",
            "sic-unofficial",
            "Prices",
        ],
    )?;
    let mut found = ByRegion::new();
    for row in rows.byte_records() {
        let row = row.map_err(|e| err(path, e))?;
        if cell(&row, industry) != "C" || cell(&row, prices) != "Current prices" {
            continue;
        }
        let y = cell(&row, year);
        let y: i64 = y.parse().map_err(|e| err(path, format!("{y}: {e}")))?;
        let v = cell(&row, value);
        if !v.is_empty() {
            found
                .entry(cell(&row, region).to_owned())
                .or_default()
                .insert(y, parse(path, v)?);
        }
    }
    Ok(found)
}

/// GDP by province (million dollars, current prices), NAICS 31 to 33, by the province's English name.
pub fn read_statcan(path: &Path) -> Result<ByRegion, String> {
    let mut zip = zip::ZipArchive::new(File::open(path).map_err(|e| err(path, e))?)
        .map_err(|e| err(path, e))?;
    let table = zip.by_name("36100402.csv").map_err(|e| err(path, e))?;
    let mut rows = csv::Reader::from_reader(BufReader::new(table));
    let head = rows.byte_headers().map_err(|e| err(path, e))?.clone();
    let [year, region, prices, industry, value] = columns(
        path,
        &head,
        [
            "REF_DATE",
            "GEO",
            "Prices",
            "North American Industry Classification System (NAICS)",
            "VALUE",
        ],
    )?;
    let mut found = ByRegion::new();
    for row in rows.byte_records() {
        let row = row.map_err(|e| err(path, e))?;
        let v = cell(&row, value);
        if cell(&row, industry) == "Manufacturing [31-33]"
            && cell(&row, prices) == "Current dollars"
            && !v.is_empty()
        {
            let y = cell(&row, year);
            let y: i64 = y.parse().map_err(|e| err(path, format!("{y}: {e}")))?;
            let series = found.entry(cell(&row, region).to_owned()).or_default();
            series.insert(y, parse(path, v)?);
        }
    }
    Ok(found)
}

/// The latest year from `year - window` to `year` in which every one of `regions` has a value (ADR 0812), and those values.
pub fn latest(
    table: &ByRegion,
    regions: &[&str],
    year: i64,
    window: i64,
) -> Option<(i64, BTreeMap<String, f64>)> {
    let value = |r: &str, y: i64| table.get(r)?.get(&y).copied();
    let found = (year - window..=year)
        .rev()
        .find(|&y| !regions.is_empty() && regions.iter().all(|r| value(r, y).is_some()))?;
    let values = regions
        .iter()
        .filter_map(|r| Some(((*r).to_owned(), value(r, found)?)))
        .collect();
    Some((found, values))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn eurostat_rows_and_the_latest_year_with_every_region() {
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
        let t = read_eurostat(&path, EUROSTAT_ROWS).unwrap();
        let (year, values) = latest(&t, &["HU110", "HU120"], 2000, 5).unwrap();
        assert_eq!(year, 2000);
        assert_eq!(values.values().copied().collect::<Vec<_>>(), [2.5, 4.0]);
        assert_eq!(latest(&t, &["LT011"], 2000, 5).unwrap().0, 1999);
        let later = latest(&t, &["BE100"], 2000, 5);
        assert_eq!(later, None, "a year after the origin fills nothing");
        assert_eq!(latest(&t, &["HU110", "XX"], 2000, 5), None);
    }

    #[test]
    fn states_and_local_authorities() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("SAGDP2__ALL_AREAS_1997_2025.csv", options)
            .unwrap();
        zip.write_all(
            b"\"GeoFIPS\",\"GeoName\",\"LineCode\",\"Description\",\"1999\",\"2000\"\n\
              \" \"\"01000\"\"\",\"Alabama\",12,\"  Manufacturing\",20,21.5\n\
              \" \"\"01000\"\"\",\"Alabama\",13,\"  Durable\",10,11\n\
              \" \"\"02000\"\"\",\"Alaska\",12,\"  Manufacturing\",(NA),3\n\
              \"Note: \xe9\"\n",
        )
        .unwrap();
        zip.finish().unwrap();
        let t = read_bea(&path).unwrap();
        assert_eq!(t["01000"][&2000], 21.5);
        assert_eq!(t["02000"].len(), 1);
        assert_eq!(t.len(), 2);

        let path = dir.path().join("t.csv");
        std::fs::write(
            &path,
            "v4_1,Data Marking,calendar-years,Time,administrative-geography,Geography,sic-unofficial,\
             UnofficialStandardIndustrialClassification,type-of-prices,Prices\n\
             93,,2000,2000,E07000213,S,C,C : Manufacturing,i,Chained volume measures index\n\
             12.5,,2000,2000,E07000213,S,C,C : Manufacturing,c,Current prices\n\
             99,,2000,2000,E07000213,S,total,Total,c,Current prices\n",
        )
        .unwrap();
        let t = read_ons(&path).unwrap();
        assert_eq!(t["E07000213"], BTreeMap::from([(2000, 12.5)]));

        let path = dir.path().join("c.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        zip.start_file("36100402.csv", options).unwrap();
        zip.write_all(
            b"\xef\xbb\xbf\"REF_DATE\",\"GEO\",\"DGUID\",\"Prices\",\"North American Industry Classification System (NAICS)\",\"UOM\",\"VALUE\"\n\
              \"2000\",\"Alberta\",\"x\",\"Current dollars\",\"Manufacturing [31-33]\",\"Dollars\",\"14581.8\"\n\
              \"2000\",\"Alberta\",\"x\",\"Chained (2017) dollars\",\"Manufacturing [31-33]\",\"Dollars\",\"1\"\n\
              \"2000\",\"Yukon\",\"x\",\"Current dollars\",\"Manufacturing [31-33]\",\"Dollars\",\"\"\n\
              \"2000\",\"Alberta\",\"x\",\"Current dollars\",\"Food manufacturing [311]\",\"Dollars\",\"2\"\n",
        )
        .unwrap();
        zip.finish().unwrap();
        let t = read_statcan(&path).unwrap();
        assert_eq!(t["Alberta"], BTreeMap::from([(2000, 14581.8)]));
        assert_eq!(t.len(), 1);
    }
}
