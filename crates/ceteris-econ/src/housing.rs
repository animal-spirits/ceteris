//! House prices and home building by province (P5 Branch F2; DESIGN 9.10; ADR 0040; RFC 0611). A province's
//! house price, relative to consumer prices and to the base, moves toward what its people would pay for the homes there are,
//! and keeps a part of its last change, so it overshoots. Builders start more homes where homes are dear.
//! Off by default; `section.housing` switches it on over the order rule of 7.4.

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Opens the housing section of a snapshot, which follows the firms one.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F20;

/// P237, the elasticity of house prices to real income a head: the middle of 1.53 to 1.65 (Geng 2018, 20
/// OECD countries, 1990 to 2016).
pub const INCOME: f64 = 1.6;

/// P238, the elasticity of house prices to homes a head, less than 0: the middle of 0.94 to 1.32 (Geng 2018).
pub const STOCK: f64 = 1.1;

/// P239, the fall of the log house price per unit of the real mortgage rate: the middle of 1.8 to 2.8 (Geng 2018).
pub const RATE: f64 = 2.3;

/// P171, the elasticity of building to the house price: the middle of 0.2 in Switzerland to 1.6 in the United States
/// (Geng 2018).
pub const SUPPLY: f64 = 0.9;

/// P248, the fall of what people would pay, a log, per unit of a home's value that a limit takes off what may be lent on
/// it: 9% for 10 points in Ireland's boom and bust (Lyons 2018).
pub const CREDIT: f64 = 0.9;

/// The elasticity of house prices to what income a head gains by growth that lasts: with it homes are worth the same part of income
/// however long a country grows, as people spend the same part of it on them (Davis and Ortalo-Magne 2011; ADR 1302). Prices then
/// rise by 1 / (1 + P171) for each log unit of income and homes by the rest.
const LASTING: f64 = (1.0 + STOCK * SUPPLY) / (1.0 + SUPPLY);

/// P240, homes completed in a year over the homes there are, at the base: 1.61 of 112.3 million in the United States in 2000
/// (HUD, U.S. Housing Market Conditions, winter 2000 and summer 2001).
pub const RENEWAL: f64 = 0.0143;

/// P241, the part of a month's change of the log house price that carries on into the next, and P242, the part of
/// the gap to what people would pay that closes in a month. Together they give the correlation of price changes over
/// one, three and five years with the changes before them, 0.71, 0.27 and -0.32 in 115 metropolitan areas of the
/// United States from 1980 to 2005 (Glaeser and Gyourko 2006, Table 2), where what people would pay is a random walk.
pub const MOMENTUM: f64 = 0.985;
/// P242, see [`MOMENTUM`].
pub const CORRECTION: f64 = 0.0016;

/// P243, home building over GDP at the base: the mean of 12 countries in 2000 (OECD national accounts, UK Housing
/// Review 2005/2006, Table 8).
pub const DWELLINGS: f64 = 0.048;

/// The least income a head over the base that prices answer to: below it a province has all but stopped earning.
const FLOOR: f64 = 0.01;

/// The housing of every province (`EconWorld::housing`). Numbers relative to the base, so 0 in logs and 1 in ratios
/// there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Housing {
    /// The good whose enterprises own the homes.
    pub services: usize,
    /// Log house price over consumer prices.
    pub price: Vec<f64>,
    /// Its change in the last month.
    pub change: Vec<f64>,
    /// Homes.
    pub stock: Vec<f64>,
    /// Per province: the part of its service enterprises' orders for structures that is homes.
    pub share: Vec<f64>,
    /// Per province, set by the first month: real income, people and the real mortgage rate.
    pub(crate) income: Vec<f64>,
    persons: Vec<f64>,
    pub(crate) rate: Vec<f64>,
}

impl Housing {
    /// Every province at its base, homes `share` of the structures that its enterprises of the good
    /// `services` order.
    pub fn new(services: usize, share: Vec<f64>) -> Self {
        let n = share.len();
        Self {
            services,
            price: vec![0.0; n],
            change: vec![0.0; n],
            stock: vec![1.0; n],
            share,
            ..Self::default()
        }
    }

    /// One month, on each province's real income, its people, its real mortgage rate and what a limit takes off the part of
    /// a home's value that may be lent on it. `grown` is the log of what growth that lasts has added to each province's income a head. The
    /// first month sets the base. A province with no income or people at the base stays there.
    pub fn step(
        &mut self,
        income: &[f64],
        persons: &[f64],
        rate: &[f64],
        limit: &[f64],
        grown: &[f64],
    ) {
        if self.income.is_empty() {
            self.income = income.to_vec();
            self.persons = persons.to_vec();
            self.rate = rate.to_vec();
            return;
        }
        for r in 0..self.price.len() {
            let (base, heads) = (self.income[r], self.persons[r]);
            if !(base > 0.0 && heads > 0.0 && persons[r] > 0.0) {
                continue;
            }
            let people = persons[r] / heads;
            let earned = (income[r] / base / people).max(FLOOR);
            let paid = INCOME * (libm::log(earned) - grown[r]) + LASTING * grown[r]
                - STOCK * libm::log(self.stock[r] / people)
                - RATE * (rate[r] - self.rate[r])
                - CREDIT * limit[r];
            self.change[r] = MOMENTUM * self.change[r] + CORRECTION * (paid - self.price[r]);
            self.stock[r] += RENEWAL / 12.0 * (self.starts(r) - self.stock[r]);
            self.price[r] += self.change[r];
        }
    }

