//! Province value added by good, downscaled from national VA (specs/econ/SPEC.md, Downscaling VA
//! to provinces; ADR 0014).
//!
//! Each country's VA of a good is split over its provinces by the first proxy of the good's chain
//! that has a positive total in the country's eligible provinces (at least `MIN_WORKING_AGE`
//! working-age people):
//!
//! - agriculture: MapSPAM 2000 physical area of all crops (cropland), then population;
//! - crude oil and gas: in the United States, EIA 2000 state production (`eia_oil_gas`);
//!   elsewhere GEM oil and gas fields; then population. GEM is flagged imputed where undated
//!   fields carry most of a country's weight;
//! - coal and other mining: GEM coal mines and P1 mineral sites (weighted by the country's coal
//!   share of the good), then population; without the GEM file, mineral sites alone;
//! - manufacturing (3 to 6): section C of the regional accounts (`super::factories`), then DOSE's
//!   industry (ISIC sections B to F) of the regions matched to provinces by exact name or by the
//!   table of regions, then DOSE's output of all sectors, each less the crude oil and gas
//!   extraction that good 1's proxy places there, then the mean of the shares of gridded GDP and
//!   population, then population (RFC 0690);
//! - local goods (7 to 9): population, a base point only.
//!
//! Provinces below the working-age floor get no VA; theirs follows the same proxy over the other
//! provinces. A country with no eligible province puts all its VA in its province with the most
//! working-age people. A row is imputed when a fallback placed it or the national VA is itself
//! imputed (va_basis other than icio).
//!
//! MapSPAM 2000 has no value of production, so cropland stands in for it. DOSE regions carry GADM
//! GID codes and no ISO 3166-2 codes, so they are matched by name only (ADR 0005).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use icu_casemap::CaseMapper;
use icu_normalizer::ComposingNormalizer;

use super::factories::{self, Accounts, Group as Regional};
use super::goods::{Goods, Group};
use super::icio::{Basis, Economy, extraction_va};
use crate::numeric::{pairwise_sum, py_sum};
use crate::raster::geotiff;
use crate::raster::population::{BLOCK_ROWS, CellOwner, province_population, spam_physical_area};
use crate::read::WINDOW;
use crate::read::downscale::{
    Asset, DOSE, Dose, INDUSTRY, OUTPUT, SEDS, read_dose, read_gem_coal, read_gem_oil_gas,
    read_seds,
};
use crate::read::natural_earth::{province_names, us_states};
use crate::read::wdi::Names;

/// Provinces with fewer working-age people get no VA.
pub const MIN_WORKING_AGE: f64 = 1000.0;
/// The MapSPAM 2000 physical-area archive in the fetch cache.
pub const SPAM: &str = "spam2000v3.0.7_global_physical-area.geotiff.zip";
/// Kummu et al. gridded GDP of `year`, the band `scripts/convert_kummu.py` takes from the NetCDF.
pub fn kummu(year: i64) -> String {
    format!("kummu_gdp_ppp_{year}_5arcmin.tif")
}
pub use crate::read::natural_earth::ADMIN1;
/// GEM coal mines and oil and gas fields.
pub const GEM: [&str; 2] = [
    "Global Coal Mine Tracker, August 2026.xlsx",
    "Global-Oil-and-Gas-Extraction-Tracker-March-2026.xlsx",
];
/// SEDS federal offshore areas and the states whose coasts they lie off.
pub const OFFSHORE: [(&str, &[&str]); 2] =
    [("X3", &["TX", "LA", "MS", "AL", "FL"]), ("X5", &["CA"])];
/// Mineral resource groups, each a `res_<group>` column of the provinces table.
pub const RESOURCES: [&str; 5] = ["precious", "base", "ferrous", "energy", "industrial"];
/// GEM oil and gas is flagged imputed in a country where fields with no start or discovery year
/// carry more than this share of its weight.
pub const MAX_UNDATED: f64 = 0.5;
/// The proxy that placed a province's VA of a good; the discriminant is the `va_level_*` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    /// MapSPAM cropland.
    Crops,
    /// GEM oil and gas fields.
    Gem,
    /// GEM coal mines with mineral sites, or either alone.
    Mining,
    /// Mineral sites, without the GEM file.
    Sites,
    /// DOSE's industry of the matched region.
    Dose,
    /// The unmatched share of DOSE's industry, spread over unmatched provinces.
    DoseRest,
    /// The mean of the shares of Kummu's gridded GDP and of population.
    Gdp,
    /// Population.
    Population,
    /// All of the country's VA in its province with the most working-age people.
    Largest,
    /// EIA 2000 state production.
    Eia,
    /// Manufacturing in the regional accounts.
    Accounts,
    /// DOSE's output of all sectors, matched or the unmatched share.
    DoseOutput,
}

