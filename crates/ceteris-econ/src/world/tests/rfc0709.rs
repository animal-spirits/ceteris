//! The tests of RFC 0709: a country's price level is what its base consumption costs.

use super::*;

/// The base world, with the unit of good `g` such that it costs a tenth of what it did.
fn in_other_units(g: usize) -> EconWorld {
    let mut w = world();
    let mut inp = (*w.inputs).clone();
    let ng = inp.n_goods();
    for i in 0..inp.n_provinces() {
        inp.provinces.base_price[i][g] /= 10.0;
        w.price_index[i * ng + g] /= 10.0;
    }
    Arc::make_mut(&mut w.layout).basket = basket(&inp, &w.params);
    w
}

/// How much dearer living in the first country gets when the price of `good` doubles.
fn dearer(w: &EconWorld, good: usize) -> f64 {
    let mut w = w.clone();
    let level = |w: &EconWorld| crate::systems::price_levels(w)[0];
    let before = level(&w);
    let ng = w.inputs.n_goods();
    for p in w.price_index.iter_mut().skip(good).step_by(ng) {
        *p *= 2.0;
    }
    level(&w) / before
}

/// A price that doubles counts by what was spent on the good, whatever unit the good is measured in.
#[test]
fn a_price_counts_by_what_was_spent_on_it() {
    let one = world();
    let omega = &one.inputs.countries.omega[0];
    let last = omega.len() - 1;
    let other = in_other_units(last);
    for g in [0, last] {
        let spent = omega[g] / omega.iter().sum::<f64>();
        for w in [&one, &other] {
            let more = dearer(w, g) - 1.0;
            assert!((more - spent).abs() < 1e-9, "{more} {spent}");
        }
    }
}
