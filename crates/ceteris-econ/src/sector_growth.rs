//! Productivity grows at its own speed by sector (RFC 0693, `section.sector_growth`): what a worker makes rises fastest on farms and
//! slowest in services, as in the record of 29 countries, and the world as a whole grows as it does without the section. What makers use
//! follows what it then costs, so that they buy the same part of what they make as in 2000 (RFC 0717).

use std::sync::Arc;

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::fuel_saving::Fuels;
use crate::named_goods::FARMED;
use crate::params::Technology;
use crate::world::EconWorld;

/// Farms, industry and services.
pub(crate) const N: usize = 3;

/// P330 to P332, growth of output per worker a year by sector, the mean of 29 countries from 1956 to 2000 (Duarte and Restuccia
/// 2010). Only how far they are apart counts.
pub const YEARLY: [f64; N] = [0.041, 0.031, 0.013];

/// Marks the section in a snapshot, 0x3A6E_6F55 before it held the basket.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F63;

/// What goods are made of, by country and good at the opening.
#[derive(Clone, Debug, PartialEq)]
pub struct Recipes {
    /// The sector of each good.
    pub sector: Vec<u8>,
    /// The part of value added in the good's cost.
    added: Vec<f64>,
    /// The parts of the goods that it is made of in its cost, by country, good and input; they and `added` sum to 1.
    inputs: Vec<f64>,
}

/// P355 and P356, how far makers put goods from farms and factories in place of services among what they buy, and the other way round:
/// makers of goods, and of services (Gaggl, Gorry and vom Lehn 2026, the United States from 1947 to 2020; ADR 1299).
pub const SWAPPED: [f64; 2] = [0.41, 0.0];

/// P357, the part of the consumer price indices' basket that is renewed in a month: at the pace of a renewal every year (System of
/// National Accounts 2008, chapter 15; ADR 1300).
pub const RENEWED: f64 = 1.0 / 12.0;

/// How a recipe stands to that of the opening, in logs: the good's cost, and how much more of each part goes into a unit.
struct Now {
    /// The cost of the good.
    cost: f64,
    /// Value added.
    added: f64,
    /// The goods bought, by input.
    bought: Vec<f64>,
}

impl Recipes {
    /// The recipe of the good in place `of` (country and good) where value added costs `added` more in logs than at the opening and
    /// each input what `costs` says. Value added keeps its part of the cost, and so does all that is bought (ADR 1298). Within that,
    /// services and goods stand in for each other by [`SWAPPED`], and one good for another so that their parts stay.
    fn now(&self, of: usize, added: f64, costs: &[f64]) -> Now {
        let ng = self.sector.len();
        let parts = &self.inputs[of * ng..(of + 1) * ng];
        let service = |k: usize| self.sector[k] == 2;
        let swapped = SWAPPED[usize::from(service(of % ng))];
        // the cost of the services and of the goods bought, and of both
        let mut groups = [(0.0, 0.0); 2];
        for (k, part) in parts.iter().enumerate() {
            let (sum, cost) = &mut groups[usize::from(service(k))];
            *sum += part;
            *cost += part * costs[k];
        }
        let groups = groups.map(|(sum, cost)| (sum, if sum > 0.0 { cost / sum } else { 0.0 }));
        let all = groups[0].0 + groups[1].0;
        let both = if all > 0.0 {
            let mean = |(sum, cost): (f64, f64)| sum / all * libm::exp((1.0 - swapped) * cost);
            libm::log(groups.map(mean).iter().sum::<f64>()) / (1.0 - swapped)
        } else {
            0.0
        };
        let cost = self.added[of] * added + (1.0 - self.added[of]) * both;
        let bought = (0..ng)
            .map(|k| {
                let group = groups[usize::from(service(k))].1;
                (cost - both) - swapped * (group - both) + (group - costs[k])
            })
            .collect();
        Now {
            cost,
            added: cost - added,
            bought,
        }
    }

