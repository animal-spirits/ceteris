//! The machinery of the passes of stages 1, 2 and 4: households, local output, the setup derived
//! once, and the fixed point's state.

use super::*;

/// SLOTS + 1 matrices (P, G): units arriving at each destination per unit spent, by arrival
/// slot: 0 home, 1 a domestic leg, 1 + lag a crossing (as `world::delivered_prices` reads
/// `Sourced::arrive`). Every unit of spending arrives as 1 / q_d units whatever its route
/// (ADR 0200), so each slot holds its routes' share of the spending times `src.alpha`.
pub fn arrivals(m: &Model, src: &Sourcing) -> Vec<Mat> {
    let inp = m.inp;
    let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
    let (dom, acc, cro) = (&inp.domestic, &inp.access, &inp.crossing);
    let (wf, phi) = (&src.w, &src.phi);
    let alpha = model::good_major(&src.alpha);
    let zeros = |a: &[f64]| -> Vec<f64> { a.iter().map(|k| 0.0 * k).collect() };
    let (acc_zero, cro_zero) = (zeros(&acc.k), zeros(&cro.k));
    let dom_zero = zeros(&dom.k);

    let mut out = vec![wf.clone()];
    let domestic = m.origin_sums(
        wf,
        Factors {
            dom: &dom.k,
            acc: &acc_zero,
            cro: &cro_zero,
        },
    );
    out.push(domestic.iter().zip(wf).map(|(s, w)| s - w).collect());
    out.extend((1..SLOTS).map(|_| vec![0.0; wf.len()]));
    for lag in 0..SLOTS {
        let k: Vec<f64> = cro
            .k
            .iter()
            .zip(&cro.lag)
            .map(|(&a, &l)| if l == lag { a } else { 0.0 })
            .collect();
        let crossing = m.origin_sums(
            wf,
            Factors {
                dom: &dom_zero,
                acc: &acc.k,
                cro: &k,
            },
        );
        for (i, o) in out[1 + lag].iter_mut().enumerate() {
            *o += crossing[i] - wf[i];
        }
    }
    out.iter()
        .map(|slot| {
            let v: Vec<f64> = slot
                .iter()
                .zip(phi)
                .zip(&alpha)
                .map(|((&a, &f), &x)| divide_where(a, f, f > 0.0, 0.0) * x)
                .collect();
            model::cells(&v, n_p, n_g)
        })
        .collect()
}

/// (E,) output value of local enterprises, 0 for traded ones: per province the Leontief
/// system y_k = d_k + sum_j a_kj y_j over its local producers, `local_demand` (P, local goods)
/// the demand of households and traded enterprises; `a_e` (E, G) the cost shares.
pub fn local_output(
    inp: &Inputs,
    a_e: &Mat,
    local_demand: &Mat,
) -> Result<Vec<f64>, CalibrationError> {
    let local: Vec<usize> = (0..inp.n_goods()).filter(|&g| !inp.traded[g]).collect();
    let (n_p, n_l) = (inp.n_provinces(), local.len());
    let mut slot = vec![usize::MAX; inp.n_goods()];
    for (j, &g) in local.iter().enumerate() {
        slot[g] = j;
    }
    let mut owner: Vec<Option<usize>> = vec![None; n_p * n_l];
    for (e, (&p, &g)) in inp.ent_province.iter().zip(&inp.ent_good).enumerate() {
        if !inp.traded[g] {
            owner[p * n_l + slot[g]] = Some(e);
        }
    }
    if (0..n_p * n_l).any(|i| owner[i].is_none() && local_demand.data[i] > 0.0) {
        return Err("local demand in a province without its producer".into());
    }
    let mut out = vec![0.0; inp.ent_good.len()];
    let mut a = vec![0.0; n_l * n_l];
    for p in 0..n_p {
        // (I - M) with M[i][j] = a_{local i, by the producer of local j}.
        for i in 0..n_l {
            for j in 0..n_l {
                let used = owner[p * n_l + j].map_or(0.0, |e| a_e[(e, local[i])]);
                a[i * n_l + j] = if i == j { 1.0 } else { 0.0 } - used;
            }
        }
        let mut y = local_demand.row(p).to_vec();
        solve_lu(&mut a, n_l, &mut y).ok_or("Singular matrix")?;
        for j in 0..n_l {
            if let Some(e) = owner[p * n_l + j] {
                out[e] = y[j];
            }
        }
    }
    Ok(out)
}

