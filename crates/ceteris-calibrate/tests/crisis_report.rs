//! P5b gate: how often banking, currency and housing crises start in the model against the data (RFC 0614, spec 9.13),
//! and the cycles of credit and house prices (RFC 0616, spec 9.14), reported. On the full pack this is the gate run.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::crises::{self, Crisis, Watch};
use ceteris_calibrate::cycles::{self, Paths};
use ceteris_calibrate::policy_shock::SECTIONS;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// Members 0 to `MEMBERS` (4) for `YEARS` (20) with banks, homes, risk appetite and firms that open and close.
#[test]
#[ignore = "minutes; the P5b gate's report (#217)"]
fn crises_start_as_often_as_in_the_data() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let env = |name: &str, default: u64| {
        std::env::var(name).map_or(default, |v| v.parse().expect("a number"))
    };
    let (members, years) = (env("MEMBERS", 4), env("YEARS", 20));
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        println!("no bank data in the pack: every country takes the United States' ratios of 2000");
        let banks = Some(united_states_banks());
        inputs.banks = Some(Arc::new(vec![banks; inputs.n_countries()]));
    }
    let codes = benchmark::codes(&dir).unwrap();
    let inputs = Arc::new(inputs);
    let run = |member: u64| {
        let base = (EconParams::default(), inputs.trade_params());
        let mut sim = member_sim(&inputs, &base, &register_priors(), member).unwrap();
        let more = [
            "section.banks",
            "section.entry_exit",
            "section.housing",
            "section.risk_appetite",
        ];
        for s in SECTIONS.iter().chain(&more) {
            switch(sim.world_mut(), s, 1.0).unwrap();
        }
        let (mut watch, mut paths) = (Watch::default(), Paths::default());
        for month in 0..12 * years {
            if let Err(stop) = sim.step() {
                println!("member {member} stops in month {month}: {stop}");
                break;
            }
            watch.month(sim.world());
            paths.month(sim.world());
        }
        (watch, paths)
    };
    let (watches, paths): (Vec<Watch>, Vec<Paths>) = std::thread::scope(|s| {
        let runs: Vec<_> = (0..members).map(|m| s.spawn(move || run(m))).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let observed = |list: &[(&str, u16)], span| {
        [&codes[..], &[]].map(|c| 100.0 * crises::observed(list, c, span))
    };
    let kinds = [
        (Crisis::Banking, observed(&crises::BANKING, (2000, 2025))),
        (Crisis::Currency, observed(&crises::CURRENCY, (2000, 2017))),
        (Crisis::Housing, [100.0 * crises::BUSTS; 2]),
    ];
    println!(
        "starts a year per 100 countries: model by member; data for these countries and for all"
    );
    for (kind, data) in kinds {
        let model: Vec<String> = (watches.iter())
            .map(|w| format!("{:.2}", 100.0 * w.frequency(kind)))
            .collect();
        println!("{kind:?}: {} against {data:.2?}", model.join(" "));
        for (m, w) in watches.iter().enumerate() {
            let of: Vec<String> = (w.starts.iter())
                .filter(|s| s.kind == kind)
                .map(|s| format!("{} {}", codes[s.country], 2000 + s.month / 12))
                .collect();
            println!("  member {m}: {}", of.join(", "));
        }
    }
    println!("downturns: part of the time, mean quarters, median fall; model by member, then data");
    type Series = fn(&Paths) -> &Vec<Vec<f64>>;
    let series: [(&str, Series, _); 2] = [
        ("credit", |p| &p.credit, cycles::CREDIT),
        ("homes", |p| &p.homes, cycles::HOMES),
    ];
    for (name, of, data) in series {
        for p in &paths {
            println!("{name}: {:.3?}", cycles::downturns(of(p)));
        }
        println!("{name} in the data: {data:.3?}");
    }
}
