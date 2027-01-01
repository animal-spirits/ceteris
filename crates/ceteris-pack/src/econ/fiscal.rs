//! `econ_revenue`, `econ_fiscal` and `econ_spending` (RFCs 0545, 0546, 0549, 0550, 0552 and 0578;
//! `specs/money/SPEC.md`, Pack tables): each pack country's public finances in the origin year as
//! shares of its GDP, with a flag for every value that is not its own.
//!
//! Series are read by source economy, a value being the origin year's or that of the latest year
//! up to five before it (ADR 0892) with fiscal years put on calendar years ([`fiscal_years`]). A
//! pack country the sources split takes the GDP-weighted mean of its parts, and one no source
//! has takes a donor's, by P2's rule (`people::country_donor`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt8Array, UInt16Array, UInt32Array};

use super::fiscal_years::{self, Dated, Rules, latest};
use super::people::country_donor;
use crate::cache::Cache;
use crate::read::fiscal::{read_fiscal_space, read_military, read_shadow};
use crate::read::people::{Observed, parts};
use crate::read::wdi::{Names, read_wdi};
use crate::read::{ByYear, sdmx};
use crate::sources::{dated_config, dated_path, workspace_root};

/// The written tables.
pub const TABLES: [&str; 3] = [
    "econ_revenue.arrow",
    "econ_fiscal.arrow",
    "econ_spending.arrow",
];

/// Global Revenue Statistics, percent of GDP (`DSD_REV_COMP_GLOBAL@DF_RSGLOBAL`).
pub const REVENUE: &str = "oecd_rsglobal.csv";
/// Non-tax revenue in the African and Asia-Pacific editions (`DF_RSAFRICA`, `DF_RSASAP`); the Latin
/// American one has none.
pub const NON_TAX: [&str; 2] = ["oecd_rsafrica.csv", "oecd_rsasap.csv"];
/// Statutory corporate rates (`DSD_TAX_CIT@DF_CIT`).
pub const CORPORATE_RATES: &str = "oecd_cit.csv";
/// Government expenditure by function (`DSD_NASEC10@DF_TABLE11`).
pub const FUNCTIONS: &str = "oecd_table11.csv";
/// Government revenue (`DSD_NASEC10@DF_TABLE12_REV`).
pub const ACCOUNTS: &str = "oecd_table12_rev.csv";
/// Eurostat's expenditure by function (`gov_10a_exp`).
pub const EUROSTAT_FUNCTIONS: &str = "eurostat_gov_10a_exp.csv";
/// Main aggregates of general government (`gov_10a_main`).
pub const EUROSTAT_MAIN: &str = "eurostat_gov_10a_main.csv";
/// The World Bank's Cross-Country Database of Fiscal Space.
pub const FISCAL_SPACE: &str = "Fiscal-space-data.xlsx";
/// The text of Schneider, Buehn and Montenegro (2010).
pub const SHADOW: &str = "WPS5356.txt";
/// WDI series: revenue without grants over GDP; income, goods and trade taxes, social
/// contributions, grants and other revenue, and interest over that revenue; public education and
/// health spending over GDP.
pub const WDI: [&str; 9] = [
    "GC.REV.XGRT.GD.ZS",
    "GC.TAX.YPKG.RV.ZS",
    "GC.TAX.GSRV.RV.ZS",
    "GC.TAX.INTT.RV.ZS",
    "GC.REV.SOCL.ZS",
    "GC.REV.GOTR.ZS",
    "GC.XPN.INTP.RV.ZS",
    "SE.XPD.TOTL.GD.ZS",
    "SH.XPD.GHED.GD.ZS",
];
/// What measures a government's spending where its revenue does not belong to its balance: general
/// government consumption, the central government's expense and its net investment in nonfinancial
/// assets, and the oil and gas rents that tell oil states apart, all over GDP.
pub const SPENDING: [&str; 5] = [
    "NE.CON.GOVT.ZS",
    "GC.XPN.TOTL.GD.ZS",
    "GC.NFN.TOTL.GD.ZS",
    "NY.GDP.PETR.RT.ZS",
    "NY.GDP.NGAS.RT.ZS",
];
/// GDP in local currency, for the debt of one year over the GDP of the next.
pub const GDP: &str = "NY.GDP.MKTP.CN";

/// The Global Military Spending Dataset's military burden, percent of GDP. WDI's series is SIPRI's,
/// whose terms bar commercial use (ADR 0984).
pub const MILITARY: &str = "gmsd_military_burden.csv";

/// The curated VAT rates, `vat_rates_Y.toml` for the origin Y.
pub const VAT_RATES: &str = "vat_rates";
const SHADOW_NAMES: &str = include_str!("../../config/shadow_names.toml");

/// Instruments, in the order of `ceteris_econ::fiscal`.
const INCOME: usize = 0;
const PAYROLL: usize = 1;
pub(crate) const VAT: usize = 2;
const CORPORATE: usize = 3;
const TARIFFS: usize = 4;
const EXCISES: usize = 5;
const ROYALTIES: usize = 6;
/// Tax instruments, seigniorage last.
pub const INSTRUMENTS: usize = 8;

/// Spending categories, in the order of `ceteris_econ::fiscal`.
const PENSIONS: usize = 0;
const HEALTH: usize = 1;
const EDUCATION: usize = 2;
const SOCIAL: usize = 3;
const DEFENCE: usize = 4;
const INFRASTRUCTURE: usize = 5;
const GENERAL: usize = 7;
/// Spending categories, energy subsidies included.
pub const CATEGORIES: usize = 8;
/// The categories no global series measures, split as a donor's (ADR 0888).
const RESIDUAL: [usize; 4] = [PENSIONS, SOCIAL, INFRASTRUCTURE, GENERAL];
/// The COFOG groups split out of their divisions.
const GROUPS: [(&str, &str); 4] = [
    ("GF0107", "GF01"),
    ("GF0403", "GF04"),
    ("GF1002", "GF10"),
    ("GF1003", "GF10"),
];

/// Government consumption, expense or revenue over GDP outside this range is an error of unit in the
/// source: WDI has Sudan's revenue of 1999 at eight times GDP and Venezuela's consumption at zero.
const PLAUSIBLE: std::ops::RangeInclusive<f64> = 0.01..=1.0;
/// Oil and gas rents over GDP above which a country takes its taxes from another oil state.
const OIL_STATE: f64 = 0.1;

/// Values of source economies by year.
type Series = BTreeMap<String, ByYear>;

/// One source's codes, as shares of GDP, percent or money as the field says.
type Codes = BTreeMap<String, Series>;

