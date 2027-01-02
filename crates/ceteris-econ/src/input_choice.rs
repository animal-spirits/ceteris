//! New machines are built to use less of what has become dear (RFC 0727, `section.input_choice`). A machine, once built, uses for a unit
//! of its good what it was made to use. A part [`TURNOVER`] of a country's machines is replaced each month, and the new ones use the mix
//! that is cheapest at that month's prices, as far as [`MATERIALS`] and [`ENERGY`] let one input stand in for another (putty-clay,
//! ADR 0020).

use ceteris_core::real::Real;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use rayon::prelude::*;

use crate::fuel_saving::Fuels;
use crate::inputs::EconInputs;
use crate::named_goods::{self, POWER};
use crate::sector_growth::SectorGrowth;
use crate::world::EconWorld;

/// Opens the section of a snapshot, which follows the oil market's.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F68;

/// P38, by how much less of a material new machines use for each log unit that it gets dearer beside the other things they use: the mean
/// of 1.03, 0.83, 0.69, 0.78 and 0.57 for plants of the United States in 1987 to 2007 (Oberfield and Raval 2021; ADR 1327).
pub const MATERIALS: f64 = 0.78;

/// P366, the same for energy: what industry in 15 rich countries came to burn less in the end for each log unit of its price, 1962 to
/// 2003 (Adeyemi and Hunt 2007; ADR 1327).
pub const ENERGY: f64 = 0.52;

/// P367, the part of the machines replaced in a month: industry closed 6.9% a year of the gap to that end (the same; ADR 1328).
pub const TURNOVER: f64 = 0.005_940_6;

/// Months between two choices, each for the machines of all of them.
const QUARTER: u32 = 3;

/// The furthest that a price is taken to move beside the cost of labour, a factor either way: beyond it nobody has a record.
const FURTHEST: f64 = 1e3;

/// What the machines of each enterprise use for a unit of its good.
#[derive(Clone, Debug, PartialEq)]
pub struct InputChoice {
    /// Per enterprise and good, by how many log units the good was dearer for it than at the prices of the recipes, beside its work, when
    /// the section went on. A world that opens with a shock takes the whole choice of the one without it.
    first: Vec<f64>,
    /// Per enterprise, its units of each good and then of its own work, over those of the opening.
    pub uses: Vec<f64>,
}

impl InputChoice {
    /// The factor on good `k` in what enterprise `e` uses, of `ng` goods; that on its own work at `ng`.
    pub(crate) fn of(&self, ng: usize, e: usize, k: usize) -> f64 {
        self.uses[e * (ng + 1) + k]
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.first);
        e.f64s(&self.uses);
    }

    /// Reads the section `encode` writes, for the world of `inp`.
    pub fn decode(d: &mut Decoder, inp: &EconInputs) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("input choice tag".into()));
        }
        let (first, uses) = (d.f64s()?, d.f64s()?);
        let ng = inp.n_goods();
        let fits = first.len() == inp.n_enterprises() * ng
            && uses.len() == inp.n_enterprises() * (ng + 1)
            && uses.iter().all(|x| x.is_finite() && *x >= 0.0);
        if !fits {
            return Err(DecodeError("input choice does not fit".into()));
        }
        Ok(Self { first, uses })
    }
}

/// How an input can be replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Burnt or plugged in, [`ENERGY`].
    Energy,
    /// Worked on, [`MATERIALS`].
    Material,
    /// What the good is made of in so far as it is the same stuff, as crude is for fuel: nothing stands in for it.
    Fixed,
}

/// What the cheapest new machine uses of each input over what those of the opening do, and of work last. `input` has what each input
/// was of the cost at the opening, its kind, and the log of its price over that of work since; work makes up the rest of the cost.
/// Energy stands in for everything else together at [`ENERGY`], and within that the materials and work for one another at
/// [`MATERIALS`].
fn cheapest(input: &[(f64, Kind, f64)], out: &mut [f64]) {
    let of = |kind: Kind| input.iter().filter(move |x| x.1 == kind && x.0 > 0.0);
    let share = |kind: Kind| of(kind).map(|x| x.0).sum::<f64>();
    let (energy, material) = (share(Kind::Energy), share(Kind::Material));
    let work = (1.0 - input.iter().map(|x| x.0).sum::<f64>()).max(0.0);
    let rest = material + work;
    out.fill(1.0);
    if rest <= 0.0 {
        return;
    }
    // the log of what a unit of each nest costs, over the opening
    let nest = |parts: &mut dyn Iterator<Item = (f64, f64)>, elasticity: f64| -> f64 {
        let (mut sum, mut all) = (0.0, 0.0);
        for (share, dearer) in parts {
            sum += share * libm::exp((1.0 - elasticity) * dearer);
            all += share;
        }
        libm::log(sum / all) / (1.0 - elasticity)
    };
    let others = nest(
        &mut of(Kind::Material).map(|x| (x.0, x.2)).chain([(work, 0.0)]),
        MATERIALS,
    );
    let all = match energy > 0.0 {
        true => nest(
            &mut of(Kind::Energy).map(|x| (x.0, x.2)).chain([(rest, others)]),
            ENERGY,
        ),
        false => others,
    };
    let inner = -ENERGY * (others - all);
    for (x, &(share, kind, dearer)) in out.iter_mut().zip(input) {
        *x = match kind {
            _ if share <= 0.0 => 1.0,
            Kind::Energy => libm::exp(-ENERGY * (dearer - all)),
            Kind::Material => libm::exp(-MATERIALS * (dearer - others) + inner),
            Kind::Fixed => 1.0,
        };
    }
    out[input.len()] = libm::exp(MATERIALS * others + inner);
}

