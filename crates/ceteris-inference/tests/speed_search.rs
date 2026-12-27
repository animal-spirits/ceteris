//! P9 Branch E2 calibration (spec 15.2, ADRs 0432 to 0436): the ensemble's five statistics on
//! the P2 fixture, and the pre-registered test of section 3 on the full pack (owner-side).

use std::path::PathBuf;
use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_econ::fixture::small_world;
use ceteris_econ::inputs::EconInputs;
use ceteris_econ::params::EconParams;
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_inference::speed_search::{Design, Ensemble, Evaluate, TARGETS, search};
use ceteris_inference::speed_shocks::Window;
use ceteris_trade::TradeParams;

/// The 20 economies of Ball, Leigh and Loungani (2017, Table 5), ADR 0435.
const OKUN_ECONOMIES: [&str; 20] = [
    "AUS", "AUT", "BEL", "CAN", "DNK", "FIN", "FRA", "DEU", "IRL", "ITA", "JPN", "NLD", "NZL",
    "NOR", "PRT", "ESP", "SWE", "CHE", "GBR", "USA",
];

#[test]
fn the_ensemble_gives_the_five_statistics_on_the_fixture() {
    let mut e = Ensemble {
        inputs: Arc::new(small_world()),
        base: (EconParams::default(), TradeParams::default()),
        us: 0,
        advanced: vec![Some(0), None],
        design: Design {
            months: 48,
            window: Window {
                fork: 12,
                months: 36,
            },
        },
    };
    let speeds = [0.05, 0.1, 0.1, 0.5, 0.3];
    let m = e.moments(&speeds, 2).unwrap();
    eprintln!("{m:#?}");
    let h = m.kappa2.expect("an inventory half-life");
    assert!(h.value.is_finite() && h.value > 0.0);
    let f = m.kappa1.expect("a price frequency");
    assert!(f.value > 0.0 && f.value < 1.0);
    assert!(m.okun_inside <= 1);
    // the same speeds and seeds give the same statistics
    assert_eq!(e.moments(&speeds, 2).unwrap(), m);
}

#[test]
#[ignore = "pack-gated E2 calibration; full pack on a larger host (owner-side)"]
fn each_speed_parameter_hits_its_moment_within_the_pre_registered_tolerance() {
    let Some(pack) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset (a calibrated pack)");
        return;
    };
    let graph = Pack::load(&pack, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &pack).unwrap();
    let trade = inputs.trade_params();
    let codes = benchmark::codes(&pack).unwrap();
    let index = |code: &str| codes.iter().position(|c| c == code);
    let start = [
        trade.kappa1,
        trade.kappa2,
        EconParams::default().kappa_w,
        EconParams::default().delta_w,
        EconParams::default().eta,
    ];
    let mut e = Ensemble {
        inputs: Arc::new(inputs),
        base: (EconParams::default(), trade),
        us: index("USA").expect("the pack has the US"),
        advanced: OKUN_ECONOMIES.iter().map(|c| index(c)).collect(),
        design: Design::default(),
    };
    let s = search(&mut e, start).unwrap();
    for (i, t) in TARGETS.iter().enumerate() {
        eprintln!(
            "{t}: {:.4} {:?} pass {}",
            s.speeds[i],
            s.moments.estimate(i),
            s.passed[i]
        );
    }
    eprintln!(
        "okun inside {} of 20; lab {:?}; {} ensembles",
        s.moments.okun_inside, s.lab, s.evaluations
    );
    assert!(s.misses().is_empty(), "misses: {:?}", s.misses());
}