/// Every level, in discriminant order.
pub const LEVELS: [Level; 12] = [
    Level::Crops,
    Level::Gem,
    Level::Mining,
    Level::Sites,
    Level::Dose,
    Level::DoseRest,
    Level::Gdp,
    Level::Population,
    Level::Largest,
    Level::Eia,
    Level::Accounts,
    Level::DoseOutput,
];

impl Level {
    /// The level's name, as in reports.
    pub fn name(self) -> &'static str {
        match self {
            Level::Crops => "crops",
            Level::Gem => "gem",
            Level::Mining => "mining",
            Level::Sites => "sites",
            Level::Dose => "dose",
            Level::DoseRest => "dose_rest",
            Level::Gdp => "gdp_population",
            Level::Population => "population",
            Level::Largest => "largest",
            Level::Eia => "eia",
            Level::Accounts => "accounts",
            Level::DoseOutput => "dose_output",
        }
    }
}

/// The province columns the allocation reads, indexed by province.
pub struct Provinces {
    /// Pack country code per province.
    pub country: Vec<String>,
    /// Province population, the last proxy of every chain.
    pub population: Vec<f64>,
    /// People aged 15 to 64.
    pub working_age: Vec<f64>,
}

/// Province proxies; None marks a source that is not available.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proxies {
    /// MapSPAM 2000 physical area of all crops (ha).
    pub crops: Option<Vec<f64>>,
    /// GEM oil and gas fields (million boe per year).
    pub oil_gas: Option<Vec<f64>>,
    /// The part of `oil_gas` from fields with no start or discovery year.
    pub oil_gas_undated: Option<Vec<f64>>,
    /// EIA 2000 crude oil and marketed gas (billion Btu), United States provinces only.
    pub eia: Option<Vec<f64>>,
    /// GEM coal mines (Mt per year).
    pub coal: Option<Vec<f64>>,
    /// P1 producing and past-producing mineral sites (USGS MRDS).
    pub sites: Option<Vec<f64>>,
    /// Manufacturing in the regional accounts near the origin (RFC 0690).
    pub accounts: Option<Accounts>,
    /// DOSE's industry, sections B to F.
    pub dose: Option<Regions>,
    /// DOSE's output of all sectors.
    pub dose_output: Option<Regions>,
    /// The mean of the country shares of gridded GDP and population (`stand_in`).
    pub gdp: Option<Vec<f64>>,
}

/// A DOSE column placed in the provinces its regions match.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Regions {
    /// By province, NaN where no region matches.
    pub value: Vec<f64>,
    /// Whether the province shares its regions with another, so that its value is an estimate.
    pub shared: Vec<bool>,
    /// By country: the column's share in regions without a province.
    pub rest: BTreeMap<String, f64>,
}

/// By province, the mean of its shares of the country's gridded GDP and population: the best
/// stand-in for manufacturing where no regional data is (RFC 0690). None without the grid.
pub fn stand_in(gdp: Option<&[f64]>, population: &[f64], country: &[String]) -> Option<Vec<f64>> {
    let mut total: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    let gdp = gdp?;
    for ((c, g), p) in country.iter().zip(gdp).zip(population) {
        let t = total.entry(c).or_default();
        (t.0, t.1) = (t.0 + g, t.1 + p);
    }
    let share = |x: f64, of: f64| if of > 0.0 { x / of } else { 0.0 };
    Some(
        country
            .iter()
            .zip(gdp)
            .zip(population)
            .map(|((c, &g), &p)| {
                0.5 * (share(g, total[c.as_str()].0) + share(p, total[c.as_str()].1))
            })
            .collect(),
    )
}

/// Province VA by good, as `allocate` returns it, indexed by province.
#[derive(Clone, Debug, PartialEq)]
pub struct Downscaled {
    /// Pack country code per province.
    pub country: Vec<String>,
    /// Million USD.
    pub va: Vec<Vec<f64>>,
    /// Whether a fallback placed the VA or the national VA is itself imputed.
    pub imputed: Vec<Vec<bool>>,
    /// The proxy that placed the VA.
    pub level: Vec<Vec<Level>>,
    /// Countries with VA but no province.
    pub dropped: Vec<String>,
}

/// How many DOSE regions `match_dose` matched to provinces.
#[derive(Clone, Debug, PartialEq)]
pub struct DoseMatch {
    /// DOSE regions matched to a province.
    pub matched: usize,
    /// DOSE regions listed.
    pub regions: usize,
    /// Share of the DOSE manufacturing GVA in matched regions.
    pub gva_share: f64,
    /// Matched and listed regions by ISO code.
    pub by_country: BTreeMap<String, (usize, usize)>,
}