/// Everything the tables are built from, by source economy.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inputs {
    /// Revenue by OECD code, percent of GDP.
    pub revenue: Codes,
    /// `T_NTR_BA` rents and royalties and `T_NONTAX`, percent of GDP.
    pub non_tax: Codes,
    /// Combined statutory corporate rate, percent.
    pub corporate_rate: Series,
    /// Standard VAT rate on 1 January of the origin, percent.
    pub vat_rate: BTreeMap<String, f64>,
    /// Expenditure by function in money: Eurostat's countries, then the OECD's others.
    pub functions: [Codes; 2],
    /// Revenue by transaction in money (`OTR`, `D45`, `D2`, `D5`, `D61`, `D91`), calendar labels
    /// by [`fiscal_years`]' `accounts`.
    pub accounts: Codes,
    /// Eurostat's `D45REC` and `TR` in money, and `TR` in percent of GDP as `TR_PC`.
    pub main: Codes,
    /// `ggdy`, `pby` and `fby`, percent of GDP.
    pub fiscal_space: Codes,
    /// Shadow economy over official GDP.
    pub shadow: Series,
    /// The [`WDI`] and [`SPENDING`] series and [`GDP`], by indicator.
    pub wdi: Codes,
    /// Military spending, percent of GDP.
    pub military: Series,
}

/// The mapping from pack countries to the sources and their donors.
pub struct Places<'a> {
    /// Pack countries and their sovereigns.
    pub countries: &'a [(String, String)],
    /// World Bank code to name, as `parts` reads it.
    pub iso: &'a Names,
    /// Income and region, for the donors.
    pub obs: &'a Observed,
    /// GDP of source economies, the weight of a pack country's parts.
    pub gdp: &'a BTreeMap<String, f64>,
    /// Oil, gas, coal and other mining (goods 1 and 2) in each pack country's value added.
    pub mining: &'a BTreeMap<String, f64>,
}

/// A pack country's row of the three tables, amounts over the origin year's GDP.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// 2000 revenue by instrument.
    pub revenue: [f64; INSTRUMENTS],
    /// The part of the VAT instrument no published rate prices (ADR 0904).
    pub unrated: f64,
    /// VAT and corporate rate as fractions, zero where none is published.
    pub rate: [f64; 2],
    /// Shadow economy over official GDP.
    pub informality: f64,
    /// Year of the taxes, 0 for a donor's.
    pub revenue_year: i64,
    /// Year of the royalties, 0 for a donor's.
    pub royalty_year: i64,
    /// The taxes are a donor's.
    pub revenue_imputed: bool,
    /// WDI's tax groups are split as a donor's.
    pub revenue_split: bool,
    /// Unallocated income taxes are split as a donor's (ADR 0982).
    pub income_split: bool,
    /// The royalties follow a donor's ratio to mining.
    pub royalty_imputed: bool,
    /// The informality is a donor's.
    pub informality_imputed: bool,
    /// Total revenue less the instruments.
    pub other_revenue: f64,
    /// No source has total revenue of the balance's year: it is a donor's, or what closes the
    /// budget at the spending that government consumption gives.
    pub other_revenue_imputed: bool,
    /// Gross debt at the end of the year before the origin.
    pub debt: f64,
    /// No source has the debt, and it is zero.
    pub debt_missing: bool,
    /// Primary balance of the origin year.
    pub primary_balance: f64,
    /// It is a donor's.
    pub primary_balance_imputed: bool,
    /// Interest over the debt, a year.
    pub interest_rate: f64,
    /// The interest is net, primary less overall balance.
    pub interest_net: bool,
    /// The rate is a donor's.
    pub interest_imputed: bool,
    /// Primary spending by category.
    pub spending: [f64; CATEGORIES],
    /// Year of its composition.
    pub spending_year: i64,
    /// The composition is the country's own expenditure by function.
    pub cofog: bool,
    /// Categories in a donor's proportions.
    pub spending_imputed: [bool; CATEGORIES],
    /// Some value rests on one of two overlapping fiscal years (ADR 0907).
    pub fiscal_year_single: bool,
}

/// Taxes of one source economy, over GDP.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Taxes {
    revenue: [f64; INSTRUMENTS],
    unrated: f64,
    /// VAT proper, which a published rate needs above zero (ADR 0904).
    vat: f64,
    /// General taxes on goods and services and excises over all taxes on goods and services.
    goods: [f64; 2],
    /// Every tax and social contribution.
    total: f64,
    year: i64,
    single: bool,
    /// The WDI groups are split as a donor's.
    split: bool,
    /// Income taxes the source allocates to nobody are split as a donor's.
    income_split: bool,
}

/// The value a series has for `code` on calendar years.
fn dated(series: Option<&Series>, rules: &Rules, code: &str, year: i64) -> Option<Dated> {
    latest(rules.get(code), series?.get(code)?, year)
}

/// The value of calendar year `year` alone, zero where the source has none.
fn at(codes: &Codes, code: &str, rules: &Rules, area: &str, year: i64) -> f64 {
    codes
        .get(code)
        .and_then(|s| fiscal_years::at(rules.get(area), s.get(area)?, year))
        .map_or(0.0, |d| d.value)
}

/// Revenue Statistics by source economy: every code of the latest year with a total.
fn own_taxes(inputs: &Inputs, rules: &Rules, year: i64) -> BTreeMap<String, Taxes> {
    let Some(totals) = inputs.revenue.get("_T") else {
        return BTreeMap::new();
    };
    totals
        .keys()
        .filter_map(|area| {
            let total = dated(Some(totals), rules, area, year)?;
            let v = |code: &str| at(&inputs.revenue, code, rules, area, total.year) / 100.0;
            let mut revenue = [0.0; INSTRUMENTS];
            // taxes the source cannot allocate between persons and corporations follow the
            // country's own split (ADR 0982)
            let (person, company) = (v("T_1100"), v("T_1200"));
            if person + company > 0.0 {
                let scale = 1.0 + v("T_1300") / (person + company);
                (revenue[INCOME], revenue[CORPORATE]) = (person * scale, company * scale);
            }
            revenue[PAYROLL] = v("T_2000") + v("T_3000");
            revenue[VAT] = v("T_5110");
            revenue[TARIFFS] = v("T_5123") + v("T_5124");
            revenue[EXCISES] = v("T_5121");
            let goods = v("T_5100");
            let share = |x: f64| if goods > 0.0 { x / goods } else { 0.0 };
            Some((
                area.clone(),
                Taxes {
                    revenue,
                    unrated: v("T_5112") + v("T_5113"),
                    vat: v("T_5111"),
                    goods: [share(revenue[VAT]), share(revenue[EXCISES])],
                    total: total.value / 100.0,
                    year: total.year,
                    single: total.single,
                    ..Taxes::default()
                },
            ))
        })
        .collect()
}

