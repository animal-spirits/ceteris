//! Trade flows by country pair over the last 12 ticks, recorded at T2b for the run export.
//! Not state: a restored world starts with an empty window, like the rest of `Scratch`.
//!
//! Units are origin units at dispatch, before any iceberg or border loss; value is what the
//! origin receives, its price times those units (the buyer's payment net of tariff). A
//! shipment between two provinces of one country is a domestic pair (exporter = importer);
//! international value and units are the crossing columns of `Sourced`, attributed to the
//! countries of the two gateways of the crossing. Home purchases are valued at the
//! province's own price. A province's absorption is everything it buys, at origin prices: home
//! purchases, domestic pairs and imports, its payment net of tariff.
//!
//! Where the network has sea paths, the window also sums the tonne-km on each sea zone (ADR
//! 0654, RFC 0524): a leg's units times the good's tonnes per unit, times the kilometres of the
//! leg's sea and canal edges in that zone, over the crossings and the domestic legs. A domestic
//! leg's units are its value at the origin's price, as for its pair above.

use ceteris_core::real::Real;
use ceteris_trade::{Kernel, SeaPaths, Sourced};
use rayon::prelude::*;

/// Ticks averaged by the export.
pub const WINDOW: usize = 12;

/// Domestic legs whose tonnes one task sums.
const LEGS: usize = 1 << 12;

/// The flows of one traded good in one tick.
#[derive(Clone, Debug)]
pub struct GoodFlows {
    n_countries: usize,
    /// `[exporter * n_countries + importer]`.
    pub(crate) pair_value: Vec<f64>,
    pair_units: Vec<f64>,
    /// Home purchases, bought in the origin province, per province.
    home_value: Vec<f64>,
    home_units: Vec<f64>,
    /// Absorption, per province.
    absorption: Vec<f64>,
}

impl GoodFlows {
    fn new(n_countries: usize, n_provinces: usize) -> Self {
        let pairs = n_countries * n_countries;
        Self {
            n_countries,
            pair_value: vec![0.0; pairs],
            pair_units: vec![0.0; pairs],
            home_value: vec![0.0; n_provinces],
            home_units: vec![0.0; n_provinces],
            absorption: vec![0.0; n_provinces],
        }
    }

    fn clear(&mut self) {
        for v in [
            &mut self.pair_value,
            &mut self.pair_units,
            &mut self.home_value,
            &mut self.home_units,
            &mut self.absorption,
        ] {
            v.fill(0.0);
        }
    }

    /// Adds the flows of traded good `g` dispatched this tick. `price` is per province, as
    /// given to `dispatch`; `province_country` and `gateway_country` come from the network.
    pub fn record<T: Real>(
        &mut self,
        kernel: &Kernel,
        province_country: &[u16],
        gateway_country: &[u16],
        g: usize,
        price: &[T],
        r: &Sourced<T>,
    ) {
        let nc = self.n_countries;
        if nc == 0 {
            return;
        }
        let gk = kernel.good(g);
        let pair = |ex: u16, im: u16| usize::from(ex) * nc + usize::from(im);

        for o in 0..kernel.n_provinces() {
            let home = r.home[o][0] + r.home[o][1];
            self.home_value[o] += (price[o] * home).value();
            self.home_units[o] += home.value();
            self.absorption[o] += (r.paid[o] - r.tariff[o]).value();
            let at = pair(province_country[o], province_country[o]);
            let legs = gk.domestic.offsets[o] as usize..gk.domestic.offsets[o + 1] as usize;
            let (mut value, mut units) = (self.pair_value[at], self.pair_units[at]);
            for &sent in &r.domestic_value[legs] {
                value += sent.value();
                units += (sent / price[o]).value();
            }
            (self.pair_value[at], self.pair_units[at]) = (value, units);
        }
        for (a, &ex) in gateway_country.iter().enumerate() {
            let (row, to) = (gk.crossings.row(a), pair(ex, 0));
            let (value, units) = (&mut self.pair_value[to..], &mut self.pair_units[to..]);
            let sent = r.crossing_value[row.clone()]
                .iter()
                .zip(&r.crossing_units[row.clone()]);
            for (&im, (v, u)) in gk.crossings.country()[row].iter().zip(sent) {
                value[usize::from(im)] += v.value();
                units[usize::from(im)] += u.value();
            }
        }
    }
}