impl DoseMatch {
    /// Share of the listed regions matched; zero when none are listed.
    pub fn rate(&self) -> f64 {
        if self.regions == 0 {
            0.0
        } else {
            self.matched as f64 / self.regions as f64
        }
    }
}

/// One proxy's weights over a country's eligible provinces, their imputed flags and levels.
struct Weights {
    w: Vec<f64>,
    imputed: Vec<bool>,
    level: Vec<Level>,
}

impl Weights {
    fn uniform(w: Vec<f64>, imputed: bool, level: Level) -> Self {
        let n = w.len();
        Weights {
            w,
            imputed: vec![imputed; n],
            level: vec![level; n],
        }
    }
}

#[derive(Clone, Copy)]
enum Step {
    /// The proxy of the level, its rows flagged imputed or not.
    Plain(Level, bool),
    Gem,
    /// Coal mines and mineral sites by the part of coal in the good, the country's own in a good that has both.
    Mining(Option<f64>),
    Accounts,
    Dose,
    DoseOutput,
}

const FALLBACK: Step = Step::Plain(Level::Population, true);
const BASE: Step = Step::Plain(Level::Population, false);
const MAKE: &[Step] = &[
    Step::Accounts,
    Step::Dose,
    Step::DoseOutput,
    Step::Plain(Level::Gdp, true),
    FALLBACK,
];

/// The proxies that place good `g`, the first that a country has.
fn chain(goods: &Goods, g: usize) -> &'static [Step] {
    let good = &goods.list[g];
    match good.group {
        Group::Agriculture => &[Step::Plain(Level::Crops, false), FALLBACK],
        _ if g == goods.oil_gas() => &[Step::Plain(Level::Eia, false), Step::Gem, FALLBACK],
        _ if g < goods.traded && goods.of_section('B').contains(&g) => {
            let coal = good.industries.contains(&"B05");
            match (coal, good.industries.len()) {
                (true, 1) => &[Step::Mining(Some(1.0)), FALLBACK],
                (true, _) => &[Step::Mining(None), FALLBACK],
                (false, _) => &[Step::Mining(Some(0.0)), FALLBACK],
            }
        }
        Group::Manufacturing => MAKE,
        _ => &[BASE],
    }
}

/// Above zero; false for NaN, as Python's `not x > 0` reads it.
fn positive(x: f64) -> bool {
    x > 0.0
}

fn gather(x: &[f64], idx: &[usize]) -> Vec<f64> {
    idx.iter().map(|&i| x[i]).collect()
}

struct Chains<'a> {
    goods: &'a Goods,
    p: &'a Proxies,
    population: &'a [f64],
}