/// The GDP-weighted mean over the source economies `of` that `value` has, with whether any.
fn combine(
    of: &[String],
    gdp: &BTreeMap<String, f64>,
    value: impl Fn(&str) -> Option<f64>,
) -> Option<f64> {
    let found: Vec<(f64, f64)> = of
        .iter()
        .filter_map(|p| Some((value(p)?, gdp.get(p).copied().unwrap_or(1.0))))
        .collect();
    let [(one, _)] = found[..] else {
        let weight: f64 = found.iter().map(|x| x.1).sum();
        return (!found.is_empty()).then(|| found.iter().map(|(v, w)| v * w).sum::<f64>() / weight);
    };
    Some(one)
}

/// Primary spending by category over its sum, from expenditure by function.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Functions {
    share: [f64; CATEGORIES],
    /// Interest (01.7) over total expenditure.
    interest: f64,
    year: i64,
    single: bool,
}

/// Each group's share of its division by source economy, in the latest year from the window that
/// reports both (ADR 0892), formed within each fiscal year (ADR 0907).
fn group_shares(functions: &Codes, rules: &Rules, year: i64) -> [BTreeMap<String, f64>; 4] {
    GROUPS.map(|(group, division)| {
        let (Some(g), Some(d)) = (functions.get(group), functions.get(division)) else {
            return BTreeMap::new();
        };
        g.iter()
            .filter_map(|(area, by_year)| {
                let ratio: ByYear = by_year
                    .iter()
                    .filter_map(|(y, x)| {
                        let whole = d.get(area)?.get(y).filter(|w| **w > 0.0)?;
                        Some((*y, x / whole))
                    })
                    .collect();
                Some((area.clone(), latest(rules.get(area), &ratio, year)?.value))
            })
            .collect()
    })
}

