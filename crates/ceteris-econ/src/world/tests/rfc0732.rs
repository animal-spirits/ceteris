//! The tests of RFC 0732: slow buyers leave a seller for what it can't deliver.

use super::*;

const RHO: f64 = 0.0224;

/// A slow world in its first month, with the country and good of its first active traded market.
fn at_market() -> (EconWorld, usize) {
    let mut w = slow_world(RHO);
    w.advance_kernel();
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let cell = (0..w.markets.price.len())
        .find(|&cell| cell % ng < nt && w.markets.active[cell])
        .unwrap();
    w.markets.demand_int.fill(2.0);
    w.markets.demand_hh.fill(1.0);
    w.scratch.fill.fill([1.0; 2]);
    let at = w.inputs.country_of(cell / ng) * ng + cell % ng;
    (w, at)
}

/// The cells of a country's sellers of a good.
fn sellers(w: &EconWorld, at: usize) -> Vec<usize> {
    let ng = w.inputs.n_goods();
    (0..w.markets.price.len())
        .filter(|&x| w.markets.active[x] && w.inputs.country_of(x / ng) * ng + x % ng == at)
        .collect()
}

fn fill(w: &mut EconWorld, at: usize, part: f64) {
    for cell in sellers(w, at) {
        w.scratch.fill[cell] = [part; 2];
    }
}

#[test]
fn a_month_with_every_order_filled_changes_nothing() {
    let (mut w, _) = at_market();
    let before = w.smooth.clone();
    w.leave_unserved();
    assert_eq!(w.smooth, before);
    // without the lag there is nothing that buyers hold
    let mut free = world();
    free.scratch.fill.fill([0.5; 2]);
    free.leave_unserved();
    assert!(free.smooth.is_empty());
}

#[test]
fn what_was_not_filled_leaves_at_once_and_comes_back_slowly() {
    let (mut w, at) = at_market();
    let start = w.smooth.clone();
    fill(&mut w, at, 0.5);
    w.leave_unserved();
    let gap = |w: &EconWorld| w.smooth[at] - start[at];
    assert!((gap(&w) + libm::log(2.0)).abs() < 1e-12, "{}", gap(&w));
    for (x, (a, b)) in w.smooth.iter().zip(&start).enumerate() {
        assert!(x == at || a == b);
    }
    // half of the gap is back after the half-life of the lag
    let months = (libm::log(0.5) / libm::log(1.0 - RHO)).round() as i32;
    for _ in 0..months {
        w.advance_kernel();
    }
    assert!((gap(&w) / libm::log(0.5) - 0.5).abs() < 0.01);
    // all sellers of the country weigh the same part less
    let of: Vec<f64> = (sellers(&w, at).iter())
        .map(|&x| w.weight_price[x] / w.markets.price[x])
        .collect();
    assert!(
        of.iter()
            .all(|d| *d > 1.0 && (d / of[0] - 1.0).abs() < 1e-12)
    );
}

/// The part is that of all its orders, those of enterprises and of households.
#[test]
fn the_part_is_of_all_orders() {
    let (mut w, at) = at_market();
    let start = w.smooth[at];
    for cell in sellers(&w, at) {
        w.scratch.fill[cell] = [0.25, 1.0];
    }
    w.leave_unserved();
    assert!((w.smooth[at] - start - libm::log(0.5)).abs() < 1e-12);
}

/// However long a seller has nothing, it keeps a thousandth of what its price asks for.
#[test]
fn a_seller_without_goods_can_come_back() {
    let (mut w, at) = at_market();
    let start = w.smooth[at];
    for _ in 0..240 {
        fill(&mut w, at, 0.0);
        w.leave_unserved();
        let gap = w.smooth[at] - start;
        assert!((gap - libm::log(1e-3)).abs() < 1e-9, "{gap}");
        w.advance_kernel();
    }
}