impl Chains<'_> {
    fn source(&self, level: Level) -> Option<&[f64]> {
        match level {
            Level::Crops => self.p.crops.as_deref(),
            Level::Eia => self.p.eia.as_deref(),
            Level::Sites => self.p.sites.as_deref(),
            Level::Gdp => self.p.gdp.as_deref(),
            Level::Population => Some(self.population),
            _ => None,
        }
    }

    fn weights(&self, step: Step, idx: &[usize], code: &str, e: &Economy) -> Option<Weights> {
        match step {
            Step::Plain(level, imputed) => self.plain(level, imputed, idx),
            Step::Gem => self.gem(idx),
            Step::Mining(coal) => self.mining(idx, coal.unwrap_or(e.table.coal_share)),
            Step::Accounts => self.accounts(idx),
            Step::Dose => {
                let w = self.regions(
                    self.p.dose.as_ref()?,
                    idx,
                    code,
                    [Level::Dose, Level::DoseRest],
                )?;
                Some(self.less_extraction(w, idx, code, e, |g| {
                    matches!(g, Group::OtherIndustry | Group::Manufacturing)
                }))
            }
            Step::DoseOutput => {
                let level = [Level::DoseOutput; 2];
                let mut w = self.regions(self.p.dose_output.as_ref()?, idx, code, level)?;
                w.imputed.fill(true);
                Some(self.less_extraction(w, idx, code, e, |_| true))
            }
        }
    }

    fn plain(&self, level: Level, imputed: bool, idx: &[usize]) -> Option<Weights> {
        let w = gather(self.source(level)?, idx);
        (pairwise_sum(&w) > 0.0).then(|| Weights::uniform(w, imputed, level))
    }

    fn gem(&self, idx: &[usize]) -> Option<Weights> {
        let w = gather(self.p.oil_gas.as_deref()?, idx);
        let total = pairwise_sum(&w);
        if !positive(total) {
            return None;
        }
        let undated = self
            .p
            .oil_gas_undated
            .as_deref()
            .is_some_and(|u| pairwise_sum(&gather(u, idx)) > MAX_UNDATED * total);
        Some(Weights::uniform(w, undated, Level::Gem))
    }

    fn mining(&self, idx: &[usize], coal_share: f64) -> Option<Weights> {
        let Some(coal) = self.p.coal.as_deref() else {
            return self.plain(Level::Sites, true, idx);
        };
        let coal = gather(coal, idx);
        let sites = self.p.sites.as_deref().map(|s| gather(s, idx));
        let coal_sum = pairwise_sum(&coal);
        let sites_sum = sites.as_deref().map_or(0.0, pairwise_sum);
        let w = match sites {
            Some(sites) if coal_sum > 0.0 && sites_sum > 0.0 => coal
                .iter()
                .zip(&sites)
                .map(|(c, s)| coal_share * c / coal_sum + (1.0 - coal_share) * s / sites_sum)
                .collect(),
            _ if coal_sum > 0.0 => coal,
            Some(sites) if sites_sum > 0.0 => sites,
            _ => return None,
        };
        Some(Weights::uniform(w, false, Level::Mining))
    }

    fn accounts(&self, idx: &[usize]) -> Option<Weights> {
        let a = self.p.accounts.as_ref()?;
        let w = gather(&a.value, idx);
        (w.iter().all(|x| x.is_finite()) && pairwise_sum(&w) > 0.0).then(|| Weights {
            imputed: idx.iter().map(|&i| a.estimate[i]).collect(),
            level: vec![Level::Accounts; idx.len()],
            w,
        })
    }

    /// Regional output less the country's extraction of crude oil and gas where good 1's fields
    /// are, not below zero: `w` places the output of the goods in the groups `of`, which hold the extraction. Refining
    /// stays, since it is manufacturing (RFC 0690). Unchanged where the country's extraction (ICIO)
    /// or its fields are unknown.
    fn less_extraction(
        &self,
        mut w: Weights,
        idx: &[usize],
        code: &str,
        e: &Economy,
        of: impl Fn(Group) -> bool,
    ) -> Weights {
        let extraction = extraction_va(&e.table);
        let fields = [Step::Plain(Level::Eia, false), Step::Gem]
            .iter()
            .find_map(|&step| self.weights(step, idx, code, e));
        let Some(fields) = fields.filter(|_| extraction > 0.0) else {
            return w;
        };
        let goods = self.goods.list.iter().zip(&e.table.va);
        let output: Vec<f64> = goods
            .filter(|(g, _)| of(g.group))
            .map(|(_, va)| *va)
            .collect();
        let output = pairwise_sum(&output);
        let (all, placed) = (pairwise_sum(&w.w), pairwise_sum(&fields.w));
        let left: Vec<f64> = (w.w.iter().zip(&fields.w))
            .map(|(x, f)| (x / all * output - f / placed * extraction).max(0.0))
            .collect();
        if pairwise_sum(&left) > 0.0 {
            w.w = left;
        }
        w
    }

    /// The column's shares for matched provinces; the share of unmatched regions goes to the
    /// unmatched provinces by the stand-in (else population). `level` is that of matched and of
    /// unmatched provinces.
    fn regions(
        &self,
        r: &Regions,
        idx: &[usize],
        code: &str,
        level: [Level; 2],
    ) -> Option<Weights> {
        let d = gather(&r.value, idx);
        let matched: Vec<bool> = d.iter().map(|x| x.is_finite()).collect();
        let on: Vec<f64> = d.iter().copied().filter(|x| x.is_finite()).collect();
        let on_sum = pairwise_sum(&on);
        if on.is_empty() || !positive(on_sum) {
            return None;
        }
        let rest = r.rest.get(code).copied().unwrap_or(0.0);
        let others: Vec<usize> = idx
            .iter()
            .zip(&matched)
            .filter(|(_, m)| !**m)
            .map(|(i, _)| *i)
            .collect();
        let mut w = vec![0.0; idx.len()];
        if rest > 0.0 && !others.is_empty() {
            let sub = match self.p.gdp.as_deref().map(|g| gather(g, &others)) {
                Some(g) if pairwise_sum(&g) > 0.0 => g,
                _ => gather(self.population, &others),
            };
            let sub_sum = pairwise_sum(&sub);
            let mut sub = sub.into_iter();
            for (k, &m) in matched.iter().enumerate() {
                w[k] = if m {
                    (1.0 - rest) * d[k] / on_sum
                } else {
                    rest * sub.next().unwrap_or(0.0) / sub_sum
                };
            }
        } else {
            for (k, &m) in matched.iter().enumerate() {
                if m {
                    w[k] = d[k];
                }
            }
        }
        Some(Weights {
            w,
            imputed: matched
                .iter()
                .zip(idx)
                .map(|(m, &i)| !m || r.shared[i])
                .collect(),
            level: matched.iter().map(|&m| level[usize::from(!m)]).collect(),
        })
    }
}

