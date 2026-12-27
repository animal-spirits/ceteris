//! RFC 0490 D1 (ADR 0736) on the CI pack: the small pack at the full pack's distance cost fits
//! its own border friction.
#![allow(clippy::disallowed_methods)] // offline fitting test, as the crate

use std::path::PathBuf;

use ceteris_calibrate::steady::Limits;
use ceteris_calibrate::{StorageMode, border, epsilon, export_pack, write::Distance};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::PathChoice;
use ceteris_reference::io;

/// `calibrate --pack tests/fixtures/pack-ci --epsilon-from FILE --refit-border`, up to the steady
/// state, with the committed full-pack fit (`fits/epsilon-993bcdd.json`) as the file: the small
/// pack keeps the file's epsilon, ln d_0 and scale, and its nu is its own fit to its own ICIO
/// shares, which is not the full pack's. Without the refit the applied nu is the file's, and a
/// group the small pack fits inside nu > 0 is off its target there.
#[test]
#[ignore = "a border fit on the CI pack, minutes: scripts/pack-ci.sh runs it (part reference)"]
fn the_ci_pack_fits_its_own_nu_at_the_full_packs_distance_cost() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let pack = root.join("../../tests/fixtures/pack-ci");
    let file = epsilon::read_fit(&root.join("fits/epsilon-993bcdd.json")).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    export_pack(&pack, tmp.path(), StorageMode::Off, PathChoice::Freight).unwrap();
    let inp = io::load(tmp.path()).unwrap();
    assert!(epsilon::theta_matches(
        file.theta2.unwrap(),
        inp.theta[epsilon::THETA_GOOD]
    ));
    let n_traded = inp.traded.iter().filter(|&&t| t).count();
    let groups = border::friction_groups(&inp.theta_class[..n_traded]);
    let (target, icio) = border::target_shares(&pack, &groups).unwrap();
    // the pack's own country-pair distance, as `epsilon::pack_data` takes it, without the cache
    let graph =
        ceteris_geo::pack::Pack::load(&pack, &ceteris_geo::graph::TransportParams::default())
            .unwrap();
    let econ = ceteris_econ::EconInputs::from_pack_data(&graph, &pack).unwrap();
    let d = Distance {
        epsilon: file.epsilon,
        ln_d0: file.ln_d0.clone(),
        scale: file.scale.clone(),
        ln_d: econ.country_distw(&graph).iter().map(|d| d.ln()).collect(),
    };
    let at = epsilon::at_distance(&inp, &d).unwrap();
    let limits = Limits::default();
    let mut progress = |line: &str| println!("{line}");

    let kept = file
        .border_nu(&at, &groups, None, limits, &mut progress)
        .unwrap();
    assert_eq!(kept, file.nu);
    let fitted = file
        .border_nu(&at, &groups, Some((&target, &icio)), limits, &mut progress)
        .unwrap();
    println!("targets {target:?}\nfile nu {kept:?}\nfitted nu {fitted:?}");
    assert_ne!(fitted, kept);
    assert_eq!(
        (d.epsilon, &d.ln_d0, &d.scale),
        (file.epsilon, &file.ln_d0, &file.scale)
    );
    // the fitted nu is the root of the pack's own target where the fit is inside nu > 0, and the
    // corner nu 0 where the target is above the share there (ADR 0092, Amendment 2026-10-30)
    let shares = |nu: &[f64]| {
        let nu = border::nu_of_goods(&groups, nu, &at.border_nu);
        border::data_state_shares(&at, &nu, &groups, &icio, limits).unwrap()
    };
    let (own, files) = (shares(&fitted), shares(&kept));
    println!("share at the fitted nu {own:?}\nshare at the file's nu {files:?}");
    let gap = |s: &[f64], k: usize| (s[k] / target[k] - 1.0).abs();
    let inside: Vec<usize> = (0..groups.len()).filter(|&k| fitted[k] > 0.0).collect();
    assert!(
        !inside.is_empty(),
        "every group is at the corner: {fitted:?}"
    );
    for k in 0..groups.len() {
        if inside.contains(&k) {
            assert!(gap(&own, k) <= 1e-6, "group {k}: {} off its target", own[k]);
            // the full pack's nu leaves the same group off the small pack's target
            assert!(gap(&files, k) > 1e-3, "group {k}: {}", files[k]);
        } else {
            assert!(own[k] < target[k], "group {k}: {} at nu 0", own[k]);
        }
    }
}
