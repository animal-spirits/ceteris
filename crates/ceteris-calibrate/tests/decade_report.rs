#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The decade after 2000 against the record: the first line of P8's gate (ADRs 1260 to 1262). Owner-side: `CETERIS_PACK` is a full
//! pack with `econ_emissions` and `econ_catch_up`, and `CETERIS_FILES` the folder of the downloaded files, of which it reads
//! PRIMAP-hist, the Penn World Table and the World Bank's parts of farms, industry and services in value added. Two runs serve all
//! three tests: the gate reads the one that knows nothing of the years after 2000. Run with `--release -- --ignored --nocapture`.

#[path = "common/data.rs"]
mod data;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, SECTIONS};
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::fuel_saving::SAVED;
use ceteris_econ::growth::YEARLY;
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_pack::read::people::read_pwt;
use ceteris_pack::read::{ByYear, nearest_year, primap, wdi::read_wdi};

/// What a run from 2000 to 2010 has grow, beside the money and capital of [`SECTIONS`] and the growth and saved fuel of [`Known`].
const GROWING: [&str; 3] = [
    "section.population",
    "section.catch_up",
    "section.sector_growth",
];

/// What only a run with the model's own numbers has: their half-lives come from years after 2000.
const LATER: [&str; 2] = ["section.moving_parity", "section.fading_transfers"];

/// Growth of output per person a year in the United States from 1870 to 1994, all that a forecaster of 2000 had for the growth that
/// all countries share (Jones 2005, from Maddison 1995).
const GROWTH_BY_2000: f64 = 0.018;

/// The numbers of a run that later years could have shaped.
struct Known {
    growth: f64,
    saved: f64,
    later: bool,
}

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

/// The first year and the last of a run from 2000 to 2010.
type Ends = [Year; 2];

/// The countries' codes, the run that the gate reads, in which every number of [`Known`] comes from years up to 2000, and beside it one
/// with the model's own.
static DECADE: LazyLock<Option<(Vec<String>, [Ends; 2])>> = LazyLock::new(|| {
    data::dir("CETERIS_FILES", "the downloaded files")?;
    let pack = data::dir("CETERIS_PACK", "a full pack with econ_emissions")?;
    let graph = Pack::load(&pack, &TransportParams::default()).unwrap();
    let inputs = Arc::new(EconInputs::from_pack(&graph, &pack).unwrap());
    assert!(inputs.emissions.is_some(), "a pack without econ_emissions");
    let by_2000 = Known {
        growth: GROWTH_BY_2000,
        saved: saved_by_2000(),
        later: false,
    };
    let own = Known {
        growth: YEARLY,
        saved: SAVED,
        later: true,
    };
    // one after the other: the first finds the parameters' stable gains for both
    let ends = [by_2000, own].map(|known| run(&inputs, &known));
    Some((benchmark::codes(&pack).unwrap(), ends))
});

