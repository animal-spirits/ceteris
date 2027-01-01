//! The economic tables at the pack's origin year of pack format 3 (specs/econ/SPEC.md, Pack
//! additions), built from the P1 tables of a pack and the fetch cache.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use arrow_array::types::{Float64Type, UInt8Type, UInt32Type};
use arrow_array::{
    Array, ArrayRef, BooleanArray, Float64Array, RecordBatch, StringArray, UInt8Array,
};
use arrow_ipc::reader::FileReader;

use super::downscale::{self, Downscaled, GEM, Geography, Provinces, RESOURCES};
use super::gateways::{self, Edges, Nodes};
use super::goods::{Goods, TEN};
use super::theta::{self, ClassTable};
use super::{
    catch_up, cohorts, currencies, drift, elasticities, emissions, factors, fertility,
    fertility_trend, fiscal, foreign, fuels, headship, icio, internal_moves, migrants, monetary,
    mortality, people, price_level, progression, settlement, shocks, tariffs, transfers,
};
use crate::json::Json;
use crate::numeric::pairwise_sum;
use crate::raster::geotiff;
use crate::raster::population::{BLOCK_ROWS, CellOwner, province_population};
use crate::read::baci::{read_hs_cpa, trade_by_country, trade_by_good};
use crate::read::icio::{aggregate, load_wdi, use_by_origin};
use crate::read::natural_earth::{iso3_by_iso2, read_codes};
use crate::read::people::{N_EDU, WIC, load_observed, parts, read_wic_cohorts};
use crate::read::tariffs::{DTA, GRAVITY, read_cepii, read_dta};
use crate::read::wdi::{read_rates, read_wdi};
use crate::read::wpp::{
    BySexBand, INDICATORS, LIFE_TABLE, POPULATION, POPULATION_JANUARY, read_indicators,
    read_infant_rows, read_life_tables, read_population, read_population_years,
};
use crate::read::{aamne, dyb, sea};
use crate::sources::workspace_root;
use crate::table;

/// The written tables, in writing order.
pub const TABLES: [&str; 18] = [
    "econ_goods.arrow",
    "econ_countries.arrow",
    "econ_io.arrow",
    "econ_provinces.arrow",
    "econ_pops.arrow",
    "econ_tariffs.arrow",
    "gateways.arrow",
    "econ_home_shares.arrow",
    icio::USE_BY_ORIGIN,
    "econ_supply_shocks.arrow",
    currencies::TABLE,
    mortality::TABLE,
    cohorts::TABLE,
    mortality::COUNTRY_TABLE,
    fertility::TABLE,
    progression::TABLE,
    headship::TABLE,
    monetary::TABLE,
];

/// The tables written after [`TABLES`] where their sources are cached (ADRs 0983 and 0988): the
/// public finances, all or none, the migrants, the settlement classes, the
/// fuel taxes, the emissions, what the catch-up starts from and how births changed before the origin.
pub const OPTIONAL: [&str; 9] = [
    fiscal::TABLES[0],
    fiscal::TABLES[1],
    fiscal::TABLES[2],
    migrants::TABLE,
    settlement::TABLE,
    fuels::TABLE,
    emissions::TABLE,
    catch_up::TABLE,
    fertility_trend::TABLE,
];

/// Whether the econ build writes `table`: [`TABLES`] and [`OPTIONAL`].
pub fn is_table(table: &str) -> bool {
    TABLES.contains(&table) || OPTIONAL.contains(&table)
}
/// The WorldPop 1 km population raster of `year`.
pub fn worldpop(year: i64) -> String {
    format!("ppp_{year}_1km_Aggregated.tif")
}
pub use crate::read::natural_earth::ADMIN0;
pub const BACI: &str = "BACI_HS92_V202601.zip";
pub const HS_KEY: &str = "OECD-Bilateral-Trade-in-Goods-End-use-Conversion-Key.xlsx";

/// The written tables: file name and SHA-256 of its bytes, in writing order.
#[derive(Debug)]
pub struct BuildReport {
    pub tables: Vec<(String, [u8; 32])>,
    /// The sources each table derives from, by table: those of the files opened for it alone or
    /// for every table ([`crate::cache::Cache::only_for`], RFC 0568).
    pub lineage: BTreeMap<String, BTreeSet<String>>,
    pub stats: BuildStats,
    /// Human-readable summaries of the built tables.
    pub summary: Vec<String>,
}

/// Counts and shares of the built tables, the `econ` stats of the pack manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildStats {
    pub gateways: usize,
    /// Gateways by kind, in `gateways::KINDS` order.
    pub gateway_kinds: [usize; gateways::KINDS.len()],
    pub tariff_importers_own: usize,
    pub tariff_agreement_pairs: usize,
    /// Rounded to 4 decimals, as are the shares below.
    pub dose_match_rate: f64,
    pub provinces_with_va: usize,
    pub va_imputed_share: f64,
}

