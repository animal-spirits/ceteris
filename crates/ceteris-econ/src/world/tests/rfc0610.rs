//! The tests of RFC 0610: a capital buffer that a scenario sets for a country's banks.

use super::rfc0589::{book, on, united_states};
use super::rfc0597::{run, world};
use super::*;
use crate::banks::PREMIUM;
use crate::edit::{EditError, apply_edit};

fn buffer(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    apply_edit(w, &one_off_edit(target, v))
}

/// Banks under a buffer charge P222 of it more at once and for as long as it stands, build the capital out of profit, and drop the premium
/// when it is released.
#[test]
fn a_buffer_raises_capital_and_the_cost_of_loans() {
    let calm = run(world(), 6);
    let mut w = calm.clone();
    buffer(&mut w, "capital_buffer.0", 0.01).unwrap();
    let ratio = |w: &EconWorld| {
        let b = book(w, 0);
        b.equity[0] as f64 / b.loans[0] as f64
    };
    let first = run(w.clone(), 7);
    let b = book(&first, 0);
    assert!(
        (b.premium[0] - 0.01 * PREMIUM).abs() < 5e-5,
        "{:?}",
        b.premium
    );
    let later = run(w, 66);
    let b = book(&later, 0);
    // 34.5% of the gap a year makes 88% of it in five, and the loans it is a ratio to fall as firms order less (RFC 0646): 95%, and
    // never more than the buffer
    let built = ratio(&later) - ratio(&run(calm, 66));
    assert!((0.0080..0.0100).contains(&built), "{built}");
    assert_eq!(b.premium[0], 0.01 * PREMIUM);
    assert_eq!(book(&later, 1).buffer, 0.0);
    let (_, back) = round_trip(&later);
    assert_eq!(back.banks, later.banks);
    let mut released = later;
    buffer(&mut released, "capital_buffer.0", 0.0).unwrap();
    // what is left is the little that growing loans leave a sound bank short of (RFC 0597),
    // as borrowers come back
    let left = book(&run(released, 67), 0).premium[0];
    assert!(left < 2e-4, "{left}");
}

/// Loans and orders fall below those of a twin without the buffer.
#[test]
fn a_buffer_lowers_investment() {
    let calm = run(world(), 6);
    let mut w = calm.clone();
    buffer(&mut w, "capital_buffer.0", 0.03).unwrap();
    let orders = |w: &EconWorld| {
        let c = w.capital.as_ref().unwrap();
        let of = &w.inputs.enterprises.province;
        (c.order.iter().enumerate())
            .filter(|(j, _)| w.inputs.country_of(of[j / c.classes] as usize) == 0)
            .map(|(_, x)| x)
            .sum::<f64>()
    };
    let fall = orders(&run(w, 30)) / orders(&run(calm, 30)) - 1.0;
    assert!((-0.02..-0.0005).contains(&fall), "{fall}");
}

#[test]
fn a_buffer_needs_banks_and_a_value_in_range() {
    let mut bare = crate::world::tests::world();
    assert_eq!(
        buffer(&mut bare, "capital_buffer.0", 0.01),
        Err(EditError::NeedsSection {
            target: "capital_buffer.0".into(),
            needs: "section.banks".into(),
        })
    );
    let mut w = on(united_states());
    // the last country has no banks
    let last = format!("capital_buffer.{}", w.inputs.n_countries() - 1);
    for (target, v) in [
        (last.as_str(), 0.01),
        ("capital_buffer.99", 0.01),
        ("capital_buffer.0", -0.01),
        ("capital_buffer.0", 0.9),
        ("capital_buffer.0", f64::NAN),
    ] {
        let refused = Err(EditError::OutOfRange(target.into()));
        assert_eq!(buffer(&mut w, target, v), refused);
    }
    assert_eq!(book(&w, 0).buffer, 0.0);
}
