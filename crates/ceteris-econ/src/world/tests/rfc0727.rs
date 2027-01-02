//! The tests of RFC 0727: with `section.input_choice` on, new machines use less of what has become dear.

use super::*;
use crate::edit::EditError;
use crate::input_choice::{ENERGY, TURNOVER};
use crate::sections::switch;

const SECTION: &str = "section.input_choice";

/// Recipes follow what sectors that grow apart do to prices already (RFC 0717), and machines don't answer that a second time. Where farms
/// have gained half on the mean worker and services have lost a third, and prices stand where that puts them, nobody builds differently.
#[test]
fn machines_leave_to_recipes_what_growth_does_to_prices() {
    let mut w = world();
    switch(&mut w, "section.sector_growth", 1.0).unwrap();
    switch(&mut w, SECTION, 1.0).unwrap();
    let inp = Arc::clone(&w.inputs);
    let ng = inp.n_goods();
    let level = [0.5, 0.2, -0.3];
    let apart = w.sector_growth.as_mut().unwrap();
    apart.level = level;
    apart.mix.fill(-0.1);
    let (sector, beside) = (apart.recipes.sector.clone(), apart.beside_work());
    for i in 0..inp.n_provinces() {
        w.wage[i] *= libm::exp(-0.1);
        for k in 0..ng {
            // beside work on good 0, whose workers have gained by their sector
            let of = inp.country_of(i) * ng * ng + k;
            w.price_index[i * ng + k] *=
                libm::exp(beside[of] - 0.1 - level[usize::from(sector[0])]);
        }
    }
    w.scratch.cap = (inp.enterprises.good.iter())
        .map(|&g| libm::exp(level[usize::from(sector[usize::from(g)])]))
        .collect();
    for tick in 0..120 {
        w.choose_inputs(tick);
    }
    let uses = &w.input_choice.as_ref().unwrap().uses;
    let far = uses.iter().map(|x| (x - 1.0).abs()).fold(0.0, f64::max);
    assert!(far < 1e-9, "{far}");
}

fn choosing() -> EconWorld {
    let mut w = world();
    switch(&mut w, SECTION, 1.0).unwrap();
    w
}

/// Where fuel gets dearer for good, makers need no less of it on the day, a little less after a quarter and much less after decades, and
/// more work. Nothing changes at the old prices, and everything is as it was once the section goes off.
#[test]
fn dear_fuel_is_used_less_by_new_machines_only() {
    let mut w = choosing();
    let opening = w.layout.clone();
    let maker = (0..opening.coef.len())
        .find(|&e| opening.coef[e][1] > 0.0 && w.inputs.enterprises.good[e] != 1)
        .unwrap();
    for tick in 0..12 {
        w.choose_inputs(tick);
    }
    let moved = w.layout.coef[maker][1] / opening.coef[maker][1] - 1.0;
    assert!(moved.abs() < 1e-9, "{moved}");
    let ng = w.inputs.n_goods();
    for i in 0..w.inputs.n_provinces() {
        w.price_index[i * ng + 1] *= 1.1;
    }
    let less = |w: &EconWorld| -libm::log(w.layout.coef[maker][1] / opening.coef[maker][1]);
    w.choose_inputs(0);
    assert!(less(&w).abs() < 1e-9, "no quarter is over");
    w.choose_inputs(2);
    let first = less(&w) / libm::log(1.1);
    let quarter = 3.0 * TURNOVER * ENERGY;
    assert!(first > 0.5 * quarter && first < quarter, "{first}");
    for q in 1..400 {
        w.choose_inputs(3 * q + 2);
    }
    let end = less(&w) / libm::log(1.1);
    assert!(end > 0.5 * ENERGY && end < ENERGY, "{end}");
    assert!(w.layout.a_va[maker] > opening.a_va[maker]);
    switch(&mut w, SECTION, 0.0).unwrap();
    assert!(w.layout.coef == opening.coef && w.layout.a_va == opening.a_va);
}

/// A run goes on the same from a snapshot, and fixed recipes refuse the section.
#[test]
fn machines_survive_a_snapshot() {
    let mut w = choosing();
    let ng = w.inputs.n_goods();
    for i in 0..w.inputs.n_provinces() {
        w.price_index[i * ng + 1] *= 2.0;
    }
    w.choose_inputs(2);
    let back = round_trip(&w).1;
    assert_eq!(back.input_choice, w.input_choice);
    assert!(back.layout.coef == w.layout.coef && back.layout.a_va == w.layout.a_va);
    let mut fixed = world();
    fixed.params.technology = crate::params::Technology::FixedLeontief;
    let refused = switch(&mut fixed, SECTION, 1.0);
    assert!(matches!(refused, Err(EditError::Excludes { .. })));
}
