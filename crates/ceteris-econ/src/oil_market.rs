//! Oil at a price that the whole world sets, from fields that answer it slowly (RFC 0712, `section.oil_market`). Beside each seller's
//! own step, the price of oil moves everywhere by what would close the gap between what the world uses and what it makes; a field
//! makes what its wells allow, more by [`FIELDS`] log units for each one that its price stands above that of the opening.

use std::sync::Arc;

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use rayon::prelude::*;

use crate::fuel_saving::Fuels;
use crate::inputs::EconInputs;
use crate::named_goods;
use crate::world::EconWorld;

/// P352, by how much less oil the world uses within a month for each log unit of its price (Kilian and Murphy 2014).
pub const USE: f64 = 0.26;

/// By how much the gap in the world's market narrows within a month for each log unit of the price: by what users answer, and fields.
const CLOSED: f64 = USE + FIELD_SPEED * FIELDS;

/// P354, the part of the gap in its stocks that the trade closes in a month (Gorton, Hayashi and Rouwenhorst 2013).
pub const RESTOCKED: f64 = 0.15;

/// P190, the part of the way to the month's use that the use goes by which the trade sizes its stocks: they are held against the mean of
/// the last twelve months (Gorton, Hayashi and Rouwenhorst 2013), whose age is this pace's.
pub const USUAL: f64 = 2.0 / 13.0;

/// P54, by how much more fields make in the end for each log unit of their price (Bornstein, Krusell and Rebelo 2023).
pub const FIELDS: f64 = 0.21;

/// P353, the part of that answer that comes in a month: 0.02 of 0.21.
pub const FIELD_SPEED: f64 = 0.1;

/// Marks the section in a snapshot.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F5F;

/// What fields remember of their prices, one entry for each enterprise that pumps oil.
#[derive(Clone, Debug, PartialEq)]
pub struct OilMarket {
    /// The fields, in the enterprises' order.
    pub(crate) fields: Vec<usize>,
    /// Log of each field's price over its province's consumer prices when the section went on.
    base: Vec<f64>,
    /// Log of what each field makes over what its wells and machines gave at that price.
    answer: Vec<f64>,
    /// The month's use by which the trade sizes its stocks, and how many months of it all stocks hold, those of users too, as at the
    /// first repricing; 0 before it.
    usual: f64,
    months: f64,
    /// By province and oil: log of its price over the consumer prices of the place when the section went on, and log of what firms
    /// burn of it over what they would at that price.
    at_first: Vec<f64>,
    pub(crate) thrift: Vec<f64>,
    /// The last step of the price, which the price index doesn't have until buyers order again.
    step: f64,
}

/// The good whose price the world sets.
fn good(inp: &EconInputs) -> Option<usize> {
    named_goods::one(&inp.goods, &named_goods::CRUDE)
}

/// What firms burn of oil: as pumped and as refined.
fn burnt(inp: &EconInputs) -> Vec<usize> {
    Fuels::of(inp).map_or(Vec::new(), |f| f.oil)
}

fn fields(inp: &EconInputs) -> Vec<usize> {
    let oil = good(inp);
    let makes = &inp.enterprises.good;
    (0..inp.n_enterprises())
        .filter(|&e| oil == Some(usize::from(makes[e])))
        .collect()
}

impl OilMarket {
    /// Each enterprise's answer to its price; `None` for all that are not fields.
    pub(crate) fn answers(&self, n_enterprises: usize) -> Vec<Option<f64>> {
        let mut out = vec![None; n_enterprises];
        for (&e, &x) in self.fields.iter().zip(&self.answer) {
            out[e] = Some(x);
        }
        out
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.base);
        e.f64s(&self.answer);
        e.f64s(&[self.usual, self.months]);
        e.f64(self.step);
        e.f64s(&self.at_first);
        e.f64s(&self.thrift);
    }

    /// Reads the section `encode` writes for a world of `inp`.
    pub fn decode(d: &mut Decoder, inp: &EconInputs) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("oil market tag".into()));
        }
        let (fields, base, answer) = (fields(inp), d.f64s()?, d.f64s()?);
        let (stocks, step) = (d.f64s()?, d.f64()?);
        let (at_first, thrift) = (d.f64s()?, d.f64s()?);
        let fits = |v: &[f64]| v.len() == fields.len() && v.iter().all(|x| x.is_finite());
        let &[usual, months] = stocks.as_slice() else {
            return Err(DecodeError("the stocks of the oil market".into()));
        };
        let kept = stocks.iter().all(|x| x.is_finite() && *x >= 0.0);
        let places = inp.n_provinces() * burnt(inp).len();
        let burn = |v: &[f64]| v.len() == places && v.iter().all(|x| !x.is_nan());
        if !fits(&base)
            || !fits(&answer)
            || !kept
            || !burn(&at_first)
            || !burn(&thrift)
            || !step.is_finite()
        {
            return Err(DecodeError("the oil market does not fit".into()));
        }
        Ok(Self {
            fields,
            base,
            answer,
            usual,
            months,
            at_first,
            thrift,
            step,
        })
    }
}

impl<T: Real + Send + Sync> EconWorld<T> {
    /// Has the world set the price of oil from now on; false where no good is oil.
    pub fn open_oil_market(&mut self) -> bool {
        let fields = fields(&self.inputs);
        if fields.is_empty() {
            return false;
        }
        let at_first = self.dear(&burnt(&self.inputs));
        self.oil_market = Some(OilMarket {
            base: self.real_prices(&fields),
            thrift: vec![0.0; at_first.len()],
            at_first,
            step: 0.0,
            answer: vec![0.0; fields.len()],
            fields,
            usual: 0.0,
            months: 0.0,
        });
        true
    }