impl<T: Real + Send + Sync> EconWorld<T> {
    /// Has enterprises build their new machines for the prices of the day from now on.
    pub(crate) fn open_input_choice(&mut self) {
        let (ng, n) = (self.inputs.n_goods(), self.inputs.n_enterprises());
        self.input_choice = Some(InputChoice {
            first: self.beside_work(),
            uses: vec![1.0; n * (ng + 1)],
        });
    }

    /// Has every machine use what those of the opening did.
    pub(crate) fn close_input_choice(&mut self) {
        if let Some(c) = &mut self.input_choice {
            c.uses.fill(1.0);
            self.fit_inputs();
            self.input_choice = None;
        }
    }

    /// Per enterprise and good, by how many log units the good is dearer for it than at the prices of the recipes, beside what its own
    /// work on a unit costs. What sectors that grow apart do to that isn't counted, since the recipes follow it already (RFC 0717).
    fn beside_work(&self) -> Vec<f64> {
        let (inp, ng) = (&*self.inputs, self.inputs.n_goods());
        let ent = &inp.enterprises;
        let buyer = crate::systems::buyer_index(self);
        let index = buyer.as_deref().unwrap_or(&self.price_index);
        let apart = self.sector_growth.as_ref().map(SectorGrowth::beside_work);
        (0..inp.n_enterprises())
            .into_par_iter()
            .flat_map_iter(|e| {
                let (i, g) = (ent.province[e] as usize, usize::from(ent.good[e]));
                let (a, _) = crate::systems::tech(inp, &self.scratch.drift, &self.scratch.cap, e);
                let work = libm::log(self.wage[i].value() / inp.provinces.w0[i] / (a / ent.a[e]));
                let of = (inp.country_of(i) * ng + g) * ng;
                let apart = apart.as_deref();
                (index[i * ng..(i + 1) * ng].iter())
                    .zip(&inp.provinces.base_price[i])
                    .enumerate()
                    .map(move |(k, (p, base))| {
                        libm::log(p.value() / base) - work - apart.map_or(0.0, |x| x[of + k])
                    })
            })
            .collect()
    }

    /// Once a quarter, replaces a part of the machines by ones that are cheapest at the prices of the day.
    pub(crate) fn choose_inputs(&mut self, tick: u32) {
        if !(tick + 1).is_multiple_of(QUARTER) {
            return;
        }
        let Some(mut c) = self.input_choice.take() else {
            return;
        };
        let now = self.beside_work();
        let inp = &*self.inputs;
        let ng = inp.n_goods();
        let fuels = Fuels::of(inp);
        let power = named_goods::of(&inp.goods, &POWER);
        let kind = |g: usize, k: usize| match &fuels {
            _ if power.contains(&k) => Kind::Energy,
            Some(f) if f.burnt(g, k) => Kind::Energy,
            Some(f) if f.all().any(|x| x == k) => Kind::Fixed,
            _ => Kind::Material,
        };
        let kinds: Vec<Kind> = (0..ng * ng).map(|x| kind(x / ng, x % ng)).collect();
        let new = 1.0 - libm::pow(1.0 - TURNOVER, f64::from(QUARTER));
        let most = libm::log(FURTHEST);
        let ent = &inp.enterprises;
        // where oil has a rule of its own for what is burnt at once, new machines make up what is left of the whole answer
        let thrift = self
            .oil_market
            .as_ref()
            .map(|m| (&m.thrift, fuels.as_ref()));
        let InputChoice { first, uses } = &mut c;
        (uses.par_chunks_exact_mut(ng + 1))
            .enumerate()
            .for_each_init(
                || (vec![(0.0, Kind::Fixed, 0.0); ng], vec![1.0; ng + 1]),
                |(input, best), (e, uses)| {
                    let (i, g) = (ent.province[e] as usize, usize::from(ent.good[e]));
                    let country = inp.country_of(i);
                    let mut cost = 1.0 - (0..ng).map(|k| inp.a(country, k, g)).sum::<f64>();
                    for (k, x) in input.iter_mut().enumerate() {
                        let first = first[e * ng + k];
                        let dearer = now[e * ng + k] - first;
                        // nobody builds for a good that isn't sold, and what needs it stays as it is
                        *x = if dearer.is_finite() {
                            (
                                inp.a(country, k, g) * libm::exp(first),
                                kinds[g * ng + k],
                                dearer.clamp(-most, most),
                            )
                        } else {
                            (0.0, Kind::Fixed, 0.0)
                        };
                        cost += x.0;
                    }
                    input.iter_mut().for_each(|x| x.0 /= cost);
                    cheapest(input, best);
                    if let Some((t, Some(f))) = thrift {
                        for (n, &k) in f.oil.iter().enumerate() {
                            if f.burnt(g, k) {
                                best[k] *= libm::exp(-t[i * f.oil.len() + n]);
                            }
                        }
                    }
                    for (k, (x, best)) in uses.iter_mut().zip(best).enumerate() {
                        if k == ng || now[e * ng + k].is_finite() {
                            *x += new * (*best - *x);
                        }
                    }
                },
            );
        self.input_choice = Some(c);
        self.fit_inputs();
    }