    /// The log of each good's cost in each country over that at the opening, by country and good, where a worker of sector `s` makes
    /// `level[s]` more and the mean one of country `c`, whose pay is everyone's there, `mix[c]`: its own and that of the goods in it.
    fn costs(&self, mix: &[f64], level: &[f64; N]) -> Vec<f64> {
        let ng = self.sector.len();
        let mut out = vec![0.0; mix.len() * ng];
        for (c, (row, own)) in out.chunks_mut(ng).zip(mix).enumerate() {
            for _ in 0..ROUNDS {
                let last = row.to_vec();
                for (g, x) in row.iter_mut().enumerate() {
                    let added = own - level[usize::from(self.sector[g])];
                    *x = self.now(c * ng + g, added, &last).cost;
                }
            }
        }
        out
    }
}

/// Rounds of inputs of inputs that [`Recipes::costs`] adds up; what is left is far below a thousandth.
const ROUNDS: usize = 24;

/// How far the sectors have grown apart.
#[derive(Clone, Debug, PartialEq)]
pub struct SectorGrowth {
    /// What goods are made of.
    pub recipes: Recipes,
    /// Log of what a worker of each sector makes over what they would if all sectors grew alike.
    pub level: [f64; N],
    /// The same for each country's mean worker, by what it makes.
    pub mix: Vec<f64>,
    /// The parts of the sectors in what each country makes, as investors have come to see them, by country and sector; empty before
    /// the second month.
    seen: Vec<f64>,
    /// Whether the first month, which is the opening's, has gone by.
    begun: bool,
    /// What the consumer price indices count, by province and good, renewed as people come to buy other things (ADR 1300); empty
    /// before the first month.
    pub(crate) basket: Vec<f64>,
    /// Log of how much dearer that basket has become beside what each country makes, by what its goods cost.
    pub(crate) dearer: Vec<f64>,
}

impl SectorGrowth {
    /// Sectors that grow apart from the first month on, for goods of `recipes` in `countries` countries.
    pub fn new(recipes: Recipes, countries: usize) -> Self {
        Self {
            recipes,
            level: [0.0; N],
            mix: vec![0.0; countries],
            seen: Vec::new(),
            begun: false,
            basket: Vec::new(),
            dearer: vec![0.0; countries],
        }
    }

    /// What each country gains a year on the world, `parts` being the parts of the sectors in what it makes and `size` what it
    /// makes; and what each sector gains.
    pub(crate) fn yearly(parts: &[[f64; N]], size: &[f64]) -> (Vec<f64>, [f64; N]) {
        let mean = |part: &[f64; N]| part.iter().zip(YEARLY).map(|(p, g)| p * g).sum::<f64>();
        let own: Vec<f64> = parts.iter().map(mean).collect();
        let world =
            own.iter().zip(size).map(|(g, y)| g * y).sum::<f64>() / size.iter().sum::<f64>();
        (
            own.iter().map(|g| g - world).collect(),
            YEARLY.map(|g| g - world),
        )
    }

    /// A month on. Returns the factors by which what a worker of each country makes grew on the world's, 1 in the first, and the
    /// growth of each country's cost of each good.
    pub fn step(&mut self, parts: &[[f64; N]], size: &[f64]) -> (Vec<f64>, Vec<f64>) {
        if !self.begun {
            self.begun = true;
            return (vec![1.0; self.mix.len()], Vec::new());
        }
        let (own, sectors) = Self::yearly(parts, size);
        let before = self.recipes.costs(&self.mix, &self.level);
        (self.level.iter_mut().zip(sectors)).for_each(|(l, g)| *l += g / 12.0);
        let grown = (self.mix.iter_mut().zip(own))
            .map(|(m, g)| {
                *m += g / 12.0;
                libm::exp(g / 12.0)
            })
            .collect();
        let now = self.recipes.costs(&self.mix, &self.level);
        let costs = now.iter().zip(before).map(|(now, was)| now - was);
        (grown, costs.collect())
    }

