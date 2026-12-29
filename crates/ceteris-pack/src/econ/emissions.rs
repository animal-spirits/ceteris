//! `econ_emissions` (RFC 0680): what each country emits a year at the origin, by source, of CO2,
//! methane and nitrous oxide. PRIMAP-hist has the emissions by IPCC category; the split of its
//! fuel combustion between coal and the other fuels is that of the carbon in what the country
//! burns by the EIA.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt8Array, UInt32Array};

use super::people::country_donor;
use super::shocks::INTL;
use crate::cache::Cache;
use crate::read::eia::{self, Flow, Fuel};
use crate::read::people::{Observed, parts};
use crate::read::primap::{self, ByCategory, FILE, GASES};
use crate::read::wdi::Names;

/// The written table.
pub const TABLE: &str = "econ_emissions.arrow";

/// The sources of emissions, the table's `source` in this order.
pub const SOURCES: [&str; 8] = [
    "oil and gas burnt",
    "coal burnt",
    "coal mines",
    "oil and gas wells and pipes",
    "industrial processes",
    "farms",
    "waste and other",
    "land use",
];
const OIL_GAS: usize = 0;
const COAL: usize = 1;
const LAND: usize = 7;

/// PRIMAP-hist's category of fuel combustion, which [`OIL_GAS`] and [`COAL`] split.
const COMBUSTION: &str = "1.A";
/// Its categories of the other sources.
const CATEGORIES: [(&str, usize); 7] = [
    ("1.B.1", 2),
    ("1.B.2", 3),
    ("1.B.3", 3),
    ("2", 4),
    ("M.AG", 5),
    ("4", 6),
    ("5", 6),
];
const LAND_USE: &str = "M.LULUCF";
/// Land use swings from year to year with fires, so its row is the mean of the years to the origin.
const LAND_YEARS: i64 = 5;

/// CO2 per unit of energy burnt, tonnes a terajoule: the defaults of the IPCC's 2006 guidelines
/// (volume 2, table 1.4) for other bituminous coal, crude oil and natural gas.
const CARBON: [(Fuel, f64); 3] = [(Fuel::Coal, 94.6), (Fuel::Oil, 73.3), (Fuel::Gas, 56.1)];

/// The EIA's codes for states that split later, by the part that carries their use here.
const FORMER: [(&str, &str); 3] = [("SCG", "SRB"), ("SUD", "SDN"), ("ANT", "CUW")];

/// The sources for one origin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    /// Gigagrams of [`GASES`] by economy and category.
    pub emissions: ByCategory,
    /// The part of coal in the CO2 of the fuels an economy burns.
    pub coal: BTreeMap<String, f64>,
}

/// One country's emissions, gigagrams a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    /// By [`SOURCES`] and [`GASES`].
    pub gg: [[f64; GASES.len()]; SOURCES.len()],
    /// They are a donor's per dollar of GDP.
    pub imputed: bool,
}

/// The sources from the cache for the origin `year`; `None` where either file is not cached (ADR
/// 0983's rule for a table without its files).
///
/// # Errors
///
/// A source that cannot be read.
pub fn load(cache: &Cache, year: i64) -> Result<Option<Inputs>, String> {
    let Some(paths) = cache.open_together(&[FILE, INTL])? else {
        return Ok(None);
    };
    let mut categories = vec![COMBUSTION];
    categories.extend(CATEGORIES.iter().map(|(c, _)| *c));
    let mut emissions = primap::read(&paths[0], &categories, year, year)?;
    let land = primap::read(&paths[0], &[LAND_USE], year - LAND_YEARS + 1, year)?;
    emissions.extend(land);
    let mut carbon: BTreeMap<String, [f64; CARBON.len()]> = BTreeMap::new();
    for ((economy, fuel, flow), v) in eia::read_intl(&paths[1], year)? {
        let at = CARBON.iter().position(|(f, _)| *f == fuel);
        if let Some(at) = at.filter(|_| flow == Flow::Use) {
            let former = FORMER.iter().find(|(old, _)| *old == economy);
            let economy = former.map_or(economy.clone(), |(_, part)| (*part).to_owned());
            carbon.entry(economy).or_default()[at] += v * CARBON[at].1;
        }
    }
    let coal = carbon
        .into_iter()
        .filter_map(|(economy, c)| {
            let all: f64 = c.iter().sum();
            (all > 0.0).then(|| (economy, c[0] / all))
        })
        .collect();
    Ok(Some(Inputs { emissions, coal }))
}

