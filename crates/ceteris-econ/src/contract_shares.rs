//! Scarce local goods shared by contract (RFC 0667). With `section.contract_shares` on, the users of a local good that is short
//! divide the month's output in proportion to what each used at the opening, and what one does not need goes to the others. The
//! chain of [`crate::local`] gives every user the same share of what it needs for its capacity instead, so an enterprise that
//! wants to grow a hundredfold takes the power, the builders and the services that the makers of those three need of each
//! other, and the province falls to nothing.
//!
//! The opening uses no more of a local good than it makes. So where every maker can make a share x of its opening output, every
//! user has its part of x of each good at least, and makes x of its own opening output if it can: the province stays above zero.

use ceteris_core::real::Real;

use crate::local::{FIT, Province, split};
use crate::systems::SCARCEST;

/// The passes after which the shares give up. Each pass cuts outputs by a share of the last one's cut, which for
/// the inputs that local goods take of each other is well below one.
const PASSES: usize = 4096;

/// The share of its opening output below which a maker of a local good counts as making none: the outputs of the others fall to
/// its share, by a part of the way each pass, and what is left of a stock after years of cuts can be 1e-200.
const NOTHING: f64 = 1e-12;

/// What a province's local goods let it make, and who gets them.
pub struct Shares<T> {
    /// Each enterprise's output.
    pub outputs: Vec<T>,
    /// The units of local good j that user u draws from this tick's output, at `[u * n_local + j]`; 0 for a producer's own good.
    pub draws: Vec<T>,
    /// The local goods that set each enterprise's output below its cap, a bit per good j.
    pub missing: Vec<u64>,
}

/// The units each user may draw of a good of which `supply` is left, `users` its (user, uncovered need, contract): everything
/// where the needs fit, else its contract times the level at which the draws, none above its need, add up to `supply`. `None`
/// where they fit.
fn level<T: Real>(supply: T, users: &mut [(usize, T, f64)]) -> Option<T> {
    let need: T = users.iter().map(|u| u.1).sum();
    if need.value() <= supply.value() * (1.0 + FIT) {
        return None;
    }
    // the users whose need is the smallest part of their contract are met in full first
    let part = |u: &(usize, T, f64)| u.1.value() / u.2;
    users.sort_by(|a, b| part(a).total_cmp(&part(b)).then(a.0.cmp(&b.0)));
    // the contracts from each user on, summed from the last: taken off one by one, the rounding of the large ones would swamp
    // a small one that stays
    let mut rest: Vec<f64> = (users.iter().rev())
        .scan(0.0, |sum, u| {
            *sum += u.2;
            Some(*sum)
        })
        .collect();
    let mut left = supply;
    for u in users.iter() {
        let at = left / T::cst(rest.pop().expect("one sum per user"));
        if at.value() < part(u) {
            return Some(at);
        }
        left = left - u.1;
    }
    // rounding: every need is met
    None
}

/// The output that `held` units of local good j allow user u. Where the good binds in full, what they make; else its capacity
/// less the part phi of the shortage (ADR 0579). The first is not the second at phi = 1, which would lose a small output in
/// the rounding of its capacity.
fn allowed<T: Real>(p: &Province<T>, u: usize, j: usize, held: T) -> T {
    let (a, phi) = (T::cst(p.coef[u][j]), p.phi(u, j));
    if phi == 1.0 {
        held / a
    } else {
        p.cap[u] * (T::cst(1.0) - T::cst(phi) * (T::cst(1.0) - held / (a * p.cap[u])))
    }
}

