//! The tests of RFC 0681: the whole world grows.

use super::*;
use crate::growth::YEARLY;
use crate::sections::switch;

const YEARS: u32 = 25;

pub(super) fn with(mut w: EconWorld, sections: &[&str]) -> EconWorld {
    for s in sections {
        switch(&mut w, s, 1.0).unwrap();
    }
    w
}

pub(super) fn after(w: EconWorld, months: u32) -> EconWorld {
    let mut s = Sim::new(w, crate::systems::schedule(), ceteris_core::rng::Seed(1));
    s.run_until(months).unwrap_or_else(|v| panic!("{v}"));
    s.world().clone()
}

/// Real value added of each country.
pub(super) fn made(w: &EconWorld) -> Vec<f64> {
    let mut out = vec![0.0; w.inputs.n_countries()];
    for (e, y) in w.output.iter().enumerate() {
        out[w
            .inputs
            .country_of(w.inputs.enterprises.province[e] as usize)] += w.layout.a_va[e] * y;
    }
    out
}

/// The largest gap in logs of `a` over `b`, `less` taken off.
pub(super) fn gap(a: &[f64], b: &[f64], less: f64) -> f64 {
    let far = |(a, b): (&f64, &f64)| (libm::log(a / b) - less).abs();
    a.iter().zip(b).map(far).fold(0.0, f64::max)
}

/// Over 25 years each of the first `countries` makes as much more as the world grows, wages rise as fast, and the level of prices
/// stays where it is without growth.
fn grows_alike(sections: &[&str], countries: usize) {
    // demand whose shares hardly answer income, so that nothing but the size of the economy changes
    let start = || {
        let w = if sections.contains(&"section.capital") {
            invest_world()
        } else {
            world()
        };
        let mut params = w.params().clone();
        params.pigl.eps = 1e-3;
        EconWorld::new(Arc::new(w.inputs().clone()), params, w.trade().clone())
    };
    let months = 12 * YEARS;
    let still = after(with(start(), sections), months);
    let mut on = vec!["section.growth"];
    on.extend(sections);
    let grown = after(with(start(), &on), months);
    let level = grown.growth.unwrap().level;
    assert!((level - YEARLY * f64::from(months - 1) / 12.0).abs() < 1e-12);
    let provinces = (still.layout.country_provinces[..countries].iter()).map(Vec::len);
    let provinces: usize = provinces.sum();
    let levels = crate::systems::price_levels;
    let far = [
        gap(&made(&grown)[..countries], &made(&still), level),
        gap(&grown.wage[..provinces], &still.wage, level),
        gap(&levels(&grown)[..countries], &levels(&still), 0.0),
    ];
    assert!(far.iter().all(|&x| x < 0.02), "{sections:?}: {far:?}");
}

#[test]
fn a_growing_world_keeps_its_prices() {
    grows_alike(&[], 4);
}

/// The island is left out: two thirds of the goods it wants to invest reach it, with growth and without, and a stock that also
/// has to grow runs down sooner.
#[test]
fn a_growing_world_builds_its_capital() {
    grows_alike(&["section.capital", "section.investment_rule"], 3);
}

/// As people get richer they buy more services and less food, and work moves with them.
#[test]
fn a_richer_world_works_in_services() {
    let share = |w: EconWorld| {
        let w = after(w, 12 * YEARS);
        let mut of = [0.0; 3];
        for (e, l) in w.employment.iter().enumerate() {
            of[usize::from(w.inputs.goods.category[usize::from(w.inputs.enterprises.good[e])])] +=
                l;
        }
        of.map(|x| x / w.employment.iter().sum::<f64>())
    };
    let (still, grown) = (share(world()), share(with(world(), &["section.growth"])));
    println!("jobs in food, goods and services: {still:.3?} without growth, {grown:.3?} with");
    assert!(grown[0] < still[0] - 0.01 && grown[2] > still[2] + 0.01);
}

/// The first month is the opening's, and a world that grows opens as one that does not.
#[test]
fn growth_starts_from_the_opening() {
    let (still, grown) = (
        after(world(), 1),
        after(with(world(), &["section.growth"]), 1),
    );
    assert_eq!(still.output, grown.output);
    assert_eq!(still.markets.price, grown.markets.price);
    assert_eq!(grown.growth.unwrap().level, 0.0);
}

/// Capital opens the same whether growth goes on before or after it.
#[test]
fn capital_and_growth_go_on_in_either_order() {
    let of = |s: [&str; 2]| after(with(invest_world(), &s), 24);
    let (a, b) = (
        of(["section.growth", "section.capital"]),
        of(["section.capital", "section.growth"]),
    );
    assert!(gap(&a.output, &b.output, 0.0) < 1e-3);
}

/// A snapshot keeps how far the world has grown.
#[test]
fn a_growing_world_survives_a_snapshot() {
    let w = after(with(world(), &["section.growth"]), 7);
    let (_, back) = round_trip(&w);
    assert_eq!(back.growth, w.growth);
    assert!(back.growth.unwrap().level > 0.0);
}
