//! A multiregional input-output table of the WIOD 2013 layout (35 sectors `c1` to `c35`, final
//! demand columns `F1` to `F5` per economy), as ADB MRIO publishes it, summed onto the 10 goods
//! in the form the pack reads ICIO: each buyer's use of every good by origin
//! ([`HomeUse`]) and its input coefficients by good (`CountryIo::io`).
//!
//! Labels are found, not assumed at fixed offsets: the header row is the one with sector codes
//! over the columns, an economy label is carried right across its block and down its rows, and
//! rows without a sector code (value added, totals) are skipped. Mining (`c2`) counts in full for
//! goods 1 and 2, as WIOD's mining does in the SEA reader.

use std::collections::BTreeMap;
use std::path::Path;

use ceteris_pack::econ::goods::TEN;
use ceteris_pack::read::icio::HomeUse;
use ceteris_pack::read::xlsx::{self, Cell};

use crate::t0::Coefficients;

/// Rows searched for the header row before the reader refuses the sheet.
const HEADER_ROWS: usize = 20;
/// Economy codes of ADB MRIO that are not ISO 3166 alpha-3, as ADB writes them.
pub const ADB_ISO: [(&str, &str); 25] = [
    ("BAN", "BGD"),
    ("BHU", "BTN"),
    ("BRU", "BRN"),
    ("CAM", "KHM"),
    ("DEN", "DNK"),
    ("FIJ", "FJI"),
    ("GER", "DEU"),
    ("INO", "IDN"),
    ("IRE", "IRL"),
    ("MAL", "MYS"),
    ("MLD", "MDV"),
    ("MON", "MNG"),
    ("NEP", "NPL"),
    ("NET", "NLD"),
    ("PHI", "PHL"),
    ("POR", "PRT"),
    ("PRC", "CHN"),
    ("ROM", "ROU"),
    ("SIN", "SGP"),
    ("SPA", "ESP"),
    ("SRI", "LKA"),
    ("SWI", "CHE"),
    ("TAP", "TWN"),
    ("UKG", "GBR"),
    ("VIE", "VNM"),
];

/// Goods of a WIOD 2013 sector code (ISIC Rev 3 groups); `None` for anything else.
pub fn goods_of_sector(code: &str) -> Option<&'static [usize]> {
    let n: u32 = code.strip_prefix('c')?.parse().ok()?;
    Some(match n {
        1 => &[0],
        2 => &[1, 2],
        3 => &[3],
        4..=7 | 16 => &[4],
        8 => &[1],
        9..=12 => &[5],
        13..=15 => &[6],
        17 => &[7],
        18 => &[8],
        19..=35 => &[9],
        _ => return None,
    })
}

fn is_final(code: &str) -> bool {
    code.strip_prefix('F')
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
}

fn iso(code: &str) -> String {
    ADB_ISO
        .iter()
        .find(|(a, _)| *a == code)
        .map_or(code, |(_, i)| i)
        .to_owned()
}

