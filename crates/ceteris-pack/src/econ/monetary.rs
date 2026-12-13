//! `econ_monetary.arrow` (RFC 0473, ADRs 0677 to 0682): each pack currency's central bank on
//! 2000-01-01, one row per currency. Its regime and anchor are derived from monthly official
//! rates against the dollar by Shambaugh's (2004) 2% band, freely falling above 40% inflation
//! (ADR 0677); r*0 and g0 come from HLW's one-sided 1999Q4 estimates for the dollar, the Canadian
//! dollar and the euro, the mean of the three for every other bank (ADR 0678); the slopes from one
//! cited estimate per bank, Taylor (1993) where none lies in P35's range (ADR 0679); pi* from the
//! target in force, 2% without one (ADR 0680). The curated slopes and targets are
//! `config/policy_rules.toml`. A currency the rates do not cover floats.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, StringArray, UInt8Array};

use super::currencies::{self, Period};
use crate::read::gem::{self, GEM};
use crate::read::hlw::{HLW, Q4_1999, read_hlw};
use crate::read::wdi::{read_wdi, read_wdi_regions};

/// The WDI download that carries 1999 GDP at market rates (ADR 0677) and the table names that map
/// wb-gem's economy names to codes.
pub const WDI_GDP: &str = "wdi_NY.GDP.MKTP.CD.zip";

/// The curated slopes and targets, compiled in so the build and its tests read the same text.
pub const CONFIG: &str = include_str!("../../config/policy_rules.toml");
/// The table's file name.
pub const TABLE: &str = "econ_monetary.arrow";

/// Shambaugh's band: a currency within plus or minus 2% of a central value all year, so its
/// highest and lowest rates differ by at most `ln(1.02 / 0.98)`.
pub const BAND: f64 = 0.040_005_334_613_699_206;
/// A month-on-month log change below this is no change: published rates carry about five
/// significant digits, and a cross rate of two of them moves by rounding alone.
pub const UNCHANGED: f64 = 1e-4;
/// Reinhart and Rogoff's (2004) freely falling threshold: twelve-month inflation above 40%.
pub const FREELY_FALLING: f64 = 0.40;
/// Taylor (1993, p. 202): `a_pi` and `a_y` 0.5, pi* 2%.
pub const TAYLOR: (f64, f64) = (0.5, 0.5);
/// pi* of a bank with no target in force (ADR 0680).
pub const DEFAULT_PI_STAR: f64 = 0.02;
/// Smoothing at or above which an estimate's long-run values are unstable (ADR 0679).
pub const MAX_SMOOTHING: f64 = 0.95;

/// A currency's regime on 2000-01-01 (ADR 0677).
#[derive(Debug, Clone, PartialEq)]
pub enum Regime {
    /// Not pegged, twelve-month inflation at or below 40% (IRR class 4).
    Float,
    /// Within the band against `anchor` in 1998 and 1999 (IRR class 1).
    Peg { anchor: String },
    /// Not pegged, twelve-month inflation above 40% in December 1999 (IRR class 5).
    FreelyFalling,
}

impl Regime {
    /// The Ilzetzki, Reinhart and Rogoff coarse class: 1 for a peg, 5 freely falling, 4
    /// otherwise. Shambaugh's rule does not separate class 3 from 4; both take the same gain
    /// (ADR 0485).
    pub fn irr_class(&self) -> u8 {
        match self {
            Regime::Peg { .. } => 1,
            Regime::Float => 4,
            Regime::FreelyFalling => 5,
        }
    }

    /// The table's `regime` value.
    pub fn name(&self) -> &'static str {
        match self {
            Regime::Peg { .. } => "peg",
            Regime::Float => "float",
            Regime::FreelyFalling => "freely_falling",
        }
    }
}

/// One currency's monthly data for the regime test.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Monthly {
    /// Units per US dollar, monthly, `None` where missing: index 0 is December 1997, 1 to 12
    /// are 1998, 13 to 24 are 1999.
    pub per_usd: Vec<Option<f64>>,
    /// December 1999 CPI over December 1998, minus one; `None` where missing.
    pub inflation_1999: Option<f64>,
    /// 1999 GDP at market rates of the currency's pack countries, USD.
    pub gdp_1999: f64,
}

/// Months in [`Monthly::per_usd`]: December 1997 to December 1999.
pub const MONTHS: usize = 25;

/// A derived regime and how it was decided.
#[derive(Debug, Clone, PartialEq)]
pub struct Derived {
    pub regime: Regime,
    /// The rule that decided it, for the table's source column.
    pub why: String,
}