/// Rows by index into `countries` (code, sovereign) on their `gdp` in US dollars, and a summary.
/// A country that PRIMAP-hist does not have takes its donor's emissions per dollar, without land
/// use, which GDP says nothing of; one that burns fuels the EIA does not count takes its donor's part of coal.
///
/// # Errors
///
/// A country without data of its own and without a donor.
pub fn rows(
    inputs: &Inputs,
    countries: &[(String, String)],
    gdp: &BTreeMap<String, f64>,
    iso: &Names,
    obs: &Observed,
) -> Result<(Vec<Row>, String), String> {
    let coal = |code: &str, sovereign: &str| -> Result<f64, String> {
        let of = parts(code, iso);
        let own = of.iter().find_map(|p| inputs.coal.get(p));
        if let Some(&part) = own {
            return Ok(part);
        }
        let donor = country_donor(code, sovereign, &inputs.coal, obs, iso)
            .map_err(|e| format!("emissions: {code}: {e}"))?;
        Ok(inputs.coal[&donor])
    };
    let mut own: BTreeMap<&str, [[f64; GASES.len()]; SOURCES.len()]> = BTreeMap::new();
    for (code, sovereign) in countries {
        let of = parts(code, iso);
        let gg = |category: &str| -> Option<[f64; GASES.len()]> {
            let found: Vec<_> = of
                .iter()
                .filter_map(|p| inputs.emissions.get(&(p.clone(), category.to_owned())))
                .collect();
            let sum = |gas: usize| found.iter().map(|v| v[gas]).sum();
            (!found.is_empty()).then(|| std::array::from_fn(sum))
        };
        let Some(burnt) = gg(COMBUSTION) else {
            continue;
        };
        let coal = coal(code, sovereign)?;
        let row = own.entry(code).or_default();
        row[COAL] = burnt.map(|x| x * coal);
        row[OIL_GAS] = burnt.map(|x| x * (1.0 - coal));
        let rest = CATEGORIES.iter().copied().chain([(LAND_USE, LAND)]);
        for (category, source) in rest {
            for (sum, x) in row[source].iter_mut().zip(gg(category).unwrap_or_default()) {
                *sum += x;
            }
        }
    }
    let dollars = |code: &str| gdp.get(code).copied().filter(|&g| g > 0.0);
    let rated: BTreeMap<String, &str> = own
        .keys()
        .filter(|code| dollars(code).is_some())
        .filter_map(|&code| Some((parts(code, iso).into_iter().next()?, code)))
        .collect();
    let mut out = Vec::new();
    let mut imputed = Vec::new();
    for (code, sovereign) in countries {
        out.push(if let Some(&gg) = own.get(code.as_str()) {
            Row { gg, imputed: false }
        } else {
            imputed.push(code.as_str());
            let donor = country_donor(code, sovereign, &rated, obs, iso)
                .map_err(|e| format!("emissions: {code}: {e}"))?;
            let donor = rated[&donor];
            let scale = dollars(code).unwrap_or(0.0) / gdp[donor];
            let mut gg = own[donor].map(|gases| gases.map(|x| x * scale));
            gg[LAND] = [0.0; GASES.len()];
            Row { gg, imputed: true }
        });
    }
    let total = |sources: &[usize], gas: usize| -> f64 {
        let of = |r: &Row| sources.iter().map(|&s| r.gg[s][gas]).sum::<f64>();
        out.iter().map(of).sum()
    };
    let report = format!(
        "emissions: {:.2} Gt of CO2 from fuels ({:.0}% of it from coal), {:.0} Mt of methane, {:.1} Mt of nitrous oxide without land use; donors for {}",
        total(&[OIL_GAS, COAL], 0) / 1e6,
        100.0 * total(&[COAL], 0) / total(&[OIL_GAS, COAL], 0),
        total(&[0, 1, 2, 3, 4, 5, 6], 1) / 1e3,
        total(&[0, 1, 2, 3, 4, 5, 6], 2) / 1e3,
        imputed.join(" "),
    );
    Ok((out, report))
}

