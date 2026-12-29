//! Prices that exporters post in dollars or euros and seldom change (DESIGN 8.8; RFC 0625). By default a buyer abroad pays the
//! exporter's price at home at the day's exchange rate. With `section.export_prices` on each country posts an export price per
//! traded good in its invoicing currency, and in a month [`RESET`] of its exporters bring theirs to the price at home. What the
//! posted price differs by at the day's rate is a markup on what crosses the border, and the exporter keeps it.

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use ceteris_trade::source::{HOUSEHOLD, dispatch, source};
use ceteris_trade::{Kernel, Sourced};

use crate::inputs::EconInputs;
use crate::world::EconWorld;

/// Opens the section of a snapshot, which follows the output target's.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F2A;

/// P266, the part of export prices that change in a month.
pub const RESET: f64 = 0.09;

/// The export prices (`EconWorld::export_prices`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportPrices {
    /// Per country, the currency that its exports are priced in.
    pub invoice: Vec<u32>,
    /// Per (country, traded good), the mean posted price in that currency; 0 where the country makes none of the good. Empty
    /// before the first month.
    pub posted: Vec<f64>,
}

impl ExportPrices {
    /// The posted prices in currency `currency` times `r`, in a new unit.
    pub(crate) fn restate(&mut self, currency: u32, r: f64) {
        let nt = self.posted.len() / self.invoice.len();
        for (k, x) in self.posted.iter_mut().enumerate() {
            if self.invoice[k / nt] == currency {
                *x *= r;
            }
        }
    }

    /// A month: [`RESET`] of the posted prices move to `home`, the prices at home in the numeraire, at the rates `e` of the
    /// currencies. Returns the posted prices over those at home, 1 where a country makes none of a good.
    pub fn step(&mut self, home: &[f64], e: &[f64]) -> Vec<f64> {
        let nt = home.len() / self.invoice.len();
        let rate = |k: usize| e[self.invoice[k / nt] as usize];
        if self.posted.is_empty() {
            self.posted = (home.iter().enumerate())
                .map(|(k, p)| p / rate(k))
                .collect();
            return vec![1.0; home.len()];
        }
        let mut markup = Vec::with_capacity(home.len());
        for (k, (x, &p)) in self.posted.iter_mut().zip(home).enumerate() {
            *x += RESET * (p / rate(k) - *x);
            markup.push(if p > 0.0 && *x > 0.0 {
                *x * rate(k) / p
            } else {
                1.0
            });
        }
        markup
    }

    /// `country` enters the currency `to`, `ratio` of which make one of another currency, from `from` ([`EconWorld::enter_union`]): it prices in `to` where others do, and prices in a currency that no country uses any more convert into `to`.
    pub(crate) fn enter(
        &mut self,
        country: usize,
        [from, to]: [u32; 2],
        ratio: impl Fn(u32) -> f64,
        retired: bool,
    ) {
        let priced = self.invoice.contains(&to);
        let nt = self.posted.len() / self.invoice.len();
        for (c, x) in self.invoice.iter_mut().enumerate() {
            if (c == country && priced) || (retired && *x == from) {
                for p in &mut self.posted[c * nt..(c + 1) * nt] {
                    *p *= ratio(*x);
                }
                *x = to;
            }
        }
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.u32s(&self.invoice);
        e.f64s(&self.posted);
    }

    /// Reads the section `encode` writes, for `n_countries`, `n_traded` goods and `n_currencies`.
    pub fn decode(
        d: &mut Decoder,
        [n_countries, n_traded, n_currencies]: [usize; 3],
    ) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("export prices tag".into()));
        }
        let (invoice, posted) = (d.u32s()?, d.f64s()?);
        let sized = invoice.len() == n_countries
            && (posted.is_empty() || posted.len() == n_countries * n_traded);
        if !sized || invoice.iter().any(|&x| x as usize >= n_currencies) {
            return Err(DecodeError("export prices".into()));
        }
        Ok(Self { invoice, posted })
    }
}

/// Per (country, traded good), the price at home in the numeraire: the mean of its provinces' posted prices by the value added
/// that each good's enterprises had in the data; 0 without one.
fn at_home<T: Real>(inp: &EconInputs, price: &[T], rate: &[f64]) -> Vec<f64> {
    let (nc, ng, nt) = (inp.n_countries(), inp.n_goods(), inp.goods.traded);
    let (mut value, mut weight) = (vec![0.0; nc * nt], vec![0.0; nc * nt]);
    let ent = &inp.enterprises;
    for ((&i, &g), &va) in ent.province.iter().zip(&ent.good).zip(&ent.va0) {
        let (i, g) = (i as usize, usize::from(g));
        if g < nt {
            let k = inp.country_of(i) * nt + g;
            value[k] += va * price[i * ng + g].value() * rate[i];
            weight[k] += va;
        }
    }
    (value.iter().zip(&weight))
        .map(|(v, w)| if *w > 0.0 { v / w } else { 0.0 })
        .collect()
}