/// Every currency's regime (ADR 0677, #1316): currencies in descending order of 1999 GDP (ties by
/// code); a currency is pegged to an anchor already decided as unpegged when their cross rate
/// passes [`pegged_in`] in 1999 and, where both have 1998, in 1998; among qualifying anchors the
/// narrowest 1999 range wins, the larger on a tie. A currency without twelve 1999 rates floats
/// and anchors nothing, as no peg can be derived for it.
pub fn regimes(data: &BTreeMap<String, Monthly>) -> Result<BTreeMap<String, Derived>, String> {
    if let Some((c, _)) = data.iter().find(|(_, m)| m.per_usd.len() != MONTHS) {
        return Err(format!("{c}: rates must hold {MONTHS} months"));
    }
    let mut order: Vec<&String> = data.keys().collect();
    order.sort_by(|a, b| {
        data[*b]
            .gdp_1999
            .total_cmp(&data[*a].gdp_1999)
            .then(a.cmp(b))
    });
    let mut out: BTreeMap<String, Derived> = BTreeMap::new();
    let mut unpegged: Vec<&String> = Vec::new();
    for c in order {
        if year(&data[c].per_usd, 1999).is_none() {
            let why = "wb-gem has no twelve 1999 rates for its countries: floats, no peg derivable";
            out.insert(
                c.clone(),
                Derived {
                    regime: Regime::Float,
                    why: why.into(),
                },
            );
            continue;
        }
        let mut best: Option<(&String, f64, bool)> = None;
        for &a in &unpegged {
            let cross = cross(&data[c].per_usd, &data[a].per_usd);
            let Some(range) = year(&cross, 1999).and_then(|y| pegged_in(&y, prior(&cross, 1999)))
            else {
                continue;
            };
            let both_1998 = year(&cross, 1998);
            if both_1998
                .as_ref()
                .is_some_and(|y| pegged_in(y, prior(&cross, 1998)).is_none())
            {
                continue;
            }
            if best.is_none_or(|(_, r, _)| range < r) {
                best = Some((a, range, both_1998.is_none()));
            }
        }
        let derived = match best {
            Some((a, _, only_1999)) => Derived {
                regime: Regime::Peg { anchor: a.clone() },
                why: format!(
                    "Shambaugh (2004) 2% band against {a} in {}",
                    if only_1999 {
                        "1999 (no 1998 rate)"
                    } else {
                        "1998 and 1999"
                    }
                ),
            },
            None => {
                unpegged.push(c);
                match data[c].inflation_1999 {
                    Some(i) if i > FREELY_FALLING => Derived {
                        regime: Regime::FreelyFalling,
                        why: format!(
                            "no peg; December 1999 inflation {:.1}% above 40% (Reinhart and Rogoff 2004)",
                            100.0 * i
                        ),
                    },
                    Some(_) => Derived {
                        regime: Regime::Float,
                        why: "no peg against a larger unpegged currency (Shambaugh 2004)".into(),
                    },
                    None => Derived {
                        regime: Regime::Float,
                        why: "no peg against a larger unpegged currency (Shambaugh 2004); no 1999 CPI".into(),
                    },
                }
            }
        };
        out.insert(c.clone(), derived);
    }
    Ok(out)
}

/// The cross rate `x / anchor` per month, `None` where either is missing.
fn cross(x: &[Option<f64>], anchor: &[Option<f64>]) -> Vec<Option<f64>> {
    x.iter()
        .zip(anchor)
        .map(|(x, a)| Some((*x)? / (*a)?))
        .collect()
}

/// The twelve months of `y` (1998 or 1999), if all present.
fn year(series: &[Option<f64>], y: u32) -> Option<Vec<f64>> {
    let start = 1 + 12 * (y - 1998) as usize;
    series[start..start + 12].iter().copied().collect()
}

/// The December before `y`, if present.
fn prior(series: &[Option<f64>], y: u32) -> Option<f64> {
    series[12 * (y - 1998) as usize]
}

/// The year's log range when it is a peg year (Shambaugh 2004): the range is within [`BAND`],
/// or at most one month changed from the month before (the December before counts when known).
pub fn pegged_in(months: &[f64], december_before: Option<f64>) -> Option<f64> {
    let logs: Vec<f64> = months.iter().map(|&r| libm::log(r)).collect();
    let hi = logs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let lo = logs.iter().copied().fold(f64::INFINITY, f64::min);
    let range = hi - lo;
    let before = december_before.map(libm::log);
    let changes = before
        .iter()
        .chain(&logs)
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| (w[1] - w[0]).abs() >= UNCHANGED)
        .count();
    (range <= BAND || changes <= 1).then_some(range)
}