fn run(inputs: &Arc<EconInputs>, known: &Known) -> Ends {
    let params = EconParams {
        drift: false,
        ..EconParams::default()
    };
    let base = (params, policy_shock::trade_params(inputs));
    let mut sim = member_sim(inputs, &base, &[], 0).unwrap();
    let w = sim.world_mut();
    for s in SECTIONS.iter().chain(&GROWING) {
        switch(w, s, 1.0).unwrap();
    }
    w.open_growth(known.growth);
    assert!(w.open_fuel_saving(known.saved), "a pack without fuels");
    for s in LATER.iter().filter(|_| known.later) {
        switch(w, s, 1.0).unwrap();
    }
    let mut year = |months: usize| {
        let n = inputs.n_countries();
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
    [first, year(12)]
}

/// The part of growth per person that fuel use did not follow from 1970 to 2000: 1 less the slope of the growth of CO2 from burnt fuel
/// per person on that of output per person, least squares with a constant over all economies that both records have.
fn saved_by_2000() -> f64 {
    let pwt = read_pwt(&file("pwt110.xlsx"), 2000).unwrap();
    let burnt = [1970, 2000].map(|y| primap::read(&file(primap::FILE), &["1.A"], y, y).unwrap());
    let points: Vec<[f64; 2]> = (pwt.drift["rgdpna"].iter())
        .filter_map(|(code, made)| {
            let key = (code.clone(), "1.A".to_owned());
            let people = pwt.population.get(code)?;
            let per_head = |i: usize, y: i64| {
                let (n, co2) = (*people.get(&y)?, burnt[i].get(&key)?[0]);
                let made = *made.get(&y)?;
                (n > 0.0 && co2 > 0.0 && made > 0.0).then(|| [(made / n).ln(), (co2 / n).ln()])
            };
            let (then, now) = (per_head(0, 1970)?, per_head(1, 2000)?);
            Some([now[0] - then[0], now[1] - then[1]])
        })
        .collect();
    let n = points.len() as f64;
    let mean = [0, 1].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / n);
    let sum = |a: usize, b: usize| -> f64 {
        points
            .iter()
            .map(|p| (p[a] - mean[a]) * (p[b] - mean[b]))
            .sum()
    };
    let slope = sum(0, 1) / sum(0, 0);
    let left = sum(1, 1) - slope * sum(0, 1);
    eprintln!(
        "CO2 per person on output per person, 1970 to 2000, {n} economies: {slope:.3} (standard error {:.3}), {:+.4} a year beside it; saved {:.3}, the model's own {SAVED}",
        (left / (n - 2.0) / sum(0, 0)).sqrt(),
        (mean[1] - slope * mean[0]) / 30.0,
        1.0 - slope
    );
    (1.0 - slope).clamp(0.0, 1.0)
}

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

/// The values of a series in 1990, 2000 and 2010, where it has all three above 0, or in a year up to two away. For 2000 no later year
/// counts, for the trend of the 1990s starts from it.
fn three(series: &ByYear) -> Option<[f64; 3]> {
    let by_2000 = series.range(1998..=2000).next_back().map(|(_, &x)| x);
    let near = |y| nearest_year(series, y, 2);
    let at = [near(1990), by_2000, near(2010)].map(|x| x.unwrap_or(0.0));
    at.iter().all(|&x| x > 0.0).then_some(at)
}

/// CO2 from burnt fuel (ADR 1260), PRIMAP-hist: the world within 10%, and a smaller miss by country than two forecasts a person could
/// have made in 2000, that nothing changes and that the trend of the 1990s goes on.
#[test]
#[ignore = "owner-side: the full pack and the downloaded files, minutes"]
fn emissions_2000_2010_match_within_tolerance() {
    let Some((codes, runs)) = &*DECADE else {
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
    judge(runs, |[first, last]| {
        let model = growth(&first.burnt, &last.burnt);
        let (off, [miss, still, trend]) = against(&model, &record, codes, 150_000.0);
        off.abs() < WORLD && miss < still && miss < trend
    });
}

/// Prints both runs beside the record and says of each whether it is within the limits. The gate reads the first.
fn judge(runs: &[Ends; 2], within: impl Fn(&Ends) -> bool) {
    let names = [
        "with what was known in 2000",
        "with the model's own numbers",
    ];
    let met = [0, 1].map(|k| {
        eprintln!("{}:", names[k]);
        let met = within(&runs[k]);
        eprintln!("{}: {}", names[k], if met { "within" } else { "outside" });
        met
    });
    assert!(
        met[0],
        "outside the limits; with the model's own numbers {}",
        met[1]
    );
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
    let Some((codes, runs)) = &*DECADE else {
        return;
    };
    let real = &read_pwt(&file("pwt110.xlsx"), 2005).unwrap().drift["rgdpna"];
    let record: Vec<_> = codes.iter().map(|c| real.get(c).and_then(three)).collect();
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
    judge(runs, |[first, last]| {
        let model = growth(&first.made, &last.made);
        let (off, [miss, _, trend]) = against(&model, &record, codes, 500_000.0);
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
        off.abs() < WORLD && miss < alike.min(trend) && shares[0] < shares[1].min(shares[2])
    });
}
