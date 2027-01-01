//! Province markets: origin clearing of traded goods with rationing between buyer classes
//! (ADR 0016), perishing of local goods, competitive storage of the storable goods (ADR 0091) and
//! the stock-flow price rule (`specs/trade/SPEC.md`, Equations).
//!
//! All arrays are `[province * n_goods + g]`. A traded cell is the origin market of the
//! province's output: the caller sets `supply` (Q, this tick's output) and the orders placed
//! at it by every destination (`demand_int`, `demand_hh`) before [`Markets::clear`]. A local
//! cell is the province market: the caller sets `supply` (local output) and `demand` before
//! [`Markets::clear_local`]. `active` means the cell has a market: a traded cell with output
//! capacity, a local cell anyone in the province buys. Prices of inactive cells are not read;
//! `clear`, `clear_local` and `reprice` skip inactive cells.

use std::sync::Arc;

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encode, Encoder};
use rayon::prelude::*;

use crate::goods::Goods;
use crate::params::{PriceAnchor, TradeParams};
use crate::re_storage::{Steady, Table};

/// Q_floor as a fraction of the good's world mean Q over active cells.
const Q_FLOOR_FRACTION: f64 = 1e-9;

/// Stock term of one cell's price gap ([`price_step_at`]).
pub enum StockGap<T> {
    /// The origin of a storing good: the merchants' storage order b joins D (ADR 0091).
    Order(T),
    /// The term -kappa2 (S' - S*) / S*_eff, S* = coverage D.
    Stock {
        inventory: T,
        coverage: T,
        kappa2: T,
    },
    /// No stock term: a local good or coverage 0.
    None,
}

/// The price gap and step of one cell (spec 8.2, ADR 0106) over [`Real`] (ADR 0096), as
/// [`Markets::reprice`] takes them: gap = gain (D [+ b] - Q) / Q_eff [- kappa2 (S' - S*) /
/// S*_eff], step = pi^e + clip(gap, -c_max, c_max), the soft clamp at temperature `smooth`
/// when set (ADR 0533). `floor` floors Q_eff and S*_eff and is held (no tangent), as is a
/// binding hard clip. Returns (gap, step).
#[allow(clippy::too_many_arguments)]
pub fn price_step_at<T: Real>(
    q: T,
    d: T,
    gain: T,
    stock: StockGap<T>,
    floor: f64,
    expected_inflation: T,
    c_max: f64,
    smooth: Option<f64>,
) -> (T, T) {
    let q_eff = q.max(T::cst(floor));
    let gap = match stock {
        StockGap::Order(b) => gain * (d + b - q) / q_eff,
        StockGap::Stock {
            inventory,
            coverage,
            kappa2,
        } => {
            let target = coverage * d;
            gain * (d - q) / q_eff - kappa2 * (inventory - target) / target.max(T::cst(floor))
        }
        StockGap::None => gain * (d - q) / q_eff,
    };
    (gap, expected_inflation + gap.clip(c_max, smooth))
}

/// P223, the most sellers with too much stock cut their price in a month, in log points: firms cut off from credit
/// in 2008, who ran down their stock, priced 15 to 18 points below the others within two quarters
/// (Kim 2021, Quarterly Journal of Economics 136).
pub const MARKDOWN: f64 = 0.0275;

/// P224, the multiple of the target stock above which sellers mark down; at twice it they cut by all of
/// [`MARKDOWN`]. Above every US stock-to-sales ratio since 1992, whose highest is 1.25 times its median.
pub const MARKDOWN_FROM: f64 = 2.0;

/// The price step of a seller holding `stock` against `target` (RFC 0592): `step`, or the drift of prices
/// less a markdown of at most `most` where that is lower. `step` at a good without a target stock and at a market
/// without orders.
fn marked_down<T: Real>(step: T, drift: T, stock: T, target: T, most: f64) -> T {
    if target.value().is_nan() || target.value() <= 0.0 {
        return step;
    }
    let one = T::cst(1.0);
    let over = stock / (T::cst(MARKDOWN_FROM) * target) - one;
    if over.value().is_nan() || over.value() <= 0.0 {
        return step;
    }
    let cut = drift - T::cst(most) * over.min(one);
    if cut.value() < step.value() {
        cut
    } else {
        step
    }
}

/// S11: how a shortfall is shared between the two buyer classes (`specs/trade/SPEC.md`,
/// Deviations, rationing row). Index 0 of a fill pair is intermediate users, index 1
/// households.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rationing {
    /// DESIGN 8.2: households' essential consumption, then intermediate users pro rata, then
    /// the rest ([`Rationing::fill_first`]). Without essential orders it fills as `Mixed`.
    Priority,
    /// One fill ratio for both classes (Pichler and Farmer 2022, Algorithm 1).
    Proportional,
    /// Intermediate users pro rata at min(1, A / D_int), households the residual
    /// max(A - D_int, 0) / D_hh (Pichler and Farmer 2022, Algorithm 2, eqs. (12) and (15)).
    Mixed,
}

impl Rationing {
    /// Fill ratios `[intermediate, household]` of orders `d_int` and `d_hh` against `avail`;
    /// 1 for a class with no orders, except under `Proportional`, whose one ratio covers both
    /// (it multiplies no orders, so moves nothing). The branch taken is held at its primal outcome (ADR 0096).
    pub fn fill<T: Real>(self, avail: T, d_int: T, d_hh: T) -> [T; 2] {
        let one = T::cst(1.0);
        let d = d_int + d_hh;
        if d.value() <= avail.value() {
            return [one, one];
        }
        match self {
            Rationing::Proportional => [avail / d; 2],
            Rationing::Priority | Rationing::Mixed if d_int.value() > avail.value() => [
                avail / d_int,
                if d_hh.value() > 0.0 { T::cst(0.0) } else { one },
            ],
            Rationing::Priority | Rationing::Mixed => [one, (avail - d_int) / d_hh],
        }
    }

    /// [`Rationing::fill`] where the part `essential` of the household orders comes before the intermediate ones under `Priority`
    /// (RFC 0720): households get it, then intermediate users share what is left pro rata, then households what those leave.
    pub fn fill_first<T: Real>(self, avail: T, d_int: T, d_hh: T, essential: T) -> [T; 2] {
        let short = (d_int + d_hh).value() > avail.value();
        if self != Rationing::Priority || !short || essential.value() <= 0.0 {
            return self.fill(avail, d_int, d_hh);
        }
        let first = essential.min(d_hh).min(avail);
        let left = avail - first;
        let one = T::cst(1.0);
        if d_int.value() >= left.value() && d_int.value() > 0.0 {
            return [left / d_int, first / d_hh];
        }
        [one, ((avail - d_int) / d_hh).min(one)]
    }

    /// The fill ratios of `Priority` and `Mixed` in the smoothed calibration build (ADR 0530):
    /// intermediate orders fill f = smin(1, A / D_int) and household orders
    /// smin(1, (A - f D_int) / D_hh), both soft minima at temperature `tau`. The residual
    /// A - f D_int is D_int softplus(A / D_int - 1), the soft form of max(A - D_int, 0) in
    /// fill-ratio units, so it is never negative and the two classes never buy more than A.
    /// A class with no orders fills 1. `Proportional` keeps [`Rationing::fill`].
    pub fn fill_soft<T: Real>(self, avail: T, d_int: T, d_hh: T, tau: f64) -> [T; 2] {
        let one = T::cst(1.0);
        let ratio = |x: T, d: T| {
            if d.value() > 0.0 {
                one.soft_min(x / d, tau)
            } else {
                one
            }
        };
        match self {
            Rationing::Proportional => self.fill(avail, d_int, d_hh),
            Rationing::Priority | Rationing::Mixed => {
                let f = ratio(avail, d_int);
                [f, ratio(avail - f * d_int, d_hh)]
            }
        }
    }
}

/// The float state is generic over [`Real`] (ADR 0475): `f64` in release runs, `Dual<N>` in
/// calibration builds. Only `Markets<f64>` is encoded.
#[derive(Clone, Debug, PartialEq)]
pub struct Markets<T = f64> {
    /// Goods per province, and how many of them, the first, are traded; not state.
    n_goods: usize,
    n_traded: usize,
    pub price: Vec<T>,
    /// Merchant stock S carried into the next tick; always 0 for local goods.
    pub inventory: Vec<T>,
    /// Total orders D, read by `reprice`. [`Markets::clear`] writes it as
    /// `demand_int + demand_hh` on the cells it clears; for local cells the caller sets it.
    pub demand: Vec<T>,
    /// Orders by intermediate users at the origin, in units at the origin.
    pub demand_int: Vec<T>,
    /// Orders by households at the origin, in units at the origin.
    pub demand_hh: Vec<T>,
    /// Supply Q: this tick's output (traded) or local output.
    pub supply: Vec<T>,
    pub sales: Vec<T>,
    pub active: Vec<bool>,
    /// Ticks at which the step clip c_max (P03c) bound at the cell, counted by `reprice`
    /// since the start of the run.
    pub clip_ticks: Vec<u32>,
    /// pi^e_og, the expected log-price change of a storable good's origin market (ADR 0091),
    /// updated by `reprice`; 0 at other cells.
    pub expectation: Vec<T>,
    /// The merchants' storage order b of this tick at a storable good's origin market, written by
    /// [`Markets::store`] and read by `reprice`; 0 at other cells.
    pub storage: Vec<T>,
    /// The smoothing temperature tau of a calibration build (ADRs 0530 and 0533): with it the
    /// step clips are soft clamps and the `Priority` and `Mixed` fills soft ([`Rationing::fill_soft`]); `None` in
    /// release builds. Not state: never encoded, `None` on decode.
    pub smooth: Option<f64>,
    /// Whether sellers with more than [`MARKDOWN_FROM`] times their target stock mark it down (RFC
    /// 0592, `section.markdowns`). [`Encode`] leaves it to the caller.
    pub markdowns: bool,
    /// The rational-expectations storage switch at the stored goods' origin markets (RFC 0419),
    /// set by [`Markets::enable_re_storage`]; `None` without the switch. Its normal supply is
    /// state that [`Encode`] leaves to the caller, written only under the switch.
    pub re: Option<ReMarkets<T>>,
}

/// The rational-expectations storage switch at each market (RFC 0419).
#[derive(Clone, Debug, PartialEq)]
pub struct ReMarkets<T = f64> {
    /// Q_bar, each stored market's normal supply (ADR 0538); state, 0 at other cells and at a
    /// stored market before its first supply (a data-state start), which starts it there.
    pub normal: Vec<T>,
    /// Each cell's policy, `None` where the cell holds no competitive stock; not state.
    pub cells: Vec<Option<CellPolicy>>,
}

/// One stored market's policy under the switch.
#[derive(Clone, Debug, PartialEq)]
pub struct CellPolicy {
    /// E_cell, the elasticity the policy is read at.
    pub elasticity: f64,
    /// The policy's deterministic steady state at E_cell.
    pub steady: Steady,
    /// The good's policies over E (ADR 0539).
    pub table: Arc<Table>,
}

impl<T: Real> Markets<T> {
    /// All cells active at price 1 with no stock, supply or demand.
    pub fn new(provinces: usize, goods: &Goods) -> Self {
        let n = provinces * goods.n();
        Self {
            n_goods: goods.n(),
            n_traded: goods.traded,
            price: vec![T::cst(1.0); n],
            inventory: vec![T::cst(0.0); n],
            demand: vec![T::cst(0.0); n],
            demand_int: vec![T::cst(0.0); n],
            demand_hh: vec![T::cst(0.0); n],
            supply: vec![T::cst(0.0); n],
            sales: vec![T::cst(0.0); n],
            active: vec![true; n],
            clip_ticks: vec![0; n],
            expectation: vec![T::cst(0.0); n],
            storage: vec![T::cst(0.0); n],
            smooth: None,
            markdowns: false,
            re: None,
        }
    }