/// Values by (year, month), keyed by country code.
pub type ByMonth = BTreeMap<String, BTreeMap<(i32, u32), f64>>;

/// The (year, month) of [`Monthly::per_usd`] index `i`.
fn month(i: usize) -> (i32, u32) {
    if i == 0 {
        (1997, 12)
    } else {
        (1998 + ((i - 1) / 12) as i32, ((i - 1) % 12 + 1) as u32)
    }
}

/// The regime test's inputs for each currency (ADR 0677), from `members`, its countries in pack
/// order: the rates of its first member with twelve 1999 rates in `per_usd`; the December 1999
/// inflation of its first member with both Decembers in `cpi`; its 1999 GDP, the sum over members
/// of `gdp_1999` (a member without one adds nothing). The dollar is one dollar per dollar.
pub fn monthly(
    members: &BTreeMap<String, Vec<String>>,
    per_usd: &ByMonth,
    cpi: &ByMonth,
    gdp_1999: &BTreeMap<String, f64>,
) -> BTreeMap<String, Monthly> {
    let rates = |code: &str| -> Option<Vec<Option<f64>>> {
        let s = per_usd.get(code)?;
        let v: Vec<Option<f64>> = (0..MONTHS).map(|i| s.get(&month(i)).copied()).collect();
        year(&v, 1999).map(|_| v)
    };
    let inflation = |code: &str| {
        let s = cpi.get(code)?;
        Some(s.get(&(1999, 12))? / s.get(&(1998, 12))? - 1.0)
    };
    members
        .iter()
        .map(|(currency, codes)| {
            let per_usd = if currency == "USD" {
                vec![Some(1.0); MONTHS]
            } else {
                codes
                    .iter()
                    .find_map(|c| rates(c))
                    .unwrap_or_else(|| vec![None; MONTHS])
            };
            let m = Monthly {
                per_usd,
                inflation_1999: codes.iter().find_map(|c| inflation(c)),
                gdp_1999: codes.iter().filter_map(|c| gdp_1999.get(c)).sum(),
            };
            (currency.clone(), m)
        })
        .collect()
}

/// `series` keyed by country code instead of GEM's economy name, through `code_of` (WDI table
/// names to codes); names it does not list, such as aggregates, are dropped.
pub fn by_code(
    series: BTreeMap<String, BTreeMap<(i32, u32), f64>>,
    code_of: &BTreeMap<String, String>,
) -> ByMonth {
    series
        .into_iter()
        .filter_map(|(name, v)| Some((code_of.get(&name)?.clone(), v)))
        .collect()
}

/// HLW's one-sided 1999Q4 estimates of one vintage (ADR 0678), annual fractions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hlw {
    /// (r*, g) of the United States, Canada and the euro area.
    pub usd: (f64, f64),
    pub cad: (f64, f64),
    pub eur: (f64, f64),
}

impl Hlw {
    /// (r*0, g0, source) of `currency`'s bank: its own where HLW cover it, the mean of the three
    /// otherwise.
    pub fn start(&self, currency: &str, vintage: &str) -> (f64, f64, String) {
        let own = |(r, g): (f64, f64), who: &str| {
            (
                r,
                g,
                format!("HLW one-sided 1999Q4, {who}, vintage {vintage}"),
            )
        };
        match currency {
            "USD" => own(self.usd, "United States"),
            "CAD" => own(self.cad, "Canada"),
            "EUR" => own(self.eur, "euro area"),
            _ => (
                (self.usd.0 + self.cad.0 + self.eur.0) / 3.0,
                (self.usd.1 + self.cad.1 + self.eur.1) / 3.0,
                format!("mean of HLW one-sided 1999Q4 US, Canada, euro area, vintage {vintage}"),
            ),
        }
    }
}

/// A curated row of `policy_rules.toml`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Curated {
    /// pi*, annual fraction, and its source; `None` for no target in force.
    pub target: Option<(f64, String)>,
    /// Long-run (phi_pi, phi_y, smoothing) and the source; `None` for no verified estimate.
    pub estimate: Option<(f64, f64, Option<f64>, String)>,
}

