//! Two-level trade kernel (`specs/trade/SPEC.md`, Equations).
//!
//! Domestic pairs use the direct leg, `K_od = tau_od^-theta_g`, dense within a country. A
//! cross-border pair is reached through gateways, `K_od = sum_ab K_oa m_a K_ab m_b K_bd` with
//! the gateway masses m (ADR 0092), and never materialized: [`Kernel::origin_access_into`]
//! evaluates the sums through gateway aggregates. Factors are f64, which holds `tau^-theta`
//! down to about 1e-308 (tau 1e4 at theta 64.85, ADR 0093).

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

use ceteris_core::real::Real;
use ceteris_core::rows::Rows;

use crate::goods::Goods;
use crate::network::{Leg, Network, Wedges};
use crate::params::TradeParams;

/// Longest international transit lag in months.
const MAX_LAG: f64 = 3.0;
/// Hours per month for transit lags.
const HOURS_PER_MONTH: f64 = 730.0;
/// Largest deviation from 1 of a country's summed gateway masses.
const MASS_TOLERANCE: f64 = 1e-12;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Rows of entries in compressed sparse row layout.
#[derive(Clone, Debug, Default)]
pub struct Csr<E> {
    pub offsets: Vec<u32>,
    pub entries: Vec<E>,
}

impl<E> Csr<E> {
    pub fn n_rows(&self) -> usize {
        self.offsets.len().saturating_sub(1)
    }

    pub fn row(&self, i: usize) -> &[E] {
        &self.entries[self.offsets[i] as usize..self.offsets[i + 1] as usize]
    }

    /// Entries of a row keep the order of the input legs; `entry` gets the leg's index.
    fn from_legs(n_rows: usize, legs: &[Leg], entry: impl Fn(usize, &Leg) -> E) -> Self {
        let mut order: Vec<usize> = (0..legs.len()).collect();
        order.sort_by_key(|&i| legs[i].from);
        let mut offsets = vec![0u32; n_rows + 1];
        for l in legs {
            offsets[l.from as usize + 1] += 1;
        }
        for i in 0..n_rows {
            offsets[i + 1] += offsets[i];
        }
        Self {
            offsets,
            entries: order.into_iter().map(|i| entry(i, &legs[i])).collect(),
        }
    }
}

/// Entries of a [`Csr`] grouped by column, stable: the entries of column c are
/// `pairs[offsets[c]..offsets[c + 1]]`, as (row, index into `Csr::entries`) in row order.
#[derive(Clone, Debug, Default)]
pub struct ByColumn {
    pub offsets: Vec<u32>,
    pub pairs: Vec<(u32, u32)>,
}

impl ByColumn {
    /// The entries of the rows `rows` delimits, entry j in column `col(j)`.
    fn new(rows: &[u32], col: impl Fn(usize) -> usize, n_cols: usize) -> Self {
        let n = rows.last().map_or(0, |&n| n as usize);
        let mut offsets = vec![0u32; n_cols + 1];
        for j in 0..n {
            offsets[col(j) + 1] += 1;
        }
        for c in 0..n_cols {
            offsets[c + 1] += offsets[c];
        }
        let mut next = offsets.clone();
        let mut pairs = vec![(0, 0); n];
        for (row, ends) in rows.windows(2).enumerate() {
            for j in ends[0]..ends[1] {
                let c = col(j as usize);
                pairs[next[c] as usize] = (row as u32, j);
                next[c] += 1;
            }
        }
        Self { offsets, pairs }
    }

    pub fn column(&self, c: usize) -> &[(u32, u32)] {
        &self.pairs[self.offsets[c] as usize..self.offsets[c + 1] as usize]
    }
}

/// How [`crate::source::dispatch`] shares one good's legs out over threads, the same for every good. Each task owns what it
/// adds to, so the sums of a gateway or a province run in the order of one pass, whatever the number of threads.
#[derive(Clone, Debug, Default)]
pub(crate) struct Blocks {
    /// Provinces and gateways of whole countries: no domestic or access leg leaves one.
    pub home: Vec<(Range<usize>, Range<usize>)>,
    /// Origin gateways.
    pub from: Vec<Range<usize>>,
    /// Destination gateways.
    pub into: Vec<Range<usize>>,
    /// The first crossing of origin gateway a into block i of `into`, or past the last one, at
    /// `a * (into.len() + 1) + i`.
    pub cuts: Vec<u32>,
}

/// Legs of a [`Blocks`] task: about 0.1 ms of dispatch.
const BLOCK_LEGS: usize = 1 << 14;

/// Consecutive ranges of `0..n` with at least `least` legs each but the last, `legs(i)` those of i.
fn even(n: usize, least: usize, legs: impl Fn(usize) -> usize) -> Vec<Range<usize>> {
    let (mut out, mut lo, mut sum) = (Vec::new(), 0, 0);
    for i in 0..n {
        sum += legs(i);
        if sum >= least || i + 1 == n {
            out.push(lo..i + 1);
            (lo, sum) = (i + 1, 0);
        }
    }
    out
}

impl Blocks {
    pub(crate) fn new(
        province_country: &[u16],
        gateway_country: &[u16],
        gk: &GoodKernel,
        most: usize,
    ) -> Self {
        let (np, ng) = (province_country.len(), gateway_country.len());
        let legs = |offsets: &[u32], i: usize| (offsets[i + 1] - offsets[i]) as usize;
        // where the provinces and the gateways are in one order of countries, a block ends with a country
        let sorted = province_country.is_sorted() && gateway_country.is_sorted();
        let home = if sorted {
            let n = province_country.iter().chain(gateway_country).max();
            let n = n.map_or(0, |&c| usize::from(c) + 1);
            let first = |of: &[u16], c: usize| of.partition_point(|&x| usize::from(x) < c);
            let provinces = |c: usize| first(province_country, c)..first(province_country, c + 1);
            let size = |c: usize| {
                provinces(c)
                    .map(|o| legs(&gk.domestic.offsets, o) + legs(&gk.access.offsets, o))
                    .sum()
            };
            let of = |v: &[u16], r: &Range<usize>| first(v, r.start)..first(v, r.end);
            (even(n, most, size).iter())
                .map(|r| (of(province_country, r), of(gateway_country, r)))
                .collect()
        } else {
            vec![(0..np, 0..ng)]
        };
        let crossings = &gk.crossings.legs;
        let from = even(ng, most, |a| legs(&crossings.offsets, a));
        let mut arriving = vec![0; ng];
        crossings
            .col
            .iter()
            .for_each(|&b| arriving[b as usize] += 1);
        let ascending = (0..ng).all(|a| crossings.col[gk.crossings.row(a)].is_sorted());
        let into = even(ng, if ascending { most } else { usize::MAX }, |b| {
            arriving[b]
        });
        let mut cuts = Vec::with_capacity(ng * (into.len() + 1));
        for a in 0..ng {
            let row = gk.crossings.row(a);
            let col = &crossings.col[row.clone()];
            cuts.push(row.start as u32);
            cuts.extend(into.iter().map(|b| {
                (row.start
                    + if ascending {
                        col.partition_point(|&x| (x as usize) < b.end)
                    } else {
                        col.len()
                    }) as u32
            }));
        }
        Self {
            home,
            from,
            into,
            cuts,
        }
    }
}

/// A domestic or access leg: `k = tau^-theta_g` with `tau = 1 + c w + lambda T` on the
/// least-cost leg (S05), or the route-choice factor when the network carries one, and
/// `inv_tau = 1 / tau`, the share of the units shipped over the leg that arrive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub col: u32,
    pub k: f64,
    pub inv_tau: f64,
}

/// A gateway crossing a to b. With `tau` the leg factor, `1 + nu` the iceberg border loss,
/// destroyed at the crossing, t the tariff and x the exporter's export tax (ADR 0908), routing
/// wedges only: `k = m_a m_b (tau (1 + nu) (1 + t)(1 + x))^-theta_g` with the gateway masses m
/// (ADR 0092), `inv_duty = 1 / ((1 + t)(1 + x))`, the share of the value the importer pays that
/// reaches the origin, `inv_tariff = 1 / (1 + t)`, the share that is not tariff (what the
/// importer's gateway pays the exporter's; equal to `inv_duty` without an export tax), and
/// `inv_loss = 1 / (tau (1 + nu))`, the share of the units shipped that arrive. `lag` is the
/// extra transit time in months, `round(hours / 730)` capped at 3, from the least-cost leg's
/// hours or the good's expected route hours. [`Crossings`] holds them by field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    pub col: u32,
    pub k: f64,
    pub inv_duty: f64,
    /// `1 / (1 + t)`: the share of what the importer pays that is not tariff (ADR 0908).
    pub inv_tariff: f64,
    pub inv_loss: f64,
    pub lag: u8,
}

/// The endpoints of the crossings, the same for every good of a kernel.
#[derive(Debug, PartialEq)]
pub struct CrossingLegs {
    /// The crossings from gateway a are `offsets[a]..offsets[a + 1]`.
    offsets: Vec<u32>,
    /// Destination gateway per crossing, and its country.
    col: Vec<u32>,
    country: Vec<u16>,
}

/// The duty factors of the crossings, the same for every good of a tariff group.
#[derive(Clone, Debug, PartialEq)]
struct Duties {
    inv_duty: Vec<f64>,
    /// Empty where no crossing has an export tax: `inv_duty` then, bit for bit.
    inv_tariff: Vec<f64>,
}

/// The crossings of one traded good, one array per field of [`Crossing`]: each pass over them
/// streams only the fields it reads, and the goods share what does not depend on the good. Rows
/// are origin gateways, columns gateways of other countries, in the order of the network's legs.
#[derive(Clone, Debug, PartialEq)]
pub struct Crossings {
    legs: Arc<CrossingLegs>,
    duties: Arc<Duties>,
    k: Vec<f64>,
    inv_loss: Vec<f64>,
    lag: Vec<u8>,
}

impl Crossings {
    /// How many crossings the good has.
    pub fn len(&self) -> usize {
        self.k.len()
    }

    /// Whether the good has no crossing.
    pub fn is_empty(&self) -> bool {
        self.k.is_empty()
    }

    /// Indices of the crossings from gateway `a`.
    pub fn row(&self, a: usize) -> Range<usize> {
        self.legs.offsets[a] as usize..self.legs.offsets[a + 1] as usize
    }

    /// Crossing `j`.
    pub fn at(&self, j: usize) -> Crossing {
        Crossing {
            col: self.legs.col[j],
            k: self.k[j],
            inv_duty: self.inv_duty()[j],
            inv_tariff: self.inv_tariff()[j],
            inv_loss: self.inv_loss[j],
            lag: self.lag[j],
        }
    }