/// VA by province and good with its imputed flag and proxy level (see the module notes).
pub fn allocate(
    goods: &Goods,
    country_io: &BTreeMap<String, Economy>,
    provinces: &Provinces,
    proxies: &Proxies,
) -> Result<Downscaled, String> {
    let country = &provinces.country;
    let n = country.len();
    let mut va = vec![vec![0.0; goods.len()]; n];
    let mut imputed = vec![vec![false; goods.len()]; n];
    let mut level = vec![vec![Level::Population; goods.len()]; n];
    let chains = Chains {
        goods,
        p: proxies,
        population: &provinces.population,
    };
    let codes: BTreeSet<&str> = country.iter().map(String::as_str).collect();
    for &code in &codes {
        let Some(e) = country_io.get(code) else {
            continue;
        };
        let here: Vec<usize> = (0..n).filter(|&i| country[i] == code).collect();
        for &i in &here {
            imputed[i].fill(e.va_basis != Basis::Icio);
        }
        let idx: Vec<usize> = here
            .iter()
            .copied()
            .filter(|&i| provinces.working_age[i] >= MIN_WORKING_AGE)
            .collect();
        if idx.is_empty() {
            let mut k = here[0];
            for &i in &here {
                if provinces.working_age[i] > provinces.working_age[k] {
                    k = i;
                }
            }
            va[k].clone_from(&e.table.va);
            imputed[k].fill(true);
            level[k].fill(Level::Largest);
            continue;
        }
        for g in 0..goods.len() {
            let w = chain(goods, g)
                .iter()
                .find_map(|&step| chains.weights(step, &idx, code, e))
                .ok_or_else(|| format!("{code}: no proxy of good {g} has a positive total"))?;
            let total = pairwise_sum(&w.w);
            for (k, &i) in idx.iter().enumerate() {
                va[i][g] = e.table.va[g] * w.w[k] / total;
                imputed[i][g] |= w.imputed[k];
                level[i][g] = w.level[k];
            }
        }
    }
    let dropped = country_io
        .iter()
        .filter(|(k, e)| !codes.contains(k.as_str()) && pairwise_sum(&e.table.va) > 0.0)
        .map(|(k, _)| k.clone())
        .collect();
    Ok(Downscaled {
        country: country.clone(),
        va,
        imputed,
        level,
        dropped,
    })
}

/// Per good: share of the world's VA of that good placed by each proxy level, in `LEVELS` order.
pub fn coverage(out: &Downscaled) -> Vec<Vec<(Level, f64)>> {
    (0..out.va.first().map_or(0, Vec::len))
        .map(|g| {
            let column: Vec<f64> = out.va.iter().map(|v| v[g]).collect();
            let total = pairwise_sum(&column);
            if !positive(total) {
                return Vec::new();
            }
            let mut by = [0.0; LEVELS.len()];
            for (v, l) in column.iter().zip(&out.level) {
                by[l[g] as usize] += v;
            }
            LEVELS
                .iter()
                .zip(by)
                .filter(|(_, v)| *v > 0.0)
                .map(|(l, v)| (*l, v / total))
                .collect()
        })
        .collect()
}

fn percent(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

/// The proxy coverage by good, the DOSE match rate and the countries with VA but no province.
pub fn report(goods: &Goods, out: &Downscaled, m: &DoseMatch) -> String {
    let mut lines = vec!["Proxy coverage (share of world VA by good):".to_owned()];
    for (g, mut shares) in coverage(out).into_iter().enumerate() {
        shares.sort_by(|a, b| b.1.total_cmp(&a.1));
        let parts: Vec<String> = shares
            .iter()
            .map(|(l, v)| format!("{} {}", l.name(), percent(*v)))
            .collect();
        lines.push(format!("  {}: {}", goods.list[g].name, parts.join(", ")));
    }
    lines.push(format!(
        "DOSE regions matched: {} of {} ({}); {} of their manufacturing GVA",
        m.matched,
        m.regions,
        percent(m.rate()),
        percent(m.gva_share)
    ));
    if !out.dropped.is_empty() {
        lines.push(format!(
            "Countries with VA but no province: {}",
            out.dropped.join(", ")
        ));
    }
    lines.join("\n")
}

/// Python's `str.isspace`: Unicode whitespace and the four information separators.
fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// A name as matching compares it: NFC, case-folded, without surrounding whitespace.
fn key(name: &str) -> String {
    let nfc = ComposingNormalizer::new_nfc().normalize(name);
    CaseMapper::new()
        .fold_string(&nfc)
        .trim_matches(is_py_space)
        .to_owned()
}

/// Natural Earth adm1_code of a province, without the ".k" of a split region's parts.
pub fn base(province_id: &str) -> &str {
    match province_id.rsplit_once('.') {
        Some((head, tail))
            if !head.is_empty() && !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) =>
        {
            head
        }
        _ => province_id,
    }
}