/// Means over the recorded ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct MeanFlows {
    /// `[(exporter * n_countries + importer) * n_goods + g]`.
    pub pair_value: Vec<f64>,
    pub pair_units: Vec<f64>,
    /// Home purchases, `[province * n_goods + g]`.
    pub home_value: Vec<f64>,
    pub home_units: Vec<f64>,
    /// Absorption, `[province * n_goods + g]`.
    pub absorption: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct FlowWindow {
    n_countries: usize,
    n_provinces: usize,
    n_goods: usize,
    /// Per tick, the flows of each traded good.
    slots: Vec<Vec<GoodFlows>>,
    /// Per tick, the tonne-km per sea zone; empty while nothing is recorded on sea paths.
    sea: Vec<Vec<f64>>,
    /// Each crossing's and each domestic leg's tonnes in the tick, summed over goods: room for
    /// [`Self::record_sea`].
    tonnes: [Vec<f64>; 2],
    /// Slot of the current tick.
    head: usize,
    ticks: usize,
}

impl FlowWindow {
    /// A window for `n_goods` goods of which the first `n_traded` are traded.
    pub fn new(n_countries: usize, n_provinces: usize, n_goods: usize, n_traded: usize) -> Self {
        let slot = vec![GoodFlows::new(n_countries, n_provinces); n_traded];
        Self {
            n_countries,
            n_provinces,
            n_goods,
            slots: vec![slot; WINDOW],
            sea: vec![Vec::new(); WINDOW],
            tonnes: [Vec::new(), Vec::new()],
            head: WINDOW - 1,
            ticks: 0,
        }
    }

    /// Ticks recorded, at most [`WINDOW`].
    pub fn ticks(&self) -> usize {
        self.ticks
    }

    /// Starts a tick: the oldest slot is cleared and becomes the current one.
    pub fn advance(&mut self) {
        self.head = (self.head + 1) % WINDOW;
        self.slots[self.head].iter_mut().for_each(GoodFlows::clear);
        self.sea[self.head].clear();
        self.ticks = (self.ticks + 1).min(WINDOW);
    }

    /// The flows of this tick, one entry per traded good, to record into
    /// ([`GoodFlows::record`]).
    pub fn current(&mut self) -> &mut [GoodFlows] {
        &mut self.slots[self.head]
    }

    /// Adds the flows of traded good `g` dispatched this tick ([`GoodFlows::record`]).
    pub fn record<T: Real>(
        &mut self,
        kernel: &Kernel,
        province_country: &[u16],
        gateway_country: &[u16],
        g: usize,
        price: &[T],
        r: &Sourced<T>,
    ) {
        self.current()[g].record(kernel, province_country, gateway_country, g, price, r);
    }