impl BuildStats {
    fn new(
        gw: &[gateways::Gateway],
        rates: &tariffs::Tariffs,
        matched: &downscale::DoseMatch,
        placed: &Downscaled,
    ) -> Self {
        let mut gateway_kinds = [0; gateways::KINDS.len()];
        for g in gw {
            gateway_kinds[usize::from(g.kind)] += 1;
        }
        let pairs: usize = rates
            .agreement
            .iter()
            .map(|row| row.iter().filter(|&&a| a).count())
            .sum();
        let va: Vec<f64> = placed.va.iter().flatten().copied().collect();
        let imputed: Vec<f64> = placed
            .va
            .iter()
            .flatten()
            .zip(placed.imputed.iter().flatten())
            .filter_map(|(&v, &i)| i.then_some(v))
            .collect();
        BuildStats {
            gateways: gw.len(),
            gateway_kinds,
            tariff_importers_own: rates.imputed.iter().filter(|&&i| !i).count(),
            tariff_agreement_pairs: pairs / 2,
            dose_match_rate: round4(matched.rate()),
            provinces_with_va: placed
                .va
                .iter()
                .filter(|v| pairwise_sum(&v[..]) > 0.0)
                .count(),
            va_imputed_share: round4(pairwise_sum(&imputed) / pairwise_sum(&va)),
        }
    }

    /// The stats as the manifest writes them.
    pub fn json(&self) -> Json {
        let count = |n: usize| Json::Int(i64::try_from(n).expect("count fits i64"));
        Json::object([
            ("gateways", count(self.gateways)),
            (
                "gateway_kinds",
                Json::object(
                    gateways::KINDS
                        .iter()
                        .zip(self.gateway_kinds)
                        .map(|(k, n)| (k, count(n))),
                ),
            ),
            ("tariff_importers_own", count(self.tariff_importers_own)),
            ("tariff_agreement_pairs", count(self.tariff_agreement_pairs)),
            ("dose_match_rate", Json::Float(self.dose_match_rate)),
            ("provinces_with_va", count(self.provinces_with_va)),
            ("va_imputed_share", Json::Float(self.va_imputed_share)),
        ])
    }
}

/// Python's `round(x, 4)`: the decimal nearest the exact binary value.
fn round4(x: f64) -> f64 {
    format!("{x:.4}").parse().expect("formatted float parses")
}

/// String columns of a pack table, every batch in order.
pub(crate) fn strings<const N: usize>(
    path: &Path,
    columns: [&str; N],
) -> Result<[Vec<String>; N], String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let reader =
        FileReader::try_new(File::open(path).map_err(|e| fail(&e))?, None).map_err(|e| fail(&e))?;
    let mut out: [Vec<String>; N] = std::array::from_fn(|_| Vec::new());
    for batch in reader {
        let batch = batch.map_err(|e| fail(&e))?;
        for (column, values) in columns.iter().zip(&mut out) {
            let a = batch
                .column_by_name(column)
                .ok_or_else(|| fail(&format!("no column {column}")))?;
            let a = a
                .as_any()
                .downcast_ref::<StringArray>()
                .ok_or_else(|| fail(&format!("{column} is not a string column")))?;
            if a.null_count() > 0 {
                return Err(fail(&format!("null in {column}")));
            }
            values.extend(a.iter().flatten().map(str::to_owned));
        }
    }
    Ok(out)
}

/// One boolean column of a pack table, every batch in order.
fn flags(path: &Path, column: &str) -> Result<Vec<bool>, String> {
    Ok(table::arrays::<BooleanArray>(path, column)?
        .iter()
        .flat_map(|a| a.values().iter())
        .collect())
}

/// The provinces table columns the downscaling proxies read.
pub fn read_geography(pack: &Path) -> Result<Geography, String> {
    let path = pack.join("provinces.arrow");
    let [id, country] = strings(&path, ["id", "country"])?;
    let mut res: [Vec<u32>; RESOURCES.len()] = Default::default();
    for (r, name) in res.iter_mut().zip(RESOURCES) {
        *r = table::values::<UInt32Type>(&path, &format!("res_{name}"))?;
    }
    Ok(Geography {
        id,
        country,
        coastal: flags(&path, "coastal")?,
        lon: table::values::<Float64Type>(&path, "lon")?,
        lat: table::values::<Float64Type>(&path, "lat")?,
        res,
    })
}

/// `econ_provinces.arrow` columns of the downscaled VA (million USD per year), its imputed flag
/// and proxy level by good.
fn va_columns(goods: &Goods, placed: &Downscaled) -> Vec<(String, ArrayRef)> {
    let n = goods.len();
    let mut cols: Vec<(String, ArrayRef)> = Vec::new();
    for g in 0..n {
        cols.push((
            format!("va_{g}"),
            Arc::new(placed.va.iter().map(|v| v[g]).collect::<Float64Array>()),
        ));
    }
    for g in 0..n {
        cols.push((
            format!("va_imputed_{g}"),
            Arc::new(
                placed
                    .imputed
                    .iter()
                    .map(|v| Some(v[g]))
                    .collect::<BooleanArray>(),
            ),
        ));
    }
    for g in 0..n {
        cols.push((
            format!("va_level_{g}"),
            Arc::new(
                placed
                    .level
                    .iter()
                    .map(|v| v[g] as u8)
                    .collect::<UInt8Array>(),
            ),
        ));
    }
    cols
}