    /// Turns the rational-expectations storage switch on (RFC 0419) with the stored markets'
    /// policies `cells` ([`cell_policies`]), their normal supply started at this `supply`, the
    /// steady supply (at a data-state start, 0 until [`Markets::store`] sees the first).
    pub fn enable_re_storage(&mut self, cells: Vec<Option<CellPolicy>>) {
        assert_eq!(cells.len(), self.price.len());
        let normal = cells
            .iter()
            .zip(&self.supply)
            .map(|(c, &q)| if c.is_some() { q } else { T::cst(0.0) })
            .collect();
        self.re = Some(ReMarkets { normal, cells });
    }

    pub fn n_provinces(&self) -> usize {
        self.price.len() / self.n_goods
    }

    pub fn n_goods(&self) -> usize {
        self.n_goods
    }

    /// Whether cell `i` is the origin market of a traded good.
    pub fn is_traded(&self, i: usize) -> bool {
        i % self.n_goods < self.n_traded
    }

    /// Q_floor of every good: 1e-9 of its world mean Q over active cells, 0 where that is 0.
    /// Held: a floor carries no tangent (ADR 0096).
    pub fn floors(&self) -> Vec<f64> {
        let n = self.n_goods;
        let mut floor = vec![0.0; n];
        let mut count = vec![0usize; n];
        for (supply, active) in self.supply.chunks_exact(n).zip(self.active.chunks_exact(n)) {
            let sums = floor.iter_mut().zip(&mut count);
            for ((sum, count), (&q, &active)) in sums.zip(supply.iter().zip(active)) {
                if active {
                    *sum += q.value();
                    *count += 1;
                }
            }
        }
        for g in 0..n {
            floor[g] = Q_FLOOR_FRACTION * floor[g] / count[g].max(1) as f64;
        }
        floor
    }

    /// T3 before [`Markets::clear`], competitive storage at the active origins of the goods
    /// [`TradeParams::stores`] (ADR 0091; off by default): the stock S carried in loses delta S, written to `spoiled[i]` (0 for
    /// every other cell) for the caller to destroy in the ledger, and the merchants' order
    /// b = max(delta S + lambda (S* - S), -(1 - delta) S) goes to `storage`: partial adjustment
    /// (ADR 0280) at [`TradeParams::storage_adjustment`] toward [`TradeParams::storage_target`]
    /// at D = `demand_int + demand_hh` and the cell's expectation, or under the storage switch
    /// toward the policy's target (RFC 0419 D3), which then moves the normal supply.
    /// `reprice` reads it.
    pub fn store(&mut self, p: &TradeParams, spoiled: &mut [T]) {
        assert_eq!(spoiled.len(), self.price.len());
        spoiled.fill(T::cst(0.0));
        let stored: Vec<usize> = (0..self.n_goods).filter(|&g| p.stores(g)).collect();
        let cells = (0..self.price.len()).step_by(self.n_goods);
        for (i, g) in cells.flat_map(|row| stored.iter().map(move |&g| (row + g, g))) {
            if !self.active[i] {
                continue;
            }
            let s = self.inventory[i];
            let d = self.demand_int[i] + self.demand_hh[i];
            let loss = T::cst(p.storage_loss[g]) * s;
            let target = match &mut self.re {
                Some(re) => {
                    if re.normal[i].value() == 0.0 {
                        re.normal[i] = self.supply[i];
                    }
                    let gain = p
                        .re_storage
                        .as_ref()
                        .expect("switch parameters")
                        .normal_gain;
                    let target = re_target(
                        p,
                        g,
                        re.cells[i].as_ref(),
                        s,
                        d,
                        self.supply[i],
                        re.normal[i],
                    );
                    re.normal[i] = re.normal[i] + T::cst(gain) * (self.supply[i] - re.normal[i]);
                    target
                }
                None => p.storage_target(g, d, self.expectation[i]),
            };
            let order = loss + T::cst(p.storage_adjustment(g)) * (target - s);
            spoiled[i] = loss;
            self.inventory[i] = s - loss;
            self.storage[i] = order.max(-self.inventory[i]);
        }
    }

    /// Clears the active traded cells at the origin: D = `demand_int + demand_hh` (written to
    /// `demand`), sales = min(D, S + Q), a shortfall shared by `rationing`
    /// ([`Rationing::fill`]), S' = S + Q - sales. Writes the fill ratios `[intermediate,
    /// household]` into `fill[i]` for the cells it clears, 1 for a class with no orders; other
    /// cells of `fill` are untouched.
    pub fn clear(&mut self, rationing: Rationing, fill: &mut [[T; 2]])
    where
        T: Send + Sync,
    {
        self.clear_first(rationing, &[], fill);
    }

    /// [`Markets::clear`] where the units `essential` of each cell's household orders come first ([`Rationing::fill_first`]); empty
    /// where none do. A smoothed calibration build has none.
    pub fn clear_first(&mut self, rationing: Rationing, essential: &[T], fill: &mut [[T; 2]])
    where
        T: Send + Sync,
    {
        assert!(essential.is_empty() || self.smooth.is_none());
        assert_eq!(fill.len(), self.price.len());
        let (ng, nt) = (self.n_goods, self.n_traded);
        let smooth = match rationing {
            Rationing::Priority | Rationing::Mixed => self.smooth,
            Rationing::Proportional => None,
        };
        let rows = (fill.par_chunks_exact_mut(ng))
            .zip(self.demand.par_chunks_exact_mut(ng))
            .zip(self.sales.par_chunks_exact_mut(ng))
            .zip(self.inventory.par_chunks_exact_mut(ng));
        let (active, supply) = (&self.active, &self.supply);
        let (d_int, d_hh) = (&self.demand_int, &self.demand_hh);
        rows.enumerate()
            .with_min_len(128)
            .for_each(|(o, (((fill, demand), sales), inventory))| {
                let row = o * ng..o * ng + nt;
                let (active, supply) = (&active[row.clone()], &supply[row.clone()]);
                let (d_int, d_hh) = (&d_int[row.clone()], &d_hh[row]);
                for (g, fill) in fill[..nt].iter_mut().enumerate() {
                    if !active[g] {
                        continue;
                    }
                    let (s, q) = (inventory[g], supply[g]);
                    let d = d_int[g] + d_hh[g];
                    demand[g] = d;
                    let avail = s + q;
                    if let Some(tau) = smooth {
                        *fill = rationing.fill_soft(avail, d_int[g], d_hh[g], tau);
                        let sold = d_int[g] * fill[0] + d_hh[g] * fill[1];
                        sales[g] = sold;
                        inventory[g] = (avail - sold).max(T::cst(0.0));
                        continue;
                    }
                    let first = essential.get(o * ng + g).copied().unwrap_or(T::cst(0.0));
                    *fill = rationing.fill_first(avail, d_int[g], d_hh[g], first);
                    if d.value() <= avail.value() {
                        sales[g] = d;
                        // S + (Q - D) rather than (S + Q) - D keeps S bit for bit when D = Q
                        inventory[g] = (s + (q - d)).max(T::cst(0.0));
                    } else {
                        sales[g] = avail;
                        inventory[g] = T::cst(0.0);
                    }
                }
            });
    }

    /// Clears the active local cells: sales = min(D, Q), the unsold rest perishes and is
    /// written to `spoiled[i]` (0 for every other cell) so the caller can destroy it in the
    /// ledger. Inventory stays 0.
    pub fn clear_local(&mut self, spoiled: &mut [T])
    where
        T: Send + Sync,
    {
        assert_eq!(spoiled.len(), self.price.len());
        let (ng, nt) = (self.n_goods, self.n_traded);
        let (active, supply, demand) = (&self.active, &self.supply, &self.demand);
        let rows = (spoiled.par_chunks_exact_mut(ng))
            .zip(self.sales.par_chunks_exact_mut(ng))
            .zip(self.inventory.par_chunks_exact_mut(ng));
        rows.enumerate()
            .with_min_len(128)
            .for_each(|(o, ((spoiled, sales), inventory))| {
                spoiled.fill(T::cst(0.0));
                for g in (nt..ng).filter(|g| active[o * ng + g]) {
                    let (q, d) = (supply[o * ng + g], demand[o * ng + g]);
                    let sold = d.min(q);
                    sales[g] = sold;
                    spoiled[g] = q - sold;
                    inventory[g] = T::cst(0.0);
                }
            });
    }

    /// Price step of spec 8.2 for every active cell, after clearing, with the merchants'
    /// expected inflation pi^e (ADR 0019) and the price gain `gain[i]` of each cell, kappa1_cell
    /// of ADR 0263 ([`TradeParams::price_gain`]; `p.kappa1` in a world without a calibration):
    /// dlnp = pi^e + clip(kappa1_cell (D - Q) / Q_eff - kappa2 (S' - S*) / S*_eff, -c, c)
    /// (ADR 0106), c = P03c `c_max` for every good (RFC 0371), S* = coverage D, Q_eff and S*_eff floored
    /// at 1e-9 of the good's world mean Q over active cells. Local goods have coverage 0 so the
    /// stock term is absent. At the origin of a good [`TradeParams::stores`] the merchants' storage order b of
    /// [`Markets::store`] joins D and the stock term is off (ADR 0091): the gap is kappa1_cell
    /// (D + b - Q) / Q_eff, and the cell's expectation moves by g_s (P146) toward the step,
    /// pi^e_og <- pi^e_og + g_s (dlnp - pi^e_og). A good whose world mean Q is 0 keeps its
    /// prices. Each cell whose gap terms are clipped counts the tick in `clip_ticks`. The stock
    /// term's gain is `stock_gain[i]`, kappa2_cell ([`TradeParams::inventory_gain`]; `p.kappa2`
    /// in a world without a calibration).
    pub fn reprice(&mut self, p: &TradeParams, gain: &[T], stock_gain: &[T], expected_inflation: T)
    where
        T: Send + Sync,
    {
        self.reprice_with(p, gain, stock_gain, true, |_, _| expected_inflation);
    }

