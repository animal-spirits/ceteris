//! The tests of RFC 0691: poorer countries catch up.

use super::rfc0681::{after, gap, made, with};
use super::*;
use crate::catch_up::Start;

/// The world's first country leads, the second is behind and well schooled, the third behind and little schooled, the fourth
/// ahead.
fn start() -> Start {
    Start {
        gap: vec![0.0, -1.0, -1.0, 0.2],
        schooling: vec![0.0, 0.0, -0.8, 0.0],
        leader: 0,
    }
}

fn catches_up(mut w: EconWorld) -> EconWorld {
    let mut inputs = w.inputs().clone();
    inputs.catch_up = Some(Arc::new(start()));
    w = EconWorld::new(Arc::new(inputs), w.params().clone(), w.trade().clone());
    with(w, &["section.catch_up"])
}

/// Demand whose shares hardly answer income, so that nothing but the size of the economies changes.
fn plain(w: &EconWorld) -> EconWorld {
    let mut params = w.params().clone();
    params.pigl.eps = 1e-3;
    EconWorld::new(Arc::new(w.inputs().clone()), params, w.trade().clone())
}

/// Over 25 years each country makes as much more as it has caught up.
#[test]
fn each_country_makes_what_it_caught_up() {
    let months = 300;
    let still = after(plain(&world()), months);
    let moved = after(catches_up(plain(&world())), months);
    let level = &moved.catch_up.as_ref().unwrap().level;
    println!("caught up {level:.3?}");
    assert!(level[0] == 0.0 && level[1] > level[2] && level[2] > level[3]);
    for (c, &x) in level.iter().enumerate() {
        let far = gap(&made(&moved)[c..=c], &made(&still)[c..=c], x);
        println!("country {c}: {far:.4}");
        assert!(far < 0.03, "country {c}: {far}");
    }
}

/// With capital, which has to be built.
#[test]
fn capital_keeps_pace_with_a_country_that_catches_up() {
    let on = ["section.capital", "section.investment_rule"];
    let months = 300;
    let still = after(with(plain(&invest_world()), &on), months);
    let moved = after(with(catches_up(plain(&invest_world())), &on), months);
    let level = &moved.catch_up.as_ref().unwrap().level;
    for (c, &x) in level.iter().enumerate().take(3) {
        let far = gap(&made(&moved)[c..=c], &made(&still)[c..=c], x);
        println!("country {c}: caught up {:.3}, {far:.4} off", x);
        assert!(far < 0.05, "country {c}: {far}");
    }
}

/// The first month is the opening's, and the switch needs its table.
#[test]
fn catching_up_starts_from_the_opening() {
    let (still, moved) = (after(world(), 1), after(catches_up(world()), 1));
    assert_eq!(still.output, moved.output);
    assert_eq!(still.markets.price, moved.markets.price);
    let missing = crate::sections::switch(&mut world(), "section.catch_up", 1.0);
    assert!(missing.unwrap_err().to_string().contains("econ_catch_up"));
}

/// Capital opens the same in whichever order it, the world's growth and catching up go on.
#[test]
fn capital_opens_the_same_in_any_order() {
    let [g, c, k] = ["section.growth", "section.catch_up", "section.capital"];
    let of = |order: [&str; 3]| {
        let mut inputs = invest_world().inputs().clone();
        inputs.catch_up = Some(Arc::new(start()));
        let w = invest_world();
        let w = EconWorld::new(Arc::new(inputs), w.params().clone(), w.trade().clone());
        after(with(w, &order), 24)
    };
    let first = of([k, g, c]);
    for order in [[g, c, k], [c, k, g], [g, k, c]] {
        assert!(
            gap(&first.output, &of(order).output, 0.0) < 1e-3,
            "{order:?}"
        );
    }
}

/// A snapshot keeps how far each country has caught up.
#[test]
fn a_world_that_catches_up_survives_a_snapshot() {
    let w = after(catches_up(world()), 7);
    let (_, back) = round_trip(&w);
    assert_eq!(back.catch_up, w.catch_up);
}

/// A country whose people come to be better schooled catches up faster, and no other does.
#[test]
fn schooling_speeds_catching_up() {
    use crate::pop::{N_AGE, N_EDU, N_SEX};
    let world = || {
        let w = catches_up(world());
        let (d, c) = crate::pop::toy(w.inputs.n_provinces(), w.inputs.n_countries());
        w.with_population(d, c)
    };
    let mut schooled = world();
    let mut counts = schooled.pop.as_ref().unwrap().1.counts().to_vec();
    let each = N_AGE * N_SEX * N_EDU;
    for &i in &schooled.layout.country_provinces[2] {
        for people in counts[i as usize * each..][..each]
            .as_chunks_mut::<N_EDU>()
            .0
        {
            *people = [0, 0, 0, people.iter().sum()];
        }
    }
    schooled.pop.as_mut().unwrap().1.replace_counts(counts);
    let years = 10;
    let level = |w| after(w, 12 * years).catch_up.unwrap().level;
    let (before, now) = (level(world()), level(schooled));
    println!("caught up {before:.4?}, with country 2 schooled {now:.4?}");
    assert!(now[2] > before[2] + 0.01);
    assert!(before[..2] == now[..2] && before[3] == now[3]);
}
