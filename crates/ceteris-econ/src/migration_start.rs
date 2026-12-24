//! Migration at the start of a run (`section.migration`; `specs/pop/SPEC.md`, Migration; RFC
//! 0580): the moving costs that make the run's first month move the persons the pack's
//! `econ_migrants` counts, the values those costs hold still at, and the
//! residents from abroad.

use std::collections::BTreeMap;

use crate::distance::great_circle_km;
use crate::edit::EditError;
use crate::migration::{ChoiceSet, Migration};
use crate::world::EconWorld;

/// Discount factor a month: Caliendo, Dvorkin and Parro's (2019) 0.99 a quarter, `0.99^(1/3)`
/// (ADR 0990).
pub const BETA: f64 = 0.9966554934125964;

/// Dispersion of tastes a month (P16; ADR 0990): the regression of yearly flows on last year's
/// destination income that Ortega and Peri (2013) run gives their 0.76 on this model's flows.
pub const NU: f64 = 102.0;

/// Exponent of distance in moves within a country (ADR 0991).
pub const DISTANCE_DECAY: f64 = 1.35;

/// Destinations an origin province considers at the most in its own country, and destination
/// countries an origin country keeps by size of flow (ADR 0992).
const DOMESTIC: usize = 40;
const COUNTRIES: usize = 24;
/// Origins every destination country keeps beside them.
const ORIGINS: usize = 3;

/// One row of `econ_migrants`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    /// Country index of the origin.
    pub origin: usize,
    /// Country index of the destination; the origin's own for moves between its provinces.
    pub destination: usize,
    /// Persons of the origin living in the destination.
    pub stock: f64,
    /// Persons moving a year.
    pub flow: f64,
}

/// What the section starts from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Migrants {
    /// The table's rows.
    pub pairs: Vec<Pair>,
    /// Longitude and latitude of each run province, degrees.
    pub at: Vec<[f64; 2]>,
}

/// Expected movers of the first month by origin province: (destination, persons).
type Movers = Vec<BTreeMap<usize, f64>>;

/// Switches migration on in `w` from the table in its inputs.
///
/// # Errors
///
/// `target` refused by name: without the table, without the population section, and for a
/// province that would lose half its persons in a month.
pub fn open(w: &mut EconWorld, target: &str) -> Result<(), EditError> {
    let table = w
        .inputs()
        .migrants
        .clone()
        .ok_or_else(|| EditError::NoTable {
            target: target.to_owned(),
            table: "econ_migrants".into(),
        })?;
    let Some((_, cohorts)) = &w.pop else {
        return Err(EditError::NeedsSection {
            target: target.to_owned(),
            needs: "section.population".into(),
        });
    };
    let (np, nc) = (w.inputs().n_provinces(), w.inputs().n_countries());
    let country: Vec<usize> = (0..np).map(|i| w.inputs().country_of(i)).collect();
    let persons: Vec<f64> = cohorts
        .province_totals()
        .iter()
        .map(|&n| n as f64)
        .collect();
    let movers = movers(&table, &country, &persons, nc);
    let wage = crate::systems::province_wages(w);
    let mut m = invert(&movers, &persons, &wage, nc).map_err(|p| {
        let c = country[p];
        EditError::NoStart {
            target: target.to_owned(),
            detail: format!("province {p} of country {c} would lose half its persons in a month"),
        }
    })?;
    for pair in table.pairs.iter().filter(|p| p.origin != p.destination) {
        m.diaspora[pair.origin * nc + pair.destination] = pair.stock.round() as u64;
    }
    w.migration = Some(m);
    Ok(())
}

/// The table's flows over provinces, a month of them.
///
/// Within a country the flow between two provinces is in proportion to both populations over
/// their distance to the power [`DISTANCE_DECAY`], so a province gains what it loses. Between
/// countries origins and destinations both take their share of their country's persons, met in
/// province order.
fn movers(table: &Migrants, country: &[usize], persons: &[f64], nc: usize) -> Movers {
    let mut of: Vec<Vec<usize>> = vec![Vec::new(); nc];
    for (p, &c) in country.iter().enumerate() {
        if persons[p] > 0.0 {
            of[c].push(p);
        }
    }
    let mut out: Movers = vec![BTreeMap::new(); country.len()];
    for pair in table.pairs.iter().filter(|p| p.origin == p.destination) {
        domestic(
            &of[pair.origin],
            persons,
            &table.at,
            pair.flow / 12.0,
            &mut out,
        );
    }
    for (o, d, flow) in kept(table, nc) {
        abroad(&of[o], &of[d], persons, flow / 12.0, &mut out);
    }
    out
}