/// The three tables' rows, in `places.countries` order, and what each country rests on.
///
/// # Errors
///
/// A country no source and no donor gives a value, a group no country reports (ADR 0892), and
/// primary spending at or below zero or above GDP.
pub fn rows(inputs: &Inputs, places: &Places, year: i64) -> Result<(Vec<Row>, String), String> {
    let years = fiscal_years::parse(fiscal_years::CONFIG)?;
    let (revenue_rules, account_rules, gfs, space, health) = (
        &years["revenue"],
        &years["accounts"],
        &years["gfs"],
        &years["fiscal_space"],
        &years["health"],
    );
    let none = Rules::new();
    let empty = BTreeMap::new();
    let own = own_taxes(inputs, revenue_rules, year);
    // a donor by P2's rule for a source economy or a pack country
    let donor_among = |code: &str, sovereign: &str, keys: &BTreeMap<String, ()>| {
        country_donor(code, sovereign, keys, places.obs, places.iso)
    };
    let keys = |it: &mut dyn Iterator<Item = &String>| -> BTreeMap<String, ()> {
        it.map(|k| (k.clone(), ())).collect()
    };
    let wdi = |indicator: &str, rules: &Rules, area: &str| {
        dated(inputs.wdi.get(indicator), rules, area, year).map(|d| Dated {
            value: d.value / 100.0,
            ..d
        })
    };
    let plausible = |d: &Dated| PLAUSIBLE.contains(&d.value);
    // central government's revenue, the base of WDI's other shares of it
    let central = |area: &str| wdi(WDI[0], gfs, area).filter(plausible);

    // taxes: Revenue Statistics, else WDI's groups split as a donor's
    let whole = keys(
        &mut own
            .iter()
            .filter(|(_, t)| {
                t.revenue[INCOME] > 0.0
                    && t.revenue[CORPORATE] > 0.0
                    && t.goods[0] + t.goods[1] > 0.0
            })
            .map(|(k, _)| k),
    );
    let mut taxes = own.clone();
    let rents = |area: &str| -> f64 {
        let of = |i: usize| wdi(SPENDING[i], &none, area).map_or(0.0, |d| d.value);
        of(3) + of(4)
    };
    let oil_state =
        |of: &[String]| combine(of, places.gdp, |p| Some(rents(p))).is_some_and(|r| r > OIL_STATE);
    // what persons pay of taxes on income: a donor's share, and in an oil state at most what the
    // donor's persons pay over GDP, since most of it comes from oil companies (ADR 1321)
    let persons = |area: &str, income: f64| -> Result<f64, String> {
        let d = own[&donor_among(area, area, &whole)?].revenue;
        let share = income * d[INCOME] / (d[INCOME] + d[CORPORATE]);
        Ok(if oil_state(&[area.to_owned()]) {
            share.min(d[INCOME])
        } else {
            share
        })
    };
    for (area, t) in &mut taxes {
        let whole = at(&inputs.revenue, "T_1300", revenue_rules, area, t.year) / 100.0;
        if t.revenue[INCOME] + t.revenue[CORPORATE] == 0.0 && whole > 0.0 {
            let paid = persons(area, whole)?;
            (t.revenue[INCOME], t.revenue[CORPORATE]) = (paid, whole - paid);
            t.income_split = true;
        }
    }
    for area in inputs.wdi.get(WDI[0]).unwrap_or(&empty).keys() {
        if own.contains_key(area) {
            continue;
        }
        let Some(total) = central(area) else {
            continue;
        };
        let of = |i: usize| at(&inputs.wdi, WDI[i], gfs, area, total.year) / 100.0 * total.value;
        let (income, goods) = (of(1), of(2));
        if income + goods == 0.0 {
            continue;
        }
        let d = own[&donor_among(area, area, &whole)?];
        let paid = persons(area, income)?;
        let mut revenue = [0.0; INSTRUMENTS];
        revenue[INCOME] = paid;
        revenue[CORPORATE] = income - paid;
        revenue[PAYROLL] = of(4);
        revenue[VAT] = goods * d.goods[0];
        revenue[EXCISES] = goods * d.goods[1];
        revenue[TARIFFS] = of(3);
        taxes.insert(
            area.clone(),
            Taxes {
                revenue,
                total: total.value,
                year: total.year,
                single: total.single,
                split: true,
                ..Taxes::default()
            },
        );
    }
    // an oil state's taxes are another oil state's: with its neighbours' it would collect a third
    // of GDP where it collects almost nothing
    let alike = |of: &[String], all: &BTreeMap<String, ()>| -> BTreeMap<String, ()> {
        let same = |a: &&String| oil_state(std::slice::from_ref(*a)) == oil_state(of);
        let found = keys(&mut all.keys().filter(same));
        if found.is_empty() { all.clone() } else { found }
    };
    let tax_donors = keys(&mut taxes.keys());

    // rents and royalties: the regional editions, else D.45 (ADR 0903), scaled in its own accounts
    let mut royalties: BTreeMap<String, Dated> = BTreeMap::new();
    let royalty_series = inputs.non_tax.get("T_NTR_BA");
    for area in royalty_series.unwrap_or(&empty).keys() {
        if let Some(d) = dated(royalty_series, revenue_rules, area, year) {
            royalties.insert(
                area.clone(),
                Dated {
                    value: d.value / 100.0,
                    ..d
                },
            );
        }
    }
    // total revenue and rent over GDP from the national accounts
    let mut total_revenue: BTreeMap<String, f64> = BTreeMap::new();
    let mut rent = |area: &str, d: Dated| {
        royalties.entry(area.to_owned()).or_insert(d);
    };
    if let Some(percent) = inputs.main.get("TR_PC") {
        for area in percent.keys() {
            let Some(total) = dated(Some(percent), &none, area, year) else {
                continue;
            };
            total_revenue.insert(area.clone(), total.value / 100.0);
            let money = |code: &str| inputs.main.get(code)?.get(area)?.get(&total.year).copied();
            if let (Some(r), Some(t)) = (money("D45REC"), money("TR")) {
                rent(
                    area,
                    Dated {
                        value: r / t * total.value / 100.0,
                        ..total
                    },
                );
            }
        }
    }
    // every fault is named, not the first alone: the files are read on the owner's machine
    let mut faults = Vec::new();
    if let Some(otr) = inputs.accounts.get("OTR") {
        for area in otr.keys() {
            let (Some(total), Some(t)) =
                (dated(Some(otr), account_rules, area, year), own.get(area))
            else {
                continue;
            };
            let money = |code: &str| at(&inputs.accounts, code, account_rules, area, total.year);
            let tax = ["D2", "D5", "D61", "D91"]
                .iter()
                .map(|c| money(c))
                .sum::<f64>();
            if money("D2") <= 0.0 || money("D5") <= 0.0 {
                faults.push(format!(
                    "{ACCOUNTS}: {area} has revenue but no taxes D2 and D5"
                ));
                continue;
            }
            // Revenue Statistics gives the same taxes over GDP
            let scale = t.total / tax;
            total_revenue
                .entry(area.clone())
                .or_insert(total.value * scale);
            if inputs
                .accounts
                .get("D45")
                .is_some_and(|s| s.contains_key(area))
            {
                rent(
                    area,
                    Dated {
                        value: money("D45") * scale,
                        ..total
                    },
                );
            }
        }
    }

    // spending by function: Eurostat's countries, then the OECD's others
    let mut functions: BTreeMap<String, Functions> = BTreeMap::new();
    for (source, rules) in inputs.functions.iter().zip([&none, account_rules]) {
        let groups = group_shares(source, rules, year);
        let reporting: Vec<BTreeMap<String, ()>> =
            groups.iter().map(|g| keys(&mut g.keys())).collect();
        let Some(all) = source.get("_T") else {
            continue;
        };
        for area in all.keys() {
            if functions.contains_key(area) {
                continue;
            }
            let Some(total) = dated(Some(all), rules, area, year) else {
                continue;
            };
            let v = |code: &str| at(source, code, rules, area, total.year);
            let mut share = [0.0; 4];
            for (i, s) in share.iter_mut().enumerate() {
                *s = match groups[i].get(area) {
                    Some(&own) => own,
                    None if reporting[i].is_empty() => {
                        return Err(format!("no country reports COFOG group {}", GROUPS[i].0));
                    }
                    None => groups[i][&donor_among(area, area, &reporting[i])?],
                };
            }
            let [interest, energy, old_age, survivors] = share;
            let mut c = [0.0; CATEGORIES];
            c[PENSIONS] = v("GF10") * (old_age + survivors);
            c[SOCIAL] = v("GF10") - c[PENSIONS];
            c[HEALTH] = v("GF07");
            c[EDUCATION] = v("GF09");
            c[DEFENCE] = v("GF02");
            c[INFRASTRUCTURE] = v("GF04") * (1.0 - energy) + v("GF05") + v("GF06");
            c[GENERAL] = v("GF01") * (1.0 - interest) + v("GF03") + v("GF08");
            let primary: f64 = c.iter().sum();
            if primary <= 0.0 {
                faults.push(format!("COFOG: {area} has no primary spending"));
                continue;
            }
            functions.insert(
                area.clone(),
                Functions {
                    share: c.map(|x| x / primary),
                    interest: v("GF01") * interest / total.value,
                    year: total.year,
                    single: total.single,
                },
            );
        }
    }
    let function_donors = keys(&mut functions.keys());

    let space_value = |series: &str, area: &str| {
        dated(inputs.fiscal_space.get(series), space, area, year).map(|d| Dated {
            value: d.value / 100.0,
            ..d
        })
    };
    // gross debt on 31 December before the origin over the origin's GDP
    let debt_of = |area: &str| -> Option<f64> {
        let s = inputs.fiscal_space.get("ggdy")?.get(area)?;
        let before = fiscal_years::at(space.get(area), s, year - 1)?.value / 100.0;
        let gdp = inputs.wdi.get(GDP).and_then(|g| g.get(area));
        let growth = gdp.and_then(|g| Some(g.get(&(year - 1))? / g.get(&year)?));
        Some(before * growth.unwrap_or(1.0))
    };
    // interest over that debt: general government's own 01.7, else central government's in WDI
    // over its own revenue, else primary less overall balance
    let interest_of = |area: &str| -> Option<(f64, bool)> {
        let debt = debt_of(area).filter(|d| *d > 0.0)?;
        let overall = space_value("fby", area);
        let gross = functions
            .get(area)
            .and_then(|f| Some(f.interest * (total_revenue.get(area)? - overall?.value)))
            .or_else(|| Some(wdi(WDI[6], gfs, area)?.value * central(area)?.value));
        if let Some(i) = gross {
            return Some((i / debt, false));
        }
        let net = space_value("pby", area)?.value - overall?.value;
        Some((net.max(0.0) / debt, true))
    };
    let areas: BTreeSet<&String> = inputs
        .fiscal_space
        .values()
        .flat_map(BTreeMap::keys)
        .collect();
    let interest_donors = keys(&mut areas.iter().copied().filter(|a| interest_of(a).is_some()));
    // total revenue, where it is of the balance's year: between 1998 and 2000 the revenue of an
    // oil state can double
    let total_of = |area: &str| -> Option<f64> {
        if let Some(&t) = total_revenue.get(area) {
            return Some(t);
        }
        let balance = space_value("pby", area).map_or(year, |b| b.year);
        let same = |d: &Dated| d.year == balance;
        let t = taxes.get(area)?;
        if t.split {
            return central(area).filter(same).map(|d| d.value);
        }
        let non_tax = dated(inputs.non_tax.get("T_NONTAX"), revenue_rules, area, year)
            .filter(same)
            .map(|d| d.value / 100.0)
            .or_else(|| Some(wdi(WDI[5], gfs, area)?.value * central(area).filter(same)?.value))?;
        Some(t.total + non_tax)
    };
    let consumption = |area: &str| wdi(SPENDING[0], &none, area).filter(plausible);
    // primary spending in a country's latest central government accounts, and their year
    let accounts_of = |area: &str| -> Option<Dated> {
        let revenue = central(area)?;
        let of = |code: &str| {
            let series = inputs.wdi.get(code)?.get(area)?;
            fiscal_years::at(gfs.get(area), series, revenue.year).map(|d| d.value / 100.0)
        };
        let value = of(SPENDING[1])? + of(SPENDING[2])? - of(WDI[6])? * revenue.value;
        (value > 0.0).then_some(Dated { value, ..revenue })
    };
    // that spending over government consumption of the same year
    let own_ratio = |area: &str| -> Option<f64> {
        let spent = accounts_of(area)?;
        let bought = inputs.wdi.get(SPENDING[0])?.get(area)?.get(&spent.year)? / 100.0;
        PLAUSIBLE.contains(&bought).then(|| spent.value / bought)
    };
    // the middle one of the countries without accounts of general government, like those it is for;
    // a source's own groups of countries have no region
    let mut ratios: Vec<f64> = inputs
        .wdi
        .get(SPENDING[1])
        .unwrap_or(&empty)
        .keys()
        .filter(|a| !total_revenue.contains_key(*a) && places.obs.region.contains_key(*a))
        .filter_map(|a| own_ratio(a))
        .collect();
    ratios.sort_by(f64::total_cmp);
    let middle = ratios.get(ratios.len() / 2).copied();
    let consumers = keys(
        &mut inputs
            .wdi
            .get(SPENDING[0])
            .unwrap_or(&empty)
            .keys()
            .filter(|a| consumption(a).is_some()),
    );
    let spending_of = |area: &str| -> Option<f64> {
        Some(consumption(area)?.value * own_ratio(area).or(middle)?)
    };
    // the workbook's balance, else the one in the origin year's own accounts
    let balance_of = |area: &str| -> Option<f64> {
        let own = || {
            let spent = accounts_of(area).filter(|s| s.year == year)?;
            Some(central(area)?.value - spent.value)
        };
        space_value("pby", area).map(|b| b.value).or_else(own)
    };
    let balance_donors = keys(&mut areas.iter().copied().filter(|a| balance_of(a).is_some()));
    // revenue outside the instruments, for the donors of countries whose taxes alone are known
    let other_of = |area: &str| -> Option<f64> {
        let named: f64 = taxes.get(area)?.revenue.iter().sum::<f64>()
            + royalties.get(area).map_or(0.0, |r| r.value);
        Some((total_of(area)? - named).max(0.0))
    };
    let other_donors = keys(&mut own.keys().filter(|a| other_of(a).is_some()));
    let shadow_of = |area: &str| dated(Some(&inputs.shadow), &none, area, year);
    let shadow_donors = keys(&mut inputs.shadow.keys().filter(|a| shadow_of(a).is_some()));
    // royalties per unit of mining, for the donors of countries without a value
    let mining: BTreeMap<String, f64> = places
        .countries
        .iter()
        .filter_map(|(code, _)| match &parts(code, places.iso)[..] {
            [one] => Some((one.clone(), *places.mining.get(code)?)),
            _ => None,
        })
        .collect();
    let royalty_donors = keys(
        &mut royalties
            .keys()
            .filter(|a| mining.get(*a).is_some_and(|m| *m > 0.0)),
    );
    let measured: [(usize, Option<&Series>, &Rules); 3] = [
        (EDUCATION, inputs.wdi.get(WDI[7]), &none),
        (HEALTH, inputs.wdi.get(WDI[8]), health),
        (DEFENCE, Some(&inputs.military), &none),
    ];
    let measure = |series, rules, area: &str| Some(dated(series, rules, area, year)?.value / 100.0);
    let measured_donors = measured.map(|(_, series, rules)| {
        let areas = series.unwrap_or(&empty).keys();
        keys(&mut areas.filter(|a| measure(series, rules, a).is_some()))
    });

    let row_of = |(code, sovereign): &(String, String)| -> Result<Row, String> {
        let fail = |e: String| format!("fiscal: {code}: {e}");
        let of = parts(code, places.iso);
        let mean = |f: &dyn Fn(&str) -> Option<f64>| combine(&of, places.gdp, f);
        let donor = |keys: &BTreeMap<String, ()>| donor_among(code, sovereign, keys).map_err(fail);
        let mut row = Row::default();

        // the donor stands in for every part that has no taxes
        let known: Vec<String> = of
            .iter()
            .filter(|p| taxes.contains_key(*p))
            .cloned()
            .collect();
        row.revenue_imputed = known.is_empty();
        let from = if known.is_empty() {
            vec![donor(&alike(&of, &tax_donors))?]
        } else {
            known
        };
        let tax = |f: &dyn Fn(&Taxes) -> f64| {
            combine(&from, places.gdp, |p| Some(f(&taxes[p]))).expect("a country with taxes")
        };
        for (i, r) in row.revenue.iter_mut().enumerate() {
            *r = tax(&|t| t.revenue[i]);
        }
        row.revenue_year = if row.revenue_imputed {
            0
        } else {
            taxes[&from[0]].year
        };
        row.revenue_split = from.iter().any(|p| taxes[p].split);
        row.income_split = from.iter().any(|p| taxes[p].income_split);
        row.fiscal_year_single = from.iter().any(|p| taxes[p].single);
        if !row.revenue_imputed && !row.revenue_split {
            // a rate prices VAT receipts only where the country has some, and the receipts of
            // parts without one are unrated beside a part's rate (ADR 0904)
            let rated = |p: &str| {
                inputs
                    .vat_rate
                    .get(p)
                    .filter(|_| taxes[p].vat > 0.0)
                    .copied()
            };
            let rate = combine(&from, places.gdp, rated);
            row.rate[0] = rate.unwrap_or(0.0) / 100.0;
            row.unrated = combine(&from, places.gdp, |p| {
                let whole = rate.is_some() && rated(p).is_none();
                Some(if whole {
                    taxes[p].revenue[VAT]
                } else {
                    taxes[p].unrated
                })
            })
            .expect("a country with taxes");
        }
        row.rate[1] =
            mean(&|p| inputs.corporate_rate.get(p)?.get(&year).copied()).unwrap_or(0.0) / 100.0;

        row.revenue[ROYALTIES] = match mean(&|p| Some(royalties.get(p)?.value)) {
            Some(r) => {
                let found = of.iter().find_map(|p| royalties.get(p)).expect("a value");
                row.royalty_year = found.year;
                row.fiscal_year_single |= found.single;
                r
            }
            None => {
                row.royalty_imputed = true;
                let d = donor(&royalty_donors)?;
                let own = places.mining.get(code).copied().unwrap_or(0.0);
                royalties[&d].value / mining[&d] * own
            }
        };
        row.informality = match mean(&|p| Some(shadow_of(p)?.value)) {
            Some(s) => s,
            None => {
                row.informality_imputed = true;
                shadow_of(&donor(&shadow_donors)?)
                    .expect("a donor has it")
                    .value
            }
        };

        row.primary_balance = match mean(&balance_of) {
            Some(b) => b,
            None => {
                row.primary_balance_imputed = true;
                balance_of(&donor(&balance_donors)?).expect("a donor has it")
            }
        };
        // the total less the instruments, where the source has it; else a donor's, if that is the
        // smaller part of revenue
        let named: f64 = row.revenue.iter().sum();
        let total = if row.revenue_imputed {
            None
        } else {
            mean(&total_of)
        };
        let taxed = |p: &String| own.get(p).is_some_and(|t| t.year == year);
        let other = match total {
            Some(t) => Some((t - named).max(0.0)),
            None if !row.revenue_imputed && !oil_state(&of) && from.iter().all(taxed) => {
                Some(other_of(&donor(&other_donors)?).expect("a donor has it"))
            }
            None => None,
        };
        // a government spends what it consumes and more: revenue that does not pay for it misses
        // grants or a part of government
        let bought = mean(&|p| consumption(p).map(|g| g.value));
        let pays = |o: &f64| bought.is_none_or(|b| named + o - row.primary_balance >= b);
        let other = other.filter(pays);
        row.other_revenue_imputed = total.is_none() || other.is_none();
        row.other_revenue = match other {
            Some(o) => o,
            None => {
                // the revenue that pays for the spending and leaves the balance
                let spending = match mean(&spending_of) {
                    Some(s) => s,
                    None => {
                        let middle =
                            middle.ok_or_else(|| fail("no country's spending is known".into()))?;
                        let d = donor(&alike(&of, &consumers))?;
                        consumption(&d).expect("a donor has it").value * middle
                    }
                };
                let revenue = (spending + row.primary_balance).max(0.0);
                if row.revenue_imputed && named > revenue {
                    // a donor's taxes give way to the country's own spending (ADR 1319)
                    let scale = revenue / named;
                    row.revenue.iter_mut().for_each(|r| *r *= scale);
                }
                (revenue - named).max(0.0)
            }
        };

        match mean(&debt_of) {
            Some(d) => row.debt = d,
            None => row.debt_missing = true,
        }
        // parts weigh by their debts, whose interest it is (ADR 0893)
        let parts: Vec<(f64, bool, f64)> = of
            .iter()
            .filter_map(|p| {
                let (rate, net) = interest_of(p)?;
                let gdp = places.gdp.get(p).copied().unwrap_or(1.0);
                Some((rate, net, debt_of(p)? * gdp))
            })
            .collect();
        let owed: f64 = parts.iter().map(|p| p.2).sum();
        (row.interest_rate, row.interest_net) = match parts[..] {
            [(rate, net, _)] => (rate, net),
            [_, ..] => (
                parts.iter().map(|p| p.0 * p.2).sum::<f64>() / owed,
                parts.iter().any(|p| p.1),
            ),
            [] => {
                row.interest_imputed = true;
                let d = donor(&interest_donors)?;
                (interest_of(&d).expect("a donor has it").0, false)
            }
        };

        // spending: the level closes the budget, the composition is COFOG's or a donor's
        let level = row.revenue.iter().sum::<f64>() + row.other_revenue - row.primary_balance;
        if !(level > 0.0 && level <= 1.0) {
            return Err(fail(format!("primary spending of {level} of GDP")));
        }
        if let Some(f) = of.iter().find_map(|p| functions.get(p)) {
            row.spending = std::array::from_fn(|i| {
                level * mean(&|p| Some(functions.get(p)?.share[i])).expect("a part has it")
            });
            (row.spending_year, row.cofog) = (f.year, true);
            row.fiscal_year_single |= f.single;
        } else {
            let share = functions[&donor(&function_donors)?].share;
            row.spending_year = year;
            for (&(i, series, rules), donors) in measured.iter().zip(&measured_donors) {
                let value = |p: &str| measure(series, rules, p);
                row.spending[i] = match mean(&value) {
                    Some(v) => v,
                    None => {
                        row.spending_imputed[i] = true;
                        value(&donor(donors)?).expect("a donor has it")
                    }
                };
            }
            let rest = level - row.spending.iter().sum::<f64>();
            if rest > 0.0 {
                let whole: f64 = RESIDUAL.iter().map(|&i| share[i]).sum();
                for i in RESIDUAL {
                    row.spending[i] = rest * share[i] / whole;
                    row.spending_imputed[i] = true;
                }
            } else {
                // the measured three exceed all primary spending: they come from other accounts,
                // so the donor's composition stands for every category
                row.spending = share.map(|s| s * level);
                row.spending_imputed = std::array::from_fn(|i| share[i] > 0.0);
            }
        }
        Ok(row)
    };
    let mut out = Vec::with_capacity(places.countries.len());
    for country in places.countries {
        match row_of(country) {
            Ok(row) => out.push(row),
            Err(e) => faults.push(e),
        }
    }
    if !faults.is_empty() {
        return Err(faults.join("; "));
    }
    let mut report = report(places.countries, &out, year);
    if let Some(middle) = middle {
        report.push_str(&format!(
            "; spending over government consumption {middle:.3}, the middle one of {}",
            ratios.len()
        ));
    }
    Ok((out, report))
}

