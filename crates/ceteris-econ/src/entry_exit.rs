//! Firm entry and exit in each enterprise cell (P5 Branch D2; DESIGN 7.4; ADR 0202 as amended by RFC
//! 0590). A cell is a mass of firms with Pareto productivity. Its state is relative to the base: the count
//! of firms, and their size, the sum of `phi^(sigma - 1)` over them, which is what they can
//! sell. A cell's productivity moves with its size at an estimated scale elasticity. Off by default;
//! `section.entry_exit` switches it on.
//!
//! Interest rates discount an entrant's value (RFC 0605).

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the entry and exit section of a snapshot, which follows the banks one.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F0F;

/// P219, the share of firms that die in a quarter whatever their profit (Bilbiie, Ghironi and Melitz 2012). In Canada 10.8%
/// of the firms are new in a year and 9.0% close within it, 2000 to 2008 (Ciobanu and Wang 2012; RFC 0668).
pub const DEATH: f64 = 0.025;

/// P220, a quarter's growth in firms per unit of the value of an entrant over its cost, near the base: 0.389
/// over two years per unit of Tobin's Q (Gutierrez and Philippon 2019, Table 1, 1974 to 1998).
pub const ENTRY: f64 = 0.389 / 8.0;

/// The value of an entrant over its cost at the base, `v0`: the root of `ENTRY v0 ln v0 = DEATH`, where
/// entrants replace the firms that die.
pub const BASE_VALUE: f64 = 1.431_961_455_182_315_7;

/// Pareto exponent of firms' sales, `k / (sigma - 1)` (Axtell 2001; ADR 0202).
pub const ZIPF: f64 = 1.05;

/// P221, the scale elasticity of a manufacturing good times its trade elasticity: the mean of the 15 industries of
/// Bartelme, Costinot, Donaldson and Rodriguez-Clare (2025, Table 1). Below 1, so the equilibrium is
/// unique (Kucheryavyy, Lyn and Rodriguez-Clare 2024).
pub const SCALE: f64 = 0.89;

/// P231, how much of a change in the country's real cost of capital reaches the rate that entrants discount at, a
/// quarter. An entrant's value lasts about seven years, and Treasury yields of five and ten years move by 0.28 and 0.13 of a
/// surprise in the policy rate (Gurkaynak, Sack and Swanson 2005, Table 5).
pub const PASS_THROUGH: f64 = 0.2;

/// P317, the share of a month's surprise in surplus over the wage by which entrants move the return they expect. Firms that
/// learn from all they have seen have 0.004 to 0.006 (Poledna et al. 2023, on their sample; RFC 0671).
pub const GAIN: f64 = 0.006;

/// The largest rise of the cutoff in a quarter: a cell without surplus keeps its largest firms.
const MAX_RISE: f64 = 1e3;

/// Months per step.
const QUARTER: u32 = 3;

/// One enterprise cell, relative to its base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// Firms.
    pub count: f64,
    /// Sum of `phi^(sigma - 1)` over them.
    pub size: f64,
    /// Lower bound of `phi^(sigma - 1)` among them.
    pub bound: f64,
    /// Share of the firms that would have closed but for their banks.
    pub zombies: f64,
    /// Expected surplus over the wage, the return that draws entrants.
    pub expected: f64,
    /// Share of the size that closed in the last quarter, but for the firms whose debt was written off,
    /// over the share that dies whatever its profit ([`DEATH`]).
    pub closures: f64,
    /// Value of a unit of expected surplus to an entrant, at its country's discount rate over the base's.
    pub worth: f64,
}

impl Cell {
    /// The base state.
    pub const BASE: Self = Self {
        count: 1.0,
        size: 1.0,
        bound: 1.0,
        zombies: 0.0,
        expected: 1.0,
        closures: 1.0,
        worth: 1.0,
    };

    /// Entrants in a quarter: `ENTRY v0 ln v` of the size, `v` the value of an entrant over its cost, none
    /// below 1. It grows with `v` at the estimated rate [`ENTRY`] at the base and more slowly far above it, which
    /// the estimates' industries do not reach.
    pub fn entrants(&self) -> f64 {
        let value = BASE_VALUE * self.worth * (self.expected / self.size).max(0.0);
        ENTRY * BASE_VALUE * self.size * libm::log(value.max(1.0))
    }

