//! New Keynesian closure of the household block: income `Z = Y`, bonds in zero net supply
//! (`A = 0`), NKPC, Taylor rule in log rates and Fisher `1 + r_t = exp(i_(t-1) - pi_t)`.

use super::jacobian::HouseholdJacobians;
use super::matrix::{Mat, ge_response};

#[derive(Clone, Copy, Debug)]
pub struct NkParams {
    pub beta: f64,
    pub kappa: f64,
    pub phi_pi: f64,
    pub phi_y: f64,
}

/// Responses of output and inflation to a Taylor-rule shock path `v`, at a steady state with
/// zero inflation and real rate `r_ss`.
pub fn monetary_response(
    jac: &HouseholdJacobians,
    p: NkParams,
    r_ss: f64,
    v: &[f64],
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let n = v.len();
    let id = Mat::identity(n);
    let lag = Mat::shift(n, 1);
    let lead = Mat::shift(n, -1);
    // dr = (1 + r_ss) (L di - dpi), di = phi_pi dpi + phi_y dY + dv.
    let gross = 1.0 + r_ss;
    let dr_dy = lag.scale(gross * p.phi_y);
    let dr_dpi = lag.scale(p.phi_pi).sub(&id).scale(gross);
    let dr_dv = lag.scale(gross);

    let a_y = jac.a_r.mul(&dr_dy).add(&jac.a_z);
    let a_pi = jac.a_r.mul(&dr_dpi);
    let a_v = jac.a_r.mul(&dr_dv);
    let nk_y = id.scale(-p.kappa);
    let nk_pi = id.sub(&lead.scale(p.beta));
    let nk_v = Mat::zeros(n, n);

    let h_u = Mat::block(&[vec![a_y, a_pi], vec![nk_y, nk_pi]]);
    let h_z = Mat::block(&[vec![a_v], vec![nk_v]]);
    let g = ge_response(&h_u, &h_z)?;
    let dy = g.row_block(0, n).mul_vec(v);
    let dpi = g.row_block(1, n).mul_vec(v);
    Ok((dy, dpi))
}

/// Gali (2015, ch. 3) closed form for an AR(1) shock `v_t = rho^t`, with `sigma = 1 / eis`:
/// `Y_t = -(1 - beta rho) Lambda v_t`, `pi_t = -kappa Lambda v_t`.
pub fn gali_closed_form(p: NkParams, eis: f64, rho: f64, n: usize) -> (Vec<f64>, Vec<f64>) {
    let sigma = 1.0 / eis;
    let lambda =
        1.0 / ((1.0 - p.beta * rho) * (sigma * (1.0 - rho) + p.phi_y) + p.kappa * (p.phi_pi - rho));
    let v: Vec<f64> = (0..n).map(|t| rho.powi(t as i32)).collect();
    let y = v
        .iter()
        .map(|x| -(1.0 - p.beta * rho) * lambda * x)
        .collect();
    let pi = v.iter().map(|x| -p.kappa * lambda * x).collect();
    (y, pi)
}
