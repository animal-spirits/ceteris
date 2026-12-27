//! #985: a run after border costs jump, with the sections of [`RESTING`] and without, reported month by month. Owner-side
//! on the full pack; it asserts nothing but the engine's invariants.

use ceteris_calibrate::{benchmark, shock};
use ceteris_core::ledger::AccountId;
use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, schedule};

/// What brings prices to rest: households that save, enterprises that make what they expect to sell (RFC 0621), and
/// markdowns on unsold stock (RFC 0592).
const RESTING: &str = "section.consumption,section.output_target,section.markdowns";

/// Months over which the gate reads the rest of prices (ADR 0090).
const WINDOW: usize = 50;

/// The largest move of prices over them, a log weighted by sales, that is rest: 0.1% a year (ADR 1131).
const REST: f64 = 0.0042;

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().map_or(default, |v| {
        v.parse().unwrap_or_else(|_| panic!("{name}={v}"))
    })
}

/// What the accounts hold above and below zero, money units.
fn balances(w: &EconWorld, accounts: &[AccountId]) -> [f64; 2] {
    let mut out = [0.0; 2];
    for &a in accounts {
        let x = w.ledger.money(a) as f64;
        out[usize::from(x < 0.0)] += x.abs();
    }
    out
}

/// World output at the prices of `base`.
fn output(w: &EconWorld, base: &[f64]) -> f64 {
    let (ent, ng) = (&w.inputs().enterprises, w.inputs().n_goods());
    (w.output.iter().enumerate())
        .map(|(e, y)| y * base[ent.province[e] as usize * ng + usize::from(ent.good[e])])
        .sum()
}

/// The five countries whose markets add most to that mean, each with its share of it.
fn movers(w: &EconWorld, then: &[f64], codes: &[String]) -> String {
    let (m, inp) = (&w.markets, w.inputs());
    let mut by_country = vec![0.0; inp.n_countries()];
    for x in (0..then.len()).filter(|&x| m.active[x]) {
        let c = inp.country_of(x / inp.n_goods());
        by_country[c] += libm::log(m.price[x] / then[x]).abs() * m.price[x] * m.supply[x];
    }
    leaders(&by_country, codes)
}

/// The five largest of `x` by country, each as a share of the sum.
fn leaders(x: &[f64], codes: &[String]) -> String {
    let mut order: Vec<usize> = (0..x.len()).collect();
    order.sort_by(|&a, &b| x[b].total_cmp(&x[a]));
    let sum = x.iter().sum::<f64>().max(f64::MIN_POSITIVE);
    (order.iter().take(5))
        .map(|&c| format!("{}:{:.2}", codes[c], x[c] / sum))
        .collect::<Vec<_>>()
        .join(" ")
}

/// How far prices moved from `then` to now, in logs: the mean over active markets weighted by the value supplied, the most, and
/// the part of the value in markets that moved by more than a hundredth.
fn moves(w: &EconWorld, then: &[f64]) -> [f64; 3] {
    let m = &w.markets;
    let (mut sum, mut value, mut most, mut restless) = (0.0, 0.0, 0.0_f64, 0.0);
    for x in (0..then.len()).filter(|&x| m.active[x]) {
        let (d, v) = (
            libm::log(m.price[x] / then[x]).abs(),
            m.price[x] * m.supply[x],
        );
        sum += d * v;
        value += v;
        most = most.max(d);
        restless += if d > 0.01 { v } else { 0.0 };
    }
    [sum / value, most, restless / value]
}

