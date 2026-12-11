//! The Krylov screen of a block's spectral radius (#1090): an Arnoldi factorization of the
//! block's linear tick and the eigenvalues of its Hessenberg matrix, whose largest modulus
//! estimates the map's spectral radius at a fraction of the power iteration's ticks. Ritz values
//! of a non-normal map can lie outside its spectrum, so `Block::stable_at` trusts only an estimate
//! well below the threshold (RFC 0447).
//! Every sum runs in index order, so the estimate is the same at every thread count (ADR 0097).

/// The fixed vectors tried after a breakdown before the estimate gives up.
pub const RESTART_TRIES: usize = 3;

/// The largest modulus of the Ritz values of `steps` Arnoldi steps (at most `dim`) of the
/// linear map `apply` (writing A x into its second argument) from `start` (Saad 2011, 6.3):
/// modified Gram-Schmidt applied twice, so each new vector is orthogonal to working precision,
/// and the eigenvalues of the Hessenberg matrix. Where a new vector's norm falls below 1e-12
/// before the last step the Krylov space is invariant, and its Ritz values would miss every mode
/// outside it, which the power iteration's rounding still reaches; the factorization goes on
/// from a fixed vector orthogonal to the basis, with a zero below the diagonal there, as
/// ARPACK restarts its Arnoldi factorization (dnaitr and dgetv0; Lehoucq, Sorensen and Yang
/// 1998). `None` where `start` is zero, where [`RESTART_TRIES`] vectors leave no part
/// orthogonal to the basis or where the QR iteration does not converge.
pub fn ritz_radius(
    dim: usize,
    steps: usize,
    start: &[f64],
    mut apply: impl FnMut(&[f64], &mut [f64]),
) -> Option<f64> {
    let m = steps.min(dim);
    let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    // scaled by its largest entry first, so that no finite start overflows or underflows
    let big = start.iter().fold(0.0, |a: f64, x| a.max(x.abs()));
    if big == 0.0 || m == 0 {
        return None;
    }
    let scaled: Vec<f64> = start.iter().map(|x| x / big).collect();
    let n0 = norm(&scaled);
    let mut basis: Vec<Vec<f64>> = Vec::with_capacity(m);
    basis.push(scaled.iter().map(|x| x / n0).collect());
    let mut h = vec![0.0; m * m];
    let mut w = vec![0.0; dim];
    let mut restarts = 0;
    for j in 0..m {
        apply(&basis[j], &mut w);
        for _ in 0..2 {
            for (i, v) in basis.iter().enumerate() {
                let c: f64 = w.iter().zip(v).map(|(a, b)| a * b).sum();
                h[i * m + j] += c;
                w.iter_mut().zip(v).for_each(|(a, b)| *a -= c * b);
            }
        }
        if j + 1 == m {
            break;
        }
        let next = norm(&w);
        if next < 1e-12 {
            let fresh = (0..RESTART_TRIES).find_map(|t| {
                let r = restarts + t + 1;
                let mut v: Vec<f64> = (0..dim).map(|i| crate::block::start(r * dim + i)).collect();
                for _ in 0..2 {
                    for b in &basis {
                        let c: f64 = v.iter().zip(b).map(|(a, b)| a * b).sum();
                        v.iter_mut().zip(b).for_each(|(a, b)| *a -= c * b);
                    }
                }
                let n = norm(&v);
                (n >= 1e-12).then(|| (t + 1, v.iter().map(|x| x / n).collect()))
            });
            let (tries, v) = fresh?;
            restarts += tries;
            basis.push(v);
            continue;
        }
        h[(j + 1) * m + j] = next;
        basis.push(w.iter().map(|x| x / next).collect());
    }
    let values = hessenberg_eigenvalues(h, m)?;
    Some(
        values
            .iter()
            .map(|&(x, y)| (x * x + y * y).sqrt())
            .fold(0.0, f64::max),
    )
}