/// Solves `a x = b` in place by LU with partial pivoting, pivoting as LAPACK's `gesv` does (the
/// first largest pivot; the multipliers divide by the pivot where LAPACK scales by its
/// reciprocal); `None` on a zero pivot.
pub(super) fn solve_lu(a: &mut [f64], n: usize, b: &mut [f64]) -> Option<()> {
    for k in 0..n {
        let mut piv = k;
        for r in k + 1..n {
            if a[r * n + k].abs() > a[piv * n + k].abs() {
                piv = r;
            }
        }
        if a[piv * n + k] == 0.0 {
            return None;
        }
        if piv != k {
            for c in 0..n {
                a.swap(k * n + c, piv * n + c);
            }
            b.swap(k, piv);
        }
        for r in k + 1..n {
            let l = a[r * n + k] / a[k * n + k];
            a[r * n + k] = l;
            for c in k + 1..n {
                a[r * n + c] -= l * a[k * n + c];
            }
            b[r] -= l * b[k];
        }
    }
    for k in (0..n).rev() {
        let mut s = b[k];
        for c in k + 1..n {
            s -= a[k * n + c] * b[c];
        }
        b[k] = s / a[k * n + k];
    }
    Some(())
}

/// The cell of `new` that moves most from `old`, as `relative` measures it.
pub(super) fn worst_cell(new: &[f64], old: &[f64]) -> (f64, usize) {
    let scale = py_max([max_abs(new), 1e-300]);
    new.iter()
        .zip(old)
        .enumerate()
        .fold((0.0, 0), |m, (i, (a, b))| {
            let d = (a - b).abs() / scale;
            if d > m.0 { (d, i) } else { m }
        })
}

pub(super) fn relative(new: &[f64], old: &[f64]) -> f64 {
    let diff: Vec<f64> = new.iter().zip(old).map(|(a, b)| a - b).collect();
    max_abs(&diff) / py_max([max_abs(new), 1e-300])
}

/// Pops per chunk of [`Setup::households`]' shares.
const POP_CHUNK: usize = 64;

/// What households earn and spend at given output values, rebates, buyer prices and weights.
pub(super) struct Households {
    /// (P,) household income rebates aside, the weights of the world price index.
    pub(super) base: Vec<f64>,
    /// (K,) transfers aside.
    pub(super) income: Vec<f64>,
    /// (K,) income plus the pop's share of its country's transfer (ADR 0100), what it spends.
    pub(super) spending: Vec<f64>,
    pub(super) pop_spend: Mat,
    pub(super) spend_hh: Mat,
}

/// The inputs of the passes, derived once.
pub(super) struct Setup<'a> {
    pub(super) inp: &'a Inputs,
    pub(super) traded_e: Vec<bool>,
    /// (E, G) a_kg of each enterprise's country and sector.
    pub(super) a_e: Mat,
    pub(super) a_va: Vec<f64>,
    pub(super) ent_country: Vec<usize>,
    pub(super) pop_country: Vec<usize>,
    pub(super) wage_share: Vec<f64>,
    pub(super) people_share: Vec<f64>,
    /// (P,) the province's pops' dividend shares of their country's profit pool (ADR 0104).
    pub(super) province_share: Vec<f64>,
    pub(super) s_l: Vec<f64>,
    /// (C,) the within-pop dispersion (ADR 0094), fixed by the inputs.
    pub(super) sigma_c: Vec<f64>,
    pub(super) sigma_k: Vec<f64>,
    pub(super) v_data: Vec<f64>,
    pub(super) local: Vec<usize>,
    /// (G,) delta_g s_g of the competitively stored goods (ADR 0091), 0 elsewhere.
    pub(super) spoilage: Vec<f64>,
}