fn read_graph(pack: &Path) -> Result<(Nodes, Edges), String> {
    let (nodes, edges) = (pack.join("nodes.arrow"), pack.join("edges.arrow"));
    Ok((
        Nodes {
            kind: table::values::<UInt8Type>(&nodes, "kind")?,
            province: table::values::<UInt32Type>(&nodes, "province")?,
            lon: table::values::<Float64Type>(&nodes, "lon")?,
            lat: table::values::<Float64Type>(&nodes, "lat")?,
        },
        Edges {
            a: table::values::<UInt32Type>(&edges, "a")?,
            b: table::values::<UInt32Type>(&edges, "b")?,
            mode: table::values::<UInt8Type>(&edges, "mode")?,
        },
    ))
}

fn write(
    out: &Path,
    name: &str,
    columns: Vec<(String, ArrayRef)>,
) -> Result<(String, [u8; 32]), String> {
    write_batch(out, name, &table::batch(columns)?)
}

fn write_batch(out: &Path, name: &str, batch: &RecordBatch) -> Result<(String, [u8; 32]), String> {
    let path = out.join(name);
    let digest = table::write(&path, batch, &BTreeMap::new())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((name.to_owned(), digest))
}

/// `econ_goods.arrow`: name, whether the good is traded, tonnes per USD, inventory coverage,
/// and the good's theta class with that class's harmonic and arithmetic mean theta (ADRs 0023
/// and 0101; 0 for local goods).
fn goods_columns(
    goods: &Goods,
    weight: Vec<f64>,
    (of, arithmetic, harmonic): &ClassTable,
) -> Vec<(String, ArrayRef)> {
    let n = goods.len();
    let per_good = |class_value: &[f64]| -> ArrayRef {
        Arc::new(
            (0..n)
                .map(|g| of.get(g).map_or(0.0, |&c| class_value[usize::from(c)]))
                .collect::<Float64Array>(),
        )
    };
    let mut columns: Vec<(String, ArrayRef)> = vec![
        (
            "name".into(),
            Arc::new(StringArray::from_iter_values(
                goods.list.iter().map(|g| g.name),
            )),
        ),
        (
            "traded".into(),
            Arc::new((0..n).map(|g| g < goods.traded).collect::<BooleanArray>()),
        ),
        ("weight".into(), Arc::new(Float64Array::from(weight))),
        (
            "coverage".into(),
            Arc::new(
                goods
                    .list
                    .iter()
                    .map(|g| g.coverage)
                    .collect::<Float64Array>(),
            ),
        ),
        (
            "theta_class".into(),
            Arc::new(UInt8Array::from_iter_values(
                (0..n).map(|g| of.get(g).copied().unwrap_or(0)),
            )),
        ),
        ("theta_harmonic".into(), per_good(harmonic)),
        ("theta_arithmetic".into(), per_good(arithmetic)),
    ];
    // a reader knows those of the ten
    if goods.len() != TEN.len() {
        let of = |f: &dyn Fn(usize) -> u8| -> ArrayRef {
            Arc::new(UInt8Array::from_iter_values((0..n).map(f)))
        };
        columns.extend([
            (
                "storable".into(),
                Arc::new((0..n).map(|g| goods.storable(g)).collect::<BooleanArray>()) as ArrayRef,
            ),
            (
                "tariff_group".into(),
                of(&|g| u8::from(!goods.primary(g) && g < goods.traded)),
            ),
            ("category".into(), of(&|g| goods.category(g))),
            ("part_of".into(), of(&|g| goods.part_of_ten(g))),
        ]);
    }
    columns
}

/// Writes the econ tables of `pack` (its P1 tables) into `out`, reading the sources from `cache`,
/// at the origin year its manifest records (`config.year`).
pub fn build(
    goods: &Goods,
    pack: &Path,
    out: &Path,
    cache: &crate::cache::Cache,
) -> Result<BuildReport, String> {
    build_at(goods, pack, out, cache, crate::manifest::config_year(pack)?)
}

