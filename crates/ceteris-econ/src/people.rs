//! The people behind each pop: its head count and labour force, and each province's labour supply.
//! They stay at the pack's numbers until population is on; then every month starts by reading
//! them off the cohorts (`specs/pop/SPEC.md`, Labour force and heads; RFC 0583, #1293).

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::inputs::{EconInputs, N_EDU};
use crate::pop::{Cohorts, WORKING_BANDS};

/// A cohort's education level (none, below secondary, secondary, tertiary) as a pop's.
const POP_EDU: [usize; crate::pop::N_EDU] = [0, 0, 1, 2];

/// Heads and labour by pop, and labour supply by province.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct People {
    /// Head count of each pop.
    pub population: Vec<f64>,
    /// Labour force of each pop.
    pub labour_force: Vec<f64>,
    /// Effective labour supply of each province, `sum_k e_k LF_k`.
    pub supply: Vec<f64>,
    /// The cohorts these numbers follow from the start on; `None` keeps them as they are.
    start: Option<Start>,
}

/// The cohorts when population went on: persons of each province, and adults (15 and over) and
/// persons of working age (15 to 64) at each pop's level, `[province * N_EDU + level]`.
#[derive(Clone, Debug, Default, PartialEq)]
struct Start {
    persons: Vec<f64>,
    adults: Vec<f64>,
    workers: Vec<f64>,
}

impl Start {
    fn of(cohorts: &Cohorts) -> Self {
        let mut out = Self::default();
        for p in 0..cohorts.n_provinces() {
            out.persons
                .push(cohorts.in_bands(p, 0..crate::pop::N_AGE) as f64);
            let by_level = |bands: core::ops::Range<usize>| {
                let mut n = [0u64; N_EDU];
                for (e, persons) in cohorts.by_level(p, bands).into_iter().enumerate() {
                    n[POP_EDU[e]] += persons;
                }
                n.map(|n| n as f64)
            };
            out.adults
                .extend(by_level(WORKING_BANDS.start..crate::pop::N_AGE));
            out.workers.extend(by_level(WORKING_BANDS));
        }
        out
    }
}

/// `x` moved from `then` to `now` persons: in proportion, or by `each` a person where there were
/// none.
fn moved(x: f64, then: f64, now: f64, each: f64) -> f64 {
    if then > 0.0 {
        x * (now / then)
    } else {
        x + each * now
    }
}

impl People {
    /// The pack's people.
    pub fn fixed(inp: &EconInputs, edu_eff: &[f64; N_EDU]) -> Self {
        Self {
            population: inp.pops.population.clone(),
            labour_force: inp.pops.labour_force.clone(),
            supply: inp.labour_supply(edu_eff),
            start: None,
        }
    }

    /// Follows `cohorts` from here on.
    pub fn follow(&mut self, cohorts: &Cohorts) {
        self.start = Some(Start::of(cohorts));
    }

    /// The people `cohorts` hold now, against the start (RFC 0583). A pop's labour force moves with
    /// the persons of working age at its level in its province, so its participation holds. Its
    /// heads move with the adults at its level, and all heads of a province with its persons. Below
    /// one person a pop stays at one, or at its start where that is less, so no province is without
    /// labour. Does nothing while population is off.
    pub fn read(&mut self, inp: &EconInputs, edu_eff: &[f64; N_EDU], cohorts: &Cohorts) {
        let Some(then) = &self.start else {
            return;
        };
        let now = Start::of(cohorts);
        let pops = &inp.pops;
        let np = inp.n_provinces();
        let ratio = |a: f64, b: f64| if b > 0.0 { a / b } else { 0.0 };
        // per province: heads and labour force of the pack, adults and workers of the start
        let mut pack = vec![[0.0; 2]; np];
        for (k, &i) in pops.province.iter().enumerate() {
            pack[i as usize][0] += pops.population[k];
            pack[i as usize][1] += pops.labour_force[k];
        }
        let each: Vec<[f64; 2]> = (0..np)
            .map(|i| {
                let level = i * N_EDU..(i + 1) * N_EDU;
                [
                    ratio(pack[i][0], then.adults[level.clone()].iter().sum()),
                    ratio(pack[i][1], then.workers[level].iter().sum()),
                ]
            })
            .collect();
        let mut heads = vec![0.0; np];
        for (k, (&i, &e)) in pops.province.iter().zip(&pops.edu).enumerate() {
            let i = i as usize;
            let cell = i * N_EDU + usize::from(e);
            let (n, lf) = (pops.population[k], pops.labour_force[k]);
            self.population[k] = moved(n, then.adults[cell], now.adults[cell], each[i][0]);
            self.labour_force[k] =
                moved(lf, then.workers[cell], now.workers[cell], each[i][1]).max(lf.min(1.0));
            heads[i] += self.population[k];
        }
        for (k, &i) in pops.province.iter().enumerate() {
            let i = i as usize;
            let due = moved(pack[i][0], then.persons[i], now.persons[i], 1.0);
            let n = &mut self.population[k];
            if heads[i] > 0.0 {
                *n *= due / heads[i];
            }
            *n = n.max(pops.population[k].min(1.0));
        }
        self.weigh(inp, edu_eff);
    }