/// A DOSE column by province with its unmatched share by pack country, and the match counts.
///
/// A DOSE region matches the one Natural Earth region of its country (`iso`: pack code to ISO)
/// whose primary name equals it, ignoring case; else the one with any name equal to it. A name
/// shared by two regions matches neither, and a region takes one DOSE region at most. The parts
/// of a split region share its value by `weight`. A group of `groups` (by pack country) then shares
/// the sum of its regions among those of its provinces that no other region matched, so a region
/// that held a later province before a split covers both until the later one has its own row. The
/// unmatched share counts the regions DOSE lacks at their population share (`Dose::coverage`).
pub fn match_dose(
    dose: &BTreeMap<String, Dose>,
    ids: &[String],
    country: &[String],
    names: &BTreeMap<String, Vec<String>>,
    weight: &[f64],
    iso: &Names,
    groups: &BTreeMap<String, Vec<Regional>>,
) -> (Regions, DoseMatch) {
    let iso_of = |c: &str| iso.get(c).cloned().unwrap_or_else(|| c.to_owned());
    let mut proxy = vec![f64::NAN; ids.len()];
    let mut shared = vec![false; ids.len()];
    // Provinces by ISO code and base region, in province order.
    let mut bases: BTreeMap<String, Vec<(String, Vec<usize>)>> = BTreeMap::new();
    let mut pack_code: BTreeMap<String, String> = BTreeMap::new();
    for (i, (pid, c)) in ids.iter().zip(country).enumerate() {
        let own = bases.entry(iso_of(c)).or_default();
        let b = base(pid);
        match own.iter_mut().find(|(x, _)| x == b) {
            Some((_, members)) => members.push(i),
            None => own.push((b.to_owned(), vec![i])),
        }
        pack_code.insert(iso_of(c), c.clone());
    }
    let keys: BTreeMap<&str, Vec<String>> = names
        .iter()
        .map(|(b, n)| (b.as_str(), n.iter().map(|x| key(x)).collect()))
        .collect();
    let mut rest = BTreeMap::new();
    let mut by_country = BTreeMap::new();
    let (mut matched_gva, mut total_gva) = (0.0, 0.0);
    let (mut matched, mut regions) = (0, 0);
    for (code, d) in dose {
        let values = &d.values;
        regions += values.len();
        total_gva += py_sum(values.iter().map(|(_, v)| *v));
        let Some(own) = bases.get(code) else {
            by_country.insert(code.clone(), (0, values.len()));
            continue;
        };
        let mut sorted: Vec<&(String, f64)> = values.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        // (region, its value, the base region it matched), in Python's insertion order.
        let mut found: Vec<(&str, f64, &str)> = Vec::new();
        for primary in [true, false] {
            for (region, value) in &sorted {
                if found.iter().any(|f| f.0 == region) {
                    continue;
                }
                let k = key(region);
                let hits: Vec<&str> = own
                    .iter()
                    .map(|(b, _)| b.as_str())
                    .filter(|b| {
                        let all = keys.get(b).map_or(&[][..], Vec::as_slice);
                        let compared = if primary {
                            &all[..all.len().min(1)]
                        } else {
                            all
                        };
                        compared.contains(&k)
                    })
                    .collect();
                if let [hit] = hits[..]
                    && !found.iter().any(|f| f.2 == hit)
                {
                    found.push((region.as_str(), *value, hit));
                }
            }
        }
        // (regions, their sum, the base regions they cover)
        let mut placed: Vec<(Vec<&str>, f64, Vec<&str>)> = found
            .iter()
            .map(|&(region, value, b)| (vec![region], value, vec![b]))
            .collect();
        for g in groups.get(&pack_code[code]).into_iter().flatten() {
            let of = |r: &String| values.iter().find(|(name, _)| name == r).map(|(_, v)| *v);
            let Some(sum) = g.regions.iter().map(of).sum::<Option<f64>>() else {
                continue;
            };
            let regions: Vec<&str> = g.regions.iter().map(String::as_str).collect();
            placed.retain(|(r, ..)| !r.iter().any(|r| regions.contains(r)));
            let covered: Vec<&str> = own
                .iter()
                .map(|(b, _)| b.as_str())
                .filter(|b| g.provinces.iter().any(|p| p == b))
                .filter(|b| !placed.iter().any(|(.., of)| of.contains(b)))
                .collect();
            if !covered.is_empty() {
                placed.push((regions, sum, covered));
            }
        }
        for (_, value, covered) in &placed {
            let members: Vec<usize> = own
                .iter()
                .filter(|(b, _)| covered.contains(&b.as_str()))
                .flat_map(|(_, members)| members.iter().copied())
                .collect();
            let w = gather(weight, &members);
            let total = pairwise_sum(&w);
            for (k, &i) in members.iter().enumerate() {
                shared[i] = covered.len() > 1;
                proxy[i] = if total > 0.0 {
                    value * (w[k] / total)
                } else {
                    value * (1.0 / members.len() as f64)
                };
            }
        }
        let got = py_sum(placed.iter().map(|p| p.1));
        let total = py_sum(values.iter().map(|(_, v)| *v));
        rest.insert(
            pack_code[code].clone(),
            if total > 0.0 {
                1.0 - d.coverage * got / total
            } else {
                0.0
            },
        );
        let count = placed.iter().map(|p| p.0.len()).sum();
        matched += count;
        matched_gva += got;
        by_country.insert(code.clone(), (count, values.len()));
    }
    let gva_share = if total_gva > 0.0 {
        matched_gva / total_gva
    } else {
        0.0
    };
    (
        Regions {
            value: proxy,
            shared,
            rest,
        },
        DoseMatch {
            matched,
            regions,
            gva_share,
            by_country,
        },
    )
}

