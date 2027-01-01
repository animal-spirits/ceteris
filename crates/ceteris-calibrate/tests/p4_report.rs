//! The first item of the P4 gate (21.1, ADRs 0335 and 0610) on the pack at `CETERIS_PACK`: births, life expectancy and people of 2010
//! from 2000 on against the United Nations' (WPP 2024, from the fetch cache). A calibrated pack is run whole, with migration where it
//! has the table; on any other its people live on with incomes held and nobody moves. Cities wait for a table of settlement classes.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_core::sim::Sim;
use ceteris_econ::health::{life_expectancy, persons};
use ceteris_econ::pop::Cohorts;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld, births};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_pack::fetch::path_of;
use ceteris_pack::read::people::PARTS;
use ceteris_pack::read::wpp::{
    INDICATORS, POPULATION, read_indicators, read_population, read_rates,
};

/// Months from the start of the run to 1 July 2010, the day of the United Nations' figures.
const MONTHS: usize = 126;
/// The first year and the gate's.
const YEARS: [i64; 2] = [2000, 2010];
/// ADR 0335: births per woman, years, share of the people, and the share of the world's people that must be within the first two.
const BIRTHS: f64 = 0.3;
const LIFE: f64 = 1.5;
const PEOPLE: f64 = 0.03;
const WITHIN: f64 = 0.9;

/// Births per woman, life expectancy and people of a country.
struct Figures {
    births: f64,
    life: f64,
    people: f64,
}

/// The United Nations' figures of `year` by ISO code.
fn united_nations(codes: &[String], year: i64) -> Option<Vec<Option<Figures>>> {
    let [indicators, population] = [INDICATORS, POPULATION].map(path_of);
    if !(indicators.exists() && population.exists()) {
        eprintln!("skipping: {INDICATORS} and {POPULATION} are not both in the fetch cache");
        return None;
    }
    let births = read_indicators(&indicators, year).unwrap().countries;
    let life = read_rates(&indicators, year, "LEx").unwrap();
    let people = read_population(&population, year).unwrap();
    let of = |code: &String| {
        let parts: Vec<&str> = match PARTS.iter().find(|(c, _)| c == code) {
            Some((_, parts)) => parts.to_vec(),
            None => vec![code],
        };
        let mut sum = Figures {
            births: 0.0,
            life: 0.0,
            people: 0.0,
        };
        for p in parts {
            let (Some(b), Some(l), Some(n)) = (births.get(p), life.get(p), people.get(p)) else {
                continue;
            };
            let n: f64 = n.iter().flatten().sum();
            sum.births += n * b.tfr;
            sum.life += n * l;
            sum.people += n;
        }
        (sum.people > 0.0).then(|| Figures {
            births: sum.births / sum.people,
            life: sum.life / sum.people,
            people: sum.people,
        })
    };
    Some(codes.iter().map(of).collect())
}

/// [`MONTHS`] of the people alone, with incomes held.
fn live_on(w: &mut EconWorld) {
    let inp = w.inputs();
    let country: Vec<usize> = (0..inp.n_provinces()).map(|p| inp.country_of(p)).collect();
    let (d, cohorts) = w.pop.as_mut().expect("section.population is on");
    for tick in 0..MONTHS as u32 {
        if tick > 0 && Cohorts::is_education_tick(tick) {
            let table = d.mortality.as_mut().expect("mortality is on");
            let health = d.health.as_mut().expect("health is on");
            health.year(table, cohorts, &country, |_| 1.0);
            let f = d.fertility.as_mut().expect("fertility is on");
            let own = health.paces.as_ref().map_or(&[][..], |p| &p.births);
            births::year(&mut f.tfr, cohorts, &country, own);
        }
        d.step_in(cohorts, tick, &country, None);
    }
}

/// The figures of a run's countries.
fn figures(w: &EconWorld) -> Vec<Figures> {
    let inp = w.inputs();
    let n = inp.n_countries();
    let country: Vec<usize> = (0..inp.n_provinces()).map(|p| inp.country_of(p)).collect();
    let (d, cohorts) = w.pop.as_ref().expect("section.population is on");
    let table = d.mortality.as_ref().expect("mortality is on");
    let rates = &d.fertility.as_ref().expect("fertility is on").tfr;
    let people = persons(cohorts, &country, n);
    (births::by_country(rates, cohorts, &country, n)
        .into_iter()
        .zip(&people)
        .enumerate())
    .map(|(c, (births, people))| Figures {
        births,
        life: life_expectancy(table, c, people, 0.0),
        people: people.iter().sum::<u64>() as f64,
    })
    .collect()
}

