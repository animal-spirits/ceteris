//! RFC 0371 switch-on test: under the border x10 shock with the default price rule and default
//! trade parameters, output restarts. At main the clips are asymmetric (ADR 0106: 0.1 for
//! non-storable goods, 0.3 for storable ones), output reaches 0 and a ledger balance passes i64
//! in step 60 on the CI pack (docs/research/x10-restart-2026-11-30.md). Ignored until RFC 0371
//! lands after the kernel freeze; landing removes the `ignore`. Needs `CETERIS_PACK` set to the
//! calibrated CI pack (`scripts/pack-ci.sh`); run with `--release`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use ceteris_calibrate::{benchmark, shock};
use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_trade::market::Markets;

const TICKS: u32 = 120;
const BAND: f64 = 0.05;

#[test]
#[ignore = "RFC 0371: fails at main (panic in step 60); remove when the price clip lands (#723)"]
fn border_x10_output_restarts_under_one_price_clip() {
    let Some(pack) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset (the calibrated CI pack)");
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("border 10\n", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    let mut sim = Sim::new(
        benchmark::world(&pack, &shocks, None).unwrap(),
        schedule(),
        SEED,
    );
    let base_price = sim.world().markets.price.clone();
    let output =
        |m: &Markets| -> f64 { m.supply.iter().zip(&base_price).map(|(q, p)| q * p).sum() };
    let y0 = output(&sim.world().markets);
    for t in 0..TICKS {
        let step = catch_unwind(AssertUnwindSafe(|| sim.step()));
        assert!(step.is_ok(), "panic in step {t}");
    }
    let ratio = output(&sim.world().markets) / y0;
    eprintln!("border x10: output at base prices {ratio:.4} of base after {TICKS} ticks");
    assert!(
        (ratio - 1.0).abs() <= BAND,
        "output at base prices {ratio:.4} of base after {TICKS} ticks, band {BAND}"
    );
}
