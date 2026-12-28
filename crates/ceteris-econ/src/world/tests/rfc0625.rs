//! The tests of RFC 0625: exporters post prices in the numeraire or the second currency and seldom change them.

use super::rfc0597::{run, world};
use super::*;
use crate::sections::switch;

/// Countries 0 and 1 share the currency 1, country 3 floats alone as currency 2, country 2 has the numeraire. Exporters who lose
/// orders do not cut the price of their unsold stock here (`section.markdowns`), which would hide how slowly posted prices move.
fn open(on: bool) -> EconWorld {
    let mut w = world().with_currencies(vec![1, 1, 0, 2]);
    switch(&mut w, "section.markdowns", 0.0).unwrap();
    if on {
        switch(&mut w, "section.export_prices", 1.0).unwrap();
    }
    w
}

/// What country 3 sells abroad in month `ticks` after its currency rises by a quarter, units and value in the numeraire, over the
/// same without the rise.
fn exports_after(on: bool, ticks: u32) -> [f64; 2] {
    let calm = run(open(on), 6);
    let mut dear = calm.clone();
    dear.currencies.as_mut().unwrap().e[2] *= 1.25;
    let sold = |w: EconWorld| {
        let w = run(w, ticks);
        let mut sum = [0.0; 2];
        for (g, r) in w.scratch.sourced.iter().enumerate() {
            let crossings = &w.kernel.good(g).crossings;
            for (a, &from) in w.inputs.network.gateway_country.iter().enumerate() {
                for j in crossings.row(a).filter(|_| from == 3) {
                    sum[0] += r.crossing_units[j];
                    sum[1] += r.crossing_value[j];
                }
            }
        }
        sum
    };
    let (a, b) = (sold(dear), sold(calm));
    [a[0] / b[0], a[1] / b[1]]
}

/// A dearer currency costs buyers abroad months of prices that stand still, and then the same sales as when every price moves
/// with it.
#[test]
fn a_dearer_currency_reaches_buyers_abroad_over_months() {
    let ([posted, value], [at_once, _]) = (exports_after(true, 1), exports_after(false, 1));
    assert!((0.85..0.95).contains(&posted), "{posted}");
    assert!((0.25..0.35).contains(&at_once), "{at_once}");
    // the price itself, value over units, has moved by a ninth of the way
    let price = value / posted - 1.0;
    assert!((0.02..0.03).contains(&price), "{price}");
    let [year, _] = exports_after(true, 12);
    assert!((0.45..0.65).contains(&year), "{year}");
}

/// The first month's prices are those at home, and until the rates or prices at home move nothing differs.
#[test]
fn a_first_month_is_the_same_with_posted_prices() {
    let (on, off) = (run(open(true), 1), run(open(false), 1));
    assert_eq!(on.output, off.output);
    assert_eq!(on.markets.price, off.markets.price);
    assert_ne!(
        run(open(true), 12).markets.price,
        run(open(false), 12).markets.price
    );
}

/// The section needs currencies, and shares that follow prices at once.
#[test]
fn it_needs_currencies_and_prompt_sourcing() {
    use crate::edit::EditError;
    let open = |w: &mut EconWorld| switch(w, "section.export_prices", 1.0);
    assert!(matches!(
        open(&mut world()),
        Err(EditError::NeedsSection { .. })
    ));
    let mut slow = world().with_currencies(vec![1, 1, 0, 2]);
    slow.trade.rho[0] = 0.5;
    assert!(matches!(open(&mut slow), Err(EditError::Excludes { .. })));
}

/// A run read back from its snapshot goes on as if it had not stopped.
#[test]
fn a_run_resumes_from_its_snapshot() {
    let w = run(open(true), 6);
    let bytes = canonical(0, &w);
    let (_, read) = decode_canonical_with(&bytes, |d| {
        ceteris_core::sim::State::restore(&open(false), d)
    })
    .unwrap();
    assert_eq!(read.export_prices, w.export_prices);
    assert_eq!(canonical(0, &run(read, 6)), canonical(0, &run(w, 6)));
}

/// Country 3 joins the currency that countries 0 and 1 price in: its posted prices convert, and what buyers pay does not move.
#[test]
fn an_entrant_prices_in_its_new_currency() {
    let mut w = run(open(true), 6);
    w.currencies.as_mut().unwrap().e[1] = 1.2;
    let was = w.export_prices.clone().unwrap();
    assert_eq!(was.invoice[..3], [1, 1, 0]);
    w.export_prices.as_mut().unwrap().invoice[3] = 0;
    w.enter_union(3, 0);
    let now = w.export_prices.as_ref().unwrap();
    assert_eq!(now.invoice[3], 1);
    let nt = w.inputs.goods.traded;
    for (a, b) in now.posted.iter().zip(&was.posted).skip(3 * nt) {
        assert!((a * 1.2 - b).abs() <= 1e-12 * b, "{a} {b}");
    }
    assert_eq!(now.posted[..3 * nt], was.posted[..3 * nt]);
    run(w, 6);
}
