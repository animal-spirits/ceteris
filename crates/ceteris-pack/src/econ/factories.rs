//! Manufacturing placed in provinces by regional accounts: which regions of a source make up which provinces
//! (`config/factory_regions.tsv`), and the accounts of every country that has them near the origin (RFC 0690).

use std::collections::{BTreeMap, BTreeSet};

use super::downscale::base;
use crate::cache::Cache;
use crate::numeric::pairwise_sum;
use crate::read::WINDOW;
use crate::read::factories::{
    BEA, ByRegion, EUROSTAT, EUROSTAT_ROWS, INEGI, ONS, SBS, SBS_ROWS, STATCAN, latest, read_bea,
    read_eurostat, read_ons, read_statcan,
};

const REGIONS: &str = include_str!("../../config/factory_regions.tsv");
const MEXICO: &str = include_str!("../../config/inegi_manufacturing.tsv");

/// Provinces that together cover the same ground as some regions of a source.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Region codes of the source; their values are added up.
    pub regions: Vec<String>,
    /// Natural Earth ids of the provinces; several share the value by the weight of `place`.
    pub provinces: Vec<String>,
}

/// The groups of each country by source, in the order of the table: the first source with a value is used.
pub type Table = BTreeMap<String, Vec<(String, Vec<Group>)>>;

/// The rows of a tab-separated text below its comments and header.
fn rows<const N: usize>(text: &str) -> impl Iterator<Item = Result<[&str; N], String>> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .skip(1)
        .map(|l| {
            let cells: Vec<&str> = l.split('\t').collect();
            cells
                .try_into()
                .map_err(|_| format!("{l}: not {N} columns"))
        })
}

/// Reads the table of regions; no province may be in two groups of one source.
pub fn read_table(text: &str) -> Result<Table, String> {
    let list = |cell: &str| -> Vec<String> {
        cell.split('|')
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let mut out = Table::new();
    let mut seen = BTreeSet::new();
    for row in rows::<5>(text) {
        let [country, source, regions, provinces, _] = row?;
        let group = Group {
            regions: list(regions),
            provinces: list(provinces),
        };
        for p in &group.provinces {
            if !seen.insert((source, p.clone())) {
                return Err(format!("{p} is in two groups of {source}"));
            }
        }
        let own = out.entry(country.to_owned()).or_default();
        match own.iter_mut().find(|(s, _)| s == source) {
            Some((_, groups)) => groups.push(group),
            None => own.push((source.to_owned(), vec![group])),
        }
    }
    Ok(out)
}

/// The table of `config/factory_regions.tsv`.
pub fn table() -> Result<Table, String> {
    read_table(REGIONS).map_err(|e| format!("factory_regions.tsv: {e}"))
}

/// The groups of DOSE's regions, named as DOSE does, by country.
pub fn dose_groups() -> Result<BTreeMap<String, Vec<Group>>, String> {
    let own = |(code, sources): (String, Vec<(String, Vec<Group>)>)| {
        let (_, groups) = sources.into_iter().find(|(s, _)| s == "dose")?;
        Some((code, groups))
    };
    Ok(table()?.into_iter().filter_map(own).collect())
}

/// One country's values, indexed as `ids`, and whether a province's is an estimate because it shares its regions with
/// another. Each group's value is shared among its provinces by `weight`, else equally. Every province must be in a group and
/// every region must have a value.
pub fn place(
    groups: &[Group],
    values: &BTreeMap<String, f64>,
    ids: &[&str],
    weight: &[f64],
) -> Result<(Vec<f64>, Vec<bool>), String> {
    let mut out = vec![f64::NAN; ids.len()];
    let mut shared = vec![false; ids.len()];
    for g in groups {
        let mut value = 0.0;
        for r in &g.regions {
            // a region's value added can be negative; such a region places nothing
            value += values
                .get(r)
                .ok_or_else(|| format!("no value for region {r}"))?
                .max(0.0);
        }
        // the parts of a split province carry its id and a suffix
        let members: Vec<usize> = (0..ids.len())
            .filter(|&i| g.provinces.iter().any(|p| p == ids[i] || p == base(ids[i])))
            .collect();
        let w: Vec<f64> = members.iter().map(|&i| weight[i]).collect();
        let total = pairwise_sum(&w);
        for (k, &i) in members.iter().enumerate() {
            out[i] = value
                * if total > 0.0 {
                    w[k] / total
                } else {
                    1.0 / members.len() as f64
                };
            shared[i] = g.provinces.len() > 1;
        }
    }
    match out.iter().position(|v| v.is_nan()) {
        Some(i) => Err(format!("{} is in no group", ids[i])),
        None => Ok((out, shared)),
    }
}

/// Manufacturing by province from regional accounts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accounts {
    /// Value in the source's unit, NaN in countries without accounts near the origin.
    pub value: Vec<f64>,
    /// Whether the value is an estimate: shared among several provinces, or from wages and not value added.
    pub estimate: Vec<bool>,
    /// By country, the source and the year of its values.
    pub source: BTreeMap<String, (String, i64)>,
}