    /// What goes into a unit of each good in each country over what did at the opening: value added by country and good, and what is
    /// bought by country, good and input.
    pub(crate) fn recipes_now(&self) -> (Vec<f64>, Vec<f64>) {
        let ng = self.recipes.sector.len();
        let costs = self.recipes.costs(&self.mix, &self.level);
        let (mut added, mut bought) = (Vec::new(), Vec::new());
        for (of, _) in costs.iter().enumerate() {
            let (c, g) = (of / ng, of % ng);
            let paid = self.mix[c] - self.level[usize::from(self.recipes.sector[g])];
            let now = self.recipes.now(of, paid, &costs[c * ng..(c + 1) * ng]);
            added.push(libm::exp(now.added));
            bought.extend(now.bought.iter().map(|x| libm::exp(*x)));
        }
        (added, bought)
    }

    /// By how many log units each input has become dearer beside the work on a unit of each good, as the sectors grew apart: by country,
    /// good and input.
    pub(crate) fn beside_work(&self) -> Vec<f64> {
        let ng = self.recipes.sector.len();
        let costs = self.recipes.costs(&self.mix, &self.level);
        (0..costs.len())
            .flat_map(|of| {
                let (c, g) = (of / ng, of % ng);
                let work = self.mix[c] - self.level[usize::from(self.recipes.sector[g])];
                costs[c * ng..(c + 1) * ng].iter().map(move |x| x - work)
            })
            .collect()
    }

    /// What a unit of the value added of a sector is worth in country `c` over what it was at the opening, beside the mean of what the
    /// country makes: workers earn the same in all, so it falls as they make more of it than others. Value added times this grows as
    /// a chained volume does, where at the opening's prices the goods that get cheapest count for most in the end (ADR 1301).
    pub fn worth(&self, c: usize, good: usize) -> f64 {
        libm::exp(self.mix[c] - self.level[usize::from(self.recipes.sector[good])])
    }

    /// How much of each country's orders for capital each sector gets over a month ago, by country and sector: capital goes where
    /// value is added, and investors take in a quarter's news as the investment rule's do ([`crate::investment_rule::GAIN`]).
    pub fn orders(&mut self, parts: &[[f64; N]]) -> Vec<f64> {
        let now = parts.concat();
        if self.seen.is_empty() {
            self.seen = now;
            return vec![1.0; self.seen.len()];
        }
        let news = 1.0 - libm::cbrt(1.0 - crate::investment_rule::GAIN);
        (self.seen.iter_mut().zip(now))
            .map(|(seen, now)| {
                let was = *seen;
                *seen += news * (now - was);
                if was > 0.0 { *seen / was } else { 1.0 }
            })
            .collect()
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.level);
        e.f64s(&self.mix);
        e.f64s(&self.seen);
        e.bools(&[self.begun]);
        e.f64s(&self.basket);
        e.f64s(&self.dearer);
    }

    /// Reads the section `encode` writes, for goods of `recipes` in `countries` countries and `cells` pairs of a province and a good.
    pub fn decode(
        d: &mut Decoder,
        recipes: Recipes,
        countries: usize,
        cells: usize,
    ) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("sector growth tag".into()));
        }
        let (level, mix, seen, begun) = (d.f64s()?, d.f64s()?, d.f64s()?, d.bools()?);
        let (basket, dearer) = (d.f64s()?, d.f64s()?);
        match (<[f64; N]>::try_from(level), &begun[..]) {
            (Ok(level), &[begun])
                if mix.len() == countries
                    && dearer.len() == countries
                    && (seen.is_empty() || seen.len() == N * countries)
                    && (basket.is_empty() || basket.len() == cells)
                    && (level
                        .iter()
                        .chain(&mix)
                        .chain(&seen)
                        .chain(&basket)
                        .chain(&dearer))
                    .all(|x| x.is_finite()) =>
            {
                Ok(Self {
                    recipes,
                    level,
                    mix,
                    seen,
                    begun,
                    basket,
                    dearer,
                })
            }
            _ => Err(DecodeError("sector growth does not fit".into())),
        }
    }
}