/// Moves between the provinces `of` a country, `flow` in all.
fn domestic(of: &[usize], persons: &[f64], at: &[[f64; 2]], flow: f64, out: &mut Movers) {
    let pull = |o: usize, d: usize| {
        let km = great_circle_km(at[o][0], at[o][1], at[d][0], at[d][1]).max(1.0);
        persons[o] * persons[d] * libm::pow(km, -DISTANCE_DECAY)
    };
    // each origin with its strongest destinations and the pull of all of them
    let mut rows = Vec::with_capacity(of.len());
    for &o in of {
        let mut row: Vec<(usize, f64)> = of
            .iter()
            .filter(|&&d| d != o)
            .map(|&d| (d, pull(o, d)))
            .collect();
        let whole: f64 = row.iter().map(|x| x.1).sum();
        row.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        row.truncate(DOMESTIC);
        rows.push((o, row, whole));
    }
    let all: f64 = rows.iter().map(|r| r.2).sum();
    for (o, row, whole) in rows {
        let near: f64 = row.iter().map(|x| x.1).sum();
        for (d, pull) in row {
            // the provinces left out are the farthest and smallest: the kept ones carry them
            out[o].insert(d, flow * (whole / all) * (pull / near));
        }
    }
}

/// The country pairs kept, with their yearly flow: the largest [`COUNTRIES`] of each origin and
/// the largest [`ORIGINS`] of each destination, scaled so that every destination still admits its
/// whole flow.
fn kept(table: &Migrants, nc: usize) -> Vec<(usize, usize, f64)> {
    let mut rows: Vec<(usize, usize, f64)> = table
        .pairs
        .iter()
        .filter(|p| p.origin != p.destination && p.flow > 0.0)
        .map(|p| (p.origin, p.destination, p.flow))
        .collect();
    rows.sort_by(|a, b| b.2.total_cmp(&a.2).then((a.0, a.1).cmp(&(b.0, b.1))));
    let (mut from, mut into) = (vec![0; nc], vec![0; nc]);
    let mut whole = vec![0.0; nc];
    let mut near = vec![0.0; nc];
    rows.retain(|&(o, d, flow)| {
        whole[d] += flow;
        let keep = from[o] < COUNTRIES || into[d] < ORIGINS;
        if keep {
            (from[o], into[d]) = (from[o] + 1, into[d] + 1);
            near[d] += flow;
        }
        keep
    });
    rows.iter()
        .map(|&(o, d, flow)| (o, d, flow * whole[d] / near[d]))
        .collect()
}

/// `flow` persons from the provinces `from` to the provinces `to`, both in proportion to their
/// persons: the two cumulative shares are walked together, so an origin meets the destinations
/// whose share overlaps its own and the pair has fewer than `from.len() + to.len()` entries.
fn abroad(from: &[usize], to: &[usize], persons: &[f64], flow: f64, out: &mut Movers) {
    let total = |of: &[usize]| of.iter().map(|&p| persons[p]).sum::<f64>();
    let (all_from, all_to) = (total(from), total(to));
    let (mut i, mut j) = (0, 0);
    let share = |of: &[usize], k: usize, all: f64| of.get(k).map_or(0.0, |&p| persons[p] / all);
    let (mut left, mut room) = (share(from, 0, all_from), share(to, 0, all_to));
    while i < from.len() && j < to.len() {
        let met = left.min(room);
        if met > 0.0 {
            *out[from[i]].entry(to[j]).or_default() += flow * met;
        }
        (left, room) = (left - met, room - met);
        // a rest of rounding error ends with its province
        if left <= 1e-15 {
            i += 1;
            left = share(from, i, all_from);
        }
        if room <= 1e-15 {
            j += 1;
            room = share(to, j, all_to);
        }
    }
}

