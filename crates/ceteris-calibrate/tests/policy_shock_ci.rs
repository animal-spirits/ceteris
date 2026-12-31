//! P5a gate item 2 on a calibrated pack (RFC 0451, ADRs 0619 to 0621, #1188), report-only: the
//! shock of ADR 0619 on the pack's largest floating economy, its responses over 48 months and
//! every criterion as scored. On the full pack this is the gate run.
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. `POLICY_SHOCK_K` sets the
//! members per arm ([`MEMBERS`] by default); `POLICY_SHOCK_SEEDS=5,27` runs those members
//! instead, which scores fewer than 32 and so cannot meet the item. `POLICY_SHOCK_GATE=p5b` runs the P5b
//! gate, with banks and the credit criterion (RFC 0504), and gives every country the United States' bank ratios where the
//! pack has no `econ_banks`; `both` runs one gate after the other on members whose limits, most of the time on a small
//! machine, are measured once. A gate whose members stop is reported, and the test fails at its end. Run with `--release
//! --ignored --nocapture`.
//!
//! What a gate would score with something else on: `POLICY_SHOCK_PRICES=clearing` for clearing prices in place of the price rule
//! (S01, #207), `POLICY_SHOCK_CRITICAL=1` for critical inputs alone in fixed proportions (S24, #1025), and `POLICY_SHOCK_EXTRA`
//! for sections beside the gate's own, comma-separated (#1904), or without one of them where a minus stands in front.
//! `FAST_TRADE=1` leaves out the slow answer of trade. A run on the defaults is
//! `POLICY_SHOCK_EXTRA=-section.consumption,-section.dear_money FAST_TRADE=1`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::policy_shock::{self, Gate, HORIZON, MEMBERS, OUTPUT_MEAN, Responses};
use ceteris_core::rng::Seed;
use ceteris_econ::edit::apply_edit;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;
use ceteris_trade::TradeParams;

/// The key of the score's bootstrap.
const SEED: Seed = Seed(0x0451);

fn mean_at(x: &[Vec<f64>], h: usize) -> f64 {
    x.iter().map(|m| m[h]).sum::<f64>() / x.len() as f64
}

fn print(r: &Responses) {
    eprintln!(
        "  h   output    prices    neer    credit   purchases   (ensemble mean, log difference)"
    );
    for h in (0..=HORIZON).filter(|h| h % 3 == 0 || *h < 3) {
        eprintln!(
            "  {h:<3} {:>8.5} {:>8.5} {:>8.5} {:>8.5} {:>8.5}",
            mean_at(&r.output, h),
            mean_at(&r.prices, h),
            mean_at(&r.fx, h),
            r.credit.as_ref().map_or(f64::NAN, |c| mean_at(c, h)),
            mean_at(&r.purchases, h)
        );
    }
    let lower = |m: &&Vec<f64>| m[OUTPUT_MEAN].iter().sum::<f64>() < 0.0;
    let (mean, met) = policy_shock::purchases_below(r, SEED);
    eprintln!(
        "  household purchases, mean of months 6 to 24: {mean:.5} met {met}, lower in {} of {} members (RFC 0640 D3)",
        r.purchases.iter().filter(lower).count(),
        r.purchases.len()
    );
}

#[test]
#[ignore = "gate measurement: run by hand with --release --nocapture on a calibrated pack (#1188)"]
fn policy_rate_shock_has_plausible_signs_and_lags() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    let gates: &[Gate] = match std::env::var("POLICY_SHOCK_GATE").as_deref() {
        Ok("p5b") => &[Gate::P5b],
        Ok("p5a") | Err(_) => &[Gate::P5a],
        Ok("both") => &[Gate::P5a, Gate::P5b],
        Ok(other) => panic!("POLICY_SHOCK_GATE is p5a, p5b or both, not {other}"),
    };
    if gates.contains(&Gate::P5b) && inputs.banks.is_none() {
        eprintln!(
            "no bank data in the pack: every country takes the United States' ratios of 2000"
        );
        let banks = ceteris_econ::fixture::united_states_banks();
        inputs.banks = Some(Arc::new(vec![Some(banks); inputs.n_countries()]));
    }
    assert!(inputs.steady.is_some(), "no calibrated steady state");
    let params = EconParams {
        clearing_prices: std::env::var("POLICY_SHOCK_PRICES").is_ok_and(|v| v == "clearing"),
        critical_inputs: std::env::var("POLICY_SHOCK_CRITICAL").is_ok_and(|v| v == "1"),
        ..EconParams::default()
    };
    let trade = if std::env::var_os("FAST_TRADE").is_none() {
        policy_shock::trade_params(&inputs)
    } else {
        inputs.trade_params()
    };
    let base = (params, trade);
    let inputs = Arc::new(inputs);
    let stopped: Vec<String> = gates
        .iter()
        .filter_map(|&gate| scored(&inputs, &base, gate).err())
        .collect();
    assert!(stopped.is_empty(), "{stopped:?}");
}

/// Runs and scores `gate`; the message of the first member that stops, if one does.
fn scored(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    gate: Gate,
) -> Result<(), String> {
    let extra = std::env::var("POLICY_SHOCK_EXTRA").unwrap_or_default();
    let extra: Vec<&str> = extra.split(',').filter(|s| !s.is_empty()).collect();
    let mut w = EconWorld::new(Arc::clone(inputs), base.0.clone(), base.1.clone());
    for e in &policy_shock::logs(0, gate, &extra).0 {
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
    let r = policy_shock::measure(
        inputs,
        base,
        &register_priors(),
        country,
        (gate, &extra),
        &seeds,
    )
    .inspect_err(|e| eprintln!("{gate:?} stopped: {e}"))?;
    eprintln!(
        "{gate:?}, country {country} of {}, {k} members per arm, {:.0} s",
        inputs.n_countries(),
        t.elapsed().as_secs_f64()
    );
    print(&r);
    let checks = policy_shock::score(&r, SEED, gate);
    for c in &checks {
        eprintln!("  {:?}: {:.5} met {}", c.criterion, c.value, c.met);
    }
    eprintln!("item 2 met: {}", policy_shock::met(&checks));
    Ok(())
}
