//! The rational-expectations storage switch on one origin market (RFC 0419; ADRs 0537, 0538,
//! 0542): the steady state kept, the Deaton-Laroque asymmetry, conservation with spoilage
//! tallied, and the refusals.

use ceteris_trade::goods::p2::N as N_GOODS;
use ceteris_trade::{Goods, Markets, Rationing, ReStorage, TradeParams};

/// Agriculture, competitively stored (ADR 0091).
const AG: usize = 0;
/// Household demand's elasticity at agriculture's market (sigma, P41).
const E: f64 = 0.6;
/// Agriculture's shock a tick, sqrt(12) x 0.021 (Gouel and Legrand, Table 2; ADR 0536).
const SIGMA: f64 = 0.0727;

fn params() -> TradeParams {
    TradeParams {
        re_storage: Some(ReStorage {
            sigma: vec![SIGMA; N_GOODS],
            normal_gain: ReStorage::NORMAL_GAIN,
        }),
        ..TradeParams::default().with_storage()
    }
}

/// Agriculture's market at its steady state, the switch on at `p`.
fn market(p: &TradeParams) -> Markets {
    let mut m = Markets::new(1, &Goods::p2());
    m.active = (0..N_GOODS).map(|g| g == AG).collect();
    m.inventory[AG] = p.coverage[AG];
    m.supply[AG] = 1.0 + p.storage_loss[AG] * p.coverage[AG];
    m.enable_re_storage(p, &[E; N_GOODS]).unwrap();
    m
}

/// Ticks of the market under supply `q(t)` of its steady supply and household demand at E:
/// each tick's price, stock, sales and spoilage.
fn run(m: &mut Markets, p: &TradeParams, ticks: usize, q: impl Fn(usize) -> f64) -> Vec<[f64; 4]> {
    let q_star = 1.0 + p.storage_loss[AG] * p.coverage[AG];
    let mut fill = vec![[1.0; 2]; N_GOODS];
    let mut spoiled = vec![0.0; N_GOODS];
    (0..ticks)
        .map(|t| {
            let x = libm::log(m.price[AG]);
            m.supply[AG] = q_star * q(t);
            m.demand_int[AG] = 0.0;
            m.demand_hh[AG] = libm::exp(-E * x);
            m.store(p, &mut spoiled);
            m.clear(Rationing::Proportional, &mut fill);
            m.reprice(p, &[p.kappa1; N_GOODS], &[p.kappa2; N_GOODS], 0.0);
            [m.price[AG], m.inventory[AG], m.sales[AG], spoiled[AG]]
        })
        .collect()
}

/// ADR 0537: at S = s D and Q = Q_bar the target is s D, so the calibrated steady state is kept,
/// and the normal supply with it (ADR 0538).
#[test]
fn switch_keeps_the_steady_state() {
    let p = params();
    let mut m = market(&p);
    let q_star = m.supply[AG];
    for [price, stock, _, _] in run(&mut m, &p, 120, |_| 1.0) {
        assert!(libm::log(price).abs() < 1e-12, "price {price}");
        assert!(
            (stock / p.coverage[AG] - 1.0).abs() < 1e-12,
            "stock {stock}"
        );
    }
    let normal = m.re.as_ref().unwrap().normal[AG];
    assert!((normal / q_star - 1.0).abs() < 1e-12, "normal {normal}");
}

/// The largest |ln p| through a harvest of `shock` held `months` ticks, over 48.
fn peak(shock: f64, months: usize) -> f64 {
    let p = params();
    let mut m = market(&p);
    run(&mut m, &p, 48, |t| if t < months { shock } else { 1.0 })
        .iter()
        .map(|r| libm::log(r[0]).abs())
        .fold(0.0, f64::max)
}

/// ADR 0542 (Deaton and Laroque 1992): under the switch a 30% harvest cut held for a year
/// raises the price more than a 30% surplus held as long lowers it.
#[test]
fn switch_stockout_raises_price_more_than_surplus_lowers_it() {
    let (rise, fall) = (peak(0.7, 12), peak(1.3, 12));
    assert!(rise > fall, "rise {rise} fall {fall}");
}

/// ADR 0542: under the switch the stock moves only by supply, sales and spoilage, the spoilage
/// tallied each tick, through a cut and a surplus.
#[test]
fn switch_conserves_goods_with_spoilage_tallied() {
    let p = params();
    for shock in [0.7, 1.3] {
        let mut m = market(&p);
        let q_star = m.supply[AG];
        let mut stock = m.inventory[AG];
        for (t, [_, s, sold, spoiled]) in run(&mut m, &p, 48, |t| if t < 12 { shock } else { 1.0 })
            .into_iter()
            .enumerate()
        {
            let q = q_star * if t < 12 { shock } else { 1.0 };
            assert_eq!(spoiled, p.storage_loss[AG] * stock, "tick {t}");
            let want = stock - spoiled + q - sold;
            assert!(
                (s - want).abs() <= 1e-12 * want.abs().max(1.0),
                "tick {t}: {s} {want}"
            );
            assert!(s >= 0.0, "tick {t}: {s}");
            stock = s;
        }
    }
}

/// ADR 0537: the switch refuses a stored market without a positive elasticity, and one whose
/// speculative steady stock exceeds its cover (s rho < I_n: I_n 0.094 at E 0.3).
#[test]
fn switch_refuses_a_market_it_cannot_hold() {
    let p = params();
    let mut m: Markets = Markets::new(1, &Goods::p2());
    m.active = (0..N_GOODS).map(|g| g == AG).collect();
    let err = m.enable_re_storage(&p, &[0.0; N_GOODS]).unwrap_err();
    assert!(err.contains("elasticity 0"), "{err}");

    let mut coverage = p.coverage.clone();
    coverage[AG] = 0.05;
    let thin = TradeParams { coverage, ..p };
    let err = m.enable_re_storage(&thin, &[0.3; N_GOODS]).unwrap_err();
    assert!(err.contains("exceeds the cover"), "{err}");
    assert!(m.re.is_none());
}
