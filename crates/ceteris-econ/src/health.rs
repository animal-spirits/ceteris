//! Life expectancy that rises (RFC 0657): medicine carries the longest-lived country on, the others close what income does not
//! explain of their distance to it, and income closes the rest. The answer is one shift of every Brass level of the country.

use rayon::prelude::*;

use crate::paces::Paces;
use crate::pop::{Brass, Cohorts, N_AGE, N_EDU, N_SEX, OPEN, cell};
use crate::settlement::HIGH_INCOME;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// P290, years of life expectancy that the longest-lived country gained a year from 1840 to 2000: 0.243 women and 0.222 men
/// (Oeppen and Vaupel 2002).
pub const RECORD_GAIN: f64 = (0.243 + 0.222) / 2.0;

/// P319, the persons a country needs for its lives to be the record. Oeppen and Vaupel's record holders had more, but a few
/// tens of thousands of rich people, as in Monaco, live longer than any nation (RFC 0676).
pub const RECORD_PERSONS: u64 = 100_000;

/// P291, the elasticity of life expectancy to income per person in the long run, 136 countries from 1970 to 2010 (Georgiadis,
/// Pineda and Rodriguez 2010, Table 3).
pub const INCOME: f64 = 0.051;

/// P292, years in which half of what income does not explain of a country's distance to the record closes (the same table).
pub const HALF_LIFE: f64 = 32.8;

/// Years over which income is averaged, so that a slump does not cost lives at once. My assumption (RFC 0657).
pub const INCOME_YEARS: f64 = 5.0;

/// Width in years of each age group below the open one.
fn width(a: usize) -> f64 {
    match a {
        0 => 1.0,
        1 => 4.0,
        _ => 5.0,
    }
}

/// Persons of a country by [`cell`].
pub type Persons = [u64; N_AGE * N_SEX * N_EDU];

/// Life expectancy at birth of country `c`, both sexes, with every Brass level moved by `shift`: each age group dies at the mean
/// rate of its persons by education.
pub fn life_expectancy(table: &Brass, c: usize, persons: &Persons, shift: f64) -> f64 {
    let mut moved = Brass::one(table.std_l[c], table.country[c], table.factor[c]);
    let m = &mut moved.country[0];
    m.national += shift;
    m.alpha = m.alpha.map(|x| x + shift);
    let of_sex = |s: usize| {
        let (mut alive, mut years) = (1.0, 0.0);
        for a in 0..N_AGE {
            let n: [f64; N_EDU] = std::array::from_fn(|e| persons[cell(a, s, e)] as f64);
            let all: f64 = n.iter().sum();
            let rate: f64 = (0..N_EDU)
                .map(|e| {
                    let weight = if all > 0.0 {
                        n[e] / all
                    } else {
                        1.0 / N_EDU as f64
                    };
                    weight * moved.annual_rate(0, a, s, e)
                })
                .sum();
            if a == OPEN {
                years += alive / rate;
            } else {
                let died = -libm::expm1(-rate * width(a));
                years += if rate > 0.0 {
                    alive * died / rate
                } else {
                    alive * width(a)
                };
                alive *= 1.0 - died;
            }
        }
        years
    };
    (0..N_SEX).map(of_sex).sum::<f64>() / N_SEX as f64
}

/// The shift of every level at which [`life_expectancy`] is `years`, by Newton's method from 0: a year moves it little.
fn shift_for(table: &Brass, c: usize, persons: &Persons, years: f64) -> f64 {
    const APART: f64 = 1e-4;
    let mut shift = 0.0;
    for _ in 0..20 {
        let at = life_expectancy(table, c, persons, shift);
        if (at - years).abs() < 1e-9 {
            break;
        }
        let slope = (life_expectancy(table, c, persons, shift + APART) - at) / APART;
        shift += ((years - at) / slope).clamp(-1.0, 1.0);
    }
    shift
}

/// How long people live in each country.
#[derive(Clone, Debug, PartialEq)]
pub struct Health {
    /// The country with the longest lives in the first month among those of [`RECORD_PERSONS`], of all where none has them.
    pub leader: usize,
    /// What its levels fall by a year.
    pub gain: f64,
    /// By country: income per person over that of rich countries in the first month.
    pub income: Vec<f64>,
    /// By country: what income does not explain of the distance to the leader then, a log.
    pub gap: Vec<f64>,
    /// By country, 1 for the rich ones: whose income the others' is compared with, by the persons they had.
    pub rich: Vec<f64>,
    /// By country: income per person over that of the first year, averaged over [`INCOME_YEARS`].
    pub grown: Vec<f64>,
    /// By country: how far the levels have moved.
    pub shift: Vec<f64>,
    /// Years since the first month.
    pub years: u32,
    /// Each country's own pace, in a pack that knows how it went before (RFC 0722).
    pub paces: Option<Paces>,
}