impl<T: Real> EconWorld<T> {
    /// What goods are made of, or `None` where no good is farmed. A good that no farm makes is a service where demand counts it so, else
    /// one of industry.
    pub(crate) fn recipes(&self) -> Option<Recipes> {
        let goods = &self.inputs.goods;
        let of = |(name, &category): (&String, &u8)| match (name.as_str(), category) {
            (name, _) if FARMED.contains(&name) => 0,
            (_, 2) => 2,
            _ => 1,
        };
        let sector: Vec<u8> = goods.name.iter().zip(&goods.category).map(of).collect();
        if !sector.contains(&0) {
            return None;
        }
        let (inp, ng) = (&*self.inputs, sector.len());
        let n = inp.n_countries() * ng;
        // the input-output table has the parts at what they cost, so prices need no part in this
        let mut inputs = vec![0.0; n * ng];
        for (at, x) in inputs.iter_mut().enumerate() {
            *x = inp.a(at / (ng * ng), at % ng, at / ng % ng);
        }
        let added = (inputs.chunks(ng))
            .map(|of| 1.0 - of.iter().sum::<f64>())
            .collect();
        Some(Recipes {
            sector,
            added,
            inputs,
        })
    }

    /// Sets what goes into a unit of each good by how far the sectors have grown apart, or as at the opening without the section, and by what
    /// its maker's machines were built for (RFC 0727). What is
    /// burnt follows what each country saves (RFC 0709) and not this.
    pub(crate) fn fit_recipes(&mut self) {
        let inp = &*self.inputs;
        let ent = &inp.enterprises;
        let ng = inp.n_goods();
        let recipe = match self.params.technology {
            Technology::PuttyClay => &ent.coef,
            Technology::FixedLeontief => &ent.column,
        };
        let now = self.sector_growth.as_ref().map(SectorGrowth::recipes_now);
        let fuels = Fuels::of(inp);
        let choice = self.input_choice.as_ref();
        let lay = Arc::make_mut(&mut self.layout);
        for e in 0..inp.n_enterprises() {
            let g = usize::from(ent.good[e]);
            let of = inp.country_of(ent.province[e] as usize) * ng + g;
            let (added, bought) = match &now {
                Some((added, bought)) => (added[of], &bought[of * ng..(of + 1) * ng]),
                None => (1.0, &[][..]),
            };
            let built = |k: usize| choice.map_or(1.0, |c| c.of(ng, e, k));
            lay.a_va[e] = ent.a_va[e] * added * built(ng);
            for k in 0..ng {
                if !fuels.as_ref().is_some_and(|f| f.burnt(g, k)) {
                    lay.coef[e][k] = recipe[e][k] * bought.get(k).unwrap_or(&1.0) * built(k);
                }
            }
        }
    }

    /// `costs`, how much dearer each good gets by country and good, beside the basket of the country's consumer price index: what sellers
    /// add to the inflation of that index, which is the one that they expect (ADR 1300).
    pub(crate) fn beside_the_basket(&self, mut costs: Vec<f64>) -> (Vec<f64>, Vec<f64>) {
        let ng = self.inputs.n_goods();
        let basket = self.basket();
        let mut baskets = Vec::with_capacity(self.inputs.n_countries());
        for (own, costs) in (self.layout.country_provinces.iter()).zip(costs.chunks_exact_mut(ng)) {
            let (mut dearer, mut all) = (0.0, 0.0);
            for &i in own {
                for (g, cost) in costs.iter().enumerate() {
                    let cell = i as usize * ng + g;
                    let price = self.price_index[cell].value();
                    if price.is_finite() {
                        dearer += basket[cell] * price * cost;
                        all += basket[cell] * price;
                    }
                }
            }
            let mean = if all > 0.0 { dearer / all } else { 0.0 };
            costs.iter_mut().for_each(|x| *x -= mean);
            baskets.push(mean);
        }
        (costs, baskets)
    }