    /// One quarter. `failed` is the share of firms whose debt was written off, `rolled` the share whose debt
    /// their banks rolled over, `forbearance` the banks' `z_b` (ADR 0368).
    ///
    /// The least productive firm that covers its fixed cost has `phi^(sigma - 1)` in proportion to the wage
    /// times `size` over the surplus. Firms below it close, but for the share `forbearance` of them. A
    /// closed bottom share `1 - rho^-ZIPF` holds only `1 - rho^(1 - ZIPF)` of the size. Entrants have the
    /// base's productivity.
    pub fn step(self, failed: f64, rolled: f64, forbearance: f64) -> Self {
        let cutoff = if self.expected > 0.0 {
            self.size / self.expected
        } else {
            f64::INFINITY
        };
        let rise = (cutoff / self.bound).clamp(1.0, MAX_RISE);
        let closing = 1.0 - libm::pow(rise, -ZIPF);
        let shrinking = 1.0 - libm::pow(rise, 1.0 - ZIPF);
        let alive = (1.0 - DEATH) * (1.0 - failed);
        let count = self.count * alive * (1.0 - closing * (1.0 - forbearance));
        let size = self.size * alive * (1.0 - shrinking * (1.0 - forbearance));
        let entrants = self.entrants();
        let renewed = entrants / (count + entrants);
        Self {
            count: count + entrants,
            size: size + entrants,
            bound: libm::pow(self.bound * rise, 1.0 - renewed),
            zombies: rolled + (1.0 - rolled) * closing * forbearance,
            expected: self.expected,
            closures: (1.0 - (1.0 - DEATH) * (1.0 - shrinking * (1.0 - forbearance))) / DEATH,
            worth: self.worth,
        }
    }
}

/// Firm entry and exit of every enterprise (`EconWorld::firms`).
#[derive(Clone, Debug, PartialEq)]
pub struct Firms {
    /// Per enterprise.
    pub cells: Vec<Cell>,
    /// Per enterprise: its scale elasticity, 0 outside manufacturing.
    pub scale: Vec<f64>,
    /// Quarterly expectation gain.
    pub gain: f64,
    /// Months observed since the last step.
    months: u32,
    /// Per enterprise: the months' surplus over the wage, summed.
    returns: Vec<f64>,
    /// Per enterprise: the share of firms no month's write-offs closed.
    solvent: Vec<f64>,
    /// Per country: the months' real cost of capital, annual, summed.
    cost: Vec<f64>,
    /// Per country: the rate entrants discount at, now and at the first step, which sets it.
    rate: Vec<f64>,
    base_rate: Vec<f64>,
}

impl Firms {
    /// Every cell at its base, with scale elasticities `scale` and monthly expectation gain `gain` ([`GAIN`]),
    /// in `countries` countries.
    pub fn new(scale: Vec<f64>, gain: f64, countries: usize) -> Self {
        let n = scale.len();
        Self {
            cells: vec![Cell::BASE; n],
            scale,
            gain: 1.0 - libm::pow(1.0 - gain, f64::from(QUARTER)),
            months: 0,
            returns: vec![0.0; n],
            solvent: vec![1.0; n],
            cost: vec![0.0; countries],
            rate: Vec::new(),
            base_rate: Vec::new(),
        }
    }

    /// Enterprise `e`'s factor on A.
    pub fn factor(&self, e: usize) -> f64 {
        if self.scale[e] == 0.0 {
            1.0
        } else {
            libm::pow(self.cells[e].size, self.scale[e])
        }
    }

    /// Adds a month: per enterprise, its surplus over the wage relative to the base and the share of its
    /// firms whose debt was written off; per country, its real cost of capital, annual.
    pub fn observe(&mut self, returns: &[f64], failed: &[f64], cost: &[f64]) {
        self.months += 1;
        for (sum, x) in self.returns.iter_mut().zip(returns) {
            *sum += x;
        }
        for (s, f) in self.solvent.iter_mut().zip(failed) {
            *s *= 1.0 - f;
        }
        for (sum, r) in self.cost.iter_mut().zip(cost) {
            *sum += r;
        }
    }

