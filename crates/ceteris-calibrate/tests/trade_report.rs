//! What each country buys at home, and who gains from a tariff, printed for the record on the pack of `CETERIS_PACK` (#2042, #2213).
//! Reports only: nothing here passes or fails on a figure.

#[path = "common/data.rs"]
mod data;

use std::path::{Path, PathBuf};

use ceteris_calibrate::benchmark::{self, Outcome};
use ceteris_calibrate::{border, shock};

/// Long enough for the means of an outcome, on a world that opens at rest.
const AT_REST: u32 = 60;
/// The benchmark's own length.
const SETTLED: u32 = 1200;

fn pack() -> Option<PathBuf> {
    data::dir("CETERIS_PACK", "the calibrated pack")
}

/// Cell of `exporter`'s sales of good `g` to `importer` in the pair arrays of an outcome.
fn pair(o: &Outcome, exporter: usize, importer: usize, g: usize) -> usize {
    (exporter * o.income.len() + importer) * o.omega.width() + g
}

/// The share of each traded good that every country buys at home, in the model and in ICIO 2000, one line a country. The border fit asks
/// for the share of the whole world only, which says nothing of a small country's.
#[test]
#[ignore = "report only; under a minute on the CI pack in release"]
fn what_each_country_buys_at_home_is_reported() {
    let Some(pack) = pack() else { return };
    let codes = benchmark::codes(&pack).unwrap();
    let o = benchmark::run(&pack, &[], AT_REST, None).unwrap();
    let data = border::home_shares(&pack).unwrap();
    let world: f64 = o.income.iter().sum();
    eprintln!(
        "home,country,share of income,all goods model,all goods ICIO,then model and ICIO of each good"
    );
    for (c, code) in codes.iter().enumerate() {
        let Some(icio) = &data[c] else { continue };
        let all = |of: &dyn Fn(usize) -> (f64, f64)| {
            let (mut home, mut total) = (0.0, 0.0);
            for g in 0..o.traded {
                let (share, bought) = of(g);
                if bought > 0.0 && share.is_finite() {
                    home += share * bought;
                    total += bought;
                }
            }
            home / total
        };
        let goods: Vec<String> = (0..o.traded)
            .map(|g| format!("{:.3},{:.3}", o.home_share[c][g], icio[g].0))
            .collect();
        eprintln!(
            "home,{code},{:.5},{:.3},{:.3},{}",
            o.income[c] / world,
            all(&|g| (o.home_share[c][g], o.absorption[c][g])),
            all(&|g| icio[g]),
            goods.join(",")
        );
    }
}

/// Who gains from the tariffs between the United States and China in 2018, and whether the gains add up: what the world as a whole loses
/// has to be near the loss that the tariffs make, and what a country gains near what its exports gain on its imports (RFC 0372, D1).
#[test]
#[ignore = "report only; about 9 minutes on the CI pack in release"]
fn who_gains_from_the_tariffs_of_2018_is_reported() {
    let Some(pack) = pack() else { return };
    let codes = benchmark::codes(&pack).unwrap();
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/benchmark/us-china-2018.shocks");
    let text = std::fs::read_to_string(file).unwrap();
    let shocks = shock::parse(&text, &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    let (before, after) = std::thread::scope(|s| {
        let run = |shocks| benchmark::run(&pack, shocks, SETTLED, None).unwrap();
        let before = s.spawn(move || run(&[]));
        let after = run(&shocks);
        (before.join().unwrap(), after)
    });
    let welfare = benchmark::welfare(&before, &after);
    let world: f64 = before.income.iter().sum();
    let (n, goods) = (codes.len(), 0..before.traded);
    let price = |o: &Outcome, k: usize| o.pair_value[k] / o.pair_units[k];
    // the units that no longer cross, at the old price, times the mean of the two tariffs
    let mut lost = 0.0;
    for k in 0..before.pair_value.len() {
        if before.pair_units[k] > 0.0 {
            let tariff = 0.5 * (before.pair_tariff[k] + after.pair_tariff[k]);
            lost += tariff * price(&before, k) * (after.pair_units[k] - before.pair_units[k]);
        }
    }
    let sum: f64 = (0..n).map(|c| before.income[c] * welfare[c]).sum();
    eprintln!(
        "gains,world,{:e},tariffs alone,{:e}",
        sum / world,
        lost / world
    );
    eprintln!("gains,country,share of income,imports,exports,welfare,terms of trade");
    for (c, code) in codes.iter().enumerate() {
        let (mut bought, mut sold, mut terms) = (0.0, 0.0, 0.0);
        for other in (0..n).filter(|&o| o != c) {
            for g in goods.clone() {
                for (k, way) in [
                    (pair(&before, c, other, g), 1.0),
                    (pair(&before, other, c, g), -1.0),
                ] {
                    let value = before.pair_value[k];
                    *(if way > 0.0 { &mut sold } else { &mut bought }) += value;
                    if before.pair_units[k] > 0.0 && after.pair_units[k] > 0.0 {
                        terms += way * value * libm::log(price(&after, k) / price(&before, k));
                    }
                }
            }
        }
        let of = |x: f64| x / before.income[c];
        eprintln!(
            "gains,{code},{:.5},{:.4},{:.4},{:e},{:e}",
            before.income[c] / world,
            of(bought),
            of(sold),
            welfare[c],
            of(terms)
        );
    }
}