impl<'a> Setup<'a> {
    pub(super) fn new(inp: &'a Inputs) -> Result<Setup<'a>, CalibrationError> {
        let va_target = inp
            .ent_va_target
            .as_ref()
            .ok_or("the inputs carry no value-added target")?;
        let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
        let eg = &inp.ent_good;
        let n_e = eg.len();
        let traded = &inp.traded;
        let traded_e: Vec<bool> = eg.iter().map(|&g| traded[g]).collect();
        let ent_country = inp.ent_country();
        let a_e = Mat::from_fn(n_e, n_g, |e, k| inp.io[ent_country[e]][(k, eg[e])]);
        let a_va: Vec<f64> = a_e.row_sums().iter().map(|s| 1.0 - s).collect();
        let c = &inp.province_country;
        let kp = &inp.pop_province;
        let kc: Vec<usize> = kp.iter().map(|&p| c[p]).collect();
        let people = &inp.pop_population;
        let country_people = bincount(&kc, people.iter().copied(), n_c);
        let wage_share = inp
            .pop_effective
            .iter()
            .zip(kp)
            .map(|(e, &p)| e / inp.labour_supply[p])
            .collect();
        let people_share = (0..kp.len())
            .map(|k| {
                let n = country_people[kc[k]];
                divide_where(people[k], n, n > 0.0, 0.0)
            })
            .collect();
        let province_share = if inp.pop_dividend.is_empty() {
            let province_people = bincount(c, inp.population.iter().copied(), n_c);
            (0..n_p)
                .map(|p| {
                    let n = province_people[c[p]];
                    divide_where(inp.population[p], n, n > 0.0, 0.0)
                })
                .collect()
        } else {
            bincount(kp, inp.pop_dividend.iter().copied(), n_p)
        };
        let sigma_within = inp.within_sigma();
        let v_data: Vec<f64> = (0..n_e)
            .map(|e| {
                if traded_e[e] {
                    va_target[e] / a_va[e]
                } else {
                    0.0
                }
            })
            .collect();
        let spoilage = spoilage(inp)?;
        Ok(Setup {
            inp,
            spoilage,
            ent_country,
            sigma_k: kc.iter().map(|&k| sigma_within[k]).collect(),
            sigma_c: sigma_within,
            pop_country: kc,
            wage_share,
            people_share,
            province_share,
            s_l: inp.ent_s_l(),
            v_data,
            local: (0..n_g).filter(|&g| !traded[g]).collect(),
            traded_e,
            a_e,
            a_va,
        })
    }

    /// (P, G) output value of the data state, V = VA / a_VA, at traded origins.
    fn supply_data(&self) -> Mat {
        let inp = self.inp;
        let mut out = Mat::zeros(inp.n_provinces(), inp.n_goods());
        for (e, v) in self.v_data.iter().enumerate() {
            out[(inp.ent_province[e], inp.ent_good[e])] += v;
        }
        out
    }

    /// (P, G) sales value of the data state, V / (1 + delta s): what buyers pay each origin, the
    /// rest of its output replacing its stock's spoilage (ADR 0091).
    pub(super) fn sales_data(&self) -> Mat {
        let mut out = self.supply_data();
        for p in 0..out.rows {
            for g in 0..out.cols {
                out[(p, g)] /= 1.0 + self.spoilage[g];
            }
        }
        out
    }

    /// Local output at the data state's VA, the start of the income fixed point.
    pub(super) fn local_start(&self) -> Result<Vec<f64>, CalibrationError> {
        let va_target = self
            .inp
            .ent_va_target
            .as_ref()
            .ok_or("the inputs carry no value-added target")?;
        Ok((0..self.v_data.len())
            .map(|e| {
                if self.traded_e[e] {
                    0.0
                } else {
                    va_target[e] / self.a_va[e]
                }
            })
            .collect())
    }

    pub(super) fn households(
        &self,
        v: &[f64],
        rebate: &[f64],
        q: &Mat,
        weights: &Weights,
    ) -> Households {
        let inp = self.inp;
        let (n_p, n_c, n_g) = (inp.n_provinces(), inp.n_countries(), inp.n_goods());
        let (ep, kp, kc) = (&inp.ent_province, &inp.pop_province, &self.pop_country);
        let va: Vec<f64> = self.a_va.iter().zip(v).map(|(a, v)| a * v).collect();
        let bill = bincount(ep, self.s_l.iter().zip(&va).map(|(s, va)| s * va), n_p);
        let profit: Vec<f64> = self
            .s_l
            .iter()
            .zip(&va)
            .map(|(s, va)| (1.0 - s) * va)
            .collect();
        // with foreign owners, the domestic part and the owner shares from abroad (ADR 0310)
        let pool = if inp.foreign.rows == 0 {
            bincount(&self.ent_country, profit.iter().copied(), n_c)
        } else {
            inp.profit_pool(&profit)
        };
        // the markets' spoilage, p delta S = V delta s / (1 + delta s) at stored goods' origins
        // (ADR 0091), which the country's profit pool carries; the index weights (`base`) keep
        // the gross pool, as `Inputs::base_income` and the world's
        let eg = &inp.ent_good;
        let loss = bincount(
            &self.ent_country,
            (0..v.len()).map(|e| {
                if self.traded_e[e] {
                    let sp = self.spoilage[eg[e]];
                    v[e] * sp / (1.0 + sp)
                } else {
                    0.0
                }
            }),
            n_c,
        );
        // the pool (net of the markets' spoilage) by dividend share, the rebate by population;
        // without dividend shares both by population, in the order of the hashes before ADR 0104
        let owned: Vec<f64> = (0..n_c).map(|c| pool[c] - loss[c]).collect();
        let income: Vec<f64> = (0..kp.len())
            .map(|k| {
                let c = kc[k];
                let wage = self.wage_share[k] * bill[kp[k]];
                if inp.pop_dividend.is_empty() {
                    wage + self.people_share[k] * (owned[c] + rebate[c])
                } else {
                    wage + inp.pop_dividend[k] * owned[c] + self.people_share[k] * rebate[c]
                }
            })
            .collect();
        let spending = model::with_transfers(&income, kc, &inp.transfer);
        let per_person: Vec<f64> = spending
            .iter()
            .zip(&inp.pop_population)
            .map(|(&i, &n)| divide_where(i, n, n > 0.0, 0.0))
            .collect();
        // each pop's shares are its own row's arithmetic, so pops may run in chunks on any number
        // of threads with the same result
        let price = q.select_rows(kp);
        let parts: Vec<Mat> = (0..kp.len())
            .step_by(POP_CHUNK)
            .collect::<Vec<_>>()
            .into_par_iter()
            .map(|lo| {
                let rows = lo..(lo + POP_CHUNK).min(kp.len());
                demand::shares(
                    weights,
                    &kc[rows.clone()],
                    &price.select_rows(&rows.clone().collect::<Vec<_>>()),
                    &per_person[rows.clone()],
                    &self.sigma_k[rows],
                    &inp.category,
                    inp.sigma_demand,
                    &inp.pigl,
                )
            })
            .collect();
        let share = Mat {
            rows: kp.len(),
            cols: n_g,
            data: parts.into_iter().flat_map(|m| m.data).collect(),
        };
        let pop_spend = Mat::from_fn(kp.len(), n_g, |k, g| {
            if spending[k] > 0.0 {
                share[(k, g)] * spending[k]
            } else {
                0.0
            }
        });
        let mut spend_hh = Mat::zeros(n_p, n_g);
        for (k, &p) in kp.iter().enumerate() {
            for g in 0..n_g {
                spend_hh[(p, g)] += pop_spend[(k, g)];
            }
        }
        let c = &inp.province_country;
        let base = (0..n_p)
            .map(|p| bill[p] + self.province_share[p] * pool[c[p]])
            .collect();
        Households {
            base,
            income,
            spending,
            pop_spend,
            spend_hh,
        }
    }

    /// Output values: the data's for traded enterprises, `y_local` for local ones.
    fn values(&self, y_local: &[f64]) -> Vec<f64> {
        (0..self.v_data.len())
            .map(|e| {
                if self.traded_e[e] {
                    self.v_data[e]
                } else {
                    y_local[e]
                }
            })
            .collect()
    }

    /// Income and local output at given rebates, buyer prices and weights: output values V.
    pub(super) fn settle(
        &self,
        rebate: &[f64],
        q: &Mat,
        weights: &Weights,
        y_local: &[f64],
        max_local: usize,
    ) -> Result<Vec<f64>, CalibrationError> {
        let inp = self.inp;
        let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
        let mut y_local = y_local.to_vec();
        for _ in 0..max_local {
            let v = self.values(&y_local);
            let spend_hh = self.households(&v, rebate, q, weights).spend_hh;
            let mut used = Mat::zeros(n_p, n_g);
            for e in (0..v.len()).filter(|&e| self.traded_e[e]) {
                let p = inp.ent_province[e];
                for k in 0..n_g {
                    used[(p, k)] += self.a_e[(e, k)] * v[e];
                }
            }
            let demand = Mat::from_fn(n_p, self.local.len(), |p, j| {
                let g = self.local[j];
                spend_hh[(p, g)] + used[(p, g)]
            });
            let y_new = local_output(inp, &self.a_e, &demand)?;
            let settled = y_new
                .iter()
                .zip(&y_local)
                .all(|(n, o)| (n - o).abs() <= LOCAL_TOL * n.abs());
            y_local = y_new;
            if settled {
                return Ok(self.values(&y_local));
            }
        }
        Err(format!("income and local output did not settle in {max_local} iterations").into())
    }

    /// Stage 4 at households `hh` and input spending `spend_int` (P, G), with `duty` (P, G) the
    /// tariff's part of a unit spent and buyer prices `q`: each country's traded final demand at
    /// its data shares, balanced so that every good's world net spending meets its sales (ADR
    /// 0318), and the PIGL weights inverted on those targets; the balance starts from `start`.
    pub(super) fn demand_weights(
        &self,
        hh: &Households,
        spend_int: &Mat,
        duty: &Mat,
        q: &Mat,
        start: Option<&[f64]>,
    ) -> Result<(Weights, balance::Balanced), CalibrationError> {
        let inp = self.inp;
        let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
        let (traded, c, kc) = (&inp.traded, &inp.province_country, &self.pop_country);
        let omega_total = inp.omega.row_sums();
        let om = Mat::from_fn(n_c, n_g, |k, g| inp.omega[(k, g)] / omega_total[k]);
        let sales_data = self.sales_data();
        let world_sales: Vec<f64> = (0..n_g)
            .map(|g| (0..n_p).map(|p| sales_data[(p, g)]).sum())
            .collect();
        let absorbed = bincount(kc, hh.spending.iter().copied(), n_c);
        let seed = Mat::from_fn(n_c, n_g, |k, g| {
            if traded[g] {
                om[(k, g)] * absorbed[k]
            } else {
                0.0
            }
        });
        let (mut net_hh, mut gross_hh) = (Mat::zeros(n_c, n_g), Mat::zeros(n_c, n_g));
        let mut column = vec![0.0; n_g];
        for p in 0..n_p {
            for g in (0..n_g).filter(|&g| traded[g]) {
                let net = 1.0 - duty[(p, g)];
                net_hh[(c[p], g)] += net * hh.spend_hh[(p, g)];
                gross_hh[(c[p], g)] += hh.spend_hh[(p, g)];
                column[g] += net * spend_int[(p, g)];
            }
        }
        let net = Mat::from_fn(n_c, n_g, |k, g| {
            divide_where(
                net_hh[(k, g)],
                gross_hh[(k, g)],
                gross_hh[(k, g)] > 0.0,
                1.0,
            )
        });
        let target: Vec<f64> = (0..n_g).map(|g| world_sales[g] - column[g]).collect();
        let ras = balance::balance(&seed, &net, &target, traded, start)?;
        // the balance moves all final demand; PIGL is inverted on the households' part at their
        // share of spending, government and investment keep their balanced shares (ADRs 0099,
        // 0304)
        let (omega_target, gov, inv) = inp.final_demand_split(&ras.factor);
        let h = fixed_household_share(&gov, &inv, n_c);
        let budget: Vec<f64> = (0..kc.len()).map(|k| h[kc[k]] * hh.spending[k]).collect();
        let per_person: Vec<f64> = budget
            .iter()
            .zip(&inp.pop_population)
            .map(|(&i, &n)| divide_where(i, n, n > 0.0, 0.0))
            .collect();
        let mut weights = demand::invert_pops(
            &omega_target,
            &demand::Pops {
                country: kc,
                price: &q.select_rows(&inp.pop_province),
                income: &per_person,
                spend: &budget,
            },
            &self.sigma_c,
            &inp.category,
            inp.sigma_demand,
            &inp.pigl,
        )?;
        (weights.gov, weights.inv) = (gov, inv);
        Ok((weights, ras))
    }

    /// (P, G) traded input spending of every province's enterprises (all goods).
    pub(super) fn input_spending(&self, v: &[f64]) -> Mat {
        let inp = self.inp;
        let mut out = Mat::zeros(inp.n_provinces(), inp.n_goods());
        for (e, &p) in inp.ent_province.iter().enumerate() {
            for k in 0..inp.n_goods() {
                out[(p, k)] += self.a_e[(e, k)] * v[e];
            }
        }
        out
    }

    /// The head of a pass of [`calibrate_from`] and [`data_state_spending_from`] at rebates,
    /// buyer prices `q` and weights: income and local output settled from `y_local`, which
    /// becomes the settled local output (0 for traded enterprises); the households; traded input
    /// spending (P, G) of every good; and traded spending E (P, G), 0 for local goods.
    pub(super) fn pass_spending(
        &self,
        rebate: &[f64],
        q: &Mat,
        weights: &Weights,
        y_local: &mut Vec<f64>,
        max_local: usize,
    ) -> Result<(Households, Mat, Mat), CalibrationError> {
        let inp = self.inp;
        let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
        let traded = &inp.traded;
        let v = self.settle(rebate, q, weights, y_local, max_local)?;
        *y_local = (0..v.len())
            .map(|e| if self.traded_e[e] { 0.0 } else { v[e] })
            .collect();
        let hh = self.households(&v, rebate, q, weights);
        let spend_int = self.input_spending(&v);
        let spend = Mat::from_fn(n_p, n_g, |p, g| {
            if traded[g] {
                hh.spend_hh[(p, g)] + spend_int[(p, g)]
            } else {
                0.0
            }
        });
        Ok((hh, spend_int, spend))
    }
}

/// (G,) delta_g s_g of every traded good (ADR 0091; P56 and P02 from the inputs), 0 for local
/// goods.
fn spoilage(inp: &Inputs) -> Result<Vec<f64>, CalibrationError> {
    let coverage = inp
        .coverage
        .as_ref()
        .ok_or("the inputs carry no coverage")?;
    Ok((0..inp.n_goods())
        .map(|g| {
            if inp.traded[g] {
                inp.storage_loss[g] * coverage[g]
            } else {
                0.0
            }
        })
        .collect())
}

/// The fixed point of the passes as one vector, in the units `change` measures it in: ln q of
/// traded goods, rebates over `rebate_unit`, the PIGL scales over
/// `scale_unit`, the PIGL omega and within-good weights. Anderson's least squares weighs every
/// entry alike, so in money units the rebates would decide the mixing alone.
pub(super) struct State {
    pub(super) n_p: usize,
    pub(super) n_c: usize,
    pub(super) traded: Vec<bool>,
    /// The within-pop dispersion, fixed by the inputs.
    pub(super) sigma: Vec<f64>,
    /// The largest rebate of the first pass (1 without rebates), fixed for the run.
    pub(super) rebate_unit: f64,
    /// The largest PIGL scale at the start, fixed for the run.
    pub(super) scale_unit: f64,
    /// (P, G) the prices of the data state, whose local goods' (p_c) the passes keep.
    pub(super) level: Mat,
    /// Whether the weights carry government's and investment's shares (ADR 0099), which then
    /// follow the within-good weights.
    pub(super) split: bool,
}

/// The largest magnitude in `v`, or 1 where every entry is 0: the unit of a block of the state.
pub(super) fn block_unit(v: &[f64]) -> f64 {
    let m = max_abs(v);
    if m > 0.0 { m } else { 1.0 }
}

impl State {
    pub(super) fn pack(&self, q: &Mat, rebate: &[f64], w: &Weights) -> Vec<f64> {
        let mut z = Vec::new();
        for p in 0..self.n_p {
            z.extend(
                (0..self.traded.len())
                    .filter(|&g| self.traded[g])
                    .map(|g| libm::log(q[(p, g)])),
            );
        }
        z.extend(rebate.iter().map(|x| x / self.rebate_unit));
        z.extend(w.scale.iter().map(|x| x / self.scale_unit));
        z.extend_from_slice(&w.omega.data);
        z.extend_from_slice(&w.within.data);
        if self.split {
            z.extend_from_slice(&w.gov.data);
            z.extend_from_slice(&w.inv.data);
        }
        z
    }