/// One line on what the tables rest on.
fn report(countries: &[(String, String)], rows: &[Row], year: i64) -> String {
    let count = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count();
    let names = |f: &dyn Fn(&Row) -> bool| -> String {
        let v: Vec<&str> = countries
            .iter()
            .zip(rows)
            .filter(|(_, r)| f(r))
            .map(|((c, _), _)| c.as_str())
            .collect();
        v.join(" ")
    };
    format!(
        "fiscal {year}: {} countries; taxes from Revenue Statistics {}, WDI groups {}, donors {}; \
         VAT rates {}, corporate rates {}; royalties of donors {}, informality of donors {}; \
         spending by COFOG {}; revenue of donors or from the spending: {}; no debt: {}; interest net {}, of donors {}; one fiscal year of two: \
         {}; tax years before {year}: {}",
        rows.len(),
        count(&|r| !r.revenue_imputed && !r.revenue_split),
        count(&|r| r.revenue_split),
        count(&|r| r.revenue_imputed),
        count(&|r| r.rate[0] > 0.0),
        count(&|r| r.rate[1] > 0.0),
        count(&|r| r.royalty_imputed),
        count(&|r| r.informality_imputed),
        count(&|r| r.cofog),
        names(&|r| r.other_revenue_imputed),
        names(&|r| r.debt_missing),
        count(&|r| r.interest_net),
        count(&|r| r.interest_imputed),
        names(&|r| r.fiscal_year_single),
        names(&|r| !r.revenue_imputed && r.revenue_year < year),
    )
}