fn text(cell: Option<&Option<Cell>>) -> Option<String> {
    match cell? {
        Some(Cell::Text(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Column {
    Intermediate(usize, &'static [usize]),
    Final(usize),
}

/// Each economy's use by origin and input coefficients by good, keyed by ISO code.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mrio {
    pub uses: BTreeMap<String, HomeUse>,
    /// `io[k][g]`: units of good k from every origin per unit of good g's output; NaN where the
    /// economy has no output of g.
    pub io: BTreeMap<String, Coefficients>,
}

/// Builds an [`Mrio`] from rows fed one at a time.
#[derive(Default)]
pub struct Builder {
    pending: Vec<Vec<Option<Cell>>>,
    columns: Option<BTreeMap<usize, Column>>,
    economies: Vec<String>,
    /// Each economy's index in `economies`.
    index: BTreeMap<String, usize>,
    first_data_column: usize,
    row_economy: Option<usize>,
    uses: Vec<HomeUse>,
    flows: Vec<Coefficients>,
    output: Vec<Vec<f64>>,
}

impl Builder {
    pub fn row(&mut self, cells: Vec<Option<Cell>>) -> Result<(), String> {
        if self.columns.is_some() {
            return self.data(&cells);
        }
        let sectors = cells
            .iter()
            .filter(|c| matches!(c, Some(Cell::Text(s)) if goods_of_sector(s.trim()).is_some()))
            .count();
        if sectors < 35 {
            self.pending.push(cells);
            if self.pending.len() > HEADER_ROWS {
                return Err(format!(
                    "no header row with sector codes c1 to c35 in the first {HEADER_ROWS} rows"
                ));
            }
            return Ok(());
        }
        self.header(&cells)
    }

    fn economy(&mut self, code: &str) -> usize {
        let code = iso(code);
        if let Some(&e) = self.index.get(&code) {
            return e;
        }
        let e = self.economies.len();
        self.index.insert(code.clone(), e);
        self.economies.push(code);
        let none = vec![0.0; TEN.len()];
        self.uses.push(HomeUse {
            home: none.clone(),
            total: none.clone(),
        });
        self.flows.push(vec![none.clone(); TEN.len()]);
        self.output.push(none);
        e
    }

    fn header(&mut self, codes: &[Option<Cell>]) -> Result<(), String> {
        let first = codes
            .iter()
            .position(|c| matches!(c, Some(Cell::Text(s)) if goods_of_sector(s.trim()).is_some()))
            .unwrap_or_default();
        let above = self
            .pending
            .iter()
            .rev()
            .find(|r| text(r.get(first)).is_some())
            .cloned()
            .ok_or("no economy labels above the sector codes")?;
        let mut columns = BTreeMap::new();
        let mut current = None;
        for (j, cell) in codes.iter().enumerate().skip(first) {
            if let Some(e) = text(above.get(j)) {
                current = Some(self.economy(&e));
            }
            let (Some(code), Some(e)) = (text(Some(cell)), current) else {
                continue;
            };
            if let Some(goods) = goods_of_sector(&code) {
                columns.insert(j, Column::Intermediate(e, goods));
            } else if is_final(&code) {
                columns.insert(j, Column::Final(e));
            }
        }
        self.first_data_column = first;
        self.columns = Some(columns);
        self.pending.clear();
        Ok(())
    }

    fn data(&mut self, cells: &[Option<Cell>]) -> Result<(), String> {
        let labels: Vec<String> = cells
            .iter()
            .take(self.first_data_column)
            .filter_map(|c| text(Some(c)))
            .collect();
        let Some(goods) = labels.iter().find_map(|l| goods_of_sector(l)) else {
            return Ok(());
        };
        let known = labels
            .iter()
            .map(|l| iso(l))
            .find_map(|l| self.index.get(&l).copied());
        let origin = known
            .or(self.row_economy)
            .ok_or_else(|| format!("sector row {labels:?} names no economy of the header"))?;
        self.row_economy = Some(origin);
        let columns = self.columns.as_ref().expect("header read");
        let mut output = 0.0;
        for (&j, &column) in columns {
            let v = match cells.get(j) {
                Some(Some(c)) => c
                    .to_number()
                    .ok_or_else(|| format!("row {labels:?}, column {j}: not a number"))?,
                _ => 0.0,
            };
            output += v;
            let buyer = match column {
                Column::Intermediate(b, _) | Column::Final(b) => b,
            };
            for &k in goods {
                self.uses[buyer].total[k] += v;
                if buyer == origin {
                    self.uses[buyer].home[k] += v;
                }
                if let Column::Intermediate(_, used_by) = column {
                    for &g in used_by {
                        self.flows[buyer][k][g] += v;
                    }
                }
            }
        }
        for &g in goods {
            self.output[origin][g] += output;
        }
        Ok(())
    }

    pub fn finish(self) -> Result<Mrio, String> {
        if self.columns.is_none() {
            return Err("no header row with sector codes c1 to c35".into());
        }
        let mut mrio = Mrio::default();
        for (e, code) in self.economies.iter().enumerate() {
            let mut io = vec![vec![f64::NAN; TEN.len()]; TEN.len()];
            for (k, row) in io.iter_mut().enumerate() {
                for (g, a) in row.iter_mut().enumerate() {
                    if self.output[e][g] > 0.0 {
                        *a = self.flows[e][k][g] / self.output[e][g];
                    }
                }
            }
            mrio.io.insert(code.clone(), io);
            mrio.uses.insert(code.clone(), self.uses[e].clone());
        }
        Ok(mrio)
    }
}

/// Reads the table on the first worksheet of `path`.
pub fn read(path: &Path) -> Result<Mrio, String> {
    let mut builder = Builder::default();
    xlsx::each_row(path, |cells| builder.row(cells))?;
    builder
        .finish()
        .map_err(|e| format!("{}: {e}", path.display()))
}
