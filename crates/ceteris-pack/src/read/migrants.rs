//! People abroad by country pair: the UN's International Migrant Stock (`un-ims`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::err;
use super::xlsx::{self, Cell};

/// The workbook, both sexes and all origins, 1990 to 2024.
pub const STOCKS: &str = "undesa_pd_2024_ims_stock_by_sex_destination_and_origin.xlsx";
/// The source publishes a value for every fifth year.
pub const STEP: i64 = 5;

/// Persons by (origin, destination), ISO alpha-3.
pub type Pairs = BTreeMap<(String, String), f64>;

/// Persons born in (or, where a country counts so, citizens of) an origin and living in a
/// destination in `year`, and the persons whose origin the source does not know.
///
/// The table's header is the row that names the location codes; its first column for `year` is
/// both sexes. Areas are UN M49 codes, `iso` by code; regions and income groups are in no `iso`
/// and are left out, as are the codes below 900 it lacks, which come back by name.
#[derive(Debug, Default, PartialEq)]
pub struct Stocks {
    /// Persons by (origin, destination).
    pub persons: Pairs,
    /// Persons of an unknown origin, by destination.
    pub unknown: BTreeMap<String, f64>,
    /// Countries and areas whose code has no ISO code here.
    pub unmatched: BTreeSet<String>,
}

/// UN code of "Others", a destination's migrants without a known origin.
const OTHERS: i64 = 2003;
/// The first UN code that is a group of countries.
const GROUPS: i64 = 900;

/// See [`Stocks`].
pub fn read_stocks(path: &Path, iso: &BTreeMap<i64, String>, year: i64) -> Result<Stocks, String> {
    let mut out = Stocks::default();
    let mut columns: Option<[usize; 5]> = None;
    let code = |c: Option<&Cell>| c.and_then(Cell::to_number).map(|x| x as i64);
    xlsx::each_row_in(path, 1, |row| {
        let texts = |i: usize| row[i].as_ref().map(Cell::to_text).unwrap_or_default();
        let Some([to_name, to, from_name, from, value]) = columns else {
            let find = |name: &str| (0..row.len()).find(|&i| texts(i).trim() == name);
            let (to, from) = (
                find("Location code of destination"),
                find("Location code of origin"),
            );
            if let (Some(to), Some(from)) = (to, from) {
                let value = (0..row.len())
                    .find(|&i| texts(i).trim().trim_end_matches(".0") == year.to_string())
                    .ok_or_else(|| err(path, format_args!("no column for {year}")))?;
                let named = |what: &str| {
                    (0..row.len())
                        .find(|&i| {
                            texts(i).starts_with("Region, development group")
                                && texts(i).trim_end().ends_with(what)
                        })
                        .ok_or_else(|| err(path, format_args!("no names of the {what}")))
                };
                columns = Some([named("destination")?, to, named("origin")?, from, value]);
            }
            return Ok(());
        };
        let get = |i: usize| row.get(i).and_then(Option::as_ref);
        let (Some(d), Some(o)) = (code(get(to)), code(get(from))) else {
            return Ok(());
        };
        let Some(persons) = get(value).and_then(Cell::to_number) else {
            return Ok(());
        };
        let mut known = |m49: i64, name: usize| {
            let found = iso.get(&m49).cloned();
            if found.is_none() && m49 < GROUPS {
                out.unmatched.insert(texts(name).trim().to_owned());
            }
            found
        };
        let Some(d) = known(d, to_name) else {
            return Ok(());
        };
        if o == OTHERS {
            *out.unknown.entry(d).or_default() += persons;
            return Ok(());
        }
        let Some(o) = known(o, from_name) else {
            return Ok(());
        };
        if out
            .persons
            .insert((o.clone(), d.clone()), persons)
            .is_some()
        {
            return Err(err(path, format_args!("two rows from {o} to {d}")));
        }
        Ok(())
    })?;
    if columns.is_none() {
        return Err(err(path, "no header row with the location codes"));
    }
    if out.persons.is_empty() {
        return Err(err(path, format_args!("no migrants in {year}")));
    }
    Ok(out)
}