    /// What the consumer price indices count, by province and good.
    pub(crate) fn basket(&self) -> &[f64] {
        let renewed = self.sector_growth.as_ref().map(|s| &s.basket[..]);
        (renewed.filter(|b| !b.is_empty())).unwrap_or(&self.layout.basket)
    }

    /// Has the consumer price indices count more of what households buy this month and less of what they used to, while no index moves:
    /// what goes in costs, by country, what comes out does.
    pub(crate) fn renew_basket(&mut self) {
        let Some(growth) = &mut self.sector_growth else {
            return;
        };
        let inp = &*self.inputs;
        let ng = inp.n_goods();
        let basket = &mut growth.basket;
        if basket.is_empty() {
            basket.clone_from(&self.layout.basket);
        }
        let mut bought = vec![0.0; basket.len()];
        let demands = self.scratch.pop_demand.chunks_exact(ng);
        for (&i, demand) in inp.pops.province.iter().zip(demands) {
            let row = &mut bought[i as usize * ng..][..ng];
            (row.iter_mut().zip(demand)).for_each(|(b, x)| *b += x.value());
        }
        let cost = |of: &[f64], cell: usize| {
            let price = self.price_index[cell].value();
            if price.is_finite() {
                of[cell] * price
            } else {
                0.0
            }
        };
        for own in &self.layout.country_provinces {
            let cells = || (own.iter()).flat_map(|&i| (0..ng).map(move |g| i as usize * ng + g));
            let old: f64 = cells().map(|cell| cost(basket, cell)).sum();
            let new: f64 = cells().map(|cell| cost(&bought, cell)).sum();
            if new > 0.0 {
                for cell in cells() {
                    basket[cell] += RENEWED * (bought[cell] * old / new - basket[cell]);
                }
            }
        }
    }

