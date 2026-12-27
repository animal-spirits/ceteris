//! The tests of RFC 0611: house prices and home building by province.

use super::rfc0597::{run, world};
use super::*;
use crate::edit::EditError;
use crate::sections::switch;

/// Orders for structures of country `c`'s service enterprises.
fn homes(w: &EconWorld, c: usize) -> f64 {
    let (inp, k) = (&w.inputs, w.capital.as_ref().unwrap());
    (0..inp.n_enterprises())
        .filter(|&e| inp.enterprises.good[e] == 9)
        .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == c)
        .map(|e| k.order[e * k.classes])
        .sum()
}

/// Without the order rule or a `Services` good the section is refused by name.
#[test]
fn housing_needs_the_order_rule_and_services() {
    let mut w = world();
    Arc::make_mut(&mut w.inputs).goods.name[9] = "Rest".into();
    let refused = switch(&mut w, "section.housing", 1.0).unwrap_err();
    assert!(refused.to_string().contains("`Services` good"), "{refused}");
    let mut w = world();
    w.capital.as_mut().unwrap().rule = None;
    assert!(matches!(
        switch(&mut w, "section.housing", 1.0),
        Err(EditError::NeedsSection { needs, .. }) if needs == "section.investment_rule"
    ));
}

/// Where people would pay more, prices rise and enterprises order more homes; elsewhere they stay near the base. The
/// state survives a snapshot.
#[test]
fn dear_homes_are_built() {
    let mut w = world();
    switch(&mut w, "section.housing", 1.0).unwrap();
    let share = w.housing.as_ref().unwrap().share.clone();
    assert!(share.iter().all(|s| (0.0..=1.0).contains(s)) && share[0] > 0.0);
    let calm = run(w, 3);
    let mut rich = calm.clone();
    let inp = Arc::clone(&rich.inputs);
    let base = &mut rich.housing.as_mut().unwrap().income;
    for (i, x) in base.iter_mut().enumerate() {
        if inp.country_of(i) == 0 {
            *x /= 1.1;
        }
    }
    let (rich, calm) = (run(rich, 60), run(calm, 60));
    let price = |w: &EconWorld, i: usize| w.housing.as_ref().unwrap().price[i];
    let far = (0..inp.n_provinces())
        .find(|&i| inp.country_of(i) == 1)
        .unwrap();
    println!(
        "share {}, price {} against {}, elsewhere {} against {}",
        share[0],
        price(&rich, 0),
        price(&calm, 0),
        price(&rich, far),
        price(&calm, far)
    );
    // 1.366 of 1.6 times 9.5% after five years
    let rise = price(&rich, 0) - price(&calm, 0);
    assert!((0.17..0.24).contains(&rise), "{rise}");
    assert!((price(&rich, far) - price(&calm, far)).abs() < 0.01);
    let more = homes(&rich, 0) / homes(&calm, 0) - 1.0;
    println!("homes {more}");
    assert!(
        (0.3 * share[0] * rise..1.5 * share[0] * rise).contains(&more),
        "{more}"
    );
    let (_, back) = round_trip(&rich);
    assert_eq!(back.housing, rich.housing);
}
