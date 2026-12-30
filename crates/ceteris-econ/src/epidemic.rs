//! Epidemics of new diseases (RFC 0669, ADRs 0051 and 0242). With `section.epidemics` on, a new disease breaks out in some
//! province as often as in the record since 1600, as deadly as a draw from that record, and spreads over the world the way one
//! of the five pandemics from 1918 on did. People meet less while many die, which slows the disease and costs hours of work.
//!
//! An [`Outbreak`] is an SEIR model of every country, day by day: a country's people mix among themselves and, through
//! travel, with everybody else's.

use ceteris_core::entity::Kind;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::pop::{N_AGE, age_of};

/// Opens the section of a snapshot, which follows the shares of contracts.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F4F;

/// The random stream of an outbreak, one per province and month: whether it happens, how deadly it is and which past
/// pandemic it takes after.
pub const KIND: Kind = Kind(0x5206);

/// P305, the chance that a year brings an epidemic that kills more than [`LEAST`]: 7 of the last 20 years brought a new
/// epidemic, 38% of them that deadly (Marani et al. 2021 as corrected in 2023; Glennerster, Snyder and Tan 2023).
pub const YEARLY: f64 = 0.35 * 0.38;

/// P306, the least deaths of an epidemic, per thousand people and year (the same).
pub const LEAST: f64 = 0.001;

/// P307, the scale of the generalized Pareto distribution of an epidemic's deaths per thousand people and year (the same).
pub const SCALE: f64 = 0.0113;

/// P308, its shape (the same).
pub const SHAPE: f64 = 1.41;

/// P309, the most deaths of an epidemic, per thousand people and year: 100 million dead of the influenza of 1918, the
/// highest of its estimates (Glennerster, Snyder and Tan 2023).
pub const MOST: f64 = 17.8;

/// The months over which an epidemic's deaths are counted, as those of 1918 to 1920; the disease is an ordinary one after.
pub const MONTHS: u32 = 36;

/// P310, how much less people pass a disease on, in logs, per share of the people who die of it in a day, at the world's
/// income of 2020 (Atkeson 2021).
pub const FEAR: f64 = 250_000.0;

/// P311, the part of [`FEAR`] left once people tire of it (the same).
pub const TIRED: f64 = 0.375;

/// The day on which half of that has happened, and the days it takes (the same).
const TIRE_DAY: f64 = 285.0;
const TIRE_DAYS: f64 = 15.0;

/// P312, the part of the deaths that people react to that are the whole world's and not their own country's.
pub const WORLDWIDE: f64 = 0.5;

/// P315, the most that people cut what they pass on: what everything done in the first wave of 2020 did (Brauner et al. 2021).
pub const MOST_CARE: f64 = 0.77;

/// P313, the hours of work lost by people who cut what they pass on by [`MOST_CARE`]. Half of that cut costs a quarter of them: people
/// first give up what they miss least.
pub const IDLE: f64 = 0.197;

/// P336, the part of the infected who fall ill (Carrat et al. 2008, volunteers given influenza).
pub const ILL: f64 = 0.669;

/// P337, the part of a month's work that a survivor misses where 2.5% of the ill die: three weeks (Congressional Budget Office 2005).
pub const SICK_LEAVE: f64 = 3.0 * 12.0 / 52.0;

/// P338, how its log rises with the log of the part of the ill who die: a quarter of it where 0.1% die (the same).
pub const MILDER: f64 = 0.43;

/// P316, the world's income per head in 2000 over that of 2020 (Bolt and van Zanden 2024, Our World in Data).
pub const INCOME_2000: f64 = 0.68;

/// P314, the part of people's days spent abroad: 699 million arrivals in 2000 (World Tourism Organization 2001) of four
/// days each (the median country's stay in the UN Tourism statistics of 2000), over 6.1 billion people's year.
pub const ABROAD: f64 = 0.0013;

/// The day a vaccine arrives, and the part of the people who get it a day from then on (Atkeson 2021).
const VACCINE_DAY: u32 = 365;
const VACCINATED: f64 = 0.004;

/// The part of the immune who lose it in a day, and of the dying who die (the same).
const WANES: f64 = 1.0 / 547.5;
const DIES: f64 = 1.0 / 30.0;

/// The part of the infected who die of the deadliest disease, in the country it hits hardest: smallpox before vaccines.
const FATAL: f64 = 0.3;

/// The most people that one carrier infects: measles.
const EASIEST: f64 = 18.0;

