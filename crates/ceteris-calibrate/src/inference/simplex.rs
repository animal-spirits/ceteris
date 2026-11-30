//! Euclidean projection onto the probability simplex (Duchi et al. 2008) and least squares on it.

use ceteris_core::reduce::fixed_sum;

fn dot(a: &[f64], b: &[f64]) -> f64 {
    let v: Vec<f64> = a.iter().zip(b).map(|(x, y)| x * y).collect();
    fixed_sum(&v)
}

/// The point of `{w : w >= 0, sum w = 1}` nearest to `v`.
pub fn project(v: &[f64]) -> Vec<f64> {
    let mut u = v.to_vec();
    u.sort_by(|a, b| b.total_cmp(a));
    let (mut cum, mut theta) = (0.0, 0.0);
    for (j, &x) in u.iter().enumerate() {
        cum += x;
        let t = (cum - 1.0) / (j + 1) as f64;
        if x > t {
            theta = t;
        }
    }
    v.iter().map(|&x| (x - theta).max(0.0)).collect()
}

/// Minimiser over the simplex of `|a w - b|^2`, where `a` holds one column per weight, by
/// accelerated projected gradient (FISTA, Beck and Teboulle 2009) with step `1 / (2 |a|_F^2)`.
pub fn least_squares(a: &[Vec<f64>], b: &[f64], iterations: usize) -> Vec<f64> {
    let k = a.len();
    let squares: Vec<f64> = a.iter().map(|c| dot(c, c)).collect();
    let lipschitz = 2.0 * fixed_sum(&squares);
    let step = if lipschitz > 0.0 {
        1.0 / lipschitz
    } else {
        1.0
    };
    let mut w = vec![1.0 / k as f64; k];
    let mut z = w.clone();
    let mut t = 1.0;
    for _ in 0..iterations {
        let r: Vec<f64> = (0..b.len())
            .map(|i| {
                let col: Vec<f64> = (0..k).map(|j| a[j][i] * z[j]).collect();
                fixed_sum(&col) - b[i]
            })
            .collect();
        let moved: Vec<f64> = (0..k).map(|j| z[j] - step * 2.0 * dot(&a[j], &r)).collect();
        let next = project(&moved);
        let t_next = (1.0 + libm::sqrt(1.0 + 4.0 * t * t)) / 2.0;
        z = (0..k)
            .map(|j| next[j] + (t - 1.0) / t_next * (next[j] - w[j]))
            .collect();
        w = next;
        t = t_next;
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_lands_on_the_simplex() {
        assert_eq!(project(&[0.2, 0.3, 0.5]), vec![0.2, 0.3, 0.5]);
        assert_eq!(project(&[2.0, 0.0]), vec![1.0, 0.0]);
        let w = project(&[0.4, 0.4, -3.0]);
        assert!((w[0] - 0.5).abs() < 1e-15 && (w[1] - 0.5).abs() < 1e-15 && w[2] == 0.0);
    }

    #[test]
    fn least_squares_recovers_a_convex_combination() {
        let a = vec![
            vec![1.0, 0.0, 2.0],
            vec![0.0, 1.0, 1.0],
            vec![3.0, 3.0, 0.0],
        ];
        let b: Vec<f64> = (0..3)
            .map(|i| 0.2 * a[0][i] + 0.5 * a[1][i] + 0.3 * a[2][i])
            .collect();
        let w = least_squares(&a, &b, 5000);
        for (got, want) in w.iter().zip([0.2, 0.5, 0.3]) {
            assert!((got - want).abs() < 1e-6, "{w:?}");
        }
    }
}
