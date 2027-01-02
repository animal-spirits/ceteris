//! #1904: border costs that rise for good in a run with currencies, central banks and banks, the configuration of the rate-shock
//! gate. The border test of the P5a gate (`border_report`) has none of them.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::policy_shock::{self, Gate};
use ceteris_calibrate::{benchmark, shock};
use ceteris_core::sim::Sim;
use ceteris_econ::edit::apply_edit;
use ceteris_econ::redenominate::ZEROS;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, price_levels, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_trade::params::TradeParams;

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().map_or(default, |v| {
        v.parse().unwrap_or_else(|_| panic!("{name}={v}"))
    })
}

/// The pack at `CETERIS_PACK` with every border cost `factor` times its own, at the start of a run in the gate's sections and
/// `extra`, and its countries' codes. Every country has the United States' bank ratios where the pack has none.
fn world(factor: f64, extra: &[&str], critical_inputs: bool) -> Option<(EconWorld, Vec<String>)> {
    let dir = data::dir("CETERIS_PACK", "a calibrated pack")?;
    let codes = benchmark::codes(&dir).unwrap();
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        let banks = ceteris_econ::fixture::united_states_banks();
        inputs.banks = Some(Arc::new(vec![Some(banks); inputs.n_countries()]));
    }
    let goods = benchmark::n_goods(&dir).unwrap();
    let shocks = shock::parse(&format!("border {factor}\n"), &codes, goods).unwrap();
    let trade = inputs.trade_params();
    shock::apply(&mut inputs, &shocks, &trade);
    let trade = shock::trade_params(&inputs, policy_shock::trade_params(&inputs));
    let params = EconParams {
        critical_inputs,
        ..EconParams::default()
    };
    let mut w = EconWorld::new(Arc::new(inputs), params, trade);
    for e in &policy_shock::logs(0, Gate::P5b, extra).0 {
        apply_edit(&mut w, e).unwrap();
    }
    Some((w, codes))
}

/// Each country's output at base prices.
fn output(w: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let mut out = vec![0.0; inp.n_countries()];
    for (e, y) in w.output.iter().enumerate() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        out[c] += inp.enterprises.a_va[e] * y;
    }
    out
}

/// One country in one year: its price level over the start's, its output over the first month's, and its people at work over the
/// start's.
struct Year {
    prices: f64,
    output: f64,
    at_work: f64,
}

/// Each country's labour at work.
fn at_work(w: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let mut out = vec![0.0; inp.n_countries()];
    for (e, l) in w.employment.iter().enumerate() {
        out[inp.country_of(inp.enterprises.province[e] as usize)] += l;
    }
    out
}

/// What one unit of country `c`'s money at the start is in today's.
fn unit(w: &EconWorld, c: usize) -> f64 {
    w.currencies.as_ref().map_or(1.0, |cur| cur.unit[c])
}

/// `years` years of `w`, `each` reading a year, the world's output over the first month's and the countries.
fn run(w: EconWorld, years: u32, mut each: impl FnMut(u32, f64, &[Year])) -> Result<(), String> {
    let (start, hired) = (price_levels(&w), at_work(&w));
    let mut sim = Sim::new(w, schedule(), SEED);
    let mut first = Vec::new();
    for month in 1..=12 * years {
        sim.step().map_err(|v| format!("month {month}: {v}"))?;
        if month == 1 {
            first = output(sim.world());
        }
        if month % 12 == 0 {
            let (prices, made) = (price_levels(sim.world()), output(sim.world()));
            let work = at_work(sim.world());
            let countries: Vec<Year> = (0..start.len())
                .map(|c| Year {
                    prices: prices[c] / unit(sim.world(), c) / start[c],
                    output: made[c] / first[c],
                    at_work: work[c] / hired[c],
                })
                .collect();
            let world = made.iter().sum::<f64>() / first.iter().sum::<f64>();
            each(month / 12, world, &countries);
        }
    }
    Ok(())
}

/// Borders a quarter dearer: ten years run through, and no country's prices double.
#[test]
fn prices_hold_when_borders_get_a_quarter_dearer() {
    let Some((w, codes)) = world(1.25, &[], false) else {
        return;
    };
    run(w, 10, |year, _, countries| {
        for (x, code) in countries.iter().zip(&codes) {
            assert!(x.prices < 2.0, "{code}, year {year}: {}", x.prices);
        }
    })
    .unwrap();
}

/// RFC 0724: with borders twice as dear and no section but the defaults, goods that lie in the warehouse no longer put the countries
/// hit hardest into debt. After eight years the world makes at least 0.97 of what it did, where it made 0.91 without the section.
#[test]
fn unsold_goods_do_not_ruin_a_country() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let codes = benchmark::codes(&dir).unwrap();
    let goods = benchmark::n_goods(&dir).unwrap();
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    let trade = inputs.trade_params();
    shock::apply(
        &mut inputs,
        &shock::parse("border 2\n", &codes, goods).unwrap(),
        &trade,
    );
    let trade = TradeParams {
        anchor: None,
        ..shock::trade_params(&inputs, trade)
    };
    let params = EconParams {
        drift: false,
        ..EconParams::default()
    };
    let mut w = EconWorld::new(Arc::new(inputs), params, trade);
    switch(&mut w, "section.consumption", 1.0).unwrap();
    switch(&mut w, "section.stock_credit", 1.0).unwrap();
    let base = w.markets.price.clone();
    let made = |w: &EconWorld| -> f64 {
        (w.markets.supply.iter().zip(&base))
            .map(|(q, p)| q * p)
            .sum()
    };
    let start = made(&w);
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(96).unwrap();
    let left = made(sim.world()) / start;
    println!("borders twice as dear, 96 months: world output {left:.3}");
    assert!(left > 0.97, "{left}");
}