/// The people who carry the disease when it breaks out.
const FIRST: f64 = 100.0;

/// The days of a month, and the steps of a day.
const DAYS: u32 = 30;
const STEPS: u32 = 2;

/// How a past pandemic spread and whom it killed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Past {
    /// The year it began.
    pub year: u16,
    /// How many people one carrier infects among people who are not immune.
    pub spread: f64,
    /// The days before a carrier passes it on, and those in which they do.
    pub days: [f64; 2],
    /// Whom it kills.
    pub ages: Ages,
}

/// Whom a pandemic kills.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ages {
    /// How likely the infected die, by the age from which it holds.
    Steps(&'static [(usize, f64)]),
    /// As [`Ages::Steps`] with this rise of the common log of it per year of age.
    Rises(f64),
}

/// 1957: excess deaths per ten thousand people of the world by age (Viboud et al. 2016), which 1968 shares for want of its own.
const OLD_AND_YOUNG: Ages = Ages::Steps(&[
    (0, 16.0),
    (5, 0.93),
    (15, 0.89),
    (25, 1.12),
    (50, 5.46),
    (65, 23.3),
]);

/// The influenza pandemics (medians of Biggerstaff, Cauchemez, Reed, Gambhir and Finelli 2014, the days between two cases
/// in two halves) and that of 2020 (Atkeson 2021; ages from Levin et al. 2020). In 1918 half of the dead were 20 to 40 years
/// old and 99% below 65 (Taubenberger 2005), in 2009 80% were below 65 (Dawood et al. 2012).
pub const PAST: [Past; 5] = [
    Past {
        year: 1918,
        spread: 1.80,
        days: [1.65, 1.65],
        ages: Ages::Steps(&[(0, 1.0), (20, 2.1), (40, 1.0), (65, 0.26)]),
    },
    Past {
        year: 1957,
        spread: 1.65,
        days: [1.75, 1.75],
        ages: OLD_AND_YOUNG,
    },
    Past {
        year: 1968,
        spread: 1.80,
        days: [2.0, 2.0],
        ages: OLD_AND_YOUNG,
    },
    Past {
        year: 2009,
        spread: 1.46,
        days: [1.4, 1.4],
        ages: Ages::Steps(&[(0, 1.0), (65, 3.1)]),
    },
    Past {
        year: 2020,
        spread: 3.0,
        days: [2.5, 2.35],
        ages: Ages::Rises(0.0524),
    },
];

impl Past {
    /// How likely an infected person of age group `a` is to die, against the others of the same pandemic.
    pub fn risk(&self, a: usize) -> f64 {
        match self.ages {
            Ages::Steps(steps) => {
                let of = steps.iter().rfind(|(from, _)| *from <= age_of(a));
                of.map_or(0.0, |s| s.1)
            }
            Ages::Rises(by) => {
                let next = if a + 1 < N_AGE { age_of(a + 1) } else { 105 };
                libm::exp10(by * 0.5 * (age_of(a) + next) as f64)
            }
        }
    }
}

/// Deaths per thousand people and year of an epidemic at the draw `u` in [0, 1): the record's distribution, whose worst draws
/// all stand at [`MOST`].
pub fn deadliness(u: f64) -> f64 {
    (LEAST + SCALE / SHAPE * (libm::pow(1.0 - u, -SHAPE) - 1.0)).min(MOST)
}

/// One epidemic, per country as shares of its people.
#[derive(Clone, Debug, PartialEq)]
pub struct Outbreak {
    /// Which of [`PAST`] it takes after.
    pub past: usize,
    /// How many people one carrier infects among people who are not immune.
    pub spread: f64,
    /// The part of the infected of risk 1 who die.
    pub fatal: f64,
    /// Days since it broke out.
    pub day: u32,
    /// The part of each country's people who can catch it.
    pub open: Vec<f64>,
    /// Those who have it and do not pass it on yet.
    pub latent: Vec<f64>,
    /// Those who pass it on.
    pub carriers: Vec<f64>,
    /// Those who are dying of it.
    pub dying: Vec<f64>,
}

/// A month of an [`Outbreak`], per country.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Month {
    /// The part of the people who died of it.
    pub deaths: Vec<f64>,
    /// The hours of work it took.
    pub idle: Vec<f64>,
}

/// What an outbreak meets.
#[derive(Clone, Copy, Debug)]
pub struct Setting<'a> {
    /// The people of each country.
    pub persons: &'a [f64],
    /// The mean risk of an infected one there.
    pub risk: &'a [f64],
    /// The world's income per head over that of 2020.
    pub income: f64,
}