impl Curated {
    /// (a_pi, a_y, source) under ADR 0679.
    pub fn slopes(&self) -> (f64, f64, String) {
        let taylor = |why: &str| (TAYLOR.0, TAYLOR.1, format!("Taylor (1993): {why}"));
        match &self.estimate {
            None => taylor("no verified estimate"),
            Some((phi_pi, phi_y, rho, cite)) => {
                if *phi_pi <= 1.0 {
                    taylor(&format!("{cite} gives phi_pi {phi_pi}, at or below 1"))
                } else if *phi_y <= 0.0 {
                    taylor(&format!("{cite} gives phi_y {phi_y}, at or below 0"))
                } else if rho.is_some_and(|r| r >= MAX_SMOOTHING) {
                    taylor(&format!(
                        "{cite} gives smoothing {}, at or above 0.95",
                        rho.unwrap()
                    ))
                } else {
                    (phi_pi - 1.0, *phi_y, cite.clone())
                }
            }
        }
    }

    /// (pi*, source) under ADR 0680.
    pub fn pi_star(&self) -> (f64, String) {
        self.target.clone().unwrap_or((
            DEFAULT_PI_STAR,
            "no target in force on 2000-01-01: 2%".into(),
        ))
    }
}

/// Every curated bank, by currency code, from `text` (the format of `policy_rules.toml`).
pub fn parse(text: &str) -> Result<BTreeMap<String, Curated>, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("policy_rules.toml: {e}"))?;
    let Some(banks) = table.get("bank") else {
        return Ok(BTreeMap::new());
    };
    let banks = banks
        .as_table()
        .ok_or("policy_rules.toml: [bank] is not a table")?;
    let mut out = BTreeMap::new();
    for (code, row) in banks {
        let fail = |m: &str| format!("policy_rules.toml: {code}: {m}");
        if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(fail("not an ISO 4217 alphabetic code"));
        }
        let row = row.as_table().ok_or_else(|| fail("not a table"))?;
        const KEYS: [&str; 8] = [
            "pi_star",
            "target_source",
            "measure",
            "phi_pi",
            "phi_y",
            "smoothing",
            "estimate_source",
            "note",
        ];
        if let Some(k) = row.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(fail(&format!("unknown key {k}")));
        }
        let num = |k: &str| -> Result<Option<f64>, String> {
            row.get(k)
                .map(|v| {
                    v.as_float()
                        .or_else(|| v.as_integer().map(|i| i as f64))
                        .ok_or_else(|| fail(&format!("{k} is not a number")))
                })
                .transpose()
        };
        let text = |k: &str| -> Result<Option<String>, String> {
            row.get(k)
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| fail(&format!("{k} is not a string")))
                })
                .transpose()
        };
        let target = match (num("pi_star")?, text("target_source")?, text("measure")?) {
            (None, None, None) => None,
            (Some(p), Some(s), Some(m)) => Some((p / 100.0, format!("{s} ({m})"))),
            _ => return Err(fail("pi_star, measure and target_source come together")),
        };
        let estimate = match (num("phi_pi")?, num("phi_y")?, text("estimate_source")?) {
            (None, None, None) => {
                if row.contains_key("smoothing") {
                    return Err(fail("smoothing without an estimate"));
                }
                None
            }
            (Some(pi), Some(y), Some(s)) => Some((pi, y, num("smoothing")?, s)),
            _ => return Err(fail("phi_pi, phi_y and estimate_source come together")),
        };
        out.insert(code.clone(), Curated { target, estimate });
    }
    Ok(out)
}

