#![allow(clippy::disallowed_methods)] // tests are not hashed
//! A world that grows (RFC 0681) beside one that stands still, with the sections of the rate-rise test and banks: what is made per
//! worker rises at P323, and the United States' prices and interest rate stay where they are without growth. Needs `CETERIS_PACK`
//! set to a calibrated pack; run with `--release`. The ignored report is the RFC's: 100 years and four members of the ensemble.

#[path = "common/data.rs"]
mod data;

use std::collections::BTreeSet;
use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, BANKS, SECTIONS};
use ceteris_core::rng::Seed;
use ceteris_core::schedule::SystemId;
use ceteris_core::sim::Sim;
use ceteris_econ::catch_up::Start;
use ceteris_econ::edit::EditError;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::events::DISEASE_DEATHS;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::growth::YEARLY;
use ceteris_econ::monetary::{CentralBank, Regime};
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{TRANSFER_HALF_LIFE, price_levels, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// Ends of years of one run: the world's real value added per worker in logs, the United States' price level in logs and its
/// interest rate, percent.
struct Path {
    made: Vec<f64>,
    price: Vec<f64>,
    rate: Vec<f64>,
}

fn world(inputs: &Arc<EconInputs>, member: u64, grows: bool) -> Sim<EconWorld> {
    world_of(inputs, member, grows, EconParams::default())
}

fn world_of(
    inputs: &Arc<EconInputs>,
    member: u64,
    grows: bool,
    params: EconParams,
) -> Sim<EconWorld> {
    let base = (params, policy_shock::trade_params(inputs));
    let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
    let growth = ["section.growth"];
    let growth = growth.iter().filter(|_| grows);
    for s in growth.chain(&SECTIONS).chain(&BANKS) {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    sim
}

fn run(mut sim: Sim<EconWorld>, usa: usize, years: usize) -> Path {
    let mut path = Path {
        made: Vec::new(),
        price: Vec::new(),
        rate: Vec::new(),
    };
    for month in 1..=12 * years {
        sim.step().unwrap_or_else(|e| {
            panic!(
                "growth {}, month {month}: {e}",
                sim.world().growth.is_some()
            )
        });
        if month % 12 == 0 {
            let w = sim.world();
            let made = w.output.iter().zip(&w.layout().a_va).map(|(y, a)| a * y);
            let workers: f64 = w.employment.iter().sum();
            path.made.push((made.sum::<f64>() / workers).ln());
            path.price.push(price_levels(w)[usa].ln());
            path.rate
                .push(100.0 * w.monetary.as_ref().expect("a gate section").rates[usa]);
        }
    }
    path
}

/// Runs members `seeds` over `years` with growth and without, and holds the years from `from` on to the RFC's criteria.
fn compare(seeds: &[u64], years: usize, from: usize) {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        let banks = vec![Some(united_states_banks()); inputs.n_countries()];
        inputs.banks = Some(Arc::new(banks));
    }
    let usa = benchmark::codes(&dir).unwrap();
    let usa = usa.iter().position(|c| c == "USA").unwrap();
    let inputs = Arc::new(inputs);
    // one member at a time, as a century of two worlds takes a few GB
    let mut missed = Vec::new();
    for &seed in seeds {
        let inputs = &inputs;
        // the first to start measures the member's stable gains for both
        let start = [false, true].map(|grows| world(inputs, seed, grows));
        let paths = std::thread::scope(|s| {
            let runs = start.map(|sim| s.spawn(move || run(sim, usa, years)));
            runs.map(|r| r.join().unwrap())
        });
        let [still, grown] = paths;
        let a_year = |x: &[f64]| 100.0 * (x[years - 1] - x[from - 1]) / (years - from) as f64;
        let mean = |x: &[f64]| x[from..].iter().sum::<f64>() / (years - from) as f64;
        let pace = a_year(&grown.made);
        let inflation = [&grown, &still].map(|p| a_year(&p.price));
        let rate = [&grown, &still].map(|p| mean(&p.rate));
        eprintln!(
            "member {seed}, years {from} to {years}: per worker {pace:.3}% a year ({:.3} without growth), United States' prices {inflation:.3?}% and rate {rate:.2?}% with and without",
            a_year(&still.made)
        );
        // interest rates rise with growth, by no more than it (Holston, Laubach and Williams 2017)
        let dearer = rate[0] - rate[1];
        let met = (pace - 100.0 * YEARLY).abs() < 0.1
            && (inflation[0] - inflation[1]).abs() < 0.3
            && (0.0..100.0 * YEARLY).contains(&dearer);
        missed.extend((!met).then_some(seed));
    }
    assert!(missed.is_empty(), "members {missed:?}");
}

#[test]
fn a_growing_world_keeps_its_targets() {
    compare(&[0], 40, 30);
}

#[test]
#[ignore = "report: four members, 100 years, minutes"]
fn a_century_of_growth() {
    compare(&[0, 1, 2, 3], 100, 30);
}

/// Productivity against the United States' and years of schooling in 2000 (PWT 11 as the backtest of RFC 0691 prints them, two
/// decimals and one), and round numbers for the ones it leaves out, for the CI pack has no `econ_catch_up` yet.
const BEHIND: [(&str, f64, f64); 32] = [
    ("AUT", 1.01, 10.9),
    ("BEL", 1.20, 10.2),
    ("BGR", 0.40, 10.0),
    ("CHN", 0.33, 7.0),
    ("CYP", 0.90, 10.0),
    ("CZE", 0.60, 12.0),
    ("DEU", 1.01, 12.9),
    ("DNK", 1.08, 11.7),
    ("ESP", 1.06, 8.4),
    ("EST", 0.50, 12.0),
    ("FIN", 1.00, 11.0),
    ("FRA", 1.20, 9.8),
    ("GBR", 1.14, 12.6),
    ("GRC", 0.72, 8.9),
    ("HRV", 0.60, 10.0),
    ("HUN", 0.70, 11.0),
    ("IRL", 1.20, 11.0),
    ("ITA", 1.01, 9.2),
    ("JPN", 0.75, 11.9),
    ("LTU", 0.50, 11.0),
    ("LUX", 1.40, 11.0),
    ("LVA", 0.50, 11.0),
    ("MLT", 0.80, 9.5),
    ("NLD", 1.23, 11.0),
    ("POL", 0.82, 10.4),
    ("PRT", 0.86, 6.7),
    ("ROU", 0.50, 10.0),
    ("SVK", 0.60, 11.5),
    ("SVN", 0.80, 11.5),
    ("SWE", 1.00, 11.2),
    ("USA", 1.00, 13.0),
    ("ROW", 0.50, 6.5),
];

/// Where the CI pack's countries stand by [`BEHIND`], at the returns to schooling of Caselli (2005).
fn behind(codes: &[String]) -> Start {
    let pay = |years: f64| {
        0.134 * years.min(4.0)
            + 0.101 * (years - 4.0).clamp(0.0, 4.0)
            + 0.068 * (years - 8.0).max(0.0)
    };
    let of = |code: &String| {
        let row = BEHIND.iter().find(|(c, ..)| c == code);
        *row.unwrap_or_else(|| panic!("{code} has no row"))
    };
    let leader = codes.iter().position(|c| c == "USA").unwrap();
    let pays = pay(of(&codes[leader]).2);
    Start {
        gap: codes.iter().map(|c| of(c).1.ln()).collect(),
        schooling: codes.iter().map(|c| pay(of(c).2) - pays).collect(),
        leader,
    }
}

/// The CI pack's world with banks, and the codes of its countries.
fn with_banks() -> Option<(EconInputs, Vec<String>)> {
    let dir = data::dir("CETERIS_PACK", "a calibrated pack")?;
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        let banks = vec![Some(united_states_banks()); inputs.n_countries()];
        inputs.banks = Some(Arc::new(banks));
    }
    Some((inputs, benchmark::codes(&dir).unwrap()))
}