    /// The parts of the sectors in what each country makes, at its prices, and what it makes, at the opening's: of the month, or of the
    /// opening before a run has made anything.
    pub(crate) fn sector_parts(&self, sector: &[u8]) -> (Vec<[f64; N]>, Vec<f64>) {
        let inp = &*self.inputs;
        let n = inp.n_countries();
        let (mut parts, mut size) = (vec![[0.0; N]; n], vec![0.0; n]);
        let begun = self.output.iter().any(|y| y.value() > 0.0);
        for (e, &i) in inp.enterprises.province.iter().enumerate() {
            let c = inp.country_of(i as usize);
            let s = usize::from(sector[usize::from(inp.enterprises.good[e])]);
            let (paid, made) = if begun {
                let worth = self
                    .sector_growth
                    .as_ref()
                    .map_or(1.0, |x| x.worth(c, usize::from(inp.enterprises.good[e])));
                let made = self.layout.a_va[e] * self.output[e].value() * worth;
                (self.wage_bill(e) / inp.ent_s_l(e), made)
            } else {
                (inp.enterprises.va0[e], inp.enterprises.va0[e])
            };
            parts[c][s] += paid;
            size[c] += made;
        }
        for part in &mut parts {
            let all: f64 = part.iter().sum();
            if all > 0.0 {
                part.iter_mut().for_each(|p| *p /= all);
            }
        }
        (parts, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The world grows as it would without the section, a country of farms more and one of services less.
    #[test]
    fn the_world_grows_as_before() {
        let parts = [[0.5, 0.3, 0.2], [0.0, 0.2, 0.8]];
        let size = [1.0, 3.0];
        // each good is half value added and half the good of industry
        let recipes = Recipes {
            sector: vec![0, 1, 2],
            added: vec![0.5; 6],
            inputs: [0.0, 0.5, 0.0].repeat(6),
        };
        let mut g = SectorGrowth::new(recipes, 2);
        assert_eq!(g.step(&parts, &size), (vec![1.0, 1.0], vec![]));
        for _ in 0..12 {
            g.step(&parts, &size);
        }
        assert!((g.mix[0] + 3.0 * g.mix[1]).abs() < 1e-12);
        assert!(g.mix[0] > 0.0);
        assert!((g.level[0] - g.level[2] - (YEARLY[0] - YEARLY[2])).abs() < 1e-12);
        let own: f64 = parts[0].iter().zip(g.level).map(|(p, l)| p * l).sum();
        assert!((own - g.mix[0]).abs() < 1e-12);
        // industry's cost falls by its gain on its country, a farm's by half its own and half industry's
        let costs = g.step(&parts, &size).1;
        let gain = |s: usize| (g.level[s] - g.mix[1]) / 13.0;
        assert!((costs[4] + gain(1)).abs() < 1e-9);
        assert!((costs[3] + 0.5 * (gain(0) + gain(1))).abs() < 1e-9);
    }

    /// However far the sectors part, value added keeps its part of each good's cost. A maker of services buys as much more of goods as of
    /// services; one of goods puts goods in the place of services by 0.41 for each part they get cheaper.
    #[test]
    fn makers_keep_the_part_of_what_they_buy() {
        let recipes = Recipes {
            sector: vec![0, 1, 2],
            added: vec![0.5, 0.4, 0.6],
            inputs: vec![0.2, 0.2, 0.1, 0.1, 0.3, 0.2, 0.0, 0.2, 0.2],
        };
        let mut g = SectorGrowth::new(recipes, 1);
        (g.level, g.mix) = ([3.0, 2.0, 0.5], vec![1.0]);
        let costs = g.recipes.costs(&g.mix, &g.level);
        let (added, bought) = g.recipes_now();
        for (of, cost) in costs.iter().enumerate() {
            let own = g.mix[0] - g.level[of];
            assert!((libm::log(added[of]) + own - cost).abs() < 1e-4);
            let parts = &g.recipes.inputs[of * 3..(of + 1) * 3];
            let paid = |k: usize| parts[k] * bought[of * 3 + k] * libm::exp(costs[k] - cost);
            let all: f64 = (0..3).map(paid).sum();
            assert!(
                (all - parts.iter().sum::<f64>()).abs() < 1e-4,
                "{of}: {all}"
            );
        }
        // goods as one: what is paid for them, over what they cost
        let goods = |of: usize| {
            let parts = &g.recipes.inputs[of * 3..(of + 1) * 3];
            let price = (parts[0] * costs[0] + parts[1] * costs[1]) / (parts[0] + parts[1]);
            let k = 1;
            (libm::log(bought[of * 3 + k]) + costs[k] - price, price)
        };
        for (of, swapped) in [(1, SWAPPED[0]), (2, SWAPPED[1])] {
            let (goods, price) = goods(of);
            let beside = goods - libm::log(bought[of * 3 + 2]);
            assert!((beside - swapped * (costs[2] - price)).abs() < 1e-4);
        }
    }

    /// What goods are made of is counted by what it costs: in a country where services are cheap the parts are as they were, and
    /// they sum to 1 with what the maker's own workers and capital add.
    #[test]
    fn cheap_services_do_not_change_the_recipes() {
        let of = |level: f64| {
            let mut inputs = crate::fixture::small_world();
            let levels = vec![level; inputs.n_countries()];
            inputs.set_price_levels(levels, &Default::default());
            let w = EconWorld::<f64>::new(inputs.into(), Default::default(), Default::default());
            w.recipes().unwrap()
        };
        let recipes = of(0.2);
        assert_eq!(recipes, of(1.0));
        let ng = recipes.sector.len();
        for (added, inputs) in recipes.added.iter().zip(recipes.inputs.chunks(ng)) {
            assert!((0.0..=1.0).contains(added));
            assert!((added + inputs.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }
}