    /// Every crossing, in order.
    pub fn iter(&self) -> impl Iterator<Item = Crossing> + '_ {
        (0..self.len()).map(|j| self.at(j))
    }

    /// Destination gateway per crossing.
    pub fn col(&self) -> &[u32] {
        &self.legs.col
    }

    /// Country of the destination gateway per crossing.
    pub fn country(&self) -> &[u16] {
        &self.legs.country
    }

    /// [`Crossing::k`] per crossing.
    pub fn k(&self) -> &[f64] {
        &self.k
    }

    /// [`Crossing::inv_duty`] per crossing.
    pub fn inv_duty(&self) -> &[f64] {
        &self.duties.inv_duty
    }

    /// [`Crossing::inv_tariff`] per crossing.
    pub fn inv_tariff(&self) -> &[f64] {
        if self.export_taxed() {
            &self.duties.inv_tariff
        } else {
            &self.duties.inv_duty
        }
    }

    /// Whether some crossing has an export tax; without one `inv_tariff` is `inv_duty`.
    pub fn export_taxed(&self) -> bool {
        !self.duties.inv_tariff.is_empty()
    }

    /// [`Crossing::inv_loss`] per crossing.
    pub fn inv_loss(&self) -> &[f64] {
        &self.inv_loss
    }

    /// [`Crossing::lag`] per crossing.
    pub fn lag(&self) -> &[u8] {
        &self.lag
    }

    /// The share of a value that reaches the origin times that of the units that arrive.
    fn per_unit(&self, j: usize) -> f64 {
        self.inv_loss[j] * self.inv_duty()[j]
    }
}

/// Kernel legs of one traded good.
#[derive(Clone, Debug)]
pub struct GoodKernel {
    /// Rows over origin provinces, same-country destinations.
    pub domestic: Csr<Entry>,
    /// Rows over provinces, columns are gateways of the province's country. Read as
    /// province to gateway for origin access and gateway to province for destination access.
    pub access: Csr<Entry>,
    /// Rows over gateways, columns are gateways of other countries.
    pub crossings: Crossings,
    /// Whether gateway a has a crossing with `k > 0` into a gateway of country B, at
    /// `a * n_countries + B`.
    pub links: Vec<bool>,
}

/// Fields are private so that every change goes through a method that renews `id`.
#[derive(Clone, Debug)]
pub struct Kernel {
    n_provinces: usize,
    n_gateways: usize,
    n_countries: usize,
    province_country: Vec<u16>,
    gateway_country: Vec<u16>,
    /// P01 per good times P150, as used to build `k`; sourcing needs it for `p^-theta_g`. Kernels are
    /// per good: in P2 each good is its own weight class, so a theta class adds no kernel
    /// (ADR 0018).
    theta: Vec<f64>,
    goods: Vec<Option<GoodKernel>>,
    /// Crossings by destination gateway and access legs by gateway, the same for every good:
    /// all goods share the network's legs and their order.
    crossings_by_target: ByColumn,
    access_by_gateway: ByColumn,
    domestic_by_destination: ByColumn,
    pub(crate) blocks: Blocks,
    /// Unique per build and per change, so `source` can tell a kernel it has seen.
    id: u64,
}

/// Results of the origin-side low-rank evaluation for one good, written by
/// [`Kernel::origin_access_into`], in log scales per country (ADR 0093): a value x here stands
/// for `x e^s` with a shift s of its country. Origins, their gateways and each destination's
/// home part (its home and domestic routes) use the origin shift of their country, the log
/// weight of its best origin. Destination gateways and each destination's abroad part use the
/// destination shift of their country, the largest origin shift, with its export prices, among the foreign countries
/// with a gateway that has access and a crossing with `k > 0` into it. Each destination
/// combines its two parts in log space, so neither part is measured in the other's scale, and
/// a term lost to underflow is below about 1e-308 of its part's scale, kernel factors aside.
/// Generic over [`Real`] (ADR 0475), its derivatives those of the weights and shifts passed in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Access<T: Real = f64> {
    /// Origin access at each gateway, `v'_a = sum_{o in A} K_oa w_o`, in A's origin scale.
    pub v: Vec<T>,
    /// Origin shift per country, as passed in.
    pub shift: Vec<T>,
    /// Destination shift per country, 0 for a country that no foreign country supplies.
    pub dest_shift: Vec<T>,
    /// `exp(shift_A - dest_shift_B)` at `A * n_countries + B`, at most 1, `shift_A` with what A's export prices add to it: moves a crossing's
    /// terms from the origin scale of A into the destination scale of B; 0 unless a gateway of
    /// A has access and a crossing with `k > 0` into B.
    pub carry: Vec<T>,
    /// Access of each destination gateway to every foreign origin,
    /// `u'_b = sum_a v'_a K_ab carry(A, B)`, in B's destination scale.
    pub u: Vec<T>,
    /// Home part of each destination's access, `w_d + sum_{o in B} K_od w_o`, in B's origin
    /// scale.
    pub home: Vec<T>,
    /// Abroad part of each destination's access, `sum_b K_bd u'_b`, in B's destination scale.
    pub abroad: Vec<T>,
    /// Whether some gateway of A with access links to B, at `A * n_countries + B`.
    linked: Vec<bool>,
}

/// A part of a destination's access below the smallest normal f64 is underflow of kernel
/// factors, not a path.
fn present<T: Real>(x: T) -> bool {
    x.value() >= f64::MIN_POSITIVE
}

impl<T: Real> Access<T> {
    /// `ln Phi_d` of destination d of country c, relative to the scale of weight 1 at the
    /// shift 0 (`p_min^-theta` for [`crate::source::origin_weights`]); minus infinity when d
    /// reaches no active origin.
    pub fn ln_phi(&self, d: usize, c: usize) -> T {
        let (home, abroad) = (self.home[d], self.abroad[d]);
        let (s, t) = (self.shift[c], self.dest_shift[c]);
        match (present(home), present(abroad)) {
            (false, false) => T::cst(f64::NEG_INFINITY),
            (true, false) => s + home.ln(),
            (false, true) => t + abroad.ln(),
            (true, true) if t.value() >= s.value() => t + (abroad + home * (s - t).exp()).ln(),
            (true, true) => s + (home + abroad * (t - s).exp()).ln(),
        }
    }

    /// Spending per unit of access of destination d of country c, `E / Phi_d` for E = 1, in
    /// the scale of its home part and of its abroad part; 0 for a part that is not present.
    /// Each is finite, at most `1 / f64::MIN_POSITIVE`; times a spending it can overflow, which
    /// [`crate::source::source`] handles with a binary scale.
    pub fn reach(&self, d: usize, c: usize) -> (T, T) {
        let (home, abroad) = (self.home[d], self.abroad[d]);
        let (s, t) = (self.shift[c], self.dest_shift[c]);
        let (on_home, on_abroad) = (present(home), present(abroad));
        // the other part in this part's scale; when exp(gap) alone overflows, a part near
        // the smallest normal f64 can still bring the product back into range
        let cross = |x: T, gap: T| {
            let e = gap.exp();
            if e.is_finite() {
                x * e
            } else {
                (x.ln() + gap).exp()
            }
        };
        // only a total beyond f64 overflows: its part's share is below part / f64::MAX
        let inv = |total: T| {
            if total.is_finite() {
                T::cst(1.0) / total
            } else {
                T::cst(0.0)
            }
        };
        let at_home = match (on_home, on_abroad) {
            (false, _) => T::cst(0.0),
            (true, false) => inv(home),
            (true, true) => inv(home + cross(abroad, t - s)),
        };
        let at_abroad = match (on_abroad, on_home) {
            (false, _) => T::cst(0.0),
            (true, false) => inv(abroad),
            (true, true) => inv(abroad + cross(home, s - t)),
        };
        (at_home, at_abroad)
    }
}

impl Kernel {
    /// `weight` is tonnes per unit of value per good of `p.goods`. Panics on legs that break
    /// the [`Network`] contract, on parameters or weights not sized to the goods, and on
    /// `wedges` that do not cover every country the network names. Tariffs are looked up with
    /// the country count implied by `wedges`.
    pub fn build(net: &Network, weight: &[f64], wedges: &Wedges, p: &TradeParams) -> Kernel {
        if let Err(e) = p.check_goods() {
            panic!("{e}");
        }
        assert_eq!(weight.len(), p.goods.n(), "weight per good");
        assert!(
            weight.iter().all(|w| w.is_finite() && *w >= 0.0),
            "weight per good must be finite and non-negative"
        );
        let (np, ng) = (net.n_provinces(), net.n_gateways());
        validate(net, np, ng, &p.goods);
        let (want, built) = (
            p.bulk_rate(),
            net.bulk
                .as_ref()
                .map(|b| (b.classes.clone(), b.sea, b.port)),
        );
        assert!(
            want == built,
            "bulk freight rate {want:?} of the parameters against {built:?} of the network (ADR 0247)"
        );
        if let Some(gl) = &net.good_legs {
            for g in p.goods.traded_goods() {
                let want = crate::network::kappa(weight[g], p.time_cost[g]);
                assert!(
                    want.to_bits() == gl.kappa[g].to_bits(),
                    "good {g}: kappa {want} of the parameters against {} of the network's good legs (ADR 0279)",
                    gl.kappa[g]
                );
            }
        }
        // The kernel sizes country-pair buffers by the largest country index: the wedges must
        // cover every country the network names, crossings or not, and wedges that name no
        // country count (an empty tariff table) cover none.
        let n_countries = net
            .province_country
            .iter()
            .chain(&net.gateway_country)
            .max()
            .map_or(0, |&c| usize::from(c) + 1);
        let covered = wedges.n_countries();
        assert!(
            n_countries <= covered,
            "wedges cover {covered} countries, network has {n_countries}"
        );
        let theta: Vec<f64> = p.theta.iter().map(|t| t * p.theta_scale).collect();
        let shared = CrossingShare::new(net, ng, wedges, &p.goods);
        let goods: Vec<Option<GoodKernel>> = (0..p.goods.n())
            .map(|g| {
                p.goods.is_traded(g).then(|| {
                    good_kernel(
                        net,
                        np,
                        n_countries,
                        g,
                        weight[g],
                        theta[g],
                        wedges,
                        p,
                        &shared,
                    )
                })
            })
            .collect();
        let first: Option<&GoodKernel> = goods.iter().flatten().next();
        let (crossings_by_target, access_by_gateway, domestic_by_destination) =
            first.map_or_else(Default::default, |gk| {
                let (crossings, access, domestic) = (&gk.crossings.legs, &gk.access, &gk.domestic);
                (
                    ByColumn::new(&crossings.offsets, |j| crossings.col[j] as usize, ng),
                    ByColumn::new(&access.offsets, |j| access.entries[j].col as usize, ng),
                    ByColumn::new(&domestic.offsets, |j| domestic.entries[j].col as usize, np),
                )
            });
        let blocks = first.map_or_else(Blocks::default, |gk| {
            Blocks::new(&net.province_country, &net.gateway_country, gk, BLOCK_LEGS)
        });
        Kernel {
            n_provinces: np,
            n_gateways: ng,
            n_countries,
            province_country: net.province_country.clone(),
            gateway_country: net.gateway_country.clone(),
            theta,
            goods,
            crossings_by_target,
            access_by_gateway,
            domestic_by_destination,
            blocks,
            id: next_id(),
        }
    }

