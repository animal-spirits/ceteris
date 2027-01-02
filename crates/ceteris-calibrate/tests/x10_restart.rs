//! RFC 0371 switch-on test: under the border x10 shock with the default price rule and default
//! trade parameters, output restarts. With the clips of ADR 0106 (0.1 for non-storable goods,
//! 0.3 for storable ones) output reached 0 and a ledger balance passed i64 in step 60 on the CI
//! pack (docs/research/x10-restart-2026-11-30.md); one price clip of 0.3 for every good
//! (RFC 0371) removes the trap. It reads the tenth year net of parts (RFC 0728). Needs `CETERIS_PACK` set to the calibrated CI pack
//! (`scripts/pack-ci.sh`); run with `--release`.

#[path = "common/data.rs"]
mod data;

use std::panic::{AssertUnwindSafe, catch_unwind};

use ceteris_calibrate::{benchmark, shock};
use ceteris_core::sim::Sim;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_trade::market::Markets;

const TICKS: u32 = 120;
const BAND: f64 = 0.05;

#[test]
fn border_x10_output_restarts_under_one_price_clip() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let shocks = shock::parse("border 10\n", &codes, benchmark::n_goods(&pack).unwrap()).unwrap();
    let mut sim = Sim::new(
        benchmark::world(&pack, &shocks, None).unwrap(),
        schedule(),
        SEED,
    );
    // what the opening costs without the shock, whose border costs are in the other world's prices from the start
    let calm = benchmark::world(&pack, &[], None).unwrap();
    let (price, paid) = (&calm.markets.price, &calm.price_index);
    let everything = |m: &Markets| -> f64 { m.supply.iter().zip(price).map(|(q, p)| q * p).sum() };
    let (net, all) = (calm.net_output(price, paid), everything(&calm.markets));
    let mut year = 0.0;
    for t in 1..=TICKS {
        let step = catch_unwind(AssertUnwindSafe(|| sim.step()));
        assert!(step.is_ok(), "panic in step {t}");
        if t > TICKS - 12 {
            year += sim.world().net_output(price, paid) / (12.0 * net);
        }
    }
    eprintln!(
        "border x10: output net of parts {year:.4} of the opening's in the tenth year; everything made in month {TICKS} {:.4}",
        everything(&sim.world().markets) / all
    );
    assert!(
        (year - 1.0).abs() <= BAND,
        "output net of parts {year:.4} of the opening's in the tenth year, band {BAND}"
    );
}
