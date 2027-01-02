//! The population tables of the committed CI pack (`tests/fixtures/pack-ci`, RFC 0353) and the
//! section `section.population` builds from them (#729, #1653): the reader runs on the pack in
//! the repository, so it needs no calibration and no environment variable.

use std::path::PathBuf;
use std::sync::Arc;

use ceteris_econ::births::{self, FLOOR, by_country};
use ceteris_econ::edit::EditError;
use ceteris_econ::health::{life_expectancy, persons};
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::params::EconParams;
use ceteris_econ::pop::{
    Cohorts, Demography, Drivers, ENTRY_BAND, FERT_BANDS, Fertility, N_EDU, PACK_CELLS,
    PROGRESS_BANDS, Progression,
};
use ceteris_econ::schooling::{RISING, by_band, pace, paces, went_on};
use ceteris_econ::sections::switch;
use ceteris_econ::world::EconWorld;
use ceteris_econ_io::PackInputs;
use ceteris_econ_io::population::COHORTS;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::{Pack, read_table, strings, u64s};
use ceteris_trade::TradeParams;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci")
}

fn inputs() -> EconInputs {
    let pack = Pack::load(&dir(), &TransportParams::default()).unwrap();
    EconInputs::from_pack_data(&pack, &dir()).unwrap()
}

/// Every economy province takes its pack province's counts: the run's cohorts and the persons
/// of pack provinces outside the economy add up to the table's total, every country has its
/// rows, and the counts are WPP-scaled persons, not shares.
#[test]
fn the_ci_pack_has_population_tables_for_every_run_province() {
    let inputs = inputs();
    let (np, nc) = (inputs.n_provinces(), inputs.n_countries());
    let t = inputs
        .population
        .as_ref()
        .expect("the CI pack has econ_cohorts");
    assert_eq!(t.cohorts.len(), np * PACK_CELLS);
    let raw: u64 = u64s(&read_table(&dir().join(COHORTS)).unwrap(), "persons")
        .unwrap()
        .iter()
        .sum();
    let run: u64 = t.cohorts.iter().sum();
    assert_eq!(run + t.outside, raw);
    eprintln!(
        "CI pack: {np} run provinces, {run} persons; {} persons in pack provinces outside the \
         economy; econ_headship {}",
        t.outside,
        if t.headship.is_some() {
            "present"
        } else {
            "absent (#1604)"
        }
    );
    assert!(run > 1_000_000, "{run} persons");
    for p in 0..np {
        assert!(
            t.cohorts[p * PACK_CELLS..(p + 1) * PACK_CELLS]
                .iter()
                .any(|&n| n > 0),
            "run province {p} has no persons"
        );
    }
    assert_eq!(
        (
            t.mortality.len(),
            t.tfr.len(),
            t.mu.len(),
            t.progression.len()
        ),
        (nc, nc, nc, nc)
    );
    assert!(t.tfr.iter().flatten().all(|&x| x > 0.0));
}