    /// Records this tick's tonne-km per sea zone (ADR 0654, RFC 0524) from every traded good's
    /// dispatch: `on_bulk[g]` says whether traded good g's legs are the bulk ones, whose zones
    /// are `paths.bulk`, `weight[g]` is its tonnes per unit and `price[g]` the province prices
    /// it was dispatched at. A leg's tonnes are summed over goods in order, those with an edge at sea alone, then each zone's over
    /// its crossings and then its domestic legs in order, one task per leg and per zone. The
    /// legs are the kernel's entries in order, which the kernel checks.
    pub fn record_sea<T: Real + Sync>(
        &mut self,
        kernel: &Kernel,
        paths: &SeaPaths,
        on_bulk: &[bool],
        weight: &[f64],
        price: &[&[T]],
        sourced: &[Sourced<T>],
    ) {
        if self.n_countries == 0 {
            return;
        }
        let sea = &mut self.sea[self.head];
        sea.clear();
        sea.resize(paths.base.zones(), 0.0);
        for (bulk, legs) in [(false, Some(&paths.base)), (true, paths.bulk.as_ref())] {
            let Some(legs) = legs else { continue };
            let goods: Vec<usize> = (0..sourced.len()).filter(|&g| on_bulk[g] == bulk).collect();
            let Some(&first) = goods.first() else {
                continue;
            };
            for &g in &goods {
                assert_eq!(
                    sourced[g].crossing_units.len(),
                    legs.crossings.legs as usize,
                    "good {g}: sea paths"
                );
                assert_eq!(
                    sourced[g].domestic_value.len(),
                    legs.domestic.legs as usize,
                    "good {g}: domestic sea paths"
                );
            }
            let [crossing_t, domestic_t] = &mut self.tonnes;
            crossing_t.clear();
            (crossing_t.par_extend(legs.crossings.at_sea.par_iter().map(|&i| {
                goods.iter().fold(0.0, |t, &g| {
                    t + sourced[g].crossing_units[i as usize].value() * weight[g]
                })
            })));
            // the goods of one leg set share its domestic legs, so one good's rows give each
            // leg's origin
            let offsets = &kernel.good(first).domestic.offsets;
            domestic_t.clear();
            domestic_t.resize(legs.domestic.at_sea.len(), 0.0);
            let chunks =
                (domestic_t.par_chunks_mut(LEGS)).zip(legs.domestic.at_sea.par_chunks(LEGS));
            chunks.for_each(|(tonnes, at)| {
                let mut o = offsets.partition_point(|&first| first <= at[0]) - 1;
                for (&j, t) in at.iter().zip(tonnes) {
                    while offsets[o + 1] <= j {
                        o += 1;
                    }
                    let j = j as usize;
                    for &g in &goods {
                        let value = sourced[g].domestic_value[j].value();
                        if value != 0.0 {
                            *t += value / price[g][o].value() * weight[g];
                        }
                    }
                }
            });
            let (crossing_t, domestic_t) = (&*crossing_t, &*domestic_t);
            sea.par_iter_mut().enumerate().for_each(|(z, s)| {
                for (i, km) in legs.crossings.places(z) {
                    *s += crossing_t[i as usize] * km;
                }
                for (j, km) in legs.domestic.places(z) {
                    *s += domestic_t[j as usize] * km;
                }
            });
        }
    }