    /// Homes started in province `r` over the base.
    pub fn starts(&self, r: usize) -> f64 {
        libm::exp(SUPPLY * self.price[r])
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.u32(self.services as u32);
        for v in [
            &self.price,
            &self.change,
            &self.stock,
            &self.share,
            &self.income,
            &self.persons,
            &self.rate,
        ] {
            e.f64s(v);
        }
    }

    /// Reads the section `encode` writes.
    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("housing tag".into()));
        }
        let services = d.u32()? as usize;
        let mut next = || d.f64s();
        let h = Self {
            services,
            price: next()?,
            change: next()?,
            stock: next()?,
            share: next()?,
            income: next()?,
            persons: next()?,
            rate: next()?,
        };
        let n = h.price.len();
        let own = [&h.change, &h.stock, &h.share];
        let base = [&h.persons, &h.rate];
        if own.iter().any(|v| v.len() != n)
            || base.iter().any(|v| v.len() != h.income.len())
            || ![0, n].contains(&h.income.len())
        {
            return Err(DecodeError("housing lengths".into()));
        }
        Ok(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One province whose people from the second month on would pay `gain` more, in logs, and its log price by month.
    fn after(gain: f64, months: usize) -> (Housing, Vec<f64>) {
        let mut h = Housing::new(0, vec![1.0]);
        h.step(&[1.0], &[1.0], &[0.0], &[0.0], &[0.0]);
        let income = [libm::exp(gain / INCOME)];
        let price = (0..months)
            .map(|_| {
                h.step(&income, &[1.0], &[0.0], &[0.0], &[0.0]);
                h.price[0]
            })
            .collect();
        (h, price)
    }

    /// The correlation of price changes with those before them over one, three and five years is that of Glaeser and
    /// Gyourko (2006, Table 2) where demand is a random walk and 7.5% of the variance of a year's change is noise.
    #[test]
    fn price_changes_correlate_as_in_the_data() {
        let (_, p) = after(0.01, 2400);
        let at = |t: i64| if t < 0 { 0.0 } else { p[t as usize] / 0.01 };
        // the response to one innovation is the moving average of the whole series
        let change = |t: i64, k: i64| at(t) - at(t - k);
        let of = |k: i64, lag: i64| -> f64 {
            (lag..p.len() as i64)
                .map(|t| change(t, k) * change(t - lag, k))
                .sum()
        };
        let noise = 0.075 * of(12, 0);
        for (years, target) in [(1, 0.71), (3, 0.27), (5, -0.32)] {
            let k = 12 * years;
            let rho = (of(k, k) - noise) / (of(k, 0) + 2.0 * noise);
            assert!((rho - target).abs() < 0.03, "{years} years: {rho}");
        }
    }

    /// A lasting rise of what people would pay overshoots by half after six years and settles below it, once more homes stand.
    #[test]
    fn a_price_overshoots_and_building_brings_it_down() {
        let (h, p) = after(0.01, 2400);
        let peak = p.iter().copied().fold(0.0, f64::max);
        let when = p.iter().position(|&x| x == peak).unwrap();
        assert!((0.0145..0.0157).contains(&peak), "{peak}");
        assert!((70..85).contains(&when), "{when}");
        // price q and homes h at rest: h = exp(SUPPLY q), q = gain - STOCK ln h
        let rest = 0.01 / (1.0 + STOCK * SUPPLY);
        assert!((p[2399] - rest).abs() < 5e-5, "{}", p[2399]);
        assert!((libm::log(h.stock[0]) - SUPPLY * rest).abs() < 5e-5);
    }

    /// Where income a head grows for as long as the run lasts, homes stay worth the same part of it, and prices rise by a little more than
    /// half as much as income.
    #[test]
    fn homes_keep_their_part_of_a_growing_income() {
        let mut h = Housing::new(0, vec![1.0]);
        let year = 0.02;
        let mut parts = Vec::new();
        for month in 0..=2400 {
            let grown = year / 12.0 * f64::from(month);
            h.step(&[libm::exp(grown)], &[1.0], &[0.0], &[0.0], &[grown]);
            parts.push(h.price[0] + libm::log(h.stock[0]) - grown);
        }
        // homes follow prices with a lag, so the part settles below what it was
        assert!(
            (parts[2400] - parts[1200]).abs() < 0.03,
            "{} {}",
            parts[1200],
            parts[2400]
        );
        assert!(parts.iter().all(|x| x.abs() < 0.6));
        let rise = (h.price[0] - year * 200.0 / (1.0 + SUPPLY)) / (year * 200.0);
        assert!(rise.abs() < 0.1, "{rise}");
    }

    /// People who arrive pay more for the homes there are, dearer mortgages lower prices, and a province at rest stays there.
    #[test]
    fn people_and_rates_move_prices() {
        let mut h = Housing::new(0, vec![1.0; 4]);
        h.step(&[1.0; 4], &[1.0; 4], &[0.05; 4], &[0.0; 4], &[0.0; 4]);
        for _ in 0..24 {
            h.step(
                &[1.0, 1.1, 1.0, 0.0],
                &[1.0, 1.1, 1.0, 0.0],
                &[0.05, 0.05, 0.06, 0.05],
                &[0.0; 4],
                &[0.0; 4],
            );
        }
        assert_eq!(h.price[0], 0.0);
        assert!(h.price[1] > 0.0 && h.starts(1) > 1.0);
        // 40% of 2.3 points in two years
        assert!((-0.0100..-0.0085).contains(&h.price[2]), "{}", h.price[2]);
        assert_eq!(h.price[3], 0.0);
    }
}