/// P334 is what the record says: over five and over ten years, the part of its current account over GDP that an area keeps, 2000 to
/// 2024, whichever one of the 32 is left out (RFC 0694).
#[test]
fn current_accounts_fade_as_transfers_do() {
    let Some((inputs, _)) = with_banks() else {
        return;
    };
    let path = &inputs.countries.transfer_path;
    if path.is_empty() {
        return;
    }
    for years in [5, 10] {
        let half_life = |left_out: usize| {
            let (mut both, mut then) = (0.0, 0.0);
            for c in (0..inputs.n_countries()).filter(|&c| c != left_out) {
                for (x, y) in path[c].iter().zip(&path[c][years..]) {
                    both += x * y;
                    then += x * x;
                }
            }
            -12.0 * years as f64 / (both / then).log2()
        };
        eprintln!("over {years} years: {:.1} months", half_life(usize::MAX));
        for c in 0..inputs.n_countries() {
            assert!(
                (half_life(c) - TRANSFER_HALF_LIFE).abs() < 12.0,
                "without {c}: {}",
                half_life(c)
            );
        }
    }
}

/// What a run comes to: its last month, and what each country's prices rose by over the last 20 years, percent a year.
struct End {
    sim: Sim<EconWorld>,
    inflation: Vec<f64>,
    /// Which currencies started with a peg and have one.
    pegs: Vec<bool>,
}

/// What lets sectors that grow apart run for long: rates that follow lasting changes in prices, and transfers that fade (RFC 0694).
const LASTING: [&str; 2] = ["section.moving_parity", "section.fading_transfers"];