    /// [`Markets::reprice`] with the expected inflation of each market's merchants,
    /// `expected_inflation(market, good)`: their currency area's pi^e (RFC 0398, ADR 0484), and what the good's own cost adds to it
    /// (RFC 0693). Without `cut_while_selling` a seller with too much stock
    /// whose orders are above what it made keeps its price: it neither marks down nor asks more (ADR 1305).
    pub fn reprice_with(
        &mut self,
        p: &TradeParams,
        gain: &[T],
        stock_gain: &[T],
        cut_while_selling: bool,
        expected_inflation: impl Fn(usize, usize) -> T + Sync,
    ) where
        T: Send + Sync,
    {
        assert_eq!(gain.len(), self.price.len());
        assert_eq!(stock_gain.len(), self.price.len());
        let floor = self.floors();
        let ng = self.n_goods;
        // what the rule reads of a good: its floor, s_g, and whether it is stored
        let goods: Vec<(f64, f64, bool)> = (0..ng)
            .map(|g| (floor[g], p.coverage[g], p.stores(g)))
            .collect();
        let (c_max, smooth, markdowns) = (p.c_max, self.smooth, self.markdowns);
        let adapts = self.re.is_none();
        let (active, supply, demand) = (&self.active, &self.supply, &self.demand);
        let (inventory, storage) = (&self.inventory, &self.storage);
        let rows = (self.price.par_chunks_exact_mut(ng))
            .zip(self.clip_ticks.par_chunks_exact_mut(ng))
            .zip(self.expectation.par_chunks_exact_mut(ng));
        rows.enumerate()
            .with_min_len(64)
            .for_each(|(o, ((price, clip_ticks), expectation))| {
                let row = o * ng..(o + 1) * ng;
                let (gain, stock_gain) = (&gain[row.clone()], &stock_gain[row.clone()]);
                let (active, supply) = (&active[row.clone()], &supply[row.clone()]);
                let (demand, inventory) = (&demand[row.clone()], &inventory[row.clone()]);
                let storage = &storage[row];
                for (g, &(floor, coverage, stores)) in goods.iter().enumerate() {
                    if !active[g] || floor <= 0.0 {
                        continue;
                    }
                    let drift = expected_inflation(o, g);
                    let stock = if stores {
                        StockGap::Order(storage[g])
                    } else if coverage > 0.0 {
                        StockGap::Stock {
                            inventory: inventory[g],
                            coverage: T::cst(coverage),
                            kappa2: stock_gain[g],
                        }
                    } else {
                        StockGap::None
                    };
                    let (gap, mut step) = price_step_at(
                        supply[g], demand[g], gain[g], stock, floor, drift, c_max, smooth,
                    );
                    if markdowns && !stores {
                        let target = T::cst(coverage) * demand[g];
                        let sells = demand[g].value() > supply[g].value();
                        let most = if sells && !cut_while_selling {
                            0.0
                        } else {
                            MARKDOWN
                        };
                        step = marked_down(step, drift, inventory[g], target, most);
                    }
                    if gap.value().abs() > c_max {
                        clip_ticks[g] += 1;
                    }
                    price[g] = price[g] * step.exp();
                    if stores && adapts {
                        let pi = expectation[g];
                        expectation[g] = pi + T::cst(p.storage_gain) * (step - pi);
                    }
                }
            });
    }

    /// l_o and the idle markets of the money-anchored rule, and the means lbar_g and lbar
    /// (trade SPEC Money-anchored rule): each good's p (Q + D) / 2 weighted terms summed serially
    /// in cell order, then the goods' sums serially in good order, so the means are the same
    /// bits at every thread count.
    fn anchor_means(&self, p: &TradeParams, rate: &[f64], floor: &[f64]) -> AnchorMeans<T> {
        let ng = self.n_goods;
        let n = self.price.len();
        let zero = T::cst(0.0);
        let mut l = vec![zero; n];
        let mut idle = vec![false; n];
        let (mut num, mut den) = (vec![zero; ng], vec![zero; ng]);
        let stores: Vec<bool> = (0..ng).map(|g| p.stores(g)).collect();
        for (o, l) in l.chunks_exact_mut(ng).enumerate() {
            let row = o * ng..(o + 1) * ng;
            let half = T::cst(0.5 * if rate.is_empty() { 1.0 } else { rate[o] });
            let (active, idle) = (&self.active[row.clone()], &mut idle[row.clone()]);
            let (supply, demand) = (&self.supply[row.clone()], &self.demand[row.clone()]);
            let (price, storage) = (&self.price[row.clone()], &self.storage[row]);
            for (g, l) in l.iter_mut().enumerate() {
                if !active[g] || floor[g] <= 0.0 {
                    continue;
                }
                let (q, d) = (supply[g], demand[g]);
                let b = if stores[g] { storage[g] } else { zero };
                let volume = d + b + q;
                *l = if volume.value() > 0.0 {
                    T::cst(2.0) * (d + b - q) / volume
                } else {
                    idle[g] = true;
                    zero
                };
                let v = price[g] * half * (q + d);
                num[g] += v * *l;
                den[g] += v;
            }
        }
        let lg: Vec<T> = (0..ng)
            .map(|g| {
                if den[g].value() > 0.0 {
                    num[g] / den[g]
                } else {
                    zero
                }
            })
            .collect();
        // As lbar_g: a pool with no valued volume, only stocks, has no information (ADR 0564).
        let (sum_num, sum_den) = (
            num.iter().copied().sum::<T>(),
            den.iter().copied().sum::<T>(),
        );
        let lbar = if sum_den.value() > 0.0 {
            sum_num / sum_den
        } else {
            zero
        };
        AnchorMeans { l, idle, lg, lbar }
    }

    /// Money-anchored price step (ADR 0338, trade SPEC Money-anchored rule), after clearing:
    /// dlnp_o = clip(a_o (l_o - lbar_g) + kappa_b (lbar_g - lbar) - nominal - kappa2 stock term),
    /// l_o = 2 (D [+ b] - Q) / (D [+ b] + Q), 0 where both are 0 (ADR 0340), a_o = kappa_r /
    /// (theta_g + 1) traded and kappa_r local,
    /// lbar_g and lbar the p (Q + D) / 2 weighted means over the good's active origins and over
    /// all markets, in cell order, p valued in the numeraire at `rate`, each province's
    /// currency's rate, all 1 when empty (#1363). `nominal` is kappa_m (ln(I / I0) - ln(M / M0))
    /// of each province's currency, per province. No pi^e.
    /// `cap` caps a_o per cell and `good_cap` kappa_b per good at their stability limits (ADRs
    /// 0562, 0563), infinite where there is none. `stock_gain` is kappa2_cell of each market,
    /// at its a_o (ADR 0573) and its block's stock limit (ADR 0574). A market with no volume
    /// (D + b + Q = 0) keeps its price (ADR 0564): no term has information about it.
    #[allow(clippy::too_many_arguments)]
    pub fn reprice_anchored(
        &mut self,
        p: &TradeParams,
        a: &PriceAnchor,
        nominal: &[T],
        rate: &[f64],
        cap: &[f64],
        good_cap: &[f64],
        stock_gain: &[f64],
    ) {
        assert_eq!(stock_gain.len(), self.price.len());
        let floor = self.floors();
        let ng = self.n_goods;
        let AnchorMeans { l, idle, lg, lbar } = self.anchor_means(p, rate, &floor);
        let goods: Vec<AnchorGood<T>> = (0..ng)
            .map(|g| {
                let rel = if g < self.n_traded {
                    a.kappa_r_traded / (p.theta[g] + 1.0)
                } else {
                    a.kappa_r_local
                };
                let stores = p.stores(g);
                AnchorGood {
                    rel,
                    block: T::cst(a.kappa_b.min(good_cap[g])) * (lg[g] - lbar),
                    lg: lg[g],
                    priced: floor[g] > 0.0,
                    floor: floor[g],
                    coverage: if stores { 0.0 } else { p.coverage[g] },
                    marks: self.markdowns && !stores,
                    learns: stores && self.re.is_none(),
                }
            })
            .collect();
        let (c_max, smooth) = (p.c_max, self.smooth);
        for (o, &nominal) in nominal.iter().enumerate() {
            let row = o * ng..(o + 1) * ng;
            let (active, idle) = (&self.active[row.clone()], &idle[row.clone()]);
            let (l, cap, stock_gain) =
                (&l[row.clone()], &cap[row.clone()], &stock_gain[row.clone()]);
            let (demand, inventory) = (&self.demand[row.clone()], &self.inventory[row.clone()]);
            let (price, clip_ticks) = (
                &mut self.price[row.clone()],
                &mut self.clip_ticks[row.clone()],
            );
            let expectation = &mut self.expectation[row];
            for (g, good) in goods.iter().enumerate() {
                if !active[g] || !good.priced || idle[g] {
                    continue;
                }
                let rel = T::cst(good.rel.min(cap[g]));
                let mut gap = rel * (l[g] - good.lg) + good.block - nominal;
                if good.coverage > 0.0 {
                    let target = T::cst(good.coverage) * demand[g];
                    gap = gap
                        - T::cst(stock_gain[g]) * (inventory[g] - target)
                            / target.max(T::cst(good.floor));
                }
                if gap.value().abs() > c_max {
                    clip_ticks[g] += 1;
                }
                let mut step = gap.clip(c_max, smooth);
                if good.marks {
                    let target = T::cst(good.coverage) * demand[g];
                    step = marked_down(step, -nominal, inventory[g], target, MARKDOWN);
                }
                price[g] = price[g] * step.exp();
                if good.learns {
                    let pi = expectation[g];
                    expectation[g] = pi + T::cst(p.storage_gain) * (step - pi);
                }
            }
        }
    }
}

/// A good as [`Markets::reprice_anchored`] reads it at every origin.
struct AnchorGood<T> {
    /// a_o before the cell's cap.
    rel: f64,
    /// `kappa_b (lbar_g - lbar)`.
    block: T,
    lg: T,
    priced: bool,
    floor: f64,
    /// s_g, 0 for a stored good, whose stock the storage rule holds.
    coverage: f64,
    /// Whether markdowns apply, and whether the expectation learns from the step.
    marks: bool,
    learns: bool,
}

/// What [`Markets::reprice_anchored`] reads of the cleared markets: l_o and whether the market
/// has no volume, per cell, and the means lbar_g per good and lbar.
struct AnchorMeans<T> {
    l: Vec<T>,
    idle: Vec<bool>,
    lg: Vec<T>,
    lbar: T,
}

/// The policies of the stored markets under the storage switch (RFC 0419), cells `p * G + g` as
/// [`Markets`] numbers them: for each good [`TradeParams::stores`], one [`Table`] over the
/// elasticities `elasticity[i]` of its `active` markets (ADR 0539), and each market's steady
/// state there. Refuses a switch without parameters, an active stored market without a positive
/// elasticity, and one whose speculative steady stock exceeds its cover, s rho < I_n (ADR 0537).
pub fn cell_policies(
    p: &TradeParams,
    active: &[bool],
    elasticity: &[f64],
) -> Result<Vec<Option<CellPolicy>>, String> {
    let re = p
        .re_storage
        .as_ref()
        .ok_or("the storage switch has no parameters")?;
    assert_eq!(elasticity.len(), active.len());
    let ng = p.goods.n();
    let mut cells = vec![None; active.len()];
    for g in (0..ng).filter(|&g| p.stores(g)) {
        let stored: Vec<usize> = (g..active.len())
            .step_by(ng)
            .filter(|&i| active[i])
            .collect();
        if let Some(&i) = stored
            .iter()
            .find(|&&i| !(elasticity[i] > 0.0 && elasticity[i].is_finite()))
        {
            return Err(format!(
                "market {i} of stored good {g} has elasticity {}: the storage switch reads the \
                 calibration's elasticities",
                elasticity[i]
            ));
        }
        let Some((lo, hi)) = stored.iter().fold(None, |r: Option<(f64, f64)>, &i| {
            let e = elasticity[i];
            Some(r.map_or((e, e), |(lo, hi)| (lo.min(e), hi.max(e))))
        }) else {
            continue;
        };
        let (loss, cover) = (p.storage_loss[g], p.coverage[g]);
        let table = Arc::new(Table::build(loss, p.storage_cost[g], re.sigma[g], lo, hi));
        for i in stored {
            let steady = table.steady(elasticity[i], loss);
            let held = cover / (1.0 + loss * cover);
            if held < steady.carry {
                return Err(format!(
                    "market {i} of good {g}: the speculative steady stock {} exceeds the cover \
                     s rho {held}",
                    steady.carry
                ));
            }
            cells[i] = Some(CellPolicy {
                elasticity: elasticity[i],
                steady,
                table: Arc::clone(&table),
            });
        }
    }
    Ok(cells)
}