    /// Labour supply of the labour force at `edu_eff`, which a parameter edit can change.
    pub fn weigh(&mut self, inp: &EconInputs, edu_eff: &[f64; N_EDU]) {
        self.supply.fill(0.0);
        for (k, (&i, &e)) in inp.pops.province.iter().zip(&inp.pops.edu).enumerate() {
            self.supply[i as usize] += edu_eff[usize::from(e)] * self.labour_force[k];
        }
    }

    /// The section after the population one, which it goes with.
    pub fn encode(&self, e: &mut Encoder) {
        let start = self.start.as_ref().expect("people follow the cohorts");
        for v in [
            &self.population,
            &self.labour_force,
            &self.supply,
            &start.persons,
            &start.adults,
            &start.workers,
        ] {
            e.f64s(v);
        }
    }

    /// The section [`People::encode`] wrote, for the pops and provinces of `inp`.
    pub fn decode(d: &mut Decoder, inp: &EconInputs) -> Result<Self, DecodeError> {
        let (np, n) = (inp.n_provinces(), inp.n_pops());
        let mut column = |len: usize| {
            let v = d.f64s()?;
            if v.len() == len && v.iter().all(|x| x.is_finite() && *x >= 0.0) {
                Ok(v)
            } else {
                Err(DecodeError("people section does not fit".into()))
            }
        };
        Ok(Self {
            population: column(n)?,
            labour_force: column(n)?,
            supply: column(np)?,
            start: Some(Start {
                persons: column(np)?,
                adults: column(np * N_EDU)?,
                workers: column(np * N_EDU)?,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pop::N_AGE;

    /// Two provinces of three pops. The first gains tertiary workers and loses old people of the
    /// lowest level; the second empties.
    #[test]
    fn heads_and_labour_move_with_the_cohorts() {
        let mut inp = crate::fixture::small_world();
        inp.provinces.country = vec![0, 0];
        let e = [1.0, 1.5, 2.0];
        inp.pops.province = vec![0, 0, 0, 1, 1, 1];
        inp.pops.edu = vec![0, 1, 2, 0, 1, 2];
        inp.pops.population = vec![60.0, 30.0, 10.0, 60.0, 30.0, 0.5];
        inp.pops.labour_force = vec![20.0, 15.0, 8.0, 20.0, 15.0, 0.4];
        let np = inp.n_provinces();
        let mut c = Cohorts::new(np);
        for p in 0..2 {
            c.set(p, 0, 0, 0, 50); // children
            c.set(p, 4, 0, 0, 40); // workers of no and of low education are one pop
            c.set(p, 5, 1, 1, 60);
            c.set(p, 6, 0, 2, 50);
            c.set(p, 7, 0, 3, 20);
            c.set(p, 15, 1, 1, 30); // old
        }
        let mut people = People {
            population: inp.pops.population.clone(),
            labour_force: inp.pops.labour_force.clone(),
            supply: vec![0.0; np],
            start: None,
        };
        let pack = people.clone();
        people.read(&inp, &e, &c);
        assert_eq!(people, pack, "nothing to follow yet");
        people.follow(&c);
        people.read(&inp, &e, &c);
        assert_eq!(people.population, pack.population);
        assert_eq!(people.labour_force, pack.labour_force);
        assert_eq!(people.supply[0], 20.0 + 1.5 * 15.0 + 2.0 * 8.0);

        c.set(0, 7, 0, 3, 30);
        c.set(0, 15, 1, 1, 0);
        for a in 0..N_AGE {
            for s in 0..2 {
                for l in 0..4 {
                    c.set(1, a, s, l, 0);
                }
            }
        }
        people.read(&inp, &e, &c);
        // tertiary workers from 20 to 30; the old do not work
        let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12 * b);
        assert!(near(
            &people.labour_force,
            &[20.0, 15.0, 12.0, 1.0, 1.0, 0.4]
        ));
        // adults of the lowest level from 130 to 100, persons from 250 to 230
        let raw = [60.0 * 100.0 / 130.0, 30.0, 15.0];
        let scale = 100.0 * 230.0 / 250.0 / raw.iter().sum::<f64>();
        let want = [
            raw[0] * scale,
            raw[1] * scale,
            raw[2] * scale,
            1.0,
            1.0,
            0.5,
        ];
        assert!(near(&people.population, &want), "{:?}", people.population);
        assert!((people.supply[0] - (20.0 + 1.5 * 15.0 + 2.0 * 12.0)).abs() < 1e-12);
    }
}
