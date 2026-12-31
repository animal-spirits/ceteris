//! Three fiscal sources with layouts of their own: the World Bank's Cross-Country Database of Fiscal
//! Space (`wb-fiscal-space`), the Global Military Spending Dataset (`gmsd`) and the shadow-economy tables of Schneider, Buehn and Montenegro
//! (2010) (`wb-shadow-2010`).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use csv::StringRecord;

use super::xlsx::{self, Cell};
use super::{ByYear, Csv, cell, err, float, int};

/// Sheet `series` of the fiscal space workbook, percent of GDP, by economy code and year: `ggdy`
/// general government gross debt, `pby` its primary balance, `fby` its fiscal balance.
pub fn read_fiscal_space(path: &Path, series: &str) -> Result<BTreeMap<String, ByYear>, String> {
    let mut out = BTreeMap::new();
    for row in xlsx::sheet(path, series)? {
        let code = row
            .get("Country Code")
            .and_then(Cell::text)
            .ok_or_else(|| err(path, format_args!("{series}: a row without a Country Code")))?;
        let years: ByYear = row
            .iter()
            .filter_map(|(name, c)| {
                // a year column is headed 2000 as a number or as text
                let year = name
                    .strip_suffix(".0")
                    .unwrap_or(name)
                    .parse::<i64>()
                    .ok()?;
                Some((year, c.to_number()?))
            })
            .collect();
        if out.insert(code.to_owned(), years).is_some() {
            return Err(err(path, format_args!("{series}: two rows for {code}")));
        }
    }
    if out.values().all(ByYear::is_empty) {
        return Err(err(path, format_args!("{series}: no year columns")));
    }
    Ok(out)
}

/// The value column of the military spending file, as Our World in Data names it.
const BURDEN: &str = "Military expenditure (% of GDP)";

/// Military spending in percent of GDP by economy code and year, from the Global Military Spending
/// Dataset as Our World in Data exports it: `Entity`, `Code`, `Year`, the value, and columns about the entity.
pub fn read_military(path: &Path) -> Result<BTreeMap<String, ByYear>, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    let mut csv = Csv::new(BufReader::new(file), path)?;
    let (code_at, year_at, value_at) = (csv.col("Code")?, csv.col("Year")?, csv.col(BURDEN)?);
    let origin = path.display().to_string();
    let mut out: BTreeMap<String, ByYear> = BTreeMap::new();
    let mut row = StringRecord::new();
    while csv.next(&mut row)? {
        // continents and other aggregates have no code
        let (code, v) = (cell(&row, code_at), cell(&row, value_at));
        if code.is_empty() || v.is_empty() {
            continue;
        }
        let year = int(cell(&row, year_at), &origin)?;
        let of = out.entry(code.to_owned()).or_default();
        if of.insert(year, float(v, &origin)?).is_some() {
            return Err(err(path, format_args!("two values for {code} in {year}")));
        }
    }
    Ok(out)
}

/// The four tables that cover the paper's economies, with their last year (ADR 0902). A developing
/// economy in both of the first two takes the first, whose model also has the direct tax share.
const TABLES: [(&str, i64); 4] = [
    ("Table 3.3.1", 2006),
    ("Table 3.3.2", 2006),
    ("Table 3.3.3", 2007),
    ("Table 3.3.4", 2007),
];
const FIRST: i64 = 1999;

/// The economies a title counts, "Table 3.3.3 Ranking of 21 Transition Countries …".
fn ranked(title: &str) -> Option<usize> {
    let (_, rest) = title.split_once("Ranking of ")?;
    rest.split_whitespace().next()?.parse().ok()
}

/// The number, the name and the `n` values of a row, `-` where one is missing. A long name is broken over lines with the
/// number on a line of its own, "Kyrgyz", "15", "Republic 41.4 …": `before` are the two lines above.
fn shadow_row<'a>(
    line: &'a str,
    before: [&str; 2],
    n: usize,
) -> Option<(usize, String, Vec<&'a str>)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (name, values) = words.split_at(words.len().checked_sub(n)?);
    let is_value = |w: &&str| *w == "-" || w.parse::<f64>().is_ok();
    if !values.iter().all(is_value) {
        return None;
    }
    let (first, rest) = name.split_first()?;
    let (number, name) = match first.parse() {
        Ok(number) if !rest.is_empty() => (number, rest.join(" ")),
        Ok(_) => return None,
        Err(_) => (
            before[1].parse().ok()?,
            format!("{} {}", before[0], name.join(" ")),
        ),
    };
    Some((number, name, values.to_vec()))
}

