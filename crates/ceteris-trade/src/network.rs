//! The graph-independent trade network: leg costs between provinces and gateways, as
//! produced from `ceteris-geo` path costs, and the tariff wedges on gateway crossings.

use std::sync::Arc;

use ceteris_core::rows::Rows;

use crate::params::N_CLASSES;

/// A least-cost path summary between two nodes. `cost_per_t` is USD per tonne at the
/// reference price level, `hours` the travel time along the same path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// The origin node, a province or gateway index as the leg list says.
    pub from: u32,
    /// The destination node, a province or gateway index as the leg list says.
    pub to: u32,
    /// Cost along the path, USD per tonne at the reference price level.
    pub cost_per_t: f64,
    /// Travel time along the same path, in hours.
    pub hours: f64,
}

/// Leg lists of the two-level kernel.
///
/// - `domestic`: province o to province d, o != d, same country, both directions.
/// - `access`: province to a gateway of its country. The reverse leg (gateway to province)
///   is taken to cost the same.
/// - `crossings`: gateway to gateway of different countries, both directions.
///
/// `from` and `to` index provinces for `domestic`, province then gateway for `access`,
/// and gateways for `crossings`.
///
/// `gateway_mass` is each gateway's share m_a of its country's trade throughput, summing to 1
/// over the country's gateways (ADR 0092): a crossing a to b weighs `m_a m_b`, so splitting a
/// gateway into copies that share its mass changes no access.
///
/// `route_taus`, when present, replaces the least-cost leg factors (S05) with per-leg factors:
/// today the comparative-statics benchmark's border and non-tariff shocks on the kernel's own
/// least-cost factors (`EconInputs::fold_bulk_into_route_taus`); route-choice factors (ADR 0017)
/// would come the same way (RFC 0507 D2).
///
/// `bulk`, when present, gives the theta classes it names their own least-cost legs at the bulk
/// freight rate (ADR 0247).
///
/// `good_legs`, when present, gives each traded good its least-iceberg legs (ADR 0279), which
/// the kernel prices it on in place of the base or bulk lists.
///
/// `sea_paths`, when present, gives the sea part of each crossing's and domestic leg's path for
/// the shipping density observable (ADR 0654, 0655). No system reads it and the network digest leaves it out:
/// it follows from the graph that gave the legs.
#[derive(Clone, Debug, Default)]
pub struct Network {
    pub province_country: Vec<u16>,
    pub gateway_country: Vec<u16>,
    pub gateway_mass: Vec<f64>,
    pub domestic: Vec<Leg>,
    pub access: Vec<Leg>,
    pub crossings: Vec<Leg>,
    pub route_taus: Option<LegTaus>,
    pub bulk: Option<BulkLegs>,
    pub good_legs: Option<GoodLegs>,
    pub pair_distance: Option<PairDistance>,
    pub sea_paths: Option<SeaPaths>,
}

/// The sea zones of each leg's least-cost path (ADR 0655, RFC 0524): `base` is aligned with
/// `Network::crossings` and `Network::domestic`, `bulk` with `BulkLegs::crossings` and
/// `BulkLegs::domestic`. A good on its own iceberg legs (ADR 0279) is attributed on its class's
/// base or bulk path, a marked shortcut (#1273).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeaPaths {
    pub base: SeaLegs,
    pub bulk: Option<SeaLegs>,
}

/// The sea zones of one leg set's crossings and domestic legs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeaLegs {
    /// Aligned with the set's crossings.
    pub crossings: Arc<ZoneKm>,
    /// Aligned with the set's domestic legs.
    pub domestic: Arc<ZoneKm>,
}

impl SeaLegs {
    /// The number of sea zones.
    pub fn zones(&self) -> usize {
        self.crossings.zones()
    }
}

/// The kilometres of the legs' sea and canal edges by sea zone, zone by zone: zone z's entries
/// are `offsets[z]..offsets[z + 1]` of `place` and `km`, in leg order, so a zone's sum runs in
/// one order whatever the thread count. `legs` is the number of legs.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneKm {
    pub legs: u32,
    pub offsets: Vec<u32>,
    /// The legs with an edge in a zone, ascending.
    pub at_sea: Vec<u32>,
    /// By entry, the place of its leg in `at_sea`.
    pub place: Vec<u32>,
    pub km: Vec<f64>,
}

impl Default for ZoneKm {
    fn default() -> Self {
        Self {
            legs: 0,
            offsets: vec![0],
            at_sea: Vec::new(),
            place: Vec::new(),
            km: Vec::new(),
        }
    }
}