/// The switch builds the section from the CI pack's tables: the cohorts are the table's,
/// mortality and progression take every country's rows (#1653), fertility takes each
/// province's country row, and a year of demography conserves every province (its change is its
/// births less its deaths). The year's births are within 2% of what the pack's fertility gives
/// the 2000 women (#1653, Right stage). A world from inputs without the tables refuses the
/// switch by name.
#[test]
fn population_switches_on_from_the_ci_pack() {
    let inputs = Arc::new(inputs());
    let t = inputs.population.clone().unwrap();
    let mut w = EconWorld::new(
        inputs.clone(),
        EconParams::default(),
        TradeParams::default(),
    );
    switch(&mut w, "section.population", 1.0).unwrap();
    let (d, mut c) = w.pop.clone().expect("section.population is on");
    let life = t
        .life
        .as_ref()
        .expect("econ_mortality has its life-table columns");
    let country: Vec<usize> = (0..inputs.n_provinces())
        .map(|p| inputs.country_of(p))
        .collect();
    assert_eq!(c, Cohorts::from_bands(&t.cohorts, &country, &life.start));
    let b = d.mortality.as_ref().expect("mortality is on");
    assert_eq!(
        (&b.std_l, &b.country, &b.factor),
        (&t.std_l, &t.mortality, &life.factor)
    );
    assert_eq!(d.ageing.as_ref().expect("ageing is on").exit, life.exit);
    let e = d.education.as_ref().expect("education progression is on");
    assert_eq!(e.rate, t.progression);
    let f = d.fertility.as_ref().unwrap();
    let mut expected = 0.0;
    for (p, &k) in country.iter().enumerate() {
        assert_eq!((f.tfr[p], f.mu[p]), (t.tfr[k], t.mu[k]));
        assert_eq!(f.mu_rate[p], [0.0; N_EDU]);
        for e in 0..N_EDU {
            let rates = Fertility::asfr(f.tfr[p][e], f.mu[p][e], 0.0);
            for (i, a) in FERT_BANDS.enumerate() {
                expected += rates[i] * c.get(p, a, 1, e) as f64;
            }
        }
    }
    let before = c.province_totals();
    let (mut births, mut deaths) = (vec![0u64; before.len()], vec![0u64; before.len()]);
    for tick in 0..12 {
        let flows = d.step_in(&mut c, tick, &country, None);
        for p in 0..before.len() {
            births[p] += flows.births[p];
            deaths[p] += flows.deaths[p];
        }
    }
    let after = c.province_totals();
    for p in 0..before.len() {
        assert_eq!(after[p] + deaths[p], before[p] + births[p], "province {p}");
    }
    let (born, died): (u64, u64) = (births.iter().sum(), deaths.iter().sum());
    let total: u64 = before.iter().sum();
    let per_1000 = |x: f64| 1e3 * x / total as f64;
    eprintln!(
        "the first year: {born} births ({:.2} per 1000; the pack's fertility on the 2000 \
         women gives {:.2}) and {died} deaths ({:.2} per 1000) of {total} persons",
        per_1000(born as f64),
        per_1000(expected),
        per_1000(died as f64)
    );
    assert!(
        (born as f64 / expected - 1.0).abs() < 0.02,
        "{born} births against {expected:.0}"
    );
    // crude birth rates between 5 and 60 per 1000 and death rates between 1 and 40 bound every
    // country since 1950 (WPP)
    assert!((5e-3..6e-2).contains(&(born as f64 / total as f64)));
    assert!((1e-3..4e-2).contains(&(died as f64 / total as f64)));

    let mut bare = (*inputs).clone();
    bare.population = None;
    let mut w = EconWorld::new(
        Arc::new(bare),
        EconParams::default(),
        TradeParams::default(),
    );
    assert_eq!(
        switch(&mut w, "section.population", 1.0),
        Err(EditError::NoTable {
            target: "section.population".into(),
            table: "econ_cohorts".into(),
        })
    );
}

