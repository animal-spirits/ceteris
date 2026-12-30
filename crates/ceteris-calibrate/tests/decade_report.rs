#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The decade after 2000 against the record: the first line of P8's gate (ADRs 1260 to 1262). Owner-side: `CETERIS_PACK` is a full
//! pack with `econ_emissions` and `econ_catch_up`, and `CETERIS_FILES` the folder of the downloaded files, of which it reads
//! PRIMAP-hist, the Penn World Table and the World Bank's parts of farms, industry and services in value added. One run serves all
//! three tests. Run with `--release -- --ignored --nocapture`.

#[path = "common/data.rs"]
mod data;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, SECTIONS};
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_pack::read::people::read_pwt;
use ceteris_pack::read::{ByYear, nearest_year, primap, wdi::read_wdi};
use ceteris_run::ensemble::register_priors;

/// What a run from 2000 to 2010 has grow, beside the money and capital of [`SECTIONS`].
const GROWING: [&str; 7] = [
    "section.population",
    "section.growth",
    "section.catch_up",
    "section.sector_growth",
    "section.fuel_saving",
    "section.moving_parity",
    "section.fading_transfers",
];

/// How far the world's total may be from the record's.
const WORLD: f64 = 0.10;

/// What each country came to in a year.
struct Year {
    /// CO2 of the oil, gas and coal burnt.
    burnt: Vec<f64>,
    /// Real value added.
    made: Vec<f64>,
    /// Value added at the prices of the time on farms, in industry and in services.
    parts: Vec<[f64; 3]>,
}

/// The first year and the last of the run from 2000 to 2010, and the countries' codes.
static DECADE: LazyLock<Option<(Vec<String>, [Year; 2])>> = LazyLock::new(|| {
    data::dir("CETERIS_FILES", "the downloaded files")?;
    let pack = data::dir("CETERIS_PACK", "a full pack with econ_emissions")?;
    let graph = Pack::load(&pack, &TransportParams::default()).unwrap();
    let inputs = Arc::new(EconInputs::from_pack(&graph, &pack).unwrap());
    assert!(inputs.emissions.is_some(), "a pack without econ_emissions");
    let codes = benchmark::codes(&pack).unwrap();
    let params = EconParams {
        drift: false,
        ..EconParams::default()
    };
    let base = (params, policy_shock::trade_params(&inputs));
    let mut sim = member_sim(&inputs, &base, &register_priors(), 0).unwrap();
    for s in SECTIONS.iter().chain(&GROWING) {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    let mut year = |months: usize| {
        let n = codes.len();
        let mut sum = Year {
            burnt: vec![0.0; n],
            made: vec![0.0; n],
            parts: vec![[0.0; 3]; n],
        };
        for _ in 0..months {
            sim.step().expect("invariants hold");
            add(sim.world(), &mut sum);
        }
        sum
    };
    let first = year(12);
    year(108);
    let last = year(12);
    Some((codes, [first, last]))
});

/// Adds the world's last month to `sum`.
fn add(w: &EconWorld, sum: &mut Year) {
    for (s, month) in sum.burnt.iter_mut().zip(w.emissions().unwrap()) {
        *s += month[0][0] + month[1][0];
    }
    let (inp, lay, ng) = (w.inputs(), w.layout(), w.inputs().n_goods());
    for (e, &i) in inp.enterprises.province.iter().enumerate() {
        let (i, good) = (i as usize, usize::from(inp.enterprises.good[e]));
        let c = inp.country_of(i);
        sum.made[c] += lay.a_va[e] * w.output[e];
        // the World Bank counts builders and power with industry
        let sector = match inp.goods.name[good].as_str() {
            "Agriculture" => 0,
            "Services" => 2,
            _ => 1,
        };
        let row = i * ng..(i + 1) * ng;
        let inputs: f64 = (lay.coef[e].iter().zip(&w.price_index[row]))
            .filter(|(a, _)| **a > 0.0)
            .map(|(a, p)| a * p)
            .sum();
        sum.parts[c][sector] += w.output[e] * (w.markets.price[i * ng + good] - inputs);
    }
}

/// The downloaded file `name`.
fn file(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("CETERIS_FILES").unwrap()).join(name)
}

/// The world's total of 2010 from what each country had in 2000, over the record's less 1, and by country how far the model, no
/// change and the trend of the 1990s are from the record: root mean squares of logs by what each had in 2000. `[1990, 2000, 2010]`
/// of the record by country; the large countries are printed, those with over `large` in 2000.
fn against(
    model: &[f64],
    record: &[Option<[f64; 3]>],
    codes: &[String],
    large: f64,
) -> (f64, [f64; 3]) {
    let percent = |log: f64| 100.0 * log.exp_m1();
    let (mut world, mut size, mut miss) = ([0.0; 2], 0.0, [0.0; 3]);
    for ((code, &grew), row) in codes.iter().zip(model).zip(record) {
        let Some([then, was, is]) = *row else {
            eprintln!("{code}: not in the record");
            continue;
        };
        let real = (is / was).ln();
        let guesses = [grew, 0.0, (was / then).ln()];
        for (m, guess) in miss.iter_mut().zip(guesses) {
            *m += was * (guess - real).powi(2);
        }
        size += was;
        world[0] += was * grew.exp();
        world[1] += is;
        if was > large {
            eprintln!(
                "{code}: model {:+.1}%, record {:+.1}%, trend {:+.1}%",
                percent(grew),
                percent(real),
                percent(guesses[2])
            );
        }
    }
    let miss = miss.map(|m| (m / size).sqrt());
    let off = world[0] / world[1] - 1.0;
    eprintln!(
        "world {:+.1}% off; miss by country {:.3}, no change {:.3}, trend {:.3}",
        100.0 * off,
        miss[0],
        miss[1],
        miss[2]
    );
    (off, miss)
}