#[test]
#[ignore = "a report, some minutes on the full pack; needs CETERIS_PACK and the United Nations' files"]
fn births_lives_and_people_of_2010() {
    let Some(dir) = data::dir("CETERIS_PACK", "a pack with econ_cohorts") else {
        return;
    };
    let codes = benchmark::codes(&dir).unwrap();
    let [Some(un_then), Some(un)] = YEARS.map(|year| united_nations(&codes, year)) else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let whole = dir.join("econ_calib.arrow").exists();
    let inputs = if whole {
        EconInputs::from_pack(&graph, &dir)
    } else {
        EconInputs::from_pack_data(&graph, &dir)
    }
    .unwrap();
    let trade = inputs.trade_params();
    let migrates = whole && inputs.migrants.is_some();
    let mut w = EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
    switch(&mut w, "section.population", 1.0).unwrap();
    if migrates {
        switch(&mut w, "section.migration", 1.0).unwrap();
    }
    let then = figures(&w);
    // over that of the rich countries, at the prices of 2000 (RFC 0657 D3)
    let income = {
        let (d, _) = w.pop.as_ref().expect("section.population is on");
        d.health.as_ref().expect("health is on").income.clone()
    };
    let run = if whole {
        let mut sim = Sim::new(w, schedule(), SEED);
        for month in 1..=MONTHS {
            if let Err(stop) = sim.step() {
                panic!("stopped in month {month}: {stop}");
            }
        }
        figures(sim.world())
    } else {
        live_on(&mut w);
        figures(&w)
    };
    println!(
        "| Country | Income, 2000 | Births, run, 2000 | UN | 2010 | UN | Life, run, 2000 | UN | 2010 | UN | People, millions, run, 2010 | \
         UN |\n|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    let (mut all, mut births, mut life) = (0.0, 0.0, 0.0);
    let (mut ours, mut off) = (0.0, 0);
    for (c, ((code, r), un)) in codes.iter().zip(&run).zip(&un).enumerate() {
        let (Some(un), Some(before)) = (un, &un_then[c]) else {
            continue;
        };
        if r.people == 0.0 {
            continue;
        }
        all += un.people;
        ours += r.people;
        births += un.people * f64::from(u8::from((r.births - un.births).abs() <= BIRTHS));
        life += un.people * f64::from(u8::from((r.life - un.life).abs() <= LIFE));
        off += usize::from((r.people / un.people - 1.0).abs() > PEOPLE);
        println!(
            "| {code} | {:.3} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
            income[c],
            then[c].births,
            before.births,
            r.births,
            un.births,
            then[c].life,
            before.life,
            r.life,
            un.life,
            r.people / 1e6,
            un.people / 1e6
        );
    }
    let met = |x: bool| if x { "met" } else { "missed" };
    let (births, life, world) = (births / all, life / all, ours / all - 1.0);
    println!(
        "births within {BIRTHS} for {:.1}% of people: {}\nlife expectancy within {LIFE} years for {:.1}%: {}\npeople {:+.2}% \
         of the world's: {}, {off} countries further than {:.0}% off; migration {}",
        100.0 * births,
        met(births >= WITHIN),
        100.0 * life,
        met(life >= WITHIN),
        100.0 * world,
        met(world.abs() <= PEOPLE),
        100.0 * PEOPLE,
        if migrates { "on" } else { "off" }
    );
}

/// The gaps between levels of schooling in a run follow the rule that the pack's rates of 2000 were split by (RFC 0662 D3).
#[test]
fn the_levels_follow_the_packs_rule() {
    for rate in [0.8, 1.4, 1.7, 2.0, 2.6, 3.0, 5.0, 7.5] {
        let w = ceteris_econ::births::apart(rate);
        let packs = ceteris_pack::econ::fertility::ratios(rate);
        assert_eq!(packs, [1.0 + 0.85 * w, 1.0 + 0.5 * w, 1.0, 1.0], "{rate}");
    }
}
