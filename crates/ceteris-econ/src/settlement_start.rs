//! Settlement classes at the start of a run (`section.settlement`; `specs/pop/SPEC.md`, D3; RFC
//! 0581): the class amenities B_pc that carry on each province's change of the five years before
//! the origin (P215, ADR 0703), and the moving cost of each country at which people leave its
//! towns and cities as often as censuses find (ADR 0704).

use crate::edit::EditError;
use crate::settlement::{CITY, N_CLASS, RURAL, Settlement, TOWN, USD_2019_PER_2000, premium};
use crate::world::EconWorld;

/// Dispersion of tastes over the classes a month (ADR 0997). The choice reads the wage of the
/// month and no future ones, so a lasting 1% changes a flow by `1 / nu` percent: Ortega and Peri's
/// (2013) 0.76, as in migration (P16).
pub const NU: f64 = 1.0 / 0.76;

/// Congestion P167 (ADR 0998): the elasticity of a city's costs to its population.
pub const CONGESTION: f64 = 0.03;

/// Months of the change the pack's table spans.
const MONTHS_BEFORE: f64 = 60.0;

/// Amenity of a class nobody lives in, below the others: no share goes there.
const ABSENT: f64 = -1e3;

/// Persons by class.
pub type Classes = [f64; N_CLASS];

/// What the section starts from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettlementStart {
    /// Persons of each run province by class at the origin.
    pub now: Vec<Classes>,
    /// The same persons in the class shares of five years before.
    pub before: Vec<Classes>,
    /// GDP per person of each country at the origin, current USD.
    pub income: Vec<f64>,
    /// World Bank region of each country.
    pub region: Vec<String>,
}

/// Share of the people of towns and cities who move to the country in a year, by World Bank region
/// (ADR 0997).
fn returning(region: &str) -> f64 {
    if region.starts_with("Sub-Saharan Africa") {
        0.034
    } else if region.starts_with("Latin America") {
        0.0064
    } else if region.starts_with("North America") || region.starts_with("Europe") {
        0.0059
    } else {
        // South and East Asia, the Middle East and North Africa, and the rest of world
        0.014
    }
}

/// Switches the classes on in `w` from the table in its inputs.
///
/// # Errors
///
/// `target` refused by name without the table and without the population and migration sections.
pub fn open(w: &mut EconWorld, target: &str) -> Result<(), EditError> {
    let table = w
        .inputs()
        .settlement
        .clone()
        .ok_or_else(|| EditError::NoTable {
            target: target.to_owned(),
            table: "econ_settlement".into(),
        })?;
    for (on, needs) in [
        (w.pop.is_some(), "section.population"),
        (w.migration.is_some(), "section.migration"),
    ] {
        if !on {
            return Err(EditError::NeedsSection {
                target: target.to_owned(),
                needs: needs.into(),
            });
        }
    }
    let country: Vec<usize> = (0..w.inputs().n_provinces())
        .map(|p| w.inputs().country_of(p))
        .collect();
    let mut s = settle(&table, &country);
    let (_, cohorts) = w.pop.as_ref().expect("checked above");
    s.sync_totals(&cohorts.province_totals());
    s.rescale.fill(0.0);
    s.housing = s.persons.iter().map(|&n| n as f64).collect();
    w.settlement = Some(s);
    Ok(())
}

/// The section for the provinces of `table`, `country[p]` being province p's country.
fn settle(table: &SettlementStart, country: &[usize]) -> Settlement {
    let persons = table.now.iter().flatten();
    let mut s = Settlement::new(
        persons.clone().map(|&n| n.round() as u64).collect(),
        persons.copied().collect(),
    );
    (s.enabled, s.nu, s.mu_move, s.congestion) = (true, NU, 1.0, CONGESTION);
    s.income.clone_from(&table.income);
    let mut of: Vec<Vec<usize>> = vec![Vec::new(); table.income.len()];
    for (p, &c) in country.iter().enumerate() {
        of[c].push(p);
    }
    for (c, of) in of.iter().enumerate() {
        let provinces: Vec<Province> = of
            .iter()
            .map(|&p| Province::new(&table.now[p], &table.before[p]))
            .collect();
        let (cost, value) = country_cost(&provinces, returning(&table.region[c]) / 12.0);
        let premium = premium(table.income[c] * USD_2019_PER_2000);
        for (&p, value) in of.iter().zip(value) {
            s.cost[p] = NU * cost;
            for k in 0..N_CLASS {
                // the wage of the class and the crowding of the start are in the value
                s.amenity[p * N_CLASS + k] = NU * (value[k] - value[RURAL])
                    - (premium[k] - premium[RURAL])
                    + CONGESTION * (crowding(&table.now[p], k) - crowding(&table.now[p], RURAL));
            }
        }
    }
    s
}

