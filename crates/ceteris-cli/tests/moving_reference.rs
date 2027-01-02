#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The run against the moving reference (ADR 0243 as amended by RFC 0585, #211): on the
//! calibrated P2 fixture, with births and ageing that grow each country's labour force at its
//! own pace, the agent model stays near the static equilibrium of the labour force and heads it
//! has at each month.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ceteris_calibrate::write::read_reference;
use ceteris_core::sim::Sim;
use ceteris_econ::fixture::small_world;
use ceteris_econ::pop::{Cohorts, Demography, Fertility, N_AGE, N_EDU, toy};
use ceteris_econ::world::wage_floors;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::CalibrationFiles;
use ceteris_reference::io::{self, Inputs};
use ceteris_reference::model::Model;
use ceteris_reference::solve::{self, Equilibrium, TOL};

/// Yearly growth of each country's age groups.
const GROWTH: [f64; 4] = [0.018, 0.012, 0.006, 0.0];
/// ADR 0243's band around the moving reference; trade shares in points (ADR 1012).
const BAND: f64 = 0.01;

fn fixture() -> PathBuf {
    std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    )
}

/// Each country on the stable age pyramid of its growth, with the births that keep it and the
/// toy's schooling.
fn people(country: &[usize]) -> (Demography, Cohorts) {
    let start = toy(country.len(), GROWTH.len()).0;
    let ageing = start.ageing.expect("the toy ages");
    let mut cohorts = Cohorts::new(country.len());
    let mut fertility = Fertility::uniform(country.len(), 2.05, 28.0);
    for (p, &c) in country.iter().enumerate() {
        let g = GROWTH[c];
        fertility.tfr[p] = [2.05 * (28.0 * g).exp(); N_EDU];
        for (s, exit) in ageing.exit[c].iter().enumerate() {
            // a group that nobody dies in grows at g when as many enter it a year as leave it and g of it
            let mut n = 2e4;
            for a in 0..N_AGE {
                for e in 0..N_EDU {
                    cohorts.set(p, a, s, e, n as u64);
                }
                if a + 1 < N_AGE {
                    // the open group starts as wide as the one before it
                    let leaves = exit.get(a + 1).unwrap_or(&exit[a]);
                    n *= exit[a] / (leaves + g);
                }
            }
        }
    }
    let demography = Demography {
        ageing: Some(ageing),
        mortality: None,
        fertility: Some(fertility),
        education: start.education,
        health: None,
        own_falls: None,
        small_falls: None,
    };
    (demography, cohorts)
}

/// `base` with the labour force and heads `w` has now.
fn at(base: &Inputs, w: &EconWorld) -> Inputs {
    let mut out = base.clone();
    out.labour_supply.clone_from(&w.people.supply);
    out.pop_population.clone_from(&w.people.population);
    for (k, l) in out.pop_effective.iter_mut().enumerate() {
        *l *= w.people.labour_force[k] / w.inputs().pops.labour_force[k];
    }
    out
}

/// The largest gaps to `eq`: of wages and of prices, relative and over the price index, and of
/// trade shares, each country's part of another's purchases of a good, over the last year.
fn gaps_to(inp: &Inputs, w: &EconWorld, eq: &Equilibrium) -> [f64; 3] {
    let (nc, ng) = (inp.n_countries(), inp.n_goods());
    let index = w.world_price_index();
    let rel = |a: f64, b: f64| ((a / index) / (b / eq.price_index) - 1.0).abs();
    let wage = (0..inp.n_provinces()).map(|p| rel(w.wage[p], eq.wage[p]));
    let price = (0..eq.price.data.len())
        .filter(|&j| w.markets.active[j])
        .map(|j| rel(w.markets.price[j], eq.price.data[j]));
    let run = &w.scratch.flows.mean().pair_value;
    let want = &eq.flows_by_country_pair_good;
    let share = (0..want.len()).filter_map(|j| {
        let (exporter, importer, g) = (j / (nc * ng), j / ng % nc, j % ng);
        let all = |v: &[f64]| {
            (0..nc)
                .map(|x| v[(x * nc + importer) * ng + g])
                .sum::<f64>()
        };
        (exporter != importer && want[j] > 0.0)
            .then(|| (run[j] / all(run) - want[j] / all(want)).abs())
    });
    let max = |x: &mut dyn Iterator<Item = f64>| x.fold(0.0, f64::max);
    [max(&mut { wage }), max(&mut { price }), max(&mut { share })]
}

