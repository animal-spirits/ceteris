//! #985: a run after border costs jump, with and without markdowns on unsold stock (RFC 0592),
//! reported month by month. Owner-side on the full pack; it asserts nothing but the engine's
//! invariants.

use ceteris_calibrate::{benchmark, shock};
use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, schedule};

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().map_or(default, |v| {
        v.parse().unwrap_or_else(|_| panic!("{name}={v}"))
    })
}

/// Households' balances above and below zero, money units.
fn households(w: &EconWorld) -> [f64; 2] {
    let mut out = [0.0; 2];
    for &a in &w.layout().accounts.pop {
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

/// One run of `ticks` months, a line at each reported month: the world price index over its start, output over month 1,
/// households' money and debt over the starting money, the largest price step of an active market over the last 50
/// months, and the five countries whose households owe most, each with its share of the world's debt.
fn report(name: &str, w: EconWorld, ticks: u32) {
    let (start, base) = (w.world_price_index(), w.markets.price.clone());
    let money = households(&w)[0];
    let mut sim = Sim::new(w, schedule(), SEED);
    let (mut first, mut last) = (0.0, base.clone());
    let mut steps = std::collections::VecDeque::new();
    for t in 1..=ticks {
        if let Err(v) = sim.step() {
            println!("{name} {t} stopped: {v}");
            return;
        }
        let w = sim.world();
        let step = (w.markets.price.iter().zip(&last).zip(&w.markets.active))
            .filter(|(_, on)| **on)
            .map(|((p, q), _)| libm::log(p / q).abs())
            .fold(0.0, f64::max);
        steps.push_back(step);
        if steps.len() > 50 {
            steps.pop_front();
        }
        last.copy_from_slice(&w.markets.price);
        if t == 1 {
            first = output(w, &base);
        }
        if ![1, 12, 24, 60, 120].contains(&t) && !t.is_multiple_of(100) && t != ticks {
            continue;
        }
        let [held, owed] = households(w);
        let inp = w.inputs();
        let mut by_country = vec![(0.0, 0); inp.n_countries()];
        for (k, &a) in w.layout().accounts.pop.iter().enumerate() {
            let c = inp.country_of(inp.pops.province[k] as usize);
            by_country[c].0 += (-w.ledger.money(a)).max(0) as f64;
            by_country[c].1 = c;
        }
        by_country.sort_by(|a, b| b.0.total_cmp(&a.0));
        let most: Vec<String> = (by_country.iter().take(5))
            .map(|(x, c)| format!("{c}:{:.2}", x / owed.max(1.0)))
            .collect();
        println!(
            "{name} {t} index {:.4} output {:.4} money {:.3} debt {:.3} step {:.1e} debtors {}",
            w.world_price_index() / start,
            output(w, &base) / first,
            held / money,
            owed / money,
            steps.iter().copied().fold(0.0, f64::max),
            most.join(" "),
        );
    }
}

/// `BORDER` (10) times the border costs from month 0, `TICKS` (1,200) months, on the pack at `CETERIS_PACK`; both
/// runs at once.
#[test]
#[ignore = "hours on the full pack; owner-side"]
fn border_shock_with_and_without_markdowns() {
    let pack = std::path::PathBuf::from(std::env::var("CETERIS_PACK").expect("a calibrated pack"));
    let codes = benchmark::codes(&pack).unwrap();
    let (border, ticks) = (env("BORDER", 10.0), env("TICKS", 1200));
    let shocks = shock::parse(
        &format!("border {border}\n"),
        &codes,
        benchmark::n_goods(&pack).unwrap(),
    )
    .unwrap();
    println!(
        "border x{border}, {} countries, columns by country number",
        codes.len()
    );
    let off = benchmark::world(&pack, &shocks, None).unwrap();
    let mut on = off.clone();
    switch(&mut on, "section.markdowns", 1.0).unwrap();
    std::thread::scope(|s| {
        s.spawn(|| report("off", off, ticks));
        s.spawn(|| report("on", on, ticks));
    });
}