/// The columns of the three tables, in [`TABLES`] order.
pub fn columns(rows: &[Row]) -> [Vec<(String, ArrayRef)>; 3] {
    let floats = |v: Vec<f64>| -> ArrayRef { Arc::new(Float64Array::from(v)) };
    let flags = |v: Vec<bool>| -> ArrayRef { Arc::new(BooleanArray::from(v)) };
    let year = |y: i64| u16::try_from(y).expect("a year fits u16");
    let keys = |second: &str, n: usize| -> Vec<(String, ArrayRef)> {
        let all = || (0..rows.len()).flat_map(move |c| (0..n).map(move |i| (c, i)));
        let country = UInt32Array::from_iter_values(all().map(|(c, _)| c as u32));
        let key = UInt8Array::from_iter_values(all().map(|(_, i)| i as u8));
        vec![
            ("country".into(), Arc::new(country)),
            (second.into(), Arc::new(key)),
        ]
    };
    fn cells<T>(rows: &[Row], n: usize, f: impl Fn(&Row, usize) -> T) -> Vec<T> {
        let f = &f;
        rows.iter()
            .flat_map(|r| (0..n).map(move |i| f(r, i)))
            .collect()
    }
    let informal = |i: usize| [INCOME, PAYROLL, VAT, CORPORATE, EXCISES].contains(&i);
    let rate = |r: &Row, i: usize| match i {
        VAT => r.rate[0],
        CORPORATE => r.rate[1],
        _ => 0.0,
    };
    let inst = INSTRUMENTS;
    let mut revenue = keys("instrument", inst);
    revenue.extend([
        (
            "revenue".into(),
            floats(cells(rows, inst, |r, i| r.revenue[i])),
        ),
        (
            "unrated_revenue".into(),
            floats(cells(
                rows,
                inst,
                |r, i| if i == VAT { r.unrated } else { 0.0 },
            )),
        ),
        ("statutory_rate".into(), floats(cells(rows, inst, rate))),
        (
            "rate_published".into(),
            flags(cells(rows, inst, |r, i| rate(r, i) > 0.0)),
        ),
        (
            "informality".into(),
            floats(cells(rows, inst, |r, i| {
                if informal(i) { r.informality } else { 0.0 }
            })),
        ),
        (
            "year".into(),
            Arc::new(UInt16Array::from(cells(rows, inst, |r, i| {
                year(if i == ROYALTIES {
                    r.royalty_year
                } else {
                    r.revenue_year
                })
            }))),
        ),
        (
            "revenue_imputed".into(),
            flags(cells(rows, inst, |r, i| {
                if i == ROYALTIES {
                    r.royalty_imputed
                } else {
                    r.revenue_imputed
                }
            })),
        ),
        (
            "revenue_split".into(),
            flags(cells(rows, inst, |r, i| {
                let income = [INCOME, CORPORATE].contains(&i);
                (r.revenue_split && (income || [VAT, EXCISES].contains(&i)))
                    || (r.income_split && income)
            })),
        ),
        (
            "informality_imputed".into(),
            flags(cells(rows, inst, |r, i| {
                r.informality_imputed && informal(i)
            })),
        ),
    ]);
    let float = |f: fn(&Row) -> f64| floats(rows.iter().map(f).collect());
    let flag = |f: fn(&Row) -> bool| flags(rows.iter().map(f).collect());
    let country = UInt32Array::from_iter_values(0..rows.len() as u32);
    let fiscal: Vec<(String, ArrayRef)> = vec![
        ("country".into(), Arc::new(country)),
        ("debt".into(), float(|r| r.debt)),
        ("primary_balance".into(), float(|r| r.primary_balance)),
        ("other_revenue".into(), float(|r| r.other_revenue)),
        ("interest_rate".into(), float(|r| r.interest_rate)),
        ("debt_missing".into(), flag(|r| r.debt_missing)),
        (
            "primary_balance_imputed".into(),
            flag(|r| r.primary_balance_imputed),
        ),
        (
            "other_revenue_imputed".into(),
            flag(|r| r.other_revenue_imputed),
        ),
        ("interest_net".into(), flag(|r| r.interest_net)),
        ("interest_imputed".into(), flag(|r| r.interest_imputed)),
        ("fiscal_year_single".into(), flag(|r| r.fiscal_year_single)),
    ];
    let cat = CATEGORIES;
    let mut spending = keys("category", cat);
    spending.extend([
        (
            "spending".into(),
            floats(cells(rows, cat, |r, i| r.spending[i])),
        ),
        (
            "year".into(),
            Arc::new(UInt16Array::from(cells(rows, cat, |r, _| {
                year(r.spending_year)
            }))) as ArrayRef,
        ),
        ("cofog".into(), flags(cells(rows, cat, |r, _| r.cofog))),
        (
            "spending_imputed".into(),
            flags(cells(rows, cat, |r, i| r.spending_imputed[i])),
        ),
    ]);
    [revenue, fiscal, spending]
}

