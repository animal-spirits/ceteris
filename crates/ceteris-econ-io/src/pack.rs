//! A P2 world from the 2000 pack (pack format 3; `specs/econ/SPEC.md`, Pack additions).
//!
//! The economy's provinces are the pack provinces with value added and a labour force:
//! a province below the working-age floor of the pipeline has no value added, and an
//! uninhabited one has no pops, so neither can carry an enterprise or a wage. They stay in the
//! transport graph, which paths cross, and `ProvinceData::pack` maps each economy province
//! back to its pack province.

use std::path::Path;
use std::sync::Arc;

use ceteris_core::rows::Rows;
use ceteris_geo::graph::{PathChoice, TransportGraph};
use ceteris_geo::pack::{
    Pack, PackError, bools, f64s, read_table, strings, strings_opt, u8s, u32s,
};
use ceteris_geo::paths::{Tree, shortest_by};
use ceteris_trade::PackGoods;
use ceteris_trade::goods::p2;
use ceteris_trade::{
    BulkLegs, GoodLegs, Goods, Leg, LegSet, Network, SeaLegs, SeaPaths, TradeParams, Wedges,
    ZoneKm, kappa,
};
use rayon::prelude::*;

use crate::calibration::CalibrationFiles;
use ceteris_econ::chokepoint::Chokepoints;
use ceteris_econ::inputs::{
    BankStart, Countries, CurrencyMap, EconInputs, EntData, N_EDU, PopData, ProvinceData,
    TRANSFER_FIRST_YEAR, TRANSFER_YEARS,
};
use ceteris_econ::params::EconParams;

/// Each leg's sea zone kilometres as (zone, km), in leg order (ADR 0655).
type Zoned = Vec<Vec<(u32, f64)>>;

/// Million USD per year, the pack's VA unit, to numeraire (USD) per month.
const VA_TO_MONTHLY: f64 = 1e6 / 12.0;

fn err(msg: impl Into<String>) -> PackError {
    PackError(msg.into())
}

/// Every country with enterprises has people to own them: national ownership divides its
/// profit pool by the population of its pops (`EconWorld::new`).
fn check_owners(
    codes: &[String],
    provinces: &ProvinceData,
    pops: &PopData,
    ent: &EntData,
) -> Result<(), PackError> {
    let mut people = vec![0.0; codes.len()];
    for (&i, &n) in pops.province.iter().zip(&pops.population) {
        people[usize::from(provinces.country[i as usize])] += n;
    }
    match ent
        .province
        .iter()
        .map(|&i| usize::from(provinces.country[i as usize]))
        .find(|&c| people[c] <= 0.0)
    {
        Some(c) => Err(err(format!(
            "country {} has enterprises but no population to own them",
            codes[c]
        ))),
        None => Ok(()),
    }
}

/// Gateways of the pack (`gateways.arrow`): graph node and country of each, its kind
/// (0 port, 1 airport, 2 land crossing) and its mass, the share of its country's trade
/// throughput (ADR 0092; the pack builder's source is in the econ SPEC, Gateways).
#[derive(Clone, Debug, PartialEq)]
pub struct Gateways {
    /// Graph node of each gateway.
    pub node: Vec<u32>,
    /// Country of each gateway.
    pub country: Vec<u16>,
    /// 0 port, 1 airport, 2 land crossing.
    pub kind: Vec<u8>,
    /// Share of its country's trade throughput.
    pub mass: Vec<f64>,
}

/// Largest deviation from 1 of a country's summed gateway masses (as `Kernel::build` checks).
const MASS_TOLERANCE: f64 = 1e-12;

/// Each gateway's mass in (0, 1], and each country's masses summing to 1 (ADR 0092).
fn check_masses(country: &[u16], mass: &[f64]) -> Result<(), PackError> {
    let mut total: std::collections::BTreeMap<u16, f64> = std::collections::BTreeMap::new();
    for (a, (&c, &m)) in country.iter().zip(mass).enumerate() {
        // also rejects NaN
        if !(m > 0.0 && m <= 1.0) {
            return Err(err(format!("gateways.arrow: gateway {a} has mass {m}")));
        }
        *total.entry(c).or_insert(0.0) += m;
    }
    match total
        .iter()
        .find(|(_, t)| (*t - 1.0).abs() > MASS_TOLERANCE)
    {
        Some((c, t)) => Err(err(format!(
            "gateways.arrow: the gateway masses of country {c} sum to {t}, not 1 (ADR 0092)"
        ))),
        None => Ok(()),
    }
}

impl Gateways {
    /// Reads `gateways.arrow` from the pack in `dir`, checking the masses (ADR 0092).
    pub fn read(dir: &Path) -> Result<Self, PackError> {
        let t = read_table(&dir.join("gateways.arrow"))?;
        let country: Vec<u16> = u32s(&t, "country")?
            .into_iter()
            .map(|c| u16::try_from(c).map_err(|_| err(format!("gateway country {c}"))))
            .collect::<Result<_, _>>()?;
        if t.column_by_name("mass").is_none() {
            return Err(err(format!(
                "{} has no mass column (gateway masses, ADR 0092): the pack's econ tables \
                 predate it; rebuild them with `ceteris pack build --econ-only`",
                dir.join("gateways.arrow").display()
            )));
        }
        let mass = f64s(&t, "mass")?;
        check_masses(&country, &mass)?;
        Ok(Self {
            node: u32s(&t, "node")?,
            country,
            kind: u8s(&t, "kind")?,
            mass,
        })
    }

    /// The number of gateways.
    pub fn len(&self) -> usize {
        self.node.len()
    }

    /// Whether the pack has no gateways.
    pub fn is_empty(&self) -> bool {
        self.node.is_empty()
    }
}

fn expect_rows(what: &str, got: usize, want: usize) -> Result<(), PackError> {
    if got == want {
        Ok(())
    } else {
        Err(err(format!("{what}: {got} rows, expected {want}")))
    }
}