    pub fn n_provinces(&self) -> usize {
        self.n_provinces
    }

    pub fn n_gateways(&self) -> usize {
        self.n_gateways
    }

    /// One more than the largest country index of a province or gateway.
    pub fn n_countries(&self) -> usize {
        self.n_countries
    }

    pub fn province_country(&self) -> &[u16] {
        &self.province_country
    }

    pub fn gateway_country(&self) -> &[u16] {
        &self.gateway_country
    }

    /// Goods the kernel was built for, traded and local.
    pub fn n_goods(&self) -> usize {
        self.theta.len()
    }

    /// P01 of good `g` times P150, as the kernel of `g` was built with.
    pub fn theta(&self, g: usize) -> f64 {
        self.theta[g]
    }

    /// Identifies this kernel's contents: kernels with the same id are equal.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Kernel of a traded good; panics for a local good.
    pub fn good(&self, g: usize) -> &GoodKernel {
        self.goods[g]
            .as_ref()
            .unwrap_or_else(|| panic!("good {g} is not traded"))
    }

    pub fn try_good(&self, g: usize) -> Option<&GoodKernel> {
        self.goods[g].as_ref()
    }

    /// Every good's `crossings` grouped by destination gateway b: (origin gateway a, entry).
    pub fn crossings_by_target(&self) -> &ByColumn {
        &self.crossings_by_target
    }

    /// Every good's `access` grouped by gateway: (province, entry).
    pub fn access_by_gateway(&self) -> &ByColumn {
        &self.access_by_gateway
    }

    /// Every good's `domestic` legs grouped by destination: (origin, entry).
    pub fn domestic_by_destination(&self) -> &ByColumn {
        &self.domestic_by_destination
    }

    /// Origin-side low-rank evaluation into reused buffers, in the country scales of
    /// [`Access`]. `weight` holds each origin's weight relative to its country's best,
    /// `w_o = exp(ln_w_o)` as [`crate::source::origin_weights`] writes `ln_w_o`, 0 for an
    /// inactive origin; `shift` the origin shift per country, minus infinity for a country
    /// without an active origin. Writes `v'_a = sum_{o in A} K_oa w_o`,
    /// `u'_b = sum_a v'_a K_ab carry(A, B)` and the two parts of
    /// `Phi_d = w_d + sum_{o in B} K_od w_o + sum_b K_bd u'_b`, home term `K_dd w_d = w_d`
    /// included.
    pub fn origin_access_into<T: Real + Send + Sync>(
        &self,
        g: usize,
        weight: &[T],
        shift: &[T],
        out: &mut Access<T>,
    ) {
        self.export_access_into(g, weight, shift, &[], out);
    }

    /// [`Kernel::origin_access_into`] where country A sells abroad at `exp(-export[A] / theta)` times its prices at home: its
    /// weight across the border is `exp(export[A])` times that at home. Empty for the same price in both.
    pub fn export_access_into<T: Real + Send + Sync>(
        &self,
        g: usize,
        weight: &[T],
        shift: &[T],
        export: &[T],
        out: &mut Access<T>,
    ) {
        assert_eq!(weight.len(), self.n_provinces);
        assert_eq!(shift.len(), self.n_countries);
        assert!(export.is_empty() || export.len() == self.n_countries);
        let abroad = |c: usize| export.get(c).map_or(shift[c], |&x| shift[c] + x);
        let gk = self.good(g);
        let (gc, nc) = (&self.gateway_country, self.n_countries);

        let zero = T::cst(0.0);
        out.v.clear();
        out.v.resize(self.n_gateways, zero);
        for (o, &w) in weight.iter().enumerate() {
            for e in gk.access.row(o) {
                out.v[e.col as usize] += w * e.k;
            }
        }
        let v = &out.v;

        out.shift.clear();
        out.shift.extend_from_slice(shift);
        out.linked.clear();
        out.linked.resize(nc * nc, false);
        let dest = &mut out.dest_shift;
        dest.clear();
        dest.resize(nc, T::cst(f64::NEG_INFINITY));
        for (a, &ca) in gc.iter().enumerate().filter(|&(a, _)| v[a].value() > 0.0) {
            let ca = usize::from(ca);
            let links = &gk.links[a * nc..][..nc];
            for (cb, _) in links.iter().enumerate().filter(|(_, l)| **l) {
                out.linked[ca * nc + cb] = true;
                dest[cb] = dest[cb].max(abroad(ca));
            }
        }
        for s in dest.iter_mut().filter(|s| s.value() == f64::NEG_INFINITY) {
            *s = zero;
        }
        let (dest, linked) = (&out.dest_shift, &out.linked);
        out.carry.clear();
        out.carry.resize(nc * nc, zero);
        out.carry
            .par_chunks_mut(nc.max(1))
            .zip(linked.par_chunks(nc.max(1)))
            .enumerate()
            .for_each(|(ca, (row, linked))| {
                let from = abroad(ca);
                for ((x, &d), _) in row.iter_mut().zip(dest).zip(linked).filter(|(_, l)| **l) {
                    *x = (from - d).exp();
                }
            });
        let carry = &out.carry;

        // each gateway b adds v'_a K_ab carry(A, B) over the gateways a in their order, row by
        // row of the crossings, so the crossings are read in place; an a without access adds 0.
        // Each task has the crossings into its own gateways
        let supplies = |v: T| T::TANGENTS || v.value() > 0.0;
        let u = &mut out.u;
        u.clear();
        u.resize(self.n_gateways, zero);
        let (blocks, crossings) = (&self.blocks, &gk.crossings);
        let mut left = &mut u[..];
        let tasks: Vec<_> = (blocks.into.iter())
            .map(|r| {
                let (own, others) = std::mem::take(&mut left).split_at_mut(r.len());
                left = others;
                (r, own)
            })
            .collect();
        (tasks.into_par_iter().enumerate()).for_each(|(i, (r, u))| {
            let cuts = blocks.cuts.chunks_exact(blocks.into.len() + 1);
            for ((a, &ca), cuts) in gc
                .iter()
                .enumerate()
                .zip(cuts)
                .filter(|((a, _), _)| supplies(v[*a]))
            {
                let row = cuts[i] as usize..cuts[i + 1] as usize;
                let carry = &carry[usize::from(ca) * nc..][..nc];
                let legs = crossings.col()[row.clone()]
                    .iter()
                    .zip(&crossings.country()[row.clone()]);
                for ((&b, &cb), &k) in legs.zip(&crossings.k()[row]) {
                    u[b as usize - r.start] += v[a] * k * carry[usize::from(cb)];
                }
            }
        });
        let u = &out.u;
        // Phi gathers what flows into each province, in the order of the rows feeding it, in
        // parallel
        out.home.clear();
        out.home.extend_from_slice(weight);
        out.abroad.clear();
        out.abroad.resize(self.n_provinces, zero);
        out.home
            .par_iter_mut()
            .zip(out.abroad.par_iter_mut())
            .enumerate()
            .with_min_len(64)
            .for_each(|(d, (home, abroad))| {
                for &(o, j) in self.domestic_by_destination.column(d) {
                    *home += weight[o as usize] * gk.domestic.entries[j as usize].k;
                }
                *abroad = gk
                    .access
                    .row(d)
                    .iter()
                    .map(|e| u[e.col as usize] * e.k)
                    .sum();
            });
    }
}

impl Kernel {
    /// Whether `other` has the same domestic and access legs bit for bit and crossings with the
    /// same endpoints: it differs from this kernel at most in the crossings' k, duty, loss and
    /// lag, as after a tariff edit.
    pub fn same_legs(&self, other: &Kernel) -> bool {
        let legs = |a: &Csr<Entry>, b: &Csr<Entry>| {
            a.offsets == b.offsets
                && a.entries.iter().zip(&b.entries).all(|(x, y)| {
                    x.col == y.col
                        && x.k.to_bits() == y.k.to_bits()
                        && x.inv_tau.to_bits() == y.inv_tau.to_bits()
                })
        };
        self.n_provinces == other.n_provinces
            && self.goods.len() == other.goods.len()
            && self
                .goods
                .iter()
                .zip(&other.goods)
                .all(|(a, b)| match (a, b) {
                    (Some(a), Some(b)) => {
                        legs(&a.domestic, &b.domestic)
                            && legs(&a.access, &b.access)
                            && (Arc::ptr_eq(&a.crossings.legs, &b.crossings.legs)
                                || a.crossings.legs == b.crossings.legs)
                    }
                    (None, None) => true,
                    _ => false,
                })
    }

    /// Short-run trade adjustment (ADR 0027, P53): moves every crossing's quantity weight,
    /// `k inv_loss inv_duty`, the weight per unit delivered (ADR 0633), toward the target's in
    /// logs, `ln Q = ln Q + rho_g (ln Q* - ln Q)`, with `rho(g)` the rate of good g (0 keeps
    /// Q), and takes everything else of the crossings (duty, loss, lag, links) from `target`
    /// at once; k is then Q over the target's `inv_loss inv_duty`, so a change in transport
    /// or duty reaches the spending weight at once. A rate of 1, a crossing with k = 0 on
    /// either side and a gap below [`SNAP`] take the target's k exactly, so a settled kernel
    /// equals its target bit for bit. Requires [`Kernel::same_legs`]. Returns whether any k
    /// moved.
    pub fn adjust_toward(&mut self, target: &Kernel, rho: impl Fn(usize) -> f64) -> bool {
        debug_assert!(self.same_legs(target));
        self.id = next_id();
        let mut moved = false;
        for (g, (gk, t)) in self.goods.iter_mut().zip(&target.goods).enumerate() {
            let (Some(gk), Some(t)) = (gk, t) else {
                continue;
            };
            let rho = rho(g);
            gk.links.clone_from(&t.links);
            let (held, t) = (&mut gk.crossings, &t.crossings);
            let from = std::mem::replace(held, t.clone());
            for (j, (&k, &t_k)) in from.k.iter().zip(&t.k).enumerate() {
                let (per_unit, t_per_unit) = (from.per_unit(j), t.per_unit(j));
                // the held quantity weight in the target's spending units
                let now = if per_unit != t_per_unit && k > 0.0 {
                    libm::exp(libm::log(k) + libm::log(per_unit) - libm::log(t_per_unit))
                } else {
                    k
                };
                if rho <= 0.0 {
                    moved |= now != k;
                    held.k[j] = now;
                    continue;
                }
                if rho >= 1.0 || now <= 0.0 || t_k <= 0.0 {
                    continue;
                }
                let gap = libm::log(t_k) - libm::log(now);
                if gap.abs() > SNAP {
                    held.k[j] = libm::exp(libm::log(now) + rho * gap);
                    moved = true;
                }
            }
        }
        moved
    }

