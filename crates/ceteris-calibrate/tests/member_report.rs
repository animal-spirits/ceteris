//! #1188: ensemble members whose gate run stops on an overflow, month by month, with parts of the
//! gate's model switched. Owner-side on the full pack; it asserts nothing but the engine's
//! invariants.

#[path = "common/data.rs"]
mod data;

use std::fmt::Write as _;
use std::sync::Arc;

use ceteris_calibrate::policy_shock::{self, BANKS, SECTIONS};
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::fx::nominal_output;
use ceteris_econ::monetary::Regime;
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// The three largest absolute steps from `last` to `now`, where both are positive.
fn steepest(last: &[f64], now: &[f64]) -> Vec<(usize, f64)> {
    let mut steps: Vec<(usize, f64)> = (last.iter().zip(now).enumerate())
        .filter(|(_, (a, b))| **a > 0.0 && **b > 0.0)
        .map(|(k, (a, b))| (k, libm::log(b / a)))
        .collect();
    steps.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    steps.truncate(3);
    steps
}

/// Money held and owed, pops and enterprises, over what they held at the start.
fn balances(w: &EconWorld) -> [f64; 2] {
    let accounts = &w.layout().accounts;
    let mut out = [0.0; 2];
    for &a in accounts.pop.iter().chain(&accounts.enterprise) {
        let x = w.ledger.money(a) as f64;
        out[usize::from(x < 0.0)] += x.abs();
    }
    out
}