/// The outputs and draws of province `p` with its scarce local goods shared by contract, `opening` each enterprise's output at
/// the opening. Outputs start at their caps and only fall: good by good, where the users need more than its producer leaves, each
/// is cut to what its stock and its part let it make, until every good fits. `None` where that takes more than [`PASSES`] passes,
/// and the chain's own fills serve.
pub fn share<T: Real>(p: &Province<T>, opening: &[f64]) -> Option<Shares<T>> {
    let (n, nl) = (p.cap.len(), p.n_local());
    let zero = T::cst(0.0);
    let maker = |u: usize| p.producer.contains(&Some(u));
    // a maker that makes next to nothing makes nothing
    let kept = |u: usize, y: T| {
        if maker(u) && y.value() < NOTHING * opening[u] {
            zero
        } else {
            y
        }
    };
    let mut y: Vec<T> = (p.cap.iter().enumerate())
        .map(|(u, &cap)| kept(u, cap))
        .collect();
    // the most that each user may draw of each good
    let mut most = vec![T::cst(f64::INFINITY); n * nl];
    let left = |y: &[T], j: usize| p.producer[j].map_or(zero, |m| T::cst(p.passed_on(j, m)) * y[m]);
    let mut settled = false;
    let mut users = Vec::with_capacity(n);
    for _ in 0..PASSES {
        let mut fits = true;
        for j in 0..nl {
            users.clear();
            for (u, &yu) in y.iter().enumerate() {
                let a = p.coef[u][j];
                let need = (T::cst(a) * yu - p.stock[u][j])
                    .max(zero)
                    .min(most[u * nl + j]);
                if a > 0.0 && need.value() > 0.0 {
                    users.push((u, need, a * opening[u]));
                }
            }
            let Some(at) = level(left(&y, j), &mut users) else {
                continue;
            };
            for &(u, need, contract) in &users {
                let part = at * T::cst(contract);
                if part.value() >= need.value() {
                    continue;
                }
                fits = false;
                most[u * nl + j] = part;
                y[u] = kept(u, y[u].min(allowed(p, u, j, p.stock[u][j] + part)));
            }
        }
        if fits {
            settled = true;
            break;
        }
    }
    if !settled {
        return None;
    }
    let missing = (0..n)
        .map(|u| {
            let least = y[u].value().max(NOTHING * opening[u]) * (1.0 + SCARCEST);
            (0..nl)
                .filter(|&j| {
                    y[u].value() < p.cap[u].value() && most[u * nl + j].value().is_finite()
                })
                .filter(|&j| allowed(p, u, j, p.stock[u][j] + most[u * nl + j]).value() <= least)
                .fold(0, |bits, j| bits | 1 << j)
        })
        .collect();
    let mut draws = vec![zero; n * nl];
    let (mut parts, mut out) = (Vec::new(), Vec::new());
    for j in 0..nl {
        let uses = |u: usize| (T::cst(p.coef[u][j]) * y[u]).value() > 0.0;
        parts.clear();
        parts.extend((0..n).filter(|&u| uses(u)).map(|u| {
            let (need, held) = (T::cst(p.coef[u][j]) * y[u], p.stock[u][j]);
            // as the shares counted it: held + most rounds a small part off beside a large stock
            let uncovered = (need - held).max(zero).min(most[u * nl + j]);
            (need, uncovered, need.min(held))
        }));
        out.resize(parts.len(), zero);
        split(left(&y, j), &parts, &mut out);
        for (u, &draw) in (0..n).filter(|&u| uses(u)).zip(&out) {
            draws[u * nl + j] = draw;
        }
    }
    Some(Shares {
        outputs: y,
        draws,
        missing,
    })
}

#[cfg(test)]
mod tests {
    use ceteris_core::rows::Rows;

    use super::*;
    use crate::local::fills;

    /// A province of `cap.len()` enterprises without stock, the first `coef.width()` of them the makers of its local goods.
    fn province(cap: &[f64], coef: Vec<[f64; 3]>) -> Province {
        Province::from_parts(
            cap.to_vec(),
            Rows::from_rows(3, coef.iter().map(|r| r.as_slice())),
            Rows::from_rows(3, coef.iter().map(|_| [0.0; 3])),
            vec![Some(0), Some(1), Some(2)],
            vec![0.0; 3],
        )
    }

    fn check(p: &Province, s: &Shares<f64>) {
        for j in 0..3 {
            let used: f64 = (0..p.cap.len()).map(|u| s.draws[u * 3 + j]).sum();
            assert!(
                used <= s.outputs[j] * (1.0 + 1e-11),
                "good {j}: {used} of {}",
                s.outputs[j]
            );
            for (u, y) in s.outputs.iter().enumerate() {
                let (draw, need) = (s.draws[u * 3 + j], p.coef[u][j] * y);
                assert!(
                    (draw - need).abs() <= 1e-9 * need,
                    "user {u}, good {j}: {draw} of {need}"
                );
            }
        }
    }