    /// The quarterly step on the months observed: `rolled` and `forbearance` per enterprise as
    /// [`Cell::step`] reads them, and its country in `country`.
    pub fn step(&mut self, rolled: &[f64], forbearance: &[f64], country: &[usize]) {
        if self.months == 0 {
            return;
        }
        let months = f64::from(self.months);
        let now: Vec<f64> = self.cost.iter().map(|sum| sum / months).collect();
        if self.rate.is_empty() {
            (self.rate, self.base_rate) = (now.clone(), now);
        } else {
            for (rate, x) in self.rate.iter_mut().zip(now) {
                *rate += PASS_THROUGH * (x - *rate);
            }
        }
        let death = 1.0 - libm::pow(1.0 - DEATH, 4.0);
        for (e, cell) in self.cells.iter_mut().enumerate() {
            let mean = self.returns[e] / months;
            cell.expected += self.gain * (mean - cell.expected);
            // a firm's surplus lasts until it dies: worth 1 / (rate + death) of a year's
            let c = country[e];
            cell.worth = (self.base_rate[c] + death) / (self.rate[c] + death);
            *cell = cell.step(1.0 - self.solvent[e], rolled[e], forbearance[e]);
        }
        self.months = 0;
        self.returns.fill(0.0);
        self.solvent.fill(1.0);
        self.cost.fill(0.0);
    }