/// The table's columns for `currencies` in their order: the derived regime, the HLW start and
/// the curated slopes and target of each. A currency `regimes` does not cover is refused.
pub fn columns(
    currencies: &[String],
    regimes: &BTreeMap<String, Derived>,
    hlw: &Hlw,
    vintage: &str,
    curated: &BTreeMap<String, Curated>,
) -> Result<Vec<(String, ArrayRef)>, String> {
    if let Some(c) = curated.keys().find(|c| !currencies.contains(c)) {
        return Err(format!(
            "policy_rules.toml lists {c}, which no pack country uses"
        ));
    }
    let blank = Curated::default();
    let (mut regime, mut anchor, mut class, mut regime_src) = (vec![], vec![], vec![], vec![]);
    let (mut r, mut g, mut start_src) = (vec![], vec![], vec![]);
    let (mut pi_star, mut pi_src) = (vec![], vec![]);
    let (mut a_pi, mut a_y, mut slope_src) = (vec![], vec![], vec![]);
    for c in currencies {
        let d = regimes
            .get(c)
            .ok_or_else(|| format!("currency {c} has no derived regime (ADR 0682)"))?;
        let cur = curated.get(c).unwrap_or(&blank);
        regime.push(d.regime.name().to_owned());
        anchor.push(match &d.regime {
            Regime::Peg { anchor } => Some(anchor.clone()),
            _ => None,
        });
        class.push(d.regime.irr_class());
        regime_src.push(d.why.clone());
        let (r0, g0, src) = hlw.start(c, vintage);
        r.push(r0);
        g.push(g0);
        start_src.push(src);
        let (p, src) = cur.pi_star();
        pi_star.push(p);
        pi_src.push(src);
        let (ap, ay, src) = cur.slopes();
        a_pi.push(ap);
        a_y.push(ay);
        slope_src.push(src);
    }
    let s = |v: Vec<String>| -> ArrayRef { Arc::new(StringArray::from(v)) };
    let f = |v: Vec<f64>| -> ArrayRef { Arc::new(Float64Array::from(v)) };
    Ok(vec![
        ("currency".into(), s(currencies.to_vec())),
        ("regime".into(), s(regime)),
        ("anchor".into(), Arc::new(StringArray::from(anchor))),
        ("irr_class".into(), Arc::new(UInt8Array::from(class))),
        ("regime_source".into(), s(regime_src)),
        ("r_star".into(), f(r)),
        ("g".into(), f(g)),
        ("r_star_source".into(), s(start_src)),
        ("pi_star".into(), f(pi_star)),
        ("pi_star_source".into(), s(pi_src)),
        ("a_pi".into(), f(a_pi)),
        ("a_y".into(), f(a_y)),
        ("slopes_source".into(), s(slope_src)),
    ])
}

/// The table's columns for the pack's `codes` from the fetch cache, and a report of the derived
/// regimes: each currency the countries hold on 2000-01-01, in order of its first country.
pub fn build(
    cache: &Path,
    codes: &[String],
    map: &BTreeMap<String, Vec<Period>>,
) -> Result<(Vec<(String, ArrayRef)>, String), String> {
    let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for code in codes {
        let currency = map
            .get(code)
            .and_then(|p| currencies::in_use(p, currencies::START))
            .ok_or_else(|| format!("pack country {code} holds no currency on 2000-01-01"))?;
        if !members.contains_key(currency) {
            order.push(currency.to_owned());
        }
        members
            .entry(currency.to_owned())
            .or_default()
            .push(code.clone());
    }
    let wdi = cache.join(WDI_GDP);
    let (_, code_of) = read_wdi_regions(&wdi)?;
    let gdp_1999: BTreeMap<String, f64> = read_wdi(&wdi)?
        .into_iter()
        .filter_map(|(code, by_year)| Some((code, *by_year.get(&1999)?)))
        .collect();
    let path = cache.join(GEM);
    let per_usd = by_code(gem::read_monthly(&path, gem::EXCHANGE_RATE)?, &code_of);
    let cpi = by_code(gem::read_monthly(&path, gem::CPI)?, &code_of);
    let data = monthly(&members, &per_usd, &cpi, &gdp_1999);
    let derived = regimes(&data)?;
    let (hlw, vintage) = read_hlw(&cache.join(HLW), Q4_1999)?;
    let columns = columns(&order, &derived, &hlw, &vintage, &parse(CONFIG)?)?;
    Ok((columns, report(&order, &derived)))
}