    /// A maker and a user of a scarce good that want the same as at the opening get the same share of it, and one that wants less
    /// than its part leaves the rest.
    #[test]
    fn a_shortage_is_shared_by_contract() {
        let coef = vec![
            [0.0; 3],
            [0.0; 3],
            [0.0; 3],
            [0.1, 0.0, 0.0],
            [0.1, 0.0, 0.0],
            [0.1, 0.0, 0.0],
        ];
        let p = province(&[1.0, 1.0, 1.0, 100.0, 10.0, 1.0], coef);
        let s = share(&p, &[3.0, 1.0, 1.0, 10.0, 10.0, 10.0]).unwrap();
        check(&p, &s);
        for (y, want) in s.outputs[3..].iter().zip([4.5, 4.5, 1.0]) {
            assert!((y - want).abs() < 1e-9, "{y} {want}");
        }
    }

    /// A user whose part is a billionth of the others' gets it to the last digits.
    #[test]
    fn a_small_part_is_exact() {
        let coef = (0..6)
            .map(|u| [if u < 3 { 0.0 } else { 0.3 }, 0.0, 0.0])
            .collect();
        let p = province(&[1.0, 1.0, 1.0, 1e3, 1.0, 1.0], coef);
        check(&p, &share(&p, &[3e9, 1.0, 1.0, 1.0, 3e9, 5e9]).unwrap());
        let users = &mut [(0, 1e3, 1.0), (1, 0.3, 3e9), (2, 0.3, 5e9)];
        let at = level(1.0, users).unwrap();
        let used: f64 = users.iter().map(|u| u.1.min(at * u.2)).sum();
        assert!((used - 1.0).abs() < 1e-15, "{used}");
    }

    /// A user whose large stock runs short by a little leaves one without a stock its part to the last digits.
    #[test]
    fn a_large_stock_takes_nothing_from_a_small_part() {
        let coef = (0..6)
            .map(|u| [if u < 3 { 0.0 } else { 0.03 }, 0.0, 0.0])
            .collect();
        let mut p = province(&[0.0152, 1.0, 1.0, 1636e3, 513e3, 0.19], coef);
        for (u, held) in [(3, 49_079.126_962_253_59), (4, 9e3)] {
            p.stock[u][0] = held;
        }
        let p = p.rebuilt();
        let s = share(&p, &[7e6, 1.0, 1.0, 11e6, 5e6, 8e6]).unwrap();
        let (draw, need) = (s.draws[5 * 3], 0.03 * s.outputs[5]);
        assert!((draw / need - 1.0).abs() < 1e-14, "{draw} of {need}");
    }

    /// Provinces whose makers' capacities are far from the opening's keep the share of it that their worst-off maker can make.
    /// Shared by need, some stop.
    #[test]
    fn no_province_stops() {
        let mut seed = 1u64;
        let mut draw = || {
            seed = (seed.wrapping_mul(6_364_136_223_846_793_005))
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let (mut stopped, mut alive) = (0, 0);
        for _ in 0..2000 {
            let opening: Vec<f64> = (0..6).map(|_| 1.0 + 9.0 * draw()).collect();
            // each good's users take at most what is made of it at the opening
            let weight: Vec<[f64; 3]> = (0..6)
                .map(|u| std::array::from_fn(|j| if u == j { 0.0 } else { draw() }))
                .collect();
            let coef = (0..6)
                .map(|u| {
                    std::array::from_fn(|j| {
                        let all: f64 = (0..6).map(|v| weight[v][j] * opening[v]).sum();
                        weight[u][j] * opening[j] / all
                    })
                })
                .collect();
            let cap: Vec<f64> = opening
                .iter()
                .map(|y| y * libm::pow(10.0, 24.0 * draw() - 16.0))
                .collect();
            let p = province(&cap, coef);
            let least = (0..3).map(|j| cap[j] / opening[j]).fold(1.0, f64::min);
            let least = if least < NOTHING { 0.0 } else { least };
            let s = share(&p, &opening).unwrap();
            check(&p, &s);
            alive += usize::from(least > 0.0);
            for u in 0..6 {
                let floor = cap[u].min(least * opening[u]);
                if u < 3 && cap[u] < NOTHING * opening[u] {
                    assert_eq!(s.outputs[u], 0.0);
                    continue;
                }
                assert!(
                    s.outputs[u] >= floor * (1.0 - 1e-9),
                    "{u}: {} {floor}",
                    s.outputs[u]
                );
            }
            let mut y = Vec::new();
            p.outputs(&fills(&p).fills, &mut y);
            stopped += usize::from(y.iter().all(|&y| y == 0.0));
        }
        println!("{stopped} of 2000 stop where every user gets the same share of its need");
        assert!(stopped > 100 && alive > 500);
    }
}