/// [`gaps_to`] the reference of each of `months`, ascending.
fn gaps(params: EconParams, months: impl Iterator<Item = u32>) -> Vec<[f64; 3]> {
    let calibration = fixture().join("calibration");
    let export = io::load(fixture()).unwrap();
    let provinces: Vec<usize> = (0..export.n_provinces()).collect();
    let (base, mut x) = read_reference(&calibration, &export, &provinces).unwrap();
    let mut world = small_world();
    world.calibrate(&calibration).unwrap();
    let trade = world.trade_params();
    let params = EconParams {
        drift: false,
        ..params
    };
    let (demography, cohorts) = people(&base.province_country);
    let w = EconWorld::new(Arc::new(world), params, trade).with_population(demography, cohorts);
    let schedule = ceteris_econ::systems::schedule();
    let mut sim = Sim::new(w, schedule, ceteris_econ::systems::SEED);
    months
        .map(|t| {
            sim.run_until(t).unwrap_or_else(|v| panic!("{v}"));
            let inp = at(&base, sim.world());
            let m = Model::new(&inp).unwrap();
            let eq = solve::equilibrium(&m, Some(&x), TOL, None).unwrap();
            x.clone_from(&eq.x);
            gaps_to(&inp, sim.world(), &eq)
        })
        .collect()
}

#[test]
fn growing_countries_stay_within_one_percent_of_the_moving_reference() {
    let found = gaps(EconParams::frictionless(), (1..=25).map(|y| 12 * y));
    for (year, g) in (1..).zip(found) {
        assert!(g.iter().all(|&x| x < BAND), "year {year}: {g:?}");
    }
}

/// With frictions on, the start carries no transient: the gaps of the first year are no larger
/// than those of the tenth.
#[test]
fn no_burn_in_against_the_moving_reference() {
    let found = gaps(EconParams::default(), (1..=12).chain(109..=120));
    let (first, tenth) = found.split_at(12);
    let largest = |year: &[[f64; 3]], j: usize| year.iter().map(|g| g[j]).fold(0.0, f64::max);
    for (j, what) in ["wage", "price", "trade share"].iter().enumerate() {
        let (a, b) = (largest(first, j), largest(tenth, j));
        assert!(a <= b, "{what}: {a:.2e} in year 1, {b:.2e} in year 10");
    }
}

/// ADRs 0567 and 0568: the reference read back from calibration tables has the calibrated run's
/// wage floors, z of the calibrated base wages over the data state's base prices.
#[test]
fn the_reference_read_back_has_the_runs_wage_floors() {
    let calibration = fixture().join("calibration");
    let export = io::load(fixture()).unwrap();
    let provinces: Vec<usize> = (0..export.n_provinces()).collect();
    let (reference, _) = read_reference(&calibration, &export, &provinces).unwrap();
    let mut world = small_world();
    world.calibrate(&calibration).unwrap();
    let moved = world.provinces.w0.iter().zip(&export.w0);
    assert!(moved.map(|(a, b)| (a / b - 1.0).abs()).fold(0.0, f64::max) > 0.01);

    let run = wage_floors(&world, &EconParams::default());
    let floors = Model::new(&reference).unwrap().ln_floor;
    assert_eq!(floors.len(), run.len());
    for (p, (a, b)) in floors.iter().zip(&run).enumerate() {
        assert!(
            (a - b.ln()).abs() < 1e-12,
            "province {p}: {} against {b}",
            a.exp()
        );
    }
}