/// RFC 0657 on the CI pack, incomes held: from 2000 to 2019 the world's life expectancy rises by 4 to 8 years, where the World Health
/// Organization has 6, no country's falls, and after 100 years none is above 100.
#[test]
fn lives_grow_longer_on_the_ci_pack() {
    let inputs = Arc::new(inputs());
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let mut w = EconWorld::new(inputs.clone(), params, trade);
    switch(&mut w, "section.population", 1.0).unwrap();
    let (mut d, mut c) = w.pop.clone().expect("section.population is on");
    let nc = inputs.n_countries();
    let country: Vec<usize> = (0..inputs.n_provinces())
        .map(|p| inputs.country_of(p))
        .collect();
    let mut lives: Vec<Vec<f64>> = Vec::new();
    let mut world = Vec::new();
    for year in 0..=100 {
        let table = d.mortality.as_mut().unwrap();
        if year > 0 {
            let health = d.health.as_mut().expect("health is on");
            health.year(table, &c, &country, |_| 1.0);
        }
        let people = persons(&c, &country, nc);
        let years: Vec<f64> = (0..nc)
            .map(|k| life_expectancy(table, k, &people[k], 0.0))
            .collect();
        let heads: Vec<f64> = (people.iter().map(|x| x.iter().sum::<u64>() as f64)).collect();
        let all: f64 = heads.iter().sum();
        world.push(years.iter().zip(&heads).map(|(y, n)| y * n).sum::<f64>() / all);
        lives.push(years);
        // the people of 2019 from then on, which moves the later years by tenths and saves a minute
        for month in 0..12 {
            if year < 19 {
                d.step_in(&mut c, 12 * year + month, &country, None);
            }
        }
    }
    for year in [0, 19, 50, 100] {
        let of = |f: fn(f64, f64) -> f64| lives[year].iter().copied().reduce(f).unwrap();
        println!(
            "year {year}: {:.1} from {:.1} to {:.1}",
            world[year],
            of(f64::min),
            of(f64::max)
        );
    }
    assert!((4.0..8.0).contains(&(world[19] - world[0])), "{world:?}");
    for (k, now) in lives[0].iter().enumerate() {
        assert!(lives[19][k] >= *now, "country {k}");
        assert!(lives[100][k] < 100.0, "country {k}: {}", lives[100][k]);
    }
}

/// RFC 0662 on the CI pack, incomes held: from 2000 to 2010 a country whose families are large has smaller ones at a pace like the
/// data's, more schooling included, and those below the floor move only with their schooling.
#[test]
fn families_get_smaller_on_the_ci_pack() {
    let inputs = Arc::new(inputs());
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let mut w = EconWorld::new(inputs.clone(), params, trade);
    switch(&mut w, "section.population", 1.0).unwrap();
    let (mut d, mut c) = w.pop.clone().expect("section.population is on");
    let nc = inputs.n_countries();
    let country: Vec<usize> = (0..inputs.n_provinces())
        .map(|p| inputs.country_of(p))
        .collect();
    let rates = |d: &Demography, c: &Cohorts| {
        by_country(&d.fertility.as_ref().unwrap().tfr, c, &country, nc)
    };
    let opening = rates(&d, &c);
    for tick in 0..120 {
        if tick > 0 && Cohorts::is_education_tick(tick) {
            births::year(
                &mut d.fertility.as_mut().unwrap().tfr,
                &c,
                &country,
                &mut [],
                &mut [],
            );
        }
        d.step_in(&mut c, tick, &country, None);
    }
    let now = rates(&d, &c);
    for (k, (now, then)) in now.iter().zip(&opening).enumerate() {
        println!("country {k}: {then:.2} to {now:.2}");
        let fell = then - now;
        if *then > FLOOR + 0.5 {
            assert!((0.2..1.0).contains(&fell), "country {k} fell by {fell}");
        } else {
            // one below the floor closes a fifth of its distance to it (RFC 0674)
            let back = (FLOOR - then).max(0.0) * (1.0 - 0.89 * 0.89);
            assert!(
                (-0.05 - back..0.4).contains(&fell),
                "country {k} fell by {fell}"
            );
        }
    }
}

/// A yearly step of schooling at the chances `m`.
fn step(at: &mut [f64; N_EDU], m: &[f64; N_EDU - 1]) {
    let moved: [f64; N_EDU - 1] = std::array::from_fn(|k| at[k] * m[k]);
    for (k, x) in moved.into_iter().enumerate() {
        at[k] -= x;
        at[k + 1] += x;
    }
}

/// Years of schooling at 35 of someone who enters at country `c`'s rates and its response f: none 0, primary 6, secondary 12, higher 16.
fn years_of_schooling(p: &Progression, c: usize) -> f64 {
    let (entry, shares) = (p.entry(c), p.shares(c));
    let mut years = 0.0;
    for (mut at, rows) in entry.into_iter().zip(shares) {
        for m in &rows[1..] {
            for _ in 0..5 {
                step(&mut at, m);
            }
        }
        years += 0.5 * (6.0 * at[1] + 12.0 * at[2] + 16.0 * at[3]);
    }
    years
}

