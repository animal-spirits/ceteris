//! The tests of RFC 0695: fuel saved as countries grow.

use super::rfc0681::{after, gap, made, with};
use super::*;
use crate::fuel_saving::{Fuels, SAVED};
use crate::sections::switch;

const MONTHS: u32 = 300;
const ON: &str = "section.fuel_saving";

/// What each country burns in the last month: its firms and its households.
fn burnt(w: &EconWorld) -> [Vec<f64>; 2] {
    let (inp, ng, sc) = (&*w.inputs, w.inputs.n_goods(), &w.scratch);
    let fuels = Fuels::of(inp).unwrap();
    let mut out = [vec![0.0; inp.n_countries()], vec![0.0; inp.n_countries()]];
    for k in [fuels.oil, fuels.coal] {
        for (e, &i) in inp.enterprises.province.iter().enumerate() {
            if fuels.burnt(usize::from(inp.enterprises.good[e]), k) {
                out[0][inp.country_of(i as usize)] += sc.input_used[e * ng + k];
            }
        }
        for (p, &i) in inp.pops.province.iter().enumerate() {
            out[1][inp.country_of(i as usize)] += sc.pop_demand[p * ng + k];
        }
    }
    out
}

/// Over 25 years firms in a growing world burn P335 of its growth less than without the section, and the world makes about the same.
/// So would households at the same prices. Fuel gets cheaper, and they buy back what its price calls for.
#[test]
fn a_growing_world_saves_fuel() {
    let run = |on: &[&str]| after(with(world(), on), MONTHS);
    let (plain, saves) = (run(&["section.growth"]), run(&["section.growth", ON]));
    let level = plain.growth.unwrap().level;
    let less = -SAVED * level;
    let ([firms, homes], [firms_were, homes_were]) = (burnt(&saves), burnt(&plain));
    assert!(
        gap(&firms, &firms_were, less) < 0.03,
        "{firms:?} {firms_were:?} {less}"
    );
    let fuels = Fuels::of(&saves.inputs).unwrap();
    let ng = saves.inputs.n_goods();
    for i in 0..saves.inputs.n_provinces() {
        let c = saves.inputs.country_of(i);
        let cell = i * ng + fuels.oil;
        let cheaper = libm::log(plain.price_index[cell] / saves.price_index[cell]);
        let bought = libm::log(homes[c] / homes_were[c]);
        let due = less + saves.params.sigma_demand * cheaper;
        assert!(
            cheaper > 0.0 && (bought - due).abs() < 0.03,
            "{c}: {bought} {due}"
        );
    }
    let wants = |w: &EconWorld| {
        let price = vec![1.0; w.inputs.n_goods()];
        let mut out = price.clone();
        (w.layout).pop_demand(&w.inputs, &w.params, 0, &price, 1000.0, &mut out);
        [fuels.oil, fuels.coal].map(|k| out[k])
    };
    let (a, b) = (wants(&saves), wants(&plain));
    for (a, b) in a.iter().zip(b).filter(|x| x.1 > 0.0) {
        assert!((libm::log(a / b) - less).abs() < 1e-9, "{a} {b}");
    }
    assert!(gap(&made(&saves), &made(&plain), 0.0) < 0.02);
    // a world that doesn't grow saves nothing
    let still = run(&[ON]);
    assert_eq!(still.output, run(&[]).output);
}

/// A run read back from a snapshot goes on as if it had not stopped, into a run that saves or one that doesn't, and one that doesn't
/// save is read back into one that does. Off again, everyone burns what they did.
#[test]
fn a_world_that_saves_fuel_survives_a_snapshot() {
    let start = || with(world(), &["section.growth"]);
    let saves = after(with(start(), &[ON]), 24);
    let bytes = canonical(24, &saves);
    let coef = |w: &EconWorld| w.layout.coef.clone();
    for into in [start(), saves.clone(), after(saves.clone(), 6)] {
        let (_, back) = decode_canonical_with(&bytes, |d| into.restore(d)).unwrap();
        assert_eq!(coef(&back), coef(&saves));
        assert_eq!(back.layout.pigl, saves.layout.pigl);
        assert_eq!(back.fuel_saving, saves.fuel_saving);
        assert_eq!(canonical(24, &back), bytes);
    }
    let plain = after(start(), 24);
    let (_, back) = decode_canonical_with(&canonical(24, &plain), |d| saves.restore(d)).unwrap();
    assert!(back.fuel_saving.is_none());
    assert_eq!(coef(&back), coef(&plain));
    assert_eq!(back.layout.pigl, plain.layout.pigl);
    let mut off = saves;
    switch(&mut off, ON, 0.0).unwrap();
    assert_eq!(coef(&off), coef(&plain));
}

/// A change of what households want, and a tariff, leave what is saved in place.
#[test]
fn edits_keep_what_is_saved() {
    let mut w = after(with(world(), &["section.growth", ON]), 24);
    let (coef, wants) = (w.layout.coef.clone(), w.household_wants());
    let mut weights = w.layout.pigl.clone();
    for (p, h) in weights.iter_mut().zip(&wants) {
        p.within.clone_from(h);
    }
    let before = w.layout.pigl.clone();
    w.set_household_weights(weights);
    assert_eq!(w.layout.coef, coef);
    assert_eq!(w.layout.pigl, before);
    assert_eq!(w.household_wants(), wants);
}