    /// The kernel by which a basket is counted that is sourced through this one while its buyers would choose through `target`
    /// (RFC 0715): each crossing's k is `k*^(1 / (theta + 1)) k^(theta / (theta + 1))`, k* the target's. `None` where the two are the same.
    /// Requires [`Kernel::same_legs`].
    pub fn held_basket(&self, target: &Kernel) -> Option<Kernel> {
        debug_assert!(self.same_legs(target));
        let goods = || {
            self.goods
                .iter()
                .flatten()
                .zip(target.goods.iter().flatten())
        };
        if goods().all(|(a, b)| a.crossings.k == b.crossings.k) {
            return None;
        }
        let mut out = self.clone();
        out.id = next_id();
        let thetas = self.goods.iter().enumerate();
        let thetas: Vec<f64> = (thetas.filter(|(_, gk)| gk.is_some()))
            .map(|(g, _)| self.theta(g))
            .collect();
        for ((gk, t), theta) in (out.goods.iter_mut().flatten())
            .zip(target.goods.iter().flatten())
            .zip(thetas)
        {
            let own = 1.0 / (theta + 1.0);
            for (k, &free) in gk.crossings.k.iter_mut().zip(&t.crossings.k) {
                if *k != free {
                    *k = if *k > 0.0 && free > 0.0 {
                        libm::exp(own * libm::log(free) + (1.0 - own) * libm::log(*k))
                    } else {
                        0.0
                    };
                }
            }
        }
        Some(out)
    }

    /// The k of every crossing of every traded good, in order: the state of a kernel that
    /// [`Kernel::adjust_toward`] has moved off its target.
    pub fn crossing_k(&self) -> Vec<f64> {
        self.goods
            .iter()
            .flatten()
            .flat_map(|gk| gk.crossings.k.iter().copied())
            .collect()
    }

    /// Sets the k of every crossing from [`Kernel::crossing_k`] of a kernel with the same legs;
    /// false when the length is not this kernel's.
    pub fn set_crossing_k(&mut self, k: &[f64]) -> bool {
        let n: usize = self.goods.iter().flatten().map(|g| g.crossings.len()).sum();
        if k.len() != n {
            return false;
        }
        self.id = next_id();
        let mut rest = k;
        for gk in self.goods.iter_mut().flatten() {
            let (k, after) = rest.split_at(gk.crossings.len());
            gk.crossings.k.copy_from_slice(k);
            rest = after;
        }
        true
    }
}

/// Smallest log gap [`Kernel::adjust_toward`] still closes gradually.
const SNAP: f64 = 1e-12;

impl Kernel {
    /// Sets the transit lag of every crossing of every good to `lag` months, at most
    /// `MAX_LAG`. Lags only time deliveries, so steady states do not change; for nesting
    /// tests (lags 0) and stability studies (the longest lag).
    pub fn set_crossing_lags(&mut self, lag: u8) {
        assert!(f64::from(lag) <= MAX_LAG, "lag {lag} above {MAX_LAG}");
        self.id = next_id();
        for gk in self.goods.iter_mut().flatten() {
            gk.crossings.lag.fill(lag);
        }
    }
}

fn validate(net: &Network, np: usize, ng: usize, goods: &Goods) {
    assert_eq!(
        net.gateway_mass.len(),
        ng,
        "gateway masses: {} for {ng} gateways",
        net.gateway_mass.len()
    );
    let n_countries = net
        .gateway_country
        .iter()
        .max()
        .map_or(0, |&c| usize::from(c) + 1);
    let mut total = vec![0.0; n_countries];
    for (a, (&m, &c)) in net
        .gateway_mass
        .iter()
        .zip(&net.gateway_country)
        .enumerate()
    {
        // also rejects NaN
        assert!(m > 0.0 && m <= 1.0, "gateway {a} has mass {m}");
        total[usize::from(c)] += m;
    }
    for (c, t) in total.iter().enumerate() {
        assert!(
            *t == 0.0 || (t - 1.0).abs() <= MASS_TOLERANCE,
            "gateway masses of country {c} sum to {t}"
        );
    }
    for l in &net.domestic {
        let (o, d) = (l.from as usize, l.to as usize);
        assert!(o < np && d < np && o != d, "bad domestic leg {l:?}");
        assert_eq!(
            net.province_country[o], net.province_country[d],
            "domestic leg crosses a border: {l:?}"
        );
    }
    for l in &net.access {
        let (o, a) = (l.from as usize, l.to as usize);
        assert!(o < np && a < ng, "bad access leg {l:?}");
        assert_eq!(
            net.province_country[o], net.gateway_country[a],
            "access leg leaves the country: {l:?}"
        );
    }
    for l in &net.crossings {
        let (a, b) = (l.from as usize, l.to as usize);
        assert!(a < ng && b < ng, "bad crossing {l:?}");
        assert_ne!(
            net.gateway_country[a], net.gateway_country[b],
            "crossing within a country: {l:?}"
        );
    }
    for l in net.domestic.iter().chain(&net.access).chain(&net.crossings) {
        assert!(
            l.cost_per_t >= 0.0 && l.hours >= 0.0,
            "negative leg cost: {l:?}"
        );
    }
    if let Some(b) = &net.bulk {
        assert!(
            net.route_taus.is_none(),
            "route taus and bulk legs together (ADR 0247)"
        );
        for (name, bulk, base) in [
            ("domestic", &b.domestic, &net.domestic),
            ("access", &b.access, &net.access),
            ("crossing", &b.crossings, &net.crossings),
        ] {
            assert_eq!(bulk.len(), base.len(), "bulk {name} legs: count");
            for (x, y) in bulk.iter().zip(base) {
                assert!(
                    (x.from, x.to) == (y.from, y.to),
                    "bulk {name} leg {x:?} against base {y:?}"
                );
                assert!(
                    x.cost_per_t >= 0.0 && x.hours >= 0.0,
                    "negative bulk leg cost: {x:?}"
                );
            }
        }
    }
    if let Some(gl) = &net.good_legs {
        assert!(
            net.route_taus.is_none(),
            "route taus and good legs together (ADR 0279)"
        );
        assert!(
            gl.set.len() == goods.traded && gl.kappa.len() == goods.traded,
            "good legs: {} sets and {} kappas for {} traded goods",
            gl.set.len(),
            gl.kappa.len(),
            goods.traded
        );
        for g in goods.traded_goods() {
            assert!(
                usize::from(gl.set[g]) < gl.sets.len(),
                "good {g}: leg set {} of {}",
                gl.set[g],
                gl.sets.len()
            );
        }
        for (s, set) in gl.sets.iter().enumerate() {
            for (name, legs, base) in [
                ("domestic", &set.domestic, &net.domestic),
                ("access", &set.access, &net.access),
                ("crossing", &set.crossings, &net.crossings),
            ] {
                assert_eq!(
                    legs.len(),
                    base.len(),
                    "good leg set {s}, {name} legs: count"
                );
                for (x, y) in legs.iter().zip(base) {
                    assert!(
                        (x.from, x.to) == (y.from, y.to),
                        "good leg set {s}, {name} leg {x:?} against base {y:?}"
                    );
                    assert!(
                        x.cost_per_t >= 0.0 && x.hours >= 0.0,
                        "negative good leg cost: {x:?}"
                    );
                }
            }
        }
    }
    if let Some(rt) = &net.route_taus {
        let lists = [
            (
                "domestic",
                &rt.domestic,
                &rt.domestic_hours,
                net.domestic.len(),
            ),
            ("access", &rt.access, &rt.access_hours, net.access.len()),
            (
                "crossing",
                &rt.crossings,
                &rt.crossing_hours,
                net.crossings.len(),
            ),
        ];
        for (name, taus, hours, n) in lists {
            assert!(
                taus.len() == n && hours.len() == n,
                "{name} route taus: {} factors and {} hours for {n} legs",
                taus.len(),
                hours.len()
            );
            for (i, (t, h)) in taus.iter().zip(hours).enumerate() {
                for g in goods.traded_goods() {
                    // t >= 1 also rejects NaN; below 1 a leg would create goods
                    assert!(
                        t[g] >= 1.0,
                        "{name} route tau {} below 1 at leg {i}, good {g}",
                        t[g]
                    );
                    assert!(
                        h[g] >= 0.0,
                        "{name} route hours {} at leg {i}, good {g}",
                        h[g]
                    );
                }
            }
        }
    }
    if let Some(sp) = &net.sea_paths {
        // the kernel's crossing and domestic entries are then the legs in their order, which is
        // how the shipping-density record finds each entry's zones
        let bulk = net.bulk.as_ref().map(|b| (&b.crossings, &b.domestic));
        for (name, z, legs) in [
            (
                "base",
                Some(&sp.base),
                Some((&net.crossings, &net.domestic)),
            ),
            ("bulk", sp.bulk.as_ref(), bulk),
        ] {
            match (z, legs) {
                (Some(z), Some((crossings, domestic))) => {
                    for (kind, zk, legs) in [
                        ("crossings", &z.crossings, crossings),
                        ("domestic legs", &z.domestic, domestic),
                    ] {
                        let n = legs.len();
                        assert!(
                            legs.is_sorted_by_key(|l| l.from),
                            "sea paths need {name} {kind} ordered by origin"
                        );
                        assert_eq!(zk.legs as usize, n, "{name} sea paths: {kind}");
                        assert_eq!(zk.zones(), sp.base.zones(), "{name} sea paths: zones");
                        assert!(
                            zk.at_sea.iter().all(|&i| (i as usize) < n),
                            "{name} sea paths: one of the {kind} beyond {n}"
                        );
                    }
                }
                (None, None) => {}
                _ => panic!("{name} sea paths without {name} legs, or the reverse"),
            }
        }
    }
}

/// What the goods' crossings share: the order that sorts the network's crossing legs by origin
/// gateway, their endpoints and the duties of each tariff group.
struct CrossingShare {
    order: Vec<usize>,
    legs: Arc<CrossingLegs>,
    duties: Vec<Option<Arc<Duties>>>,
}