/// Occupancy of class `k` at the start, where housing is the persons it holds.
fn crowding(now: &Classes, k: usize) -> f64 {
    now[k] / now[k].max(1.0)
}

/// A province's persons by class and what a month of the change before the origin makes of them.
struct Province {
    now: Classes,
    next: Classes,
}

impl Province {
    /// A class that lost share goes on losing it at the same monthly rate, and the classes that
    /// gained take what it loses in proportion to their gains, so no class falls below nobody.
    fn new(now: &Classes, before: &Classes) -> Self {
        let gain: Classes = std::array::from_fn(|k| (now[k] - before[k]).max(0.0));
        let gains: f64 = gain.iter().sum();
        let kept: Classes = std::array::from_fn(|k| {
            if now[k] < before[k] {
                now[k] * libm::pow(now[k] / before[k], 1.0 / MONTHS_BEFORE)
            } else {
                now[k]
            }
        });
        let lost: f64 = (0..N_CLASS).map(|k| now[k] - kept[k]).sum();
        let next = std::array::from_fn(|k| {
            kept[k]
                + if gains > 0.0 {
                    lost * gain[k] / gains
                } else {
                    0.0
                }
        });
        Self { now: *now, next }
    }

    /// Shares of the persons of class `o` by class, at the values `v` and the cost `m` of a move,
    /// both over `nu`.
    fn shares(v: &Classes, m: f64, o: usize) -> Classes {
        let x: Classes = std::array::from_fn(|d| if d == o { v[d] } else { v[d] - m });
        let max = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let e = x.map(|x| libm::exp(x - max));
        let z: f64 = e.iter().sum();
        e.map(|e| e / z)
    }

    /// The class values over `nu` at which a month of moves makes `now` into `next` in
    /// expectation, from the first class with persons at zero; classes with nobody are out of
    /// reach. The values minimise a convex function, by damped Newton steps from `v`.
    fn values(&self, m: f64, mut v: Classes) -> Classes {
        let all: f64 = self.now.iter().sum();
        let here: Vec<usize> = (0..N_CLASS).filter(|&k| self.now[k] > 0.0).collect();
        for (k, v) in v.iter_mut().enumerate() {
            if !here.contains(&k) {
                *v = ABSENT;
            }
        }
        let Some((&base, free)) = here.split_first() else {
            return [0.0; N_CLASS];
        };
        v[base] = 0.0;
        for _ in 0..200 {
            // gradient and Hessian over the free classes
            let mut g = [0.0; 2];
            let mut h = [[0.0; 2]; 2];
            for &o in &here {
                let s = Self::shares(&v, m, o);
                for (i, &a) in free.iter().enumerate() {
                    g[i] += self.now[o] * s[a];
                    for (j, &b) in free.iter().enumerate() {
                        h[i][j] += self.now[o] * (f64::from(u8::from(a == b)) * s[a] - s[a] * s[b]);
                    }
                }
            }
            for (i, &a) in free.iter().enumerate() {
                g[i] -= self.next[a];
            }
            if g.iter().all(|g| g.abs() <= 1e-13 * all) {
                break;
            }
            let step = match free.len() {
                0 => break,
                1 => [g[0] / h[0][0], 0.0],
                _ => {
                    let det = h[0][0] * h[1][1] - h[0][1] * h[1][0];
                    [
                        (g[0] * h[1][1] - g[1] * h[0][1]) / det,
                        (g[1] * h[0][0] - g[0] * h[1][0]) / det,
                    ]
                }
            };
            // the logit's third derivative is at most its second times the range of the step
            let a = 2.0 * step[0].abs().max(step[1].abs());
            let t = if a > 1e-8 { libm::log1p(a) / a } else { 1.0 };
            for (i, &k) in free.iter().enumerate() {
                v[k] -= t * step[i];
            }
            if a < 1e-14 {
                break;
            }
        }
        v
    }

    /// Persons expected to move from town and city to the country in a month.
    fn back(&self, v: &Classes, m: f64) -> f64 {
        [TOWN, CITY]
            .into_iter()
            .filter(|&o| self.now[o] > 0.0)
            .map(|o| self.now[o] * Self::shares(v, m, o)[RURAL])
            .sum()
    }
}