/// The eigenvalues (real, imaginary) of the upper Hessenberg matrix `a` (row-major, n x n), by
/// the shifted QR iteration of EISPACK's hqr (Wilkinson and Reinsch 1971; Press et al. 2007,
/// 11.6.4); `None` if a value has not split off after 30 iterations.
pub fn hessenberg_eigenvalues(mut a: Vec<f64>, n: usize) -> Option<Vec<(f64, f64)>> {
    if n == 0 {
        return Some(Vec::new());
    }
    let ix = |i: isize, j: isize| (i as usize) * n + j as usize;
    let mut out = vec![(0.0, 0.0); n];
    let mut anorm = 0.0;
    for i in 0..n {
        for j in i.saturating_sub(1)..n {
            anorm += a[i * n + j].abs();
        }
    }
    let sign = |a: f64, b: f64| if b >= 0.0 { a.abs() } else { -a.abs() };
    let mut nn = n as isize - 1;
    let mut t = 0.0;
    while nn >= 0 {
        let mut its = 0;
        loop {
            let mut l = nn;
            while l > 0 {
                let mut s = a[ix(l - 1, l - 1)].abs() + a[ix(l, l)].abs();
                if s == 0.0 {
                    s = anorm;
                }
                if a[ix(l, l - 1)].abs() <= f64::EPSILON * s {
                    a[ix(l, l - 1)] = 0.0;
                    break;
                }
                l -= 1;
            }
            let mut x = a[ix(nn, nn)];
            if l == nn {
                out[nn as usize] = (x + t, 0.0);
                nn -= 1;
            } else {
                let mut y = a[ix(nn - 1, nn - 1)];
                let mut w = a[ix(nn, nn - 1)] * a[ix(nn - 1, nn)];
                if l == nn - 1 {
                    let p = 0.5 * (y - x);
                    let q = p * p + w;
                    let mut z = q.abs().sqrt();
                    x += t;
                    if q >= 0.0 {
                        z = p + sign(z, p);
                        out[(nn - 1) as usize] = (x + z, 0.0);
                        out[nn as usize] = (if z != 0.0 { x - w / z } else { x + z }, 0.0);
                    } else {
                        out[nn as usize] = (x + p, -z);
                        out[(nn - 1) as usize] = (x + p, z);
                    }
                    nn -= 2;
                } else {
                    if its == 30 {
                        return None;
                    }
                    if its == 10 || its == 20 {
                        t += x;
                        for i in 0..=nn {
                            a[ix(i, i)] -= x;
                        }
                        let s = a[ix(nn, nn - 1)].abs() + a[ix(nn - 1, nn - 2)].abs();
                        x = 0.75 * s;
                        y = x;
                        w = -0.4375 * s * s;
                    }
                    its += 1;
                    let (mut p, mut q, mut r) = (0.0, 0.0, 0.0);
                    let mut m = nn - 2;
                    while m >= l {
                        let z = a[ix(m, m)];
                        let rr = x - z;
                        let ss = y - z;
                        p = (rr * ss - w) / a[ix(m + 1, m)] + a[ix(m, m + 1)];
                        q = a[ix(m + 1, m + 1)] - z - rr - ss;
                        r = a[ix(m + 2, m + 1)];
                        let s = p.abs() + q.abs() + r.abs();
                        p /= s;
                        q /= s;
                        r /= s;
                        if m == l {
                            break;
                        }
                        let u = a[ix(m, m - 1)].abs() * (q.abs() + r.abs());
                        let v = p.abs()
                            * (a[ix(m - 1, m - 1)].abs() + z.abs() + a[ix(m + 1, m + 1)].abs());
                        if u <= f64::EPSILON * v {
                            break;
                        }
                        m -= 1;
                    }
                    for i in m..nn - 1 {
                        a[ix(i + 2, i)] = 0.0;
                        if i != m {
                            a[ix(i + 2, i - 1)] = 0.0;
                        }
                    }
                    let mut k = m;
                    while k < nn {
                        if k != m {
                            p = a[ix(k, k - 1)];
                            q = a[ix(k + 1, k - 1)];
                            r = if k + 1 != nn {
                                a[ix(k + 2, k - 1)]
                            } else {
                                0.0
                            };
                            x = p.abs() + q.abs() + r.abs();
                            if x != 0.0 {
                                p /= x;
                                q /= x;
                                r /= x;
                            }
                        }
                        let s = sign((p * p + q * q + r * r).sqrt(), p);
                        if s != 0.0 {
                            if k == m {
                                if l != m {
                                    a[ix(k, k - 1)] = -a[ix(k, k - 1)];
                                }
                            } else {
                                a[ix(k, k - 1)] = -s * x;
                            }
                            p += s;
                            x = p / s;
                            y = q / s;
                            let z = r / s;
                            q /= p;
                            r /= p;
                            for j in k..=nn {
                                let mut pp = a[ix(k, j)] + q * a[ix(k + 1, j)];
                                if k + 1 != nn {
                                    pp += r * a[ix(k + 2, j)];
                                    a[ix(k + 2, j)] -= pp * z;
                                }
                                a[ix(k + 1, j)] -= pp * y;
                                a[ix(k, j)] -= pp * x;
                            }
                            let mmin = if nn < k + 3 { nn } else { k + 3 };
                            for i in l..=mmin {
                                let mut pp = x * a[ix(i, k)] + y * a[ix(i, k + 1)];
                                if k + 1 != nn {
                                    pp += z * a[ix(i, k + 2)];
                                    a[ix(i, k + 2)] -= pp * r;
                                }
                                a[ix(i, k + 1)] -= pp * q;
                                a[ix(i, k)] -= pp;
                            }
                        }
                        k += 1;
                    }
                }
            }
            if l + 1 >= nn {
                break;
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The companion matrix of the monic polynomial with coefficients `c` (c[0] + c[1] x + ...),
    /// upper Hessenberg: ones on the subdiagonal, -c in the last column.
    fn companion(c: &[f64]) -> Vec<f64> {
        let n = c.len();
        let mut a = vec![0.0; n * n];
        for i in 1..n {
            a[i * n + i - 1] = 1.0;
        }
        for (i, &ci) in c.iter().enumerate() {
            a[i * n + n - 1] = -ci;
        }
        a
    }

    fn sorted(mut v: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        v
    }

    #[test]
    fn roots_of_a_companion_matrix() {
        // (x - 1)(x - 2)(x - 3)(x + 0.5)(x^2 + 1) = x^6 - 5.5 x^5 + 9 x^4 - 6 x^3 + 5 x^2 - 0.5 x - 3
        let c = [-3.0, -0.5, 5.0, -6.0, 9.0, -5.5];
        let got = sorted(hessenberg_eigenvalues(companion(&c), 6).unwrap());
        let want = [
            (-0.5, 0.0),
            (0.0, -1.0),
            (0.0, 1.0),
            (1.0, 0.0),
            (2.0, 0.0),
            (3.0, 0.0),
        ];
        for (g, w) in got.iter().zip(want) {
            assert!(
                (g.0 - w.0).abs() < 1e-9 && (g.1 - w.1).abs() < 1e-9,
                "{got:?}"
            );
        }
    }

    #[test]
    fn a_rotation_has_unit_modulus() {
        // a rotation by 0.3 radians scaled by 0.97, above a 1 x 1 block of 0.5
        let (c, s) = (0.97 * libm::cos(0.3), 0.97 * libm::sin(0.3));
        let a = vec![c, -s, 1.0, s, c, 2.0, 0.0, 0.0, 0.5];
        let got = hessenberg_eigenvalues(a, 3).unwrap();
        let max = got
            .iter()
            .map(|&(x, y)| (x * x + y * y).sqrt())
            .fold(0.0, f64::max);
        assert!((max - 0.97).abs() < 1e-12, "{got:?}");
    }

    #[test]
    fn ritz_radius_finds_a_dominant_eigenvalue() {
        // diagonal map with one eigenvalue 1.5 and the rest spread over [0, 1)
        let dim = 300;
        let d: Vec<f64> = (0..dim)
            .map(|i| if i == 17 { 1.5 } else { i as f64 / dim as f64 })
            .collect();
        let start: Vec<f64> = (0..dim).map(|i| 1.0 + (i % 7) as f64).collect();
        let r = ritz_radius(dim, 60, &start, |x, y| {
            y.iter_mut()
                .zip(x)
                .zip(&d)
                .for_each(|((y, x), d)| *y = d * x)
        })
        .unwrap();
        assert!((r - 1.5).abs() < 1e-10, "{r}");
    }

    #[test]
    fn ritz_radius_restarts_past_an_invariant_start() {
        // the start is an eigenvector of 0.75 and the map has 1.5 off its space: the space
        // breaks down after one step, and the restart finds 1.5
        let mut start = vec![1.0; 10];
        start[9] = 0.0;
        let r = ritz_radius(10, 5, &start, |x, y| {
            y.iter_mut().zip(x).for_each(|(y, x)| *y = 0.75 * x);
            y[9] = 1.5 * x[9];
        })
        .unwrap();
        assert!((r - 1.5).abs() < 1e-12, "{r}");
        assert_eq!(
            ritz_radius(10, 5, &[0.0; 10], |x, y| y.copy_from_slice(x)),
            None
        );
    }

    #[test]
    fn ritz_radius_takes_a_start_whose_squares_overflow() {
        for big in [1e200, 1e-200] {
            let r = ritz_radius(1, 1, &[big], |x, y| y[0] = 1.5 * x[0]);
            assert_eq!(r, Some(1.5), "{big}");
        }
    }
}
