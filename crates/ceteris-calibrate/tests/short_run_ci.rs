//! RFC 0435 (ADRs 0586 to 0590, #200) on a calibrated pack, report-only: the half-life at which
//! the model's one-year over ten-year trade elasticity, measured by BLP-N's projection on its own
//! flows, equals P198, the full path beside BLP-N's, and 15.7's free moment at the fitted rate.
//! On the full pack the fit sets P53 and the free moment decides S12 (ADR 0590).
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. `SHORT_RUN_K` sets the
//! members per arm (8 by default); `SHORT_RUN_HALF_LIFE` measures at that half-life only.
//! Run with `--release`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::short_run::{self, BLPN, HORIZONS, P198, Response};
use ceteris_econ::{EconInputs, EconParams};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

fn env<T: std::str::FromStr>(key: &str) -> Option<T> {
    std::env::var(key).ok().and_then(|v| v.parse().ok())
}

fn print(label: &str, r: &Response) {
    eprintln!("{label}: ratio {:.4} (P198 {P198:.4})", r.ratio());
    eprintln!("  h   model   BLP-N   n");
    for (h, blpn) in BLPN.iter().enumerate() {
        eprintln!("  {h:<3} {:>6.3}  {blpn:>6.2}  {}", r.elasticity[h], r.n[h]);
    }
    let (level, growth) = r.free_moment();
    eprintln!(
        "  free moment: one-year {:.3} in [0.5, 1.5] {level}; ten-year over one-year {:.3} >= 1.5 {growth}",
        r.elasticity[1],
        r.elasticity[HORIZONS - 1] / r.elasticity[1]
    );
}

#[test]
fn short_run_elasticity_fit() {
    let Some(dir) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset");
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    assert!(inputs.steady.is_some(), "no calibrated steady state");
    let trade = inputs.trade_params();
    let inputs = Arc::new(inputs);
    let priors = register_priors();
    let edits = short_run::draw(&inputs);
    let k: u64 = env("SHORT_RUN_K").unwrap_or(8);
    let seeds: Vec<u64> = (0..k).collect();
    eprintln!(
        "{} countries, {} tariff edits, {k} members per arm",
        inputs.n_countries(),
        edits.len()
    );
    let at = |half_life: f64| -> Result<Response, String> {
        let t = Instant::now();
        let base = (
            EconParams::default(),
            short_run::with_rho(&trade, short_run::rho_of_half_life(half_life)),
        );
        let r = short_run::measure(&inputs, &base, &priors, &edits, &seeds)?;
        print(
            &format!(
                "half-life {half_life:.2} months ({:.0} s)",
                t.elapsed().as_secs_f64()
            ),
            &r,
        );
        Ok(r)
    };
    if let Some(h) = env::<f64>("SHORT_RUN_HALF_LIFE") {
        at(h).unwrap();
        return;
    }
    let fit = short_run::fit(|h| at(h).map(|r| r.ratio())).unwrap();
    match fit.half_life {
        None => {
            let ends: Vec<String> = fit
                .tried
                .iter()
                .map(|(h, r)| format!("{h}: {r:.4}"))
                .collect();
            eprintln!(
                "fit failed: the ratio does not cross P198 in the bracket ({})",
                ends.join(", ")
            );
        }
        Some(h) => {
            eprintln!(
                "fitted half-life {h:.2} months, rho {:.5}",
                short_run::rho_of_half_life(h)
            );
            at(h).unwrap();
        }
    }
}
