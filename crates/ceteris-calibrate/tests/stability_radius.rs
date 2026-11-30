//! #776: the linear-stability radius of the tick map at the calibrated state, its mode, the share
//! of each price-rule term, the ablation radii and the tick-length check, printed for the switch
//! set the flagship runs (`CETERIS_PRICE_ANCHOR`: off, e1 or e3; unset is off). Diagnostic only:
//! nothing is asserted beyond the run finishing, since no pass criterion was fixed in advance.
//! Needs `CETERIS_PACK` set to a calibrated pack (`scripts/pack-ci.sh`); run with `--release`.

use std::path::PathBuf;

use ceteris_calibrate::{benchmark, radius};

fn pack() -> Option<PathBuf> {
    let pack = std::env::var_os("CETERIS_PACK").map(PathBuf::from);
    if pack.is_none() {
        eprintln!("skipping: CETERIS_PACK unset (a calibrated pack)");
    }
    pack
}

fn print(rule: &str) {
    let Some(pack) = pack() else { return };
    let anchor = benchmark::price_anchor(rule).unwrap();
    let world = benchmark::world(&pack, &[], anchor).unwrap();
    let d = radius::diagnose(&world).unwrap();
    let goods = world.inputs().goods.name.clone();
    let countries = benchmark::codes(&pack).unwrap();
    print!("{}", radius::report(rule, &d, &goods, &countries));
}

#[test]
#[ignore = "diagnostic on a calibrated pack (CETERIS_PACK); the flagship runs it"]
fn stability_radius_of_the_switch_set() {
    let rule = std::env::var(benchmark::ANCHOR_VAR).unwrap_or_else(|_| "off".into());
    print(&rule);
}

/// Step 1 of `reports/e3-stability-design-2026-11-30.md` (#561): the E3 rule's mode, term shares
/// and ablations on the CI pack.
#[test]
#[ignore = "diagnostic on a calibrated pack (CETERIS_PACK), #561 Step 1"]
fn e3_linear_mode_on_the_ci_pack() {
    print("e3");
}