/// The values of a series in 1990, 2000 and 2010, where it has all three above 0.
fn three(series: &ByYear) -> Option<[f64; 3]> {
    let at = [1990, 2000, 2010].map(|y| nearest_year(series, y, 2).unwrap_or(0.0));
    at.iter().all(|&x| x > 0.0).then_some(at)
}

/// CO2 from burnt fuel (ADR 1260), PRIMAP-hist: the world within 10%, and a smaller miss by country than two forecasts a person could
/// have made in 2000, that nothing changes and that the trend of the 1990s goes on.
#[test]
#[ignore = "owner-side: the full pack and the downloaded files, minutes"]
fn emissions_2000_2010_match_within_tolerance() {
    let Some((codes, [first, last])) = &*DECADE else {
        return;
    };
    let years =
        [1990, 2000, 2010].map(|y| primap::read(&file(primap::FILE), &["1.A"], y, y).unwrap());
    let record: Vec<_> = (codes.iter())
        .map(|code| {
            let key = (code.clone(), "1.A".to_owned());
            let at = years
                .each_ref()
                .map(|x| x.get(&key).map_or(0.0, |gases| gases[0]));
            at.iter().all(|&x| x > 0.0).then_some(at)
        })
        .collect();
    let (off, [model, still, trend]) = against(
        &growth(&first.burnt, &last.burnt),
        &record,
        codes,
        150_000.0,
    );
    assert!(off.abs() < WORLD, "the world is {off:+.3} off");
    assert!(model < still && model < trend);
}

fn growth(first: &[f64], last: &[f64]) -> Vec<f64> {
    first.iter().zip(last).map(|(a, b)| (b / a).ln()).collect()
}

/// Output and its parts (ADRs 1261 and 1262). Real output, Penn World Table: the world within 10%, and a smaller miss by country than if all
/// countries grew as the world did in the 1990s and than the trend of the 1990s. Farms, industry and services in value added, World
/// Bank: a smaller miss than if nothing changed and than the trend of the 1990s.
#[test]
#[ignore = "owner-side: the full pack and the downloaded files, minutes"]
fn growth_2000_2010_and_sector_shares_within_tolerance() {
    let Some((codes, [first, last])) = &*DECADE else {
        return;
    };
    let real = &read_pwt(&file("pwt110.xlsx"), 2005).unwrap().drift["rgdpna"];
    let record: Vec<_> = codes.iter().map(|c| real.get(c).and_then(three)).collect();
    let model = growth(&first.made, &last.made);
    let (off, [miss, _, trend]) = against(&model, &record, codes, 500_000.0);
    let known = || record.iter().flatten();
    let sum = |k: usize| known().map(|r| r[k]).sum::<f64>();
    let alike = (sum(1) / sum(0)).ln();
    let far = |r: &[f64; 3]| r[1] * ((r[2] / r[1]).ln() - alike).powi(2);
    let alike = (known().map(far).sum::<f64>() / sum(1)).sqrt();
    eprintln!("all as the world in the 1990s: miss by country {alike:.3}");

    let series = ["NV.AGR.TOTL.ZS", "NV.IND.TOTL.ZS", "NV.SRV.TOTL.ZS"]
        .map(|id| read_wdi(&file(&format!("wdi_{id}.zip"))).unwrap());
    let part = |year: &Year, c: usize| {
        let all: f64 = year.parts[c].iter().sum();
        year.parts[c].map(|x| 100.0 * x / all)
    };
    let (mut size, mut shares) = (0.0, [0.0; 3]);
    let mut world: BTreeMap<&str, [f64; 3]> = BTreeMap::new();
    for (c, code) in codes.iter().enumerate() {
        let of = series.each_ref().map(|s| s.get(code).and_then(three));
        let ([Some(farms), Some(industry), Some(services)], Some(row)) = (of, record[c]) else {
            continue;
        };
        let (was, is) = (part(first, c), part(last, c));
        size += row[1];
        for (s, [then, origin, record]) in [farms, industry, services].into_iter().enumerate() {
            for (m, guess) in (shares.iter_mut()).zip([is[s] - was[s], 0.0, origin - then]) {
                *m += row[1] * (guess - (record - origin)).powi(2) / 3.0;
            }
            for (name, x) in [("model", is[s] - was[s]), ("record", record - origin)] {
                world.entry(name).or_default()[s] += row[1] * x;
            }
        }
    }
    let shares = shares.map(|m| (m / size).sqrt());
    for (name, x) in &world {
        eprintln!(
            "farms, industry and services, {name}: {:+.1?} points",
            x.map(|x| x / size)
        );
    }
    eprintln!(
        "miss of the parts, points: {:.2}, no change {:.2}, trend {:.2}",
        shares[0], shares[1], shares[2]
    );
    assert!(off.abs() < WORLD, "the world is {off:+.3} off");
    assert!(miss < alike && miss < trend);
    assert!(shares[0] < shares[1] && shares[0] < shares[2]);
}