/// The table's columns, one row a country and source.
pub fn columns(rows: &[Row]) -> Vec<(String, ArrayRef)> {
    let n = SOURCES.len();
    let keys = 0..rows.len() * n;
    let gas = |k: usize| {
        let values = rows.iter().flat_map(|r| r.gg.iter().map(move |g| g[k]));
        Arc::new(Float64Array::from_iter_values(values)) as ArrayRef
    };
    let imputed: Vec<bool> = keys.clone().map(|r| rows[r / n].imputed).collect();
    let country = keys.clone().map(|r| (r / n) as u32);
    let source = keys.map(|r| (r % n) as u8);
    vec![
        (
            "country".into(),
            Arc::new(UInt32Array::from_iter_values(country)) as ArrayRef,
        ),
        (
            "source".into(),
            Arc::new(UInt8Array::from_iter_values(source)),
        ),
        ("co2".into(), gas(0)),
        ("ch4".into(), gas(1)),
        ("n2o".into(), gas(2)),
        (
            "emissions_imputed".into(),
            Arc::new(BooleanArray::from(imputed)),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A burns coal and oil, B has no fuels at the EIA and takes A's part of coal, C is not in PRIMAP-hist and is half of
    /// B in dollars.
    #[test]
    fn a_country_emits_what_it_reports_or_what_its_donor_does_a_dollar() {
        let key = |c: &str, k: &str| (c.to_owned(), k.to_owned());
        let inputs = Inputs {
            emissions: BTreeMap::from([
                (key("AAA", "1.A"), [100.0, 1.0, 0.1]),
                (key("AAA", "1.B.1"), [2.0, 8.0, 0.0]),
                (key("AAA", "4"), [1.0, 5.0, 0.0]),
                (key("AAA", "5"), [0.0, 0.0, 0.2]),
                (key("BBB", "1.A"), [10.0, 0.0, 0.0]),
                (key("BBB", "M.LULUCF"), [-4.0, 0.0, 0.0]),
            ]),
            coal: BTreeMap::from([("AAA".to_owned(), 0.6)]),
        };
        let codes = ["AAA", "BBB", "CCC"];
        let countries: Vec<(String, String)> =
            codes.iter().map(|c| ((*c).into(), (*c).into())).collect();
        let gdp = [("AAA", 1_000.0), ("BBB", 100.0), ("CCC", 50.0)];
        let gdp = gdp.map(|(k, v)| (k.to_owned(), v)).into();
        let mut obs = Observed::default();
        for (c, y) in [("AAA", 20_000.0), ("BBB", 2_000.0), ("CCC", 3_000.0)] {
            obs.region.insert(c.into(), "R".into());
            obs.gdp_per_capita.insert(c.into(), y);
        }
        let (got, report) = rows(&inputs, &countries, &gdp, &Names::default(), &obs).unwrap();
        let of = |r: usize, source: usize| got[r].gg[source].map(|x| (x * 1e9).round() / 1e9);
        assert_eq!(of(0, COAL), [60.0, 0.6, 0.06]);
        assert_eq!(of(0, OIL_GAS), [40.0, 0.4, 0.04]);
        assert_eq!(of(0, 2), [2.0, 8.0, 0.0]);
        assert_eq!(of(0, 6), [1.0, 5.0, 0.2]);
        assert_eq!((of(1, COAL)[0], of(1, LAND)[0]), (6.0, -4.0));
        assert_eq!((of(2, COAL)[0], of(2, LAND)[0]), (3.0, 0.0));
        assert_eq!(
            got.iter().map(|r| r.imputed).collect::<Vec<_>>(),
            [false, false, true]
        );
        assert!(report.contains("60% of it from coal"), "{report}");
        assert!(report.ends_with("donors for CCC"), "{report}");
        assert!(columns(&got).iter().all(|c| c.1.len() == 24));
    }
}
