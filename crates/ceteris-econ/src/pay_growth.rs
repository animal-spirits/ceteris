//! What people expect their pay to gain on prices (RFC 0703, `section.pay_growth`). Without it only a shortage of workers lifts real
//! pay, so where workers make more each year, more of them must have work than at rest, for as long as it lasts. With it pay rises
//! by [`HEARD`] of what a worker makes more and the rest of what people are used to, the average of the gains they have seen
//! (Ball and Moffitt 2001).

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// P345, the part of the growth of what a worker makes that reaches pay at once: the rest is what people are used to (Ball and Moffitt
/// 2001, table 1, United States, 1962 to 1995).
pub const HEARD: f64 = 0.4;

/// P346, what is left after a year of the weight of a gain in what people are used to (the same, estimated).
pub const KEPT: f64 = 0.515;

/// Marks the section in a snapshot.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F5B;

/// What the people of each country expect. Empty until its first month is over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PayGrowth {
    /// The gain a month that they are used to, a log.
    pub used_to: Vec<f64>,
    /// Log of pay over prices at the end of the last month; with `section.anchored_expectations` of pay alone.
    pub(crate) pay: Vec<f64>,
    /// Log of what a worker could make then.
    makes: Vec<f64>,
    /// The gain that they ask for next month, a log.
    pub asked: Vec<f64>,
}

impl PayGrowth {
    /// The first month, whose end finds `pay` over prices and what a worker `makes`, logs: people are used to what a worker makes
    /// more in a year, `paces`.
    pub fn open(paces: &[f64], makes: Vec<f64>, pay: Vec<f64>) -> Self {
        let used_to: Vec<f64> = paces.iter().map(|p| p / 12.0).collect();
        Self {
            asked: used_to.clone(),
            used_to,
            pay,
            makes,
        }
    }

    /// The end of a month, as [`PayGrowth::open`] finds the first, in which people `expected` prices to rise by so much, a log, beside
    /// what `pay` counts. A country without prices or people has nothing to learn from.
    pub fn step(&mut self, makes: Vec<f64>, pay: Vec<f64>, expected: &[f64]) {
        let new = 1.0 - libm::pow(KEPT, 1.0 / 12.0);
        for c in 0..pay.len() {
            let gain = pay[c] - self.pay[c] - expected[c];
            let more = makes[c] - self.makes[c];
            if gain.is_finite() && more.is_finite() {
                self.used_to[c] += new * (gain - self.used_to[c]);
                self.asked[c] = HEARD * more + (1.0 - HEARD) * self.used_to[c];
            }
        }
        (self.pay, self.makes) = (pay, makes);
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        for x in [&self.used_to, &self.pay, &self.makes, &self.asked] {
            e.f64s(x);
        }
    }

    /// Reads the section `encode` writes, for `n` countries.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("pay growth tag".into()));
        }
        let x = Self {
            used_to: d.f64s()?,
            pay: d.f64s()?,
            makes: d.f64s()?,
            asked: d.f64s()?,
        };
        let lengths = [&x.used_to, &x.pay, &x.makes, &x.asked].map(Vec::len);
        if lengths != [0; 4] && lengths != [n; 4] {
            return Err(DecodeError("pay growth does not fit".into()));
        }
        Ok(x)
    }
}

impl crate::world::EconWorld {
    /// Log of the mean pay in each country, over its prices unless people judge it by the prices that they expect
    /// (`section.anchored_expectations`, RFC 0707).
    pub(crate) fn pay_judged(&self) -> Vec<f64> {
        let prices = if self.anchored_expectations {
            vec![1.0; self.inputs.n_countries()]
        } else {
            self.price_levels(&self.layout.country_provinces)
        };
        (self.layout.country_provinces.iter().zip(prices))
            .map(|(own, price)| {
                let (mut paid, mut people) = (0.0, 0.0);
                for &i in own {
                    let n = self.people.supply[i as usize];
                    paid += n * self.wage[i as usize];
                    people += n;
                }
                libm::log(paid / people / price)
            })
            .collect()
    }
}

impl<T: ceteris_core::real::Real> crate::world::EconWorld<T> {
    /// The trend a month that the prices and pay of province `i` are measured against, a log.
    pub(crate) fn price_trend_at(&self, i: usize) -> f64 {
        (self.monetary.as_ref()).map_or(0.0, |m| m.trend(self.inputs.country_of(i)) / 12.0)
    }

    /// The gain on prices that people ask for this month in province `i`, a log.
    pub(crate) fn pay_asked(&self, i: usize) -> f64 {
        (self.pay_growth.as_ref()).map_or(0.0, |x| {
            let c = self.inputs.country_of(i);
            x.asked.get(c).copied().unwrap_or(0.0)
        })
    }
}