    /// Sets what goes into a unit of each good by every section that changes it.
    pub(crate) fn fit_inputs(&mut self) {
        self.burn();
        self.fit_recipes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A maker whose cost is 4% energy, 46% materials and 50% work.
    fn maker(energy: f64, material: f64) -> [f64; 3] {
        let mut out = [0.0; 3];
        let input = [
            (0.04, Kind::Energy, energy),
            (0.46, Kind::Material, material),
        ];
        cheapest(&input, &mut out);
        out
    }

    /// At the old prices the old recipe is the cheapest. When an input gets dearer new machines use less of it by its elasticity, less
    /// what its own part of the cost takes off, and the new recipe costs less than the old one and no more than any near it.
    #[test]
    fn new_machines_use_less_of_what_is_dear() {
        assert!(maker(0.0, 0.0).iter().all(|x| (x - 1.0).abs() < 1e-15));
        assert!(maker(0.3, 0.3)[2] > 1.0);
        let up = maker(0.1, 0.0);
        assert!(
            (libm::log(up[0]) / 0.1 + ENERGY * 0.96).abs() < 2e-3,
            "{up:?}"
        );
        let up = maker(0.0, 0.1);
        assert!(
            (libm::log(up[1]) / 0.1 + MATERIALS * 0.52).abs() < 2e-2,
            "{up:?}"
        );
        // along the isoquant the first-order change of cost at the old prices is zero
        let small = maker(1e-4, -2e-4);
        let moved = 0.04 * (small[0] - 1.0) + 0.46 * (small[1] - 1.0) + 0.5 * (small[2] - 1.0);
        assert!(moved.abs() < 1e-7, "{moved}");
        let cost = |r: [f64; 3], e: f64, m: f64| {
            0.04 * r[0] * libm::exp(e) + 0.46 * r[1] * libm::exp(m) + 0.5 * r[2]
        };
        for (e, m) in [(3.0, 0.0), (0.0, 1.0), (-1.0, 0.5)] {
            let best = cost(maker(e, m), e, m);
            assert!(best < cost([1.0; 3], e, m));
            for other in [(e + 0.1, m), (e - 0.1, m), (e, m + 0.1), (e, m - 0.1)] {
                assert!(best <= cost(maker(other.0, other.1), e, m) + 1e-12);
            }
        }
    }

    /// The United States' factories after 1972, with bands set before the first run. Energy got two and a half times as dear in real terms
    /// by 1982, and they then burnt about a third less for a unit (Linn 2006). New machines alone are slower: they make about a tenth of
    /// it by 1982 and a fifth by 1988, so the record's fall has other causes too (RFC 0727).
    #[test]
    fn machines_answer_the_seventies_slowly() {
        let year = |of: &dyn Fn(u32) -> f64, years: u32| {
            let (mut uses, mut burnt) = (1.0, Vec::new());
            let new = 1.0 - libm::pow(1.0 - TURNOVER, f64::from(QUARTER));
            for quarter in 1..=4 * years {
                uses += new * (maker(of(quarter), 0.0)[0] - uses);
                if quarter % 4 == 0 {
                    burnt.push(1.0 - uses);
                }
            }
            burnt
        };
        let seventies = |quarter: u32| libm::log(2.5) * (f64::from(quarter) / 40.0).min(1.0);
        let less = year(&seventies, 16);
        assert!((0.01..0.06).contains(&less[3]), "1976: {}", less[3]);
        assert!((0.10..0.17).contains(&less[9]), "1982: {}", less[9]);
        // for good: half a percent for each percent, 6.9% of the way a year
        let lasting = year(&|_| 0.01, 40);
        assert!((lasting[0] / 0.01 - 0.036).abs() < 0.003, "{}", lasting[0]);
        assert!((lasting[39] / 0.01 - 0.52 * 0.96 * 0.943).abs() < 0.01);
    }
}