/// One run of `ticks` months, a line at each reported month: the world price index over its start, output over month 1,
/// households' money and debt and what enterprises owe over the starting money, the largest monthly step of prices over the last [`WINDOW`] months
/// (the mean of [`moves`] and the most), how far they moved from the first of those months to the last (the same two), the
/// part of sales in markets that moved by more than a hundredth, and the five countries whose households owe most, each with
/// its share of the world's debt. At the end, whether prices are at rest ([`REST`]) and which countries' prices move.
fn report(name: &str, w: EconWorld, codes: &[String], ticks: u32) {
    let (start, base) = (w.world_price_index(), w.markets.price.clone());
    let money = balances(&w, &w.layout().accounts.pop)[0];
    let mut sim = Sim::new(w, schedule(), SEED);
    let mut first = 0.0;
    let mut past = std::collections::VecDeque::from([(base.clone(), [0.0; 3])]);
    for t in 1..=ticks {
        if let Err(v) = sim.step() {
            println!("{name} {t} stopped: {v}");
            return;
        }
        let w = sim.world();
        let step = moves(w, &past[past.len() - 1].0);
        past.push_back((w.markets.price.clone(), step));
        if past.len() > WINDOW + 1 {
            past.pop_front();
        }
        if t == 1 {
            first = output(w, &base);
        }
        if ![1, 12, 24, 60, 120].contains(&t) && !t.is_multiple_of(100) && t != ticks {
            continue;
        }
        let [held, owed] = balances(w, &w.layout().accounts.pop);
        let [_, firms] = balances(w, &w.layout().accounts.enterprise);
        let largest = |k: usize| past.iter().skip(1).map(|(_, s)| s[k]).fold(0.0, f64::max);
        let (mean, most_moved, [moved, farthest, restless]) =
            (largest(0), largest(1), moves(w, &past[0].0));
        let inp = w.inputs();
        let mut debt = vec![0.0; inp.n_countries()];
        for (k, &a) in w.layout().accounts.pop.iter().enumerate() {
            let c = inp.country_of(inp.pops.province[k] as usize);
            debt[c] += (-w.ledger.money(a)).max(0) as f64;
        }
        println!(
            "{name} {t} index {:.4} output {:.4} money {:.3} debt {:.3} firms {:.3} step {mean:.1e} most {most_moved:.1e} moved {moved:.1e} farthest {farthest:.1e} restless {restless:.1e} debtors {}",
            w.world_price_index() / start,
            output(w, &base) / first,
            held / money,
            owed / money,
            firms / money,
            leaders(&debt, codes),
        );
    }
    let (w, then) = (sim.world(), &past[0].0);
    let [moved, farthest, restless] = moves(w, then);
    println!(
        "{name}: over the last {WINDOW} months prices moved by {:.2}% on average, {:.2}% a year, against at most {:.2}%: {}. The largest move of one price is {:.1}%, and {:.1}% of sales are in markets that moved by more than 1%. Of the average, {}",
        100.0 * moved,
        100.0 * moved * 12.0 / WINDOW as f64,
        100.0 * REST,
        if moved <= REST {
            "at rest"
        } else {
            "not at rest"
        },
        100.0 * (libm::exp(farthest) - 1.0),
        100.0 * restless,
        movers(w, then, codes),
    );
}

/// `BORDER` (10) times the border costs from month 0, `TICKS` (1,200) months, on the pack at `CETERIS_PACK`, without sections
/// and with those of `SECTIONS` ([`RESTING`]); both runs at once.
#[test]
#[ignore = "hours on the full pack; owner-side"]
fn prices_after_a_border_shock() {
    let pack = std::path::PathBuf::from(std::env::var("CETERIS_PACK").expect("a calibrated pack"));
    let codes = benchmark::codes(&pack).unwrap();
    let (border, ticks) = (env("BORDER", 10.0), env("TICKS", 1200));
    let shocks = shock::parse(
        &format!("border {border}\n"),
        &codes,
        benchmark::n_goods(&pack).unwrap(),
    )
    .unwrap();
    println!("border x{border}, {} countries", codes.len());
    let off = benchmark::world(&pack, &shocks, None).unwrap();
    let mut on = off.clone();
    for s in env("SECTIONS", RESTING.to_string()).split(',') {
        switch(&mut on, s, 1.0).unwrap();
    }
    std::thread::scope(|s| {
        let codes = &codes;
        s.spawn(|| report("off", off, codes, ticks));
        s.spawn(|| report("on", on, codes, ticks));
    });
}