/// The persons of each of `n` countries, province p of `cohorts` in country `country[p]`.
pub fn persons(cohorts: &Cohorts, country: &[usize], n: usize) -> Vec<Persons> {
    let mut all = vec![[0; N_AGE * N_SEX * N_EDU]; n];
    for (p, &c) in country.iter().enumerate() {
        for a in 0..N_AGE {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    all[c][cell(a, s, e)] += cohorts.get(p, a, s, e);
                }
            }
        }
    }
    all
}

impl Health {
    /// The first month's, `income` each country's per person and year at market rates and `level` its price level.
    pub fn open(
        table: &Brass,
        cohorts: &Cohorts,
        country: &[usize],
        income: &[f64],
        level: &[f64],
    ) -> Self {
        let n = income.len();
        let people = persons(cohorts, country, n);
        let lives: Vec<f64> = (0..n)
            .map(|c| life_expectancy(table, c, &people[c], 0.0))
            .collect();
        let longest = |x: usize, y: usize| if lives[y] > lives[x] { y } else { x };
        let leader = (0..n)
            .filter(|&c| people[c].iter().sum::<u64>() >= RECORD_PERSONS)
            .reduce(longest)
            .or_else(|| (0..n).reduce(longest))
            .expect("a country");
        let slope = life_expectancy(table, leader, &people[leader], -0.05) - lives[leader];
        let rich: Vec<f64> = (income.iter().zip(&people))
            .map(|(y, x)| {
                // a territory with output and nobody in it has no income per person
                if y.is_finite() && *y >= HIGH_INCOME {
                    x.iter().sum::<u64>() as f64
                } else {
                    0.0
                }
            })
            .collect();
        let real: Vec<f64> = income.iter().zip(level).map(|(y, l)| y / l).collect();
        let of_rich = mean(&real, &rich);
        // a country without people or output counts as a rich one
        let income: Vec<f64> = (real.iter().map(|y| y / of_rich))
            .map(|y| if y > 0.0 && y.is_finite() { y } else { 1.0 })
            .collect();
        let distance = |c: usize| libm::log(lives[c] / lives[leader]);
        Self {
            leader,
            gain: 0.05 * RECORD_GAIN / slope,
            gap: (0..n)
                .map(|c| distance(c) - INCOME * libm::log(income[c] / income[leader]))
                .collect(),
            income,
            rich,
            grown: vec![1.0; n],
            shift: vec![0.0; n],
            years: 0,
            paces: None,
        }
    }