/// One line per kind of regime: the pegs with their anchors, the freely falling, and the
/// currencies wb-gem does not cover.
fn report(order: &[String], derived: &BTreeMap<String, Derived>) -> String {
    let (mut pegs, mut falling, mut uncovered, mut floats) = (vec![], vec![], vec![], 0);
    for c in order {
        let d = &derived[c];
        match &d.regime {
            Regime::Peg { anchor } => pegs.push(format!("{c}>{anchor}")),
            Regime::FreelyFalling => falling.push(c.as_str()),
            Regime::Float if d.why.starts_with("wb-gem has no") => uncovered.push(c.as_str()),
            Regime::Float => floats += 1,
        }
    }
    format!(
        "monetary: {} currencies, {floats} float\n  pegs ({}): {}\n  freely falling ({}): {}\n  no wb-gem 1999 rates, floated ({}): {}",
        order.len(),
        pegs.len(),
        pegs.join(" "),
        falling.len(),
        falling.join(" "),
        uncovered.len(),
        uncovered.join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow_array::Array;

    /// A series flat at `level` with the given month indices overwritten.
    fn series(level: f64, changes: &[(usize, f64)]) -> Vec<Option<f64>> {
        let mut s = vec![Some(level); MONTHS];
        for &(m, v) in changes {
            s[m] = Some(v);
        }
        s
    }

    /// A drifting series: `level * (1 + step)^m`.
    fn drifting(level: f64, step: f64) -> Vec<Option<f64>> {
        (0..MONTHS)
            .map(|m| Some(level * libm::pow(1.0 + step, m as f64)))
            .collect()
    }

    fn monthly(per_usd: Vec<Option<f64>>, gdp: f64, inflation: Option<f64>) -> Monthly {
        Monthly {
            per_usd,
            inflation_1999: inflation,
            gdp_1999: gdp,
        }
    }

    #[test]
    fn the_band_is_plus_or_minus_two_percent() {
        assert_eq!(BAND, libm::log(1.02 / 0.98));
    }

    #[test]
    fn a_currency_board_pegs_to_the_dollar() {
        let data = BTreeMap::from([
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            (
                "JPY".into(),
                monthly(drifting(140.0, -0.012), 4.5e12, Some(-0.01)),
            ),
            (
                "HKD".into(),
                monthly(series(7.75, &[(5, 7.746)]), 1.6e11, Some(-0.04)),
            ),
        ]);
        let r = regimes(&data).unwrap();
        assert_eq!(r["USD"].regime, Regime::Float);
        assert_eq!(r["JPY"].regime, Regime::Float);
        assert_eq!(
            r["HKD"].regime,
            Regime::Peg {
                anchor: "USD".into()
            }
        );
        assert_eq!(r["HKD"].regime.irr_class(), 1);
    }

    #[test]
    fn a_steady_pair_pegs_the_smaller_to_the_larger() {
        // DKK holds against EUR, and so EUR holds against DKK: the larger is decided first and
        // floats, so the smaller pegs to it (#1316).
        let eur = drifting(0.94, 0.008);
        let dkk: Vec<Option<f64>> = eur.iter().map(|e| e.map(|e| 7.44 * e)).collect();
        let data = BTreeMap::from([
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            ("EUR".into(), monthly(eur, 6.5e12, Some(0.017))),
            ("DKK".into(), monthly(dkk, 1.7e11, Some(0.03))),
        ]);
        let r = regimes(&data).unwrap();
        assert_eq!(r["EUR"].regime, Regime::Float);
        assert_eq!(
            r["DKK"].regime,
            Regime::Peg {
                anchor: "EUR".into()
            }
        );
    }

    #[test]
    fn the_narrowest_range_chooses_among_anchors() {
        // EUR drifts 5.5% a year against USD and floats; XXX drifts halfway between them and
        // is within the band of both, its range against EUR (2.2%) the narrower (3.3%).
        let eur = drifting(0.94, 0.005);
        let xxx = drifting(650.0, 0.003);
        let data = BTreeMap::from([
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            ("EUR".into(), monthly(eur, 6.5e12, Some(0.017))),
            ("XXX".into(), monthly(xxx, 2.0e10, Some(0.01))),
        ]);
        let r = regimes(&data).unwrap();
        assert_eq!(
            r["EUR"].regime,
            Regime::Float,
            "EUR moves 5.5% a year against USD"
        );
        assert_eq!(
            r["XXX"].regime,
            Regime::Peg {
                anchor: "EUR".into()
            }
        );
    }

    #[test]
    fn one_realignment_still_pegs() {
        // A 15% devaluation in June 1999, flat otherwise: one change in the year.
        let data = BTreeMap::from([
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            (
                "XXX".into(),
                monthly(
                    (0..MONTHS)
                        .map(|m| Some(if m >= 18 { 11.5 } else { 10.0 }))
                        .collect(),
                    1.0e10,
                    Some(0.05),
                ),
            ),
        ]);
        assert_eq!(
            regimes(&data).unwrap()["XXX"].regime,
            Regime::Peg {
                anchor: "USD".into()
            }
        );
    }

    #[test]
    fn a_crawl_and_a_one_year_peg_float() {
        let data = BTreeMap::from([
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            // 0.5% a month: 5.6% over the year, outside the band, changing every month.
            (
                "CRW".into(),
                monthly(drifting(5.0, 0.005), 1.0e11, Some(0.08)),
            ),
            // Pegged in 1999 only: 1998 drifts.
            (
                "NEW".into(),
                monthly(
                    (0..MONTHS)
                        .map(|m| {
                            Some(if m >= 13 {
                                3.0
                            } else {
                                2.0 * libm::pow(1.01, m as f64)
                            })
                        })
                        .collect(),
                    5.0e10,
                    Some(0.03),
                ),
            ),
        ]);
        let r = regimes(&data).unwrap();
        assert_eq!(r["CRW"].regime, Regime::Float);
        assert_eq!(r["NEW"].regime, Regime::Float);
    }

    #[test]
    fn missing_1998_lets_1999_decide() {
        let mut xxx = series(4.0, &[]);
        xxx[3] = None;
        let data = BTreeMap::from([
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            ("XXX".into(), monthly(xxx, 1.0e10, Some(0.02))),
        ]);
        let d = &regimes(&data).unwrap()["XXX"];
        assert_eq!(
            d.regime,
            Regime::Peg {
                anchor: "USD".into()
            }
        );
        assert!(d.why.contains("no 1998 rate"), "{}", d.why);
    }

    #[test]
    fn a_falling_float_above_forty_percent_is_freely_falling() {
        let data = BTreeMap::from([
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            (
                "ECX".into(),
                monthly(drifting(6000.0, 0.08), 1.6e10, Some(0.61)),
            ),
            (
                "TRL".into(),
                monthly(drifting(250_000.0, 0.04), 1.8e11, Some(0.40)),
            ),
        ]);
        let r = regimes(&data).unwrap();
        assert_eq!(r["ECX"].regime, Regime::FreelyFalling);
        assert_eq!(r["ECX"].regime.irr_class(), 5);
        assert_eq!(
            r["TRL"].regime,
            Regime::Float,
            "40% itself is not above 40%"
        );
    }

    #[test]
    fn a_currency_without_1999_rates_floats_and_anchors_nothing() {
        let mut xxx = series(4.0, &[]);
        xxx[20] = None;
        let data = BTreeMap::from([
            // Larger than the dollar: it would win the tie as an anchor if it were one.
            ("XXX".into(), monthly(xxx, 1.0e13, Some(0.02))),
            ("USD".into(), monthly(series(1.0, &[]), 9.0e12, Some(0.027))),
            ("YYY".into(), monthly(series(4.0, &[]), 1.0e10, Some(0.02))),
        ]);
        let r = regimes(&data).unwrap();
        assert_eq!(r["XXX"].regime, Regime::Float);
        assert!(
            r["XXX"].why.contains("no twelve 1999 rates"),
            "{}",
            r["XXX"].why
        );
        assert_eq!(
            r["YYY"].regime,
            Regime::Peg {
                anchor: "USD".into()
            }
        );
    }

    #[test]
    fn inputs_take_the_first_covered_member_and_sum_gdp() {
        let full =
            |x: f64| -> BTreeMap<(i32, u32), f64> { (0..MONTHS).map(|i| (month(i), x)).collect() };
        let mut gap = full(7.0);
        gap.remove(&(1999, 6));
        let per_usd = BTreeMap::from([
            ("AAA".to_owned(), gap),
            ("BBB".to_owned(), full(2.0)),
            ("CCC".to_owned(), full(3.0)),
        ]);
        let cpi = BTreeMap::from([(
            "CCC".to_owned(),
            BTreeMap::from([((1998, 12), 100.0), ((1999, 12), 150.0)]),
        )]);
        let members = BTreeMap::from([
            (
                "EUR".to_owned(),
                vec!["AAA".into(), "BBB".into(), "CCC".into()],
            ),
            ("USD".to_owned(), vec!["USA".into()]),
            ("ZZZ".to_owned(), vec!["DDD".into()]),
        ]);
        let gdp = BTreeMap::from([("AAA".to_owned(), 2.0), ("CCC".to_owned(), 3.0)]);
        let m = super::monthly(&members, &per_usd, &cpi, &gdp);
        assert_eq!(
            m["EUR"].per_usd,
            vec![Some(2.0); MONTHS],
            "AAA lacks June 1999"
        );
        assert_eq!(m["EUR"].inflation_1999, Some(0.5));
        assert_eq!(m["EUR"].gdp_1999, 5.0);
        assert_eq!(m["USD"].per_usd, vec![Some(1.0); MONTHS]);
        assert_eq!(m["USD"].gdp_1999, 0.0);
        assert_eq!(m["ZZZ"].per_usd, vec![None; MONTHS]);
        assert_eq!(
            (month(1), month(12), month(24)),
            ((1998, 1), (1998, 12), (1999, 12))
        );
    }

    const HLW: Hlw = Hlw {
        usd: (0.030, 0.032),
        cad: (0.033, 0.029),
        eur: (0.021, 0.020),
    };

    #[test]
    fn hlw_covers_three_banks_and_the_rest_take_the_mean() {
        assert_eq!(HLW.start("CAD", "v").0, 0.033);
        let (r, g, src) = HLW.start("JPY", "v");
        assert_eq!(r, (0.030 + 0.033 + 0.021) / 3.0);
        assert_eq!(g, (0.032 + 0.029 + 0.020) / 3.0);
        assert!(src.starts_with("mean"));
    }

    #[test]
    fn slopes_outside_p35_fall_back_to_taylor() {
        let est = |pi, y, rho| Curated {
            target: None,
            estimate: Some((pi, y, rho, "X (2004), Table 1, p. 2".into())),
        };
        let (a_pi, a_y, src) = est(1.93, 0.28, Some(0.9)).slopes();
        assert!((a_pi - 0.93).abs() < 1e-12 && a_y == 0.28 && src.starts_with('X'));
        for bad in [
            est(1.0, 0.5, None),
            est(1.5, 0.0, None),
            est(1.5, 0.5, Some(0.95)),
        ] {
            let (a_pi, a_y, src) = bad.slopes();
            assert_eq!((a_pi, a_y), TAYLOR);
            assert!(src.starts_with("Taylor (1993): X (2004)"), "{src}");
        }
        assert_eq!(
            Curated::default().slopes().2,
            "Taylor (1993): no verified estimate"
        );
        assert_eq!(Curated::default().pi_star().0, DEFAULT_PI_STAR);
    }

    #[test]
    fn the_config_parses_and_lists_currencies_in_use_at_the_start() {
        let map = currencies::parse(currencies::CONFIG).unwrap();
        let in_use: Vec<&str> = map
            .values()
            .filter_map(|p| currencies::in_use(p, currencies::START))
            .collect();
        for code in parse(CONFIG).unwrap().keys() {
            assert!(in_use.contains(&code.as_str()), "{code}");
        }
    }

    #[test]
    fn parse_reads_a_row_and_refuses_half_a_row() {
        let ok = parse(
            r#"[bank.NZD]
pi_star = 1.5
measure = "CPI"
target_source = "RBNZ, Policy Targets Agreement 1999"
phi_pi = 1.5
phi_y = 0.9
smoothing = 0.8
estimate_source = "Dong (2008), Table 7""#,
        )
        .unwrap();
        let nzd = &ok["NZD"];
        assert_eq!(nzd.pi_star().0, 0.015);
        assert_eq!(nzd.estimate.as_ref().unwrap().2, Some(0.8));
        assert!(parse("[bank.NZD]\npi_star = 1.5\n").is_err());
        assert!(parse("[bank.NZD]\nphi_pi = 1.5\nphi_y = 0.5\n").is_err());
        assert!(parse("[bank.nzd]\n").is_err());
        assert!(parse("[bank.NZD]\nphi = 1\n").is_err());
    }

    #[test]
    fn columns_hold_a_row_per_currency_and_refuse_an_underived_one() {
        let regimes = BTreeMap::from([
            (
                "USD".to_string(),
                Derived {
                    regime: Regime::Float,
                    why: "w".into(),
                },
            ),
            (
                "HKD".to_string(),
                Derived {
                    regime: Regime::Peg {
                        anchor: "USD".into(),
                    },
                    why: "w".into(),
                },
            ),
        ]);
        let codes = vec!["USD".to_string(), "HKD".to_string()];
        let cols = columns(&codes, &regimes, &HLW, "v", &BTreeMap::new()).unwrap();
        assert_eq!(cols.len(), 13);
        assert!(cols.iter().all(|(_, c)| c.len() == 2));
        let anchor = cols[2].1.as_any().downcast_ref::<StringArray>().unwrap();
        assert!(anchor.is_null(0));
        assert_eq!(anchor.value(1), "USD");
        let more = vec!["USD".to_string(), "JPY".to_string()];
        assert!(
            columns(&more, &regimes, &HLW, "v", &BTreeMap::new())
                .unwrap_err()
                .contains("JPY")
        );
        let stray = BTreeMap::from([("GBP".to_string(), Curated::default())]);
        assert!(
            columns(&codes, &regimes, &HLW, "v", &stray)
                .unwrap_err()
                .contains("GBP")
        );
    }
}