/// The cost of a move over `nu` at which `rate` of a country's people of towns and cities move to
/// the country in a month, and each province's values there. A country that gains rural people
/// faster than that, or has no province with both, takes the cost at which one of three equal
/// classes would send that share to each other.
fn country_cost(provinces: &[Province], rate: f64) -> (f64, Vec<Classes>) {
    let usual = -libm::log(rate);
    let both = provinces
        .iter()
        .filter(|p| p.now[RURAL] > 0.0 && p.now[TOWN] + p.now[CITY] > 0.0);
    let urban: f64 = both.map(|p| p.now[TOWN] + p.now[CITY]).sum();
    let mut value = vec![[0.0; N_CLASS]; provinces.len()];
    let mut back = |m: f64| -> f64 {
        provinces
            .iter()
            .zip(&mut value)
            .map(|(p, v)| {
                *v = p.values(m, *v);
                p.back(v, m)
            })
            .sum()
    };
    let (mut low, mut high) = (0.0, usual + 10.0);
    let mut cost = usual;
    if urban > 0.0 && back(high) < rate * urban && back(low) > rate * urban {
        while high - low > 1e-9 {
            cost = 0.5 * (low + high);
            if back(cost) > rate * urban {
                low = cost;
            } else {
                high = cost;
            }
        }
    }
    back(cost);
    (cost, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(now: Vec<Classes>, before: Vec<Classes>, region: &str) -> SettlementStart {
        SettlementStart {
            now,
            before,
            income: vec![2_000.0],
            region: vec![region.to_owned()],
        }
    }

    /// Class wages at the start, a wage of 1 times the premium of the country's income.
    fn wages(np: usize) -> Vec<f64> {
        (0..np)
            .flat_map(|_| premium(2_000.0 * USD_2019_PER_2000).map(libm::exp))
            .collect()
    }

    /// Persons of each class a month later, in expectation, and those who left for the country.
    fn month(s: &Settlement, p: usize) -> (Classes, f64) {
        let shares = s.shares(p, &wages(s.n_provinces()));
        let n: Classes = std::array::from_fn(|k| s.persons[p * N_CLASS + k] as f64);
        let next = std::array::from_fn(|d| (0..N_CLASS).map(|o| n[o] * shares[o][d]).sum());
        let back = n[TOWN] * shares[TOWN][RURAL] + n[CITY] * shares[CITY][RURAL];
        (next, back)
    }

    #[test]
    fn the_first_month_carries_on_the_change_before_it() {
        let now = vec![
            [6e6, 3e6, 1e6],
            [1e6, 1e6, 8e6],
            [2e6, 0.0, 5e6],
            [0.0, 4e6, 4e6],
            [3e6, 0.0, 0.0],
        ];
        let before = vec![
            [7e6, 2.5e6, 0.5e6],
            [1e6, 1.5e6, 7.5e6],
            [1.5e6, 0.0, 5.5e6],
            [0.0, 5e6, 3e6],
            [3e6, 0.0, 0.0],
        ];
        let s = settle(&start(now.clone(), before.clone(), "South Asia"), &[0; 5]);
        let (mut back, mut urban) = (0.0, 0.0);
        for (p, (now, before)) in now.iter().zip(&before).enumerate() {
            let (next, gone) = month(&s, p);
            let due = Province::new(now, before).next;
            for k in 0..N_CLASS {
                let slip = (next[k] - due[k]).abs();
                assert!(
                    slip < 1e-6 * now.iter().sum::<f64>(),
                    "{p} {k}: {next:?} {due:?}"
                );
            }
            if now[RURAL] > 0.0 {
                back += gone;
                urban += now[TOWN] + now[CITY];
            }
        }
        assert!(
            (12.0 * back / urban - 0.014).abs() < 1e-6,
            "{}",
            12.0 * back / urban
        );
        // a class that had nobody gets nobody, and one that lost a fifth in five years goes on
        let (next, _) = month(&s, 2);
        assert_eq!(next[TOWN], 0.0);
        let (next, _) = month(&s, 3);
        assert!((next[TOWN] / 4e6 - libm::pow(0.8, 1.0 / 60.0)).abs() < 1e-9);
    }

    #[test]
    fn a_country_of_one_class_takes_the_usual_cost() {
        let s = settle(
            &start(
                vec![[5e5, 0.0, 0.0]],
                vec![[5e5, 0.0, 0.0]],
                "North America",
            ),
            &[0],
        );
        assert!((s.cost[0] + NU * libm::log(0.0059 / 12.0)).abs() < 1e-12);
        assert_eq!(month(&s, 0).0, [5e5, 0.0, 0.0]);
    }

    #[test]
    fn a_country_whose_people_leave_the_cities_faster_still_follows_its_change() {
        let table = start(vec![[5e5, 0.0, 5e5]], vec![[1e5, 0.0, 9e5]], "Europe");
        let s = settle(&table, &[0]);
        let (next, back) = month(&s, 0);
        let due = Province::new(&table.now[0], &table.before[0]).next;
        assert!((next[CITY] - due[CITY]).abs() < 1.0, "{next:?} {due:?}");
        assert!(back > 5e5 * 0.0059 / 12.0);
    }
}
