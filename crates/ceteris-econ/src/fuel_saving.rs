//! Economies burn less fuel for what they make as they grow (RFC 0695, `section.fuel_saving`): for each log unit that a country's
//! workers come to make more, its firms and households burn P335 log units less oil, gas and coal for the same work.

use std::sync::Arc;

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::demand::N_CATEGORIES;
use crate::inputs::EconInputs;
use crate::named_goods;
use crate::params::Technology;
use crate::world::EconWorld;

/// P335, the part of growth per person that energy use per person doesn't follow: 99 countries from 1971 to 2010 used 0.7% more
/// energy for each 1% of income, in every decade alike (Csereklyei, Rubio-Varas and Stern 2016).
pub const SAVED: f64 = 0.3;

/// Marks the section in a snapshot.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F59;

/// The goods that are burnt, and who takes them for something else.
#[derive(Clone, Debug)]
pub(crate) struct Fuels {
    /// Crude oil, gas and refined fuels.
    pub oil: Vec<usize>,
    /// Coal, with what other mines dig where they are one good.
    pub coal: Vec<usize>,
    /// Who builds with what that good holds beside coal.
    building: Option<usize>,
}

impl Fuels {
    /// The fuels among the goods of `inp`, by name; `None` where one is missing.
    pub fn of(inp: &EconInputs) -> Option<Self> {
        let goods = &inp.goods;
        let mut oil = named_goods::of(goods, &named_goods::CRUDE);
        oil.extend(named_goods::of(goods, &named_goods::REFINED));
        oil.dedup();
        let coal = named_goods::of(goods, &named_goods::COAL);
        let building = named_goods::one(goods, &[named_goods::BUILT])?;
        let apart = !named_goods::of(goods, &named_goods::ORES).is_empty();
        (!oil.is_empty() && !coal.is_empty()).then_some(Self {
            oil,
            coal,
            building: (!apart).then_some(building),
        })
    }

    /// Every fuel, oil first.
    pub fn all(&self) -> impl Iterator<Item = usize> + '_ {
        self.oil.iter().chain(&self.coal).copied()
    }

    /// Whether makers of `good` burn the fuel `k`: a refinery turns its crude into fuel that others burn, mines pass their ores on,
    /// and builders use stone and sand.
    pub fn burnt(&self, good: usize, k: usize) -> bool {
        self.oil.contains(&k) && !self.oil.contains(&good)
            || self.coal.contains(&k) && !self.coal.contains(&good) && self.building != Some(good)
    }
}

/// How much fuel each country has come to save.
#[derive(Clone, Debug, PartialEq)]
pub struct FuelSaving {
    /// The part of a country's growth that its fuel use does not follow, [`SAVED`] unless told otherwise.
    part: f64,
    /// Log of what a worker made when the section went on, by country.
    from: Vec<f64>,
    /// Log of the fuel burnt for the same work then over that now, by country.
    pub saved: Vec<f64>,
    /// The weights of the goods in what each country's households want, before saving.
    homes: Vec<Vec<f64>>,
}

impl FuelSaving {
    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64(self.part);
        e.f64s(&self.from);
        e.f64s(&self.saved);
    }

    /// Reads the section `encode` writes, of `n` countries; the households' weights are the layout's.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("fuel saving tag".into()));
        }
        let (part, from, saved) = (d.f64()?, d.f64s()?, d.f64s()?);
        let fits = |v: &Vec<f64>| v.len() == n && v.iter().all(|x| x.is_finite());
        if !part.is_finite() || !fits(&from) || !fits(&saved) {
            return Err(DecodeError("fuel saving does not fit".into()));
        }
        Ok(Self {
            part,
            from,
            saved,
            homes: Vec::new(),
        })
    }
}

impl<T: Real> EconWorld<T> {
    /// Has every country save fuel from now on, by `part` of its growth; false where a fuel is not among the goods.
    pub fn open_fuel_saving(&mut self, part: f64) -> bool {
        if Fuels::of(&self.inputs).is_none() {
            return false;
        }
        let n = self.inputs.n_countries();
        self.fuel_saving = Some(FuelSaving {
            part,
            from: (0..n).map(|c| self.grown(c)).collect(),
            saved: vec![0.0; n],
            homes: self.household_wants(),
        });
        true
    }

    /// Has everyone need `more` log units of fuel for the same work from now on, for scenarios.
    pub fn need_fuel(&mut self, more: f64) {
        if let Some(f) = &mut self.fuel_saving {
            f.from.iter_mut().for_each(|x| *x += more / f.part);
        }
        self.save_fuel();
    }

    /// Has everyone burn what they did before the section went on.
    pub(crate) fn close_fuel_saving(&mut self) {
        if let Some(f) = &mut self.fuel_saving {
            f.saved.fill(0.0);
            self.burn();
            self.fuel_saving = None;
        }
    }

