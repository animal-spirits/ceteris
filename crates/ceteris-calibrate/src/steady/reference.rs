//! Writer and reference-model helpers: number formatting, goods in flight and the reference
//! model's inputs at the calibrated point.

use super::*;

/// Python's `f"{x:.3e}"`.
pub fn sci(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return format!("{x}");
    }
    let s = format!("{x:.3e}");
    let (mantissa, exp) = s.split_once('e').expect("exponent notation");
    let (sign, digits) = exp.strip_prefix('-').map_or(("+", exp), |d| ("-", d));
    format!("{mantissa}e{sign}{digits:0>2}")
}

/// (buyers * G) rows of SLOTS: goods in flight at the start of a tick for buyers spending
/// `spend` (buyers, G) per month at `province`: j ticks ahead, one month of the shipments of
/// every arrival slot j or later.
pub fn in_flight(arrive: &[Mat], spend: &Mat, province: &[usize]) -> Vec<[f64; SLOTS]> {
    let mut out = Vec::with_capacity(spend.rows * spend.cols);
    for (b, &p) in province.iter().enumerate() {
        for g in 0..spend.cols {
            let mut row = [0.0; SLOTS];
            let mut acc = 0.0;
            for j in (0..SLOTS).rev() {
                let n = arrive[1 + j][(p, g)] * spend[(b, g)];
                acc = if j == SLOTS - 1 { n } else { acc + n };
                row[j] = acc;
            }
            out.push(row);
        }
    }
    out
}

/// The reference model's inputs at the calibrated point: A, VA0, L0, w0, the coefficients,
/// a_VA, the PIGL weights and the natural rates of `s` (labour clears at (1 - u*) L^s).
pub fn reference_inputs(inp: &Inputs, s: &Steady) -> Inputs {
    let mut out = inp.clone();
    out.ent_a.clone_from(&s.a);
    out.ent_va0.clone_from(&s.va0);
    out.ent_l0.clone_from(&s.l0);
    out.set_base_wages(&s.w0);
    out.u_star.clone_from(&s.u_star);
    out.calibrated_coef = Some(s.coef.clone());
    out.calibrated_a_va = Some(s.a_va.clone());
    out.calibrated_weights = Some(s.weights.clone());
    out.gamma = Some(s.gamma.clone());
    out
}

/// x of the reference model: ln p of the active cells, ln w0.
pub fn reference_point(inp: &Inputs, s: &Steady) -> Vec<f64> {
    let mut x: Vec<f64> = inp
        .active_cells()
        .iter()
        .map(|&i| libm::log(s.price.data[i]))
        .collect();
    x.extend(s.w0.iter().map(|w| libm::log(*w)));
    x
}
