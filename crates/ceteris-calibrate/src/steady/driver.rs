//! The calibration driver: the passes to the fixed point, then stages 3 and 5.

use super::*;

/// The steady state of ADR 0089 (module documentation) at natural rates `u_star` (C,).
/// `progress` gets one line per pass.
pub fn calibrate(
    inp: &Inputs,
    u_star: &[f64],
    progress: &mut dyn FnMut(&str),
) -> Result<Steady, CalibrationError> {
    calibrate_with(inp, u_star, Limits::default(), progress)
}

/// [`calibrate`] with explicit iteration caps, from the buyer prices of the data state.
pub fn calibrate_with(
    inp: &Inputs,
    u_star: &[f64],
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<Steady, CalibrationError> {
    // traded goods at their base buyer prices, local goods at p_c (ADR 0098)
    let start = inp.base_price.clone();
    calibrate_from(inp, u_star, limits, &start, progress)
}

/// [`calibrate_with`] from buyer prices `start` (P, G) in place of the data state's: the passes
/// begin at these q (local goods' are read as given). The fixed point does not depend on the
/// start where the calibration is unique (ADR 0106, `calibration_unique_from_eight_starts`).
pub fn calibrate_from(
    inp: &Inputs,
    u_star: &[f64],
    limits: Limits,
    start: &Mat,
    progress: &mut dyn FnMut(&str),
) -> Result<Steady, CalibrationError> {
    let t0 = Instant::now();
    if !inp.trends.is_zero() {
        return Err(
            "nonzero trends (ADR 0243) need the moving-reference stage 5, not built".into(),
        );
    }
    if inp.base_price.data.iter().any(|p| !p.is_finite()) {
        return Err("a traded good is unreachable at some province".into());
    }
    if (start.rows, start.cols) != (inp.n_provinces(), inp.n_goods())
        || start.data.iter().any(|&p| !(p.is_finite() && p > 0.0))
    {
        return Err("start prices must be positive and finite, one per province and good".into());
    }
    let coverage = inp
        .coverage
        .as_ref()
        .ok_or("the inputs carry no coverage")?;
    // the block map at the inputs' P02, theta and storage parameters (ADR 0091), the rest at
    // the defaults; the structural digest pins the storage parameters to the calibration's.
    // Theta reaches the limits through the money-anchored rule's own gain (ADR 0575): a fitted
    // pack runs at its fitted good-2 theta, so the stored limits are measured there (#1051)
    let default = TradeParams::default();
    let per_good = |v: &[f64], fallback: &[f64]| -> Vec<f64> {
        (0..fallback.len())
            .map(|g| v.get(g).copied().unwrap_or(fallback[g]))
            .collect()
    };
    let st = &inp.storage;
    let zero = vec![0.0; default.goods.n()];
    let trade = TradeParams {
        // P01 times P150 as exported, which is P01 at the run's P150 of 1; local goods have none
        theta: (0..default.goods.n())
            .map(|g| match inp.theta.get(g) {
                Some(&t) if t > 0.0 => t,
                _ => default.theta[g],
            })
            .collect(),
        coverage: per_good(coverage, &zero),
        storage_loss: per_good(&inp.storage_loss, &zero),
        storage_cost: per_good(&st.cost, &default.storage_cost),
        speculation: per_good(&st.speculation, &default.speculation),
        convenience: per_good(&st.convenience, &default.convenience),
        // inputs built without storage parameters keep the defaults
        storage_gain: if st.speculation.is_empty() {
            default.storage_gain
        } else {
            st.gain
        },
        // the block limits under the storage switch of an export made under it (RFC 0419 D7)
        re_storage: st.re.as_ref().map(|(sigma, normal_gain)| ReStorage {
            sigma: sigma.clone(),
            normal_gain: *normal_gain,
        }),
        ..default
    };
    trade.check_storage()?;
    let m = Model::physical(inp)?;
    let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
    let (ep, eg) = (&inp.ent_province, &inp.ent_good);
    let n_e = eg.len();
    let traded = &inp.traded;
    let traded_e: Vec<bool> = eg.iter().map(|&g| traded[g]).collect();
    let setup = Setup::new(inp)?;
    let (a_e, a_va) = (setup.a_e.clone(), setup.a_va.clone());
    let c = &inp.province_country;
    let kp = &inp.pop_province;
    let sigma_within = inp.within_sigma();
    let omega_total = inp.omega.row_sums();
    let om = Mat::from_fn(n_c, n_g, |k, g| inp.omega[(k, g)] / omega_total[k]);
    let sales_data = setup.sales_data();
    let origin = |p: usize, g: usize| inp.active[p][g] && traded[g];
    let theta: Vec<f64> = (0..n_g)
        .map(|g| if traded[g] { inp.theta[g] } else { 1.0 })
        .collect();
    // local goods stay at their country's price level p_c (ADR 0098)
    let local_price = inp.data_state_price();

    let mut q = start.clone();
    let mut rebate = vec![0.0; n_c];
    let mut ras_start: Option<Vec<f64>> = None;
    let mut balanced = None;
    let mut y_local = setup.local_start()?;
    let mut weights = inp.pigl_weights()?;
    let mut state = State {
        n_p,
        n_c,
        traded: traded.clone(),
        sigma: sigma_within.clone(),
        rebate_unit: 0.0,
        scale_unit: block_unit(&weights.scale),
        level: local_price.clone(),
        split: weights.gov.rows > 0,
    };
    let mut lw: Option<Mat> = None;
    let mut history: Vec<Pass> = Vec::new();
    let (mut zs, mut fs): (Vec<Vec<f64>>, Vec<Vec<f64>>) = (Vec::new(), Vec::new());
    let mut best_change = f64::INFINITY;
    let ones = Mat::filled(n_p, n_g, 1.0);
    let mut settled = None;
    let mut change = f64::NAN;
    for passes in 1..=limits.max_passes {
        let (hh, spend_int, spend) =
            setup.pass_spending(&rebate, &q, &weights, &mut y_local, limits.max_local)?;

        // the scaling need only be as exact as the pass it feeds is settled
        let tol = if change.is_finite() {
            inner_tol(change)
        } else {
            SINKHORN_TOL
        };
        let scaling = sinkhorn_with(
            &m,
            &spend,
            &sales_data,
            lw.as_ref(),
            limits.max_sweeps,
            Stop { tol, plateau: None },
            limits.accel,
            limits.newton,
        )?;
        let log_weight = scaling.log_weight.clone();
        let mut top = vec![f64::NEG_INFINITY; n_g];
        for p in 0..n_p {
            for (g, t) in top.iter_mut().enumerate() {
                let x = if origin(p, g) {
                    log_weight[(p, g)]
                } else {
                    f64::NEG_INFINITY
                };
                *t = np_max(*t, x);
            }
        }
        let raw = Mat::from_fn(n_p, n_g, |p, g| {
            if !traded[g] {
                local_price[(p, g)]
            } else if origin(p, g) {
                (-(log_weight[(p, g)] - top[g]) / theta[g]).exp()
            } else {
                0.0
            }
        });
        let index_weights = Mat::from_fn(n_p, n_g, |p, g| om[(c[p], g)] * hh.base[p]);
        let raw_index = m.sourcing(&raw).index;
        let (mut mass, mut level) = (vec![0.0; n_g], vec![0.0; n_g]);
        for p in 0..n_p {
            for g in 0..n_g {
                let index = if traded[g] { raw_index[(p, g)] } else { 1.0 };
                mass[g] += index_weights[(p, g)];
                level[g] += index_weights[(p, g)] * index;
            }
        }
        // Each traded good's part of the index is 1, so the index over traded goods is 1 (local
        // goods keep p_c, ADR 0098). A good without final demand has no weight in the index:
        // its price level stays as solved.
        let level: Vec<f64> = (0..n_g)
            .map(|g| divide_where(level[g], mass[g], mass[g] > 0.0, 1.0))
            .collect();
        let price = Mat::from_fn(n_p, n_g, |p, g| {
            raw[(p, g)] / if traded[g] { level[g] } else { 1.0 }
        });
        let src = m.sourcing(&price);
        let q_new = Mat::from_fn(n_p, n_g, |p, g| {
            if traded[g] {
                src.index[(p, g)]
            } else {
                local_price[(p, g)]
            }
        });
        let duty = m.flows(&price, &ones, &src).tariff;
        let duty_bill = Mat::from_fn(n_p, n_g, |p, g| duty[(p, g)] * spend[(p, g)]).row_sums();
        let rebate_new = bincount(c, duty_bill, n_c);
        let (weights_new, ras) =
            setup.demand_weights(&hh, &spend_int, &duty, &q, ras_start.as_deref())?;
        ras_start = Some(ras.b.clone());

        change = py_max([
            relative(&rebate_new, &rebate),
            relative(&q_new.data, &q.data),
            relative(&weights_new.scale, &weights.scale),
            relative(&weights_new.omega.data, &weights.omega.data),
            if state.split {
                relative(&weights_new.gov.data, &weights.gov.data)
                    .max(relative(&weights_new.inv.data, &weights.inv.data))
            } else {
                0.0
            },
        ]);
        let parts = [
            ("rebate", worst_cell(&rebate_new, &rebate), 1),
            ("price", worst_cell(&q_new.data, &q.data), n_g),
            (
                "pigl scale",
                worst_cell(&weights_new.scale, &weights.scale),
                1,
            ),
            (
                "pigl omega",
                worst_cell(&weights_new.omega.data, &weights.omega.data),
                weights.omega.cols,
            ),
        ];
        let (name, (_, cell), width) = parts
            .iter()
            .fold(parts[0], |m, x| if x.1.0 > m.1.0 { *x } else { m });
        let at = if width > 1 {
            format!("row {} good {}", cell / width, cell % width)
        } else {
            format!("index {cell}")
        };
        history.push(Pass {
            pass: passes,
            change,
            sweeps: scaling.sweeps,
            sinkhorn_residual: scaling.residual,
            column_factor: ras.column_factor.clone(),
        });
        let (lo, hi) = ras
            .column_factor
            .iter()
            .fold((f64::INFINITY, 0.0f64), |(lo, hi), &f| {
                (lo.min(f), hi.max(f))
            });
        progress(&format!(
            "pass {passes}: change {}, sinkhorn {} sweeps, residual {}, ras factors {lo:.3} to {hi:.3}, \
             moves most: {name} {at}",
            sci(change),
            scaling.sweeps,
            sci(scaling.residual)
        ));
        lw = Some(log_weight);
        if change <= PASS_TOL {
            (rebate, q, weights) = (rebate_new, q_new, weights_new);
            settled = Some((passes, price, src, top));
            balanced = Some((ras, scaling.r));
            break;
        }
        // Anderson mixing of the passes' fixed point (prices, rebates, r and the PIGL weights).
        if state.rebate_unit == 0.0 {
            state.rebate_unit = block_unit(&rebate_new);
        }
        let z = state.pack(&q, &rebate, &weights);
        let f = state.pack(&q_new, &rebate_new, &weights_new);
        let fz: Vec<f64> = f.iter().zip(&z).map(|(f, z)| f - z).collect();
        if limits
            .outer_restart
            .is_some_and(|k| change > k * best_change)
        {
            zs.clear();
            fs.clear();
        }
        best_change = best_change.min(change);
        if zs.len() > ANDERSON_MEMORY {
            zs.remove(0);
            fs.remove(0);
        }
        zs.push(z);
        fs.push(fz.clone());
        if fs.len() > 1 {
            let (dz, df) = (diffs(&zs), diffs(&fs));
            let gamma = lstsq(&df, &fz)?;
            (q, rebate, weights) = state.unpack(&mix(&f, &dz, &df, &gamma));
        } else {
            (rebate, q, weights) = (rebate_new, q_new, weights_new);
        }
    }
    let Some((passes, price, src, top)) = settled else {
        return Err(CalibrationError::NotSettled {
            passes: limits.max_passes,
            change,
        });
    };
    let lw = lw.expect("a pass ran");
    let (ras, r) = balanced.expect("the settled pass balanced");
    if let Some(&g) = ras.held.first() {
        return Err(format!(
            "final demand balance: at the settled passes good {g} has final demand but its world \
             sales do not exceed its intermediate use"
        )
        .into());
    }

    let v = setup.settle(&rebate, &q, &weights, &y_local, limits.max_local)?;
    let va0: Vec<f64> = a_va.iter().zip(&v).map(|(a, v)| a * v).collect();
    let hh = setup.households(&v, &rebate, &q, &weights);
    let mut spend_int = setup.input_spending(&v);
    for p in 0..n_p {
        for g in (0..n_g).filter(|&g| !traded[g]) {
            spend_int[(p, g)] = 0.0;
        }
    }

    let own: Vec<f64> = (0..n_e)
        .map(|e| {
            if traded_e[e] {
                price[(ep[e], eg[e])]
            } else {
                local_price[(ep[e], eg[e])]
            }
        })
        .collect();
    let output: Vec<f64> = v.iter().zip(&own).map(|(v, o)| v / o).collect();
    let s_l = &setup.s_l;
    let bill = bincount(ep, s_l.iter().zip(&va0).map(|(s, va)| s * va), n_p);
    let w0: Vec<f64> = (0..n_p)
        .map(|p| bill[p] / ((1.0 - u_star[c[p]]) * inp.labour_supply[p]))
        .collect();
    let mask = |g: usize| if traded[g] { 1.0 } else { 0.0 };
    let arrive: Vec<Mat> = arrivals(&m, &src)
        .into_iter()
        .map(|a| Mat::from_fn(n_p, n_g, |p, g| a[(p, g)] * mask(g)))
        .collect();
    let mut alpha = arrive[0].clone();
    let mut timed = Mat::from_fn(n_p, n_g, |p, g| 0.0 * arrive[0][(p, g)]);
    for (slot, a) in arrive.iter().enumerate().skip(1) {
        for i in 0..alpha.data.len() {
            alpha.data[i] += a.data[i];
            timed.data[i] += slot as f64 * a.data[i];
        }
    }
    let lead = Mat::from_fn(n_p, n_g, |p, g| {
        divide_where(timed[(p, g)], alpha[(p, g)], alpha[(p, g)] > 0.0, 0.0)
    });
    let mut supply = Mat::zeros(n_p, n_g);
    for e in 0..n_e {
        supply[(ep[e], eg[e])] += output[e];
    }
    let orders_of = |spend: &Mat| {
        let o = m.flows(&price, spend, &src).orders;
        Mat::from_fn(n_p, n_g, |p, g| o[(p, g)] * mask(g))
    };
    let orders = [orders_of(&spend_int), orders_of(&hh.spend_hh)];
    let spend_traded = Mat::from_fn(n_p, n_g, |p, g| {
        if traded[g] {
            spend_int[(p, g)] + hh.spend_hh[(p, g)]
        } else {
            0.0
        }
    });
    let demand_elasticity = elasticity::demand(&m, &src, &spend_traded);
    let supply_elasticity = elasticity::supply(inp, s_l, &a_va)?;
    let ent_spend = Mat::from_fn(
        n_e,
        n_g,
        |e, g| {
            if traded[g] { a_e[(e, g)] * v[e] } else { 0.0 }
        },
    );
    let min_log10_relative_weight = (0..n_g)
        .map(|g| {
            traded[g].then(|| {
                let low = (0..n_p).fold(f64::INFINITY, |lo, p| {
                    let x = if origin(p, g) {
                        lw[(p, g)] - top[g]
                    } else {
                        f64::INFINITY
                    };
                    np_min(lo, x)
                });
                low / LN_10
            })
        })
        .collect();
    let info = Info {
        column_factor: ras.column_factor.clone(),
        balance_residual: (0..n_g)
            .map(|g| if traded[g] { r[g] - 1.0 } else { 0.0 })
            .collect(),
        balance_mu: ras.mu - 1.0,
        passes,
        pass_history: history,
        min_log10_relative_weight,
        seconds: t0.elapsed().as_secs_f64(),
    };
    let coef = Mat::from_fn(n_e, n_g, |e, k| a_e[(e, k)] * own[e] / q[(ep[e], k)]);
    let l0 = (0..n_e).map(|e| s_l[e] * va0[e] / w0[ep[e]]).collect();
    let pop_wage: Vec<f64> = (0..kp.len())
        .map(|k| setup.wage_share[k] * bill[kp[k]])
        .collect();
    let pop_transfer = (0..kp.len())
        .map(|k| hh.spending[k] - hh.income[k])
        .collect();
    let pop_pipeline = in_flight(&arrive, &hh.pop_spend, kp);
    let ent_pipeline = in_flight(&arrive, &ent_spend, ep);
    let mut steady = Steady {
        u_star: u_star.to_vec(),
        column_factor: ras.column_factor,
        price: Mat::from_fn(n_p, n_g, |p, g| {
            if origin(p, g) || !traded[g] {
                price[(p, g)]
            } else {
                0.0
            }
        }),
        gamma: Mat::from_fn(n_p, n_g, |p, g| {
            let (q, ces) = (src.index[(p, g)], src.ces[(p, g)]);
            if traded[g] && q.is_finite() && ces.is_finite() {
                q / ces
            } else {
                1.0
            }
        }),
        consumer: q,
        lead,
        demand_elasticity,
        supply_elasticity,
        block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        anchored_block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        good_block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        nominal_block_limit: [
            Mat::filled(n_p, n_g, f64::INFINITY),
            Mat::filled(n_p, n_g, f64::INFINITY),
        ],
        stock_limit: std::array::from_fn(|_| {
            std::array::from_fn(|_| Mat::filled(n_p, n_g, f64::INFINITY))
        }),
        blocks: vec![],
        arrive,
        weights,
        rebate,
        value: v,
        output,
        coef,
        a_va,
        a: own.iter().map(|o| 1.0 / o).collect(),
        va0,
        l0,
        w0,
        ent_spend,
        pop_income: hh.income,
        pop_wage,
        pop_transfer,
        pop_spend: hh.pop_spend,
        spend_hh: hh.spend_hh,
        spend_int,
        supply,
        orders,
        coverage: (0..n_g)
            .map(|g| if traded[g] { coverage[g] } else { 0.0 })
            .collect(),
        spoilage: setup.spoilage.clone(),
        pop_pipeline,
        ent_pipeline,
        info,
    };
    // the limits at the calibration's parameters, from the blocks a run measures its own from
    // (ADRs 0267, 0574, 0575, 0591, 0597)
    steady.blocks = block::maps(&m, &src, &steady, s_l, &trade);
    let limits = block::CalibratedLimits::measure(&m, &steady, &steady.blocks, &trade)?;
    steady.block_limit = limits.block;
    steady.anchored_block_limit = limits.anchored;
    steady.good_block_limit = limits.good;
    steady.nominal_block_limit = limits.nominal;
    steady.stock_limit = limits.stock;
    Ok(steady)
}