/// RFC 0724: a calm year makes the same of every good with `section.stock_credit`, since no stock goes beyond the usual one.
#[test]
fn a_calm_year_owes_nothing() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let made = |on: f64| {
        let mut w = benchmark::world(&dir, &[], None).unwrap();
        switch(&mut w, "section.consumption", 1.0).unwrap();
        switch(&mut w, "section.stock_credit", on).unwrap();
        let mut sim = Sim::new(w, schedule(), SEED);
        sim.run_until(12).unwrap();
        sim.world().markets.supply.clone()
    };
    let far = (made(1.0).iter().zip(made(0.0)))
        .filter(|(_, b)| *b > 0.0)
        .map(|(a, b)| (a / b - 1.0).abs())
        .fold(0.0, f64::max);
    println!("a calm year, farthest market: {far:.1e}");
    assert!(far < 1e-6, "{far}");
}

/// `YEARS` (20) years with borders `BORDER` (2) times dearer, with the sections of `EXTRA` beside the gate's and critical inputs
/// alone in fixed proportions where `CRITICAL` is 1: world output, and the countries with the highest prices, the lowest output and the fewest people at work.
#[test]
#[ignore = "a report"]
fn borders_get_much_dearer() {
    let extra: String = env("EXTRA", String::new());
    let extra: Vec<&str> = extra.split(',').filter(|s| !s.is_empty()).collect();
    let Some((w, codes)) = world(env("BORDER", 2.0), &extra, env("CRITICAL", 0) == 1) else {
        return;
    };
    let first_four = |mut of: Vec<(f64, &String)>, down: f64| -> String {
        of.sort_by(|a, b| (down * a.0).total_cmp(&(down * b.0)));
        (of.iter().take(4))
            .map(|(x, code)| format!("{code} {x:.2}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let end = run(w, env("YEARS", 20), |year, world, countries| {
        let of = |f: &dyn Fn(&Year) -> f64| countries.iter().map(f).zip(&codes).collect();
        println!(
            "year {year}: world output {world:.3}; highest prices {}; lowest output {}; fewest at work {}",
            first_four(of(&|x| x.prices), -1.0),
            first_four(of(&|x| x.output), 1.0),
            first_four(of(&|x| x.at_work), 1.0),
        );
    });
    if let Err(stop) = end {
        println!("stopped in {stop}");
    }
}

/// RFC 0686: with borders ten times dearer prices run away, and no payment outgrows the ledger in the ten years that follow, since the
/// currencies drop zeros. Without that the run stopped in its fourth year.
#[test]
fn money_fits_the_ledger_when_borders_get_much_dearer() {
    let Some((w, _)) = world(10.0, &[], false) else {
        return;
    };
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(120).unwrap();
    assert!(sim.world().first_to_drop_zeros().is_some());
}

/// RFC 0686: a currency that drops zeros a year into a run changes nothing real in the two years that follow, with every section of the
/// gate on. In the new unit its prices are a thousandth, and its rate a thousand times the old one.
#[test]
fn dropping_zeros_changes_nothing_real() {
    let Some((w, codes)) = world(1.1, &[], false) else {
        return;
    };
    let mut year = Sim::new(w, schedule(), SEED);
    year.run_until(12).unwrap();
    let start = || Sim::new(year.world().clone(), schedule(), SEED);
    let (mut old, mut new) = (start(), start());
    let sweden = codes.iter().position(|c| c == "SWE").unwrap();
    let area = new.world().currencies.as_ref().unwrap().of_country[sweden] as usize;
    new.world_mut().redenominate(area, ZEROS);
    let near = |x: f64, y: f64| (x / y - 1.0).abs() < 1e-4;
    for month in 1..=24 {
        old.step().unwrap();
        new.step().unwrap();
        let (a, b) = (old.world(), new.world());
        for ((x, y), code) in output(a).iter().zip(output(b)).zip(&codes) {
            assert!(near(*x, y), "{code}'s output in month {month}: {x}, {y}");
        }
        let (x, y) = (price_levels(a)[sweden], price_levels(b)[sweden]);
        assert!(near(x, ZEROS * y), "prices in month {month}: {x}, {y}");
        let rate = |w: &EconWorld| w.currencies.as_ref().unwrap().e[area];
        let (x, y) = (rate(a), rate(b));
        assert!(near(ZEROS * x, y), "the rate in month {month}: {x}, {y}");
    }
}