    /// A year on, with each country's income per person over that of the first year: moves the levels of `table`.
    pub fn year(
        &mut self,
        table: &mut Brass,
        cohorts: &Cohorts,
        country: &[usize],
        income: impl Fn(usize) -> f64,
    ) {
        let n = self.gap.len();
        self.years += 1;
        if let Some(paces) = &mut self.paces {
            paces.year();
        }
        for (c, x) in self.grown.iter_mut().enumerate() {
            *x += (income(c) - *x) / INCOME_YEARS;
        }
        let people = persons(cohorts, country, n);
        let t = f64::from(self.years);
        let of_rich = mean(&self.grown, &self.rich);
        let left = libm::exp2(-t / HALF_LIFE);
        let leader = self.leader;
        let record = life_expectancy(
            table,
            leader,
            &people[leader],
            -self.gain * t - self.shift[leader],
        );
        let ahead = self.income[leader];
        let (health, levels) = (&*self, &*table);
        let steps: Vec<Option<f64>> = (people.par_iter().enumerate())
            .map(|(c, people)| {
                if people.iter().all(|&x| x == 0) || health.grown[c] <= 0.0 {
                    return None;
                }
                let income = health.income[c] * health.grown[c] / of_rich / ahead;
                let income = INCOME * libm::log(income);
                let gained = health.paces.as_ref().map_or(0.0, |p| p.gained[c]);
                let years = record * libm::exp(income + health.gap[c] * left + gained);
                Some(shift_for(levels, c, people, years))
            })
            .collect();
        for (c, step) in steps.into_iter().enumerate() {
            let Some(step) = step else { continue };
            self.shift[c] += step;
            let m = &mut table.country[c];
            m.national += step;
            m.alpha = m.alpha.map(|x| x + step);
        }
    }

    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(self.years);
        e.u32(self.leader as u32);
        e.f64s(&[self.gain]);
        for x in [
            &self.income,
            &self.gap,
            &self.rich,
            &self.grown,
            &self.shift,
        ] {
            e.f64s(x);
        }
    }

    /// Reads the section [`Health::encode`] writes, for `n` countries.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        let (years, leader) = (d.u32()?, d.u32()? as usize);
        let gain = d.f64s()?;
        let mut column = || {
            let x = d.f64s()?;
            if x.len() == n && x.iter().all(|x| x.is_finite()) {
                Ok(x)
            } else {
                Err(DecodeError("health: a column does not fit".into()))
            }
        };
        let (income, gap, rich) = (column()?, column()?, column()?);
        let (grown, shift) = (column()?, column()?);
        let [gain] = gain[..] else {
            return Err(DecodeError("health: one gain a year".into()));
        };
        if leader >= n || !gain.is_finite() || income.iter().any(|x| *x <= 0.0) {
            return Err(DecodeError("health: out of range".into()));
        }
        Ok(Self {
            leader,
            gain,
            income,
            gap,
            rich,
            grown,
            shift,
            years,
            paces: None,
        })
    }
}