impl ZoneKm {
    /// From each leg's (zone, km) entries, in leg order, over `zones` zones.
    pub fn from_legs(per_leg: &[Vec<(u32, f64)>], zones: u32) -> Self {
        let mut offsets = vec![0u32; zones as usize + 1];
        for &(z, _) in per_leg.iter().flatten() {
            assert!(z < zones, "zone {z} of {zones}");
            offsets[z as usize + 1] += 1;
        }
        for z in 0..zones as usize {
            offsets[z + 1] += offsets[z];
        }
        let n = offsets[zones as usize] as usize;
        let (mut place, mut km) = (vec![0u32; n], vec![0.0; n]);
        let mut at_sea = Vec::new();
        let mut fill = offsets.clone();
        for (i, entries) in per_leg.iter().enumerate() {
            if !entries.is_empty() {
                at_sea.push(i as u32);
            }
            for &(z, k) in entries {
                let at = fill[z as usize] as usize;
                place[at] = at_sea.len() as u32 - 1;
                km[at] = k;
                fill[z as usize] += 1;
            }
        }
        Self {
            legs: u32::try_from(per_leg.len()).expect("fewer than 2^32 legs"),
            offsets,
            at_sea,
            place,
            km,
        }
    }

    pub fn zones(&self) -> usize {
        self.offsets.len() - 1
    }

    /// The (leg, km) entries of zone `z`.
    pub fn of(&self, z: usize) -> impl Iterator<Item = (u32, f64)> + '_ {
        (self.places(z)).map(|(at, km)| (self.at_sea[at as usize], km))
    }

    /// [`ZoneKm::of`] with each leg's place in `at_sea`.
    pub fn places(&self, z: usize) -> impl Iterator<Item = (u32, f64)> + '_ {
        let r = self.offsets[z] as usize..self.offsets[z + 1] as usize;
        self.place[r.clone()]
            .iter()
            .copied()
            .zip(self.km[r].iter().copied())
    }
}

/// ADR 0272 dark distance cost on the crossings: `ln D_AB,c = (epsilon / theta_g) ln_rel[c][A][B]`
/// for a good g of theta class c, `ln_rel[c] = ln d_AB - ln d_0c` row-major over countries
/// (importer, exporter), one vector per theta class (each class has its own `d_0`). Absent is
/// epsilon 0.
#[derive(Clone, Debug, PartialEq)]
pub struct PairDistance {
    pub epsilon: f64,
    pub ln_rel: Vec<Vec<f64>>,
}

impl PairDistance {
    pub fn factor(&self, importer: usize, exporter: usize, class: usize, theta: f64) -> f64 {
        let rel = &self.ln_rel[class];
        let n = rel.len().isqrt();
        libm::exp(self.epsilon / theta * rel[importer * n + exporter])
    }
}

/// Least-iceberg legs per traded good (ADR 0279): `sets[set[g]]` holds traded good g's legs, on
/// the paths that minimise `w_g c + lambda_g h / 24`, with the base lists' endpoints in their
/// order; `set` and `kappa` have one entry per traded good. Goods with the same `kappa`
/// (lambda_g / (24 w_g)) and the same bulk freight rate share a set. `kappa` records each traded
/// good's value the sets were built with; the kernel refuses weights and time costs that give
/// another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoodLegs {
    pub set: Vec<u8>,
    pub kappa: Vec<f64>,
    pub sets: Vec<LegSet>,
}

/// One set of domestic, access and crossing legs, aligned with the lists of [`Network`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LegSet {
    pub domestic: Vec<Leg>,
    pub access: Vec<Leg>,
    pub crossings: Vec<Leg>,
}

/// kappa_g = lambda_g / (24 w_g), the value of an hour per tonne that ranks a good's paths
/// (ADR 0279).
pub fn kappa(weight: f64, time_cost: f64) -> f64 {
    time_cost / (24.0 * weight)
}

/// Least-cost legs at the bulk freight rate (P154, P155, ADR 0247), for the goods of the theta
/// classes in `classes`: the same endpoints in the same order as the base lists of
/// [`Network`], with the cost per tonne and hours of the least-cost path on the graph repriced
/// at that rate. `sea` and `port` are the P154 and P155 multipliers the legs were built with;
/// the kernel refuses parameters that give these classes another rate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BulkLegs {
    pub classes: [bool; N_CLASSES],
    pub sea: f64,
    pub port: f64,
    pub domestic: Vec<Leg>,
    pub access: Vec<Leg>,
    pub crossings: Vec<Leg>,
}

/// Per-leg factors per good and their hours, in place of the least-cost legs: the kernel's
/// least-cost factors with the benchmark's iceberg shocks applied (`ceteris_calibrate::shock`), or
/// route-choice factors and route-probability-weighted hours (ADR 0017, parked), aligned with the leg lists of [`Network`]: entry i of
/// `domestic` belongs to `Network::domestic[i]`, and so on. Factors are at least 1, infinite
/// for a leg with no route; local goods' entries are unused. Rows are one entry per good.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LegTaus {
    pub domestic: Rows<f64>,
    pub access: Rows<f64>,
    pub crossings: Rows<f64>,
    pub domestic_hours: Rows<f64>,
    pub access_hours: Rows<f64>,
    pub crossing_hours: Rows<f64>,
}