/// Columns `{prefix}0` to `{prefix}{n - 1}`, as one row of `n` goods per table row.
fn per_good(
    batch: &arrow_array::RecordBatch,
    prefix: &str,
    n: usize,
) -> Result<Rows<f64>, PackError> {
    let cols = (0..n)
        .map(|g| f64s(batch, &format!("{prefix}{g}")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Rows::from_flat(
        (0..batch.num_rows())
            .flat_map(|r| cols.iter().map(move |c| c[r]))
            .collect(),
        n,
    ))
}

/// P189 per good from `econ_supply_shocks` (RFC 0419 D2, #960), NaN for a good with no row;
/// `None` for a pack without the table.
fn read_supply_shocks(dir: &Path, ng: usize) -> Result<Option<Vec<f64>>, PackError> {
    let path = dir.join("econ_supply_shocks.arrow");
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let mut sigma = vec![f64::NAN; ng];
    for (&g, &s) in u8s(&t, "good")?.iter().zip(&f64s(&t, "sigma")?) {
        let slot = sigma
            .get_mut(usize::from(g))
            .ok_or_else(|| err(format!("econ_supply_shocks: good {g} of {ng}")))?;
        if !slot.is_nan() || !(s > 0.0 && s.is_finite()) {
            return Err(err(format!(
                "econ_supply_shocks: good {g} repeated or sigma {s}"
            )));
        }
        *slot = s;
    }
    Ok(Some(sigma))
}

pub use ceteris_econ::currency::CURRENCY_DATE;

/// Each country's currency on [`CURRENCY_DATE`] from `econ_currencies` (ADRs 0525 to 0527), the
/// currencies dense in order of first appearance over `codes`; `None` for a pack without the
/// table. Dates are ISO 8601 calendar dates, `from` inclusive and `to` exclusive, null or empty
/// open; a country with no period, or two, on the date is refused.
fn read_currencies(dir: &Path, codes: &[String]) -> Result<Option<CurrencyMap>, PackError> {
    let path = dir.join("econ_currencies.arrow");
    if !path.exists() {
        return Ok(None);
    }
    let t = read_table(&path)?;
    let (country, currency) = (strings(&t, "country")?, strings(&t, "currency")?);
    // null is an open end, as an empty date is
    let open = |c: &str| -> Result<Vec<String>, PackError> {
        Ok(strings_opt(&t, c)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    };
    let (from, to) = (open("from")?, open("to")?);
    let mut map = CurrencyMap::default();
    for code in codes {
        let mut in_use = (0..country.len()).filter(|&r| {
            &country[r] == code
                && (from[r].is_empty() || from[r].as_str() <= CURRENCY_DATE)
                && (to[r].is_empty() || CURRENCY_DATE < to[r].as_str())
        });
        let (Some(r), None) = (in_use.next(), in_use.next()) else {
            return Err(err(format!(
                "econ_currencies: country {code} needs one currency on {CURRENCY_DATE}"
            )));
        };
        let c = match map.codes.iter().position(|c| *c == currency[r]) {
            Some(c) => c,
            None => {
                map.codes.push(currency[r].clone());
                map.codes.len() - 1
            }
        };
        map.of_country.push(c as u32);
        map.periods.push(
            (0..country.len())
                .filter(|&r| &country[r] == code)
                .map(|r| ceteris_run::CurrencyPeriod {
                    currency: currency[r].clone(),
                    from: from[r].clone(),
                    to: to[r].clone(),
                })
                .collect(),
        );
    }
    Ok(Some(map))
}

/// Each currency's central bank on 2000-01-01 from `econ_monetary` (ADR 0682), in the order of
/// `currencies`' codes; `None` for a pack without the table. The table needs `econ_currencies`,
/// one row for every currency, and an anchor among them.
fn read_monetary(
    dir: &Path,
    currencies: Option<&CurrencyMap>,
) -> Result<Option<Vec<BankStart>>, PackError> {
    let path = dir.join("econ_monetary.arrow");
    if !path.exists() {
        return Ok(None);
    }
    let map = currencies.ok_or_else(|| err("econ_monetary needs econ_currencies"))?;
    let t = read_table(&path)?;
    let (currency, anchor, class) = (
        strings(&t, "currency")?,
        // null for a currency that pegs to none
        strings_opt(&t, "anchor")?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect::<Vec<_>>(),
        u8s(&t, "irr_class")?,
    );
    let [r_star, g, pi_star, a_pi, a_y] =
        ["r_star", "g", "pi_star", "a_pi", "a_y"].map(|c| f64s(&t, c));
    let (r_star, g, pi_star, a_pi, a_y) = (r_star?, g?, pi_star?, a_pi?, a_y?);
    // a pack from before RFC 0622 has none
    let inflation = f64s(&t, "inflation").unwrap_or_else(|_| pi_star.clone());
    // nor one from before RFC 0651 the reserves; a currency without a source has none
    let reserves: Vec<Option<f64>> = match f64s(&t, "reserves") {
        Ok(v) => (v.into_iter().zip(strings_opt(&t, "reserves_source")?))
            .map(|(x, source)| source.map(|_| x))
            .collect(),
        Err(_) => vec![None; currency.len()],
    };
    let index = |code: &str| map.codes.iter().position(|c| c == code);
    map.codes
        .iter()
        .map(|code| {
            let mut rows = (0..currency.len()).filter(|&r| &currency[r] == code);
            let (Some(r), None) = (rows.next(), rows.next()) else {
                return Err(err(format!("econ_monetary: currency {code} needs one row")));
            };
            let anchor = match anchor[r].as_str() {
                "" => None,
                a => Some(index(a).ok_or_else(|| {
                    err(format!(
                        "econ_monetary: {code} pegs to {a}, which no country uses"
                    ))
                })? as u32),
            };
            Ok(BankStart {
                anchor,
                irr_class: class[r],
                r_star: r_star[r],
                g: g[r],
                pi_star: pi_star[r],
                inflation: inflation[r],
                a_pi: a_pi[r],
                a_y: a_y[r],
                reserves: reserves[r],
            })
        })
        .collect::<Result<_, _>>()
        .map(Some)
}

/// The goods table of `econ_goods`: one good per row, traded goods first. A pack without
/// `storable`, `tariff_group` and `category` columns (the 2000 pack, format 3) must hold the P2
/// goods, whose values those are.
fn read_goods(goods: &arrow_array::RecordBatch) -> Result<Goods, PackError> {
    let name = strings(goods, "name")?;
    let traded = bools(goods, "traded")?;
    let n_traded = traded.iter().take_while(|&&t| t).count();
    if traded[n_traded..].contains(&true) {
        return Err(err("econ_goods: traded goods must come first"));
    }
    let has = |c: &str| goods.column_by_name(c).is_some();
    if has("storable") && has("tariff_group") && has("category") {
        let storable = bools(goods, "storable")?;
        let group = u8s(goods, "tariff_group")?;
        let category = u8s(goods, "category")?;
        if storable[n_traded..].contains(&true)
            || group.iter().any(|&g| g > 1)
            || category.iter().any(|&c| c > 2)
        {
            return Err(err(
                "econ_goods: a storable local good, a tariff group above 1 or a category above 2",
            ));
        }
        return Ok(Goods::new(name, n_traded, storable, group, category));
    }
    let p2 = Goods::p2();
    if name != p2.name || n_traded != p2::TRADED {
        return Err(err(
            "econ_goods: goods other than P2's need storable, tariff_group and category columns",
        ));
    }
    Ok(p2)
}

/// Building [`EconInputs`] from a pack and its transport graph (ADR 0866): the methods
/// keep the names they had on `EconInputs`, so a caller adds `use ceteris_econ_io::PackInputs`.
pub trait PackInputs: Sized {
    /// Loads the P2 world from the econ tables of a pack in `dir` and its transport graph,
    /// [`EconInputs::from_pack_data`], calibrated by the tables of ADR 0089 when the pack
    /// holds them ([`EconInputs::calibrate`]): a world from these inputs starts from the
    /// calibrated steady state.
    ///
    /// A calibration solved on the other path choice than the graph's
    /// (`calibrate --iceberg-paths`) is recognised by its static digest, which encodes the
    /// legs: the inputs are then built on that choice's legs, as the calibration was.
    fn from_pack(pack: &Pack, dir: &Path) -> Result<EconInputs, PackError>;

    /// The uncalibrated P2 world of a pack, the data state, which the calibration starts from
    /// and `ceteris export` writes. Leg costs are least-cost paths
    /// ([`EconInputs::network_from_graph`]); A is 1 / p_o, 1 but for the local goods of a
    /// country with a price level (ADR 0098, [`EconInputs::set_price_levels`]). The base point is filled with the default
    /// education efficiencies (`EconParams::default().edu_eff`) at the natural rate u*, base
    /// prices under the default trade parameters, coefficients with one vintage.
    fn from_pack_data(pack: &Pack, dir: &Path) -> Result<EconInputs, PackError>;

    /// [`EconInputs::from_pack_data`] with legs chosen by `paths` whatever the graph's
    /// parameters choose ([`EconInputs::network_on`]).
    fn from_pack_data_on(
        pack: &Pack,
        dir: &Path,
        paths: PathChoice,
    ) -> Result<EconInputs, PackError>;

    /// Least-cost leg costs (S05) on the pack's transport graph as it stands, for this
    /// world's provinces and `gateways`: shortest paths from every province and every
    /// gateway, run in parallel, of which each keeps only the entries it needs (provinces
    /// of its country and its country's gateways from a province, gateways of other
    /// countries from a gateway), so no full tree outlives its source. Unreachable pairs get
    /// no leg. `route_taus` stays `None`: route choice is deferred past P2 (ADR 0017).
    ///
    /// Where `trade` gives theta classes a bulk freight rate (P154, P155, ADR 0247), the same
    /// runs on a copy of the graph repriced at the graph's parameters with that rate
    /// (`TransportParams::bulk`) give `Network::bulk`. The rate changes no edge's reachability,
    /// so the bulk legs have the base legs' endpoints in the same order.
    ///
    /// Where the graph's parameters choose paths by the iceberg cost (`PathChoice::Iceberg`,
    /// ADR 0279), each traded good also gets the same runs by `shortest_by` at its kappa, on the
    /// bulk graph for a bulk class's goods: `Network::good_legs`, one set per distinct (kappa,
    /// bulk rate) in the order of the goods.
    fn network_from_graph(&self, pack: &Pack, gateways: &Gateways, trade: &TradeParams) -> Network;

    /// [`EconInputs::network_from_graph`] with legs chosen by `paths` in place of the graph's
    /// `path_choice`. Edge prices do not depend on the path choice, so the graph needs no
    /// repricing.
    fn network_on(
        &self,
        pack: &Pack,
        gateways: &Gateways,
        trade: &TradeParams,
        paths: PathChoice,
    ) -> Network;

    /// [`country_distw`](ceteris_econ::distance::country_distw) of the world's provinces at the pack's centroids.
    fn country_distw(&self, pack: &Pack) -> Vec<f64>;
}

/// What `econ_goods` says of goods that are not the ten: the good of the ten that each was part of, its class and that class's trade
/// elasticity (RFC 0711); `None` for the ten, whose parameters are the model's own.
fn read_pack_goods(
    table: &arrow_array::RecordBatch,
    goods: &Goods,
) -> Result<Option<PackGoods>, PackError> {
    if table.column_by_name("part_of").is_none() {
        return Ok(None);
    }
    let of = PackGoods {
        part_of: u8s(table, "part_of")?,
        theta_class: u8s(table, "theta_class")?,
        theta: f64s(table, "theta_harmonic")?,
    };
    let ten = Goods::p2();
    for (g, &s) in of.part_of.iter().enumerate() {
        let s = usize::from(s);
        let elastic = of.theta[g].is_finite() && of.theta[g] > 0.0;
        if s >= ten.n() || goods.is_traded(g) && !(elastic && ten.is_traded(s)) {
            return Err(err(format!(
                "econ_goods: good {g} is part of good {s} of the ten at theta {}",
                of.theta[g]
            )));
        }
    }
    Ok(Some(of))
}

impl PackInputs for EconInputs {
    fn country_distw(&self, pack: &Pack) -> Vec<f64> {
        let p = &self.provinces;
        let at = |v: &[f64]| -> Vec<f64> { p.pack.iter().map(|&i| v[i as usize]).collect() };
        ceteris_econ::distance::country_distw(
            &at(&pack.provinces.lon),
            &at(&pack.provinces.lat),
            &p.population,
            &p.country,
            self.n_countries(),
        )
    }

    fn from_pack(pack: &Pack, dir: &Path) -> Result<EconInputs, PackError> {
        let mut inputs = EconInputs::from_pack_data(pack, dir)?;
        if EconInputs::has_calibration(dir) {
            let found = crate::calibration::calibration_digest(dir)?;
            if inputs.calibration_variant(&found).is_none() {
                let other = match pack.graph.params().path_choice {
                    PathChoice::Freight => PathChoice::Iceberg,
                    PathChoice::Iceberg => PathChoice::Freight,
                };
                let on_other = EconInputs::from_pack_data_on(pack, dir, other)?;
                if on_other.calibration_variant(&found).is_some() {
                    inputs = on_other;
                }
            }
            inputs.calibrate(dir)?;
            inputs.network.pair_distance =
                crate::distance::read_pair_distance(dir, inputs.n_countries())?;
        }
        Ok(inputs)
    }

    fn from_pack_data(pack: &Pack, dir: &Path) -> Result<EconInputs, PackError> {
        EconInputs::from_pack_data_on(pack, dir, pack.graph.params().path_choice)
    }

    fn from_pack_data_on(
        pack: &Pack,
        dir: &Path,
        paths: PathChoice,
    ) -> Result<EconInputs, PackError> {
        let table = |name: &str| read_table(&dir.join(name));
        let c = table("econ_countries.arrow")?;
        let codes = strings(&c, "code")?;
        let nc = codes.len();
        let country_of = |code: &str| {
            codes
                .iter()
                .position(|x| x == code)
                .and_then(|i| u16::try_from(i).ok())
                .ok_or_else(|| err(format!("province country {code} not in econ_countries")))
        };
        let goods = table("econ_goods.arrow")?;
        let weight = f64s(&goods, "weight")?;
        // runs read P02 from the trade parameters, so a pack column that disagrees is stale
        let coverage = f64s(&goods, "coverage")?;
        let (table_of_goods, goods) = (goods.clone(), read_goods(&goods)?);
        let pack_goods = read_pack_goods(&table_of_goods, &goods)?;
        let default = TradeParams::default();
        if goods == default.goods && coverage != default.coverage {
            return Err(err(format!(
                "econ_goods: coverage {coverage:?} is not TradeParams::coverage (P02) {:?}",
                default.coverage
            )));
        }
        let ng = goods.n();
        let io_table = table("econ_io.arrow")?;
        let a = f64s(&io_table, "a")?;
        expect_rows("econ_io", a.len(), nc * ng * ng)?;
        let countries = Countries {
            omega: per_good(&c, "fd_", ng)?,
            // packs before ADR 0099 have no split: households buy all final demand
            gov: if c.column_by_name("gov_0").is_some() {
                per_good(&c, "gov_", ng)?
            } else {
                Rows::new(ng)
            },
            inv: if c.column_by_name("inv_0").is_some() {
                per_good(&c, "inv_", ng)?
            } else {
                Rows::new(ng)
            },
            io: Rows::from_flat(a, ng * ng),
            // packs before ADR 0577 have no critical-input weights
            phi: if io_table.column_by_name("phi").is_some() {
                Rows::from_flat(f64s(&io_table, "phi")?, ng * ng)
            } else {
                Rows::new(ng * ng)
            },
            s_l: f64s(&c, "labour_share")?,
            // packs before ADR 0104 have one labour share per country
            s_l_good: if c.column_by_name("labour_share_0").is_some() {
                per_good(&c, "labour_share_", ng)?
            } else {
                Rows::new(ng)
            },
            // packs before ADR 0104 pay dividends per person
            wealth: if c.column_by_name("wealth_0").is_some() {
                per_good(&c, "wealth_", 3)?
            } else {
                Rows::new(3)
            },
            unemployment: f64s(&c, "unemployment")?,
            u_star: f64s(&c, "u_star")?,
            gini: f64s(&c, "gini")?,
            pigl: None,
            // packs before ADR 0098 have no price level: their local goods start at 1
            price_level: if c.column_by_name("price_level").is_some() {
                f64s(&c, "price_level")?
            } else {
                vec![1.0; nc]
            },
            // packs before ADR 0100 have no current accounts: they run without transfers
            transfer: if c.column_by_name("transfer").is_some() {
                f64s(&c, "transfer")?
            } else {
                Vec::new()
            },
            transfer_path: if c.column_by_name("transfer").is_some() {
                let years = (0..TRANSFER_YEARS)
                    .map(|y| f64s(&c, &format!("transfer_{}", TRANSFER_FIRST_YEAR + y)))
                    .collect::<Result<Vec<_>, _>>()?;
                Rows::from_flat(
                    (0..nc)
                        .flat_map(|k| years.iter().map(move |y| y[k]))
                        .collect(),
                    TRANSFER_YEARS,
                )
            } else {
                Rows::new(TRANSFER_YEARS)
            },
            // packs before ADR 0309 have no foreign owners
            foreign: if c.column_by_name("foreign_0").is_some() {
                per_good(&c, "foreign_", ng)?
            } else {
                Rows::new(ng)
            },
            owners: if c.column_by_name("foreign_0").is_some() {
                per_good(&c, "owner_", nc)?
            } else {
                Rows::new(nc)
            },
            // packs before ADR 0103 start without drift
            drift_a: if c.column_by_name("g_a").is_some() {
                f64s(&c, "g_a")?
            } else {
                Vec::new()
            },
            drift_f: if c.column_by_name("g_a").is_some() {
                f64s(&c, "f_gap")?
            } else {
                Vec::new()
            },
            // packs before #1329 have every country at the mean
            investment_elasticity: if c.column_by_name("investment_elasticity").is_some() {
                f64s(&c, "investment_elasticity")?
            } else {
                Vec::new()
            },
        };

        let t = table("econ_tariffs.arrow")?;
        let rate = f64s(&t, "rate")?;
        expect_rows("econ_tariffs", rate.len(), 2 * nc * nc)?;
        let (imp, exp, group) = (
            u32s(&t, "importer")?,
            u32s(&t, "exporter")?,
            u8s(&t, "group")?,
        );
        let in_order = (0..rate.len()).all(|r| {
            imp[r] as usize == r / (2 * nc)
                && exp[r] as usize == (r / 2) % nc
                && usize::from(group[r]) == r % 2
        });
        if !in_order {
            return Err(err(
                "econ_tariffs rows are not importer, exporter, group order",
            ));
        }
        let wedges = Wedges {
            tariff: rate.iter().map(|&r| r as f32).collect(),
            ntb: Vec::new(),
            export_tax: Vec::new(),
        };

        let p = table("econ_provinces.arrow")?;
        let n = pack.provinces.len();
        let va = per_good(&p, "va_", ng)?;
        expect_rows("econ_provinces", va.len(), n)?;
        let population = f64s(&p, "population")?;
        let pops = table("econ_pops.arrow")?;
        let (pop_province, edu) = (u32s(&pops, "province")?, u8s(&pops, "edu")?);
        let (pop_people, labour_force) = (f64s(&pops, "population")?, f64s(&pops, "labour_force")?);
        expect_rows("econ_pops", pop_province.len(), N_EDU * n)?;
        let mut lf = vec![0.0; n];
        for (k, &i) in pop_province.iter().enumerate() {
            lf[i as usize] += labour_force[k];
        }

        // pack province -> economy province
        let mut index = vec![u32::MAX; n];
        let mut provinces = ProvinceData {
            base_price: Rows::new(ng),
            gamma: Rows::new(ng),
            ..ProvinceData::default()
        };
        for i in 0..n {
            let has_va = va[i].iter().sum::<f64>() > 0.0;
            if has_va && lf[i] <= 0.0 {
                // the pipeline gives VA only to provinces with workers; leaving one out loses VA
                return Err(err(format!(
                    "pack province {i} has value added but no labour force"
                )));
            }
            if has_va {
                index[i] = provinces.pack.len() as u32;
                provinces.pack.push(i as u32);
                provinces
                    .country
                    .push(country_of(&pack.provinces.country[i])?);
                provinces.population.push(population[i]);
            }
        }
        let mut pop_data = PopData::default();
        for k in 0..pop_province.len() {
            let i = index[pop_province[k] as usize];
            if i != u32::MAX {
                pop_data.province.push(i);
                pop_data.edu.push(edu[k]);
                pop_data.population.push(pop_people[k]);
                pop_data.labour_force.push(labour_force[k]);
            }
        }
        let mut ent = EntData::default();
        for (i, &node) in provinces.pack.iter().enumerate() {
            for (g, &v) in va[node as usize].iter().enumerate() {
                if v > 0.0 {
                    let va0 = v * VA_TO_MONTHLY;
                    ent.province.push(i as u32);
                    ent.good.push(g as u8);
                    ent.a.push(1.0);
                    ent.va0.push(va0);
                    ent.va_target.push(va0);
                }
            }
        }

        check_owners(&codes, &provinces, &pop_data, &ent)?;
        let currencies = read_currencies(dir, &codes)?;
        let monetary = read_monetary(dir, currencies.as_ref())?;
        let population = crate::population::read(dir, n, &provinces.pack, nc)?.map(Arc::new);
        let migrants =
            crate::migrants::read(dir, &pack.provinces, &provinces.pack, nc)?.map(Arc::new);
        let settlement =
            crate::settlement::read(dir, n, &provinces.pack, &provinces.country, &c)?.map(Arc::new);
        let mut inputs = EconInputs {
            pack_goods,
            goods,
            network: Network {
                province_country: provinces.country.clone(),
                ..Network::default()
            },
            weight,
            wedges,
            countries,
            provinces,
            pops: pop_data,
            enterprises: ent,
            steady: None,
            border_nu: None,
            storage: false,
            re_storage: false,
            supply_shock_sigma: read_supply_shocks(dir, ng)?,
            currencies,
            monetary,
            fiscal: crate::fiscal::read(dir, &c)?.map(Arc::new),
            banks: crate::banks::read(dir, nc)?.map(Arc::new),
            energy: crate::fiscal::read_energy(dir, nc)?.map(Arc::new),
            state_share: crate::fiscal::read_state_share(dir, nc)?.map(Arc::new),
            emissions: crate::emissions::read(dir, nc)?.map(Arc::new),
            catch_up: crate::catch_up::read(dir, nc)?.map(Arc::new),
            skills: crate::skills::read(dir, nc, ng)?.map(Arc::new),
            migrants,
            settlement,
            population,
            fitted: false,
            market_elasticity: None,
            chokepoints: None,
        };
        let gateways = Gateways::read(dir)?;
        inputs.network = inputs.network_on(pack, &gateways, &TradeParams::default(), paths);
        let open = pack.clone();
        inputs.chokepoints = Some(Chokepoints::new(
            pack.chokepoints.clone(),
            move |inputs, closed| {
                let mut pack = open.clone();
                pack.graph.set_blocked(closed);
                inputs.network_on(&pack, &gateways, &TradeParams::default(), paths)
            },
        ));
        let levels = inputs.countries.price_level.clone();
        inputs.set_price_levels(levels, &TradeParams::default());
        inputs.set_base_point(&EconParams::default().edu_eff);
        inputs.set_dividend_shares(&EconParams::default());
        Ok(inputs)
    }

    fn network_from_graph(&self, pack: &Pack, gateways: &Gateways, trade: &TradeParams) -> Network {
        self.network_on(pack, gateways, trade, pack.graph.params().path_choice)
    }

    fn network_on(
        &self,
        pack: &Pack,
        gateways: &Gateways,
        trade: &TradeParams,
        paths: PathChoice,
    ) -> Network {
        let transport = pack.graph.params();
        let ([domestic, access, crossings], base_zones) =
            legs_and_zones(self, &pack.graph, gateways, 0.0, true);
        let bulk_graph = trade.bulk_rate().map(|(classes, sea, port)| {
            let mut graph = pack.graph.clone();
            graph.reprice(&transport.bulk(sea, port));
            (classes, sea, port, graph)
        });
        let good_legs = (paths == PathChoice::Iceberg).then(|| {
            let on_bulk = |g: usize| {
                bulk_graph
                    .as_ref()
                    .is_some_and(|b| b.0[usize::from(trade.freight_class[g])])
            };
            let traded = trade.goods.traded_goods();
            let kappa: Vec<f64> = traded
                .clone()
                .map(|g| kappa(self.weight[g], trade.time_cost[g]))
                .collect();
            let mut keys: Vec<(bool, u64)> = Vec::new();
            let set: Vec<u8> = traded
                .map(|g| {
                    assert!(
                        self.weight[g] > 0.0 && trade.time_cost[g] >= 0.0,
                        "good {g}: weight {} and time cost {} give no iceberg paths",
                        self.weight[g],
                        trade.time_cost[g]
                    );
                    let key = (on_bulk(g), kappa[g].to_bits());
                    let s = keys.iter().position(|&k| k == key).unwrap_or_else(|| {
                        keys.push(key);
                        keys.len() - 1
                    });
                    u8::try_from(s).expect("fewer than 255 leg sets")
                })
                .collect();
            let sets = keys
                .iter()
                .map(|&(bulk, k)| {
                    let graph = match &bulk_graph {
                        Some((.., g)) if bulk => g,
                        _ => &pack.graph,
                    };
                    let [domestic, access, crossings] =
                        legs_on(self, graph, gateways, f64::from_bits(k));
                    LegSet {
                        domestic,
                        access,
                        crossings,
                    }
                })
                .collect();
            GoodLegs { set, kappa, sets }
        });
        let mut bulk_zones = None;
        let bulk = bulk_graph.map(|(classes, sea, port, graph)| {
            let ([domestic, access, crossings], zones) =
                legs_and_zones(self, &graph, gateways, 0.0, true);
            bulk_zones = zones;
            BulkLegs {
                classes,
                sea,
                port,
                domestic,
                access,
                crossings,
            }
        });
        let zones = u32::try_from(pack.sea_zones.len()).expect("fewer than 2^32 sea zones");
        let by_zone = |[crossings, domestic]: [Zoned; 2]| SeaLegs {
            crossings: Arc::new(ZoneKm::from_legs(&crossings, zones)),
            domestic: Arc::new(ZoneKm::from_legs(&domestic, zones)),
        };
        let sea_paths = base_zones.map(|base| SeaPaths {
            base: by_zone(base),
            bulk: bulk_zones.map(by_zone),
        });
        Network {
            province_country: self.provinces.country.clone(),
            gateway_country: gateways.country.clone(),
            gateway_mass: gateways.mass.clone(),
            domestic,
            access,
            crossings,
            route_taus: None,
            bulk,
            good_legs,
            pair_distance: None,
            sea_paths,
        }
    }
}

/// Domestic, access and crossing legs on `graph` ([`PackInputs::network_from_graph`]), on the
/// least `c + kappa h` paths (`shortest_by`; kappa 0 is the least-cost path).
fn legs_on(
    inp: &EconInputs,
    graph: &TransportGraph,
    gateways: &Gateways,
    kappa: f64,
) -> [Vec<Leg>; 3] {
    legs_and_zones(inp, graph, gateways, kappa, false).0
}

/// [`legs_on`] and, with `zones` on a graph that has sea zones, the sea zone
/// kilometres (ADR 0655) of each crossing and of each domestic leg (RFC 0524), each in leg
/// order.
fn legs_and_zones(
    inp: &EconInputs,
    graph: &TransportGraph,
    gateways: &Gateways,
    kappa: f64,
    zones: bool,
) -> ([Vec<Leg>; 3], Option<[Zoned; 2]>) {
    let zones = zones && !graph.sea_zone.is_empty();
    let nodes = &inp.provinces.pack;
    assert!(
        !nodes.is_empty(),
        "a network from the graph needs a world loaded from the pack"
    );
    let country = &inp.provinces.country;
    let nc = inp.n_countries();
    let (np, ng) = (nodes.len(), gateways.len());
    let mut provinces_of = vec![Vec::new(); nc];
    for (i, &c) in country.iter().enumerate() {
        provinces_of[usize::from(c)].push(i);
    }
    let mut gateways_of = vec![Vec::new(); nc];
    for (a, &c) in gateways.country.iter().enumerate() {
        assert!(usize::from(c) < nc, "gateway {a}: country {c} of {nc}");
        gateways_of[usize::from(c)].push(a);
    }
    let leg = |t: &Tree, from: usize, to: usize, node: u32| {
        let cost = t.cost[node as usize];
        cost.is_finite().then(|| Leg {
            from: from as u32,
            to: to as u32,
            cost_per_t: cost,
            hours: t.hours[node as usize],
        })
    };
    let zoned = |t: &Tree, legs: &[Leg], node: &dyn Fn(u32) -> u32| -> Zoned {
        if !zones {
            return Vec::new();
        }
        legs.iter()
            .map(|l| {
                let mut out = Vec::new();
                t.sea_zone_km(graph, node(l.to), &mut out);
                out
            })
            .collect()
    };
    let legs: Vec<(Vec<Leg>, Vec<Leg>, Zoned)> = (0..np + ng)
        .into_par_iter()
        .map(|s| {
            if s < np {
                let t = shortest_by(graph, nodes[s], kappa);
                let c = usize::from(country[s]);
                let domestic: Vec<Leg> = provinces_of[c]
                    .iter()
                    .filter(|&&d| d != s)
                    .filter_map(|&d| leg(&t, s, d, nodes[d]))
                    .collect();
                let access = gateways_of[c]
                    .iter()
                    .filter_map(|&a| leg(&t, s, a, gateways.node[a]))
                    .collect();
                let z = zoned(&t, &domestic, &|d| nodes[d as usize]);
                (domestic, access, z)
            } else {
                let a = s - np;
                let t = shortest_by(graph, gateways.node[a], kappa);
                let crossings: Vec<Leg> = (0..ng)
                    .filter(|&b| gateways.country[b] != gateways.country[a])
                    .filter_map(|b| leg(&t, a, b, gateways.node[b]))
                    .collect();
                let z = zoned(&t, &crossings, &|b| gateways.node[b as usize]);
                (crossings, Vec::new(), z)
            }
        })
        .collect();
    let [mut domestic, mut access, mut crossings] = [Vec::new(), Vec::new(), Vec::new()];
    let mut zone_km = zones.then(|| [Vec::new(), Vec::new()]);
    for (s, (first, second, zoned)) in legs.into_iter().enumerate() {
        if s < np {
            domestic.extend(first);
            access.extend(second);
            if let Some([_, z]) = &mut zone_km {
                z.extend(zoned);
            }
        } else {
            crossings.extend(first);
            if let Some([z, _]) = &mut zone_km {
                z.extend(zoned);
            }
        }
    }
    ([domestic, access, crossings], zone_km)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_geo::graph::{
        EdgeList, Mode, NO_ZONE, NodeKind, NodeList, PathChoice, TransportGraph, TransportParams,
    };
    use ceteris_geo::pack::Provinces;
    use ceteris_trade::Kernel;
    #[allow(unused_imports)]
    use ceteris_trade::goods::p2::{N as N_GOODS, TRADED as N_TRADED};

    /// Pack provinces 0, 1 and 3 in country 0, 2 in country 1; ports 4 (country 0) and 5
    /// (country 1) joined through sea node 6, the sea edge in chokepoint 1. The economy holds
    /// provinces 0, 1 and 2; province 3 lies on the road from 0 to 1.
    fn pack() -> Pack {
        pack_with_coastal_route(false)
    }

    /// [`pack`], and with `coastal` a port 7 in province 1, 1000 km by sea from port 4: a
    /// second path from province 0 to province 1, dearer than the road at P04's defaults.
    fn pack_with_coastal_route(coastal: bool) -> Pack {
        let mut kind = vec![
            NodeKind::Province,
            NodeKind::Province,
            NodeKind::Province,
            NodeKind::Province,
            NodeKind::Port,
            NodeKind::Port,
            NodeKind::Sea,
        ];
        let mut province = vec![0, 1, 2, 3, 0, 2, u32::MAX];
        let mut e = vec![
            (0, 3, Mode::Road, 50.0, 0),
            (3, 1, Mode::Road, 50.0, 0),
            (0, 4, Mode::PortAccess, 10.0, 0),
            (4, 6, Mode::Sea, 1000.0, 1),
            (6, 5, Mode::Sea, 1000.0, 0),
            (5, 2, Mode::PortAccess, 10.0, 0),
        ];
        if coastal {
            kind.push(NodeKind::Port);
            province.push(1);
            e.push((4, 7, Mode::Sea, 1000.0, 0));
            e.push((7, 1, Mode::PortAccess, 10.0, 0));
        }
        let nodes = NodeList {
            lon: vec![0.0; kind.len()],
            lat: vec![0.0; kind.len()],
            kind,
            province,
        };
        let edges = EdgeList {
            a: e.iter().map(|x| x.0).collect(),
            b: e.iter().map(|x| x.1).collect(),
            mode: e.iter().map(|x| x.2).collect(),
            length_km: e.iter().map(|x| x.3).collect(),
            tri_m: vec![0.0; e.len()],
            chokepoint: e.iter().map(|x| x.4).collect(),
        };
        let p = TransportParams::default();
        Pack {
            dir: std::path::PathBuf::new(),
            provinces: Provinces {
                id: (0..4).map(|i| i.to_string()).collect(),
                name: vec![String::new(); 4],
                country: ["A", "A", "B", "A"].map(String::from).to_vec(),
                lon: vec![0.0; 4],
                lat: vec![0.0; 4],
            },
            chokepoints: vec!["Strait".into()],
            sea_zones: Vec::new(),
            graph: TransportGraph::new(4, nodes, edges, &p),
        }
    }

    fn inputs() -> EconInputs {
        EconInputs {
            countries: Countries {
                s_l: vec![0.5; 2],
                ..Countries::default()
            },
            provinces: ProvinceData {
                country: vec![0, 0, 1],
                pack: vec![0, 1, 2],
                ..ProvinceData::default()
            },
            ..EconInputs::default()
        }
    }

    fn gateways() -> Gateways {
        Gateways {
            node: vec![4, 5],
            country: vec![0, 1],
            kind: vec![0, 0],
            mass: vec![1.0, 1.0],
        }
    }

    #[test]
    fn country_with_enterprises_needs_population() {
        let codes = ["A".to_owned(), "B".to_owned()];
        let provinces = ProvinceData {
            country: vec![0, 1],
            ..ProvinceData::default()
        };
        let ent = EntData {
            province: vec![0, 1],
            ..EntData::default()
        };
        let pops = |population: [f64; 2]| PopData {
            province: vec![0, 1],
            population: population.to_vec(),
            ..PopData::default()
        };
        assert!(check_owners(&codes, &provinces, &pops([1.0, 2.0]), &ent).is_ok());
        for none in [[1.0, 0.0], [0.0, 2.0]] {
            let e = check_owners(&codes, &provinces, &pops(none), &ent).unwrap_err();
            let owner = if none[0] == 0.0 { "A" } else { "B" };
            assert!(e.to_string().contains(&format!("country {owner} ")), "{e}");
        }
    }

    #[test]
    fn legs_keep_own_country_provinces_and_gateways_and_foreign_gateways() {
        let (mut pack, inputs) = (pack(), inputs());
        let net = inputs.network_from_graph(&pack, &gateways(), &TradeParams::default());
        let ends = |legs: &[Leg]| legs.iter().map(|l| (l.from, l.to)).collect::<Vec<_>>();
        assert_eq!(ends(&net.domestic), [(0, 1), (1, 0)]);
        assert_eq!(ends(&net.access), [(0, 0), (1, 0), (2, 1)]);
        assert_eq!(ends(&net.crossings), [(0, 1), (1, 0)]);
        assert!(net.route_taus.is_none());
        assert_eq!(
            (net.province_country, net.gateway_country),
            (vec![0, 0, 1], vec![0, 1])
        );
        assert_eq!(net.gateway_mass, gateways().mass);
        let g = &pack.graph;
        let road = g.cost[0] + g.cost[1];
        assert_eq!(net.domestic[0].cost_per_t, road);
        assert_eq!(net.access[1].cost_per_t, road + g.cost[2]);
        assert_eq!(net.crossings[0].cost_per_t, g.cost[3] + g.cost[4]);
        assert_eq!(net.crossings[0].hours, g.hours[3] + g.hours[4]);

        // with the strait closed the ports cannot reach each other: no crossing legs
        pack.graph
            .set_chokepoint_closed(1, true, &TransportParams::default());
        let closed = inputs.network_from_graph(&pack, &gateways(), &TradeParams::default());
        assert!(closed.crossings.is_empty());
        assert_eq!(closed.domestic, net.domestic);
    }

    /// ADR 0655: each crossing keeps its path's sea kilometres by zone, for the base and the bulk
    /// legs, and a graph without zones gives none.
    #[test]
    fn crossings_keep_their_sea_kilometres_by_zone() {
        let (mut pack, inputs) = (pack(), inputs());
        let trade = TradeParams::default();
        assert!(
            inputs
                .network_from_graph(&pack, &gateways(), &trade)
                .sea_paths
                .is_none()
        );
        // sea node 6 in zone 1 of 2; the ports and provinces are in none
        pack.graph.sea_zone = vec![NO_ZONE, NO_ZONE, NO_ZONE, NO_ZONE, NO_ZONE, NO_ZONE, 1];
        pack.sea_zones = vec!["a".into(), "b".into()];
        let bulk = TradeParams {
            bulk_sea: vec![1.0, 1.0, 1.0, 0.5, 0.5],
            bulk_port: vec![1.0, 1.0, 1.0, 0.25, 0.25],
            ..trade
        };
        let net = inputs.network_from_graph(&pack, &gateways(), &bulk);
        let sp = net.sea_paths.as_ref().unwrap();
        for z in [&sp.base, sp.bulk.as_ref().unwrap()] {
            let c = &z.crossings;
            assert_eq!((c.legs as usize, c.zones()), (net.crossings.len(), 2));
            assert_eq!(c.of(0).count(), 0);
            assert_eq!(c.of(1).collect::<Vec<_>>(), [(0, 2000.0), (1, 2000.0)]);
            // the domestic legs, by road, cross no sea
            assert_eq!(z.domestic.legs as usize, net.domestic.len());
            assert!(z.domestic.km.is_empty());
        }
        Kernel::build(&net, &vec![1.0; bulk.goods.n()], &Wedges::none(2), &bulk);
    }

    /// RFC 0524: a domestic leg whose least-cost path runs by sea keeps its sea kilometres by
    /// zone, as a crossing does. Provinces 0, 1 and 2 in one country: legs to and from province
    /// 2 sail from port 4 by sea node 6 (zone 1) to port 5, 2000 km.
    #[test]
    fn domestic_legs_by_sea_keep_their_sea_kilometres_by_zone() {
        let mut pack = pack();
        pack.graph.sea_zone = vec![NO_ZONE, NO_ZONE, NO_ZONE, NO_ZONE, NO_ZONE, NO_ZONE, 1];
        pack.sea_zones = vec!["a".into(), "b".into()];
        let one = EconInputs {
            countries: Countries {
                s_l: vec![0.5],
                ..Countries::default()
            },
            provinces: ProvinceData {
                country: vec![0, 0, 0],
                pack: vec![0, 1, 2],
                ..ProvinceData::default()
            },
            ..EconInputs::default()
        };
        let gateways = Gateways {
            country: vec![0, 0],
            mass: vec![0.5, 0.5],
            ..gateways()
        };
        let net = one.network_from_graph(&pack, &gateways, &TradeParams::default());
        let ends = |legs: &[Leg]| legs.iter().map(|l| (l.from, l.to)).collect::<Vec<_>>();
        assert_eq!(
            ends(&net.domestic),
            [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)]
        );
        assert!(net.crossings.is_empty());
        let d = &net.sea_paths.as_ref().unwrap().base.domestic;
        assert_eq!((d.legs, d.zones()), (6, 2));
        assert_eq!(d.of(0).count(), 0);
        let by_sea: Vec<(u32, f64)> = [1, 3, 4, 5].map(|j| (j, 2000.0)).to_vec();
        assert_eq!(d.of(1).collect::<Vec<_>>(), by_sea);
        Kernel::build(
            &net,
            &vec![1.0; TradeParams::default().goods.n()],
            &Wedges::none(1),
            &TradeParams::default(),
        );
    }

    /// ADR 0247: a class with a bulk freight rate gets legs with the same endpoints, priced on
    /// the graph repriced at that rate; at multipliers 1 there are no bulk legs.
    #[test]
    fn bulk_legs_follow_the_bulk_paths() {
        let (pack, inputs) = (pack(), inputs());
        let off = TradeParams {
            bulk_sea: vec![1.0; ceteris_trade::N_CLASSES],
            bulk_port: vec![1.0; ceteris_trade::N_CLASSES],
            ..TradeParams::default()
        };
        assert!(
            inputs
                .network_from_graph(&pack, &gateways(), &off)
                .bulk
                .is_none()
        );
        let on = TradeParams {
            bulk_sea: vec![1.0, 1.0, 1.0, 0.5, 0.5],
            bulk_port: vec![1.0, 1.0, 1.0, 0.25, 0.25],
            ..TradeParams::default()
        };
        let base = inputs.network_from_graph(&pack, &gateways(), &off);
        let net = inputs.network_from_graph(&pack, &gateways(), &on);
        let b = net.bulk.as_ref().unwrap();
        assert_eq!(b.classes, [false, false, false, true, true]);
        let ends = |legs: &[Leg]| legs.iter().map(|l| (l.from, l.to)).collect::<Vec<_>>();
        assert_eq!(ends(&b.domestic), ends(&net.domestic));
        assert_eq!(ends(&b.access), ends(&net.access));
        assert_eq!(ends(&b.crossings), ends(&net.crossings));
        let (bp, g) = (TransportParams::default().bulk(0.5, 0.25), &pack.graph);
        let price =
            |e: usize| ceteris_geo::graph::price(g.mode[e], g.length_km[e], g.tri_m[e], &bp);
        // roads only: unchanged
        assert_eq!(b.domestic, net.domestic);
        // province 0 to its port: the road line plus a quarter of the listed-port fee
        assert_eq!(b.access[0].cost_per_t, price(2).0);
        assert_eq!(b.access[0].hours, net.access[0].hours);
        // port to port: half the sea cost
        assert_eq!(b.crossings[0].cost_per_t, price(3).0 + price(4).0);
        assert!((b.crossings[0].cost_per_t - 0.5 * net.crossings[0].cost_per_t).abs() < 1e-12);
        // the base legs do not move
        assert_eq!(
            (&net.domestic, &net.access, &net.crossings),
            (&base.domestic, &base.access, &base.crossings)
        );
    }

    /// ADR 0247: the bulk legs are least-cost paths on the repriced graph, so the rate can
    /// change the path. From province 0 to province 1 the road wins at P04's defaults and the
    /// coastal sea route wins at a tenth of the sea cost and port fees.
    #[test]
    fn bulk_rate_can_switch_the_path() {
        let (pack, inputs) = (pack_with_coastal_route(true), inputs());
        let on = TradeParams {
            bulk_sea: vec![1.0, 1.0, 1.0, 0.1, 0.1],
            bulk_port: vec![1.0, 1.0, 1.0, 0.1, 0.1],
            ..TradeParams::default()
        };
        let net = inputs.network_from_graph(&pack, &gateways(), &on);
        let b = net.bulk.as_ref().unwrap();
        let g = &pack.graph;
        let at = |p: &TransportParams, edges: &[usize]| {
            edges
                .iter()
                .map(|&e| ceteris_geo::graph::price(g.mode[e], g.length_km[e], g.tri_m[e], p))
                .fold((0.0, 0.0), |(c, h), (ec, eh)| (c + ec, h + eh))
        };
        let (road, coastal) = ([0, 1], [2, 6, 7]);
        let (base, bulk) = (
            TransportParams::default(),
            TransportParams::default().bulk(0.1, 0.1),
        );
        assert!(at(&base, &road).0 < at(&base, &coastal).0);
        assert!(at(&bulk, &coastal).0 < at(&bulk, &road).0);
        let leg = |l: &Leg| (l.from, l.to, l.cost_per_t, l.hours);
        assert_eq!(
            leg(&net.domestic[0]),
            (0, 1, at(&base, &road).0, at(&base, &road).1)
        );
        assert_eq!(
            leg(&b.domestic[0]),
            (0, 1, at(&bulk, &coastal).0, at(&bulk, &coastal).1)
        );
    }

    /// [`pack`] with airports 7 (province 0) and 8 (province 2), 2,000 km apart by air, as
    /// gateways beside the ports, the graph priced for iceberg paths (ADR 0279), and inputs whose
    /// good 6 weighs 2e-5 t per USD and goods 4 and 5 share a weight.
    fn air_world() -> (Pack, EconInputs, Gateways) {
        let mut pack = pack();
        let g = &pack.graph;
        let mut kind = g.kind.clone();
        kind.extend([NodeKind::Airport, NodeKind::Airport]);
        let mut province = g.node_province.clone();
        province.extend([0, 2]);
        let mut e: Vec<(u32, u32, Mode, f64, u8)> = (0..g.edges())
            .map(|i| {
                (
                    g.edge_a[i],
                    g.edge_b[i],
                    g.mode[i],
                    g.length_km[i],
                    g.chokepoint[i],
                )
            })
            .collect();
        e.extend([
            (0, 7, Mode::AirAccess, 10.0, 0),
            (7, 8, Mode::Air, 2000.0, 0),
            (8, 2, Mode::AirAccess, 10.0, 0),
        ]);
        let nodes = NodeList {
            lon: vec![0.0; kind.len()],
            lat: vec![0.0; kind.len()],
            kind,
            province,
        };
        let edges = EdgeList {
            a: e.iter().map(|x| x.0).collect(),
            b: e.iter().map(|x| x.1).collect(),
            mode: e.iter().map(|x| x.2).collect(),
            length_km: e.iter().map(|x| x.3).collect(),
            tri_m: vec![0.0; e.len()],
            chokepoint: e.iter().map(|x| x.4).collect(),
        };
        let iceberg = TransportParams {
            path_choice: PathChoice::Iceberg,
            ..TransportParams::default()
        };
        pack.graph = TransportGraph::new(4, nodes, edges, &iceberg);
        let mut inputs = inputs();
        inputs.weight = vec![0.5, 0.8, 0.9, 0.3, 0.002, 0.002, 2e-5, 0.0, 0.0, 0.0];
        let gateways = Gateways {
            node: vec![4, 5, 7, 8],
            country: vec![0, 1, 0, 1],
            kind: vec![0, 0, 1, 1],
            mass: vec![0.5; 4],
        };
        (pack, inputs, gateways)
    }

    /// The (cost, hours) of the path over `edges` of `graph`.
    fn path(graph: &TransportGraph, edges: &[usize]) -> (f64, f64) {
        edges.iter().fold((0.0, 0.0), |(c, h), &e| {
            (c + graph.cost[e], h + graph.hours[e])
        })
    }

    /// ADR 0279: under `PathChoice::Iceberg` each traded good's legs are its least-iceberg paths:
    /// the light good flies from airport to airport, the heavy goods sail,
    /// goods of equal kappa share a set, the bulk class takes its paths at the bulk rate, and the
    /// base and bulk lists are the freight ones.
    #[test]
    fn iceberg_legs_price_each_good_on_its_paths() {
        let (pack, inputs, gateways) = air_world();
        let trade = TradeParams::default();
        let net = inputs.network_from_graph(&pack, &gateways, &trade);
        let gl = net
            .good_legs
            .as_ref()
            .expect("iceberg paths give good legs");
        let mut freight_pack = air_world().0;
        freight_pack.graph.reprice(&TransportParams::default());
        let freight = inputs.network_from_graph(&freight_pack, &gateways, &trade);
        assert!(freight.good_legs.is_none());
        assert_eq!(
            (&net.domestic, &net.access, &net.crossings, &net.bulk),
            (
                &freight.domestic,
                &freight.access,
                &freight.crossings,
                &freight.bulk
            )
        );
        assert_eq!(gl.set[4], gl.set[5]);
        assert_eq!((gl.set.len(), gl.kappa.len()), (N_TRADED, N_TRADED));
        let distinct: std::collections::BTreeSet<u8> = gl.set.iter().copied().collect();
        assert_eq!(distinct.len(), gl.sets.len());
        assert_eq!(gl.sets.len(), 6);
        let g = &pack.graph;
        let (sea, air) = (path(g, &[3, 4]), path(g, &[7]));
        // airport 7 to airport 8, and port 4 to port 5
        let crossing = |s: &LegSet, a: u32, b: u32| {
            let l = s
                .crossings
                .iter()
                .find(|l| (l.from, l.to) == (a, b))
                .unwrap();
            (l.cost_per_t, l.hours)
        };
        let (light, heavy) = (
            &gl.sets[usize::from(gl.set[6])],
            &gl.sets[usize::from(gl.set[0])],
        );
        assert_eq!(crossing(light, 2, 3), air);
        // the heavy good leaves the airport by road for the port and sails
        let (c, h) = crossing(heavy, 2, 3);
        assert_eq!((c, h), path(g, &[6, 2, 3, 4, 5, 8]));
        assert!(c < air.0 && h > air.1);
        // port to port both sail: the sea leg is cheaper and quicker than the airport detour
        assert_eq!((crossing(light, 0, 1), crossing(heavy, 0, 1)), (sea, sea));
        assert_eq!(heavy.crossings, freight.crossings);
        let bulk = &gl.sets[usize::from(gl.set[1])];
        let bl = freight.bulk.as_ref().unwrap();
        assert!(bl.classes[usize::from(trade.theta_class[1])]);
        assert_eq!(bulk.crossings, bl.crossings);
        for x in [&net, &freight] {
            Kernel::build(x, &inputs.weight, &Wedges::none(2), &trade);
        }
    }

    /// `network_on` chooses the legs whatever the graph's parameters say: freight legs on an
    /// iceberg graph are the freight graph's, and iceberg legs on a freight graph its own.
    #[test]
    fn network_on_overrides_the_graphs_path_choice() {
        let (pack, inputs, gateways) = air_world();
        let trade = TradeParams::default();
        let mut freight_pack = air_world().0;
        freight_pack.graph.reprice(&TransportParams::default());
        let on = |p: &Pack, c| inputs.network_on(p, &gateways, &trade, c);
        let freight = inputs.network_from_graph(&freight_pack, &gateways, &trade);
        let iceberg = inputs.network_from_graph(&pack, &gateways, &trade);
        assert_eq!(
            format!("{:?}", on(&pack, PathChoice::Freight)),
            format!("{freight:?}")
        );
        assert_eq!(
            format!("{:?}", on(&freight_pack, PathChoice::Iceberg)),
            format!("{iceberg:?}")
        );
        assert!(iceberg.good_legs.is_some());
    }

    /// ADR 0279: at zero time costs the iceberg legs are the freight legs bit for bit, the bulk
    /// class's on the bulk ones.
    #[test]
    fn iceberg_at_zero_time_cost_is_freight() {
        let (pack, inputs, gateways) = air_world();
        let trade = TradeParams {
            time_cost: vec![0.0; N_GOODS],
            ..TradeParams::default()
        };
        let net = inputs.network_from_graph(&pack, &gateways, &trade);
        let gl = net.good_legs.as_ref().unwrap();
        let bulk = net.bulk.as_ref().unwrap();
        for g in 0..gl.set.len() {
            let s = &gl.sets[usize::from(gl.set[g])];
            let (d, a, c) = if bulk.classes[usize::from(trade.theta_class[g])] {
                (&bulk.domestic, &bulk.access, &bulk.crossings)
            } else {
                (&net.domestic, &net.access, &net.crossings)
            };
            let bits = |l: &[Leg]| -> Vec<(u32, u32, u64, u64)> {
                l.iter()
                    .map(|l| (l.from, l.to, l.cost_per_t.to_bits(), l.hours.to_bits()))
                    .collect()
            };
            assert_eq!(bits(&s.domestic), bits(d), "good {g}");
            assert_eq!(bits(&s.access), bits(a), "good {g}");
            assert_eq!(bits(&s.crossings), bits(c), "good {g}");
        }
        assert_eq!(gl.sets.len(), 2);
    }

    #[test]
    fn iceberg_legs_are_thread_count_independent() {
        let (pack, inputs, gateways) = air_world();
        let trade = TradeParams::default();
        let build = |threads: usize| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(|| inputs.network_from_graph(&pack, &gateways, &trade))
        };
        let (one, many) = (build(1), build(8));
        assert!(one.good_legs.is_some());
        assert_eq!(one.good_legs, many.good_legs);
        assert_eq!(one.crossings, many.crossings);
    }

    /// Masses that do not sum to 1 per country, or are not in (0, 1], are a load error.
    #[test]
    fn gateway_masses_are_checked_at_load() {
        assert!(check_masses(&[0, 0, 1], &[0.5, 0.5, 1.0]).is_ok());
        let e = check_masses(&[0, 0, 1], &[0.5, 0.6, 1.0]).unwrap_err();
        assert!(e.0.contains("country 0 sum to"), "{e}");
        for bad in [0.0, f64::NAN, 1.5] {
            let e = check_masses(&[0, 1], &[bad, 1.0]).unwrap_err();
            assert!(e.0.contains("gateway 0 has mass"), "{e}");
        }
    }

    /// A pack built before the gateway masses is refused with an error naming the column.
    #[test]
    fn gateways_without_mass_name_the_column() {
        use arrow_array::{RecordBatch, UInt8Array, UInt32Array};
        use arrow_ipc::writer::FileWriter;
        use std::sync::Arc;

        let dir = std::env::temp_dir().join(format!("ceteris-gateways-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let t = RecordBatch::try_from_iter([
            ("node", Arc::new(UInt32Array::from(vec![4, 5])) as _),
            ("country", Arc::new(UInt32Array::from(vec![0, 1])) as _),
            ("kind", Arc::new(UInt8Array::from(vec![0, 0])) as _),
        ])
        .unwrap();
        let file = std::fs::File::create(dir.join("gateways.arrow")).unwrap();
        let mut w = FileWriter::try_new(file, &t.schema()).unwrap();
        w.write(&t).unwrap();
        w.finish().unwrap();
        let e = Gateways::read(&dir).unwrap_err();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(e.0.contains("has no mass column"), "{e}");
    }

    /// `econ_monetary` is read in the currency map's order, an empty anchor is unpegged, and a
    /// currency without a row, an anchor no country uses or a missing currency map is refused.
    #[test]
    fn read_monetary_orders_rows_by_the_currency_map() {
        use arrow_array::{ArrayRef, Float64Array, RecordBatch, StringArray, UInt8Array};
        let dir = tempfile::tempdir().unwrap();
        // the reserves columns of RFC 0651 with a pack that has them
        let write_with = |currency: &[&str], anchor: &[Option<&str>], own: &[Option<f64>]| {
            let n = currency.len();
            let f = |v: f64| -> ArrayRef { Arc::new(Float64Array::from(vec![v; n])) };
            let mut cols: Vec<(&str, ArrayRef)> = vec![
                (
                    "currency",
                    Arc::new(StringArray::from(currency.to_vec())) as ArrayRef,
                ),
                ("anchor", Arc::new(StringArray::from(anchor.to_vec()))),
                ("irr_class", Arc::new(UInt8Array::from(vec![4; n]))),
                ("r_star", f(0.03)),
                ("g", f(0.025)),
                ("pi_star", f(0.02)),
                ("a_pi", f(0.5)),
                ("a_y", f(0.5)),
            ];
            if !own.is_empty() {
                let share = own.iter().map(|x| x.unwrap_or(0.0));
                let source = own.iter().map(|x| x.map(|_| "wb"));
                cols.push(("reserves", Arc::new(Float64Array::from_iter_values(share))));
                cols.push(("reserves_source", Arc::new(StringArray::from_iter(source))));
            }
            let t = RecordBatch::try_from_iter(cols).unwrap();
            let file = std::fs::File::create(dir.path().join("econ_monetary.arrow")).unwrap();
            let mut w = arrow_ipc::writer::FileWriter::try_new(file, &t.schema()).unwrap();
            w.write(&t).unwrap();
            w.finish().unwrap();
        };
        let write = |currency: &[&str], anchor: &[Option<&str>]| write_with(currency, anchor, &[]);
        let map = CurrencyMap {
            codes: ["EUR", "XOF"].map(String::from).to_vec(),
            of_country: vec![0, 1, 0],
            periods: Vec::new(),
        };
        assert_eq!(read_monetary(dir.path(), Some(&map)).unwrap(), None);
        write(&["XOF", "EUR", "USD"], &[Some("EUR"), None, None]);
        let banks = read_monetary(dir.path(), Some(&map)).unwrap().unwrap();
        assert_eq!(
            banks.iter().map(|b| b.anchor).collect::<Vec<_>>(),
            vec![None, Some(0)]
        );
        assert_eq!((banks[0].r_star, banks[0].g), (0.03, 0.025));
        assert!(banks.iter().all(|b| b.reserves.is_none()));
        write_with(&["XOF", "EUR"], &[Some("EUR"), None], &[None, Some(0.06)]);
        let banks = read_monetary(dir.path(), Some(&map)).unwrap().unwrap();
        assert_eq!((banks[0].reserves, banks[1].reserves), (Some(0.06), None));
        assert!(read_monetary(dir.path(), None).is_err());
        write(&["EUR"], &[None]);
        assert!(
            read_monetary(dir.path(), Some(&map))
                .unwrap_err()
                .0
                .contains("XOF")
        );
        write(&["EUR", "XOF"], &[None, Some("FRF")]);
        assert!(
            read_monetary(dir.path(), Some(&map))
                .unwrap_err()
                .0
                .contains("FRF")
        );
    }
}