    /// The weights of the goods in what each country's households want, before any saving.
    pub(crate) fn household_wants(&self) -> Vec<Vec<f64>> {
        match &self.fuel_saving {
            Some(f) => f.homes.clone(),
            None => self.layout.pigl.iter().map(|w| w.within.clone()).collect(),
        }
    }

    /// A month on: what each country saves follows what its workers have come to make.
    pub(crate) fn save_fuel(&mut self) {
        let Some(mut f) = self.fuel_saving.take() else {
            return;
        };
        let saved: Vec<f64> = (f.from.iter().enumerate())
            .map(|(c, from)| f.part * (self.grown(c) - from))
            .collect();
        let moved = saved != f.saved;
        f.saved = saved;
        self.fuel_saving = Some(f);
        if moved {
            self.fit_fuel();
        }
    }

    /// Takes over a layout just built, which knows of no saving.
    pub(crate) fn refit_fuel(&mut self) {
        let homes = self.layout.pigl.iter().map(|w| w.within.clone()).collect();
        if let Some(f) = &mut self.fuel_saving {
            f.homes = homes;
        }
        self.fit_fuel();
    }

    /// Takes over the layout of the run `from` that this world was read back into, which may have saved more, less or nothing.
    pub(crate) fn restore_fuel(&mut self, from: &Self) {
        if !Arc::ptr_eq(&self.layout, &from.layout) {
            return;
        }
        let homes = from.household_wants();
        let on = self.fuel_saving.is_some();
        if on || from.fuel_saving.is_some() {
            let none = FuelSaving {
                part: 0.0,
                from: Vec::new(),
                saved: vec![0.0; homes.len()],
                homes: Vec::new(),
            };
            self.fuel_saving.get_or_insert(none).homes = homes;
        }
        if self.fuel_saving.is_some() || from.oil_market.is_some() || from.input_choice.is_some() {
            self.burn();
        } else {
            self.fit_fuel();
        }
        if !on {
            self.fuel_saving = None;
        }
    }

    /// [`Self::burn`] where a section is on that changes what is burnt.
    pub(crate) fn fit_fuel(&mut self) {
        if self.fuel_saving.is_some() || self.oil_market.is_some() || self.input_choice.is_some() {
            self.burn();
        }
    }

    /// Sets what makers burn for a unit of their good, by what their country saves, by what oil costs in their province (RFC 0712) and by what
    /// their machines were built for (RFC 0727), and
    /// how much of what households want is fuel.
    pub(crate) fn burn(&mut self) {
        let Some(fuels) = Fuels::of(&self.inputs) else {
            return;
        };
        let inp = &*self.inputs;
        let ent = &inp.enterprises;
        let recipe = match self.params.technology {
            Technology::PuttyClay => &ent.coef,
            Technology::FixedLeontief => &ent.column,
        };
        let left: Vec<f64> = match &self.fuel_saving {
            Some(f) => f.saved.iter().map(|s| libm::exp(-s)).collect(),
            None => vec![1.0; inp.n_countries()],
        };
        let thrift = self.oil_market.as_ref().map(|m| &m.thrift);
        let built = self.input_choice.as_ref();
        let lay = Arc::make_mut(&mut self.layout);
        for e in 0..inp.n_enterprises() {
            let i = ent.province[e] as usize;
            let left = left[inp.country_of(i)];
            // oil comes first among the fuels
            for (n, k) in fuels.all().enumerate() {
                if fuels.burnt(usize::from(ent.good[e]), k) {
                    let kept = match thrift {
                        Some(t) if n < fuels.oil.len() => libm::exp(t[i * fuels.oil.len() + n]),
                        _ => 1.0,
                    };
                    let built = built.map_or(1.0, |c| c.of(inp.n_goods(), e, k));
                    lay.coef[e][k] = recipe[e][k] * left * kept * built;
                }
            }
        }
        let homes = self.fuel_saving.as_ref().map(|f| &f.homes);
        for ((w, homes), left) in (lay.pigl.iter_mut())
            .zip(homes.into_iter().flatten())
            .zip(left)
        {
            w.within.clone_from(homes);
            if left == 1.0 {
                continue;
            }
            // the other goods of its category take what fuel leaves, so the category still sums to 1
            for category in 0..N_CATEGORIES {
                let of = |fuel: bool| -> f64 {
                    let one = |k: &usize| {
                        usize::from(w.category[*k]) == category
                            && fuel == fuels.all().any(|f| f == *k)
                    };
                    (0..homes.len()).filter(one).map(|k| homes[k]).sum()
                };
                let (burnt, other) = (of(true), of(false));
                if burnt == 0.0 || other == 0.0 {
                    continue;
                }
                let more = (burnt + other - burnt * left) / other;
                for k in (0..homes.len()).filter(|&k| usize::from(w.category[k]) == category) {
                    let fuel = fuels.all().any(|f| f == k);
                    w.within[k] *= if fuel { left } else { more };
                }
            }
        }
    }
}