/// The least value between `ends` that `short` does not hold for, on a log scale.
fn edge(ends: [f64; 2], short: impl Fn(f64) -> bool) -> f64 {
    let [mut low, mut high] = ends.map(libm::log);
    for _ in 0..40 {
        let mid = 0.5 * (low + high);
        if short(libm::exp(mid)) {
            low = mid;
        } else {
            high = mid;
        }
    }
    libm::exp(high)
}

impl Outbreak {
    /// A new disease in country `origin`.
    pub fn new(past: usize, fatal: f64, origin: usize, persons: &[f64]) -> Self {
        let n = persons.len();
        let mut out = Self {
            past,
            spread: PAST[past].spread,
            fatal,
            day: 0,
            open: vec![1.0; n],
            latent: vec![0.0; n],
            carriers: vec![0.0; n],
            dying: vec![0.0; n],
        };
        let first = (FIRST / persons[origin]).min(1.0);
        out.open[origin] = 1.0 - first;
        out.latent[origin] = first;
        out
    }

    /// As [`Outbreak::new`], as deadly as it takes for `deaths` of the world's people to die of it in [`MONTHS`]. Where a disease
    /// that kills [`FATAL`] of the infected falls short of that, it spreads more easily too.
    pub fn that_kills(past: usize, deaths: f64, origin: usize, at: Setting) -> Self {
        let world: f64 = at.persons.iter().sum();
        let with = |spread: f64, fatal: f64| Self {
            spread,
            ..Self::new(past, fatal, origin, at.persons)
        };
        let short = |mut o: Self| {
            let mut dead = 0.0;
            for _ in 0..MONTHS {
                let month = o.month(at).deaths;
                dead += month
                    .iter()
                    .zip(at.persons)
                    .map(|(d, n)| d * n)
                    .sum::<f64>();
            }
            dead < deaths * world
        };
        let most = FATAL / at.risk.iter().fold(0.0, |m: f64, &r| m.max(r));
        let usual = PAST[past].spread;
        if short(with(usual, most)) {
            with(edge([usual, EASIEST], |x| short(with(x, most))), most)
        } else {
            let low = most * 1e-9;
            with(usual, edge([low, most], |x| short(with(usual, x))))
        }
    }

    /// Whether it is an ordinary disease by now.
    pub fn over(&self) -> bool {
        self.day >= MONTHS * DAYS
    }

    /// A month of the disease.
    pub fn month(&mut self, at: Setting) -> Month {
        let n = at.persons.len();
        let mut out = Month {
            deaths: vec![0.0; n],
            idle: vec![0.0; n],
        };
        for _ in 0..DAYS {
            self.one_day(at, &mut out);
        }
        out
    }

    fn one_day(&mut self, at: Setting, out: &mut Month) {
        let past = &PAST[self.past];
        let world: f64 = at.persons.iter().sum();
        let mean = |x: &[f64]| x.iter().zip(at.persons).map(|(x, n)| x * n).sum::<f64>() / world;
        let step = 1.0 / f64::from(STEPS);
        let (wakes, stops) = (step / past.days[0], step / past.days[1]);
        let tired = 0.5
            * (1.0
                + libm::erf(
                    (f64::from(self.day) - TIRE_DAY) / (TIRE_DAYS * std::f64::consts::SQRT_2),
                ));
        let lasts = 1.0 - (1.0 - TIRED) * tired;
        let fear = FEAR / MOST_CARE * at.income;
        let abroad = DIES * mean(&self.dying);
        let jab = if self.day < VACCINE_DAY {
            0.0
        } else {
            step * VACCINATED
        };
        let care: Vec<f64> = self
            .dying
            .iter()
            .map(|x| {
                lasts
                    * (1.0 - libm::exp(-fear * ((1.0 - WORLDWIDE) * DIES * x + WORLDWIDE * abroad)))
            })
            .collect();
        for (sum, care) in out.idle.iter_mut().zip(&care) {
            *sum += IDLE * care * care / f64::from(DAYS);
        }
        let leave = at.risk.iter().map(|risk| {
            let dies = (self.fatal * risk).min(1.0) / ILL;
            ILL * SICK_LEAVE * libm::pow(dies / 0.025, MILDER).min(1.0)
        });
        let leave: Vec<f64> = leave.collect();
        for _ in 0..STEPS {
            let away = mean(&self.carriers);
            for (c, care) in care.iter().enumerate() {
                let (s, e, i, x) = (
                    self.open[c],
                    self.latent[c],
                    self.carriers[c],
                    self.dying[c],
                );
                let met = (1.0 - 2.0 * ABROAD) * i + 2.0 * ABROAD * away;
                let new = (self.spread * stops * (1.0 - MOST_CARE * care) * met * s).min(s);
                let immune = (1.0 - s - e - i).max(0.0);
                let died = step * DIES * x;
                self.open[c] = s - new - jab * s + step * WANES * immune;
                self.latent[c] = e + new - wakes * e;
                self.carriers[c] = i + wakes * e - stops * i;
                self.dying[c] = x + (self.fatal * at.risk[c]).min(1.0) * stops * i - died;
                out.deaths[c] += died;
                out.idle[c] += wakes * e * leave[c];
            }
        }
        self.day += 1;
    }
}