/// The migration whose first month moves `movers` in expectation at the wages `wage`, with
/// values that stay where they are while wages do (ADR 0989): with `s` the monthly shares and
/// `u = ln wage`, `V_o = (u_o - nu ln s_oo) / (1 - beta)` and
/// `m_od = beta (V_d - V_o) - nu ln(s_od / s_oo)`.
///
/// # Errors
///
/// The province that would lose half its persons in a month.
fn invert(movers: &Movers, persons: &[f64], wage: &[f64], nc: usize) -> Result<Migration, usize> {
    let mut stay = Vec::with_capacity(movers.len());
    for (o, row) in movers.iter().enumerate() {
        let out: f64 = row.values().sum::<f64>();
        let s = if out > 0.0 {
            1.0 - out / persons[o]
        } else {
            1.0
        };
        if s <= 0.5 {
            return Err(o);
        }
        stay.push(s);
    }
    let v: Vec<f64> = (0..movers.len())
        .map(|o| (libm::log(wage[o].max(1e-12)) - NU * libm::log(stay[o])) / (1.0 - BETA))
        .collect();
    let rows = movers
        .iter()
        .enumerate()
        .map(|(o, row)| {
            let mut costs: Vec<(u32, f64)> = row
                .iter()
                .map(|(&d, &flow)| {
                    let s = flow / persons[o];
                    let m = BETA * (v[d] - v[o]) - NU * libm::log(s / stay[o]);
                    (d as u32, m)
                })
                .collect();
            costs.push((o as u32, 0.0));
            costs.sort_by_key(|x| x.0);
            costs
        })
        .collect();
    let mut m = Migration::new(ChoiceSet::from_rows(rows), nc, BETA, NU, 1.0);
    m.v = v;
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(origin: usize, destination: usize, flow: f64) -> Pair {
        Pair {
            origin,
            destination,
            stock: 0.0,
            flow,
        }
    }

    /// Provinces 0 to 2 of country 0, 3 and 4 of country 1, on the equator.
    fn small() -> (Migrants, Vec<usize>, Vec<f64>) {
        let table = Migrants {
            pairs: vec![
                pair(0, 0, 1200.0),
                pair(0, 1, 240.0),
                pair(1, 0, 120.0),
                pair(1, 1, 600.0),
            ],
            at: vec![[0.0, 0.0], [1.0, 0.0], [3.0, 0.0], [20.0, 0.0], [21.0, 0.0]],
        };
        let persons = vec![1e6, 2e6, 5e5, 3e6, 1e6];
        (table, vec![0, 0, 0, 1, 1], persons)
    }

    #[test]
    fn provinces_carry_their_countries_flows() {
        let (table, country, persons) = small();
        let m = movers(&table, &country, &persons, 2);
        let between = |a: usize, b: usize| -> f64 {
            m.iter()
                .zip(&country)
                .filter(|&(_, &c)| c == a)
                .flat_map(|(row, _)| row)
                .filter(|&(&d, _)| country[d] == b)
                .map(|(_, &n)| n)
                .sum()
        };
        for p in &table.pairs {
            let got = between(p.origin, p.destination);
            assert!((got - p.flow / 12.0).abs() < 1e-9, "{p:?}: {got}");
        }
        // inside a country a province gains what it loses
        for o in 0..3 {
            let out: f64 = m[o].iter().filter(|x| *x.0 < 3).map(|x| x.1).sum();
            let back: f64 = (0..3).filter_map(|p| m[p].get(&o)).sum();
            assert!((out - back).abs() < 1e-9 * out, "{o}: {out} {back}");
        }
        // abroad, origins and destinations take their share of their country's persons
        let leave = |o: usize| m[o].iter().filter(|x| *x.0 > 2).map(|x| x.1).sum::<f64>();
        assert!((leave(1) / leave(0) - 2.0).abs() < 1e-9);
        let arrive = |d: usize| (0..3).filter_map(|o| m[o].get(&d)).sum::<f64>();
        assert!((arrive(3) / arrive(4) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_destination_keeps_its_whole_flow_when_small_origins_are_dropped() {
        // one origin sends to 30 countries; the smallest are kept only as a destination's own
        // largest origins, and what each destination admits stays whole
        let nc = 40;
        let pairs = (1..40)
            .flat_map(|d| (0..d.min(6)).map(move |o| pair(o, d, 100.0 / (o + 1) as f64 / d as f64)))
            .collect();
        let table = Migrants { pairs, at: vec![] };
        let kept = kept(&table, nc);
        assert!(kept.len() < table.pairs.len());
        for d in 1..nc {
            let whole: f64 = table
                .pairs
                .iter()
                .filter(|p| p.destination == d)
                .map(|p| p.flow)
                .sum();
            let got: f64 = kept.iter().filter(|r| r.1 == d).map(|r| r.2).sum();
            assert!((got - whole).abs() < 1e-9 * whole, "{d}");
        }
    }

    #[test]
    fn the_first_month_moves_what_the_table_counts_and_values_stay() {
        let (table, country, persons) = small();
        let target = movers(&table, &country, &persons, 2);
        let wage = [1.0, 1.5, 0.4, 8.0, 6.0];
        let m = invert(&target, &persons, &wage, 2).unwrap();
        for (o, row) in target.iter().enumerate() {
            let s = crate::migration::shares(&m.v, &m.choice, o, BETA, NU);
            for (&d, share) in m.choice.destinations(o).iter().zip(s) {
                if d as usize != o {
                    let want = row[&(d as usize)];
                    let got = share * persons[o];
                    assert!((got - want).abs() < 1e-6 * want, "{o} to {d}: {got} {want}");
                }
            }
        }
        // the value recursion returns the values it starts from
        let u: Vec<f64> = wage.iter().map(|&w| libm::log(w)).collect();
        let next = crate::migration::update_values(&m.v, &u, &m.choice, BETA, NU);
        for (o, (v, start)) in next.iter().zip(&m.v).enumerate() {
            assert!((v - start).abs() < 1e-6, "{o}: {v} {start}");
        }
    }

    /// Ortega and Peri's (2013) regression on the model: log flows of a year on the log income of
    /// the year before, destination fixed effects, 1980 to 2006, relative incomes a random walk.
    /// A shock before the sample is a constant and drops out, so the slope is the sum over the
    /// months of the sample of what a unit shock in each adds.
    #[test]
    fn yearly_flows_answer_income_as_ortega_and_peri_measure() {
        const YEARS: usize = 27;
        let within = |x: &[f64]| -> Vec<f64> {
            let years: Vec<f64> = x.chunks(12).map(|y| y.iter().sum::<f64>() / 12.0).collect();
            let mean = years.iter().sum::<f64>() / years.len() as f64;
            years.iter().map(|y| y - mean).collect()
        };
        let (mut num, mut den) = (0.0, 0.0);
        for shock in 0..12 * YEARS + 12 {
            // log income, and the log flow beta V / nu with the value V of the migrants' recursion
            let (mut income, mut flow, mut v) = (Vec::new(), Vec::new(), 0.0);
            for t in 0..12 * YEARS + 12 {
                let u = f64::from(u8::from(t >= shock));
                v = u + BETA * v;
                income.push(u);
                flow.push(BETA * v / NU);
            }
            let (x, y) = (within(&income[..12 * YEARS]), within(&flow[12..]));
            num += x.iter().zip(&y).map(|(a, b)| a * b).sum::<f64>();
            den += x.iter().map(|a| a * a).sum::<f64>();
        }
        assert!((num / den - 0.76).abs() < 0.001, "{}", num / den);
    }

    #[test]
    fn a_province_that_would_empty_is_refused() {
        let (_, country, _) = small();
        let table = Migrants {
            pairs: vec![pair(0, 1, 12.0 * 60.0)],
            at: vec![[0.0, 0.0]; 5],
        };
        let persons = [100.0, 0.0, 0.0, 1.0, 1.0];
        let m = movers(&table, &country, &persons, 2);
        assert_eq!(invert(&m, &persons, &[1.0; 5], 2).unwrap_err(), 0);
    }
}