    /// Writes the snapshot section, [`SNAPSHOT_TAG`] first.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        let column = |f: fn(&Cell) -> f64| self.cells.iter().map(f).collect::<Vec<_>>();
        for v in [
            column(|c| c.count),
            column(|c| c.size),
            column(|c| c.bound),
            column(|c| c.zombies),
            column(|c| c.expected),
            column(|c| c.closures),
            column(|c| c.worth),
        ] {
            e.f64s(&v);
        }
        e.f64s(&self.scale);
        e.f64s(&self.returns);
        e.f64s(&self.solvent);
        for v in [&self.cost, &self.rate, &self.base_rate] {
            e.f64s(v);
        }
        e.f64(self.gain);
        e.u32(self.months);
    }

    /// Reads the section [`Firms::encode`] wrote.
    ///
    /// # Errors
    ///
    /// Bytes that are not such a section.
    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("entry and exit section tag".into()));
        }
        let columns: Vec<Vec<f64>> = (0..10).map(|_| d.f64s()).collect::<Result<_, _>>()?;
        let n = columns[0].len();
        if columns.iter().any(|c| c.len() != n) {
            return Err(DecodeError(
                "entry and exit columns of unequal length".into(),
            ));
        }
        let [cost, rate, base_rate] = [d.f64s()?, d.f64s()?, d.f64s()?];
        if rate.len() != base_rate.len() || !(rate.is_empty() || rate.len() == cost.len()) {
            return Err(DecodeError("entry and exit rates of unequal length".into()));
        }
        let cells = (0..n)
            .map(|e| Cell {
                count: columns[0][e],
                size: columns[1][e],
                bound: columns[2][e],
                zombies: columns[3][e],
                expected: columns[4][e],
                closures: columns[5][e],
                worth: columns[6][e],
            })
            .collect();
        let [scale, returns, solvent] = [7, 8, 9].map(|i| columns[i].clone());
        Ok(Self {
            cells,
            scale,
            returns,
            solvent,
            cost,
            rate,
            base_rate,
            gain: d.f64()?,
            months: d.u32()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cell whose surplus over the wage, `labour`, does not depend on its firms.
    fn settle(labour: f64) -> Cell {
        let mut c = Cell {
            expected: labour,
            ..Cell::BASE
        };
        for _ in 0..20_000 {
            c = c.step(0.0, 0.0, 0.0);
        }
        c
    }

    #[test]
    fn the_base_is_steady() {
        assert!((Cell::BASE.entrants() - DEATH).abs() < 1e-11);
        let c = settle(1.0);
        assert!((c.count - 1.0).abs() < 1e-9 && (c.size - 1.0).abs() < 1e-9);
        assert!((c.closures - 1.0).abs() < 1e-9);
    }

    #[test]
    fn firms_close_as_often_as_in_canadas_record() {
        // Ciobanu and Wang (2012), Table 1, number of firms, a year: closed and new
        let closed = 1.0 - libm::pow(1.0 - DEATH, 4.0);
        assert!((0.090..0.108).contains(&closed), "{closed}");
    }

    #[test]
    fn free_entry_mass_scales_with_labour_and_not_trade_costs() {
        // trade costs do not enter the entry condition (Melitz nesting)
        for labour in [0.5, 2.0] {
            let c = settle(labour);
            assert!((c.count / labour - 1.0).abs() < 1e-6, "{c:?}");
            assert!((c.size / labour - 1.0).abs() < 1e-6, "{c:?}");
        }
    }

    /// A real rate a point higher takes `1 / (rate + death)` off an entrant's value in the end and P231 of the way in the first
    /// quarter, and firms settle that much fewer; a rate that does not move changes nothing.
    #[test]
    fn a_higher_real_rate_leaves_fewer_firms() {
        let run = |shift: f64, quarters: usize| {
            let mut f = Firms::new(vec![0.0; 2], 0.0, 2);
            for q in 0..=quarters {
                for _ in 0..QUARTER {
                    f.observe(
                        &[1.0; 2],
                        &[0.0; 2],
                        &[0.05 + if q > 0 { shift } else { 0.0 }, 0.05],
                    );
                }
                f.step(&[0.0; 2], &[0.0; 2], &[0, 1]);
            }
            assert!((f.cells[1].size - 1.0).abs() < 1e-9 && f.cells[1].worth == 1.0);
            f.cells[0]
        };
        let base = 0.05 + 1.0 - libm::pow(1.0 - DEATH, 4.0);
        let first = run(0.01, 1).worth;
        assert!((first - base / (base + 0.01 * PASS_THROUGH)).abs() < 1e-12);
        let long = run(0.01, 4000);
        assert!((long.worth - base / (base + 0.01)).abs() < 1e-12);
        assert!((long.size - long.worth).abs() < 1e-6, "{long:?}");
        assert_eq!(run(0.0, 40).worth, 1.0);
    }

    #[test]
    fn cutoff_rise_removes_exactly_the_share() {
        let c = Cell {
            expected: 0.8,
            ..Cell::BASE
        };
        let next = c.step(0.0, 0.0, 0.0);
        let entrants = c.entrants();
        let left = (1.0 - DEATH) * libm::pow(0.8, ZIPF);
        assert!((next.count - entrants - left).abs() < 1e-12);
        // the firms that close are the smallest, a fifth of them with 1% of the sales
        let size = (1.0 - DEATH) * libm::pow(0.8, ZIPF - 1.0);
        assert!((next.size - entrants - size).abs() < 1e-12);
        assert!((next.closures - (1.0 - size) / DEATH).abs() < 1e-9);
    }

    #[test]
    fn zero_bank_gap_gives_no_zombies_and_share_rises_with_it() {
        let c = Cell {
            expected: 0.8,
            ..Cell::BASE
        };
        let z = |b: f64| c.step(0.0, 0.0, b).zombies;
        assert_eq!(z(0.0), 0.0);
        assert!(z(1.0) > z(0.5) && z(0.5) > 0.0);
        assert!(c.step(0.0, 0.0, 1.0).count > c.step(0.0, 0.0, 0.0).count);
    }

    #[test]
    fn a_cell_without_surplus_shrinks_and_comes_back() {
        let mut c = Cell {
            expected: -1.0,
            ..Cell::BASE
        };
        for _ in 0..8 {
            c = c.step(0.0, 0.0, 0.0);
        }
        assert!(c.count < 0.01 && c.size > 0.0 && c.size < 0.7, "{c:?}");
        c.expected = 1.0;
        for _ in 0..400 {
            c = c.step(0.0, 0.0, 0.0);
        }
        assert!(
            (c.size - 1.0).abs() < 1e-3 && (c.count - 1.0).abs() < 1e-2,
            "{c:?}"
        );
    }
}
