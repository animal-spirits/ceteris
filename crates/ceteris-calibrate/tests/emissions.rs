//! Emissions on the CI pack (RFC 0680). It has no `econ_emissions` yet, so every source of every country gets 12 gigagrams a
//! year here: a month at the origin's activity emits one, whatever the country. The test against the record needs the full pack
//! (`CETERIS_PACK`) and PRIMAP-hist's file (`CETERIS_PRIMAP`), on the owner's machine.

use std::path::PathBuf;
use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, SECTIONS};
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::emissions::{BySource, N_SOURCES};
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::schedule;
use ceteris_econ::world::EconWorld;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_pack::read::primap;
use ceteris_run::ensemble::register_priors;

#[path = "common/data.rs"]
mod data;

/// Over the first year each country's sources stay near what they emitted at the origin.
#[test]
fn the_first_year_emits_what_the_origin_did() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let plain = benchmark::world(&pack, &[], None).unwrap();
    let mut inputs = plain.inputs().clone();
    let nc = inputs.n_countries();
    inputs.emissions = Some(Arc::new(vec![[[12.0; 3]; N_SOURCES]; nc]));
    let with = EconWorld::new(
        Arc::new(inputs),
        plain.params().clone(),
        plain.trade().clone(),
    );
    let mut year = vec![BySource::default(); nc];
    let (mut a, mut b) = (
        Sim::new(plain, schedule(), Seed(1)),
        Sim::new(with, schedule(), Seed(1)),
    );
    for _ in 0..12 {
        a.step().expect("invariants hold");
        b.step().expect("invariants hold");
        for (sum, month) in year.iter_mut().zip(b.world().emissions().unwrap()) {
            for (s, gases) in month.iter().enumerate() {
                sum[s][0] += gases[0] / 12.0;
            }
        }
    }
    assert_eq!(a.world().digest(), b.world().digest());
    for s in 0..N_SOURCES {
        let mut of: Vec<f64> = year.iter().map(|c| c[s][0]).collect();
        of.sort_by(f64::total_cmp);
        let median = of[nc / 2];
        eprintln!(
            "source {s}: median {median:.3}, {:.3} to {:.3}",
            of[0],
            of[nc - 1]
        );
        assert!((median - 1.0).abs() < 0.1, "source {s}: median {median}");
        assert!(
            of[0] > 0.7 && of[nc - 1] < 1.3,
            "source {s}: {} to {}",
            of[0],
            of[nc - 1]
        );
    }
}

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

/// CO2 from burnt fuel in 2010 against PRIMAP-hist (P8's gate, RFC 0695), from what each country burnt in 2000: the world's total is
/// within 10%, and the countries' miss is smaller than that of two forecasts a person could have made in 2000, that nothing changes
/// and that the trend of the 1990s goes on. A miss is the root mean square of the logs, by what a country burnt in 2000.
#[test]
#[ignore = "owner-side: the full pack and PRIMAP-hist, minutes"]
fn emissions_2000_2010_match_within_tolerance() {
    let Some(pack) = data::dir("CETERIS_PACK", "a full pack with econ_emissions") else {
        return;
    };
    let file = std::env::var_os("CETERIS_PRIMAP").expect("CETERIS_PRIMAP: PRIMAP-hist's file");
    let burnt = |year: i64| primap::read(&PathBuf::from(&file), &["1.A"], year, year).unwrap();
    let [nineties, origin, record] = [1990, 2000, 2010].map(burnt);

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
    // CO2 of oil, gas and coal over a year
    let mut year = |months: usize| {
        let mut sum = vec![0.0; codes.len()];
        for _ in 0..months {
            sim.step().expect("invariants hold");
            for (s, month) in sum.iter_mut().zip(sim.world().emissions().unwrap()) {
                *s += month[0][0] + month[1][0];
            }
        }
        sum
    };
    let first = year(12);
    year(108);
    let last = year(12);

    let of = |x: &primap::ByCategory, code: &str| {
        (x.get(&(code.to_owned(), "1.A".to_owned()))).map_or(0.0, |gases| gases[0])
    };
    let percent = |log: f64| 100.0 * libm::expm1(log);
    let (mut world, mut size, mut miss) = ([0.0; 2], 0.0, [0.0; 3]);
    for (c, code) in codes.iter().enumerate() {
        let [then, was, is] = [&nineties, &origin, &record].map(|x| of(x, code));
        if then <= 0.0 || was <= 0.0 || is <= 0.0 || first[c] <= 0.0 {
            eprintln!("{code}: left out, {:.0} Gg in the record of 2010", is);
            continue;
        }
        let grew = libm::log(is / was);
        let guesses = [libm::log(last[c] / first[c]), 0.0, libm::log(was / then)];
        for (m, guess) in miss.iter_mut().zip(guesses) {
            *m += was * (guess - grew) * (guess - grew);
        }
        size += was;
        world[0] += was * last[c] / first[c];
        world[1] += is;
        if was > 150_000.0 {
            eprintln!(
                "{code}: {:.0} Gg in 2000; model {:+.1}%, record {:+.1}%, trend {:+.1}%",
                was,
                percent(guesses[0]),
                percent(grew),
                percent(guesses[2])
            );
        }
    }
    let [model, still, trend] = miss.map(|m| (m / size).sqrt());
    let off = 100.0 * (world[0] / world[1] - 1.0);
    eprintln!(
        "world {:.0} Gg of {:.0} in the record, {off:+.1}%; miss by country {model:.3}, no change {still:.3}, trend {trend:.3}",
        world[0], world[1]
    );
    assert!(off.abs() < 10.0, "the world is {off:+.1}% off");
    assert!(model < still && model < trend, "{model} {still} {trend}");
}