/// Weights of points summed by the province owning their cell; points with no owner are dropped.
pub fn point_sums<'a>(
    points: impl IntoIterator<Item = &'a Asset>,
    owner: &mut CellOwner,
    n: usize,
) -> Result<Vec<f64>, String> {
    let mut out = vec![0.0; n];
    for a in points {
        let k = owner.of_point(a.lat, a.lon)?;
        if k >= 0 {
            let slot = out
                .get_mut(k as usize)
                .ok_or_else(|| format!("cell owner {k} is not one of {n} provinces"))?;
            *slot += a.weight;
        }
    }
    Ok(out)
}

/// The provinces table columns the proxies read.
pub struct Geography {
    /// Province id.
    pub id: Vec<String>,
    /// Pack country code.
    pub country: Vec<String>,
    /// Whether the province touches the coast.
    pub coastal: Vec<bool>,
    /// Anchor longitude in degrees.
    pub lon: Vec<f64>,
    /// Anchor latitude in degrees.
    pub lat: Vec<f64>,
    /// Mineral site counts by resource group, in `RESOURCES` order.
    pub res: [Vec<u32>; RESOURCES.len()],
}

fn add_shares(out: &mut [f64], idx: &[usize], value: f64, w: &[f64]) {
    let total = pairwise_sum(w);
    for (k, &i) in idx.iter().enumerate() {
        out[i] += value * w[k] / total;
    }
}

/// US province weights for crude oil and gas from EIA 2000 state production, combined by heat
/// content (Btu).
///
/// A state's own production is spread over its provinces by the GEM weight of the onshore fields
/// in them, else by population. Federal offshore production (`OFFSHORE`) goes to the coastal
/// provinces of the adjacent states: each US offshore GEM field in the area adds its weight to
/// the nearest of them; without such fields, by population.
pub fn eia_oil_gas(
    seds: &BTreeMap<String, f64>,
    geo: &Geography,
    states: &BTreeMap<String, String>,
    owner: &mut CellOwner,
    population: &[f64],
    assets: Option<&[Asset]>,
) -> Result<Vec<f64>, String> {
    let n = geo.id.len();
    let state: Vec<&str> = geo
        .id
        .iter()
        .zip(&geo.country)
        .map(|(id, c)| {
            if c == "USA" {
                states.get(base(id)).map_or("", String::as_str)
            } else {
                ""
            }
        })
        .collect();
    let us: Vec<&Asset> = assets
        .unwrap_or_default()
        .iter()
        .filter(|a| a.country == "United States")
        .collect();
    let onshore = point_sums(us.iter().copied().filter(|a| !a.offshore), owner, n)?;
    let mut out = vec![0.0; n];
    for (code, &value) in seds {
        let idx: Vec<usize> = (0..n).filter(|&i| state[i] == code).collect();
        if OFFSHORE.iter().any(|(area, _)| area == code) || value <= 0.0 || idx.is_empty() {
            continue;
        }
        let on = gather(&onshore, &idx);
        let w = if pairwise_sum(&on) > 0.0 {
            on
        } else {
            gather(population, &idx)
        };
        add_shares(&mut out, &idx, value, &w);
    }
    for (area, coast) in OFFSHORE {
        let idx: Vec<usize> = (0..n)
            .filter(|&i| geo.coastal[i] && coast.contains(&state[i]))
            .collect();
        let value = seds.get(area).copied().unwrap_or(0.0);
        if value <= 0.0 || idx.is_empty() {
            continue;
        }
        let mut w = vec![0.0; idx.len()];
        for a in &us {
            // Gulf of Mexico east of 100 W; the Pacific area off California south of 50 N
            // (Alaska is a state's own).
            let inside = if area == "X3" {
                a.lon > -100.0
            } else {
                a.lon <= -100.0 && a.lat < 50.0
            };
            if !(a.offshore && inside) {
                continue;
            }
            let cos = libm::cos(a.lat.to_radians());
            let mut best = (f64::INFINITY, 0);
            for (k, &i) in idx.iter().enumerate() {
                let (dy, dx) = (geo.lat[i] - a.lat, (geo.lon[i] - a.lon) * cos);
                let d = dy * dy + dx * dx;
                if d < best.0 {
                    best = (d, k);
                }
            }
            w[best.1] += a.weight;
        }
        if !positive(pairwise_sum(&w)) {
            w = gather(population, &idx);
        }
        add_shares(&mut out, &idx, value, &w);
    }
    Ok(out)
}

