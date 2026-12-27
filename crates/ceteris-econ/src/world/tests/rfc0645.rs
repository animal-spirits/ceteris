//! The test of RFC 0645: buyers leave an origin whose price rises at the pace at which they leave one behind a tariff.

use crate::world::prices::{next_smoothed_price, sourcing_weight_price};

/// After `n` months of a price `rise` times as high, the quantity weight has made `1 - (1 - rho)^n` of its way in logs, for a
/// rise of a hundredth and of a hundred times, up or down, as a crossing's weight does behind a tariff; so spending on an origin
/// does not go on rising with its price.
#[test]
fn a_price_moves_sourcing_as_a_tariff_does_at_any_size() {
    let (theta, rho) = (4.0, 1.0 - libm::exp2(-1.0 / 30.6));
    for rise in [1.01, 100.0, 0.01] {
        let mut weight = next_smoothed_price(2.0, theta, rho, None);
        let start = weight;
        for n in 1..=24 {
            weight = next_smoothed_price(2.0 * rise, theta, rho, Some(weight));
            let made = (start - weight) / ((theta + 1.0) * libm::log(rise));
            let want = 1.0 - libm::pow(1.0 - rho, f64::from(n));
            assert!((made - want).abs() < 1e-12, "{rise} {n}: {made} {want}");
        }
    }
    let spending = |months: u32| {
        let held = (0..months).fold(next_smoothed_price(1.0, theta, rho, None), |w, _| {
            next_smoothed_price(100.0, theta, rho, Some(w))
        });
        libm::pow(sourcing_weight_price(100.0, theta, held), -theta)
    };
    assert!((spending(0) - 100.0).abs() < 1e-9);
    assert!(spending(12) < 1.0, "{}", spending(12));
}