fn mexico() -> Result<ByRegion, String> {
    let mut out = ByRegion::new();
    for row in rows::<3>(MEXICO) {
        let [year, region, value] = row?;
        let bad = |e: &dyn std::fmt::Display| format!("inegi_manufacturing.tsv: {region}: {e}");
        out.entry(region.to_owned()).or_default().insert(
            year.parse().map_err(|e| bad(&e))?,
            value.parse().map_err(|e| bad(&e))?,
        );
    }
    Ok(out)
}

fn read(cache: &Cache, source: &str) -> Result<ByRegion, String> {
    match source {
        "eurostat" => read_eurostat(&cache.open(EUROSTAT)?, EUROSTAT_ROWS),
        "eurostat-sbs" => read_eurostat(&cache.open(SBS)?, SBS_ROWS),
        "bea" => read_bea(&cache.open(BEA)?),
        "ons" => read_ons(&cache.open(ONS)?),
        "statcan" => read_statcan(&cache.open(STATCAN)?),
        // the values were typed from the scan, which is opened so that the pack credits it
        "inegi" => cache.open(INEGI).and_then(|_| mexico()),
        other => Err(format!("factory_regions.tsv: no reader of {other}")),
    }
}

/// The accounts of every country of `country` in the table, in the latest year of the window up to `year`.
pub fn load(
    cache: &Cache,
    ids: &[String],
    country: &[String],
    weight: &[f64],
    year: i64,
) -> Result<Accounts, String> {
    let mut out = Accounts {
        value: vec![f64::NAN; ids.len()],
        estimate: vec![false; ids.len()],
        source: BTreeMap::new(),
    };
    let mut read_so_far: BTreeMap<String, ByRegion> = BTreeMap::new();
    for (code, sources) in table()? {
        let here: Vec<usize> = (0..ids.len()).filter(|&i| country[i] == code).collect();
        if here.is_empty() {
            continue;
        }
        let own: Vec<&str> = here.iter().map(|&i| ids[i].as_str()).collect();
        let w: Vec<f64> = here.iter().map(|&i| weight[i]).collect();
        for (source, groups) in sources.iter().filter(|(s, _)| s != "dose") {
            if !read_so_far.contains_key(source) {
                read_so_far.insert(source.clone(), read(cache, source)?);
            }
            let regions: Vec<&str> = groups
                .iter()
                .flat_map(|g| g.regions.iter().map(String::as_str))
                .collect();
            let Some((found, values)) = latest(&read_so_far[source], &regions, year, WINDOW) else {
                continue;
            };
            let (value, shared) =
                place(groups, &values, &own, &w).map_err(|e| format!("{code}, {source}: {e}"))?;
            for (k, &i) in here.iter().enumerate() {
                out.value[i] = value[k];
                out.estimate[i] = shared[k] || source == "eurostat-sbs";
            }
            out.source.insert(code.clone(), (source.clone(), found));
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(regions: &[&str], provinces: &[&str]) -> Group {
        let own = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect();
        Group {
            regions: own(regions),
            provinces: own(provinces),
        }
    }

    #[test]
    fn groups_keep_the_total_and_split_by_weight() {
        let values: BTreeMap<String, f64> = [("A1", 6.0), ("A2", 1.0), ("A3", 3.0), ("A4", -2.0)]
            .map(|(k, v)| (k.to_owned(), v))
            .into();
        let (ids, w) = (["P-1", "P-2", "P-3"], [1.0, 2.0, 9.0]);
        let groups = [
            group(&["A1"], &["P-1", "P-2"]),
            group(&["A2", "A3", "A4"], &["P-3"]),
        ];
        let got = place(&groups, &values, &ids, &w).unwrap();
        assert_eq!(got, (vec![2.0, 4.0, 4.0], vec![true, true, false]));
        let (got, _) = place(&groups, &values, &ids, &[0.0, 0.0, 9.0]).unwrap();
        assert_eq!(got, [3.0, 3.0, 4.0]);
        let split = ["P-1", "P-2", "P-3.1", "P-3.2"];
        let got = place(&groups, &values, &split, &[1.0, 2.0, 1.0, 3.0]).unwrap();
        assert_eq!(
            got,
            (vec![2.0, 4.0, 1.0, 3.0], vec![true, true, false, false])
        );
        let e = place(&groups[..1], &values, &ids, &w).unwrap_err();
        assert!(e.contains("P-3"), "{e}");
        let e = place(&[group(&["A9"], &["P-1"])], &values, &ids, &w).unwrap_err();
        assert!(e.contains("A9"), "{e}");
    }

    #[test]
    fn the_configured_tables_are_whole() {
        let t = table().unwrap();
        for (code, sources) in &t {
            for (source, groups) in sources {
                let mut regions = BTreeSet::new();
                for r in groups.iter().flat_map(|g| &g.regions) {
                    assert!(regions.insert(r), "{code}, {source}: {r} is in two groups");
                }
            }
        }
        let mexico = mexico().unwrap();
        let of = |g: &Group| g.regions.iter().map(|r| mexico[r][&2000]).sum::<f64>();
        let sum: f64 = t["MEX"][0].1.iter().map(of).sum();
        assert_eq!(sum, 1_013_597_563.0, "the printed national total");
        let twice = "c\ts\tr\tp\tn\nAAA\tx\tR1\tP1\t\nAAA\tx\tR2\tP1\t\n";
        assert!(read_table(twice).unwrap_err().contains("two groups"));
    }
}
