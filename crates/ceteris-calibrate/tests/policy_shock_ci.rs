//! P5a gate item 2 on a calibrated pack (RFC 0451, ADRs 0619 to 0621, #1188), report-only: the
//! shock of ADR 0619 on the pack's largest floating economy, its responses over 48 months and
//! every criterion as scored. On the full pack this is the gate run.
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. `POLICY_SHOCK_K` sets the
//! members per arm ([`MEMBERS`] by default); `POLICY_SHOCK_SEEDS=5,27` runs those members
//! instead, which scores fewer than 32 and so cannot meet the item. Run with `--release --ignored --nocapture`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::policy_shock::{self, HORIZON, MEMBERS, Responses};
use ceteris_core::rng::Seed;
use ceteris_econ::edit::apply_edit;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

fn mean_at(x: &[Vec<f64>], h: usize) -> f64 {
    x.iter().map(|m| m[h]).sum::<f64>() / x.len() as f64
}

fn print(r: &Responses) {
    eprintln!("  h   output    prices    neer   (ensemble mean, log difference)");
    for h in (0..=HORIZON).filter(|h| h % 3 == 0 || *h < 3) {
        eprintln!(
            "  {h:<3} {:>8.5} {:>8.5} {:>8.5}",
            mean_at(&r.output, h),
            mean_at(&r.prices, h),
            mean_at(&r.fx, h)
        );
    }
}

#[test]
#[ignore = "gate measurement: run by hand with --release --nocapture on a calibrated pack (#1188)"]
fn policy_rate_shock_has_plausible_signs_and_lags() {
    let Some(dir) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset");
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    assert!(inputs.steady.is_some(), "no calibrated steady state");
    let base = (EconParams::default(), inputs.trade_params());
    let inputs = Arc::new(inputs);
    let mut w = EconWorld::new(Arc::clone(&inputs), base.0.clone(), base.1.clone());
    for e in &policy_shock::logs(0).0 {
        apply_edit(&mut w, e).unwrap();
    }
    let country = policy_shock::largest_floating(&w).expect("a floating economy");
    let k: u64 = std::env::var("POLICY_SHOCK_K")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(MEMBERS as u64);
    // chosen members, each at its own draws of `register_priors()` (#1188: 5 and 27)
    let seeds: Vec<u64> = match std::env::var("POLICY_SHOCK_SEEDS") {
        Ok(list) => list
            .split(',')
            .map(|s| {
                s.trim()
                    .parse()
                    .expect("POLICY_SHOCK_SEEDS is a comma list of seeds")
            })
            .collect(),
        Err(_) => (0..k).collect(),
    };
    // a repeated seed is the same draw: counted twice it would be two members and two bootstrap
    // observations (#1404 review)
    let distinct: std::collections::BTreeSet<u64> = seeds.iter().copied().collect();
    assert_eq!(
        distinct.len(),
        seeds.len(),
        "POLICY_SHOCK_SEEDS repeats a seed: {seeds:?}"
    );
    let k = seeds.len();
    let t = Instant::now();
    let r = policy_shock::measure(&inputs, &base, &register_priors(), country, &seeds).unwrap();
    eprintln!(
        "country {country} of {}, {k} members per arm, {:.0} s",
        inputs.n_countries(),
        t.elapsed().as_secs_f64()
    );
    print(&r);
    let checks = policy_shock::score(&r, Seed(0x0451), policy_shock::Gate::P5a);
    for c in &checks {
        eprintln!("  {:?}: {:.5} met {}", c.criterion, c.value, c.met);
    }
    eprintln!("item 2 met: {}", policy_shock::met(&checks));
}
