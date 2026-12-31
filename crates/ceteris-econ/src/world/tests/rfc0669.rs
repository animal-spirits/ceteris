//! The tests of RFC 0669: new diseases break out by chance.

use super::*;
use crate::epidemic::{INCOME_2000, Outbreak, Setting};
use crate::sections::switch;

fn people() -> EconWorld {
    let w = world();
    let (np, nc) = (w.inputs.n_provinces(), w.inputs.n_countries());
    let (d, c) = crate::pop::toy(np, nc);
    w.with_population(d, c)
}

fn on() -> EconWorld {
    let mut w = people();
    switch(&mut w, "section.epidemics", 1.0).unwrap();
    w
}

/// The world with a disease in country 0 of which `deaths` of all people die.
fn sick(deaths: f64) -> EconWorld {
    let mut w = on();
    let nc = w.inputs.n_countries();
    let persons = vec![1e6; nc];
    let at = Setting {
        persons: &persons,
        risk: &vec![1.0; nc],
        income: INCOME_2000,
    };
    let o = Outbreak::that_kills(0, deaths, 0, at);
    w.epidemics.as_mut().unwrap().running.push(o);
    w
}

/// A run of a seed under which no disease breaks out in 40 months.
fn sim(w: EconWorld) -> Sim<EconWorld> {
    Sim::new(w, crate::systems::schedule(), ceteris_core::rng::Seed(1))
}

fn after(w: EconWorld, months: u32) -> EconWorld {
    let mut s = sim(w);
    s.run_until(months).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// Until a disease breaks out, a run is the same bits with the section on.
#[test]
fn a_healthy_run_is_unchanged() {
    let (off, first) = (after(people(), 12), after(on(), 12));
    assert!(first.epidemics.as_ref().unwrap().running.is_empty());
    assert_eq!(off.output, first.output);
    assert_eq!(off.markets.price, first.markets.price);
    assert_eq!(
        off.pop.as_ref().unwrap().1.counts(),
        first.pop.as_ref().unwrap().1.counts()
    );
}

/// An outbreak takes lives and hours of work, and is an ordinary disease after three years.
#[test]
fn an_outbreak_takes_lives_and_work() {
    let (mut well, mut ill) = (sim(on()), sim(sick(0.02)));
    let (mut lost, mut idle) = (0.0f64, 0.0f64);
    for _ in 0..40 {
        well.step().unwrap();
        ill.step().unwrap();
        let sum = |w: &EconWorld| w.output.iter().sum::<f64>();
        lost = lost.max(1.0 - sum(ill.world()) / sum(well.world()));
        let hours = &ill.world().epidemics.as_ref().unwrap().idle;
        idle = hours.iter().fold(idle, |m, &x| m.max(x));
    }
    let persons = |s: &Sim<EconWorld>| s.world().pop.as_ref().unwrap().1.total() as f64;
    let dead = 1.0 - persons(&ill) / persons(&well);
    assert!((0.014..0.026).contains(&dead), "{dead} dead");
    assert!(idle > 0.05 && lost > 0.3 * idle, "{idle} idle, {lost} lost");
    let told: f64 = (ill.world().events().events().iter())
        .filter(|e| e.kind == crate::events::DISEASE_DEATHS)
        .map(|e| e.value / 1000.0)
        .sum();
    assert!((told / dead - 1.0).abs() < 0.05, "{told} told, {dead} dead");
    let state = ill.world().epidemics.as_ref().unwrap();
    assert!(state.running.is_empty() && state.idle.is_empty());
}

/// Diseases break out by themselves, about as often as they should, and the log says where and how deadly.
#[test]
fn diseases_break_out_by_chance() {
    let mut s = sim(on());
    s.run_until(1200).unwrap_or_else(|v| panic!("{v}"));
    let log = s.world().events().events().to_vec();
    let outbreaks: Vec<_> = log
        .iter()
        .filter(|e| {
            e.system == ceteris_core::schedule::SystemId(226) && e.kind == crate::events::OUTBREAK
        })
        .collect();
    // 13.3 are due in a century
    assert!((5..=24).contains(&outbreaks.len()), "{}", outbreaks.len());
    assert!(outbreaks.iter().all(|e| e.value >= crate::epidemic::LEAST));
}

#[test]
fn epidemics_need_people() {
    let refused = switch(&mut world(), "section.epidemics", 1.0).unwrap_err();
    assert!(matches!(
        refused,
        crate::edit::EditError::NeedsSection { .. }
    ));
}

#[test]
fn a_running_epidemic_survives_a_snapshot() {
    let w = after(sick(0.02), 6);
    let (_, back) = round_trip(&w);
    assert_eq!(back.epidemics, w.epidemics);
    let (a, b) = (after(sick(0.02), 9), {
        let mut s = sim(sick(0.02));
        s.run_until(9).unwrap();
        s.world().clone()
    });
    assert_eq!(a.output, b.output);
}