/// The currency of each country's exports: of the two that most countries sell to, the numeraire and the currency with the
/// next largest output, its own if it is one of them, and otherwise the one whose countries buy more from it. What they buy is
/// what the trade kernel sends them when every province spends in proportion to its value added in the data.
fn dominant(
    inp: &EconInputs,
    kernel: &Kernel,
    gamma: &[Vec<f64>],
    price: &[f64],
    cur: &crate::currency::Currencies,
) -> Vec<u32> {
    let (nc, np, ng, nt) = (
        inp.n_countries(),
        inp.n_provinces(),
        inp.n_goods(),
        inp.goods.traded,
    );
    let mut output = vec![0.0; cur.e.len()];
    for (c, gdp) in inp.base_gdp().iter().enumerate() {
        output[cur.of_country[c] as usize] += gdp;
    }
    let first = cur.numeraire;
    let others = (0..output.len() as u32).filter(|&x| x != first);
    let second = others.max_by(|&a, &b| {
        output[a as usize]
            .total_cmp(&output[b as usize])
            .then(b.cmp(&a))
    });
    let Some(second) = second else {
        return vec![first; nc];
    };
    let mut made = vec![0.0; np * ng];
    let mut spend = vec![[0.0; 2]; np];
    let ent = &inp.enterprises;
    for ((&i, &g), &va) in ent.province.iter().zip(&ent.good).zip(&ent.va0) {
        made[i as usize * ng + usize::from(g)] += va;
        spend[i as usize][HOUSEHOLD] += va;
    }
    // per country, what the two currencies' countries buy from it, each good by its value added in the world
    let mut bought = vec![[0.0; 2]; nc];
    let gate = &inp.network.gateway_country;
    for g in 0..nt {
        let active: Vec<bool> = (0..np).map(|i| made[i * ng + g] > 0.0).collect();
        let size: f64 = (0..np).map(|i| made[i * ng + g]).sum();
        let column: Vec<f64> = (0..np).map(|i| price[i * ng + g]).collect();
        let mut r = Sourced::new();
        source(kernel, g, &column, &active, &gamma[g], &spend, &mut r);
        dispatch(kernel, g, &column, &vec![[1.0; 2]; np], &mut r);
        let crossings = &kernel.good(g).crossings;
        for (a, &from) in gate.iter().enumerate() {
            for j in crossings.row(a) {
                let to = cur.of_country[usize::from(crossings.country()[j])];
                let value = size * r.crossing_value[j];
                bought[usize::from(from)][0] += if to == first { value } else { 0.0 };
                bought[usize::from(from)][1] += if to == second { value } else { 0.0 };
            }
        }
    }
    (0..nc)
        .map(|c| match cur.of_country[c] {
            own if own == first || own == second => own,
            _ if bought[c][1] > bought[c][0] => second,
            _ => first,
        })
        .collect()
}

impl EconWorld {
    /// Opens the export prices: the first month posts the prices at home. False without the currency layer.
    pub(crate) fn open_export_prices(&mut self) -> bool {
        let Some(cur) = &self.currencies else {
            return false;
        };
        let invoice = dominant(
            &self.inputs,
            &self.kernel,
            &self.layout.gamma,
            &self.markets.price,
            cur,
        );
        self.export_prices = Some(ExportPrices {
            invoice,
            posted: Vec::new(),
        });
        true
    }
}

impl<T: Real> EconWorld<T> {
    /// The month's posted export prices, and the markups that every sourcing of the month reads. Prices and rates change only
    /// after the last of them.
    pub(crate) fn post_export_prices(&mut self) {
        let (Some(x), Some(cur)) = (&mut self.export_prices, &self.currencies) else {
            return;
        };
        let inp = &*self.inputs;
        let (nc, nt) = (inp.n_countries(), inp.goods.traded);
        let rate: Vec<f64> = (0..inp.n_provinces())
            .map(|i| cur.e[cur.of_country[inp.country_of(i)] as usize])
            .collect();
        let markup = x.step(&at_home(inp, &self.markets.price, &rate), &cur.e);
        for (g, sourced) in self.scratch.sourced.iter_mut().enumerate() {
            sourced.export_markup.clear();
            sourced
                .export_markup
                .extend((0..nc).map(|c| T::cst(markup[c * nt + g])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At equal prices a currency that rises by a tenth leaves an export price in dollars where it was: buyers abroad pay a tenth
    /// less in the exporter's money at first, and the gap closes by P266 a month.
    #[test]
    fn a_posted_price_follows_the_rate_by_the_reset_share() {
        let mut x = ExportPrices {
            invoice: vec![0, 1],
            posted: Vec::new(),
        };
        // country 1 prices in currency 1 and makes nothing of the second good
        let home = [2.0, 4.0, 3.0, 0.0];
        assert_eq!(x.step(&home, &[1.0, 1.5]), [1.0; 4]);
        assert_eq!(x.posted, [2.0, 4.0, 2.0, 0.0]);
        assert_eq!(x.step(&home, &[1.0, 1.5]), [1.0; 4]);
        let mut dear = home;
        dear[0] *= 1.1;
        for month in 1..=24 {
            let gap = 1.0 - x.step(&dear, &[1.0, 1.5])[0];
            let want = (1.0 - 1.0 / 1.1) * (1.0 - RESET).powi(month);
            assert!((gap - want).abs() < 1e-12, "{month}: {gap}");
        }
        // a rise of the invoicing currency raises what a buyer pays at once
        assert!((x.step(&dear, &[1.0, 1.65])[2] - (1.1 + RESET * (1.0 - 1.1))).abs() < 1e-12);
    }

    #[test]
    fn the_state_survives_a_snapshot() {
        let x = ExportPrices {
            invoice: vec![1, 0],
            posted: vec![0.5, 2.0, 0.0, 1.0],
        };
        let mut e = Encoder::default();
        x.encode(&mut e);
        let bytes = e.into_bytes();
        assert_eq!(
            ExportPrices::decode(&mut Decoder::new(&bytes), [2, 2, 2]),
            Ok(x)
        );
        assert!(ExportPrices::decode(&mut Decoder::new(&bytes), [2, 3, 2]).is_err());
        assert!(ExportPrices::decode(&mut Decoder::new(&bytes), [2, 2, 1]).is_err());
    }
}