    pub(super) fn unpack(&self, z: &[f64]) -> (Mat, Vec<f64>, Weights) {
        let (n_p, n_c, n_g) = (self.n_p, self.n_c, self.traded.len());
        let goods: Vec<usize> = (0..n_g).filter(|&g| self.traded[g]).collect();
        let mut at = 0;
        let mut q = self.level.clone();
        for p in 0..n_p {
            for &g in &goods {
                q[(p, g)] = libm::exp(z[at]);
                at += 1;
            }
        }
        let rebate = z[at..at + n_c]
            .iter()
            .map(|x| x * self.rebate_unit)
            .collect();
        at += n_c;
        let scale = z[at..at + n_c]
            .iter()
            .map(|x| x * self.scale_unit)
            .collect();
        at += n_c;
        let omega = Mat {
            rows: n_c,
            cols: N_CATEGORIES,
            data: z[at..at + n_c * N_CATEGORIES].to_vec(),
        };
        at += n_c * N_CATEGORIES;
        let mut block = || {
            let rows = if at < z.len() { n_c } else { 0 };
            let m = Mat {
                rows,
                cols: n_g,
                data: z[at..at + rows * n_g].to_vec(),
            };
            at += rows * n_g;
            m
        };
        let (within, gov, inv) = (block(), block(), block());
        (
            q,
            rebate,
            Weights {
                scale,
                omega,
                within,
                sigma: self.sigma.clone(),
                gov,
                inv,
            },
        )
    }
}
