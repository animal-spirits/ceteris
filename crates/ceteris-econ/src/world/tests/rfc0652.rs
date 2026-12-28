//! The tests of RFC 0652: in a frictionless run with `section.output_target` a local good is made to order.

use super::rfc0597::run;
use super::rfc0649::squeezed;

/// What the local goods' enterprises make over what their markets sell, and the part of the workers who have a job, in each of
/// the months after the households' money has gone.
fn after(on: f64) -> Vec<(f64, f64)> {
    let (mut w, _) = squeezed(on);
    (0..12)
        .map(|_| {
            w = run(w.clone(), 1);
            let (nt, ng) = (w.inputs.goods.traded, w.inputs.n_goods());
            let mut worth = [0.0; 2];
            for i in 0..w.inputs.n_provinces() {
                for e in w.layout.enterprises(i) {
                    let g = usize::from(w.inputs.enterprises.good[e]);
                    if g >= nt {
                        worth[0] += w.output[e] * w.markets.price[i * ng + g];
                    }
                }
                for g in nt..ng {
                    worth[1] += w.markets.sales[i * ng + g] * w.markets.price[i * ng + g];
                }
            }
            let jobs: f64 = w.employment.iter().sum();
            (worth[0] / worth[1], jobs)
        })
        .collect()
}

#[test]
fn a_service_is_made_to_order_while_all_have_work() {
    for (month, ((on, jobs), (off, all))) in after(1.0).into_iter().zip(after(0.0)).enumerate() {
        assert!((jobs / all - 1.0).abs() < 1e-9, "{month}: {jobs} {all}");
        if month < 9 {
            assert!(on - 1.0 < 0.9 * (off - 1.0), "{month}: {on} {off}");
        }
    }
}