/// `years` of a world that grows with the sections `both`, without `section` and with it. Neither has the drift of the years
/// before 2000.
fn side_by_side(
    inputs: &Arc<EconInputs>,
    seed: u64,
    years: usize,
    both: &[&str],
    section: &str,
) -> [End; 2] {
    let start = [false, true].map(|on| {
        let params = EconParams {
            drift: false,
            ..EconParams::default()
        };
        let mut sim = world_of(inputs, seed, true, params);
        for s in both.iter().copied().chain(on.then_some(section)) {
            switch(sim.world_mut(), s, 1.0).unwrap();
        }
        sim
    });
    std::thread::scope(|s| {
        let runs = start.map(|mut sim| {
            s.spawn(move || {
                let mut then = Vec::new();
                for month in 1..=12 * years {
                    (sim.step()).unwrap_or_else(|e| panic!("member {seed}, month {month}: {e}"));
                    if month == 12 * years - 240 {
                        then = price_levels(sim.world());
                    }
                }
                let yearly = |(now, then): (f64, f64)| 100.0 * (now / then).ln() / 20.0;
                let inflation = price_levels(sim.world())
                    .into_iter()
                    .zip(then)
                    .map(yearly)
                    .collect();
                let pegs = pegged(sim.world());
                End {
                    sim,
                    inflation,
                    pegs,
                }
            })
        });
        runs.map(|r| r.join().unwrap())
    })
}

fn pegged(w: &EconWorld) -> Vec<bool> {
    let banks = &w.monetary.as_ref().unwrap().banks;
    let pegged = |b: &CentralBank| !matches!(b.regime, Regime::Float(_));
    banks.iter().map(pegged).collect()
}

/// Output and workers of each country.
fn made_by(w: &EconWorld) -> Vec<[f64; 2]> {
    let mut of = vec![[0.0; 2]; w.inputs().n_countries()];
    for (e, &i) in w.inputs().enterprises.province.iter().enumerate() {
        let c = w.inputs().country_of(i as usize);
        let sums = &mut of[c];
        // a volume, chained while sectors grow apart (ADR 1301)
        let good = usize::from(w.inputs().enterprises.good[e]);
        let worth = w.sector_growth.as_ref().map_or(1.0, |x| x.worth(c, good));
        sums[0] += w.layout().a_va[e] * w.output[e] * worth;
        sums[1] += w.employment[e];
    }
    of
}

/// The mean log price of each traded good over the markets of country `c`.
fn goods_prices(w: &EconWorld, c: usize) -> Vec<f64> {
    let inp = w.inputs();
    let ng = inp.n_goods();
    let mut sums = vec![[0.0; 2]; inp.goods.traded];
    for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == c) {
        for (g, sum) in sums.iter_mut().enumerate() {
            if w.markets.active[i * ng + g] {
                *sum = [sum[0] + 1.0, sum[1] + w.markets.price[i * ng + g].ln()];
            }
        }
    }
    sums.iter().map(|[n, sum]| sum / n.max(1.0)).collect()
}

/// The part of what makers buy in the value of what they make, by country (RFC 0717).
fn bought_part(w: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let ng = inp.n_goods();
    let mut of = vec![[0.0; 2]; inp.n_countries()];
    for (e, &i) in inp.enterprises.province.iter().enumerate() {
        let i = i as usize;
        let coef = &w.layout().coef[e];
        let paid = |k: usize| coef[k] * w.price_index[i * ng + k];
        let bought: f64 = (0..ng).filter(|&k| coef[k] > 0.0).map(paid).sum();
        let sums = &mut of[inp.country_of(i)];
        sums[0] += bought * w.output[e];
        sums[1] += w.markets.price[i * ng + usize::from(inp.enterprises.good[e])] * w.output[e];
    }
    of.iter().map(|[bought, made]| bought / made).collect()
}

