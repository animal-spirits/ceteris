//! Stages 1, 2 and 4 at the data state, which the border friction and distance cost fits
//! evaluate at.

use super::*;

/// Stages 1, 2 and 4 at the data state, which the border friction and distance cost fits evaluate
/// at: the calibration's passes with the buyer prices held at the data state's
/// (`Inputs::base_price`, posted prices 1). Traded spending E (P, G) of households (transfers
/// included, ADR 0100) and enterprises at the data's output values, with the tariff rebates of
/// that spending at stage 2's origin prices and the PIGL weights inverted at the buyer prices on
/// the balanced final demand (ADR 0318), settled to [`PASS_TOL`] (the calibrated weights, if any,
/// are kept); and the sales value V / (1 + delta s) (P, G) of traded origins, their output value
/// less the spoilage it replaces (ADR 0091). The inputs' own border friction is the state's.
pub fn data_state_spending(inp: &Inputs, limits: Limits) -> Result<(Mat, Mat), CalibrationError> {
    let d = data_state_spending_from(inp, limits, None)?;
    Ok((d.spend, d.sales))
}

/// The data state of [`data_state_spending`] with the scalings' log weights and their stop rules.
pub struct DataState {
    pub spend: Mat,
    pub sales: Mat,
    /// The last pass's scaling's ln w, which later evaluations start from (RFC 0361 D5).
    pub log_weight: Mat,
    /// Each pass's scaling's stop tolerance and sweeps. The last tolerance is [`SINKHORN_TOL`].
    pub tols: Vec<f64>,
    pub sweeps: Vec<usize>,
}

/// [`data_state_spending`] with the first scaling started from log weights `start` (a function of
/// the caller's arguments alone, ADR 0097). Non-final scalings stop at a tolerance tied to the
/// pass change as [`calibrate_from`]'s do (pass 1 at [`INNER_TOL_MAX`]); the state returns only
/// from a pass whose change is at most [`PASS_TOL`] and whose scaling ran at [`SINKHORN_TOL`]
/// (RFC 0361 D6).
pub fn data_state_spending_from(
    inp: &Inputs,
    limits: Limits,
    start: Option<&Mat>,
) -> Result<DataState, CalibrationError> {
    let setup = Setup::new(inp)?;
    let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
    let traded = &inp.traded;
    // traded goods at their base buyer prices, local goods at p_c (ADR 0098)
    let q = inp.base_price.clone();
    let ones = Mat::filled(n_p, n_g, 1.0);
    let m = Model::physical(inp)?;
    let sales = setup.sales_data();
    let mut lw: Option<Mat> = start.cloned();
    let mut rebate = vec![0.0; n_c];
    let mut change = f64::NAN;
    let (mut tols, mut sweeps) = (vec![], vec![]);
    // weights inverted at prices 1 would let every cost in q, another class's distance cost
    // included, move households off the data's final demand shares
    let mut weights = match &inp.calibrated_weights {
        Some(w) => w.clone(),
        None => inp.pigl_weights_at(&q)?,
    };
    let mut y_local = setup.local_start()?;
    let mut ras_start: Option<Vec<f64>> = None;
    let mut history: Vec<(usize, [f64; 3])> = Vec::new();
    // Anderson mixing of the passes' fixed point, as the calibration has it: plain passes contract
    // a few percent each on the pack (RFC 0355 D4). Prices are fixed, so q drops out of the mix.
    let mut state = State {
        n_p,
        n_c,
        traded: traded.clone(),
        sigma: inp.within_sigma(),
        rebate_unit: 0.0,
        scale_unit: block_unit(&weights.scale),
        level: q.clone(),
        split: weights.gov.rows > 0,
    };
    let (mut zs, mut fs): (Vec<Vec<f64>>, Vec<Vec<f64>>) = (Vec::new(), Vec::new());
    for _ in 0..limits.max_passes {
        let (hh, spend_int, spend) =
            setup.pass_spending(&rebate, &q, &weights, &mut y_local, limits.max_local)?;
        // stage 2 at this spending: who pays which tariff follows the solved origin prices, not
        // posted prices 1, where imports and so duties are several times the calibrated ones
        let tol = if change.is_finite() {
            inner_tol(change)
        } else {
            INNER_TOL_MAX
        };
        let scaling = sinkhorn_plateau(
            &m,
            &spend,
            &sales,
            lw.as_ref(),
            limits.max_sweeps,
            tol,
            limits.newton,
        )?;
        tols.push(tol);
        sweeps.push(scaling.sweeps);
        let l = &scaling.log_weight;
        let price = Mat::from_fn(n_p, n_g, |p, g| {
            if traded[g] && inp.active[p][g] {
                (-l[(p, g)] / inp.theta[g]).exp()
            } else {
                1.0
            }
        });
        let duty = m.flows(&price, &ones, &m.sourcing(&price)).tariff;
        lw = Some(scaling.log_weight);
        let duty_bill = Mat::from_fn(n_p, n_g, |p, g| duty[(p, g)] * spend[(p, g)]).row_sums();
        let rebate_new = bincount(&inp.province_country, duty_bill, n_c);
        let weights_new = if inp.calibrated_weights.is_some() {
            weights.clone()
        } else {
            let (w, ras) =
                setup.demand_weights(&hh, &spend_int, &duty, &q, ras_start.as_deref())?;
            ras_start = Some(ras.b);
            w
        };
        let parts = [
            relative(&rebate_new, &rebate),
            relative(&weights_new.scale, &weights.scale),
            relative(&weights_new.omega.data, &weights.omega.data),
        ];
        change = py_max(parts);
        if change <= PASS_TOL && tol == SINKHORN_TOL {
            return Ok(DataState {
                spend,
                sales,
                log_weight: lw.expect("set by this pass"),
                tols,
                sweeps,
            });
        }
        history.push((scaling.sweeps, parts));
        if state.rebate_unit == 0.0 {
            state.rebate_unit = block_unit(&rebate_new);
        }
        let z = state.pack(&q, &rebate, &weights);
        let fz: Vec<f64> = state
            .pack(&q, &rebate_new, &weights_new)
            .iter()
            .zip(&z)
            .map(|(f, z)| f - z)
            .collect();
        if zs.len() > ANDERSON_MEMORY {
            zs.remove(0);
            fs.remove(0);
        }
        zs.push(z);
        fs.push(fz.clone());
        if fs.len() > 1 {
            let (dz, df) = (diffs(&zs), diffs(&fs));
            let gamma = lstsq(&df, &fz)?;
            let f = state.pack(&q, &rebate_new, &weights_new);
            (_, rebate, weights) = state.unpack(&mix(&f, &dz, &df, &gamma));
        } else {
            (rebate, weights) = (rebate_new, weights_new);
        }
    }
    // the last passes' sweeps and change of rebates, weights' scale and omega: shrinking or cycling
    let tail = history
        .iter()
        .rev()
        .take(6)
        .rev()
        .map(|(sw, c)| format!("{sw} sweeps [{}, {}, {}]", sci(c[0]), sci(c[1]), sci(c[2])))
        .collect::<Vec<_>>()
        .join("; ");
    Err(format!(
        "the data state's rebates and weights did not settle in {} passes; last passes: {tail}",
        limits.max_passes
    )
    .into())
}