/// The limits of RFC 0734 on what school budgets and incomes do, at the rates of the United States and of every country of the pack.
#[test]
fn schooling_answers_budgets_and_income_as_the_studies_found() {
    let inputs = Arc::new(inputs());
    let money = inputs.currencies.as_ref().unwrap();
    let dollar = money.codes.iter().position(|c| c == "USD").unwrap();
    let usa = (0..inputs.n_countries())
        .find(|&c| money.of_country[c] as usize == dollar)
        .unwrap();
    let countries = inputs.n_countries();
    let mut w = EconWorld::new(inputs, EconParams::default(), TradeParams::default());
    switch(&mut w, "section.population", 1.0).unwrap();
    let (d, _) = w.pop.unwrap();
    let fitted = d.education.unwrap();
    // years of schooling, and the share of 15-year-olds without any
    let at = |c: usize, spending: f64, income: f64| {
        let p = Progression {
            rate: vec![fitted.rate[c]],
            drivers: Drivers::at(spending, income),
            ..fitted.clone()
        };
        let none = p.entry(0).iter().map(|e| 0.5 * e[0]).sum::<f64>();
        (years_of_schooling(&p, 0), none)
    };
    let (now, without) = at(usa, 1.0, 1.0);
    for (spending, income) in [(0.0, 1.0), (0.5, 1.0), (0.9, 1.0), (1.1, 1.0), (1.5, 1.0)]
        .into_iter()
        .chain([(1.0, 0.5), (1.0, 0.9), (1.0, 1.1), (1.0, 1.5)])
    {
        let (years, none) = at(usa, spending, income);
        println!(
            "budgets x{spending}, incomes x{income}: {:+.3} years of {now:.2}, {:+.2} points without any of {:.2}",
            years - now,
            100.0 * (none - without),
            100.0 * without
        );
    }
    let more = at(usa, 1.1, 1.0).0 - now;
    let less = at(usa, 0.9, 1.0);
    // Jackson, Johnson and Persico (2016) found 0.31; P164 lies between them and a study of Brazil, each within twice of it
    assert!((0.155..0.62).contains(&more), "{more}");
    assert!((0.0..0.1).contains(&(at(usa, 1.0, 1.1).0 - now)));
    let ratio = (now - less.0) / more;
    assert!(
        (1.0 / 1.5..1.5).contains(&ratio),
        "a cut counts {ratio} times a rise"
    );
    assert!(less.1 - without < 0.01);
    for c in 0..countries {
        let (years, none) = at(c, 0.0, 1.0);
        assert!(
            years > 0.0 && none < 1.0,
            "country {c}: {years} years, {none} without any"
        );
    }
}

/// Limit 1 of RFC 0735: where as many enter every month, people have at 35 what five yearly steps in each age group give, in every country
/// of the pack.
#[test]
fn every_country_gets_the_schooling_of_its_rates() {
    let inputs = Arc::new(inputs());
    let countries = inputs.n_countries();
    let mut w = EconWorld::new(inputs, EconParams::default(), TradeParams::default());
    switch(&mut w, "section.population", 1.0).unwrap();
    let (d, _) = w.pop.unwrap();
    let at_35 = PROGRESS_BANDS.end;
    let d = Demography {
        ageing: d.ageing,
        education: d.education,
        ..Default::default()
    };
    let country: Vec<usize> = (0..countries).collect();
    let mut c = Cohorts::new(countries);
    for month in 0..12 * 60 {
        for p in 0..countries {
            for s in 0..2 {
                c.set(p, ENTRY_BAND, s, 0, 1_000_000);
            }
        }
        d.step_in(&mut c, month, &country, None);
    }
    let fitted = d.education.as_ref().unwrap();
    for p in 0..countries {
        let (entry, shares) = (fitted.entry(p), fitted.shares(p));
        for s in 0..2 {
            let mut want = entry[s];
            for m in &shares[s][1..] {
                for _ in 0..5 {
                    step(&mut want, m);
                }
            }
            let all: u64 = (0..N_EDU).map(|e| c.get(p, at_35, s, e)).sum();
            for (k, off) in [(1, 0.001), (2, 0.001), (3, 0.01)] {
                let got: u64 = (k..N_EDU).map(|e| c.get(p, at_35, s, e)).sum();
                let (got, want) = (got as f64 / all as f64, want[k..].iter().sum::<f64>());
                assert!(
                    (got - want).abs() <= off,
                    "country {p}, sex {s}, level {k}: {got} where the rates give {want}"
                );
            }
        }
    }
}