/// Poorer countries catch up in a world that grows (RFC 0691), beside one in which none does, over 50 years: every run
/// finishes, what each country with a hundredth of the world's output makes per worker moves by what it caught up, and
/// prices stay on their targets where a peg does not give way.
fn catching_up(seeds: &[u64], years: usize) {
    let Some((mut inputs, codes)) = with_banks() else {
        return;
    };
    if inputs.catch_up.is_none() {
        inputs.catch_up = Some(Arc::new(behind(&codes)));
    }
    let inputs = Arc::new(inputs);
    let mut missed = Vec::new();
    for &seed in seeds {
        let ends = side_by_side(&inputs, seed, years, &[], "section.catch_up");
        let [still, moved] = ends.each_ref().map(|e| made_by(e.sim.world()));
        let opening = pegged(world_of(&inputs, seed, true, EconParams::default()).world());
        let level = &ends[1].sim.world().catch_up.as_ref().unwrap().level;
        let world: f64 = still.iter().map(|s| s[0]).sum();
        for (c, code) in codes.iter().enumerate() {
            let made = |x: &[[f64; 2]]| (x[c][0] / x[c][1]).ln();
            let far = made(&moved) - made(&still) - level[c];
            let dearer = ends[1].inflation[c] - ends[0].inflation[c];
            let share = still[c][0] / world;
            eprintln!(
                "member {seed} {code} {:.1}% of output: caught up {:+.3}, made {far:+.3} more than that; prices {:+.2}% a year, {dearer:+.2} more than without",
                100.0 * share,
                level[c],
                ends[1].inflation[c]
            );
            // a currency whose peg gives way moves, and the country's prices with it (#1981)
            let steady = dearer.abs() < 0.3 || opening[c] && !ends.iter().all(|e| e.pegs[c]);
            if share > 0.01 && (far.abs() > 0.05 + 0.1 * level[c].abs() || !steady) {
                missed.push((seed, code.clone()));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
#[ignore = "report: two members, 50 years, minutes"]
fn half_a_century_of_catching_up() {
    catching_up(&[0, 1], 50);
}

/// Sectors grow at their own speeds in a world that grows (RFC 0693), beside one in which they grow alike, over 50 years, both with
/// [`LASTING`]: every run finishes, prices stay on the target of each currency that floats with a hundredth of the world's output, and work moves to services.
#[test]
#[ignore = "report: two members, 50 years, minutes"]
fn half_a_century_of_sectors_apart() {
    let Some((inputs, codes)) = with_banks() else {
        return;
    };
    let inputs = Arc::new(inputs);
    let mut missed = Vec::new();
    for seed in [0, 1] {
        let ends = side_by_side(&inputs, seed, 50, &LASTING, "section.sector_growth");
        let opening = pegged(world_of(&inputs, seed, true, EconParams::default()).world());
        let jobs = |w: &EconWorld| {
            let mut of = vec![[0.0; 3]; codes.len()];
            for (e, &i) in w.inputs().enterprises.province.iter().enumerate() {
                let good = usize::from(w.inputs().enterprises.good[e]);
                let category = w.inputs().goods.category[good];
                of[w.inputs().country_of(i as usize)][usize::from(category)] += w.employment[e];
            }
            of
        };
        let part = |of: [f64; 3]| of.map(|x| 100.0 * x / of.iter().sum::<f64>());
        let [still, moved] = ends.each_ref().map(|e| jobs(e.sim.world()));
        let made = ends.each_ref().map(|e| made_by(e.sim.world()));
        let world = made.each_ref().map(|m| m.iter().map(|x| x[0]).sum::<f64>());
        let all = [&still, &moved]
            .map(|of| part([0, 1, 2].map(|s| of.iter().map(|x| x[s]).sum::<f64>())));
        eprintln!(
            "member {seed}: jobs in food, goods and services {:.1?}% alike and {:.1?}% apart; the world makes {:+.3} more at the opening's prices",
            all[0],
            all[1],
            (world[1] / world[0]).ln()
        );
        if all[1][2] < all[0][2] + 5.0 {
            missed.push((seed, "services".to_owned()));
        }
        for (c, code) in codes.iter().enumerate() {
            let dearer = ends[1].inflation[c] - ends[0].inflation[c];
            let share = made[0][c][0] / world[0];
            if share <= 0.01 {
                continue;
            }
            eprintln!(
                "member {seed} {code} {:.1}% of output: jobs in food, goods and services {:.1?}% alike and {:.1?}% apart; made {:+.3} more; prices {dearer:+.2} a year more",
                100.0 * share,
                part(still[c]),
                part(moved[c]),
                (made[1][c][0] / made[0][c][0]).ln()
            );
        }
        // only a currency has a target for its prices: a country that shares or pegs one follows it
        let areas = &ends[0].sim.world().currencies.as_ref().unwrap().of_country;
        let output = |c: usize| made[0][c][0];
        for area in areas.iter().copied().collect::<BTreeSet<u32>>() {
            let own: Vec<usize> = (0..codes.len()).filter(|&c| areas[c] == area).collect();
            let size: f64 = own.iter().map(|&c| output(c)).sum();
            let largest = (own.iter().copied())
                .max_by(|&a, &b| output(a).total_cmp(&output(b)))
                .unwrap();
            if size <= 0.01 * world[0] || opening[largest] {
                continue;
            }
            let mean =
                |e: &End| own.iter().map(|&c| output(c) * e.inflation[c]).sum::<f64>() / size;
            let dearer = mean(&ends[1]) - mean(&ends[0]);
            eprintln!(
                "member {seed} currency of {}: prices {dearer:+.2} a year more",
                codes[largest]
            );
            if dearer.abs() >= 0.3 {
                missed.push((seed, codes[largest].clone()));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

/// The run to 2150 of P8's gate, with growth, countries that catch up, sectors that grow apart and fuel saved (RFCs 0681, 0691 and
/// 0693 to 0695), and lenders who pay for a peg's deficits (RFC 0704), since reserves that stay as they were in 2000 run out while an
/// economy grows: every member finishes, and over the last 50 years what the world makes per worker grows within 0.3 points of P323,
/// the United States' prices stay within 0.3 points a year of their target and those of the other large economies within 0.5, and
/// four in five of the world's workers or more have work. Prices look at warehouses (RFC 0716), whose stocks would otherwise run dry in
/// fast growers and fill up elsewhere: over those years the stock of each good in each large economy is between a half and one and a
/// half of its target. `SEEDS` names other members, with commas between them.
#[test]
#[ignore = "report: two members, 150 years, minutes"]
fn the_run_to_2150() {
    let Some((mut inputs, codes)) = with_banks() else {
        return;
    };
    if inputs.catch_up.is_none() {
        inputs.catch_up = Some(Arc::new(behind(&codes)));
    }
    let inputs = Arc::new(inputs);
    let large = ["USA", "DEU", "GBR", "JPN", "CHN", "ROW"];
    let at = large.map(|code| codes.iter().position(|c| c == code).unwrap());
    let seeds = std::env::var("SEEDS").unwrap_or("0,1".into());
    let seeds: Vec<u64> = seeds.split(',').map(|x| x.parse().unwrap()).collect();
    let runs: Vec<_> = std::thread::scope(|s| {
        let start = |&seed: &u64| {
            let inputs = &inputs;
            s.spawn(move || {
                let params = EconParams {
                    drift: false,
                    ..EconParams::default()
                };
                let mut sim = world_of(inputs, seed, true, params);
                sim.stop_snapshots();
                let grow = [
                    "section.catch_up",
                    "section.sector_growth",
                    "section.fuel_saving",
                    "section.lent_deficits",
                    "section.stocked_prices",
                ];
                for s in LASTING.into_iter().chain(grow) {
                    switch(sim.world_mut(), s, 1.0).unwrap();
                }
                let made = |w: &EconWorld| {
                    let of = made_by(w);
                    let sum = |k: usize| of.iter().map(|x| x[k]).sum::<f64>();
                    (sum(0) / sum(1)).ln()
                };
                let mut then = (0.0, Vec::new());
                // what each large economy has of each good over the last 50 years, and what it should have
                let traded = sim.world().inputs().goods.traded;
                let mut stocks = vec![[0.0; 2]; large.len() * traded];
                let mut parts = Vec::new();
                // the monthly changes of the log price of each good in each of them, summed over the first and the last 50 years:
                // how many, their sum and that of their squares
                let mut changes = vec![[[0.0; 3]; 2]; large.len() * traded];
                let mut was = Vec::new();
                for month in 1..=1800 {
                    (sim.step()).unwrap_or_else(|e| panic!("member {seed}, month {month}: {e}"));
                    if month == 1200 {
                        then = (made(sim.world()), price_levels(sim.world()));
                    }
                    let w = sim.world();
                    let prices = at.map(|c| goods_prices(w, c)).concat();
                    if (13..=600).contains(&month) || month > 1200 {
                        for (sums, (now, was)) in changes.iter_mut().zip(prices.iter().zip(&was)) {
                            let x: f64 = now - was;
                            let sum = &mut sums[usize::from(month > 1200)];
                            *sum = [sum[0] + 1.0, sum[1] + x, sum[2] + x * x];
                        }
                    }
                    was = prices;
                    if month == 12 || (month > 1200 && month % 12 == 0) {
                        parts.push(bought_part(w));
                    }
                    let ng = w.inputs().n_goods();
                    for i in (0..w.inputs().n_provinces()).filter(|_| month > 1200) {
                        let Some(c) = at.iter().position(|&c| c == w.inputs().country_of(i)) else {
                            continue;
                        };
                        for g in 0..traded {
                            let cell = i * ng + g;
                            let sum = &mut stocks[c * traded + g];
                            sum[0] += w.markets.inventory[cell];
                            sum[1] += w.trade().coverage[g] * w.markets.demand[cell];
                        }
                    }
                }
                let w = sim.world();
                let a_year = |now: f64, then: f64| 2.0 * (now - then);
                let now = price_levels(w);
                let inflation = (now.iter().zip(&then.1))
                    .map(|(p, q)| a_year(p.ln(), q.ln()))
                    .collect::<Vec<_>>();
                let work = w.employment.iter().sum::<f64>() / w.people.supply.iter().sum::<f64>();
                let stocks = stocks.iter().map(|[has, wants]| has / wants);
                // the first year's, and the mean of the last 50
                let parts = at.map(|c| {
                    let last: f64 = parts[1..].iter().map(|x| x[c]).sum();
                    [parts[0][c], last / (parts.len() - 1) as f64]
                });
                let spread =
                    |[n, sum, squares]: [f64; 3]| (squares / n - (sum / n).powi(2)).max(0.0).sqrt();
                (
                    a_year(made(w), then.0),
                    work,
                    inflation,
                    stocks.collect::<Vec<_>>(),
                    parts,
                    changes.iter().map(|c| c.map(spread)).collect::<Vec<_>>(),
                )
            })
        };
        // two at a time
        let pairs = seeds.chunks(2).map(|pair| {
            let runs: Vec<_> = pair.iter().map(start).collect();
            runs.into_iter()
                .map(|r| r.join().unwrap())
                .collect::<Vec<_>>()
        });
        pairs.flatten().collect()
    });
    let mut met = true;
    for (seed, (pace, work, inflation, stocks, parts, swings)) in seeds.iter().zip(&runs) {
        let of = |code: &str| inflation[codes.iter().position(|c| c == code).unwrap()];
        eprintln!(
            "member {seed}, 2100 to 2150: per worker {pace:.2}% a year, {:.1}% in work; prices beside their target, points a year: {}",
            100.0 * work,
            large.map(|c| format!("{c} {:+.2}", of(c))).join(", ")
        );
        let traded = stocks.len() / large.len();
        for (code, has) in large.iter().zip(stocks.chunks_exact(traded)) {
            let has: Vec<String> = has.iter().map(|x| format!("{x:.2}")).collect();
            eprintln!(
                "  {code}, stock of each good over its target: {}",
                has.join(" ")
            );
        }
        for (code, [open, last]) in large.iter().zip(parts) {
            eprintln!(
                "  {code}, what makers buy beside what they make: {open:.3} at the start, {last:.3} from 2100"
            );
        }
        for (code, of) in large.iter().zip(swings.chunks_exact(traded)) {
            let of: Vec<String> = (of.iter())
                .map(|[early, late]| format!("{:.2}>{:.2}", 100.0 * early, 100.0 * late))
                .collect();
            eprintln!(
                "  {code}, spread of the monthly change of each price, %, to 2050 and from 2100: {}",
                of.join(" ")
            );
        }
        met &= stocks.iter().all(|x| (0.5..=1.5).contains(x));
        met &= (swings.iter()).all(|[early, late]| *late <= (1.5 * early).max(0.01));
        met &= (pace - 100.0 * YEARLY).abs() < 0.3 && of("USA").abs() < 0.3 && *work > 0.8;
        met &= large.iter().all(|c| of(c).abs() < 0.5);
    }
    assert!(met);
}

/// With prices that look at warehouses (RFC 0716) half of what is added to the United States' stock of every traded good is gone within
/// the 24 months of the pre-registration, beside the same world without it.
#[test]
#[ignore = "report: four members twice, seven years"]
fn stock_added_to_warehouses_goes() {
    let Some((inputs, codes)) = with_banks() else {
        return;
    };
    let inputs = Arc::new(inputs);
    let usa = codes.iter().position(|c| c == "USA").unwrap();
    let mut met = true;
    for seed in 0..4 {
        let start = |more: bool| {
            let mut sim = world(&inputs, seed, false);
            switch(sim.world_mut(), "section.stocked_prices", 1.0).unwrap();
            let traded = sim.world().inputs().goods.traded;
            (0..84)
                .map(|month| {
                    let w = sim.world_mut();
                    let ng = w.inputs().n_goods();
                    let inp = w.inputs();
                    let home: Vec<usize> = (0..inp.n_provinces())
                        .filter(|&i| inp.country_of(i) == usa)
                        .collect();
                    for (&i, g) in (home.iter())
                        .flat_map(|i| (0..traded).map(move |g| (i, g)))
                        .filter(|_| more && month == 24)
                    {
                        let stock = 1.1 * w.markets.inventory[i * ng + g];
                        w.set_stock(i, g, stock);
                    }
                    sim.step()
                        .unwrap_or_else(|e| panic!("member {seed}, month {month}: {e}"));
                    let stock = |g: usize| -> f64 {
                        let has = &sim.world().markets.inventory;
                        home.iter().map(|&i| has[i * ng + g]).sum()
                    };
                    (0..traded).map(stock).collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        let [more, without] = std::thread::scope(|s| {
            [true, false]
                .map(|more| s.spawn(move || start(more)))
                .map(|r| r.join().unwrap())
        });
        let half: Vec<Option<usize>> = (0..more[0].len())
            .map(|g| {
                let gap = |m: usize| more[m][g] / without[m][g] - 1.0;
                (24..84).position(|m| gap(m) < 0.05)
            })
            .collect();
        eprintln!("member {seed}, months until half of the stock added is gone, by good: {half:?}");
        met &= half.iter().all(|h| h.is_some_and(|h| h <= 24));
    }
    assert!(met);
}

/// Every finished section, in an order in which each finds what it needs. Public budgets come last, sized on what is open by then.
const EVERY_PART: [&str; 39] = [
    "population",
    "skills",
    "sector_switching",
    "migration",
    "settlement",
    "monetary",
    "currencies",
    "fx",
    "capital",
    "investment_rule",
    "consumption",
    "banks",
    "housing",
    "payouts",
    "dear_money",
    "risk_appetite",
    "lending_limits",
    "entry_exit",
    "growth",
    "catch_up",
    "sector_growth",
    "fuel_saving",
    "moving_parity",
    "fading_transfers",
    "own_rates",
    "lent_deficits",
    "slow_farms",
    "slow_layoffs",
    "anchored_expectations",
    "pay_growth",
    "epidemics",
    "chokepoints",
    "state_cells",
    "local_refill",
    "full_cost",
    "contract_shares",
    "markdowns",
    "stocked_prices",
    "essentials",
];
/// The sections on public budgets, after [`EVERY_PART`].
const BUDGETS: [&str; 2] = ["fiscal", "energy_policy"];
/// What a run of every part leaves out, and why.
const LEFT_OUT: [(&str, &str); 12] = [
    (
        "input_choice",
        "waits for the stored results that it moves (#2086)",
    ),
    ("expected_wages", "waits for the P4 verdict (#2049)"),
    (
        "small_families",
        "waits for the full pack's births with it (#1920)",
    ),
    (
        "school_trend",
        "waits for its test on the full pack (#2224)",
    ),
    ("stock_credit", "waits for the limits of RFC 0724 (#1904)"),
    ("export_prices", "excludes suppliers that change slowly"),
    ("output_target", "waits for the speed of wages (P39, #1904)"),
    (
        "outside_option",
        "waits for the speed of wages (P39, #1907)",
    ),
    (
        "peg_spells",
        "waits for the speed of wages and of hiring (P39 and P41, #2018)",
    ),
    (
        "oil_market",
        "waits for fields that keep pace with what the world needs (#2031)",
    ),
    ("re_storage", "needs a pack calibrated under it"),
    ("iceberg_paths", "needs a pack calibrated under it"),
];

/// A new section joins the run of every part or is left out by name.
#[test]
fn every_part_is_named() {
    let switches = include_str!("../../../specs/SWITCHES.md");
    let known: BTreeSet<&str> = (switches.lines())
        .filter_map(|l| l.strip_prefix("| `section.")?.split('`').next())
        .collect();
    let left = LEFT_OUT.iter().map(|(name, _)| *name);
    let named: BTreeSet<&str> = EVERY_PART.into_iter().chain(BUDGETS).chain(left).collect();
    assert_eq!(known, named);
}

/// The fewest of the world's workers who may have work at the end of a year (RFC 0698).
const WORLD_AT_WORK: f64 = 0.90;
/// The same in any country: Greece in 2013, 27.5% without work.
const COUNTRY_AT_WORK: f64 = 0.725;
/// The most that prices of a large economy may miss their target in ten years, points a year: Japan from 1998 to 2012, -0.3 beside 2.
const TEN_YEAR_MISS: f64 = 2.3;
/// The most that the world may make less in a year than in the one before: 2020.
const WORST_YEAR: f64 = 0.031;
/// Output lost in a year for each of its people that disease kills in that year (Barro, Ursúa and Weng 2022, 1918 to 1920).
const LOST_WITH_THE_DEAD: f64 = 2.98;
/// The most that counts of a year's dead: the toll of 1918 to 1920, 2.1% of the people. The record holds nothing beyond it.
const DEAD_OF_1918: f64 = 0.021;

/// Every finished section on at once in two worlds, for 40 years or `YEARS`, within limits set before the first run (RFC 0698). `SEEDS`
/// names other seeds of chance to run each world with, with commas between them.
#[test]
fn every_part_together() {
    let Some((mut inputs, codes)) = with_banks() else {
        return;
    };
    if inputs.catch_up.is_none() && codes.iter().all(|c| BEHIND.iter().any(|(b, ..)| b == c)) {
        inputs.catch_up = Some(Arc::new(behind(&codes)));
    }
    let inputs = Arc::new(inputs);
    let years = std::env::var("YEARS").map_or(40, |y| y.parse().unwrap());
    let seeds = std::env::var("SEEDS").ok();
    let seeds: Option<Vec<u64>> = seeds.map(|s| s.split(',').map(|x| x.parse().unwrap()).collect());
    let missed = std::thread::scope(|s| {
        let runs = [0, 1].map(|member| {
            let (inputs, codes) = (&inputs, &codes);
            let seeds = seeds.clone().unwrap_or(vec![member]);
            s.spawn(move || {
                let start = every_part(inputs, member);
                let run = |&seed: &u64| together(&start, codes, member, seed, years);
                seeds.iter().flat_map(run).collect::<Vec<_>>()
            })
        });
        runs.map(|r| r.join().unwrap()).concat()
    });
    assert!(missed.is_empty(), "{missed:#?}");
}

/// The world of `member` with every part on.
fn every_part(inputs: &Arc<EconInputs>, member: u64) -> EconWorld {
    let params = EconParams {
        drift: false,
        ..EconParams::default()
    };
    let base = (params, policy_shock::trade_params(inputs));
    let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
    for name in EVERY_PART.into_iter().chain(BUDGETS) {
        match switch(sim.world_mut(), &format!("section.{name}"), 1.0) {
            Err(EditError::NoTable { table, .. }) => {
                eprintln!("member {member}: no {table}, so without {name}");
            }
            done => done.unwrap(),
        }
    }
    sim.world().clone()
}

/// The limits that a run of every part misses, with the chances of `seed`.
fn together(
    start: &EconWorld,
    codes: &[String],
    member: u64,
    seed: u64,
    years: usize,
) -> Vec<String> {
    let mut sim = Sim::new(start.clone(), schedule(), Seed(seed));
    sim.stop_snapshots();
    let large = ["USA", "DEU", "GBR", "JPN", "CHN", "ROW"];
    let large: Vec<usize> = (large.iter())
        .filter_map(|c| codes.iter().position(|x| x == c))
        .collect();
    let mut missed = Vec::new();
    let world_makes = |w: &EconWorld| made_by(w).iter().map(|x| x[0]).sum::<f64>();
    let mut made = 12.0 * world_makes(sim.world());
    let mut prices = vec![price_levels(sim.world())];
    for year in 1..=years {
        let (mut now, mut idle) = (0.0, 0.0);
        let told = sim.world().events().events().len();
        for month in 1..=12 {
            if let Err(e) = sim.step() {
                missed.push(format!(
                    "member {member}, seed {seed}, stops in year {year}, month {month}: {e}"
                ));
                return missed;
            }
            now += world_makes(sim.world());
            let w = sim.world();
            let jobs = made_by(w);
            let lost = w.epidemics.as_ref().map_or(0.0, |e| {
                (e.idle.iter().zip(&jobs))
                    .map(|(i, x)| i * x[1])
                    .sum::<f64>()
            });
            idle += lost / jobs.iter().map(|x| x[1]).sum::<f64>() / 12.0;
        }
        let w = sim.world();
        let of = made_by(w);
        let mut workers = vec![0.0; codes.len()];
        for (i, n) in w.people.supply.iter().enumerate() {
            workers[w.inputs().country_of(i)] += n;
        }
        let world = of.iter().map(|x| x[1]).sum::<f64>() / workers.iter().sum::<f64>();
        let (least, who) = (of.iter().zip(&workers).zip(codes))
            .map(|((x, n), code)| (x[1] / n, code))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        let grew = now / made - 1.0;
        let dead: f64 = (w.events().events()[told..].iter())
            .filter(|e| e.system == SystemId(226) && e.kind == DISEASE_DEATHS)
            .fold(0.0, |sum, e| sum + e.value / 1000.0);
        let worst = WORST_YEAR.max(LOST_WITH_THE_DEAD * dead.min(DEAD_OF_1918));
        made = now;
        prices.push(price_levels(w));
        let misses = year.checked_sub(10).map_or(Vec::new(), |then| {
            let a_year = |c: usize| 10.0 * (prices[year][c] / prices[then][c]).ln();
            large.iter().map(|&c| (a_year(c), &codes[c])).collect()
        });
        let line = format!(
            "member {member}, seed {seed}, year {year}: {:.1}% at work, least {:.1}% in {who}; the world makes {:+.1}%, {:.1}% of its hours lost to disease and {:.3}% of its people; a fall of {:.1}% allowed, of {:.1}% without disease; prices of ten years, points a year: {}",
            100.0 * world,
            100.0 * least,
            100.0 * grew,
            100.0 * idle,
            100.0 * dead,
            100.0 * worst,
            100.0 * WORST_YEAR,
            (misses
                .iter()
                .map(|(x, c)| format!("{c} {x:+.2}"))
                .collect::<Vec<_>>())
            .join(", ")
        );
        eprintln!("{line}");
        if world < WORLD_AT_WORK
            || least < COUNTRY_AT_WORK
            || grew < -worst
            || misses.iter().any(|(x, _)| x.abs() > TEN_YEAR_MISS)
        {
            missed.push(line);
        }
    }
    missed
}