    /// Tonne-km per sea zone over the recorded ticks, summed from the oldest to the newest;
    /// empty where nothing was recorded on sea paths.
    pub fn sea_tonne_km(&self) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for back in (0..self.ticks).rev() {
            let tick = &self.sea[(self.head + WINDOW - back) % WINDOW];
            if out.len() < tick.len() {
                out.resize(tick.len(), 0.0);
            }
            for (sum, y) in out.iter_mut().zip(tick) {
                *sum += y;
            }
        }
        out
    }

    /// Means over the recorded ticks, summed from the oldest to the newest.
    pub fn mean(&self) -> MeanFlows {
        let (nc, np, ng) = (self.n_countries, self.n_provinces, self.n_goods);
        let mut out = MeanFlows {
            pair_value: vec![0.0; nc * nc * ng],
            pair_units: vec![0.0; nc * nc * ng],
            home_value: vec![0.0; np * ng],
            home_units: vec![0.0; np * ng],
            absorption: vec![0.0; np * ng],
        };
        if self.ticks == 0 {
            return out;
        }
        for back in (0..self.ticks).rev() {
            let slot = &self.slots[(self.head + WINDOW - back) % WINDOW];
            for (g, f) in slot.iter().enumerate() {
                for (sum, add) in [
                    (&mut out.pair_value, &f.pair_value),
                    (&mut out.pair_units, &f.pair_units),
                    (&mut out.home_value, &f.home_value),
                    (&mut out.home_units, &f.home_units),
                    (&mut out.absorption, &f.absorption),
                ] {
                    for (i, y) in add.iter().enumerate() {
                        sum[i * ng + g] += y;
                    }
                }
            }
        }
        let n = self.ticks as f64;
        for v in [
            &mut out.pair_value,
            &mut out.pair_units,
            &mut out.home_value,
            &mut out.home_units,
            &mut out.absorption,
        ] {
            v.iter_mut().for_each(|x| *x /= n);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::small_world;
    #[allow(unused_imports)]
    use ceteris_trade::goods::p2::{N as N_GOODS, TRADED as N_TRADED};
    use ceteris_trade::{TradeParams, dispatch, source};

    fn relative(a: f64, b: f64) -> f64 {
        (a - b).abs() / a.abs().max(b.abs()).max(1e-300)
    }

    #[test]
    fn pairs_account_for_everything_dispatched() {
        let w = small_world();
        let kernel = Kernel::build(&w.network, &w.weight, &w.wedges, &TradeParams::default());
        let np = w.n_provinces();
        let nc = w.n_countries();
        let g = 4;
        let spend: Vec<[f64; 2]> = (0..np)
            .map(|i| [10.0 + (i % 5) as f64, 3.0 + (i % 3) as f64])
            .collect();
        let price: Vec<f64> = (0..np).map(|i| 1.0 + 0.05 * (i % 7) as f64).collect();
        let active = vec![true; np];
        let fill: Vec<[f64; 2]> = (0..np).map(|i| [1.0, 0.5 + 0.1 * (i % 5) as f64]).collect();
        let mut r = Sourced::new();
        source(&kernel, g, &price, &active, &vec![1.0; np], &spend, &mut r);
        dispatch(&kernel, g, &price, &fill, &mut r);

        let mut window = FlowWindow::new(nc, np, N_GOODS, N_TRADED);
        window.advance();
        window.record(
            &kernel,
            &w.network.province_country,
            &w.network.gateway_country,
            g,
            &price,
            &r,
        );
        let m = window.mean();

        let at = |ex: usize, im: usize| (ex * nc + im) * N_GOODS + g;
        let pairs = (0..nc).flat_map(|ex| (0..nc).map(move |im| (ex, im)));
        let value: f64 = pairs.clone().map(|(ex, im)| m.pair_value[at(ex, im)]).sum();
        let units: f64 = pairs.clone().map(|(ex, im)| m.pair_units[at(ex, im)]).sum();
        let home_value: f64 = (0..np).map(|i| m.home_value[i * N_GOODS + g]).sum();
        let home_units: f64 = (0..np).map(|i| m.home_units[i * N_GOODS + g]).sum();
        let received: f64 = r.received.iter().sum();
        let shipped: f64 = r.shipped.iter().sum();
        assert!(
            relative(value + home_value, received) < 1e-12,
            "{value} {received}"
        );
        assert!(
            relative(units + home_units, shipped) < 1e-12,
            "{units} {shipped}"
        );
        // origin value is origin units at origin prices
        let origin_value: f64 = (0..np).map(|o| price[o] * r.shipped[o]).sum();
        assert!(relative(value + home_value, origin_value) < 1e-12);

        // only direct neighbours trade: the island ships to the two mainland ports' countries
        assert!(m.pair_value[at(3, 0)] > 0.0 && m.pair_value[at(3, 2)] > 0.0);
        // exporter-importer pairs match the domestic split
        let domestic: f64 = (0..nc).map(|c| m.pair_value[at(c, c)]).sum();
        let domestic_legs: f64 = r.domestic_value.iter().sum();
        assert!(relative(domestic, domestic_legs) < 1e-12);

        // tariffs are paid, so absorption nets them out of what provinces pay
        assert!(r.tariff.iter().any(|&t| t > 0.0));
        // province absorption adds up to the country's: home purchases and every pair into it
        let mut by_country = vec![0.0; nc];
        for i in 0..np {
            let c = usize::from(w.network.province_country[i]);
            by_country[c] += m.absorption[i * N_GOODS + g];
            assert!(m.absorption[i * N_GOODS + g] >= m.home_value[i * N_GOODS + g]);
        }
        for (im, &got) in by_country.iter().enumerate() {
            let home: f64 = (0..np)
                .filter(|&i| usize::from(w.network.province_country[i]) == im)
                .map(|i| m.home_value[i * N_GOODS + g])
                .sum();
            let pairs: f64 = (0..nc).map(|ex| m.pair_value[at(ex, im)]).sum();
            assert!(
                relative(got, home + pairs) < 1e-12,
                "{im}: {got} {}",
                home + pairs
            );
        }
    }

    #[test]
    fn window_averages_the_last_twelve_ticks() {
        let (nc, np) = (1, 1);
        let mut window = FlowWindow::new(nc, np, N_GOODS, N_TRADED);
        assert_eq!(window.mean().home_units, vec![0.0; N_GOODS]);
        for t in 0..30 {
            window.advance();
            window.slots[window.head][0].home_units[0] = t as f64;
        }
        assert_eq!(window.ticks(), WINDOW);
        // ticks 18..30
        assert_eq!(
            window.mean().home_units[0],
            (18..30).sum::<usize>() as f64 / 12.0
        );
        let mut short = FlowWindow::new(nc, np, N_GOODS, N_TRADED);
        for t in 0..3 {
            short.advance();
            short.slots[short.head][0].home_units[0] = t as f64;
        }
        assert_eq!(short.mean().home_units[0], 1.0);
    }
}