/// The paper's shadow economy as a share of official GDP, by its own economy names and year,
/// from the text of Tables 3.3.1 to 3.3.4. A row is a number, a name, a value or `-` for each
/// year, and the average, which each row must match to the printing. The rows of a table must be numbered from 1 to the count
/// in its title. The text was taken out of a PDF and is in Windows-1252, where every byte is a character, with its dashes and
/// apostrophes.
pub fn read_shadow(text: &[u8], origin: &str) -> Result<BTreeMap<String, ByYear>, String> {
    let (text, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(text);
    let text = text.replace('–', "-").replace('’', "'");
    let mut out: BTreeMap<String, ByYear> = BTreeMap::new();
    let mut table: Option<usize> = None;
    let mut counts = [(0, 0); TABLES.len()];
    let mut before = [""; 2];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with("Table ") {
            table = TABLES.iter().position(|(t, _)| {
                line.strip_prefix(t)
                    .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
            });
            if let Some(i) = table {
                match ranked(line) {
                    Some(n) => counts[i].1 = n,
                    None => table = None,
                }
            }
            continue;
        }
        let Some(i) = table else { continue };
        let last = TABLES[i].1;
        let years = usize::try_from(last - FIRST + 1).expect("a table has years");
        let row = shadow_row(line, before, years + 1);
        before = [before[1], line];
        let Some((number, name, values)) = row else {
            continue;
        };
        counts[i].0 += 1;
        if number != counts[i].0 {
            return Err(format!(
                "{origin}: {}: row {number}, {name}, where row {} should be",
                TABLES[i].0, counts[i].0
            ));
        }
        let row: ByYear = (FIRST..=last)
            .zip(&values)
            .filter(|(_, v)| **v != "-")
            .map(|(y, v)| Ok((y, float(v, origin)?)))
            .collect::<Result<_, String>>()?;
        let average = float(values[years], origin)?;
        let mean = row.values().sum::<f64>() / row.len() as f64;
        // each value and the average are printed to 0.1
        if (mean - average).abs() > 0.1 + 1e-9 {
            return Err(format!(
                "{origin}: {name} averages {mean:.2}, printed {average}"
            ));
        }
        let share = row.into_iter().map(|(y, v)| (y, v / 100.0)).collect();
        out.entry(name).or_insert(share);
    }
    for ((name, _), (rows, titled)) in TABLES.iter().zip(counts) {
        if rows == 0 || rows != titled {
            return Err(format!(
                "{origin}: {name} has {rows} rows, its title says {titled}"
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The breaks inside Table 3.3.3 are those of the real text, whose reader once dropped both countries.
    const TEXT: &str = "\
Table 3.3.1. Ranking of 1 Developing Countries According to Size of the Shadow Economy
No. Country 1999 2000 2001 2002 2003 2004 2005 2006 Average
1 China 13.0 13.1 13.1 13.1 12.9 12.6 12.3 12.1 12.8
Time Average 33.0 33.1 33.0 33.0 32.8 32.5 32.2 31.8
Table 3.3.2. Ranking of 3 Developing Countries According to Size of the Shadow Economy
1 China 14.0 14.1 14.1 14.1 13.9 13.6 13.3 13.1 13.8
2 Bahrain 18.6 18.4 18.3 18.2 17.7 17.4 17.2 - 18.0
19
3 Bahamas, The 26.3 26.2 26.4 26.5 27.0 27.4 26.7 26.2 26.6
Table 3.3.3 Ranking of 3 Transition Countries According to Size of the Shadow Economy
1 Slovak Republic 18.9 18.9 18.8 18.6 18.3 18.1 17.6 17.2 16.8 18.1
Kyrgyz
 2
Republic 41.4 41.2 40.8 41.4 40.5 39.8 40.1 39.8 38.8 40.4
Russian
 3
Federation 47.0 46.1 45.3 44.5 43.6 43.0 42.4 41.7 40.6 43.8
Table 3.3.4. Ranking of 1 OECD Countries According to the Size of the Shadow Economy
1 United States 8.8 8.7 8.8 8.8 8.7 8.6 8.5 8.4 8.4 8.6
Table 3.3.5. Ranking of 120 Countries According to the Size of the Shadow Economy
9 China 99 99 99 99 99 99 99 99 99
";

    #[test]
    fn military_spending_is_read_by_code() {
        let f = tempfile::NamedTempFile::new().unwrap();
        // the export of 2026 has a text column after the value
        let text = "Entity,Code,Year,Military expenditure (% of GDP),World region according to OWID\n\
                    Africa,,2000,2.5,\nKenya,KEN,1999,1.5,\nKenya,KEN,2000,1.25,\nKenya,KEN,2023,,Africa\n";
        std::fs::write(f.path(), text).unwrap();
        let t = read_military(f.path()).unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t["KEN"], ByYear::from([(1999, 1.5), (2000, 1.25)]));
        std::fs::write(f.path(), text.replace("1999", "2000")).unwrap();
        let e = read_military(f.path()).unwrap_err();
        assert!(e.contains("two values for KEN in 2000"), "{e}");
        std::fs::write(f.path(), text.replace("(% of GDP)", "(US$)")).unwrap();
        let e = read_military(f.path()).unwrap_err();
        assert!(e.contains(BURDEN), "{e}");
    }

    #[test]
    fn shadow_rows_match_their_averages() {
        let t = read_shadow(TEXT.as_bytes(), "wps5356").unwrap();
        assert_eq!(t.len(), 7);
        assert!((t["Kyrgyz Republic"][&2000] - 0.412).abs() < 1e-12);
        assert!((t["Russian Federation"][&2007] - 0.406).abs() < 1e-12);
        assert!((t["China"][&2000] - 0.131).abs() < 1e-12);
        assert_eq!(t["Bahrain"].get(&2006), None);
        assert!((t["Bahamas, The"][&1999] - 0.263).abs() < 1e-12);
        assert!((t["United States"][&2007] - 0.084).abs() < 1e-12);
        let e =
            read_shadow(TEXT.replace("12.1 12.8", "12.1 14.8").as_bytes(), "wps5356").unwrap_err();
        assert!(e.contains("China averages"), "{e}");
        // a row too few, at the end, in the middle, or a whole table
        for (cut, by, says) in [
            (
                "Russian\n 3\nFederation",
                "Russian Federation",
                "Table 3.3.3 has 2 rows, its title says 3",
            ),
            (
                "Kyrgyz\n 2\n",
                "",
                "Table 3.3.3: row 3, Russian Federation, where row 2 should be",
            ),
            ("Table 3.3.4.", "Table 3.4.", "Table 3.3.4 has 0 rows"),
        ] {
            let e = read_shadow(TEXT.replace(cut, by).as_bytes(), "wps5356").unwrap_err();
            assert!(e.contains(says), "{e}");
        }
    }

    /// The World Bank's text is not UTF-8: it stopped the reader on the real file.
    #[test]
    fn shadow_text_is_windows_1252() {
        let ivory = b"\n4 C\xf4te d\x92Ivoire 43.4 43.2 44.3 45.5 46.0 46.1 46.3 \x96 45.0\n";
        let text = TEXT.replace("Ranking of 3 Dev", "Ranking of 4 Dev");
        let mut bytes = text.as_bytes().to_vec();
        let at = text.find("\nTable 3.3.3").unwrap();
        bytes.splice(at..=at, ivory.iter().copied());
        let t = read_shadow(&bytes, "wps5356").unwrap();
        assert_eq!(t.len(), 8);
        let c = &t["Côte d'Ivoire"];
        assert!((c[&2000] - 0.432).abs() < 1e-12);
        assert_eq!(c.get(&2006), None);
    }
}