/// P1 producing and past-producing mineral sites per province, all resource groups.
pub fn mineral_sites(res: &[Vec<u32>]) -> Vec<f64> {
    let n = res.first().map_or(0, Vec::len);
    (0..n)
        .map(|i| res.iter().fold(0.0, |s, r| s + f64::from(r[i])))
        .collect()
}

/// MapSPAM physical area summed over its crops (all technologies), per province.
pub fn cropland(spam: &Path, owner: &mut CellOwner) -> Result<Vec<f64>, String> {
    province_population(&mut spam_physical_area(spam)?, owner, BLOCK_ROWS)
}

/// Kummu et al. gridded GDP (PPP, constant 2011 international dollars) of one year per province.
pub fn gridded_gdp(path: &Path, owner: &mut CellOwner) -> Result<Vec<f64>, String> {
    province_population(&mut geotiff::open(path)?, owner, BLOCK_ROWS)
}

/// Every proxy from the fetch cache and the P1 tables at the origin `year`; `national` is that
/// year's population by ISO code (WDI), `gem` is (coal mines, oil and gas fields) or None.
/// Gridded GDP is used when its file is in the cache (it is a manual, optional download).
#[allow(clippy::too_many_arguments)]
pub fn load_proxies(
    cache: &crate::cache::Cache,
    geo: &Geography,
    owner: &mut CellOwner,
    population: &[f64],
    national: &BTreeMap<String, f64>,
    iso: &Names,
    gem: Option<(PathBuf, PathBuf)>,
    year: i64,
) -> Result<(Proxies, DoseMatch), String> {
    let n = geo.id.len();
    let crops = cropland(&cache.open(SPAM)?, owner)?;
    let gdp = cache
        .open_optional(kummu(year))?
        .map(|k| gridded_gdp(&k, owner))
        .transpose()?;
    let oil = gem
        .as_ref()
        .map(|(_, oil)| read_gem_oil_gas(oil, year))
        .transpose()?;
    let gdp = stand_in(gdp.as_deref(), population, &geo.country);
    let split = gdp.as_deref().unwrap_or(population);
    let names = province_names(&cache.open(ADMIN1)?)?;
    let groups = factories::dose_groups()?;
    let placed = |column: &str| -> Result<(Regions, DoseMatch), String> {
        let regions = read_dose(&cache.open(DOSE)?, column, national, year, WINDOW)?;
        Ok(match_dose(
            &regions,
            &geo.id,
            &geo.country,
            &names,
            split,
            iso,
            &groups,
        ))
    };
    let (dose, matched) = placed(INDUSTRY)?;
    let (dose_output, _) = placed(OUTPUT)?;
    let accounts = factories::load(cache, &geo.id, &geo.country, split, year)?;
    let (oil_gas, oil_gas_undated) = match &oil {
        Some(oil) => (
            Some(point_sums(oil, owner, n)?),
            Some(point_sums(oil.iter().filter(|a| !a.dated), owner, n)?),
        ),
        None => (None, None),
    };
    let eia = eia_oil_gas(
        &read_seds(&cache.open(SEDS)?, year)?,
        geo,
        &us_states(&cache.open(ADMIN1)?)?,
        owner,
        population,
        oil.as_deref(),
    )?;
    let coal = match &gem {
        Some((coal, _)) => Some(point_sums(&read_gem_coal(coal, year)?, owner, n)?),
        None => None,
    };
    let proxies = Proxies {
        crops: Some(crops),
        oil_gas,
        oil_gas_undated,
        eia: Some(eia),
        coal,
        sites: Some(mineral_sites(&geo.res)),
        accounts: Some(accounts),
        dose: Some(dose),
        dose_output: Some(dose_output),
        gdp,
    };
    Ok((proxies, matched))
}
