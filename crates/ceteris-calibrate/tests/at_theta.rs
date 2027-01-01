//! The search for good 2's theta rebuilds its kernels as a fresh build at that theta gives them.
#![allow(clippy::disallowed_methods)]

use std::path::Path;

use ceteris_calibrate::epsilon::{self, THETA_GOOD};
use ceteris_econ::EconInputs;
use ceteris_econ_io::PackInputs;
use ceteris_econ_io::export::write_inputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_reference::io::{self, Inputs};
use ceteris_trade::kernel::Kernel;
use ceteris_trade::params::TradeParams;

/// Both a province's own legs and the gateway masses count (#1529): the search once rebuilt only the crossings, and raised
/// their masses to the power too, so the theta it found depended on the one it began from.
#[test]
fn every_leg_is_the_one_of_a_build_at_that_theta() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let econ = EconInputs::from_pack_data(&graph, &dir).unwrap();
    let built = |theta: f64| -> Inputs {
        let mut trade = TradeParams::fitted();
        trade.theta[THETA_GOOD] = theta;
        let kernel = Kernel::build(&econ.network, &econ.weight, &econ.wedges, &trade);
        let out = tempfile::tempdir().unwrap();
        write_inputs(out.path(), &econ, &kernel, &Default::default(), &trade).unwrap();
        io::load(out.path()).unwrap()
    };
    let fresh = built(7.2);
    // at the theta it has, only the prices are recomputed
    let want = epsilon::at_theta(&fresh, THETA_GOOD, 7.2).unwrap();
    let got = epsilon::at_theta(&built(8.75), THETA_GOOD, 7.2).unwrap();
    let near = |name: &str, got: &[f64], want: &[f64]| {
        assert_eq!(got.len(), want.len());
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!(
                g == w || (g / w - 1.0).abs() < 1e-11,
                "{name} {i}: {g} is not {w}"
            );
        }
    };
    near("domestic", &got.domestic.k, &fresh.domestic.k);
    near("access", &got.access.k, &fresh.access.k);
    near("crossing", &got.crossing.k, &fresh.crossing.k);
    for p in 0..want.n_provinces() {
        near(
            "price",
            &[got.base_price[(p, THETA_GOOD)]],
            &[want.base_price[(p, THETA_GOOD)]],
        );
    }
}