/// The mean of `x` by `weight`, 1 where nothing weighs.
fn mean(x: &[f64], weight: &[f64]) -> f64 {
    let all: f64 = weight.iter().sum();
    if all > 0.0 {
        let of = |(x, w): (&f64, &f64)| if *w > 0.0 { x * w } else { 0.0 };
        x.iter().zip(weight).map(of).sum::<f64>() / all
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pop::{CountryMortality, N_BANDS, PACK_CELLS};

    /// Two countries of one province each: the longest-lived one, and one whose people die at three times its odds.
    fn world() -> (Brass, Cohorts) {
        // Gompertz deaths, about 80 years
        let standard = std::array::from_fn(|b| {
            let x = 5.0 * b as f64;
            libm::exp(-5e-4 * (libm::exp(0.09 * x) - 1.0) - 0.0005 * x)
        });
        let country = |level: f64| CountryMortality {
            beta: 1.0,
            national: level,
            alpha: [level; N_EDU],
            e100: [2.0; N_SEX],
        };
        let table = Brass {
            std_l: vec![[standard; N_SEX]; 2],
            country: vec![country(0.0), country(libm::log(3.0))],
            factor: vec![[[1.0; N_AGE]; N_SEX]; 2],
        };
        let _: [f64; N_BANDS] = standard;
        let people = vec![1000; 2 * PACK_CELLS];
        let start = crate::pop::InfantStart {
            births: 1000.0,
            big_l0: [0.99; N_SEX],
        };
        (table, Cohorts::from_bands(&people, &[0, 1], &[start; 2]))
    }

    /// [`world`] and a third country without people.
    fn with_nobody() -> (Brass, Cohorts) {
        let (mut table, _) = world();
        table.std_l.push(table.std_l[0]);
        table.country.push(table.country[0]);
        table.factor.push(table.factor[0]);
        let mut people = vec![1000; 2 * PACK_CELLS];
        people.extend([0; PACK_CELLS]);
        let start = |births| crate::pop::InfantStart {
            births,
            big_l0: [0.99; N_SEX],
        };
        let starts = [start(1000.0), start(1000.0), start(0.0)];
        (table, Cohorts::from_bands(&people, &[0, 1, 2], &starts))
    }

    /// Life expectancy of both countries after `years`, incomes at `start` in the first month and `grown` times that later.
    fn after(years: u32, start: [f64; 2], grown: [f64; 2]) -> [f64; 2] {
        let (mut table, cohorts) = world();
        let mut health = Health::open(&table, &cohorts, &[0, 1], &start, &[1.0; 2]);
        assert_eq!(health.leader, 0);
        for _ in 0..years {
            health.year(&mut table, &cohorts, &[0, 1], |c| grown[c]);
        }
        let people = persons(&cohorts, &[0, 1], 2);
        std::array::from_fn(|c| life_expectancy(&table, c, &people[c], 0.0))
    }

    const RICH: f64 = 3.0 * HIGH_INCOME;

    /// A rich territory with output and nobody in it leaves the others' incomes as they are (on the full pack it made all equal).
    #[test]
    fn output_without_people_changes_no_ones_income() {
        let (table, cohorts) = world();
        let open =
            |income: [f64; 2]| Health::open(&table, &cohorts, &[0, 1], &income, &[1.0; 2]).income;
        assert_eq!(open([RICH, 0.1 * RICH]), [1.0, 0.1]);
        let (table, cohorts) = with_nobody();
        let health = Health::open(
            &table,
            &cohorts,
            &[0, 1, 2],
            &[RICH, 0.1 * RICH, f64::INFINITY],
            &[1.0; 3],
        );
        assert_eq!(health.income, [1.0, 0.1, 1.0]);
    }

    /// A country of a few thousand people whose lives are the longest does not carry the others on.
    #[test]
    fn a_small_place_does_not_hold_the_record() {
        let (table, _) = world();
        let start = |births| crate::pop::InfantStart {
            births,
            big_l0: [0.99; N_SEX],
        };
        // country 0 lives longest
        let leader = |persons: [u64; 2]| {
            let people: Vec<u64> = (persons.iter())
                .flat_map(|&x| vec![x / PACK_CELLS as u64; PACK_CELLS])
                .collect();
            let births = persons.map(|x| start(x as f64 / 100.0));
            let cohorts = Cohorts::from_bands(&people, &[0, 1], &births);
            Health::open(&table, &cohorts, &[0, 1], &[RICH; 2], &[1.0; 2]).leader
        };
        assert_eq!(leader([10 * RECORD_PERSONS, 10 * RECORD_PERSONS]), 0);
        assert_eq!(leader([RECORD_PERSONS / 2, 10 * RECORD_PERSONS]), 1);
        assert_eq!(leader([RECORD_PERSONS / 2, RECORD_PERSONS / 2]), 0);
    }

    #[test]
    fn the_record_goes_on_and_slows_near_the_end_of_life() {
        let lives = [0, 10, 100].map(|t| after(t, [RICH; 2], [1.0; 2])[0]);
        assert!((70.0..90.0).contains(&lives[0]), "{lives:?}");
        let decade = lives[1] - lives[0];
        assert!(
            (decade / (10.0 * RECORD_GAIN) - 1.0).abs() < 0.06,
            "{decade}"
        );
        let century = lives[2] - lives[0];
        assert!(
            century > 5.0 * decade && century < 10.0 * decade,
            "{lives:?}"
        );
        assert!(lives[2] < 100.0);
    }

    #[test]
    fn a_country_closes_half_its_distance_in_a_half_life() {
        let distance = |t: u32| {
            let lives = after(t, [RICH; 2], [1.0; 2]);
            libm::log(lives[1] / lives[0])
        };
        let (now, later) = (distance(0), distance(33));
        assert!(now < -0.1, "{now}");
        let left = later / now;
        assert!(
            (left - libm::exp2(-33.0 / HALF_LIFE)).abs() < 1e-3,
            "{left}"
        );
    }

    #[test]
    fn income_lengthens_lives_by_its_elasticity() {
        let poor = [RICH, RICH / 10.0];
        let same = after(60, poor, [1.0; 2])[1];
        let richer = after(60, poor, [1.0, 2.0])[1];
        let gain = libm::log(richer / same) / libm::log(2.0);
        assert!((gain - INCOME).abs() < 1e-3, "{gain}");
        // growth that the rich share changes nothing
        let all = after(60, [RICH; 2], [2.0; 2]);
        let none = after(60, [RICH; 2], [1.0; 2]);
        assert!((all[1] - none[1]).abs() < 1e-6);
    }

    #[test]
    fn a_snapshot_keeps_it() {
        let (mut table, cohorts) = world();
        let mut health = Health::open(&table, &cohorts, &[0, 1], &[RICH; 2], &[1.0; 2]);
        health.year(&mut table, &cohorts, &[0, 1], |_| 1.1);
        let mut e = Encoder::default();
        health.encode(&mut e);
        let bytes = e.into_bytes();
        assert_eq!(
            Health::decode(&mut Decoder::new(&bytes), 2).unwrap(),
            health
        );
    }
}