/// The most that the pace may leave of the error, written before the full map was read (RFC 0736).
const LEFT: f64 = 0.6;

/// RFC 0736: who of the people aged 30 to 39 in 2000 went on to the next school, guessed from those aged 45 to 49, with the pace that
/// people aged 45 to 64 tell and without, and the same from five and ten years older people. Points off, by people and by country. Prints
/// the countries whose pace is negative too. On the pack at `CETERIS_PACK` if there is one.
#[test]
fn the_schooling_of_the_young_follows_from_the_pace_of_the_old() {
    let graph = std::env::var_os("CETERIS_PACK").map_or_else(dir, PathBuf::from);
    let pack = Pack::load(&graph, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack_data(&pack, &graph).unwrap();
    let country: Vec<usize> = (0..inputs.n_provinces())
        .map(|p| inputs.country_of(p))
        .collect();
    let cells = &inputs.population.as_ref().unwrap().cohorts;
    let people = by_band(cells, &country, inputs.n_countries());
    let codes = strings(
        &read_table(&graph.join("econ_countries.arrow")).unwrap(),
        "code",
    )
    .unwrap();
    for ((code, paces), bands) in (codes.iter())
        .zip(paces(cells, &country, inputs.n_countries()))
        .zip(&people)
    {
        for (school, pace) in ["primary", "secondary"].into_iter().zip(paces) {
            if pace < 0.0 {
                let millions = bands.iter().flatten().sum::<f64>() / 1e6;
                println!(
                    "negative pace: {code}, {school} school, {pace:.4} a year, {millions:.2} million people"
                );
            }
        }
    }
    for (k, school) in ["primary", "secondary", "higher"].into_iter().enumerate() {
        for from in [9, 10, 11] {
            // people, countries, and points off without and with the pace, by people and by country
            let (mut all, mut n, mut off) = (0.0, 0.0, [0.0; 4]);
            for bands in &people {
                // with none at all a country tells nothing, and near all it has nowhere to go
                let then = went_on(&bands[from], k);
                if !(1e-4..0.995).contains(&then) {
                    continue;
                }
                let pace = pace(bands, from..from + 4, k);
                for young in [from - 2, from - 3] {
                    let (is, years) = (went_on(&bands[young], k), 5.0 * (from - young) as f64);
                    let odds = then / (1.0 - then) * libm::exp(pace * years);
                    let (without, with) = ((then - is).abs(), (odds / (1.0 + odds) - is).abs());
                    let heads: f64 = bands[young].iter().sum();
                    all += heads;
                    n += 1.0;
                    for (x, y) in off
                        .iter_mut()
                        .zip([without * heads, with * heads, without, with])
                    {
                        *x += y;
                    }
                }
            }
            let [a, b, c, d] =
                [off[0] / all, off[1] / all, off[2] / n, off[3] / n].map(|x| 100.0 * x);
            println!(
                "{school} school, from people aged {} on: {a:.1} points off without and {b:.1} with the pace by people, {c:.1} and \
                 {d:.1} by country",
                5 * from
            );
            if k < RISING {
                assert!(b < LEFT * a && d < LEFT * c);
            }
        }
    }
}