/// One member's run of `ticks` months with `sections` on: a line each month from `from`.
fn report(
    name: &str,
    inputs: &Arc<EconInputs>,
    (member, sections): (u64, &[&str]),
    (from, ticks): (u32, u32),
) -> String {
    let base = (EconParams::default(), inputs.trade_params());
    let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
    for s in sections {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    let mut out = String::new();
    let start = sim.world().world_price_index();
    let money = balances(sim.world())[0];
    let ng = inputs.n_goods();
    let read = |w: &EconWorld| {
        let cur = w.currencies.as_ref();
        (
            w.markets.price.clone(),
            cur.map_or_else(Vec::new, |c| c.e.clone()),
            ceteris_econ::systems::price_levels(w),
        )
    };
    let mut last = read(sim.world());
    for t in 1..=ticks {
        if let Err(v) = sim.step() {
            writeln!(out, "{name} {t} stopped: {v}").unwrap();
            return out;
        }
        let now = read(sim.world());
        if t >= from || t.is_multiple_of(12) {
            let [held, owed] = balances(sim.world());
            let list = |x: Vec<(usize, f64)>, of: &dyn Fn(usize) -> String| {
                (x.iter().map(|(k, d)| format!("{}:{d:+.2}", of(*k))))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            writeln!(
                out,
                "{name} {t} index {:.3} money {:.2} debt {:.2} | markets {} | levels {} | currencies {}",
                sim.world().world_price_index() / start,
                held / money,
                owed / money,
                list(steepest(&last.0, &now.0), &|k| format!(
                    "c{}p{}g{}",
                    inputs.country_of(k / ng),
                    k / ng,
                    k % ng
                )),
                list(steepest(&last.2, &now.2), &|k| format!("c{k}")),
                list(steepest(&last.1, &now.1), &|k| format!("e{k}")),
            )
            .unwrap();
        }
        last = now;
    }
    out
}

/// Members `MEMBERS` (`1,27`) for `TICKS` (61) months: the gate's sections, its first six (without
/// `section.full_cost`), four and five, and
/// with markdowns, banks and both. Months from `FROM` (45), and each year's end before.
#[test]
#[ignore = "minutes on the full pack; owner-side (#1188)"]
fn members_that_stop_with_parts_switched() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let env = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
    let months = (
        env("FROM", "45").parse().unwrap(),
        env("TICKS", "61").parse().unwrap(),
    );
    let inputs = with_banks(&dir);
    let with = |more: &[&'static str]| [&SECTIONS[..], more].concat();
    let variants = [
        ("gate", with(&[])),
        ("cost blind", SECTIONS[..6].to_vec()),
        ("fixed", SECTIONS[..4].to_vec()),
        ("at once", SECTIONS[..5].to_vec()),
        ("markdowns", with(&["section.markdowns"])),
        ("banks", with(&["section.banks"])),
        ("both", with(&["section.markdowns", "section.banks"])),
    ];
    for member in env("MEMBERS", "1,27").split(',') {
        let member: u64 = member.trim().parse().unwrap();
        let texts: Vec<String> = std::thread::scope(|s| {
            let runs: Vec<_> = variants
                .iter()
                .map(|(name, sections)| {
                    let name = format!("m{member} {name}");
                    let inputs = &inputs;
                    s.spawn(move || report(&name, inputs, (member, sections), months))
                })
                .collect();
            runs.into_iter().map(|r| r.join().unwrap()).collect()
        });
        texts.iter().for_each(|t| print!("{t}"));
    }
}

/// Country `c` now: its price level, currency, rate and jobs over its labour force, then for each
/// of `provinces` its wage and jobs, and each enterprise's output and labour over the start's, the
/// labour it wants, its price over the start's, the inputs and the full cost of a unit over its
/// price, and orders over supply.
fn country_lines(w: &EconWorld, c: usize, provinces: &[usize], start: &[f64]) -> String {
    let inp = w.inputs();
    let (ent, ng) = (&inp.enterprises, inp.n_goods());
    let mut out = String::new();
    let costs = ceteris_econ::full_cost::unit_costs(w);
    let of = |i: usize| (0..inp.n_enterprises()).filter(move |&e| ent.province[e] as usize == i);
    let jobs = |i: usize| of(i).map(|e| w.employment[e]).sum::<f64>();
    let all: Vec<usize> = (0..inp.n_provinces())
        .filter(|&i| inp.country_of(i) == c)
        .collect();
    let supply: f64 = all.iter().map(|&i| w.people.supply[i]).sum();
    let level = ceteris_econ::systems::price_levels(w)[c];
    let e = (w.currencies.as_ref()).map_or(1.0, |k| k.e[k.of_country[c] as usize]);
    let rate = w.monetary.as_ref().map_or(0.0, |m| m.rates[c]);
    let work = all.iter().map(|&i| jobs(i)).sum::<f64>() / supply;
    let idle = all
        .iter()
        .filter(|&&i| jobs(i) < 0.1 * w.people.supply[i])
        .count();
    writeln!(
        out,
        "  level {level:.3} currency {e:.3} rate {rate:.3} jobs {work:.3}; {idle} of {} provinces under a tenth",
        all.len()
    )
    .unwrap();
    for &i in provinces {
        let share = jobs(i) / w.people.supply[i];
        writeln!(out, "    p{i} wage {:.4e} jobs {share:.3}", w.wage[i]).unwrap();
        for e in of(i) {
            let g = usize::from(ent.good[e]);
            let x = i * ng + g;
            let made = ent.a[e] * ent.va0[e] / ent.a_va[e];
            let coef = &w.layout().coef[e];
            let inputs: f64 = (0..ng)
                .filter(|&k| coef[k] > 0.0)
                .map(|k| coef[k] * w.price_index[i * ng + k])
                .sum();
            let price = w.markets.price[x];
            let wants = w.scratch.notional.get(e).copied().unwrap_or(f64::NAN);
            writeln!(
                out,
                "      g{g} output {:.3} labour {:.3} wanted {:.3} price {:.3e} inputs {:.3} cost {:.3} orders {:.3}",
                w.output[e] / made,
                w.employment[e] / ent.l0[e],
                wants / ent.l0[e],
                price / start[x],
                inputs / price,
                costs[e].1 / price,
                w.markets.demand[x] / w.markets.supply[x],
            )
            .unwrap();
        }
    }
    out
}

/// The pack's inputs, with the United States' banks of 2000 for every country where it has none.
fn with_banks(dir: &std::path::Path) -> Arc<EconInputs> {
    let graph = Pack::load(dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, dir).unwrap();
    if inputs.banks.is_none() {
        println!("no bank data in the pack: every country takes the United States' ratios of 2000");
        inputs.banks = Some(Arc::new(vec![
            Some(united_states_banks());
            inputs.n_countries()
        ]));
    }
    Arc::new(inputs)
}

/// The country with the highest price level; one without provinces has none.
fn highest(level: &[f64]) -> usize {
    (0..level.len())
        .filter(|&c| level[c].is_finite())
        .max_by(|&a, &b| level[a].total_cmp(&level[b]))
        .unwrap()
}

#[test]
fn a_country_without_a_price_level_is_not_the_highest() {
    assert_eq!(highest(&[1.0, f64::NAN, 3.0, 2.0]), 2);
}

/// Members `MEMBERS` (`3`) for `TICKS` (240) months in the configuration of the rate-shock score, with banks unless `BANKS` is
/// 0 and with the sections of `EXTRA` too: first the country whose prices end highest over the start's, then that country every
/// `STEP` (3) months from `FROM` (1), with its province of the steepest prices, its largest and its median by labour force. With
/// `COUNTRY` (`KOR,IRQ`) those countries in its place.
#[test]
#[ignore = "minutes on the full pack; owner-side (#1188)"]
fn the_country_whose_prices_run_away() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let env = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
    let number = |name: &str, default: &str| env(name, default).parse::<u32>().unwrap();
    let (ticks, step, from) = (
        number("TICKS", "240"),
        number("STEP", "3"),
        number("FROM", "1"),
    );
    let inputs = with_banks(&dir);
    let codes = ceteris_calibrate::benchmark::codes(&dir).unwrap();
    let base = (EconParams::default(), policy_shock::trade_params(&inputs));
    let ng = inputs.n_goods();
    let extra = env("EXTRA", "");
    let banks = number("BANKS", "1") == 1;
    let start = |member: u64| {
        let mut sim = member_sim(&inputs, &base, &register_priors(), member).unwrap();
        let more = extra.split(',').filter(|s| !s.is_empty());
        for s in (SECTIONS.into_iter())
            .chain(BANKS.into_iter().filter(|_| banks))
            .chain(more)
        {
            switch(sim.world_mut(), s, 1.0).unwrap();
        }
        sim
    };
    for member in env("MEMBERS", "3").split(',') {
        let member: u64 = member.trim().parse().unwrap();
        let mut sim = start(member);
        let first = sim.world().markets.price.clone();
        let opening = ceteris_econ::systems::price_levels(sim.world());
        let over = |w: &EconWorld| -> Vec<f64> {
            (ceteris_econ::systems::price_levels(w).iter().zip(&opening))
                .map(|(a, b)| a / b)
                .collect()
        };
        let (mut level, mut price) = (over(sim.world()), first.clone());
        let mut last = 0;
        while last < ticks {
            if let Err(v) = sim.step() {
                println!("m{member} stopped in month {}: {v}", last + 1);
                break;
            }
            last += 1;
            level = over(sim.world());
            price.clone_from(&sim.world().markets.price);
        }
        let named = env("COUNTRY", "");
        let mut followed: Vec<usize> = (named.split(',').filter(|s| !s.is_empty()))
            .map(|s| codes.iter().position(|x| x == s).expect("a country code"))
            .collect();
        if followed.is_empty() {
            followed.push(highest(&level));
        }
        let rise = |&i: &usize| {
            (i * ng..(i + 1) * ng)
                .filter(|&x| first[x] > 0.0)
                .map(|x| price[x] / first[x])
                .fold(0.0, f64::max)
        };
        let people = &sim.world().people.supply;
        let shown = followed.iter().map(|&c| {
            let mut own: Vec<usize> = (0..inputs.n_provinces())
                .filter(|&i| inputs.country_of(i) == c)
                .collect();
            let steepest = *(own.iter())
                .max_by(|&a, &b| rise(a).total_cmp(&rise(b)))
                .unwrap();
            own.sort_by(|&a, &b| people[a].total_cmp(&people[b]));
            let mut shown = vec![steepest, own[own.len() - 1], own[own.len() / 2]];
            shown.dedup();
            println!(
                "m{member}: {} (c{c}) at {:.3} after {last} months",
                codes[c], level[c]
            );
            (c, shown)
        });
        let shown: Vec<(usize, Vec<usize>)> = shown.collect();
        let mut sim = start(member);
        for t in 1..=last {
            sim.step().unwrap();
            if t >= from && (t.is_multiple_of(step) || t == last) {
                let levels = over(sim.world());
                let top = highest(&levels);
                println!(
                    "m{member} {t}: highest level {} {:.3}",
                    codes[top], levels[top]
                );
                for (c, shown) in &shown {
                    let lines = country_lines(sim.world(), *c, shown, &first);
                    print!("  {}{}", codes[*c], &lines[1..]);
                }
            }
        }
    }
}

/// The month in which each peg of 2000 falls, in members `MEMBERS` (`0,1,2,3`) over `TICKS` (240) months with banks and no shock,
/// and what is left of its reserves over a year's output at the end (RFC 0647).
#[test]
#[ignore = "minutes on the full pack; owner-side (#1894)"]
fn when_pegs_fall() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let ticks = std::env::var("TICKS").map_or(240, |t| t.parse::<u32>().unwrap());
    let members = std::env::var("MEMBERS").unwrap_or("0,1,2,3".into());
    let members: Vec<u64> = members.split(',').map(|m| m.parse().unwrap()).collect();
    let inputs = with_banks(&dir);
    let codes = ceteris_calibrate::benchmark::codes(&dir).unwrap();
    let base = (EconParams::default(), policy_shock::trade_params(&inputs));
    let pegs = |w: &EconWorld| -> Vec<usize> {
        let banks = &w.monetary.as_ref().unwrap().banks;
        (0..banks.len())
            .filter(|&c| matches!(banks[c].regime, Regime::HardPeg { .. }))
            .collect()
    };
    let run = &|member: u64| {
        let mut sim = member_sim(&inputs, &base, &register_priors(), member).unwrap();
        for s in SECTIONS.into_iter().chain(BANKS) {
            switch(sim.world_mut(), s, 1.0).unwrap();
        }
        let mut held = pegs(sim.world());
        let mut out = format!("m{member}: {} pegs; fallen:", held.len());
        for month in 1..=ticks {
            if let Err(v) = sim.step() {
                write!(out, " stopped in month {month}: {v}").unwrap();
                break;
            }
            let now = pegs(sim.world());
            for c in held.iter().filter(|c| !now.contains(c)) {
                write!(out, " {} {month}", codes[*c]).unwrap();
            }
            held = now;
        }
        let w = sim.world();
        let cur = w.currencies.as_ref().unwrap();
        let output = nominal_output(w);
        write!(out, "; reserves of the rest, % of a year's output:").unwrap();
        for c in held {
            let k = cur.of_country[c] as usize;
            let share = cur.reserves(&w.ledger, c) / (output[k] * cur.e[k]);
            write!(out, " {} {:.1}", codes[c], 100.0 * share).unwrap();
        }
        out
    };
    for few in members.chunks(4) {
        let texts: Vec<String> = std::thread::scope(|s| {
            let runs: Vec<_> = few.iter().map(|&m| s.spawn(move || run(m))).collect();
            runs.into_iter().map(|r| r.join().unwrap()).collect()
        });
        texts.iter().for_each(|t| println!("{t}"));
    }
}