impl CrossingShare {
    fn new(net: &Network, ng: usize, wedges: &Wedges, goods: &Goods) -> Self {
        let legs = &net.crossings;
        // entries of a row keep the order of the input legs, as in [`Csr::from_legs`]
        let mut order: Vec<usize> = (0..legs.len()).collect();
        order.sort_by_key(|&i| legs[i].from);
        let mut offsets = vec![0u32; ng + 1];
        for l in legs {
            offsets[l.from as usize + 1] += 1;
        }
        for i in 0..ng {
            offsets[i + 1] += offsets[i];
        }
        let country = |b: u32| net.gateway_country[b as usize];
        let mut duties: Vec<Option<Arc<Duties>>> = Vec::new();
        for group in goods.traded_goods().map(|g| goods.tariff_group(g)) {
            if duties.len() <= group {
                duties.resize(group + 1, None);
            }
            if duties[group].is_none() {
                let inv = |factor: &dyn Fn(usize, usize) -> f64| -> Vec<f64> {
                    order
                        .iter()
                        .map(|&i| {
                            let l = &legs[i];
                            1.0 / factor(usize::from(country(l.to)), usize::from(country(l.from)))
                        })
                        .collect()
                };
                let inv_duty = inv(&|to, from| duty_factors(wedges, to, from, group).0);
                let inv_tariff = inv(&|to, from| duty_factors(wedges, to, from, group).1);
                let taxed = inv_duty != inv_tariff;
                duties[group] = Some(Arc::new(Duties {
                    inv_duty,
                    inv_tariff: if taxed { inv_tariff } else { Vec::new() },
                }));
            }
        }
        CrossingShare {
            legs: Arc::new(CrossingLegs {
                offsets,
                col: order.iter().map(|&i| legs[i].to).collect(),
                country: order.iter().map(|&i| country(legs[i].to)).collect(),
            }),
            order,
            duties,
        }
    }
}

/// `(1 + t)(1 + x)` and `1 + t` of a tariff group between two countries: the tariff is levied on
/// the price including the export tax (ADR 0908); with no export tax the product is the tariff
/// factor exactly.
fn duty_factors(wedges: &Wedges, importer: usize, exporter: usize, group: usize) -> (f64, f64) {
    let tariff = 1.0 + f64::from(wedges.rate(importer, exporter, group));
    let duty = tariff * (1.0 + f64::from(wedges.export_rate(importer, exporter, group)));
    (duty, tariff)
}

