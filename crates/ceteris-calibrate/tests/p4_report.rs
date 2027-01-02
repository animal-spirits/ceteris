//! The first item of the P4 gate (21.1, ADRs 0335 and 0610) on the pack at `CETERIS_PACK`: births, life expectancy and people of 2010
//! from 2000 on against the United Nations' (WPP 2024, from the fetch cache). A calibrated pack is run whole, with migration where it
//! has the table; on any other its people live on with incomes held and nobody moves. A whole run on a pack with `econ_settlement`
//! also tells how many people live in cities and towns (ADR 0611, WUP 2025), for the world graded and by country only reported.
//! `P4_WITH="section.small_families"` turns on rules that are off by default.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_core::sim::Sim;
use ceteris_econ::health::{life_expectancy, persons};
use ceteris_econ::pop::Cohorts;
use ceteris_econ::sections::switch;
use ceteris_econ::settlement::{N_CLASS, RURAL};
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
use ceteris_pack::read::wup::read_urban;

/// Months from the start of the run to 1 July 2010, the day of the United Nations' figures.
const MONTHS: usize = 126;
/// The first year and the gate's.
const YEARS: [i64; 2] = [2000, 2010];
/// The United Nations' people by degree of urbanisation (WUP 2025), in the fetch cache.
const CITIES_AND_TOWNS: &str = "WUP2025-F01-Degree-of-Urbanization_Pop_by_category.xlsx";
/// The mid-years at which people in cities and towns are counted, and the months of a run until them.
const COUNTED: [(i64, usize); 3] = [(2000, 6), (2005, 66), (2010, MONTHS)];
/// ADR 0335: births per woman, years, share of the people, of those in cities and towns, and the share of the world's people that
/// must be within the first two.
const BIRTHS: f64 = 0.3;
const LIFE: f64 = 1.5;
const PEOPLE: f64 = 0.03;
const URBAN: f64 = 0.03;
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
            let own = d.own_falls.as_deref_mut().unwrap_or_default();
            let small = d.small_falls.as_deref_mut().unwrap_or_default();
            births::year(&mut f.tfr, cohorts, &country, own, small);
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

/// Each country's people in cities and towns, and all its people, in a run with settlement on.
fn urban(w: &EconWorld) -> Vec<[f64; 2]> {
    let inp = w.inputs();
    let mut of = vec![[0.0; 2]; inp.n_countries()];
    let classes = &w
        .settlement
        .as_ref()
        .expect("section.settlement is on")
        .persons;
    for (p, n) in classes.chunks(N_CLASS).enumerate() {
        let [all, rural] = [n.iter().sum::<u64>(), n[RURAL]].map(|x| x as f64);
        let c = inp.country_of(p);
        of[c] = [of[c][0] + all - rural, of[c][1] + all];
    }
    of
}

/// The share of people in cities and towns beside the United Nations', for the world of the run's countries and for each of them.
fn compare_urban(codes: &[String], runs: &[Vec<[f64; 2]>]) {
    let path = path_of(CITIES_AND_TOWNS);
    if !path.exists() {
        return eprintln!(
            "skipping cities and towns: {CITIES_AND_TOWNS} is not in the fetch cache"
        );
    }
    let un: Vec<_> = (COUNTED
        .iter()
        .map(|&(year, _)| read_urban(&path, year).unwrap()))
    .collect();
    let percent = |x: f64| format!("{:.1}", 100.0 * x);
    println!(
        "| Country | In cities and towns, %, run, 2000 | UN | 2005 | UN | 2010 | UN |\n|---|---|---|---|---|---|---|"
    );
    for (c, code) in codes.iter().enumerate() {
        let cells: Option<Vec<String>> = (runs.iter().zip(&un))
            .map(|(run, un)| {
                Some([percent(run[c][0] / run[c][1]), percent(*un.get(code)?)].join(" | "))
            })
            .collect();
        if let Some(cells) = cells {
            println!("| {code} | {} |", cells.join(" | "));
        }
    }
    for ((run, un), (year, _)) in runs.iter().zip(&un).zip(COUNTED) {
        // both by the run's people, so that only the shares differ
        let (mut sum, mut near) = ([0.0; 3], 0.0);
        for (code, [urban, all]) in codes.iter().zip(run) {
            if let Some(share) = un.get(code) {
                sum = [sum[0] + urban, sum[1] + share * all, sum[2] + all];
                near += all * f64::from(u8::from((urban / all - share).abs() <= URBAN));
            }
        }
        let [ours, theirs, near] = [sum[0], sum[1], near].map(|x| x / sum[2]);
        println!(
            "in cities and towns in {year}: {}% of the world's people, the United Nations' {}%: {}; within 3 points in the countries of \
             {}% of people",
            percent(ours),
            percent(theirs),
            if (ours - theirs).abs() <= URBAN {
                "met"
            } else {
                "missed"
            },
            percent(near),
        );
    }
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
    let settles = whole && inputs.settlement.is_some();
    let mut w = EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
    switch(&mut w, "section.population", 1.0).unwrap();
    if migrates {
        switch(&mut w, "section.migration", 1.0).unwrap();
    }
    if settles {
        switch(&mut w, "section.settlement", 1.0).unwrap();
    }
    // rules that are off by default, named in P4_WITH
    for section in std::env::var("P4_WITH")
        .unwrap_or_default()
        .split_whitespace()
    {
        switch(&mut w, section, 1.0).unwrap();
        println!("with {section}");
    }
    let then = figures(&w);
    // over that of the rich countries, at the prices of 2000 (RFC 0657 D3)
    let income = {
        let (d, _) = w.pop.as_ref().expect("section.population is on");
        d.health.as_ref().expect("health is on").income.clone()
    };
    let mut in_towns = Vec::new();
    let run = if whole {
        let mut sim = Sim::new(w, schedule(), SEED);
        for month in 1..=MONTHS {
            if let Err(stop) = sim.step() {
                panic!("stopped in month {month}: {stop}");
            }
            if settles && COUNTED.iter().any(|&(_, m)| m == month) {
                in_towns.push(urban(sim.world()));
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
    if settles {
        compare_urban(&codes, &in_towns);
    }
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
