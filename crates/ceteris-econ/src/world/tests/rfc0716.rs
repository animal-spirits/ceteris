//! The tests of RFC 0716: prices that look at warehouses.

use super::*;

const SECTION: &str = "section.stocked_prices";

fn world(rho: f64) -> EconWorld {
    let trade = TradeParams {
        rho: vec![rho; ceteris_trade::N_CLASSES],
        ..TradeParams::default()
    };
    EconWorld::new(Arc::new(small_world()), EconParams::default(), trade)
}

/// The part of the gap left in each of `months` after a tenth is added to every stock, beside the same world without it.
fn gap_left(on: bool, rho: f64, months: usize) -> Vec<f64> {
    let runs = [false, true].map(|more| {
        let mut w = world(rho);
        crate::sections::switch(&mut w, SECTION, f64::from(u8::from(on))).unwrap();
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        if more {
            let w = sim.world_mut();
            let ng = w.inputs.n_goods();
            for i in 0..w.markets.inventory.len() {
                if w.markets.active[i] && w.inputs.goods.is_traded(i % ng) {
                    let more = 1.1 * w.markets.inventory[i];
                    w.set_stock(i / ng, i % ng, more);
                }
            }
        }
        (0..months)
            .map(|_| {
                sim.step().unwrap_or_else(|v| panic!("{v}"));
                sim.world().markets.inventory.iter().sum::<f64>()
            })
            .collect::<Vec<_>>()
    });
    let gaps: Vec<f64> = (runs[1].iter().zip(&runs[0]))
        .map(|(a, b)| a / b - 1.0)
        .collect();
    gaps.iter().map(|g| g / gaps[0]).collect()
}

/// Most of what is added to the stocks is gone after three years with the section on, with buyers who react at once and with slow ones,
/// and it stays without the section. The two years of the pre-registration are for the United States on the pack.
#[test]
fn stocks_go_back_to_their_target() {
    for rho in [1.0, 0.0224] {
        let (on, off) = (gap_left(true, rho, 60), gap_left(false, rho, 60));
        let half = on.iter().position(|&x| x < 0.5);
        assert!(
            half.is_some_and(|m| (6..=36).contains(&m)),
            "{rho}: {half:?}"
        );
        assert!(on[40..].iter().all(|x| x.abs() < 0.4), "{rho}: {on:?}");
        assert!(off.iter().all(|&x| x > 0.5), "{rho}: {off:?}");
    }
}

/// The stock term survives a snapshot and a change of the parameters, and it goes with the section.
#[test]
fn the_stock_term_comes_and_goes_with_the_section() {
    let mut w = world(0.0224);
    let without = w.layout.inventory_gain.clone();
    crate::sections::switch(&mut w, SECTION, 1.0).unwrap();
    let with = w.layout.inventory_gain.clone();
    let ng = w.inputs.n_goods();
    for (i, (a, b)) in with.iter().zip(&without).enumerate() {
        assert_eq!(*b, 0.0);
        assert_eq!(*a > 0.0, w.trade.coverage[i % ng] > 0.0, "{i}");
    }
    let (_, back) = round_trip(&w);
    assert_eq!(back.layout.inventory_gain, with);
    let faster = TradeParams {
        kappa1: 2.0 * w.trade.kappa1,
        ..w.trade.clone()
    };
    w.set_trade_params(faster);
    for (a, b) in w.layout.inventory_gain.iter().zip(&with) {
        assert!((a - 2.0 * b).abs() < 1e-12);
    }
    crate::sections::switch(&mut w, SECTION, 0.0).unwrap();
    assert_eq!(w.layout.inventory_gain, without);
}

/// With a calibration's elasticities no market's stock term is above its share of the limit for slow buyers, nor above what refills it.
#[test]
fn slow_buyers_hold_the_stock_term_back() {
    let mut inp = small_world();
    let n = inp.n_provinces() * inp.n_goods();
    let (e, eps) = (vec![3.9; n], vec![0.8; n]);
    let free = || [vec![f64::INFINITY; n], vec![f64::INFINITY; n]];
    inp.market_elasticity = Some(crate::inputs::MarketElasticity {
        demand: e.clone(),
        supply: eps.clone(),
        limit: free(),
        anchored_limit: free(),
        good_limit: free(),
        nominal_limit: free(),
        stock: [free(), free()],
        blocks: None,
    });
    let params = EconParams {
        eta: 0.1,
        ..EconParams::default()
    };
    let at = |rho: f64| {
        let trade = TradeParams {
            rho: vec![rho; ceteris_trade::N_CLASSES],
            ..TradeParams::default()
        };
        let k1 = price_gains(&inp, &params, &trade, None);
        let gains = stocked_gains(&inp, &params, &trade, None, &k1);
        (trade, (k1, gains))
    };
    let (_, (_, at_once)) = at(1.0);
    let (trade, (k1, slow)) = at(0.0224);
    let ng = inp.n_goods();
    for i in (0..n).filter(|i| trade.coverage[i % ng] > 0.0) {
        let cover = trade.coverage[i % ng];
        let limit = ceteris_trade::slow_stability::kappa2_limit_slow(
            e[i], 0.0224, params.eta, eps[i], cover, k1[i], 1.0,
        );
        assert!(slow[i] <= trade.gain_share * limit.unwrap() + 1e-12);
        assert!(slow[i] < at_once[i], "{i}: {} {}", slow[i], at_once[i]);
    }
}