impl Network {
    pub fn n_provinces(&self) -> usize {
        self.province_country.len()
    }

    pub fn n_gateways(&self) -> usize {
        self.gateway_country.len()
    }
}

/// Gateway masses 1 / k_A: each of the k_A gateways of country A an equal share.
pub fn equal_gateway_mass(gateway_country: &[u16]) -> Vec<f64> {
    let n = gateway_country
        .iter()
        .max()
        .map_or(0, |&c| usize::from(c) + 1);
    let mut count = vec![0u32; n];
    for &c in gateway_country {
        count[usize::from(c)] += 1;
    }
    gateway_country
        .iter()
        .map(|&c| 1.0 / f64::from(count[usize::from(c)]))
        .collect()
}

/// Applied tariffs as ad valorem rates, indexed
/// `[(importer * n_countries + exporter) * 2 + group]` with the group from
/// [`crate::goods::Goods::tariff_group`]. The country count is implied by the length:
/// `len == 2 * n_countries^2`.
#[derive(Clone, Debug, Default)]
pub struct Wedges {
    pub tariff: Vec<f32>,
    /// Non-tariff barriers as iceberg factors (>= 1), same index as `tariff`, destroyed at the
    /// crossing with the border iceberg (ADR 0337). Empty means 1 everywhere.
    pub ntb: Vec<f32>,
    /// Export taxes as ad valorem rates x on the origin price, above -1, a negative x a subsidy
    /// (ADR 0908): same index as `tariff`, the importer first, levied by the exporter. Empty
    /// means 0 everywhere.
    pub export_tax: Vec<f32>,
}

impl Wedges {
    /// All-zero tariffs for `n_countries` countries.
    pub fn none(n_countries: usize) -> Self {
        Self {
            tariff: vec![0.0; 2 * n_countries * n_countries],
            ntb: Vec::new(),
            export_tax: Vec::new(),
        }
    }

    pub fn n_countries(&self) -> usize {
        let n = (self.tariff.len() / 2).isqrt();
        assert_eq!(
            2 * n * n,
            self.tariff.len(),
            "tariff length must be 2 * n_countries^2"
        );
        n
    }

    /// The NTB factor of a country pair and tariff group: 1 when the table is empty, and an
    /// index outside a non-empty table panics, as `rate` does (#1449).
    pub fn ntb_factor(&self, importer: usize, exporter: usize, group: usize) -> f32 {
        if self.ntb.is_empty() {
            return 1.0;
        }
        let n = self.n_countries();
        self.ntb[(importer * n + exporter) * 2 + group]
    }

    /// The export tax the exporter levies on a country pair and tariff group (ADR 0908): 0 when
    /// the table is empty, and an index outside a non-empty table panics, as `rate` does.
    pub fn export_rate(&self, importer: usize, exporter: usize, group: usize) -> f32 {
        if self.export_tax.is_empty() {
            return 0.0;
        }
        let n = self.n_countries();
        self.export_tax[(importer * n + exporter) * 2 + group]
    }

    pub fn rate(&self, importer: usize, exporter: usize, group: usize) -> f32 {
        let n = self.n_countries();
        self.tariff[(importer * n + exporter) * 2 + group]
    }
}

#[cfg(test)]
mod wedge_tests {
    use super::*;

    #[test]
    fn an_empty_ntb_table_is_one_and_a_missing_cell_of_a_full_one_panics() {
        let mut w = Wedges::none(2);
        assert_eq!(w.ntb_factor(1, 0, 1), 1.0);
        w.ntb = vec![1.5; w.tariff.len()];
        assert_eq!(w.ntb_factor(1, 0, 1), 1.5);
        let out = std::panic::catch_unwind(|| w.ntb_factor(2, 0, 0));
        assert!(out.is_err());
    }

    #[test]
    fn an_empty_export_tax_table_is_zero_and_a_missing_cell_of_a_full_one_panics() {
        let mut w = Wedges::none(2);
        assert_eq!(w.export_rate(1, 0, 1), 0.0);
        w.export_tax = vec![0.0; w.tariff.len()];
        // importer 1, exporter 0, group 1 of two countries
        w.export_tax[5] = 0.25;
        assert_eq!(w.export_rate(1, 0, 1), 0.25);
        assert_eq!(w.export_rate(0, 1, 1), 0.0);
        let out = std::panic::catch_unwind(|| w.export_rate(2, 0, 0));
        assert!(out.is_err());
    }
}
