//! Greenhouse gas emissions (RFC 0680): each country's CO2, methane and nitrous oxide of a month, by
//! source, worked out from what its firms and households used and made in it. Read from the
//! world after a tick; nothing in the model reads it, so a run is the same with and without the
//! table it starts from.

use crate::fuel_saving::Fuels;
use crate::inputs::EconInputs;
use crate::named_goods;
use crate::world::{EconWorld, pop_base_income};

/// The gases: CO2, methane and nitrous oxide.
pub const N_GASES: usize = 3;
/// The sources, in the order of the pack's `econ_emissions`: oil and gas burnt, coal burnt, coal
/// mines, oil and gas wells, industrial processes, farms, waste and other, land use.
pub const N_SOURCES: usize = 8;

/// Gigagrams of each gas by source.
pub type BySource = [[f64; N_GASES]; N_SOURCES];

const MONTHS: f64 = 12.0;

/// What drives each source of each country: units of fuel burnt, units made or persons. Land use
/// has no driver until the model has land (1).
pub(crate) type Activity = Vec<[f64; N_SOURCES]>;

/// The activity of a month in which enterprise `e` uses `used(e, k)` units of good `k` and makes `made(e)`, final buyers
/// in province `i` take `bought(i, k)` and `people(p)` persons live in pop `p`.
fn activity(
    inp: &EconInputs,
    used: impl Fn(usize, usize) -> f64,
    made: impl Fn(usize) -> f64,
    bought: impl Fn(usize, usize) -> f64,
    people: impl Fn(usize) -> f64,
) -> Activity {
    let fuels = Fuels::of(inp).expect("emissions: a pack with fuels");
    let (oil, coal) = (&fuels.oil, &fuels.coal);
    let [processed, fields] = [&named_goods::PROCESSED[..], &named_goods::FIELDS].map(|names| {
        let goods = named_goods::of(&inp.goods, names);
        assert!(!goods.is_empty(), "emissions: no good named {}", names[0]);
        goods
    });
    let mut out = vec![[0.0; N_SOURCES]; inp.n_countries()];
    for c in &mut out {
        c[7] = 1.0;
    }
    for e in 0..inp.n_enterprises() {
        let i = inp.enterprises.province[e] as usize;
        let g = usize::from(inp.enterprises.good[e]);
        let c = &mut out[inp.country_of(i)];
        for (source, of) in [(0, oil), (1, coal)] {
            for &fuel in of {
                if fuels.burnt(g, fuel) {
                    c[source] += used(e, fuel);
                }
            }
        }
        for (source, of) in [(2, coal), (3, oil), (4, &processed), (5, &fields)] {
            if of.contains(&g) {
                c[source] += made(e);
            }
        }
    }
    for i in 0..inp.n_provinces() {
        let c = &mut out[inp.country_of(i)];
        for (source, of) in [(0, oil), (1, coal)] {
            for &fuel in of {
                c[source] += bought(i, fuel);
            }
        }
    }
    for (p, &i) in inp.pops.province.iter().enumerate() {
        out[inp.country_of(i as usize)][6] += people(p);
    }
    out
}

impl EconWorld {
    /// The activity of a month in the state this world opens in, whose emissions are the table's: what each enterprise
    /// makes, its inputs for that, and what each pop buys of its income at the opening prices.
    pub(crate) fn opening_activity(&self) -> Activity {
        let (inp, lay, ng) = (self.inputs(), self.layout(), self.inputs.n_goods());
        let (made, income) = match &inp.steady {
            Some(s) => (s.output.clone(), s.income.clone()),
            None => {
                let ent = &inp.enterprises;
                let made = (0..inp.n_enterprises()).map(|e| ent.a[e] * ent.va0[e] / lay.a_va[e]);
                let each = pop_base_income(inp, self.params());
                let income = each.iter().zip(&inp.pops.population).map(|(y, n)| y * n);
                (made.collect(), income.collect())
            }
        };
        let mut bought = vec![0.0; inp.n_provinces() * ng];
        let mut of_pop = vec![0.0; ng];
        for (k, &i) in inp.pops.province.iter().enumerate() {
            let cells = i as usize * ng..(i as usize + 1) * ng;
            let price = &self.price_index[cells.clone()];
            lay.pop_demand(inp, self.params(), k, price, income[k], &mut of_pop);
            for (sum, x) in bought[cells].iter_mut().zip(&of_pop) {
                *sum += x;
            }
        }
        activity(
            inp,
            |e, k| lay.coef[e][k] * made[e],
            |e| made[e],
            |i, k| bought[i * ng + k],
            |p| inp.pops.population[p],
        )
    }

    /// What each country emitted in the last month, gigagrams by source and gas; `None` in a pack
    /// without `econ_emissions`. A source emits per unit of its activity what it did in
    /// the state the world opened in: the model's fuels don't get cleaner, though `section.fuel_saving` burns less of them. One without activity then
    /// keeps its emissions of then.
    pub fn emissions(&self) -> Option<Vec<BySource>> {
        let inp = self.inputs();
        let table = inp.emissions.as_ref()?;
        let (ng, sc, lay) = (inp.n_goods(), &self.scratch, self.layout());
        let now = activity(
            inp,
            |e, k| sc.input_used[e * ng + k],
            |e| self.output[e],
            |i, k| {
                let cell = i * ng + k;
                let pops: f64 = lay.pops(i).map(|p| sc.pop_demand[p * ng + k]).sum();
                let state = sc.gov_spend.get(cell).filter(|v| **v > 0.0);
                pops + state.map_or(0.0, |v| v / self.price_index[cell])
            },
            |p| self.people.population[p],
        );
        let base = self.emissions_base.as_ref()?;
        let month = |c: usize, s: usize| {
            let (now, base) = (now[c][s], base[c][s]);
            table[c][s].map(|gg| gg / MONTHS * if base > 0.0 { now / base } else { 1.0 })
        };
        let countries = 0..inp.n_countries();
        Some(
            countries
                .map(|c| std::array::from_fn(|s| month(c, s)))
                .collect(),
        )
    }
}