    /// Has every field make `by` times what it would from now on, for scenarios.
    pub fn scale_fields(&mut self, by: f64) {
        let fields = fields(&self.inputs);
        let ent = &mut Arc::make_mut(&mut self.inputs).enterprises;
        fields.into_iter().for_each(|e| ent.a[e] *= by);
    }

    /// Has firms burn what they did before the section went on.
    pub(crate) fn close_oil_market(&mut self) {
        if let Some(m) = &mut self.oil_market {
            m.thrift.fill(0.0);
            self.fit_fuel();
            self.oil_market = None;
        }
    }

    /// The consumer prices of a province, on the scale of the price index.
    fn consumer_prices(&self, i: usize) -> f64 {
        let ng = self.inputs.n_goods();
        let row = i * ng..(i + 1) * ng;
        let (mut num, mut den) = (0.0, 0.0);
        for (a, p) in (self.layout.index_weights[row.clone()].iter())
            .zip(&self.price_index[row])
            .filter(|(_, p)| p.is_finite())
        {
            num += a * p.value();
            den += a;
        }
        num / den
    }

    /// Log of each field's price over the consumer prices of its province.
    fn real_prices(&self, fields: &[usize]) -> Vec<f64> {
        let ng = self.inputs.n_goods();
        let ent = &self.inputs.enterprises;
        fields
            .par_iter()
            .map(|&e| {
                let i = ent.province[e] as usize;
                let price = self.markets.price[i * ng + usize::from(ent.good[e])].value();
                libm::log(price / self.consumer_prices(i))
            })
            .collect()
    }

    /// Log of what each oil of `burnt` costs its buyers over the consumer prices of their province, by province and oil; not finite where
    /// none is sold.
    fn dear(&self, burnt: &[usize]) -> Vec<f64> {
        let ng = self.inputs.n_goods();
        (0..self.inputs.n_provinces())
            .into_par_iter()
            .flat_map_iter(|i| {
                let all = self.consumer_prices(i);
                burnt
                    .iter()
                    .map(move |g| libm::log(self.price_index[i * ng + g].value() / all))
            })
            .collect()
    }

    /// A month on: fields close [`FIELD_SPEED`] of the way to what they would make at last month's prices, and firms burn less oil for the
    /// same work by [`USE`] for each log unit that it got dearer.
    pub(crate) fn answer_oil_prices(&mut self) {
        let Some(mut m) = self.oil_market.take() else {
            return;
        };
        let now = self.real_prices(&m.fields);
        for ((x, now), base) in m.answer.iter_mut().zip(&now).zip(&m.base) {
            *x += FIELD_SPEED * (FIELDS * (now - base) - *x);
        }
        let (burnt, oil) = (burnt(&self.inputs), good(&self.inputs));
        let now = self.dear(&burnt);
        for (n, ((x, now), first)) in (m.thrift.iter_mut().zip(&now).zip(&m.at_first)).enumerate() {
            // what refineries make has a price of its own
            let since = if oil == Some(burnt[n % burnt.len()]) {
                m.step
            } else {
                0.0
            };
            let dearer = now + since - first;
            if dearer.is_finite() {
                *x = -USE * dearer;
            }
        }
        self.oil_market = Some(m);
        self.fit_fuel();
    }

    /// Oil, and the log step of its price that the whole world's market asks for; `None` with the section off.
    pub(crate) fn world_step(&mut self) -> Option<(usize, f64)> {
        let mut m = self.oil_market.take()?;
        let g = good(&self.inputs).expect("the section opens on oil alone");
        let made = (self.markets.supply.iter().skip(g)).step_by(self.inputs.n_goods());
        let made: f64 = made.map(|x| x.value()).sum();
        let (used, held) = (self.ledger.destroyed(g), self.ledger.total(g));
        if m.months > 0.0 {
            m.usual += USUAL * (used - m.usual);
        } else if used > 0.0 {
            (m.usual, m.months) = (used, held / used);
        }
        let restock = RESTOCKED * (m.months * m.usual - held);
        m.step = step(used + restock, made, self.trade.c_max);
        let moved = (g, m.step);
        self.oil_market = Some(m);
        Some(moved)
    }
}

/// The step that closes the gap between what is `wanted` and what is `made`, at most `most` either way; none where neither is.
fn step(wanted: f64, made: f64, most: f64) -> f64 {
    match (wanted > 0.0, made > 0.0) {
        (true, true) => (libm::log(wanted / made) / CLOSED).clamp(-most, most),
        (true, false) => most,
        (false, true) => -most,
        (false, false) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_closes_the_gap_at_the_elasticities_of_the_record() {
        let x = step(1.02, 1.0, 0.3);
        assert!((x * CLOSED - libm::log(1.02)).abs() < 1e-12, "{x}");
        assert_eq!(step(1.0, 1.0, 0.3), 0.0);
        assert_eq!(step(2.0, 1.0, 0.3), 0.3);
        assert_eq!(step(1.0, 0.0, 0.3), 0.3);
        assert_eq!(step(0.0, 1.0, 0.3), -0.3);
        assert_eq!(step(0.0, 0.0, 0.3), 0.0);
    }

    #[test]
    fn fields_answer_within_a_month_as_in_the_record() {
        assert!((FIELD_SPEED * FIELDS - 0.02).abs() < 0.002);
    }
}
