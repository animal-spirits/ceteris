//! The tests of RFCs 0647 and 0651: central banks start with foreign reserves, so a peg holds from the first month.

use super::*;
use crate::fx::RESERVES_START;
use crate::inputs::BankStart;
use crate::monetary::Regime;
use crate::sections::switch;
use crate::sfc::LedgerView;

pub(super) const SECTIONS: [&str; 3] = ["section.monetary", "section.currencies", "section.fx"];

/// Four countries with a currency each, the last pegged to the first's, and `sections` on.
pub(super) fn pegged(sections: [&str; 3]) -> EconWorld {
    pegged_with(sections, None)
}

/// [`pegged`] with the pegged bank's own reserves of the pack, over a year's output.
fn pegged_with(sections: [&str; 3], own: Option<f64>) -> EconWorld {
    let mut inputs = small_world();
    inputs.currencies = Some(crate::inputs::CurrencyMap {
        codes: (0..4).map(|c| format!("C{c}")).collect(),
        of_country: vec![0, 1, 2, 3],
        periods: Vec::new(),
    });
    let float = crate::fixture::TAYLOR_1993;
    let peg = BankStart {
        anchor: Some(0),
        irr_class: 1,
        reserves: own,
        ..float
    };
    inputs.monetary = Some(vec![float, float, float, peg]);
    let mut w = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    for s in sections {
        switch(&mut w, s, 1.0).unwrap();
    }
    w
}

fn reserves(w: &EconWorld) -> Vec<i128> {
    let cur = w.currencies.as_ref().unwrap();
    (cur.reserve.iter())
        .map(|&a| w.ledger.money_wide(a))
        .collect()
}

/// Every central bank but the numeraire's holds P280 of its area's yearly output, once, in whichever order the sections open.
#[test]
fn central_banks_start_with_reserves() {
    let w = pegged(SECTIONS);
    let numeraire = w.currencies.as_ref().unwrap().numeraire as usize;
    let output = crate::fx::nominal_output(&w);
    for (c, held) in reserves(&w).into_iter().enumerate() {
        let want = if c == numeraire {
            0.0
        } else {
            RESERVES_START * output[c]
        };
        let held = to_numeraire_wide(held);
        assert!((held - want).abs() <= to_numeraire_wide(1), "{held} {want}");
    }
    let other = pegged(["section.currencies", "section.fx", "section.monetary"]);
    assert_eq!(reserves(&other), reserves(&w));
    let mut again = w.clone();
    for s in SECTIONS {
        switch(&mut again, s, 1.0).unwrap();
    }
    assert_eq!(reserves(&again), reserves(&w));
}

/// RFC 0651: a bank whose own reserves are in the pack starts with those, none included, and the others with P280.
#[test]
fn a_central_bank_starts_with_its_own_reserves() {
    let others = reserves(&pegged(SECTIONS));
    for own in [0.25, 0.0] {
        let w = pegged_with(SECTIONS, Some(own));
        let held = reserves(&w);
        assert_eq!(held[..3], others[..3]);
        let want = own * crate::fx::nominal_output(&w)[3];
        assert!((to_numeraire_wide(held[3]) - want).abs() <= to_numeraire_wide(1));
    }
}

/// A peg whose currency is sold on balance holds on its reserves and falls without them, and the matrices close.
#[test]
fn a_peg_holds_on_its_first_reserves() {
    let w = pegged(SECTIONS);
    let cur = w.currencies.as_ref().unwrap();
    let (financier, mint) = (cur.financier[3], cur.mint[3]);
    let (reserve, issuer) = (cur.reserve[3], cur.mint[cur.numeraire as usize]);
    let output = crate::fx::nominal_output(&w)[3];
    let falls = |mut w: EconWorld| {
        // foreigners sell a hundredth of a year's output of the currency
        (w.ledger).transfer(MINT, mint, financier, to_minor(0.01 * output));
        let mut view = LedgerView::new(&w);
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        for _ in 0..6 {
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            let months = view.tick(sim.world()).unwrap();
            assert!(months.iter().all(|m| m.closes()));
        }
        let bank = &sim.world().monetary.as_ref().unwrap().banks[3];
        !matches!(bank.regime, Regime::HardPeg { .. })
    };
    let mut bare = w.clone();
    let held = bare.ledger.money_wide(reserve) as i64;
    bare.ledger.transfer(RESERVES, reserve, issuer, held);
    assert!(!falls(w));
    assert!(falls(bare));
}