/// The epidemics of a run (`EconWorld::epidemics`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Epidemics {
    /// Those that are not ordinary diseases yet, the oldest first.
    pub running: Vec<Outbreak>,
    /// The part of the hours of work that they took last month, per country; empty without one.
    pub idle: Vec<f64>,
}

impl Epidemics {
    /// Writes the snapshot section.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.idle);
        e.u32(self.running.len() as u32);
        for o in &self.running {
            e.u32(o.past as u32);
            e.u32(o.day);
            e.f64s(&[o.spread, o.fatal]);
            for x in [&o.open, &o.latent, &o.carriers, &o.dying] {
                e.f64s(x);
            }
        }
    }

    /// Reads the section `encode` writes, for `n` countries.
    pub fn decode(d: &mut Decoder, n: usize) -> Result<Self, DecodeError> {
        let wrong = || DecodeError("epidemics do not fit".into());
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("epidemics tag".into()));
        }
        let idle = d.f64s()?;
        let count = d.u32()?;
        let mut running = Vec::new();
        for _ in 0..count {
            let (past, day) = (d.u32()? as usize, d.u32()?);
            let &[spread, fatal] = d.f64s()?.as_slice() else {
                return Err(wrong());
            };
            let mut column = || d.f64s();
            let o = Outbreak {
                past,
                spread,
                fatal,
                day,
                open: column()?,
                latent: column()?,
                carriers: column()?,
                dying: column()?,
            };
            let columns = [&o.open, &o.latent, &o.carriers, &o.dying];
            if past >= PAST.len() || columns.iter().any(|x| x.len() != n) {
                return Err(wrong());
            }
            running.push(o);
        }
        if !idle.is_empty() && idle.len() != n {
            return Err(wrong());
        }
        Ok(Self { running, idle })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The people of the high, upper middle, lower middle and low income countries, in 2020.
    const PERSONS: [f64; 4] = [1.2e9, 2.6e9, 3.3e9, 0.7e9];

    fn setting(income: f64) -> Setting<'static> {
        Setting {
            persons: &PERSONS,
            risk: &[1.0; 4],
            income,
        }
    }

    fn mean(x: &[f64]) -> f64 {
        let world: f64 = PERSONS.iter().sum();
        x.iter().zip(PERSONS).map(|(x, n)| x * n).sum::<f64>() / world
    }

    /// The tolls of epidemics follow the record's distribution, and one as deadly as 2020's comes once in 105 years.
    #[test]
    fn tolls_follow_the_record() {
        let n = 100_000;
        let mut drawn: Vec<f64> = (0..n)
            .map(|k| {
                let mut s = ceteris_core::rng::Seed(7).stream(
                    0,
                    ceteris_core::schedule::SystemId(226),
                    KIND,
                    ceteris_core::entity::EntityId(k),
                );
                deadliness(s.uniform())
            })
            .collect();
        drawn.sort_by(f64::total_cmp);
        assert!(drawn[0] >= LEAST && *drawn.last().unwrap() == MOST);
        let below = |x: f64| 1.0 - libm::pow(1.0 + SHAPE * (x - LEAST) / SCALE, -1.0 / SHAPE);
        let gap = (drawn.iter().enumerate())
            .filter(|(_, x)| **x < MOST)
            .map(|(k, &x)| (below(x) - (k as f64 + 0.5) / f64::from(n)).abs())
            .fold(0.0, f64::max);
        assert!(gap < 1.36 / f64::from(n).sqrt(), "{gap}");
        let as_2020 = drawn.iter().filter(|&&x| x >= 0.33).count() as f64 / f64::from(n);
        let years = 1.0 / (YEARLY * as_2020);
        assert!((100.0..110.0).contains(&years), "{years}");
    }

    /// Each pandemic kills what was asked of it, whatever its speed, and nobody is lost or counted twice.
    #[test]
    fn an_outbreak_kills_what_was_drawn() {
        for past in 0..PAST.len() {
            for rate in [0.001, 0.33, MOST] {
                let at = setting(INCOME_2000);
                let due = rate / 1000.0 * 3.0;
                let mut o = Outbreak::that_kills(past, due, 1, at);
                let mut dead = 0.0;
                while !o.over() {
                    let m = o.month(at);
                    dead += mean(&m.deaths);
                    assert!(
                        m.idle
                            .iter()
                            .all(|x| (0.0..=IDLE + ILL * SICK_LEAVE).contains(x))
                    );
                    for c in 0..4 {
                        let all = [o.open[c], o.latent[c], o.carriers[c], o.dying[c]];
                        assert!(all.iter().all(|x| (0.0..=1.0).contains(x)), "{all:?}");
                        assert!(all[..3].iter().sum::<f64>() <= 1.0 + 1e-12);
                    }
                }
                assert!(
                    (dead / due - 1.0).abs() < 0.02,
                    "{past} {rate}: {dead} of {due}"
                );
            }
        }
    }

    /// The hours of work lost month by month with a toll of `rate` deaths per thousand people and year.
    fn lost(past: usize, rate: f64, income: f64) -> Vec<f64> {
        let at = setting(income);
        let mut o = Outbreak::that_kills(past, rate / 1000.0 * 3.0, 1, at);
        (0..MONTHS).map(|_| mean(&o.month(at).idle)).collect()
    }

    fn worst(lost: &[f64], months: usize) -> f64 {
        let part = |w: &[f64]| w.iter().sum::<f64>() / months as f64;
        lost.windows(months).map(part).fold(0.0, f64::max)
    }

    /// With the toll of 2020 to 2022 the first year loses the 8.8% of its hours of work that the ILO counted in 2020, and the worst
    /// quarter close to the 18.2% of that year's second.
    #[test]
    fn the_pandemic_of_2020_costs_the_hours_it_did() {
        let lost = lost(4, 0.77, 1.0);
        let (year, quarter) = (lost[..12].iter().sum::<f64>() / 12.0, worst(&lost, 3));
        assert!((year - 0.088).abs() < 0.002, "{year}");
        assert!((0.14..0.2).contains(&quarter), "{quarter}");
    }

    /// Diseases as deadly as those of 1957, 1968 and 2009 take little of a year's work (RFC 0697).
    #[test]
    fn people_go_on_working_through_a_mild_pandemic() {
        for (past, rate, most) in [(1, 0.13, 0.02), (2, 0.1, 0.02), (3, 0.014, 0.005)] {
            for income in [0.5, 1.0] {
                let year = worst(&lost(past, rate, income), 12);
                println!("{} {income} {year:.4}", PAST[past].year);
                assert!(
                    year < most,
                    "{} at income {income}: {year}",
                    PAST[past].year
                );
            }
        }
    }

    /// People who keep apart slow the disease, and tire of it.
    #[test]
    fn people_keep_apart_while_many_die() {
        let caught = |income: f64, months: u32| {
            let at = setting(income);
            let mut o = Outbreak::new(4, 0.005, 0, &PERSONS);
            (0..months).for_each(|_| {
                o.month(at);
            });
            1.0 - mean(&o.open)
        };
        assert!(caught(1.0, 6) < 0.5 * caught(0.0, 6));
        assert!(caught(1.0, 14) > 2.0 * caught(1.0, 8));
    }

    #[test]
    fn epidemics_survive_a_snapshot() {
        let at = setting(1.0);
        let mut o = Outbreak::new(2, 0.01, 3, &PERSONS);
        let idle = o.month(at).idle;
        let state = Epidemics {
            running: vec![o.clone(), Outbreak::new(0, 0.1, 0, &PERSONS)],
            idle,
        };
        let mut e = Encoder::default();
        state.encode(&mut e);
        let bytes = e.into_bytes();
        assert_eq!(Epidemics::decode(&mut Decoder::new(&bytes), 4), Ok(state));
        assert!(Epidemics::decode(&mut Decoder::new(&bytes), 5).is_err());
    }
}