/// [`build`] at origin `year`, for a pack whose manifest is not written yet.
pub fn build_at(
    goods: &Goods,
    pack: &Path,
    out: &Path,
    cache: &crate::cache::Cache,
    year: i64,
) -> Result<BuildReport, String> {
    // The headship table's source is a manual entry: a missing or different file stops the
    // build before the long steps.
    let table50 = cache.only_for(&[headship::TABLE], || {
        dyb::verified(&crate::fetch::entries(&workspace_root())?, cache)
    })?;
    let [codes, sovereign] = strings(&pack.join("countries.arrow"), ["code", "sovereign"])?;
    let geo = read_geography(pack)?;
    let mut owner = CellOwner::read(&pack.join("cells.arrow"), geo.id.len())?;
    let country = geo.country.clone();
    let admin0 = cache.open(ADMIN0)?;

    let (iso, m49) = read_codes(&admin0)?;
    let obs = load_observed(cache, &admin0, year)?;
    let countries: Vec<(String, String)> = codes.iter().cloned().zip(sovereign).collect();
    let labour = people::country_labour(&countries, &obs, &iso)?;
    let raw = province_population(
        &mut geotiff::open(&cache.open(worldpop(year))?)?,
        &mut owner,
        BLOCK_ROWS,
    )?;
    let mut worldpop: BTreeMap<String, f64> = BTreeMap::new();
    for (c, p) in country.iter().zip(&raw) {
        *worldpop.entry(c.clone()).or_insert(0.0) += p;
    }
    let totals = people::national_population(&codes, &obs, &iso);
    let population = people::scale_to_national(&raw, &country, &totals);
    let classes_by_province = cache
        .only_for(&[settlement::TABLE], || {
            settlement::load(cache, &mut owner, year)
        })?
        .map(|layers| settlement::rows(&population, &layers));

    let wdi = load_wdi(cache, year)?;
    let hs = read_hs_cpa(&cache.open(HS_KEY)?)?;
    let by_good = trade_by_good(
        &cache.open(BACI)?,
        &goods.hs(&hs),
        goods.len(),
        &iso,
        &codes,
        year,
    )?;
    let real = aggregate(goods, &cache.open(icio::ICIO)?, year)?;
    let world = icio::impute_pack(
        goods, &countries, &real, &wdi, &obs, &iso, &worldpop, &by_good,
    )?;

    let pwt_levels = price_level::relative(&obs.price_level_pwt, "PWT", year)?;
    let [gdp, ppp, pop] = price_level::WDI_PRICE_LEVEL.map(|n| read_wdi(&cache.open(n)?));
    let gdp_by_year = gdp?;
    let wdi_level = price_level::wdi_implied(&gdp_by_year, &ppp?, &pop?);
    let screen = price_level::Screen::fit(&pwt_levels, &wdi.income)?;
    let levels = price_level::price_levels(
        &codes,
        &|c| parts(c, &iso),
        &|c| world.get(c).and_then(|e| e.donor.clone()),
        &pwt_levels,
        &price_level::relative(&wdi_level, "WDI", year)?,
        &wdi.income,
        &screen,
    )?;

    let working_age = population
        .iter()
        .zip(&country)
        .map(|(p, c)| {
            labour
                .get(c)
                .map(|l| p * l.working_age_share)
                .ok_or_else(|| format!("no labour inputs for {c}"))
        })
        .collect::<Result<Vec<f64>, String>>()?;
    let (proxies, matched) = cache.only_for(&["econ_provinces.arrow"], || {
        let gem = cache
            .open_together(&GEM)?
            .map(|p| (p[0].clone(), p[1].clone()));
        downscale::load_proxies(
            cache,
            &geo,
            &mut owner,
            &population,
            &obs.population,
            &iso,
            gem,
            year,
        )
    })?;
    let placed = downscale::allocate(
        goods,
        &world,
        &Provinces {
            country: country.clone(),
            population: population.clone(),
            working_age,
        },
        &proxies,
    )?;

    let weight = goods.weights(&cache.open(BACI)?, &cache.open(HS_KEY)?, year)?;
    let classes = theta::class_table(goods, &cache.open(BACI)?, &cache.open(HS_KEY)?, year)?;

    let trade = trade_by_country(&cache.open(BACI)?, &iso, &codes, year)?;
    let sovereigns: BTreeMap<String, String> = countries.iter().cloned().collect();
    let rates = cache.only_for(&["econ_tariffs.arrow"], || {
        let agreements = tariffs::pack_pairs(
            &read_cepii(&cache.open(GRAVITY)?, year)?
                .union(&read_dta(&cache.open(DTA)?, year)?)
                .cloned()
                .collect(),
            &codes,
            &iso,
        );
        tariffs::table(
            &read_rates(cache, year)?,
            &agreements,
            &codes,
            &iso,
            &obs,
            &sovereigns,
        )
    })?;
    let (nodes, edges) = read_graph(pack)?;
    let gw = gateways::select(&nodes, &edges, &country, &trade, gateways::TOTAL)?;

    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut countries_columns: Vec<(String, ArrayRef)> =
        vec![("code".into(), Arc::new(StringArray::from(codes.clone())))];
    countries_columns.extend(icio::country_columns(goods, &codes, &world, &wdi, &iso)?);
    countries_columns.extend(people::country_columns(&codes, &labour)?);
    let bases = price_level::bases(
        &codes,
        &|c| parts(c, &iso),
        &levels,
        &pwt_levels,
        &obs.price_basis_pwt,
    );
    countries_columns.extend(price_level::columns(&levels, &bases));
    let (pack_gdp, _) = icio::country_gdp(&codes, &world, &wdi, &iso)?;
    let current_account = cache.only_for(&["econ_countries.arrow"], || {
        read_wdi(&cache.open(transfers::CURRENT_ACCOUNT)?)
    })?;
    let imbalances = transfers::transfers(
        &codes,
        &iso,
        &pack_gdp,
        &current_account,
        &gdp_by_year,
        year,
    );
    countries_columns.extend(transfers::columns(&imbalances));
    // wealth shares from the origin year's Gini in every profile (ADRs 0311, 0312)
    countries_columns.extend(factors::wealth_columns(&factors::wealth(&codes, &|c| {
        labour.get(c).map(|l| l.gini)
    })?));
    // initial drift from PWT over the five years to the origin in every profile (ADR 0103)
    let drifts = drift::drifts(
        &codes,
        &|c| parts(c, &iso),
        &|c| labour.get(c).map(|l| l.labour_share),
        &obs.drift_pwt,
        &obs.region,
        year,
    )?;
    countries_columns.extend(drift::columns(&drifts));
    countries_columns.extend(elasticities::columns(
        &codes,
        &elasticities::parse(elasticities::CONFIG)?,
    ));
    // sector labour shares (ADR 0307) where SEA is cached
    let sea_path = cache.only_for(&["econ_countries.arrow"], || cache.open_optional(sea::SEA))?;
    if let Some(sea_path) = sea_path {
        let f = factors::factors(
            &codes,
            &|c| labour.get(c).map(|l| l.labour_share),
            &|c| world.get(c).map(|e| e.table.va.clone()),
            &|c| parts(c, &iso),
            &obs.gdp_per_capita,
            &sea::read_sea(goods, &sea_path, year)?,
        )?;
        countries_columns.extend(factors::columns(&f));
    }
    // foreign-owned shares and their owners (ADR 0309) where AAMNE is cached
    let aamne_paths = cache.only_for(&["econ_countries.arrow"], || {
        cache.open_together(&[aamne::VA, aamne::OUTPUT])
    })?;
    let foreign = if let Some(files) = aamne_paths {
        let (aamne_va, aamne_output) = (&files[0], &files[1]);
        let f = foreign::foreign(
            goods,
            &codes,
            &|c| parts(c, &iso),
            &|c| world.get(c).and_then(|e| e.donor.clone()),
            &pack_gdp,
            &aamne::read_owned(goods, aamne_va, year)?,
            &aamne::read_parents(goods, aamne_output, year)?,
        )?;
        let f = f.after_wear(foreign::wear(
            &codes,
            &|c| parts(c, &iso),
            &|c| labour.get(c).map(|l| l.labour_share),
            &obs.drift_pwt,
            year,
        )?);
        countries_columns.extend(foreign::columns(&f));
        Some(f)
    } else {
        None
    };
    let [
        goods_t,
        countries_t,
        io_t,
        provinces_t,
        pops_t,
        tariffs_t,
        gateways_t,
        home_shares_t,
        use_by_origin_t,
        shocks_t,
        currencies_t,
        mortality_t,
        cohorts_t,
        country_mortality_t,
        fertility_t,
        progression_t,
        headship_t,
        monetary_t,
    ] = TABLES;
    // ICIO use of each economy at the origin year, home and by origin, read once
    let (home_use, origin_use) = use_by_origin(goods, &cache.open(icio::ICIO)?, year)?;
    let supply_shocks = cache.only_for(&[shocks_t], || shocks::shocks(goods, cache, year))?;
    let open_people = |name: &str| {
        cache.only_for(
            &[
                mortality_t,
                cohorts_t,
                country_mortality_t,
                fertility_t,
                progression_t,
                headship_t,
                fertility_trend::TABLE,
            ],
            || cache.open(name),
        )
    };
    let life_tables = read_life_tables(&open_people(LIFE_TABLE)?, year)?;
    let world_table = mortality::world(&life_tables)?;
    let m49_to_iso: BTreeMap<i64, String> = m49.into_iter().map(|(i, m)| (m, i)).collect();
    let wic_cohorts = read_wic_cohorts(&open_people(WIC)?, year, &m49_to_iso)?;
    let wpp_population = read_population(&open_people(POPULATION)?, year)?;
    // the run starts on 1 January (RFC 0594); rates keep the 1 July persons they are per
    let wpp_january = read_population(&open_people(POPULATION_JANUARY)?, year)?;
    let mut persons: BTreeMap<String, f64> = BTreeMap::new();
    for (c, p) in country.iter().zip(&population) {
        *persons.entry(c.clone()).or_default() += p;
    }
    let wpp_totals = cohorts::wpp_totals(
        &countries,
        |c| parts(c, &iso),
        &icio::INSIDE,
        &wpp_january,
        &persons,
    )?;
    let (mut by_country, mut missing) = (BTreeMap::new(), Vec::new());
    for (code, sovereign) in &countries {
        match cohorts::country(
            &parts(code, &iso),
            &wic_cohorts,
            &wpp_totals[code].totals,
            || people::country_donor(code, sovereign, &wic_cohorts, &obs, &iso),
        ) {
            Ok(c) => {
                by_country.insert(code.clone(), c);
            }
            Err(e) => missing.push(format!("{code}: {e}")),
        }
    }
    if !missing.is_empty() {
        return Err(format!("cohorts: {}", missing.join("; ")));
    }
    // RFC 0547 (ADRs 0895 to 0898): each country on the life tables of the WPP rows its cohorts
    // use (ADRs 0734, 0742), its reference table and levels solved on its 2000 cohorts and
    // checked; a country without adults takes that rows' country's row, else the World line
    // (ADR 0735).
    let rows_of = |code: &str| wpp_totals[code].via.as_deref().unwrap_or(code).to_owned();
    // RFC 0556 (ADRs 0917 to 0920): the life table's rates and exits by kernel age group, the
    // rows of ages 0 and 1 of the same WPP rows (a `PARTS` country's combined) and each
    // country's share of those rows' 2000 births.
    let infant_rows = read_infant_rows(&open_people(LIFE_TABLE)?, year)?;
    let wpp_births: BTreeMap<String, f64> =
        crate::read::wpp::read_rates(&open_people(INDICATORS)?, year, "Births")?
            .into_iter()
            .map(|(c, b)| (c, 1000.0 * b))
            .collect();
    let under_5 = |p: &BySexBand| p[0][0] + p[1][0];
    // births per person aged 0 to 4 over every WPP country with both, for rows without births
    let (all_births, all_0) = wpp_births
        .iter()
        .filter_map(|(c, b)| Some((b, under_5(wpp_january.get(c)?))))
        .fold((0.0, 0.0), |(b, n), (x, y)| (b + x, n + y));
    let births_of = |code: &str| -> f64 {
        let own: f64 = by_country[code]
            .counts
            .iter()
            .map(|s| s[0].iter().sum::<u64>())
            .sum::<u64>() as f64;
        let sources = parts(&rows_of(code), &iso);
        let found: Vec<(f64, f64)> = sources
            .iter()
            .filter_map(|p| Some((*wpp_births.get(p)?, under_5(wpp_january.get(p)?))))
            .collect();
        if found.is_empty() {
            return mortality::births_share(all_births, own, all_0);
        }
        let (b, n) = found
            .iter()
            .fold((0.0, 0.0), |(b, n), &(x, y)| (b + x, n + y));
        mortality::births_share(b, own, n)
    };
    let world_infant = infant_rows
        .world
        .ok_or("WPP life tables: no World rows of ages 0 and 1")?;
    let world_line = mortality::world_row(world_table, &world_infant)?;
    let (mut solved, mut checked) = (BTreeMap::new(), BTreeMap::new());
    for (code, _) in &countries {
        if !mortality::has_adults(&by_country[code]) {
            continue;
        }
        let sources = parts(&rows_of(code), &iso);
        match mortality::country_tables(&sources, &life_tables, &infant_rows, &wpp_population)
            .and_then(|(t, infant)| {
                mortality::country(&t, &infant, births_of(code), &by_country[code])
            }) {
            Ok((m, c)) => {
                solved.insert(code.clone(), m);
                checked.insert(code.clone(), c);
            }
            Err(e) => missing.push(format!("{code}: {e}")),
        }
    }
    if !missing.is_empty() {
        return Err(format!("mortality: {}", missing.join("; ")));
    }
    let mut country_mortality = mortality::rows(&codes, rows_of, &solved, &world_line);
    // a country on another's row or the World line keeps its own share of births (ADR 0919)
    for (row, code) in country_mortality.iter_mut().zip(&codes) {
        row.life.births = births_of(code);
    }
    // ADR 0719 on the WPP rows the cohorts use (ADR 0728); a country without women aged 15 to
    // 49 takes that rows' country's row, else the World's over every pack country's women.
    let indicators = read_indicators(&open_people(INDICATORS)?, year)?;
    let mut built = BTreeMap::new();
    let mut world_women = [0u64; 4];
    for (code, _) in &countries {
        let women = fertility::women(&by_country[code]);
        if women.iter().sum::<u64>() == 0 {
            continue;
        }
        for (w, n) in world_women.iter_mut().zip(women) {
            *w += n;
        }
        match fertility::country_births(&parts(&rows_of(code), &iso), &indicators, &wpp_population)
            .and_then(|b| fertility::row(b, women))
        {
            Ok(f) => {
                built.insert(code.clone(), f);
            }
            Err(e) => missing.push(format!("{code}: {e}")),
        }
    }
    if !missing.is_empty() {
        return Err(format!("fertility: {}", missing.join("; ")));
    }
    let world_fertility = indicators
        .world
        .ok_or_else(|| "WPP indicators: no World row".to_owned())
        .and_then(|b| fertility::row(b, world_women))
        .map_err(|e| format!("fertility: World: {e}"))?;
    let country_fertility = fertility::rows(&codes, rows_of, &built, world_fertility);
    // how births changed before the origin, from the same WPP rows (RFC 0722)
    let sources: Vec<Vec<String>> = (codes.iter())
        .map(|code| parts(&rows_of(code), &iso))
        .collect();
    let trend = fertility_trend::rows(
        &sources,
        &fertility_trend::load(&open_people(INDICATORS)?, year)?,
        &wpp_population,
    );
    // ADRs 0720, 0730: the reconstruction rows the cohorts use, the donor's outside it, with
    // the survival of the pack country those rows belong to, else the country's own.
    let wic_before = read_wic_cohorts(&open_people(WIC)?, year - 5, &m49_to_iso)?;
    let mut owner: BTreeMap<String, usize> = BTreeMap::new();
    for (i, code) in codes.iter().enumerate() {
        if by_country[code].donor.is_none() {
            for part in parts(code, &iso) {
                owner.entry(part).or_insert(i);
            }
        }
    }
    let mut country_progression = Vec::with_capacity(codes.len());
    for (i, code) in codes.iter().enumerate() {
        let donor = by_country[code].donor.as_deref();
        let own = parts(code, &iso);
        let rows = |wic| cohorts::structure(&own, wic, donor);
        match rows(&wic_before).and_then(|before| Ok((before, rows(&wic_cohorts)?))) {
            Ok((before, at)) => {
                let of = donor.and_then(|d| owner.get(d)).copied().unwrap_or(i);
                let survival = [0, 1].map(|s| progression::survival(&country_mortality[of], s));
                country_progression.push(progression::country(&before, &at, &survival));
            }
            Err(e) => missing.push(format!("{code}: {e}")),
        }
    }
    if !missing.is_empty() {
        return Err(format!("progression: {}", missing.join("; ")));
    }
    // ADR 0721 on the WPP rows the cohorts use: table 50 over WPP's persons of each census
    // year, a country without a record on its WPP group's rates.
    let headship_names = headship::parse_names(headship::CONFIG)?;
    let wpp_years = read_population_years(&open_people(POPULATION)?, headship::years(year))?;
    let headship_sources = headship::sources(
        &dyb::read_table50(&table50, headship::years(year))?,
        &headship_names,
        &wpp_years,
        year,
    )
    .map_err(|e| format!("headship: {e}"))?;
    let headship_parts: Vec<Vec<String>> = codes
        .iter()
        .map(|code| parts(&rows_of(code), &iso))
        .collect();
    let country_headship = headship::rows(&headship_parts, &headship_sources, &wpp_years, year);
    let pops_edu = population
        .iter()
        .zip(&country)
        .map(|(p, c)| {
            labour
                .get(c)
                .map(|l| l.edu_shares.map(|s| p * s))
                .ok_or_else(|| format!("no labour inputs for {c}"))
        })
        .collect::<Result<Vec<[f64; N_EDU]>, String>>()?;
    let province_cohorts = cohorts::provinces(&country, &pops_edu, &by_country)?;
    let currency_map = currencies::parse(currencies::CONFIG, year)?;
    let (monetary_columns, monetary_report) = cache.only_for(&[monetary_t], || {
        monetary::build(cache, &codes, &currency_map, year)
    })?;
    // the public finances (RFC 0545) where every source is cached
    let iso3 = iso3_by_iso2(&admin0)?;
    let finances = cache
        .only_for(&fiscal::TABLES, || fiscal::load(cache, &iso3, year))?
        .map(|inputs| {
            let gdp = gdp_by_year.iter();
            let places = fiscal::Places {
                countries: &countries,
                iso: &iso,
                obs: &obs,
                gdp: &gdp
                    .filter_map(|(c, g)| Some((c.clone(), *g.get(&year)?)))
                    .collect(),
                mining: &world
                    .iter()
                    .map(|(c, e)| {
                        let va = &e.table.va;
                        let mined = goods.of_section('B').iter().fold(0.0, |s, &g| s + va[g]);
                        (c.clone(), mined / pairwise_sum(va))
                    })
                    .collect(),
            };
            fiscal::rows(&inputs, &places, year)
        })
        .transpose()?;
    let fuel_taxes = cache
        .only_for(&[fuels::TABLE], || {
            fuels::load(cache, &workspace_root(), year)
        })?
        .map(|inputs| {
            let gdp = codes
                .iter()
                .cloned()
                .zip(pack_gdp.iter().copied())
                .collect();
            fuels::rows(&inputs, &countries, &gdp, &iso, &obs)
        })
        .transpose()?;
    let greenhouse = cache
        .only_for(&[emissions::TABLE], || emissions::load(cache, year))?
        .map(|inputs| {
            let gdp = codes
                .iter()
                .cloned()
                .zip(pack_gdp.iter().copied())
                .collect();
            emissions::rows(&inputs, &countries, &gdp, &iso, &obs)
        })
        .transpose()?;
    let behind = catch_up::rows(&countries, &iso, &obs, year)?;
    let moves = cache
        .only_for(&[migrants::TABLE], || {
            migrants::load(cache, &m49_to_iso, year)
        })?
        .map(|inputs| -> Result<_, String> {
            let (mut rows, abroad) = migrants::rows(&inputs, &countries, &iso, &obs, &persons)?;
            let mut provinces: BTreeMap<&str, usize> = BTreeMap::new();
            for c in &country {
                *provinces.entry(c).or_default() += 1;
            }
            let k = internal_moves::parse(internal_moves::CONFIG)?;
            let (within, report) =
                internal_moves::rows(&k, &countries, &provinces, &iso, &obs, &persons)?;
            rows.extend(within);
            Ok((rows, format!("{abroad}\n{report}")))
        })
        .transpose()?;
    let mut tables = vec![
        write(out, goods_t, goods_columns(goods, weight, &classes))?,
        write(out, countries_t, countries_columns)?,
        write(out, io_t, icio::io_columns(goods, &codes, &world)?)?,
        write(out, provinces_t, {
            let mut cols = people::province_columns(&country, &population, &labour)?;
            cols.extend(va_columns(goods, &placed));
            cols
        })?,
        write_batch(out, pops_t, &people::pops(&country, &population, &labour)?)?,
        write(out, tariffs_t, tariffs::columns(&rates)?)?,
        write(out, gateways_t, gateways::columns(&gw))?,
        write(
            out,
            home_shares_t,
            icio::home_share_columns(goods.traded, &codes, &home_use, &iso)?,
        )?,
        write(
            out,
            use_by_origin_t,
            icio::use_by_origin_columns(goods.traded, &codes, &origin_use, &iso)?,
        )?,
        write(out, shocks_t, shocks::columns(&supply_shocks.shocks))?,
        write(
            out,
            currencies_t,
            currencies::columns(&codes, &currency_map)?,
        )?,
        write(out, mortality_t, mortality::columns(&country_mortality))?,
        write(out, cohorts_t, cohorts::columns(&province_cohorts)?)?,
        write(
            out,
            country_mortality_t,
            mortality::country_columns(&country_mortality),
        )?,
        write(out, fertility_t, fertility::columns(&country_fertility)?)?,
        write(
            out,
            progression_t,
            progression::columns(&country_progression)?,
        )?,
        write(out, headship_t, headship::columns(&country_headship)?)?,
        write(out, monetary_t, monetary_columns)?,
    ];
    if let Some((rows, _)) = &finances {
        for (name, columns) in fiscal::TABLES.into_iter().zip(fiscal::columns(rows)) {
            tables.push(write(out, name, columns)?);
        }
    }
    if let Some((rows, _)) = &moves {
        tables.push(write(out, migrants::TABLE, migrants::columns(rows))?);
    }
    if let Some((rows, _)) = &classes_by_province {
        tables.push(write(out, settlement::TABLE, settlement::columns(rows))?);
    }
    if let Some((rows, _)) = &fuel_taxes {
        tables.push(write(out, fuels::TABLE, fuels::columns(rows))?);
    }
    if let Some((rows, _)) = &greenhouse {
        tables.push(write(out, emissions::TABLE, emissions::columns(rows))?);
    }
    if let Some((rows, _)) = &behind {
        tables.push(write(out, catch_up::TABLE, catch_up::columns(rows))?);
    }
    tables.push(write(
        out,
        fertility_trend::TABLE,
        fertility_trend::columns(&trend),
    )?);
    let lineage = tables
        .iter()
        .map(|(t, _)| {
            let t = t.as_str();
            let mut sources = cache.sources_of(t);
            sources.extend(crate::econ::typed_sources(t));
            (t.to_owned(), sources)
        })
        .collect();
    Ok(BuildReport {
        tables,
        lineage,
        stats: BuildStats::new(&gw, &rates, &matched, &placed),
        summary: vec![
            icio::balance_report(&world, &by_good, real.get("ROW")),
            downscale::report(goods, &placed, &matched),
            tariffs::report(&rates, &codes, &trade),
            gateways::report(&gw, &codes),
            price_level::report(&levels, &screen),
            transfers::report(&imbalances, &codes, &pack_gdp, year),
            drift::report(&drifts, &codes),
            shocks::report(&supply_shocks),
            mortality::report(world_table),
            cohorts::report(&by_country, &wpp_totals),
            mortality::country_report(&codes, rows_of, &country_mortality, &checked),
            fertility::report(&codes, &country_fertility, &built),
            progression::report(&country_progression),
            headship::report(&country_headship, &headship_sources, year),
            monetary_report,
        ]
        .into_iter()
        .chain(foreign.map(|f| foreign::report(&f, &codes)))
        .chain(finances.map(|(_, report)| report))
        .chain(moves.map(|(_, report)| report))
        .chain(classes_by_province.map(|(_, report)| report))
        .chain(fuel_taxes.map(|(_, report)| report))
        .chain(greenhouse.map(|(_, report)| report))
        .chain(behind.map(|(_, report)| report))
        .collect(),
    })
}
