//! Moves between the provinces of a country (RFC 0580, ADR 0991): the rows of `econ_migrants`
//! with one country at both ends.
//!
//! A census asks who lived in another zone five years before, and the answer grows with the
//! number of zones. Courgeau's law takes that out: the share moving is `k ln(n^2)` over any
//! division into `n` zones, so one `k` a country gives its moves between the pack's provinces.

use std::collections::BTreeMap;

use super::migrants::{Row, Rows};
use super::people::country_donor;
use crate::read::people::{Observed, parts};
use crate::read::wdi::Names;

/// The published shares by country and number of zones.
pub const CONFIG: &str = include_str!("../../config/internal_migration.toml");

/// The source's id in `sources.toml`.
pub const SOURCE: &str = "undp-hdrp-2009-30";

/// Years between the two addresses the censuses compare.
const YEARS: f64 = 5.0;

/// `k` by country, the least-squares line through the origin of the shares (fractions) on
/// `ln(n^2)`, from `text` in the format of [`CONFIG`].
///
/// # Errors
///
/// A country without a pair of a whole number of zones above one and a percentage.
pub fn parse(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("internal migration: {e}"))?;
    let point = |v: &toml::Value| -> Option<(f64, f64)> {
        let [zones, percent] = v.as_array()?.as_slice() else {
            return None;
        };
        let (n, share) = (zones.as_integer()?, percent.as_float()? / 100.0);
        (n > 1 && (0.0..=1.0).contains(&share)).then(|| (2.0 * libm::log(n as f64), share))
    };
    table
        .iter()
        .map(|(code, points)| {
            let points: Option<Vec<(f64, f64)>> = points
                .as_array()
                .filter(|p| !p.is_empty())
                .and_then(|p| p.iter().map(point).collect());
            let points = points.ok_or(format!("internal migration: {code}: not zone shares"))?;
            let over = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).sum::<f64>();
            Ok((code.clone(), over(|p| p.0 * p.1) / over(|p| p.0 * p.0)))
        })
        .collect()
}

/// Rows from each of `countries` (code, sovereign) with two provinces or more to itself: persons
/// moving to another of its `provinces` in a year, at its own `k` or, flagged, its donor's.
///
/// # Errors
///
/// A country without a `k` and without a donor.
pub fn rows(
    k: &BTreeMap<String, f64>,
    countries: &[(String, String)],
    provinces: &BTreeMap<&str, usize>,
    iso: &Names,
    obs: &Observed,
    persons: &BTreeMap<String, f64>,
) -> Result<(Rows, String), String> {
    let mut out = Rows::new();
    let mut own = Vec::new();
    for (i, (code, sovereign)) in countries.iter().enumerate() {
        let n = provinces.get(code.as_str()).copied().unwrap_or(0);
        let people = persons.get(code).copied().unwrap_or(0.0);
        if n < 2 || people <= 0.0 {
            continue;
        }
        let mine = parts(code, iso).into_iter().find(|p| k.contains_key(p));
        let imputed = mine.is_none();
        let from = match mine {
            Some(part) => part,
            None => country_donor(code, sovereign, k, obs, iso)
                .map_err(|e| format!("internal migration: {code}: {e}"))?,
        };
        if !imputed {
            own.push(code.as_str());
        }
        let flow = k[&from] * 2.0 * libm::log(n as f64) * people / YEARS;
        out.insert(
            (i as u32, i as u32),
            Row {
                stock: 0.0,
                flow,
                imputed,
            },
        );
    }
    let report = format!(
        "internal moves: {} countries of two provinces or more, {:.1} million persons a year; own \
         census: {}",
        out.len(),
        out.values().map(|r| r.flow).sum::<f64>() / 1e6,
        own.join(" "),
    );
    Ok((out, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map<T: Clone>(v: &[(&str, T)]) -> BTreeMap<String, T> {
        v.iter()
            .map(|(c, x)| ((*c).to_owned(), x.clone()))
            .collect()
    }

    #[test]
    fn k_is_the_line_through_the_origin() {
        let k = parse("AAA = [[10, 4.0], [100, 9.0]]\nBBB = [[7, 2.0]]\n").unwrap();
        // x = ln n^2 is t and 2t: (0.04 + 2 * 0.09) / (1 + 4) over t
        let t = 2.0 * libm::log(10.0);
        assert!((k["AAA"] - 0.044 / t).abs() < 1e-15);
        assert!((k["BBB"] - 0.02 / (2.0 * libm::log(7.0))).abs() < 1e-15);
        for bad in [
            "A = []",
            "A = [[1, 2.0]]",
            "A = [[5, 200.0]]",
            "A = [5, 2.0]",
        ] {
            assert!(parse(bad).unwrap_err().contains("A: not zone shares"));
        }
    }

    #[test]
    fn the_published_countries_give_a_plausible_k() {
        let k = parse(CONFIG).unwrap();
        assert_eq!(k.len(), 19);
        for (code, k) in &k {
            assert!((0.002..0.02).contains(k), "{code}: {k}");
        }
    }

    #[test]
    fn a_country_moves_at_its_own_rate_or_its_donors() {
        let k = map(&[("USA", 0.01), ("BRA", 0.005)]);
        let countries = ["USA", "FRA", "MCO"].map(|c| (c.to_owned(), c.to_owned()));
        let provinces = [("USA", 50), ("FRA", 22), ("MCO", 1)].into();
        let obs = Observed {
            gdp_per_capita: map(&[("USA", 36e3), ("BRA", 3.7e3), ("FRA", 22e3), ("MCO", 8e4)]),
            region: map(&["USA", "BRA", "FRA", "MCO"].map(|c| (c, "World".to_owned()))),
            ..Observed::default()
        };
        let persons = map(&[("USA", 1e6), ("FRA", 5e5), ("MCO", 3e4)]);
        let (rows, report) =
            rows(&k, &countries, &provinces, &BTreeMap::new(), &obs, &persons).unwrap();
        let want = 0.01 * 2.0 * libm::log(50.0) * 1e6 / 5.0;
        assert!((rows[&(0, 0)].flow - want).abs() < 1e-6);
        assert!(!rows[&(0, 0)].imputed && rows[&(1, 1)].imputed);
        let want = 0.01 * 2.0 * libm::log(22.0) * 5e5 / 5.0;
        assert!((rows[&(1, 1)].flow - want).abs() < 1e-6);
        assert_eq!(rows.len(), 2, "one province has nowhere to move to");
        assert!(report.ends_with("own census: USA"), "{report}");
    }
}
