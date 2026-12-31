//! The tests of RFC 0700: parity follows the transfers.

use super::*;
use crate::fx::TRADE_ANSWER;
use crate::systems::TRANSFER_HALF_LIFE;

/// What counts as parity after a month, for the currencies of countries 2, 0 with 1, and 3: the first is the numeraire.
fn month(fade: Option<f64>) -> (Vec<f64>, EconWorld) {
    let mut inp = small_world();
    inp.countries.transfer = vec![0.02, -0.012, -0.013, 0.005];
    let mut w = EconWorld::new(Arc::new(inp), EconParams::default(), TradeParams::default())
        .with_currencies(vec![1, 1, 0, 2])
        .with_fx(0.1, 12.0);
    w.transfer_fade = fade;
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap();
    let w = sim.world().clone();
    let base = &w.currencies.as_ref().unwrap().fx.as_ref().unwrap().base;
    (base.clone(), w)
}

/// A month in which the transfers fade makes a currency cheaper by what its countries no longer get, over P341 times their trade with
/// others, and that of a country which pays dearer. Without the section parity stays.
#[test]
fn parity_follows_the_transfers() {
    let (still, _) = month(None);
    let (moved, w) = month(Some(1.0));
    let (inp, nc) = (w.inputs(), 4);
    let mut got = [0.0; 3];
    let of = [1, 1, 0, 2];
    for x in w.ledger.journal().iter().filter(|x| x.flow == TRANSFER) {
        for (account, sign) in [(x.to, 1.0), (x.from, -1.0)] {
            if let Some(&i) = inp.pops.province.get(account.0 as usize) {
                got[of[inp.country_of(i as usize)]] += sign * x.amount as f64 / MINOR_PER_UNIT;
            }
        }
    }
    let pairs = w.scratch.flows.mean().pair_value;
    let ng = pairs.len() / (nc * nc);
    let mut trade = [0.0; 3];
    for (k, v) in pairs.iter().enumerate() {
        let (from, to) = (of[k / ng / nc], of[k / ng % nc]);
        if from != to {
            trade[from] += v / 2.0;
            trade[to] += v / 2.0;
        }
    }
    let fades = 1.0 - libm::exp2(-1.0 / TRANSFER_HALF_LIFE);
    let cheaper = |a: usize| got[a] * fades / (TRADE_ANSWER * trade[a]);
    assert!(got[1] > 0.0 && got[0] < 0.0, "{got:?}");
    assert_eq!(moved[0], still[0]);
    for a in [1, 2] {
        let by = libm::log(moved[a] / still[a]);
        let want = cheaper(0) - cheaper(a);
        assert!((by / want - 1.0).abs() < 1e-3, "{a}: {by} {want}");
    }
    assert!(moved[1] < still[1]);
}