/// The target stock of a stored market under the storage switch (RFC 0419 D3, ADR 0537), from
/// stock `s` before its loss, orders `d`, supply `q` and normal supply `normal`: the working stock
/// w = (s_g D - Q_bar I_n) / (1 - delta I_n), normal net supply N = Q_bar - delta w, availability
/// x_hat = ((1 - delta) S + Q - w) / N and T = w + N I(x_hat), so T = s_g D at the steady state;
/// floored at 0, and w where N is not positive (a market without supply). `policy` is `None`
/// only at an inactive market, whose target is 0.
fn re_target<T: Real>(
    p: &TradeParams,
    g: usize,
    policy: Option<&CellPolicy>,
    s: T,
    d: T,
    q: T,
    normal: T,
) -> T {
    let Some(c) = policy else {
        return T::cst(0.0);
    };
    let (loss, i_n) = (p.storage_loss[g], c.steady.carry);
    let w = (T::cst(p.coverage[g]) * d - normal * T::cst(i_n)) / T::cst(1.0 - loss * i_n);
    let n = normal - T::cst(loss) * w;
    let target = if n.value() > 0.0 {
        let x = (T::cst(1.0 - loss) * s + q - w) / n;
        w + n * c.table.carry_at(c.elasticity, x)
    } else {
        w
    };
    target.max(T::cst(0.0))
}

impl Encode for Markets<f64> {
    fn encode(&self, e: &mut Encoder) {
        e.f64s(&self.price);
        e.f64s(&self.inventory);
        e.f64s(&self.demand);
        e.f64s(&self.demand_int);
        e.f64s(&self.demand_hh);
        e.f64s(&self.supply);
        e.f64s(&self.sales);
        e.bools(&self.active);
        e.u32s(&self.clip_ticks);
        e.f64s(&self.expectation);
        e.f64s(&self.storage);
    }
}

impl Markets<f64> {
    /// These markets with every float a constant of `U`, the start of a gradient run.
    pub fn lift<U: Real>(&self) -> Markets<U> {
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect();
        Markets {
            n_goods: self.n_goods,
            n_traded: self.n_traded,
            price: c(&self.price),
            inventory: c(&self.inventory),
            demand: c(&self.demand),
            demand_int: c(&self.demand_int),
            demand_hh: c(&self.demand_hh),
            supply: c(&self.supply),
            sales: c(&self.sales),
            active: self.active.clone(),
            clip_ticks: self.clip_ticks.clone(),
            expectation: c(&self.expectation),
            storage: c(&self.storage),
            smooth: self.smooth,
            markdowns: self.markdowns,
            re: self.re.as_ref().map(|re| ReMarkets {
                normal: c(&re.normal),
                cells: re.cells.clone(),
            }),
        }
    }