/// The Revenue Statistics codes the taxes are read from.
const REVENUE_CODES: [&str; 14] = [
    "_T", "T_1100", "T_1200", "T_1300", "T_2000", "T_3000", "T_5100", "T_5110", "T_5111", "T_5112",
    "T_5113", "T_5121", "T_5123", "T_5124",
];
/// COFOG's total and divisions.
const DIVISIONS: [&str; 11] = [
    "_T", "GF01", "GF02", "GF03", "GF04", "GF05", "GF06", "GF07", "GF08", "GF09", "GF10",
];

/// The files of [`Inputs`], every one of which the tables need.
pub fn files() -> Vec<String> {
    let fixed = [
        REVENUE,
        NON_TAX[0],
        NON_TAX[1],
        CORPORATE_RATES,
        FUNCTIONS,
        ACCOUNTS,
        EUROSTAT_FUNCTIONS,
        EUROSTAT_MAIN,
        FISCAL_SPACE,
        SHADOW,
        MILITARY,
    ];
    let wdi = WDI.iter().chain(&SPENDING).chain([&GDP]);
    let wdi = wdi.map(|s| format!("wdi_{s}.zip"));
    fixed.map(str::to_owned).into_iter().chain(wdi).collect()
}

/// [`Inputs`] from the fetch cache for the origin `year`; `None` where a file is not in it or the
/// origin has no curated VAT rates, and the pack then has no fiscal tables (ADR 0983). `iso3`:
/// alpha-3 by alpha-2 codes, for Eurostat's.
///
/// # Errors
///
/// A file that does not read, and a code the tables need that no economy has: a filter that
/// matches nothing would otherwise read as countries without data.
pub fn load(cache: &Cache, iso3: &Names, year: i64) -> Result<Option<Inputs>, String> {
    let root = workspace_root();
    if !dated_path(&root, VAT_RATES, year).exists() {
        return Ok(None);
    }
    let names = files();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let Some(paths) = cache.open_together(&names)? else {
        return Ok(None);
    };
    let path = |name: &str| {
        let i = names
            .iter()
            .position(|n| *n == name)
            .expect("a listed file");
        paths[i].as_path()
    };
    const OECD: [(&str, &str); 2] = [("SECTOR", "S13"), ("FREQ", "A")];
    let oecd = |name: &str, key: &str, keep: &[(&str, &str)]| {
        sdmx::read(path(name), (key, "REF_AREA"), &[&OECD[..], keep].concat())
    };
    let ratio = [("UNIT_MEASURE", "PT_B1GQ"), ("CTRY_SPECIFIC_REVENUE", "_T")];
    let money = [("UNIT_MEASURE", "XDC")];
    let revenue = oecd(
        REVENUE,
        "STANDARD_REVENUE",
        &[&ratio[..], &[("MEASURE", "TAX_REV")]].concat(),
    )?;
    let mut non_tax = Codes::new();
    for name in NON_TAX {
        let part = oecd(
            name,
            "STANDARD_REVENUE",
            &[&ratio[..], &[("MEASURE", "NONTAX_REV")]].concat(),
        )?;
        for (code, series) in part {
            non_tax.entry(code).or_default().extend(series);
        }
    }
    let corporate_rate = oecd(
        CORPORATE_RATES,
        "MEASURE",
        &[("MEASURE", "CIT_C"), ("TARGETING", "ST")],
    )?
    .remove("CIT_C")
    .ok_or_else(|| format!("{CORPORATE_RATES}: no combined rate CIT_C"))?;

    // Eurostat names Greece and the United Kingdom by codes of its own and lists aggregates
    let eurostat = |codes: Codes| -> Codes {
        codes
            .into_iter()
            .map(|(code, series)| {
                let named = series.into_iter().filter_map(|(geo, v)| {
                    let a2 = match geo.as_str() {
                        "EL" => "GR",
                        "UK" => "GB",
                        g => g,
                    };
                    Some((iso3.get(a2)?.clone(), v))
                });
                (code, named.collect())
            })
            .collect()
    };
    let general = [("sector", "S13"), ("freq", "A")];
    let euro = |name: &str, key: &str, unit: &str, keep: &[(&str, &str)]| {
        let keep = [&general[..], &[("unit", unit)], keep].concat();
        Ok::<_, String>(eurostat(sdmx::read(path(name), (key, "geo"), &keep)?))
    };
    let mut by_function = euro(
        EUROSTAT_FUNCTIONS,
        "cofog99",
        "MIO_NAC",
        &[("na_item", "TE")],
    )?;
    if let Some(total) = by_function.remove("TOTAL") {
        by_function.insert("_T".into(), total);
    }
    let mut main = euro(EUROSTAT_MAIN, "na_item", "MIO_NAC", &[])?;
    if let Some(tr) = euro(EUROSTAT_MAIN, "na_item", "PC_GDP", &[])?.remove("TR") {
        main.insert("TR_PC".into(), tr);
    }
    let functions = oecd(
        FUNCTIONS,
        "EXPENDITURE",
        &[
            &money[..],
            &[("TRANSACTION", "OTE"), ("ACCOUNTING_ENTRY", "D")],
        ]
        .concat(),
    )?;
    let accounts = oecd(
        ACCOUNTS,
        "TRANSACTION",
        &[&money[..], &[("ACCOUNTING_ENTRY", "C")]].concat(),
    )?;

    let fiscal_space = ["ggdy", "pby", "fby"]
        .iter()
        .map(|s| Ok(((*s).to_owned(), read_fiscal_space(path(FISCAL_SPACE), s)?)))
        .collect::<Result<_, String>>()?;
    let text = std::fs::read(path(SHADOW)).map_err(|e| format!("{SHADOW}: {e}"))?;
    let shadow = by_code(read_shadow(&text, SHADOW)?)?;
    let wdi = WDI
        .iter()
        .chain(&SPENDING)
        .chain([&GDP])
        .map(|s| Ok(((*s).to_owned(), read_wdi(path(&format!("wdi_{s}.zip")))?)))
        .collect::<Result<Codes, String>>()?;
    let groups = GROUPS.map(|(g, _)| g);
    for (name, codes, needed) in [
        (REVENUE, &revenue, &REVENUE_CODES[..]),
        (NON_TAX[0], &non_tax, &["T_NTR_BA", "T_NONTAX"]),
        (EUROSTAT_FUNCTIONS, &by_function, &DIVISIONS),
        (EUROSTAT_FUNCTIONS, &by_function, &groups),
        (FUNCTIONS, &functions, &DIVISIONS),
        (
            ACCOUNTS,
            &accounts,
            &["OTR", "D2", "D45", "D5", "D61", "D91"],
        ),
        (EUROSTAT_MAIN, &main, &["TR", "TR_PC", "D45REC"]),
        ("WDI", &wdi, &WDI),
        ("WDI", &wdi, &SPENDING),
        ("WDI", &wdi, &[GDP]),
    ] {
        let has = |code: &&&str| codes.get(**code).is_some_and(|s| !s.is_empty());
        if let Some(code) = needed.iter().find(|c| !has(c)) {
            return Err(format!(
                "{name}: no values of {code} for general government"
            ));
        }
    }
    Ok(Some(Inputs {
        revenue,
        non_tax,
        corporate_rate,
        vat_rate: vat_rates(&dated_config(&root, VAT_RATES, year)?)?,
        functions: [by_function, functions],
        accounts,
        main,
        fiscal_space,
        shadow,
        wdi,
        military: read_military(path(MILITARY))?,
    }))
}

