#![allow(clippy::disallowed_methods)] // tests are not hashed
//! RFC 0720 on a calibrated pack: with `section.essentials` a calm run keeps its bits, and when harvests fail people get what they
//! need before food makers and stables get grain. Needs `CETERIS_PACK` set to a calibrated pack; skips without it.

#[path = "common/data.rs"]
mod data;

use ceteris_calibrate::{benchmark, shock};
use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, schedule};

const SECTION: &str = "section.essentials";
/// The goods that feed people.
const FOOD: [&str; 2] = ["Agriculture", "Food"];

fn pair(shocks: &str) -> Option<([Sim<EconWorld>; 2], Vec<String>)> {
    let dir = data::dir("CETERIS_PACK", "a calibrated pack")?;
    let codes = benchmark::codes(&dir).unwrap();
    let goods = benchmark::n_goods(&dir).unwrap();
    let shocks = shock::parse(shocks, &codes, goods).unwrap();
    let off = benchmark::world(&dir, &shocks, None).unwrap();
    let mut on = off.clone();
    switch(&mut on, SECTION, 1.0).unwrap();
    Some(([off, on].map(|w| Sim::new(w, schedule(), SEED)), codes))
}

/// The markets that sold less than what was ordered.
fn short(w: &EconWorld) -> usize {
    let m = &w.markets;
    let short = |&c: &usize| m.active[c] && m.sales[c] < m.demand[c] * (1.0 - 1e-9);
    (0..m.demand.len()).filter(short).count()
}

#[test]
fn a_calm_year_keeps_its_bits() {
    let Some(([mut off, mut on], _)) = pair("") else {
        return;
    };
    for month in 1..=12 {
        off.step().unwrap();
        on.step().unwrap();
        let (a, b) = (off.world(), on.world());
        println!("month {month}: {} short", short(a));
        assert_eq!(a.markets.price, b.markets.price, "month {month}");
        assert_eq!(a.ledger, b.ledger, "month {month}");
    }
}

/// By country, the food that its sellers handed to households in a month over what its people need.
fn fed(w: &EconWorld, needed: &[f64], food: &[usize]) -> Vec<f64> {
    let inp = w.inputs();
    let ng = inp.n_goods();
    let (mut got, mut need) = (vec![0.0; inp.n_countries()], vec![0.0; inp.n_countries()]);
    for i in 0..inp.n_provinces() {
        let c = inp.country_of(i);
        let heads: f64 = w.people.population[w.layout().pops(i)].iter().sum();
        for &g in food {
            let cell = i * ng + g;
            got[c] += w.scratch.fill[cell][1] * w.markets.demand_hh[cell];
            need[c] += heads * needed[cell];
        }
    }
    got.iter().zip(&need).map(|(g, n)| g / n).collect()
}

/// Farms everywhere bring in a twentieth of what they did, or `PART`, from the first month on: fewer countries get less than they
/// need, and people everywhere together get more in their worst month.
#[test]
fn people_eat_first_when_harvests_fail() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let codes = benchmark::codes(&dir).unwrap();
    let part: f64 = std::env::var("PART").map_or(0.05, |x| x.parse().unwrap());
    let shocks: String = (codes.iter())
        .map(|c| format!("prod {c} 0 {part}\n"))
        .collect();
    let (sims, _) = pair(&shocks).unwrap();
    let needed = sims[1].world().essentials.clone().unwrap();
    let names = &sims[1].world().inputs().goods.name;
    let food: Vec<usize> = (0..names.len())
        .filter(|&g| FOOD.contains(&names[g].as_str()))
        .collect();
    let runs = sims.map(|mut sim| {
        let mut least = vec![f64::INFINITY; codes.len()];
        for month in 1..=24 {
            sim.step().unwrap_or_else(|v| panic!("month {month}: {v}"));
            let fed = fed(sim.world(), &needed, &food);
            println!(
                "month {month}: {} short, fed {:.2?}",
                short(sim.world()),
                &fed[..]
            );
            for (l, x) in least.iter_mut().zip(fed) {
                *l = l.min(x);
            }
        }
        least
    });
    for (c, code) in codes.iter().enumerate() {
        println!(
            "{code}: least food over need {:.2} without, {:.2} with",
            runs[0][c], runs[1][c]
        );
    }
    let hungry = |run: &[f64]| run.iter().filter(|&&x| x < 1.0).count();
    let [without, with] = [&runs[0], &runs[1]].map(|r| hungry(r));
    println!("{without} countries go hungry without, {with} with");
    if part < 0.1 {
        assert!(with < without, "{with} {without}");
    }
}