#[allow(clippy::too_many_arguments)]
fn good_kernel(
    net: &Network,
    np: usize,
    nc: usize,
    g: usize,
    w: f64,
    theta: f64,
    wedges: &Wedges,
    p: &TradeParams,
    shared: &CrossingShare,
) -> GoodKernel {
    let least = |l: &Leg| 1.0 + l.cost_per_t * w + p.time_cost[g] * l.hours / 24.0;
    let rt = net.route_taus.as_ref();
    let (domestic, access, crossing_legs) = match (&net.good_legs, &net.bulk) {
        (Some(gl), _) => {
            let s = &gl.sets[usize::from(gl.set[g])];
            (&s.domestic, &s.access, &s.crossings)
        }
        (None, Some(b)) if b.classes[usize::from(p.freight_class[g])] => {
            (&b.domestic, &b.access, &b.crossings)
        }
        _ => (&net.domestic, &net.access, &net.crossings),
    };
    let k_of = |total: f64| libm::pow(total, -theta);
    let plain = |taus: Option<&Rows<f64>>, i: usize, l: &Leg| {
        let tau = taus.map_or_else(|| least(l), |t| t[i][g]);
        Entry {
            col: l.to,
            k: k_of(tau),
            inv_tau: 1.0 / tau,
        }
    };
    let group = p.goods.tariff_group(g);
    let border_tau = 1.0 + p.border_nu_of(g);
    let mass = &net.gateway_mass;
    let n = crossing_legs.len();
    let mut crossings = Crossings {
        legs: Arc::clone(&shared.legs),
        duties: Arc::clone(
            shared.duties[group]
                .as_ref()
                .expect("a traded good's group"),
        ),
        k: Vec::with_capacity(n),
        inv_loss: Vec::with_capacity(n),
        lag: Vec::with_capacity(n),
    };
    for (i, l) in shared.order.iter().map(|&i| (i, &crossing_legs[i])) {
        let (tau, hours) = rt.map_or_else(
            || (least(l), l.hours),
            |rt| (rt.crossings[i][g], rt.crossing_hours[i][g]),
        );
        let (a, b) = (l.from as usize, l.to as usize);
        let importer = usize::from(net.gateway_country[b]);
        let exporter = usize::from(net.gateway_country[a]);
        let (duty, _) = duty_factors(wedges, importer, exporter, group);
        // at the kernel's theta (P150 included), so the trade elasticity to the dark cost is
        // epsilon whatever the theta scale (RFC 0272)
        let dark = net.pair_distance.as_ref().map_or(1.0, |d| {
            d.factor(importer, exporter, usize::from(p.theta_class[g]), theta)
        });
        let loss =
            tau * border_tau * dark * f64::from(wedges.ntb_factor(importer, exporter, group));
        crossings.k.push(mass[a] * mass[b] * k_of(loss * duty));
        crossings.inv_loss.push(1.0 / loss);
        crossings
            .lag
            .push((hours / HOURS_PER_MONTH).round().min(MAX_LAG) as u8);
    }
    let ng = net.n_gateways();
    let mut links = vec![false; ng * nc];
    for a in 0..ng {
        for j in crossings.row(a).filter(|&j| crossings.k[j] > 0.0) {
            links[a * nc + usize::from(crossings.country()[j])] = true;
        }
    }
    GoodKernel {
        domestic: Csr::from_legs(np, domestic, |i, l| plain(rt.map(|r| &r.domestic), i, l)),
        access: Csr::from_legs(np, access, |i, l| plain(rt.map(|r| &r.access), i, l)),
        crossings,
        links,
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use crate::goods::Goods;
    use crate::goods::p2::{N as N_GOODS, TRADED};
    use crate::network::PairDistance;
    use crate::network::{
        BulkLegs, GoodLegs, Leg, LegSet, LegTaus, Network, Wedges, equal_gateway_mass,
    };
    use crate::params::TradeParams;
    use ceteris_core::rows::Rows;

    const W: [f64; N_GOODS] = [0.5, 0.8, 0.9, 0.3, 0.002, 0.004, 0.001, 0.0, 0.0, 0.0];

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
        fn leg(&mut self, from: u32, to: u32) -> Leg {
            Leg {
                from,
                to,
                cost_per_t: 5.0 + 400.0 * self.next(),
                hours: 1.0 + 2000.0 * self.next(),
            }
        }
    }

    /// tau of a leg by the spec formula, as the kernel computes it.
    fn leg_tau(p: &TradeParams, g: usize, leg: &Leg) -> f64 {
        1.0 + leg.cost_per_t * W[g] + p.time_cost[g] * leg.hours / 24.0
    }

    /// K of a leg by the spec formula, independent of the implementation.
    fn leg_k(p: &TradeParams, g: usize, leg: &Leg, extra: f64) -> f64 {
        f64::powf(leg_tau(p, g, leg) * extra, -p.theta[g])
    }

    /// Provinces 0..5 in country 0, 5..10 in country 1; gateways 0 and 1 in country 0 with
    /// masses 0.3 and 0.7, gateway 2 in country 1. Costs random.
    fn world(rng: &mut Rng) -> Network {
        let province_country: Vec<u16> = (0..10).map(|i| u16::from(i >= 5)).collect();
        let gateway_country = vec![0, 0, 1];
        let mut net = Network {
            province_country: province_country.clone(),
            gateway_country: gateway_country.clone(),
            gateway_mass: vec![0.3, 0.7, 1.0],
            ..Network::default()
        };
        for o in 0..10u32 {
            for d in 0..10u32 {
                if o != d && province_country[o as usize] == province_country[d as usize] {
                    net.domestic.push(rng.leg(o, d));
                }
            }
            for a in 0..3u32 {
                if province_country[o as usize] == gateway_country[a as usize] {
                    net.access.push(rng.leg(o, a));
                }
            }
        }
        for a in 0..3u32 {
            for b in 0..3u32 {
                if gateway_country[a as usize] != gateway_country[b as usize] {
                    net.crossings.push(rng.leg(a, b));
                }
            }
        }
        net
    }

    /// Access with every country that has a weight at shift 0, so values are unscaled.
    fn origin_access(k: &Kernel, g: usize, weight: &[f64]) -> Access {
        let mut shift = vec![f64::NEG_INFINITY; k.n_countries()];
        for (o, &w) in weight.iter().enumerate() {
            if w > 0.0 {
                shift[usize::from(k.province_country()[o])] = 0.0;
            }
        }
        let mut out = Access::default();
        k.origin_access_into(g, weight, &shift, &mut out);
        out
    }

    /// The entry of a leg, found by (row, col): entries keep leg order within a row.
    fn entry(csr: &Csr<Entry>, l: &Leg) -> Entry {
        *csr.row(l.from as usize)
            .iter()
            .find(|e| e.col == l.to)
            .unwrap()
    }

    fn crossing(c: &Crossings, l: &Leg) -> Crossing {
        c.row(l.from as usize)
            .map(|j| c.at(j))
            .find(|e| e.col == l.to)
            .unwrap()
    }

    /// The first crossing from gateway `a`.
    fn first(c: &Crossings, a: usize) -> Crossing {
        c.at(c.row(a).start)
    }

    fn two_provinces(cost: f64, hours: f64) -> Network {
        Network {
            province_country: vec![0, 0],
            domestic: vec![
                Leg {
                    from: 0,
                    to: 1,
                    cost_per_t: cost,
                    hours,
                },
                Leg {
                    from: 1,
                    to: 0,
                    cost_per_t: cost,
                    hours,
                },
            ],
            ..Network::default()
        }
    }

    #[test]
    #[should_panic(expected = "wedges cover 1 countries, network has 60001")]
    fn a_country_index_beyond_the_wedges_is_refused_without_crossings() {
        let p = TradeParams::default().bulk_off();
        let mut net = two_provinces(150.0, 48.0);
        assert!(net.crossings.is_empty());
        net.province_country = vec![60_000, 60_000];
        Kernel::build(&net, &W, &Wedges::none(1), &p);
    }

    #[test]
    #[should_panic(expected = "wedges cover 0 countries, network has 2")]
    fn wedges_with_no_country_count_are_refused() {
        let p = TradeParams::default().bulk_off();
        let mut net = two_provinces(150.0, 48.0);
        assert!(net.crossings.is_empty());
        net.province_country = vec![1, 1];
        Kernel::build(&net, &W, &Wedges::default(), &p);
    }

    #[test]
    fn leg_factor_matches_spec() {
        let p = TradeParams::default().bulk_off();
        let net = two_provinces(150.0, 48.0);
        let k = Kernel::build(&net, &W, &Wedges::none(1), &p);
        let e = k.good(4).domestic.row(0)[0];
        // 1 + 150 * 0.002 + 0.010 * 2 days
        assert!((e.inv_tau - 1.0 / 1.32).abs() < 1e-12);
        let want = f64::powf(1.32, -p.theta[4]);
        assert!((e.k - want).abs() <= want * 1e-12);
        assert_eq!(e.col, 1);
    }

    #[test]
    fn kernel_uses_theta_per_good() {
        let mut p = TradeParams::default().bulk_off();
        p.theta[0] = 2.0;
        p.theta[4] = 8.0;
        let net = world(&mut Rng(5));
        let mut wedges = Wedges::none(2);
        wedges.tariff.iter_mut().for_each(|t| *t = 0.2);
        let k = Kernel::build(&net, &W, &wedges, &p);
        assert_eq!((k.theta(0), k.theta(4)), (2.0, 8.0));
        for g in [0, 4] {
            let nu = 1.0 + p.border_nu_of(g);
            let gk = k.good(g);
            for (csr, legs) in [(&gk.domestic, &net.domestic), (&gk.access, &net.access)] {
                for l in legs {
                    let e = entry(csr, l);
                    let tau = leg_tau(&p, g, l);
                    assert_eq!((e.k, e.inv_tau), (libm::pow(tau, -p.theta[g]), 1.0 / tau));
                }
            }
            for l in &net.crossings {
                let e = crossing(&gk.crossings, l);
                let (loss, duty) = (leg_tau(&p, g, l) * nu, 1.0 + f64::from(0.2f32));
                let m = net.gateway_mass[l.from as usize] * net.gateway_mass[l.to as usize];
                assert_eq!(e.k, m * libm::pow(loss * duty, -p.theta[g]));
                assert_eq!((e.inv_loss, e.inv_duty), (1.0 / loss, 1.0 / duty));
            }
        }
        // same legs, the other theta: the factors differ
        let e = k.good(0).domestic.entries[0];
        assert_ne!(e.k, libm::pow(1.0 / e.inv_tau, -8.0));
    }

    /// ADR 0247: goods of a class with bulk legs take the bulk legs' cost and hours on every leg
    /// list; the other goods keep the base legs. Bulk legs equal to the base legs change nothing.
    #[test]
    fn bulk_legs_price_the_bulk_classes() {
        let p = bulk_params(0.5, 0.25);
        let base = world(&mut Rng(9));
        let mut rng = Rng(21);
        let redraw = |legs: &[Leg], rng: &mut Rng| -> Vec<Leg> {
            legs.iter().map(|l| rng.leg(l.from, l.to)).collect()
        };
        let mut classes = vec![false; crate::params::N_CLASSES];
        classes[3] = true;
        classes[4] = true;
        let net = Network {
            bulk: Some(BulkLegs {
                classes: classes.clone(),
                sea: 0.5,
                port: 0.25,
                domestic: redraw(&base.domestic, &mut rng),
                access: redraw(&base.access, &mut rng),
                crossings: redraw(&base.crossings, &mut rng),
            }),
            ..base.clone()
        };
        let bulk = net.bulk.as_ref().unwrap();
        let wedges = Wedges::none(2);
        let k = Kernel::build(&net, &W, &wedges, &p);
        for g in 0..TRADED {
            let on = p.theta_class[g] >= 3;
            let pick = |b: &Vec<Leg>, n: &Vec<Leg>| if on { b.clone() } else { n.clone() };
            let gk = k.good(g);
            for (csr, legs) in [
                (&gk.domestic, pick(&bulk.domestic, &net.domestic)),
                (&gk.access, pick(&bulk.access, &net.access)),
            ] {
                for l in &legs {
                    let tau = leg_tau(&p, g, l);
                    assert_eq!(entry(csr, l).inv_tau, 1.0 / tau, "good {g}");
                }
            }
            let nu = 1.0 + p.border_nu_of(g);
            for l in &pick(&bulk.crossings, &net.crossings) {
                let e = crossing(&gk.crossings, l);
                assert_eq!(e.inv_loss, 1.0 / (leg_tau(&p, g, l) * nu), "good {g}");
                let lag = (l.hours / HOURS_PER_MONTH).round().min(MAX_LAG) as u8;
                assert_eq!(e.lag, lag, "good {g}");
            }
        }
        let same = Network {
            bulk: Some(BulkLegs {
                classes,
                sea: 0.5,
                port: 0.25,
                domestic: base.domestic.clone(),
                access: base.access.clone(),
                crossings: base.crossings.clone(),
            }),
            ..base.clone()
        };
        let (a, b) = (
            Kernel::build(&base, &W, &wedges, &TradeParams::default().bulk_off()),
            Kernel::build(&same, &W, &wedges, &p),
        );
        for g in 0..TRADED {
            assert_eq!(a.good(g).crossings, b.good(g).crossings);
            assert_eq!(a.good(g).domestic.entries, b.good(g).domestic.entries);
            assert_eq!(a.good(g).access.entries, b.good(g).access.entries);
        }
    }

    /// Good legs (ADR 0279) for `net`: good g on set g % 2, each set's legs redrawn.
    fn good_legs(net: &Network, p: &TradeParams, rng: &mut Rng) -> GoodLegs {
        let mut redraw =
            |legs: &[Leg]| -> Vec<Leg> { legs.iter().map(|l| rng.leg(l.from, l.to)).collect() };
        let sets = (0..2)
            .map(|_| LegSet {
                domestic: redraw(&net.domestic),
                access: redraw(&net.access),
                crossings: redraw(&net.crossings),
            })
            .collect();
        GoodLegs {
            set: (0..TRADED).map(|g| (g % 2) as u8).collect(),
            kappa: (0..TRADED)
                .map(|g| crate::network::kappa(W[g], p.time_cost[g]))
                .collect(),
            sets,
        }
    }

    #[test]
    fn good_legs_price_each_good_on_its_set() {
        let p = TradeParams::default();
        let base = world(&mut Rng(9));
        let mut classes = vec![false; crate::params::N_CLASSES];
        classes[3] = true;
        classes[4] = true;
        let net = Network {
            bulk: Some(BulkLegs {
                classes,
                sea: p.bulk_sea[3],
                port: p.bulk_port[3],
                domestic: base.domestic.clone(),
                access: base.access.clone(),
                crossings: base.crossings.clone(),
            }),
            good_legs: Some(good_legs(&base, &p, &mut Rng(33))),
            ..base.clone()
        };
        let gl = net.good_legs.as_ref().unwrap();
        let k = Kernel::build(&net, &W, &Wedges::none(2), &p);
        for g in 0..TRADED {
            let (s, gk) = (&gl.sets[g % 2], k.good(g));
            for (csr, legs) in [(&gk.domestic, &s.domestic), (&gk.access, &s.access)] {
                for l in legs {
                    assert_eq!(entry(csr, l).inv_tau, 1.0 / leg_tau(&p, g, l), "good {g}");
                }
            }
            let nu = 1.0 + p.border_nu_of(g);
            for l in &s.crossings {
                let e = crossing(&gk.crossings, l);
                assert_eq!(e.inv_loss, 1.0 / (leg_tau(&p, g, l) * nu), "good {g}");
                let lag = (l.hours / HOURS_PER_MONTH).round().min(MAX_LAG) as u8;
                assert_eq!(e.lag, lag, "good {g}");
            }
        }
    }

    #[test]
    #[should_panic(expected = "kappa")]
    fn good_legs_must_match_the_time_costs() {
        let mut p = TradeParams::default().bulk_off();
        let base = world(&mut Rng(9));
        let net = Network {
            good_legs: Some(good_legs(&base, &p, &mut Rng(33))),
            ..base
        };
        p.time_cost[4] *= 2.0;
        Kernel::build(&net, &W, &Wedges::none(2), &p);
    }

    #[test]
    #[should_panic(expected = "good leg set 1, crossing leg")]
    fn good_legs_must_match_the_base_legs() {
        let p = TradeParams::default().bulk_off();
        let base = world(&mut Rng(9));
        let mut gl = good_legs(&base, &p, &mut Rng(33));
        gl.sets[1].crossings.swap(0, 1);
        let net = Network {
            good_legs: Some(gl),
            ..base
        };
        Kernel::build(&net, &W, &Wedges::none(2), &p);
    }

    #[test]
    #[should_panic(expected = "bulk crossing leg")]
    fn bulk_legs_must_match_the_base_legs() {
        let base = world(&mut Rng(9));
        let mut crossings = base.crossings.clone();
        crossings.swap(0, 1);
        let net = Network {
            bulk: Some(BulkLegs {
                classes: vec![false, false, false, true, true],
                sea: 0.5,
                port: 0.25,
                domestic: base.domestic.clone(),
                access: base.access.clone(),
                crossings,
            }),
            ..base
        };
        Kernel::build(&net, &W, &Wedges::none(2), &bulk_params(0.5, 0.25));
    }

    fn bulk_network(sea: f64, port: f64) -> Network {
        let base = world(&mut Rng(9));
        Network {
            bulk: Some(BulkLegs {
                classes: vec![false, false, false, true, true],
                sea,
                port,
                domestic: base.domestic.clone(),
                access: base.access.clone(),
                crossings: base.crossings.clone(),
            }),
            ..base
        }
    }

    fn bulk_params(sea: f64, port: f64) -> TradeParams {
        TradeParams {
            bulk_sea: vec![1.0, 1.0, 1.0, sea, sea],
            bulk_port: vec![1.0, 1.0, 1.0, port, port],
            ..TradeParams::default().bulk_off()
        }
    }

    /// ADR 0247: P154 and P155 reach the kernel only through `Network::bulk`, so a run whose
    /// multipliers differ from the ones the network was built with is refused.
    #[test]
    fn bulk_rate_must_match_the_network() {
        let (net, wedges) = (bulk_network(0.5, 0.25), Wedges::none(2));
        Kernel::build(&net, &W, &wedges, &bulk_params(0.5, 0.25));
        let refused = |net: &Network, p: &TradeParams| {
            std::panic::catch_unwind(|| Kernel::build(net, &W, &wedges, p)).is_err()
        };
        assert!(refused(&net, &TradeParams::default().bulk_off()));
        assert!(refused(&net, &bulk_params(0.5, 0.5)));
        assert!(refused(&world(&mut Rng(9)), &bulk_params(0.5, 0.25)));
    }

    /// ADRs 0092, 0276: each good's crossings carry its own border friction, so goods of one
    /// theta class may differ.
    #[test]
    fn border_nu_follows_the_good() {
        let p = TradeParams {
            border_nu: vec![0.1, 0.25, 0.5, 2.0, 0.75, 1.5, 0.05, 0.3, 0.3, 0.3],
            ..TradeParams::default().bulk_off()
        };
        let net = world(&mut Rng(9));
        let k = Kernel::build(&net, &W, &Wedges::none(2), &p);
        for g in 0..TRADED {
            let nu = 1.0 + p.border_nu[g];
            for l in &net.crossings {
                let e = crossing(&k.good(g).crossings, l);
                let loss = leg_tau(&p, g, l) * nu;
                let m = net.gateway_mass[l.from as usize] * net.gateway_mass[l.to as usize];
                assert_eq!(e.inv_loss, 1.0 / loss, "good {g}");
                assert_eq!(e.k, m * libm::pow(loss, -p.theta[g]), "good {g}");
            }
        }
    }

    /// ADR 0272: the dark distance cost multiplies each crossing's loss by
    /// `exp(epsilon / theta_g ln_rel)`, theta_g the kernel's (P01 times P150), so every class's
    /// trade elasticity to it is epsilon at any theta scale (#1151); epsilon 0 is the network
    /// without it, bit for bit.
    #[test]
    fn pair_distance_scales_crossings_by_epsilon_over_theta() {
        for scale in [1.0, 1.4] {
            pair_distance_at_theta_scale(scale);
        }
    }

    fn pair_distance_at_theta_scale(scale: f64) {
        let p = TradeParams {
            theta_scale: scale,
            ..TradeParams::default().bulk_off()
        };
        let base = world(&mut Rng(9));
        let wedges = Wedges::none(2);
        let off = Kernel::build(&base, &W, &wedges, &p);
        let with = |epsilon: f64| Network {
            pair_distance: Some(PairDistance {
                epsilon,
                ln_rel: (0..crate::params::N_CLASSES)
                    .map(|c| vec![0.0, 0.7 + 0.1 * c as f64, 0.7 + 0.1 * c as f64, 0.0])
                    .collect(),
            }),
            ..base.clone()
        };
        let zero = Kernel::build(&with(0.0), &W, &wedges, &p);
        let on = Kernel::build(&with(0.35), &W, &wedges, &p);
        for g in 0..TRADED {
            for l in &base.crossings {
                let (e0, e1) = (
                    crossing(&off.good(g).crossings, l),
                    crossing(&on.good(g).crossings, l),
                );
                assert_eq!(crossing(&zero.good(g).crossings, l), e0, "good {g}");
                let c = usize::from(p.theta_class[g]);
                let ln_rel = 0.7 + 0.1 * c as f64;
                let d = libm::exp(0.35 / (p.theta[g] * scale) * ln_rel);
                assert!(
                    (e1.inv_loss / (e0.inv_loss / d) - 1.0).abs() < 1e-14,
                    "good {g} scale {scale}"
                );
                // the path weight moves by exp(-epsilon ln_rel), the elasticity epsilon
                assert!(
                    (e1.k / e0.k / libm::exp(-0.35 * ln_rel) - 1.0).abs() < 1e-12,
                    "good {g} scale {scale}"
                );
            }
        }
    }

    #[test]
    fn theta_scale_multiplies_every_class() {
        let net = world(&mut Rng(9));
        let mut wedges = Wedges::none(2);
        wedges.tariff.iter_mut().for_each(|t| *t = 0.1);
        let scaled = TradeParams {
            theta_scale: 1.4,
            ..TradeParams::default().bulk_off()
        };
        let mut multiplied = TradeParams::default().bulk_off();
        multiplied.theta.iter_mut().for_each(|t| *t *= 1.4);
        let (a, b) = (
            Kernel::build(&net, &W, &wedges, &scaled),
            Kernel::build(&net, &W, &wedges, &multiplied),
        );
        for g in 0..TRADED {
            assert_eq!(a.theta(g).to_bits(), b.theta(g).to_bits(), "good {g}");
            let (ga, gb) = (a.good(g), b.good(g));
            assert_eq!(ga.domestic.entries, gb.domestic.entries, "good {g}");
            assert_eq!(ga.access.entries, gb.access.entries, "good {g}");
            assert_eq!(ga.crossings, gb.crossings, "good {g}");
        }
        assert_ne!(
            a.good(0).domestic.entries,
            Kernel::build(&net, &W, &wedges, &TradeParams::default().bulk_off())
                .good(0)
                .domestic
                .entries
        );
    }

    #[test]
    fn local_goods_have_no_kernel() {
        let k = Kernel::build(
            &two_provinces(1.0, 1.0),
            &W,
            &Wedges::none(1),
            &TradeParams::default().bulk_off(),
        );
        assert!((0..N_GOODS).all(|g| k.try_good(g).is_some() == (g < 7)));
    }

    #[test]
    fn crossing_includes_border_and_tariff() {
        let p = TradeParams::default().bulk_off();
        let net = Network {
            province_country: vec![0, 1],
            gateway_country: vec![0, 1],
            gateway_mass: vec![1.0, 1.0],
            access: vec![
                Leg {
                    from: 0,
                    to: 0,
                    cost_per_t: 10.0,
                    hours: 5.0,
                },
                Leg {
                    from: 1,
                    to: 1,
                    cost_per_t: 10.0,
                    hours: 5.0,
                },
            ],
            crossings: vec![
                Leg {
                    from: 0,
                    to: 1,
                    cost_per_t: 100.0,
                    hours: 1500.0,
                },
                Leg {
                    from: 1,
                    to: 0,
                    cost_per_t: 100.0,
                    hours: 5000.0,
                },
            ],
            ..Network::default()
        };
        // country 1 imports from 0 at 10% (primary) and 25% (manufactured); country 0
        // imports from 1 at 40% on primary only
        let mut wedges = Wedges::none(2);
        let at =
            |importer: usize, exporter: usize, group: usize| (importer * 2 + exporter) * 2 + group;
        wedges.tariff[at(1, 0, 0)] = 0.10;
        wedges.tariff[at(1, 0, 1)] = 0.25;
        wedges.tariff[at(0, 1, 0)] = 0.40;
        let k = Kernel::build(&net, &W, &wedges, &p);

        // 0 -> 1, good 4 (manufactured, group 1): lag round(1500 / 730) = 2
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-12 * b.abs();
        let e = first(&k.good(4).crossings, 0);
        let tau = 1.0 + 100.0 * W[4] + p.time_cost[4] * 1500.0 / 24.0;
        assert!(close(e.inv_loss, 1.0 / (tau * 1.3)));
        assert!(close(e.inv_duty, 1.0 / (1.0 + f64::from(0.25f32))));
        assert_eq!(e.lag, 2);
        assert!(close(
            e.k,
            f64::powf(tau * 1.3 * (1.0 + f64::from(0.25f32)), -p.theta[4])
        ));

        // an NTB on 0 -> 1 manufactured multiplies the loss and leaves the duty alone
        let mut with_ntb = wedges.clone();
        with_ntb.ntb = vec![1.0; wedges.tariff.len()];
        with_ntb.ntb[at(1, 0, 1)] = 1.5;
        let n = first(&Kernel::build(&net, &W, &with_ntb, &p).good(4).crossings, 0);
        assert!(close(n.inv_loss, 1.0 / (tau * 1.3 * 1.5)));
        assert_eq!(n.inv_duty, e.inv_duty);
        assert_eq!(
            e.inv_tariff, e.inv_duty,
            "no export tax: the duty is the tariff"
        );

        // an export tax of country 0 on 0 -> 1 manufactured stacks on the tariff as
        // (1 + t)(1 + x) and leaves the loss alone (ADR 0908); a subsidy lowers the duty
        for x in [0.2f32, -0.2] {
            let mut taxed = wedges.clone();
            taxed.export_tax = vec![0.0; wedges.tariff.len()];
            taxed.export_tax[at(1, 0, 1)] = x;
            let kt = Kernel::build(&net, &W, &taxed, &p);
            let t = first(&kt.good(4).crossings, 0);
            let duty = (1.0 + f64::from(0.25f32)) * (1.0 + f64::from(x));
            assert!(close(t.inv_duty, 1.0 / duty));
            assert_eq!(t.inv_tariff, e.inv_tariff);
            assert_eq!(t.inv_loss, e.inv_loss);
            assert!(close(t.k, f64::powf(tau * 1.3 * duty, -p.theta[4])));
            // other pairs and groups are untouched
            assert_eq!(
                first(&kt.good(0).crossings, 0),
                first(&k.good(0).crossings, 0)
            );
            assert_eq!(
                first(&kt.good(4).crossings, 1),
                first(&k.good(4).crossings, 1)
            );
        }
        // an export-tax table of zeros builds the kernel without one, bit for bit
        let mut zeros = wedges.clone();
        zeros.export_tax = vec![0.0; wedges.tariff.len()];
        let kz = Kernel::build(&net, &W, &zeros, &p);
        for g in [0, 4] {
            assert_eq!(kz.good(g).crossings, k.good(g).crossings);
        }

        // same leg, good 0 (primary, group 0)
        let e = first(&k.good(0).crossings, 0);
        assert!(close(e.inv_duty, 1.0 / (1.0 + f64::from(0.10f32))));
        let tau = 1.0 + 100.0 * W[0] + p.time_cost[0] * 1500.0 / 24.0;
        assert!(close(
            e.k,
            f64::powf(tau * 1.3 * (1.0 + f64::from(0.10f32)), -p.theta[0])
        ));

        // 1 -> 0, good 0: lag round(5000 / 730) = 7 capped at 3; importer is country 0
        let e = first(&k.good(0).crossings, 1);
        assert_eq!(e.lag, 3);
        assert!(close(e.inv_duty, 1.0 / (1.0 + f64::from(0.40f32))));
        // good 4 in the same direction carries no tariff
        assert_eq!(first(&k.good(4).crossings, 1).inv_duty, 1.0);
        assert_eq!(Goods::p2().tariff_group(4), 1);

        // forced lags change nothing but the lags
        let mut forced = k.clone();
        forced.set_crossing_lags(0);
        for g in 0..7 {
            let (a, b) = (&k.good(g).crossings, &forced.good(g).crossings);
            for (x, y) in a.iter().zip(b.iter()) {
                assert_eq!((y.lag, Crossing { lag: x.lag, ..y }), (0, x));
            }
        }
    }

    #[test]
    fn kernel_uses_route_taus_when_present() {
        let p = TradeParams::default().bulk_off();
        let mut net = world(&mut Rng(11));
        let least = Kernel::build(&net, &W, &Wedges::none(2), &p);
        // per-good factors unrelated to the least-cost legs; hours give lags 0 to 3
        let taus = |n: usize, base: f64| -> Rows<f64> {
            Rows::from_rows(
                N_GOODS,
                (0..n).map(|i| {
                    (0..N_GOODS)
                        .map(|g| base + 0.01 * i as f64 + 0.1 * g as f64)
                        .collect::<Vec<_>>()
                }),
            )
        };
        let hours = |n: usize| -> Rows<f64> {
            Rows::from_rows(
                N_GOODS,
                (0..n).map(|i| {
                    (0..N_GOODS)
                        .map(|g| 730.0 * ((i + g) % 4) as f64)
                        .collect::<Vec<_>>()
                }),
            )
        };
        let (nd, na, nc) = (net.domestic.len(), net.access.len(), net.crossings.len());
        let rt = LegTaus {
            domestic: taus(nd, 1.1),
            access: taus(na, 1.2),
            crossings: taus(nc, 1.3),
            domestic_hours: hours(nd),
            access_hours: hours(na),
            crossing_hours: hours(nc),
        };
        net.route_taus = Some(rt.clone());
        let k = Kernel::build(&net, &W, &Wedges::none(2), &p);
        for g in 0..7 {
            let nu = 1.0 + p.border_nu_of(g);
            let gk = k.good(g);
            for (i, l) in net.domestic.iter().enumerate() {
                let e = entry(&gk.domestic, l);
                assert_eq!(e.inv_tau, 1.0 / rt.domestic[i][g]);
                assert_eq!(e.k, libm::pow(rt.domestic[i][g], -p.theta[g]));
            }
            for (i, l) in net.access.iter().enumerate() {
                let e = entry(&gk.access, l);
                assert_eq!(e.inv_tau, 1.0 / rt.access[i][g]);
            }
            for (i, l) in net.crossings.iter().enumerate() {
                let e = crossing(&gk.crossings, l);
                let loss = rt.crossings[i][g] * nu;
                let m = net.gateway_mass[l.from as usize] * net.gateway_mass[l.to as usize];
                assert_eq!(e.inv_loss, 1.0 / loss);
                assert_eq!(e.k, m * libm::pow(loss * 1.0, -p.theta[g]));
                let lag = (rt.crossing_hours[i][g] / 730.0).round().min(3.0) as u8;
                assert_eq!(e.lag, lag);
            }
            // the least-cost kernel differs: the route taus were used
            assert_ne!(
                least.good(g).domestic.entries[0].inv_tau,
                gk.domestic.entries[0].inv_tau
            );
        }
        let lags: Vec<u8> = k.good(0).crossings.lag().to_vec();
        assert!(lags.contains(&0) && lags.contains(&3), "{lags:?}");
    }

    #[test]
    #[should_panic(expected = "route tau")]
    fn route_taus_below_one_are_rejected() {
        let mut net = two_provinces(10.0, 10.0);
        net.route_taus = Some(LegTaus {
            domestic: Rows::filled(2, N_GOODS, 0.9),
            domestic_hours: Rows::filled(2, N_GOODS, 1.0),
            ..LegTaus::default()
        });
        Kernel::build(
            &net,
            &W,
            &Wedges::none(1),
            &TradeParams::default().bulk_off(),
        );
    }

    #[test]
    fn home_kernel_is_one() {
        let p = TradeParams::default().bulk_off();
        let net = world(&mut Rng(7));
        let k = Kernel::build(&net, &W, &Wedges::none(2), &p);
        for g in 0..7 {
            // no stored entry is a home entry
            let dom = &k.good(g).domestic;
            for o in 0..10 {
                assert!(dom.row(o).iter().all(|e| e.col as usize != o));
            }
            // only the destination's own weight reaches it at home: Phi_d = w_d exactly
            for d in 0..10 {
                let mut w = vec![0.0; 10];
                w[d] = 2.5;
                let acc = origin_access(&k, g, &w);
                assert_eq!((acc.home[d], acc.abroad[d]), (2.5, 0.0));
            }
        }
    }

    #[test]
    fn phi_matches_dense_kernel() {
        let p = TradeParams::default().bulk_off();
        let mut rng = Rng(0x9e3779b97f4a7c15);
        let net = world(&mut rng);
        let mut wedges = Wedges::none(2);
        for t in &mut wedges.tariff {
            *t = (0.3 * rng.next()) as f32;
        }
        let kernel = Kernel::build(&net, &W, &wedges, &p);

        for g in [0usize, 3, 4, 6] {
            let nu = 1.0 + p.border_nu_of(g);
            let pt: Vec<f64> = (0..10)
                .map(|d| if d == 8 { 0.0 } else { 0.2 + 3.0 * rng.next() })
                .collect();

            // dense K_od by explicit enumeration of gateway routes
            let dense: Vec<Vec<f64>> = (0..10usize)
                .map(|o| {
                    (0..10usize)
                        .map(|d| {
                            if o == d {
                                1.0
                            } else if net.province_country[o] == net.province_country[d] {
                                let leg = net
                                    .domestic
                                    .iter()
                                    .find(|l| (l.from, l.to) == (o as u32, d as u32));
                                leg_k(&p, g, leg.unwrap(), 1.0)
                            } else {
                                let mut s = 0.0;
                                for a in 0..3usize {
                                    for b in 0..3usize {
                                        let ca = net.gateway_country[a] as usize;
                                        let cb = net.gateway_country[b] as usize;
                                        if ca != net.province_country[o] as usize
                                            || cb != net.province_country[d] as usize
                                        {
                                            continue;
                                        }
                                        let oa = net
                                            .access
                                            .iter()
                                            .find(|l| (l.from, l.to) == (o as u32, a as u32))
                                            .unwrap();
                                        let ab = net
                                            .crossings
                                            .iter()
                                            .find(|l| (l.from, l.to) == (a as u32, b as u32))
                                            .unwrap();
                                        let bd = net
                                            .access
                                            .iter()
                                            .find(|l| (l.from, l.to) == (d as u32, b as u32))
                                            .unwrap();
                                        let t = f64::from(wedges.rate(
                                            cb,
                                            ca,
                                            Goods::p2().tariff_group(g),
                                        ));
                                        let m = net.gateway_mass[a] * net.gateway_mass[b];
                                        s += leg_k(&p, g, oa, 1.0)
                                            * m
                                            * leg_k(&p, g, ab, nu * (1.0 + t))
                                            * leg_k(&p, g, bd, 1.0);
                                    }
                                }
                                s
                            }
                        })
                        .collect()
                })
                .collect();

            // weights relative to each country's own scale, the scales far apart for some
            // goods: the kernel's log access is that of the dense access
            for shift in [[0.0, 0.0], [-250.0, 0.0], [0.0, -250.0]] {
                let mut acc = Access::default();
                kernel.origin_access_into(g, &pt, &shift, &mut acc);
                assert_eq!((acc.home.len(), acc.abroad.len()), (10, 10));
                assert_eq!(acc.v.len(), 3);
                assert_eq!(acc.u.len(), 3);
                // each country measures what it imports in its supplier's scale
                assert_eq!(acc.dest_shift, [shift[1], shift[0]]);
                let country = &net.province_country;
                for (d, &cd) in country.iter().enumerate() {
                    let want: f64 = (0..10)
                        .map(|o| dense[o][d] * pt[o] * f64::exp(shift[usize::from(country[o])]))
                        .sum();
                    let got = f64::exp(acc.ln_phi(d, usize::from(cd)));
                    let rel = (got - want).abs() / want;
                    assert!(rel < 1e-12, "g {g} d {d}: {got} vs {want}");
                }
            }
        }
    }

    #[test]
    fn kernel_round_trip_at_extreme_tau() {
        // tau 1e4 at theta 64.85: tau^-theta is about 4e-260, below f32 and far below what an
        // f32 ln K resolves to 1e-7 (1.5e-5)
        let p = TradeParams {
            theta: vec![64.85; N_GOODS],
            ..TradeParams::default().bulk_off()
        };
        let mut net = world(&mut Rng(3));
        let taus = |n: usize| Rows::filled(n, N_GOODS, 1e4);
        net.route_taus = Some(LegTaus {
            domestic: taus(net.domestic.len()),
            access: taus(net.access.len()),
            crossings: taus(net.crossings.len()),
            domestic_hours: taus(net.domestic.len()),
            access_hours: taus(net.access.len()),
            crossing_hours: taus(net.crossings.len()),
        });
        let k = Kernel::build(&net, &W, &Wedges::none(2), &p);
        let want = libm::pow(1e4, -64.85);
        assert!(want > 0.0 && want < 1e-259);
        for g in 0..7 {
            let gk = k.good(g);
            for e in gk.domestic.entries.iter().chain(&gk.access.entries) {
                assert!(libm::log(e.k).is_finite());
                assert!((e.k - want).abs() <= 1e-7 * want, "{} vs {want}", e.k);
                assert_eq!(e.inv_tau, 1e-4);
            }
            let want = libm::pow(1e4 * (1.0 + p.border_nu_of(g)), -64.85);
            for a in 0..3 {
                for e in gk.crossings.row(a).map(|j| gk.crossings.at(j)) {
                    let m = net.gateway_mass[a] * net.gateway_mass[e.col as usize];
                    assert!(libm::log(e.k).is_finite());
                    assert!((e.k - m * want).abs() <= 1e-7 * m * want);
                }
            }
        }
    }

    #[test]
    fn closed_crossings_carry_nothing_across_far_scales() {
        // no route from country 0 into country 1, whose best origin is e^800 dearer: its access
        // stays in its own scale, and the closed crossings add nothing, not 0 times infinity
        let mut net = world(&mut Rng(9));
        let n = |legs: &Vec<Leg>| legs.len();
        let closed = Rows::from_rows(
            N_GOODS,
            net.crossings.iter().map(|l| {
                [if net.gateway_country[l.from as usize] == 0 {
                    f64::INFINITY
                } else {
                    1.5
                }; N_GOODS]
            }),
        );
        net.route_taus = Some(LegTaus {
            domestic: Rows::filled(n(&net.domestic), N_GOODS, 1.2),
            access: Rows::filled(n(&net.access), N_GOODS, 1.1),
            crossings: closed,
            domestic_hours: Rows::filled(n(&net.domestic), N_GOODS, 0.0),
            access_hours: Rows::filled(n(&net.access), N_GOODS, 0.0),
            crossing_hours: Rows::filled(n(&net.crossings), N_GOODS, 0.0),
        });
        let k = Kernel::build(
            &net,
            &W,
            &Wedges::none(2),
            &TradeParams::default().bulk_off(),
        );
        let mut acc = Access::default();
        k.origin_access_into(0, &[1.0; 10], &[0.0, -800.0], &mut acc);
        // country 0 imports from country 1 in country 1's scale; nothing reaches country 1
        assert_eq!(acc.dest_shift, [-800.0, 0.0]);
        assert!(acc.abroad[5..].iter().all(|&a| a == 0.0));
        for d in 0..10 {
            let ln_phi = acc.ln_phi(d, usize::from(net.province_country[d]));
            assert!(ln_phi.is_finite() && ln_phi >= if d < 5 { 0.0 } else { -800.0 });
        }
    }

    #[test]
    #[should_panic(expected = "gateway masses of country 0 sum to")]
    fn gateway_masses_must_sum_to_one_per_country() {
        let mut net = world(&mut Rng(2));
        assert_eq!(equal_gateway_mass(&net.gateway_country), [0.5, 0.5, 1.0]);
        net.gateway_mass = vec![0.5, 0.6, 1.0];
        Kernel::build(
            &net,
            &W,
            &Wedges::none(2),
            &TradeParams::default().bulk_off(),
        );
    }
}