/// The paper's economies by code; names that `config/shadow_names.toml` lacks are an error.
fn by_code(shadow: Series) -> Result<Series, String> {
    let names: toml::Table = SHADOW_NAMES
        .parse()
        .map_err(|e| format!("shadow names: {e}"))?;
    let code = |name: &String| names.get(name).and_then(toml::Value::as_str);
    let unknown: Vec<_> = shadow.keys().filter(|n| code(n).is_none()).collect();
    if !unknown.is_empty() {
        return Err(format!("{SHADOW}: no code for {unknown:?}"));
    }
    Ok(shadow
        .iter()
        .filter_map(|(name, v)| Some((code(name)?.to_owned(), v.clone())))
        .collect())
}

/// Every rate of a `vat_rates_Y.toml`, whichever source it comes from.
pub(super) fn vat_rates(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("VAT rates: {e}"))?;
    let mut out = BTreeMap::new();
    for (source, rates) in &table {
        let rates = rates
            .as_table()
            .ok_or_else(|| format!("VAT rates: {source} is not a table"))?;
        for (code, rate) in rates {
            let rate = rate
                .as_float()
                .filter(|r| (0.0..100.0).contains(r))
                .ok_or_else(|| format!("VAT rates: {source}.{code} is not a percentage"))?;
            if out.insert(code.clone(), rate).is_some() {
                return Err(format!("VAT rates: two rates for {code}"));
            }
        }
    }
    Ok(out)
}
