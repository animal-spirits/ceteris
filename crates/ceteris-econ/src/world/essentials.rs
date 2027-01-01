//! Basic food and energy come first in a shortage (RFC 0720, `section.essentials`): what a person can't do without is filled before the
//! orders of enterprises, at the seller of a traded good and in the province's own power.

use ceteris_trade::Sticky;
use ceteris_trade::source::{HOUSEHOLD, Sourced, source_weighted};

use super::*;
use crate::named_goods;

/// What the food that keeps a person alive costs in the United States of 2000, dollars a year (P363): the cheapest diet with enough
/// energy, 0.57 international dollars of 2011 a day, at the consumer prices of 2000.
pub const FOOD_NEED: f64 = 0.57 * 365.25 * (172.2 / 224.9);
/// What the energy costs that keeps a person's home warm, lit and fed, dollars of 2000 a year (P364): 4.2 GJ at the untaxed price of
/// diesel, 0.30 dollars a litre of 35.9 MJ.
pub const ENERGY_NEED: f64 = 4.2e3 / 35.9 * 0.30;

/// The groups of goods in which a need can be met, and whether what it costs follows the country's price level.
fn needs(goods: &Goods) -> [(Vec<usize>, f64, bool); 2] {
    let named = |names: &[&[&str]]| {
        let mut all: Vec<usize> = names
            .iter()
            .flat_map(|n| named_goods::of(goods, n))
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    };
    let food = named(&[&["Agriculture", "Crops and livestock", "Fishing", "Food"]]);
    let energy = named(&[
        &named_goods::CRUDE,
        &named_goods::REFINED,
        &named_goods::COAL,
        &named_goods::POWER,
    ]);
    [(food, FOOD_NEED, true), (energy, ENERGY_NEED, false)]
}

/// The units of each good at each province that a person needs in a month: what a need costs, split over its goods as households
/// split their spending at the opening, and no more than they bought then.
fn needed(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let (ng, nc) = (inp.n_goods(), inp.n_countries());
    let c = &inp.countries;
    let income = base_income(inp, params);
    let (_, people) = super::base::pop_people(inp);
    let mut spent = vec![0.0; nc];
    for (i, x) in income.iter().enumerate() {
        spent[inp.country_of(i)] += x;
    }
    let mut each = vec![0.0; nc * ng];
    for k in (0..nc).filter(|&k| people[k] > 0.0) {
        let bought: Vec<f64> = (0..ng)
            .map(|g| {
                let others = |x: &Rows<f64>| if x.is_empty() { 0.0 } else { x[k][g] };
                let share = c.omega[k][g] - others(&c.gov) - others(&c.inv);
                share.max(0.0) * spent[k] / people[k]
            })
            .collect();
        for (goods, cost, local) in needs(&inp.goods) {
            let all: f64 = goods.iter().map(|&g| bought[g]).sum();
            let cost = cost / 12.0 * if local { c.price_level[k] } else { 1.0 };
            if all > 0.0 {
                for g in goods {
                    each[k * ng + g] = bought[g] * (cost / all).min(1.0);
                }
            }
        }
    }
    (0..inp.n_provinces() * ng)
        .map(|cell| {
            let (i, g) = (cell / ng, cell % ng);
            let price = inp.provinces.base_price[i][g];
            if price > 0.0 {
                each[inp.country_of(i) * ng + g] / price
            } else {
                0.0
            }
        })
        .collect()
}

impl<T: Real> EconWorld<T> {
    /// What the producers of local goods of province `i` keep for the needs of its people: as much of them as people ordered last
    /// month ([`EconWorld::note_essential_orders`]), less a rounding. Empty where they keep nothing.
    pub(crate) fn kept_for_homes(&self, i: usize) -> Vec<f64> {
        let Some(needed) = self.essentials.as_deref() else {
            return Vec::new();
        };
        let ng = self.inputs.n_goods();
        let heads: f64 = self.people.population[self.layout.pops(i)].iter().sum();
        (self.inputs.goods.local_goods())
            .map(|g| i * ng + g)
            .map(|c| (heads * needed[c]).min(self.markets.demand_hh[c].value() * (1.0 - 1e-9)))
            .collect()
    }

