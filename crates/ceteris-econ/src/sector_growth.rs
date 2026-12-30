//! Productivity grows at its own speed by sector (RFC 0693, `section.sector_growth`): what a worker makes rises fastest on farms and
//! slowest in services, as in the record of 29 countries, and the world as a whole grows as it does without the section.

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::world::EconWorld;

/// Farms, industry and services.
pub(crate) const N: usize = 3;

/// P330 to P332, growth of output per worker a year by sector, the mean of 29 countries from 1956 to 2000 (Duarte and Restuccia
/// 2010). Only how far they are apart counts.
pub const YEARLY: [f64; N] = [0.041, 0.031, 0.013];

/// The good that farms make, by its name in the pack; the others are services where demand counts them so, else industry.
pub const FARMED: &str = "Agriculture";

/// Marks the section in a snapshot.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F55;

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

impl Recipes {
    /// The log growth of each good's cost in each country where value added in sector `s` of country `c` grows cheaper by
    /// `sectors[s] - own[c]`: its own and that of the goods in it.
    fn costs(&self, own: &[f64], sectors: &[f64; N]) -> Vec<f64> {
        let ng = self.sector.len();
        let mut out = vec![0.0; own.len() * ng];
        for (c, (row, own)) in out.chunks_mut(ng).zip(own).enumerate() {
            let direct =
                |g: usize| self.added[c * ng + g] * (own - sectors[usize::from(self.sector[g])]);
            for _ in 0..ROUNDS {
                let last = row.to_vec();
                for (g, x) in row.iter_mut().enumerate() {
                    let of = &self.inputs[(c * ng + g) * ng..(c * ng + g + 1) * ng];
                    *x = direct(g) + of.iter().zip(&last).map(|(a, x)| a * x).sum::<f64>();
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
        let mut costs = self.recipes.costs(&own, &sectors);
        costs.iter_mut().for_each(|x| *x /= 12.0);
        (self.level.iter_mut().zip(sectors)).for_each(|(l, g)| *l += g / 12.0);
        let grown = (self.mix.iter_mut().zip(own))
            .map(|(m, g)| {
                *m += g / 12.0;
                libm::exp(g / 12.0)
            })
            .collect();
        (grown, costs)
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
    }

    /// Reads the section `encode` writes, for goods of `recipes` in `countries` countries.
    pub fn decode(
        d: &mut Decoder,
        recipes: Recipes,
        countries: usize,
    ) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("sector growth tag".into()));
        }
        let (level, mix, seen, begun) = (d.f64s()?, d.f64s()?, d.f64s()?, d.bools()?);
        match (<[f64; N]>::try_from(level), &begun[..]) {
            (Ok(level), &[begun])
                if mix.len() == countries
                    && (seen.is_empty() || seen.len() == N * countries)
                    && level.iter().chain(&mix).chain(&seen).all(|x| x.is_finite()) =>
            {
                Ok(Self {
                    recipes,
                    level,
                    mix,
                    seen,
                    begun,
                })
            }
            _ => Err(DecodeError("sector growth does not fit".into())),
        }
    }
}

impl<T: Real> EconWorld<T> {
    /// What goods are made of, or `None` where no good is farmed.
    pub(crate) fn recipes(&self) -> Option<Recipes> {
        let goods = &self.inputs.goods;
        let of = |(name, &category): (&String, &u8)| match (name.as_str(), category) {
            (FARMED, _) => 0,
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
                let made = self.layout.a_va[e] * self.output[e].value();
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