    /// Restores markets of `goods` encoded by [`Encode`].
    pub fn decode(d: &mut Decoder, goods: &Goods) -> Result<Self, DecodeError> {
        let m = Self {
            n_goods: goods.n(),
            n_traded: goods.traded,
            price: d.f64s()?,
            inventory: d.f64s()?,
            demand: d.f64s()?,
            demand_int: d.f64s()?,
            demand_hh: d.f64s()?,
            supply: d.f64s()?,
            sales: d.f64s()?,
            active: d.bools()?,
            clip_ticks: d.u32s()?,
            expectation: d.f64s()?,
            storage: d.f64s()?,
            smooth: None,
            markdowns: false,
            re: None,
        };
        let n = m.price.len();
        let lens = [
            m.inventory.len(),
            m.demand.len(),
            m.demand_int.len(),
            m.demand_hh.len(),
            m.supply.len(),
            m.sales.len(),
            m.active.len(),
            m.clip_ticks.len(),
            m.expectation.len(),
            m.storage.len(),
        ];
        if !n.is_multiple_of(goods.n()) || lens.iter().any(|&l| l != n) {
            return Err(DecodeError(format!("market arrays {n} and {lens:?}")));
        }
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::real::Dual;

    /// Step of one cell with inputs q, d, gain, pi^e, and b or (S', coverage, kappa2), c = 0.1.
    fn cell_step<T: Real>(x: [T; 7], kind: usize) -> T {
        let stock = match kind {
            0 => StockGap::Order(x[4]),
            1 => StockGap::Stock {
                inventory: x[4],
                coverage: x[5],
                kappa2: x[6],
            },
            _ => StockGap::None,
        };
        price_step_at(x[0], x[1], x[2], stock, 1e-6, x[3], 0.1, None).1
    }

    #[test]
    fn dual_gradients_of_the_price_step_match_central_differences() {
        // q, d, gain, pi^e, b or S', coverage, kappa2; the last point binds the clip
        let points = [
            [10.0, 10.6, 0.05, 0.002, 0.4, 0.8, 0.02],
            [10.0, 9.1, 0.05, 0.002, 9.5, 0.8, 0.02],
            [10.0, 40.0, 0.05, 0.002, 0.4, 0.8, 0.02],
        ];
        for kind in 0..3 {
            for x in points {
                let d = cell_step(core::array::from_fn(|i| Dual::<7>::var(x[i], i)), kind);
                assert_eq!(d.v.to_bits(), cell_step(x, kind).to_bits());
                for i in 0..7 {
                    let h = 1e-6 * x[i].abs().max(1.0);
                    let at = |v: f64| {
                        let mut y = x;
                        y[i] = v;
                        cell_step(y, kind)
                    };
                    let fd = (at(x[i] + h) - at(x[i] - h)) / (2.0 * h);
                    assert!(
                        (d.d[i] - fd).abs() <= 1e-6 * d.d[i].abs().max(fd.abs()).max(1.0),
                        "kind {kind} point {x:?} input {i}: {} vs {fd}",
                        d.d[i]
                    );
                }
            }
        }
        // a binding clip leaves only pi^e
        let d = cell_step(core::array::from_fn(|i| Dual::<7>::var(points[2][i], i)), 2);
        assert_eq!(d.d, [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
    }

    /// One market tick (store, clear, clear_local, then reprice or the anchored rule) of a
    /// generic [`Markets`] from inputs x: S, Q, D_int, D_hh of food (traded), Q and D of
    /// services (local), pi^e or the province's nominal term, and S, Q, D_int, D_hh of good 0
    /// (stored). Returns every price, inventory, sale, fill ratio and expectation.
    fn market_tick<T: Real + Send + Sync>(x: [T; 11], anchored: bool) -> Vec<T> {
        let p = rule().with_storage();
        let mut m = Markets::<T>::new(1, &Goods::p2());
        for (g, s, q, d_int, d_hh) in [(G, x[0], x[1], x[2], x[3]), (0, x[7], x[8], x[9], x[10])] {
            m.inventory[g] = s;
            m.supply[g] = q;
            m.demand_int[g] = d_int;
            m.demand_hh[g] = d_hh;
        }
        m.supply[L] = x[4];
        m.demand[L] = x[5];
        let n = m.price.len();
        let mut spoiled = vec![T::cst(0.0); n];
        m.store(&p, &mut spoiled);
        let mut fill = vec![[T::cst(1.0); 2]; n];
        m.clear(Rationing::Mixed, &mut fill);
        let mut perished = vec![T::cst(0.0); n];
        m.clear_local(&mut perished);
        if anchored {
            let a = PriceAnchor {
                kappa_r_traded: 0.1,
                kappa_r_local: 0.05,
                kappa_b: 0.02,
                kappa_m: 0.0,
                e3: false,
            };
            m.reprice_anchored(
                &p,
                &a,
                &[x[6]],
                &[],
                &vec![f64::INFINITY; n],
                &[f64::INFINITY; N_GOODS],
                &vec![p.kappa2; n],
            );
        } else {
            m.reprice(
                &p,
                &vec![T::cst(p.kappa1); n],
                &vec![T::cst(p.kappa2); n],
                x[6],
            );
        }
        let mut out = Vec::new();
        for v in [
            &m.price,
            &m.inventory,
            &m.sales,
            &m.expectation,
            &spoiled,
            &perished,
        ] {
            out.extend_from_slice(v);
        }
        out.extend(fill.iter().flatten());
        out
    }

    #[test]
    fn dual_gradients_of_a_market_tick_match_central_differences() {
        // unrationed with food's stock at its target (no clip), then rationed at food (Mixed,
        // households short; the clip binds), services and good 0
        let points = [
            [23.0, 10.0, 6.0, 5.0, 4.0, 3.0, 0.002, 5.0, 10.0, 4.0, 5.0],
            [1.0, 10.0, 6.0, 7.0, 4.0, 5.0, -0.001, 5.0, 10.0, 9.0, 8.0],
        ];
        for anchored in [false, true] {
            for x in points {
                let dual =
                    market_tick(core::array::from_fn(|i| Dual::<11>::var(x[i], i)), anchored);
                let value = market_tick(x, anchored);
                // good 0's expectation moves with its orders, food's price with its supply
                let n = N_GOODS;
                assert!(dual[3 * n].d[9] != 0.0);
                if x == points[0] {
                    assert!(dual[G].d[1] != 0.0);
                }
                for (d, v) in dual.iter().zip(&value) {
                    assert_eq!(d.v.to_bits(), v.to_bits());
                }
                for i in 0..11 {
                    let h = 1e-6 * x[i].abs().max(1.0);
                    let at = |v: f64| {
                        let mut y = x;
                        y[i] = v;
                        market_tick(y, anchored)
                    };
                    let (up, down) = (at(x[i] + h), at(x[i] - h));
                    for (k, d) in dual.iter().enumerate() {
                        let fd = (up[k] - down[k]) / (2.0 * h);
                        assert!(
                            (d.d[i] - fd).abs() <= 1e-6 * d.d[i].abs().max(fd.abs()).max(1.0),
                            "anchored {anchored} point {x:?} input {i} output {k}: {} vs {fd}",
                            d.d[i]
                        );
                    }
                }
            }
        }
    }

    use crate::goods::p2::{N as N_GOODS, STORABLE, TRADED};
    use ceteris_core::snapshot::canonical;

    const G: usize = 3; // food, traded
    const L: usize = 9; // services, local

    /// Both terms of the rule on, at the speeds these tests were written for (the defaults
    /// switch the inventory term off, kappa2 = 0).
    fn rule() -> TradeParams {
        TradeParams {
            kappa1: 0.2,
            kappa2: 0.1,
            ..TradeParams::default()
        }
    }

    /// kappa1 in every cell: no market capped.
    fn kappa1(p: &TradeParams, m: &Markets) -> Vec<f64> {
        vec![p.kappa1; m.price.len()]
    }

    fn kappa2(p: &TradeParams, m: &Markets) -> Vec<f64> {
        vec![p.kappa2; m.price.len()]
    }

    fn one() -> (Markets, TradeParams) {
        (Markets::new(1, &Goods::p2()), rule())
    }

    /// Stock S, supply Q and demand D at a cell; on a traded cell D is household orders.
    fn set(m: &mut Markets, g: usize, s: f64, q: f64, d: f64) {
        m.inventory[g] = s;
        m.supply[g] = q;
        m.demand[g] = d;
        m.demand_int[g] = 0.0;
        m.demand_hh[g] = d;
    }

    /// Origin clearing with one fill ratio; the household fill of every cell it clears.
    fn clear(m: &mut Markets) -> Vec<f64> {
        let mut fill = vec![[f64::NAN; 2]; m.price.len()];
        m.clear(Rationing::Proportional, &mut fill);
        fill.iter().map(|f| f[1]).collect()
    }

    #[test]
    fn inventory_absorbs_glut() {
        let (mut m, _) = one();
        set(&mut m, G, 1.0, 5.0, 2.0);
        let fill = clear(&mut m);
        assert_eq!(fill[G], 1.0);
        assert_eq!(m.sales[G], 2.0);
        assert_eq!(m.inventory[G], 4.0);
    }

    #[test]
    fn zero_demand_fills_fully_and_stocks_supply() {
        let (mut m, _) = one();
        set(&mut m, G, 1.0, 2.0, 0.0);
        let fill = clear(&mut m);
        assert_eq!((fill[G], m.sales[G], m.inventory[G]), (1.0, 0.0, 3.0));
    }

    #[test]
    fn stock_alone_serves_demand_without_supply() {
        let (mut m, _) = one();
        set(&mut m, G, 3.0, 0.0, 2.0);
        let fill = clear(&mut m);
        assert_eq!((fill[G], m.sales[G], m.inventory[G]), (1.0, 2.0, 1.0));
    }

    #[test]
    fn price_rises_with_excess_demand_and_clips() {
        let (mut m, p) = one();
        // unclipped: D = 1.1 Q with the stock ending on target S* = 2 D
        set(&mut m, G, 2.3, 1.0, 1.1);
        clear(&mut m);
        // S' = 2.3 + 1.0 - 1.1 = 2.2 = S*, so only the flow term: 0.2 * 0.1
        let before = m.price[G];
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
        let want = before * libm::exp(0.2 * (1.1 - 1.0));
        assert!((m.price[G] - want).abs() < 1e-12, "{}", m.price[G]);
        assert!(m.price[G] > before);

        // clipped: huge excess demand rises by exactly exp(c_max)
        let (mut m, p) = one();
        set(&mut m, G, 0.0, 1.0, 50.0);
        clear(&mut m);
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
        assert_eq!(m.price[G], libm::exp(p.c_max));

        // clipped below: glut with stock far above target falls by exactly exp(-c_max)
        let (mut m, p) = one();
        set(&mut m, G, 100.0, 10.0, 0.1);
        clear(&mut m);
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
        assert_eq!(m.price[G], libm::exp(-p.c_max));
    }

    /// ADR 0106: at pi^e = 0 the rule is the old one, p' = p exp(clip(gap)), bit for bit.
    #[test]
    fn zero_expected_inflation_is_the_old_rule() {
        for (s, q, d) in [
            (2.3, 1.0, 1.1),
            (0.0, 1.0, 50.0),
            (100.0, 10.0, 0.1),
            (1.0, 3.0, 2.9),
        ] {
            let (mut m, p) = one();
            set(&mut m, G, s, q, d);
            clear(&mut m);
            let floor = Q_FLOOR_FRACTION * q;
            let target = p.coverage[G] * d;
            let gap = p.kappa1 * (d - q) / q.max(floor)
                - p.kappa2 * (m.inventory[G] - target) / target.max(floor);
            let c = p.c_max;
            let old = m.price[G] * libm::exp(gap.clamp(-c, c));
            m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
            assert_eq!(m.price[G].to_bits(), old.to_bits(), "{s} {q} {d}");
        }
    }

    #[test]
    fn reprice_adds_expected_inflation() {
        // traded: D = Q and S' = S* = 2 D; local: D = Q
        let (mut m, p) = one();
        set(&mut m, G, 2.0, 1.0, 1.0);
        set(&mut m, L, 0.0, 1.0, 1.0);
        clear(&mut m);
        let mut spoiled = vec![0.0; N_GOODS];
        m.clear_local(&mut spoiled);
        assert_eq!(m.inventory[G], p.coverage[G] * m.demand[G]);
        let pi = 0.0123;
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), pi);
        for c in [G, L] {
            assert_eq!(m.price[c], libm::exp(pi), "cell {c}");
        }
        assert_eq!(m.clip_ticks[G], 0);
        // deflation expected: the same, below 1
        let (mut m, p) = one();
        set(&mut m, G, 2.0, 1.0, 1.0);
        clear(&mut m);
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), -0.004);
        assert_eq!(m.price[G], libm::exp(-0.004));
    }

    #[test]
    fn clip_lets_expected_inflation_through() {
        // zero gap: D = Q, S' = S*; the step is pi^e however far beyond c_max
        let (mut m, p) = one();
        set(&mut m, G, 2.0, 1.0, 1.0);
        clear(&mut m);
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.2);
        assert_eq!(m.price[G], libm::exp(0.2));
        assert_eq!(m.clip_ticks[G], 0);
        // a clipped gap adds to pi^e: huge excess demand at pi^e 0.2 and at -0.2
        for pi in [0.2, -0.2] {
            let (mut m, p) = one();
            set(&mut m, G, 0.0, 1.0, 50.0);
            clear(&mut m);
            m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), pi);
            assert_eq!(m.price[G], libm::exp(pi + p.c_max));
            assert_eq!(m.clip_ticks[G], 1);
        }
    }

    /// RFC 0371: storable or not, traded or local, every good's price step clips at c_max.
    #[test]
    fn every_good_clips_at_c_max() {
        let p = rule();
        assert_eq!(p.c_max, 0.3);
        for g in 0..N_GOODS {
            // huge excess demand, then a glut far above the stock target
            for (s, q, d, sign) in [(0.0, 1.0, 50.0, 1.0), (100.0, 10.0, 0.1, -1.0)] {
                let mut m = Markets::new(1, &Goods::p2());
                set(&mut m, g, s, q, d);
                if g < TRADED {
                    clear(&mut m);
                }
                // a gain of 1 takes a local glut (gap at most -kappa1) past the clip
                let gain = vec![1.0; m.price.len()];
                m.reprice(&p, &gain, &kappa2(&p, &m), 0.0);
                assert_eq!(m.price[g], libm::exp(sign * p.c_max), "good {g}");
                assert_eq!(m.clip_ticks[g], 1, "good {g}");
            }
        }
    }

    #[test]
    fn clip_ticks_count_bindings() {
        let mut m = Markets::new(2, &Goods::p2());
        let p = rule();
        let cells = [G, N_GOODS + G, L, N_GOODS + L];
        // excess demand clips up, a glut clips down, a balanced cell does not clip
        let tick = |m: &mut Markets, pi: f64| {
            set(m, G, 0.0, 1.0, 50.0);
            set(m, N_GOODS + G, 100.0, 10.0, 0.1);
            set(m, L, 0.0, 1.0, 1.0);
            set(m, N_GOODS + L, 0.0, 1.0, 1.0);
            clear(m);
            let mut spoiled = vec![0.0; 2 * N_GOODS];
            m.clear_local(&mut spoiled);
            m.reprice(&p, &kappa1(&p, m), &kappa2(&p, m), pi);
            cells.map(|c| m.clip_ticks[c])
        };
        assert_eq!(tick(&mut m, 0.0), [1, 1, 0, 0]);
        assert_eq!(tick(&mut m, 0.0), [2, 2, 0, 0]);
        // expected inflation beyond c_max passes through: the balanced cells do not clip
        let before = m.price[L];
        assert_eq!(tick(&mut m, 0.5), [3, 3, 0, 0]);
        assert_eq!(m.price[L], before * libm::exp(0.5));
        // an inactive cell never counts
        m.active[N_GOODS + L] = false;
        assert_eq!(tick(&mut m, -0.5), [4, 4, 0, 0]);
        let others: u32 = (0..2 * N_GOODS)
            .filter(|c| !cells.contains(c))
            .map(|c| m.clip_ticks[c])
            .sum();
        assert_eq!(others, 0);
    }

    /// ADR 0263: each cell's flow term uses its own gain; the inventory term keeps kappa2.
    #[test]
    fn reprice_uses_the_gain_of_each_cell() {
        let mut m = Markets::new(2, &Goods::p2());
        let p = rule();
        for i in [0, N_GOODS] {
            set(&mut m, i + G, 2.3, 1.0, 1.1);
            set(&mut m, i + L, 0.0, 1.0, 1.05);
        }
        clear(&mut m);
        let mut gain = kappa1(&p, &m);
        gain[N_GOODS + G] = 0.05;
        gain[N_GOODS + L] = 0.08;
        m.reprice(&p, &gain, &kappa2(&p, &m), 0.0);
        // S' = S* at the traded cells, so only the flow term moves them
        let step = |i: usize| libm::log(m.price[i]);
        assert!((step(G) - 0.2 * 0.1).abs() < 1e-15);
        assert!((step(N_GOODS + G) - 0.05 * 0.1).abs() < 1e-15);
        assert!((step(L) - 0.2 * 0.05).abs() < 1e-15);
        assert!((step(N_GOODS + L) - 0.08 * 0.05).abs() < 1e-15);
    }

    fn anchor() -> PriceAnchor {
        PriceAnchor {
            kappa_r_traded: 0.25,
            kappa_r_local: 0.05,
            kappa_b: 0.3,
            kappa_m: 0.0,
            e3: false,
        }
    }

    /// Two provinces with excess demand of food and services, at different gaps; `idle` names
    /// a cell left with no supply, demand or stock.
    fn anchored_pair(idle: Option<usize>) -> Markets {
        let mut m = Markets::new(2, &Goods::p2());
        set(&mut m, G, 2.3, 1.0, 1.1);
        set(&mut m, L, 0.0, 1.0, 1.05);
        set(&mut m, N_GOODS + G, 2.3, 1.0, 0.95);
        set(&mut m, N_GOODS + L, 0.0, 1.0, 0.9);
        if let Some(i) = idle {
            set(&mut m, i, 0.0, 0.0, 0.0);
        }
        clear(&mut m);
        m
    }

    fn anchored_prices(
        a: &PriceAnchor,
        idle: Option<usize>,
        cap: &[f64],
        good: &[f64],
    ) -> Vec<f64> {
        let mut m = anchored_pair(idle);
        let stock = [rule().kappa2; 2 * N_GOODS];
        m.reprice_anchored(&rule(), a, &[0.001, -0.002], &[], cap, good, &stock);
        m.price
    }

    /// ADR 0573: the money-anchored rule reads each market's own stock gain kappa2_cell; a
    /// market at stock gain k moves as under a uniform kappa2 k, bit for bit, and the others
    /// keep theirs.
    #[test]
    fn anchored_stock_term_reads_each_markets_gain() {
        let n = 2 * N_GOODS;
        let (open, open_g) = (vec![f64::INFINITY; n], [f64::INFINITY; N_GOODS]);
        let base = TradeParams {
            kappa2: 0.04,
            ..rule()
        };
        let lower = TradeParams {
            kappa2: 0.01,
            ..rule()
        };
        // Stocks just above target, so the stock term moves the price without the gap's clip.
        let at = |p: &TradeParams, stock: &[f64]| {
            let mut m = anchored_pair(None);
            for i in 0..n {
                m.inventory[i] = 1.05 * p.coverage[i % N_GOODS] * m.demand[i];
            }
            m.reprice_anchored(p, &anchor(), &[0.001, -0.002], &[], &open, &open_g, stock);
            m.price
        };
        let uniform = |p: &TradeParams| at(p, &[p.kappa2; 2 * N_GOODS]);
        let (high, low) = (uniform(&base), uniform(&lower));
        let mut stock = [base.kappa2; 2 * N_GOODS];
        stock[G] = lower.kappa2;
        let mixed = at(&base, &stock);
        assert_ne!(high[G], low[G]);
        assert_eq!(mixed[G], low[G]);
        for i in (0..n).filter(|&i| i != G) {
            assert_eq!(mixed[i], high[i], "market {i}");
        }
    }

    /// ADRs 0562, 0563: a cap below an anchored gain acts as that gain, bit for bit; a cap
    /// above it changes nothing.
    #[test]
    fn anchored_caps_act_as_the_gains_they_bind() {
        let n = 2 * N_GOODS;
        let (open, open_g) = (vec![f64::INFINITY; n], [f64::INFINITY; N_GOODS]);
        let base = anchored_prices(&anchor(), None, &open, &open_g);
        let mut cap = open.clone();
        (cap[L], cap[N_GOODS + L]) = (0.02, 0.02);
        let local = PriceAnchor {
            kappa_r_local: 0.02,
            ..anchor()
        };
        let capped = anchored_prices(&anchor(), None, &cap, &open_g);
        assert_eq!(capped, anchored_prices(&local, None, &open, &open_g));
        assert_ne!(capped, base);
        let good = PriceAnchor {
            kappa_b: 0.1,
            ..anchor()
        };
        let capped = anchored_prices(&anchor(), None, &open, &[0.1; N_GOODS]);
        assert_eq!(capped, anchored_prices(&good, None, &open, &open_g));
        assert_ne!(capped, base);
        assert_eq!(
            anchored_prices(&anchor(), None, &vec![1.0; n], &[1.0; N_GOODS]),
            base
        );
    }

    /// ADR 0564: a market with no supply, demand or stock keeps its price; the others move.
    #[test]
    fn anchored_idle_market_keeps_its_price() {
        let idle = N_GOODS + L;
        let (open, open_g) = (vec![f64::INFINITY; 2 * N_GOODS], [f64::INFINITY; N_GOODS]);
        let before = anchored_pair(Some(idle));
        assert!(before.active[idle]);
        let after = anchored_prices(&anchor(), Some(idle), &open, &open_g);
        assert_eq!(after[idle], before.price[idle]);
        for i in [G, L, N_GOODS + G] {
            assert_ne!(after[i], before.price[i], "cell {i}");
        }
    }

    /// Terms p (Q + D) / 2 l_o of +2e16, 0.5, -2e16, 0.5 and 0, at weights 2e16, 0.5, 2e16, 0.5
    /// and 1. Summed in this order the first 0.5 is lost against 2e16 and the second kept; summed
    /// in reverse or as a pairwise tree both are lost.
    const ORDER_PRICES: [f64; 5] = [1e16, 0.25, 1e16, 0.25, 1.0];
    const ORDER_SUPPLY: [(f64, f64); 5] =
        [(1.0, 3.0), (1.0, 3.0), (3.0, 1.0), (1.0, 3.0), (1.0, 1.0)];
    const ORDER_TERMS: [f64; 5] = [2e16, 0.5, -2e16, 0.5, 0.0];

    /// The sums the rule must not take: in reverse order and as a pairwise tree.
    fn other_orders(t: [f64; 5]) -> [f64; 2] {
        let reverse = t.iter().rev().fold(0.0, |a, &x| a + x);
        let tree = (t[0] + t[1]) + ((t[2] + t[3]) + t[4]);
        [reverse, tree]
    }

    /// Trade SPEC Money-anchored rule: lbar_g sums each good's terms serially in cell order. The
    /// other orders give 0, and any of them fails this test.
    #[test]
    fn anchor_good_means_sum_serially_in_cell_order() {
        let mut m = Markets::new(5, &Goods::p2());
        for (o, (&price, &(q, d))) in ORDER_PRICES.iter().zip(&ORDER_SUPPLY).enumerate() {
            let i = o * N_GOODS + G;
            set(&mut m, i, 0.0, q, d);
            m.price[i] = price;
        }
        let means = m.anchor_means(&rule(), &[], &m.floors());
        let serial = ORDER_TERMS.iter().fold(0.0, |a, &x| a + x);
        assert_eq!(serial, 0.5);
        for other in other_orders(ORDER_TERMS) {
            assert_ne!(other, serial);
        }
        assert_eq!(means.lg[G].to_bits(), (serial / 4e16).to_bits());
        assert_eq!(means.lbar.to_bits(), means.lg[G].to_bits());
    }

    /// Trade SPEC Money-anchored rule: lbar sums the goods' sums serially in good order, here
    /// one province's goods 0 to 4 with the same terms.
    #[test]
    fn anchor_world_mean_sums_serially_in_good_order() {
        let mut m = Markets::new(1, &Goods::p2());
        for (g, (&price, &(q, d))) in ORDER_PRICES.iter().zip(&ORDER_SUPPLY).enumerate() {
            set(&mut m, g, 0.0, q, d);
            m.price[g] = price;
        }
        let p = rule();
        assert!((0..5).all(|g| !p.stores(g)));
        let means = m.anchor_means(&p, &[], &m.floors());
        let serial = ORDER_TERMS.iter().fold(0.0, |a, &x| a + x);
        for other in other_orders(ORDER_TERMS) {
            assert_ne!(other, serial);
        }
        assert_eq!(means.lbar.to_bits(), (serial / 4e16).to_bits());
    }

    /// The storable goods, by index.
    fn storable() -> Vec<usize> {
        (0..N_GOODS).filter(|&g| STORABLE[g]).collect()
    }

    /// Spoilage, storage and clearing of one tick at the approved storage values.
    fn tick_before_reprice(m: &mut Markets, p: &TradeParams) -> Vec<f64> {
        let mut spoiled = vec![f64::NAN; m.price.len()];
        m.store(p, &mut spoiled);
        clear(m);
        spoiled
    }

    /// Spoilage, storage, clearing and the price step of one tick at the approved storage values.
    fn tick(m: &mut Markets, p: &TradeParams) -> Vec<f64> {
        let spoiled = tick_before_reprice(m, p);
        m.reprice(p, &kappa1(p, m), &kappa2(p, m), 0.0);
        spoiled
    }

    /// ADR 0091: at pi^e = 0 and S = s D the merchants order exactly the spoilage delta S, so
    /// with output Q = D + delta S the price and the stock stay where they are.
    #[test]
    fn storage_orders_equal_spoilage_at_steady_state() {
        let p = TradeParams::default().with_storage();
        for g in storable() {
            let mut m = Markets::new(1, &Goods::p2());
            let d = 0.1 + 0.2;
            let s = p.coverage[g] * d;
            let loss = p.storage_loss[g] * s;
            set(&mut m, g, s, d + loss, d);
            m.price[g] = 1.3;
            let spoiled = tick(&mut m, &p);
            assert_eq!(spoiled[g].to_bits(), loss.to_bits(), "good {g}");
            assert_eq!(m.storage[g].to_bits(), loss.to_bits(), "good {g}");
            for _ in 0..20 {
                let held = m.inventory[g];
                set(&mut m, g, held, d + loss, d);
                tick(&mut m, &p);
            }
            assert!((m.inventory[g] / s - 1.0).abs() < 1e-14, "good {g}");
            assert!((m.price[g] / 1.3 - 1.0).abs() < 1e-14, "good {g}");
            assert!(m.expectation[g].abs() < 1e-14, "good {g}");
            assert_eq!(m.clip_ticks[g], 0);
        }
    }

    /// RFC 0495: under the money-anchored rule a stored market's expectation moves by g_s toward
    /// its whole step, as under the stock-flow rule. Two origins of agriculture with the same
    /// shortfall have no relative gap (l_o = lbar_g), so the good-level and nominal terms are all
    /// that move their price, and the expectation follows them.
    #[test]
    fn anchored_storage_expectation_follows_the_whole_step() {
        let p = TradeParams::default().with_storage();
        let n = 2 * N_GOODS;
        let mut m = Markets::new(2, &Goods::p2());
        let d = 1.0;
        let s = p.coverage[0] * d;
        for province in 0..2 {
            // agriculture short by 10% at both origins, food in balance
            set(&mut m, province * N_GOODS, s, 0.9 * d, d);
            set(&mut m, province * N_GOODS + G, 2.0, 1.0, 1.0);
        }
        tick_before_reprice(&mut m, &p);
        let before = m.price.clone();
        let nominal = [0.002, 0.002];
        let (open, open_g) = (vec![f64::INFINITY; n], [f64::INFINITY; N_GOODS]);
        m.reprice_anchored(&p, &anchor(), &nominal, &[], &open, &open_g, &vec![0.0; n]);
        let step: Vec<f64> = (0..n).map(|i| libm::log(m.price[i] / before[i])).collect();
        // no relative gap: both origins take the same step
        assert_eq!(step[0].to_bits(), step[N_GOODS].to_bits());
        // the good-level term outweighs the nominal one: the price rises
        assert!(step[0] > 1e-3, "{}", step[0]);
        for i in [0, N_GOODS] {
            let want = p.storage_gain * step[i];
            assert!((m.expectation[i] - want).abs() < 1e-16, "market {i}");
            assert!(m.expectation[i] > 0.0, "market {i}");
        }
        // a market that is not stored keeps no expectation
        assert_eq!(m.expectation[G], 0.0);
    }

    /// ADR 0280: an origin with stock but no output and no buyers does not bid its own price up.
    /// Province 0 is at its steady state; province 1 holds its stock target of old orders,
    /// produces nothing and has no buyers left. Merchants there want no stock (target s D = 0),
    /// so they release it rather than order spoilage replacement against no output.
    #[test]
    fn stock_without_supply_or_buyers_does_not_bid_the_price_up() {
        let p = TradeParams::default().with_storage();
        for g in storable() {
            let mut m = Markets::new(2, &Goods::p2());
            let q_star = 1.0 + p.storage_loss[g] * p.coverage[g];
            set(&mut m, g, p.coverage[g], q_star, 1.0);
            let dead = N_GOODS + g;
            m.inventory[dead] = p.coverage[g];
            for _ in 0..10 {
                let (held, dead_held) = (m.inventory[g], m.inventory[dead]);
                set(&mut m, g, held, q_star, 1.0);
                set(&mut m, dead, dead_held, 0.0, 0.0);
                tick(&mut m, &p);
            }
            assert!(m.price[dead] <= 1.0, "good {g}: price {}", m.price[dead]);
        }
    }

    /// The order is floored at the stock left after spoilage: however far the expectation falls,
    /// merchants offer at most what they hold, and clearing never leaves a negative stock.
    #[test]
    fn storage_never_sells_below_zero() {
        let p = TradeParams::default().with_storage();
        for g in storable() {
            for (s, q, d, pi) in [
                (5.0, 1.0, 1.0, -1.0),
                (0.3, 0.0, 2.0, -0.5),
                (0.0, 1.0, 1.0, -1.0),
                (1e6, 1.0, 1e-3, -0.01),
                (2.0, 0.5, 4.0, 0.2),
            ] {
                let mut m = Markets::new(1, &Goods::p2());
                set(&mut m, g, s, q, d);
                m.expectation[g] = pi;
                tick(&mut m, &p);
                let held = s - p.storage_loss[g] * s;
                assert!(
                    m.storage[g] >= -held,
                    "good {g} {s} {d} {pi}: {}",
                    m.storage[g]
                );
                assert!(m.inventory[g] >= 0.0, "good {g}");
                assert!(
                    m.storage[g].is_finite() && m.price[g].is_finite(),
                    "good {g}"
                );
            }
            // a strongly negative expectation empties the target: merchants release lambda S a
            // month, above the floor (lambda < 1)
            let mut m = Markets::new(1, &Goods::p2());
            set(&mut m, g, 5.0, 1.0, 1.0);
            m.expectation[g] = -10.0;
            tick(&mut m, &p);
            let release = p.storage_loss[g] * 5.0 - p.storage_adjustment(g) * 5.0;
            assert_eq!(m.storage[g], release, "good {g}");
        }
        // goods without storage, and storable goods with storage off (the default), order
        // nothing and lose nothing
        let mut m = Markets::new(1, &Goods::p2());
        set(&mut m, G, 5.0, 1.0, 1.0);
        let spoiled = tick(&mut m, &p);
        assert_eq!((spoiled[G], m.storage[G], m.inventory[G]), (0.0, 0.0, 5.0));
        let off = TradeParams::default();
        for g in storable() {
            let mut m = Markets::new(1, &Goods::p2());
            set(&mut m, g, 5.0, 1.0, 1.0);
            m.expectation[g] = -1.0;
            let spoiled = tick(&mut m, &off);
            assert_eq!((spoiled[g], m.storage[g], m.inventory[g]), (0.0, 0.0, 5.0));
            assert_eq!(m.expectation[g], -1.0);
        }
    }

    #[test]
    fn local_good_ignores_inventory_term() {
        let (mut m, p) = one();
        set(&mut m, L, 1e6, 1.0, 1.1);
        // a stock far from the target, with the inventory term on: only the first term applies
        assert!(p.kappa2 > 0.0 && p.coverage[L] == 0.0);
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
        assert!((m.price[L] - libm::exp(0.2 * 0.1)).abs() < 1e-12);
    }

    #[test]
    fn local_goods_perish_what_is_unsold() {
        let (mut m, _) = one();
        set(&mut m, L, 0.0, 5.0, 2.0);
        set(&mut m, L - 1, 0.0, 1.0, 3.0);
        set(&mut m, G, 0.0, 9.0, 1.0);
        let mut spoiled = vec![7.0; N_GOODS];
        m.clear_local(&mut spoiled);
        assert_eq!((m.sales[L], spoiled[L]), (2.0, 3.0));
        assert_eq!((m.sales[L - 1], spoiled[L - 1]), (1.0, 0.0));
        assert_eq!(spoiled[G], 0.0);
        assert_eq!(m.sales[G], 0.0);
    }

    #[test]
    fn clear_leaves_local_and_inactive_cells_alone() {
        let mut m = Markets::new(2, &Goods::p2());
        set(&mut m, G, 0.0, 1.0, 2.0);
        set(&mut m, N_GOODS + G, 0.0, 1.0, 2.0);
        set(&mut m, L, 0.0, 1.0, 2.0);
        m.active[N_GOODS + G] = false;
        m.price[N_GOODS + G] = 3.0;
        let fill = clear(&mut m);
        assert_eq!(fill[G], 0.5);
        assert!(fill[N_GOODS + G].is_nan() && fill[L].is_nan());
        assert_eq!((m.sales[N_GOODS + G], m.sales[L]), (0.0, 0.0));
        m.reprice(&rule(), &kappa1(&rule(), &m), &kappa2(&rule(), &m), 0.0);
        assert_eq!(m.price[N_GOODS + G], 3.0);
    }

    #[test]
    fn all_import_province_with_zero_q_stays_finite() {
        // province 0 produces and supplies; province 1 only imports, so Q = 0, D > 0
        let mut m = Markets::new(2, &Goods::p2());
        let p = rule();
        for g in 0..7 {
            set(&mut m, g, 0.0, 10.0, 1.0);
            set(&mut m, N_GOODS + g, 0.0, 0.0, 4.0);
        }
        let mut fill = vec![0.0; 2 * N_GOODS];
        for _ in 0..50 {
            fill = clear(&mut m);
            m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
            assert!(m.price.iter().all(|x| x.is_finite() && *x > 0.0));
            assert!(m.inventory.iter().all(|&s| s >= 0.0));
            for g in 0..7 {
                m.supply[N_GOODS + g] = 0.0;
                m.inventory[N_GOODS + g] = 0.0;
            }
        }
        // no supply and rising demand pressure: the clip bounds each step
        assert_eq!(fill[N_GOODS + G], 0.0);
        let want = libm::exp(p.c_max * 50.0);
        assert!((m.price[N_GOODS + G] / want - 1.0).abs() < 1e-9);
    }

    #[test]
    fn world_with_no_supply_of_a_good_keeps_its_price() {
        let (mut m, p) = one();
        set(&mut m, G, 0.0, 0.0, 4.0);
        m.price[G] = 2.5;
        clear(&mut m);
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
        assert_eq!(m.price[G], 2.5);
    }

    #[test]
    fn floor_uses_the_mean_over_active_cells_only() {
        let mut m = Markets::new(3, &Goods::p2());
        let p = rule();
        // provinces 0 and 1 active with Q 4 and 0; province 2 inactive with huge Q
        set(&mut m, G, 0.0, 4.0, 4.0);
        set(&mut m, N_GOODS + G, 0.0, 0.0, 1.0);
        set(&mut m, 2 * N_GOODS + G, 0.0, 1e12, 1.0);
        m.active[2 * N_GOODS + G] = false;
        clear(&mut m);
        m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
        // province 1: floor = 1e-9 * 2, flow term 0.2 * 1 / 2e-9 clips; stock term pushes down
        // from S' = 0 vs S* = 2 (kappa2 * 1) but the clip still binds upward
        assert_eq!(m.price[N_GOODS + G], libm::exp(p.c_max));
    }

    #[test]
    fn steady_state_is_fixed_point() {
        let mut m = Markets::new(2, &Goods::p2());
        let p = rule();
        // awkward values: (S + Q) - D is not S in floating point for these
        let d = 0.1 + 0.2;
        for pi in 0..2 {
            for g in 0..N_GOODS {
                let i = pi * N_GOODS + g;
                let dd = d * (1.0 + g as f64 / 7.0);
                m.demand[i] = dd;
                m.demand_hh[i] = dd;
                m.supply[i] = dd;
                m.inventory[i] = p.coverage[g] * dd;
                m.price[i] = 1.0 + 0.1 * (pi + g) as f64;
            }
        }
        let before = m.price.clone();
        let stock = m.inventory.clone();
        let mut spoiled = vec![0.0; 2 * N_GOODS];
        for _ in 0..10 {
            clear(&mut m);
            m.clear_local(&mut spoiled);
            m.reprice(&p, &kappa1(&p, &m), &kappa2(&p, &m), 0.0);
        }
        for (a, b) in m.price.iter().zip(&before) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        for (a, b) in m.inventory.iter().zip(&stock) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        assert!(spoiled.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn goods_are_conserved_by_clearing() {
        let mut m = Markets::new(1, &Goods::p2());
        for (g, (s, q, d)) in [(0.3, 2.0, 7.0), (4.0, 1.0, 0.5), (0.0, 0.0, 0.0)]
            .into_iter()
            .enumerate()
        {
            set(&mut m, g, s, q, d);
        }
        let before: Vec<f64> = (0..3).map(|g| m.inventory[g] + m.supply[g]).collect();
        clear(&mut m);
        for (g, b) in before.iter().enumerate() {
            assert!((m.sales[g] + m.inventory[g] - b).abs() < 1e-12);
        }
    }

    /// Inventory S, output Q and the orders of both classes at an origin cell.
    fn order(m: &mut Markets, g: usize, s: f64, q: f64, int: f64, hh: f64) {
        m.inventory[g] = s;
        m.supply[g] = q;
        m.demand_int[g] = int;
        m.demand_hh[g] = hh;
    }

    #[test]
    fn origin_clears_orders_against_output_and_inventory() {
        for rationing in [Rationing::Priority, Rationing::Proportional] {
            // short: output and stock are all sold, nothing is carried
            let (mut m, _) = one();
            order(&mut m, G, 1.0, 2.0, 1.0, 5.0);
            let mut fill = vec![[-1.0; 2]; N_GOODS];
            m.clear(rationing, &mut fill);
            assert_eq!((m.sales[G], m.inventory[G], m.demand[G]), (3.0, 0.0, 6.0));
            assert_eq!(fill[G][0] * 1.0 + fill[G][1] * 5.0, 3.0);
            // enough: every order is filled from output and stock
            let (mut m, _) = one();
            order(&mut m, G, 2.0, 1.0, 1.0, 1.5);
            m.clear(rationing, &mut fill);
            assert_eq!(fill[G], [1.0, 1.0]);
            assert_eq!((m.sales[G], m.inventory[G], m.demand[G]), (2.5, 0.5, 2.5));
        }
    }

    #[test]
    fn excess_supply_goes_to_inventory() {
        let (mut m, _) = one();
        order(&mut m, G, 1.0, 5.0, 1.0, 1.0);
        let mut fill = vec![[0.0; 2]; N_GOODS];
        m.clear(Rationing::Priority, &mut fill);
        assert_eq!(fill[G], [1.0, 1.0]);
        assert_eq!((m.sales[G], m.inventory[G]), (2.0, 4.0));
        // no orders at all: output goes to stock whole
        order(&mut m, G, 1.0, 2.0, 0.0, 0.0);
        m.clear(Rationing::Proportional, &mut fill);
        assert_eq!(fill[G], [1.0, 1.0]);
        assert_eq!((m.sales[G], m.inventory[G]), (0.0, 3.0));
        // S + (Q - D) keeps S bit for bit when the orders equal output
        let (d_int, d_hh) = (0.1, 0.2);
        order(&mut m, G, 0.7, d_int + d_hh, d_int, d_hh);
        m.clear(Rationing::Priority, &mut fill);
        assert_eq!(m.inventory[G].to_bits(), 0.7f64.to_bits());
    }

    #[test]
    fn priority_fills_intermediate_first() {
        let (mut m, _) = one();
        let mut fill = vec![[0.0; 2]; N_GOODS];
        // intermediate orders exceed what is available: households get nothing
        order(&mut m, G, 0.5, 1.5, 4.0, 3.0);
        m.clear(Rationing::Priority, &mut fill);
        assert_eq!(fill[G], [0.5, 0.0]);
        assert_eq!((m.sales[G], m.inventory[G]), (2.0, 0.0));
        // intermediate filled, households share the rest
        order(&mut m, G, 0.5, 1.5, 1.0, 4.0);
        m.clear(Rationing::Priority, &mut fill);
        assert_eq!(fill[G], [1.0, 0.25]);
        assert_eq!((m.sales[G], m.inventory[G]), (2.0, 0.0));
        // no household orders while intermediate users are short
        order(&mut m, G, 0.0, 1.0, 4.0, 0.0);
        m.clear(Rationing::Priority, &mut fill);
        assert_eq!(fill[G], [0.25, 1.0]);
    }

    #[test]
    fn proportional_fills_one_ratio() {
        let (mut m, _) = one();
        let mut fill = vec![[0.0; 2]; N_GOODS];
        order(&mut m, G, 0.5, 2.5, 1.0, 5.0);
        m.clear(Rationing::Proportional, &mut fill);
        assert_eq!(fill[G], [0.5, 0.5]);
        assert_eq!((m.sales[G], m.inventory[G]), (3.0, 0.0));
    }

    /// ADR 0530's soft fills under `Priority`: the two classes never buy more than is
    /// available, the fills approach the hard ones as `tau` falls, their tangents match central
    /// differences, and with the switch set `clear` sells what they fill. `Proportional` keeps
    /// the hard fill.
    #[test]
    fn soft_fills_conserve_goods_and_approach_the_hard_fills() {
        let cases = [
            (2.0, 1.6, 2.0),
            (2.0, 2.5, 3.0),
            (2.0, 0.5, 0.7),
            (2.0, 0.0, 3.0),
        ];
        for (avail, d_int, d_hh) in cases {
            let hard = Rationing::Mixed.fill(avail, d_int, d_hh);
            for tau in [1e-2, 1e-3, 1e-4] {
                let f = Rationing::Priority.fill_soft(avail, d_int, d_hh, tau);
                assert!(
                    f[0] * d_int + f[1] * d_hh <= avail,
                    "{avail} {d_int} {d_hh} {tau}"
                );
                for c in 0..2 {
                    assert!((f[c] - hard[c]).abs() <= 2.0 * tau, "{f:?} {hard:?} {tau}");
                }
            }
            let x = Dual::<1>::var(avail, 0);
            let f = Rationing::Mixed.fill_soft(x, Dual::cst(d_int), Dual::cst(d_hh), 1e-2);
            for c in 0..2 {
                let h = 1e-6;
                let at = |a: f64| Rationing::Mixed.fill_soft(a, d_int, d_hh, 1e-2)[c];
                let fd = (at(avail + h) - at(avail - h)) / (2.0 * h);
                assert!(
                    (f[c].d[0] - fd).abs() <= 1e-6 * fd.abs().max(1.0),
                    "{f:?} {fd}"
                );
            }
            assert_eq!(
                Rationing::Proportional.fill_soft(avail, d_int, d_hh, 1e-2),
                Rationing::Proportional.fill(avail, d_int, d_hh)
            );
        }
        let (mut m, _) = one();
        m.smooth = Some(1e-2);
        let mut fill = vec![[0.0; 2]; N_GOODS];
        order(&mut m, G, 0.5, 1.5, 1.6, 2.0);
        m.clear(Rationing::Priority, &mut fill);
        let sold = fill[G][0] * 1.6 + fill[G][1] * 2.0;
        assert_eq!((m.sales[G], m.inventory[G]), (sold, 2.0 - sold));
    }

    /// Under `Priority` the essential part of the household orders comes first, then intermediate users, then the other household
    /// orders; the other rules, and orders that can all be filled, leave it out (RFC 0720).
    #[test]
    fn essential_orders_come_first() {
        let p = Rationing::Priority;
        // (available, intermediate, household, essential) and the units each class gets
        for (a, i, h, e, want) in [
            (10.0, 4.0, 5.0, 2.0, [4.0, 5.0]),
            (6.0, 4.0, 5.0, 2.0, [4.0, 2.0]),
            (8.0, 4.0, 5.0, 2.0, [4.0, 4.0]),
            (5.0, 4.0, 5.0, 2.0, [3.0, 2.0]),
            (1.0, 4.0, 5.0, 2.0, [0.0, 1.0]),
            (1.0, 0.0, 5.0, 2.0, [0.0, 1.0]),
            (0.0, 4.0, 5.0, 2.0, [0.0, 0.0]),
            (3.0, 4.0, 5.0, 9.0, [0.0, 3.0]),
        ] {
            let f = p.fill_first::<f64>(a, i, h, e);
            for (got, want) in [(f[0] * i, want[0]), (f[1] * h, want[1])] {
                assert!((got - want).abs() < 1e-15, "{a} {i} {h} {e}: {f:?}");
            }
            for r in [Rationing::Mixed, Rationing::Proportional] {
                assert_eq!(r.fill_first(a, i, h, e), r.fill(a, i, h));
            }
            assert_eq!(p.fill_first(a, i, h, 0.0), p.fill(a, i, h));
        }
    }

    /// Mixed proportional/priority rationing of Pichler and Farmer (2022, Algorithm 2, eqs.
    /// (12) and (15)) at an origin with A = S + Q: intermediate users are filled pro rata at
    /// min(1, A / D_int), households take the residual max(A - D_int, 0) / D_hh. Without
    /// essential consumption levels (P4), Priority fills the same.
    #[test]
    fn mixed_rationing_matches_definition() {
        let mut fill = vec![[0.0; 2]; N_GOODS];
        // A = 0.5 + 1.5 = 2 against intermediate orders 1.6: filled, households share 0.4
        // of 2.0; against 2.5: r = 0.8, households get nothing
        for (int, hh, want) in [(1.6, 2.0, [1.0, 0.2]), (2.5, 3.0, [0.8, 0.0])] {
            for rationing in [Rationing::Mixed, Rationing::Priority] {
                let (mut m, _) = one();
                order(&mut m, G, 0.5, 1.5, int, hh);
                m.clear(rationing, &mut fill);
                for c in 0..2 {
                    assert!((fill[G][c] - want[c]).abs() < 1e-15, "{rationing:?} {c}");
                }
                assert_eq!((m.sales[G], m.inventory[G]), (2.0, 0.0));
            }
        }
        // no household orders: the intermediate fill alone
        let (mut m, _) = one();
        order(&mut m, G, 0.0, 1.0, 4.0, 0.0);
        m.clear(Rationing::Mixed, &mut fill);
        assert_eq!(fill[G], [0.25, 1.0]);
    }

    /// What `clear` must leave at one traded cell with stock `s`, output `q` and orders
    /// `d_int`, `d_hh` (#911), given the fills it wrote: demand is the orders, sales the short
    /// side, the stock carried the rest of what was available, the fills in [0, 1] and paying
    /// for the sales, and the shortfall shared as `rationing` says. `None` when it holds.
    fn clearing_violation(
        rationing: Rationing,
        cell: [f64; 4],
        fill: [f64; 2],
        m: &Markets,
        g: usize,
    ) -> Option<String> {
        let [s, q, d_int, d_hh] = cell;
        let (avail, d) = (s + q, d_int + d_hh);
        let (sold, carried) = (m.sales[g], m.inventory[g]);
        let scale = 1e-12 * (avail + d).max(1.0);
        let short = d > avail;
        let shared = match rationing {
            _ if !short => fill == [1.0, 1.0],
            Rationing::Proportional => fill[0] == fill[1],
            // intermediate users first: households get something only once they are filled,
            // and a class with no orders is filled
            Rationing::Priority | Rationing::Mixed => {
                (d_hh == 0.0 || fill[1] == 0.0 || fill[0] == 1.0)
                    && (d_int > 0.0 || fill[0] == 1.0)
                    && (d_hh > 0.0 || fill[1] == 1.0)
            }
        };
        let bad = m.demand[g] != d
            || sold != d.min(avail)
            || carried < 0.0
            || (carried - (avail - sold)).abs() > scale
            || (short && carried != 0.0)
            || fill.iter().any(|f| !(0.0..=1.0).contains(f))
            || (fill[0] * d_int + fill[1] * d_hh - sold).abs() > scale
            || !shared;
        bad.then(|| {
            format!("{rationing:?} {cell:?}: fill {fill:?}, sales {sold}, carried {carried}")
        })
    }

    #[test]
    fn clearing_check_names_a_planted_violation() {
        let (mut m, _) = one();
        let cell = [0.5, 1.5, 1.0, 4.0];
        order(&mut m, G, cell[0], cell[1], cell[2], cell[3]);
        let mut fill = vec![[0.0; 2]; N_GOODS];
        m.clear(Rationing::Mixed, &mut fill);
        let check = |r, m: &Markets, f| clearing_violation(r, cell, f, m, G);
        assert_eq!(check(Rationing::Mixed, &m, fill[G]), None);
        m.sales[G] += 0.25;
        assert!(check(Rationing::Mixed, &m, fill[G]).is_some());
        m.sales[G] -= 0.25;
        m.inventory[G] = 0.25;
        assert!(check(Rationing::Mixed, &m, fill[G]).is_some());
        m.inventory[G] = 0.0;
        assert!(check(Rationing::Mixed, &m, [1.0, 0.3]).is_some());
        // a proportional fill under priority rationing shares the shortfall wrongly
        let mut m = Markets::new(1, &Goods::p2());
        order(&mut m, G, cell[0], cell[1], cell[2], cell[3]);
        m.clear(Rationing::Proportional, &mut fill);
        assert_eq!(check(Rationing::Proportional, &m, fill[G]), None);
        assert!(check(Rationing::Priority, &m, fill[G]).is_some());
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(512))]

        /// #911: every rationing clears every traded cell (`clearing_violation`), and a local
        /// cell sells the short side of output and orders with the rest spoiled.
        #[test]
        fn clearing_holds_its_identities(
            cell in proptest::array::uniform4(0.0f64..1e6),
            zero in 0usize..5,
            local in proptest::array::uniform2(0.0f64..1e6),
        ) {
            let mut cell = cell;
            // an empty stock, output or order class, or none at all
            if zero < 4 {
                cell[zero] = 0.0;
            }
            for rationing in [Rationing::Priority, Rationing::Proportional, Rationing::Mixed] {
                let mut m = Markets::new(1, &Goods::p2());
                order(&mut m, G, cell[0], cell[1], cell[2], cell[3]);
                let mut fill = vec![[-1.0; 2]; N_GOODS];
                m.clear(rationing, &mut fill);
                proptest::prop_assert_eq!(fill[G], rationing.fill(cell[0] + cell[1], cell[2], cell[3]));
                let bad = clearing_violation(rationing, cell, fill[G], &m, G);
                proptest::prop_assert!(bad.is_none(), "{}", bad.unwrap_or_default());
            }
            let mut m = Markets::new(1, &Goods::p2());
            let [q, d] = local;
            m.supply[L] = q;
            m.demand[L] = d;
            let mut spoiled = vec![-1.0; N_GOODS];
            m.clear_local(&mut spoiled);
            proptest::prop_assert_eq!(m.sales[L], q.min(d));
            proptest::prop_assert!((m.sales[L] + spoiled[L] - q).abs() <= 1e-12 * q.max(1.0));
            proptest::prop_assert_eq!(m.inventory[L], 0.0);
        }
    }

    #[test]
    fn origin_clearing_leaves_local_and_inactive_cells_alone() {
        let mut m = Markets::new(2, &Goods::p2());
        order(&mut m, G, 0.0, 1.0, 1.0, 1.0);
        order(&mut m, N_GOODS + G, 0.0, 1.0, 1.0, 1.0);
        order(&mut m, L, 0.0, 1.0, 1.0, 1.0);
        m.active[N_GOODS + G] = false;
        let mut fill = vec![[-1.0; 2]; 2 * N_GOODS];
        m.clear(Rationing::Priority, &mut fill);
        assert_eq!(fill[G], [1.0, 0.0]);
        assert_eq!((fill[N_GOODS + G], fill[L]), ([-1.0; 2], [-1.0; 2]));
        assert_eq!((m.sales[N_GOODS + G], m.sales[L]), (0.0, 0.0));
    }

    #[test]
    fn round_trips_through_snapshot_bytes() {
        let mut m = Markets::new(2, &Goods::p2());
        set(&mut m, G, 1.0, 2.0, 3.0);
        m.active[5] = false;
        clear(&mut m);
        order(&mut m, N_GOODS + G, 0.5, 1.0, 2.0, 0.25);
        let mut e = Encoder::default();
        m.encode(&mut e);
        let bytes = e.into_bytes();
        let mut d = Decoder::new(&bytes);
        let back = Markets::decode(&mut d, &Goods::p2()).unwrap();
        d.finish().unwrap();
        assert_eq!(back, m);
        assert_eq!(canonical(3, &back), canonical(3, &m));
    }

    #[test]
    fn decode_rejects_mismatched_lengths() {
        let mut e = Encoder::default();
        e.f64s(&[1.0; N_GOODS]);
        for _ in 0..6 {
            e.f64s(&[0.0; N_GOODS]);
        }
        e.bools(&[true; 3]);
        e.u32s(&[0; N_GOODS]);
        let bytes = e.into_bytes();
        assert!(Markets::decode(&mut Decoder::new(&bytes), &Goods::p2()).is_err());
    }
}