    /// Leaves with each market of a local good what people ordered of it this month that they need, which its producer reads next
    /// month.
    pub(crate) fn note_essential_orders(&mut self) {
        let Some(needed) = self.essentials.clone() else {
            return;
        };
        let ng = self.inputs.n_goods();
        for i in 0..self.inputs.n_provinces() {
            for g in self.inputs.goods.local_goods() {
                let ordered = self.layout.pops(i).map(|k| self.essential(&needed, k, g));
                let ordered = ordered.sum();
                self.markets.demand_hh[i * ng + g] = ordered;
            }
        }
    }

    /// The units of what pop `k` orders of good `g` this month that it needs.
    pub(crate) fn essential(&self, needed: &[f64], k: usize, g: usize) -> T {
        let ng = self.inputs.n_goods();
        let i = self.inputs.pops.province[k] as usize;
        let need = T::cst(self.people.population[k] * needed[i * ng + g]);
        self.scratch.pop_demand[k * ng + g].min(need)
    }
}

impl<T: Real + Send + Sync> EconWorld<T> {
    /// The units at each origin market of what households order that they need, by `[province * goods + good]`, for the traded goods
    /// that are short somewhere; empty where none is. The orders come from each buyer's own needs, sent to the sellers as all its
    /// orders are.
    pub(crate) fn essential_orders(&mut self) -> Vec<T> {
        let Some(needed) = self.essentials.clone() else {
            return Vec::new();
        };
        let basket = self.held_basket();
        let (ng, np) = (self.inputs.n_goods(), self.inputs.n_provinces());
        let (m, sc, zero) = (&self.markets, &self.scratch, T::cst(0.0));
        let short = |g: &usize| {
            (0..np).map(|o| o * ng + g).any(|c| {
                let ordered = m.demand_int[c] + m.demand_hh[c];
                m.active[c] && ordered.value() > (m.inventory[c] + m.supply[c]).value()
            })
        };
        let rate = crate::systems::province_rates(&self.currencies, &self.inputs);
        let mut out = Vec::new();
        for g in (0..self.inputs.goods.traded).filter(short) {
            let spend: Vec<[T; 2]> = (0..np)
                .map(|d| {
                    let of_pop = |k: usize| {
                        let (all, need) =
                            (sc.pop_demand[k * ng + g], self.essential(&needed, k, g));
                        if need.value() > 0.0 {
                            sc.pop_spend[k * ng + g] * (need / all)
                        } else {
                            zero
                        }
                    };
                    let mut s = [zero; 2];
                    s[HOUSEHOLD] = self.layout.pops(d).map(of_pop).sum::<T>()
                        * T::cst(rate.get(d).copied().unwrap_or(1.0));
                    s
                })
                .collect();
            if spend.iter().all(|s| s[HOUSEHOLD].value() == 0.0) {
                continue;
            }
            let col = &sc.columns[g];
            let sticky = (!self.weight_price.is_empty()).then_some(Sticky {
                weight_price: &col.weight_price[..],
                basket: &basket,
            });
            let mut sourced = Sourced::default();
            let gamma = &self.layout.gamma[g];
            source_weighted(
                &self.kernel,
                g,
                &col.price,
                sticky,
                &col.active,
                gamma,
                &spend,
                &mut sourced,
            );
            out.resize(np * ng, zero);
            for (o, orders) in sourced.orders.iter().enumerate() {
                out[o * ng + g] = orders[HOUSEHOLD];
            }
        }
        out
    }
}

impl EconWorld {
    /// Puts basic food and energy first in a shortage from now on, or no longer.
    pub(crate) fn set_essentials(&mut self, on: bool) {
        self.essentials = on.then(|| Arc::new(needed(&self.inputs, &self.params)));
    }
}
