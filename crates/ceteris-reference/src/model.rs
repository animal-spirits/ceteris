//! Steady state of the P2 tick pipeline with frictions off (`specs/econ/SPEC.md`, GE reference
//! model). Mirrors `ceteris-trade` `source` and `dispatch` (ADRs 0015 and 0016) and `ceteris-econ`
//! E1 to E4 at a fixed point: frictionless wage (employment at the natural rate, (1 - u*) L^s,
//! ADR 0089, unless the wage is at its floor, the value of non-employment, #993), every origin market selling its output (orders = Q; at the origins of the
//! competitively stored goods, orders (1 + delta s) = Q, the rest of output replacing the stock's
//! spoilage, ADR 0091), every local market clearing,
//! input stocks never binding (orders replace use), pops spending their whole income. Expected
//! inflation (ADR 0019) is zero at a steady state, since the world price index is constant there,
//! so the price and wage rules' pi^e term leaves this solution unchanged.
//!
//! Destination d spends E_d on traded good g, households (each pop by PIGL across categories and
//! CES within them, ADR 0021) at the buyer price q_d = Gamma_d P_d, P_d the CES index (ADR 0200,
//! selection on trade links; `Inputs::gamma`), and enterprises a Y q_d; every unit of spending
//! delivers 1 / q_d units, so arrivals replace use. Without Gamma ([`Model::physical`], the
//! calibration's model) q_d is the delivered unit price of the physical arrivals, 1 / alpha_d;
//! X_od = E_d K_od w_o / Phi_d with w_o = (p_o / p_min)^-theta_g (theta per good, ADR 0018), K
//! carrying the tariff t and the export tax x on crossings. Origin o ships
//! X_od / (p_o (1 + x) (1 + t)) units and receives p_o per unit, the exporter's rebate account
//! x p_o and the importer's t p_o (1 + x) (ADR 0908). Weights are relative to one p_min per good: Rust
//! holds them per country in log scale (ADR 0093), which gives the same shares wherever the global
//! scale does not underflow and E_d / Phi_d does not overflow. A destination is reachable where
//! Phi_d > 0. Losses and duties multiply by the kernel's reciprocals.
//!
//! Unknowns x: ln p of every active (province, good) cell in row-major order (origin markets of
//! traded goods, province markets of local goods), then ln w per province. Equations: excess
//! demand of every active market, ln(D / Q) (with a floor far below market size), D the orders
//! placed at an origin or the demand at a local market, and of every labour market, the
//! complementarity w >= floor, sum L* <= N = (1 - u*) L^s, one of them binding, as -phi of the
//! Fischer-Burmeister function ([`Model::excess_of`]): (sum L* - N) / N to first order above the
//! floor. Market cash flow is zero at a fixed point and left out, except the spoilage of stored
//! goods, p Q delta s / (1 + delta s), which its country's profits carry (at a solution it is the
//! market's cash flow -p delta S), and households are paid the wage bill w sum L*, so Walras'
//! law reads sum p (D - Q) = 0 identically; the equation of the active market with the largest
//! base output value is replaced by ln(world price index) = 0, the index weighting consumer
//! prices (q_d for traded goods, the local price for local goods) and leaving out cells with no
//! reachable origin (q_d infinite), as `EconWorld::world_price_index`.
//!
//! Sums run in a fixed order (sequential per index, pairwise over contiguous runs), so an
//! evaluation is reproducible to the last bit.
//!
//! Layouts: (P, G) matrices are [`Mat`]s; routing works on flat good-major vectors, index
//! `g * P + i` for provinces and `g * N + a` for gateways; country pairs are flat (C, C, G),
//! index `(exporter * C + importer) * G + g`.

use ceteris_numerics::bincount;
use std::ops::Range;

use rayon::prelude::*;

use crate::demand::{self, Weights};
use crate::io::{Inputs, Mat, pairwise_sum};

/// Cobb-Douglas threshold on |rho|, as `production.rs`.
pub const RHO_CD: f64 = 1e-9;
/// Relative change of every country's rebate that ends the income iteration.
pub const REBATE_TOL: f64 = 1e-15;
pub const MAX_REBATE_ITERATIONS: usize = 200;
/// Added to D and Q, relative to the cell's base size: ln(D / Q) stays finite.
pub const MARKET_FLOOR: f64 = 1e-12;

/// Price over its margin on inputs, or own-price elasticity of output, above which
/// [`Model::with_labour_unknowns`] makes an enterprise's labour an unknown.
pub const THIN: f64 = 10.0;

/// Flat indices of every kernel leg: provinces as `g * P + i`, gateways as `g * N + a`.
struct LegIndex {
    d_from: Vec<usize>,
    d_to: Vec<usize>,
    a_prov: Vec<usize>,
    a_gate: Vec<usize>,
    c_from: Vec<usize>,
    c_to: Vec<usize>,
}

/// Legs grouped by the bin a scatter adds them into, each bin's legs in table order: a gather
/// over a bin adds the same terms in the same order from 0, so it gives the scatter's sums.
struct Bins {
    start: Vec<usize>,
    leg: Vec<usize>,
}

impl Bins {
    /// The legs of every bin `key[j]` of `n` bins, by a stable counting sort.
    fn new(key: &[usize], n: usize) -> Bins {
        let mut start = vec![0; n + 1];
        for &k in key {
            start[k + 1] += 1;
        }
        for b in 0..n {
            start[b + 1] += start[b];
        }
        let mut next = start.clone();
        let mut leg = vec![0; key.len()];
        for (j, &k) in key.iter().enumerate() {
            leg[next[k]] = j;
            next[k] += 1;
        }
        Bins { start, leg }
    }

    /// The sum of `term` over the legs of each bin in `range`, in table order from 0. Bins run
    /// in chunks of [`GATHER_CHUNK`] on the rayon pool and come back in bin order, so the result
    /// is the same on any number of threads.
    fn gather(&self, range: Range<usize>, term: impl Fn(usize) -> f64 + Sync) -> Vec<f64> {
        let one = |bin: usize| {
            let mut sum = 0.0;
            for &j in &self.leg[self.start[bin]..self.start[bin + 1]] {
                sum += term(j);
            }
            sum
        };
        if range.len() <= GATHER_CHUNK {
            return range.map(one).collect();
        }
        let end = range.end;
        let parts: Vec<Vec<f64>> = range
            .step_by(GATHER_CHUNK)
            .collect::<Vec<_>>()
            .into_par_iter()
            .map(|lo| (lo..(lo + GATHER_CHUNK).min(end)).map(one).collect())
            .collect();
        parts.concat()
    }
}

/// Bins per task of [`Bins::gather`].
const GATHER_CHUNK: usize = 512;

/// Each scatter of the per-good sums as gathers: access legs by gateway and by province,
/// crossing legs by either end, domestic legs by either end.
struct LegBins {
    a_gate: Bins,
    a_prov: Bins,
    c_from: Bins,
    c_to: Bins,
    d_from: Bins,
    d_to: Bins,
}

/// Per-leg factors of one routing pass: domestic, access and crossing legs, in the order of the
/// kernel tables.
#[derive(Clone, Copy)]
pub struct Factors<'f> {
    pub dom: &'f [f64],
    pub acc: &'f [f64],
    pub cro: &'f [f64],
}

/// The inputs with every derived quantity an evaluation uses, computed once.
pub struct Model<'a> {
    pub inp: &'a Inputs,
    /// Selection constants of the buyer price (ADR 0200); `None` for [`Model::physical`].
    gamma: Option<&'a Mat>,
    /// (E, G) physical input coefficients.
    pub ent_inputs: Mat,
    pub ent_a_va: Vec<f64>,
    pub ent_s_l: Vec<f64>,
    pub weights: Weights,
    /// (P, G) weights of the world price index.
    pub index_weights: Mat,
    pub active_cells: Vec<usize>,
    pub employed_supply: Vec<f64>,
    /// (P,) ln of the wage floor at base consumer prices, the value of non-employment
    /// (`Inputs::nonemployment`) over the province's base consumer price index: the floor at
    /// prices x is this times [`Evaluation::consumer_index`].
    pub ln_floor: Vec<f64>,
    /// Position among the active cells of the market whose equation the price index replaces.
    dropped: usize,
    /// Employment held at the natural rate, N = (1 - u*) L^s, with households paid w N and the
    /// labour equations (L* - N) / N, without the floor: the closure the solvers start from
    /// ([`Model::at_natural_rate`]).
    pub natural_rate: bool,
    pub rho: f64,
    /// MARKET_FLOOR (base demand + base output) of every active cell.
    market_floor: Vec<f64>,
    /// The enterprises whose labour is an unknown of its own, ascending, each with the labour its
    /// unknown is measured from ([`Model::with_labour_unknowns`]).
    pub(crate) by_labour: Vec<(usize, f64)>,
    /// (G,) delta_g s_g: spoilage of the stock per unit of orders at a steady state, which
    /// origins of competitively stored goods produce on top of their orders (ADR 0091); 0
    /// elsewhere and for inputs without coverage.
    pub spoilage: Vec<f64>,
    legs: LegIndex,
    leg_bins: LegBins,
    ent_country: Vec<usize>,
    pop_country: Vec<usize>,
    /// e_k LF_k / L^s of the pop's province.
    pop_labour_share: Vec<f64>,
    /// The pop's share of its country's people.
    pop_country_share: Vec<f64>,
    /// (K,) each pop's share of its country's profit pool and market cash (ADR 0104).
    pop_dividend_share: Vec<f64>,
    pop_sigma: Vec<f64>,
    dom_zero: Vec<f64>,
    dom_arrive: Vec<f64>,
    acc_arrive: Vec<f64>,
    /// K / ((1 + t) (1 + x)) of each crossing: what origins receive.
    cro_net: Vec<f64>,
    cro_arrive: Vec<f64>,
    /// The tariff's part of K.
    cro_duty: Vec<f64>,
    /// The export tax's part of K (ADR 0908), empty where no crossing has one.
    cro_export_tax: Vec<f64>,
}

/// Origin weights, Phi, the CES index and the buyer prices of every traded cell, as
/// `EconWorld::refresh_price_index`.
pub struct Sourcing {
    /// Good-major (G * P): (p / p_min)^-theta_g of active traded origins, 0 elsewhere.
    pub w: Vec<f64>,
    /// Good-major (G * P).
    pub phi: Vec<f64>,
    /// (P, G) CES index P_d = p_min Phi_d^(-1/theta), infinite where no active origin is
    /// reachable.
    pub ces: Mat,
    /// (P, G) buyer price q: Gamma P_d with selection (ADR 0200), else 1 / alpha_d of the
    /// physical arrivals; infinite where no active origin is reachable.
    pub index: Mat,
    /// (P, G) units arriving per unit of spending, 1 / q.
    pub alpha: Mat,
}

/// Sourcing of a spending matrix, fully filled (`source` and `dispatch`). (P, G) unless noted.
pub struct Flows {
    /// Origin units ordered.
    pub orders: Mat,
    pub home: Mat,
    /// Delivered units, 1 / q per unit paid.
    pub arrive: Mat,
    /// What each destination pays, its spending where it reaches an origin.
    pub paid: Mat,
    /// What each origin receives, p_o times its orders.
    pub received: Mat,
    /// The tariff t / (1 + t) of crossings, by destination.
    pub tariff: Mat,
    /// (C, C, G) origin value of shipped units, exporter x importer.
    pub pair_value: Vec<f64>,
    /// (C, C, G) origin units at dispatch.
    pub pair_units: Vec<f64>,
}

/// Every quantity of the steady state at prices and wages x.
pub struct Evaluation {
    /// (P, G) posted price of active cells, 0 elsewhere.
    pub price: Mat,
    pub wage: Vec<f64>,
    /// (E,)
    pub employment: Vec<f64>,
    /// (E,)
    pub output: Vec<f64>,
    /// (E,) nominal: sales less inputs at buyer prices.
    pub value_added: Vec<f64>,
    /// (P, G) traded output of each origin cell.
    pub supply: Mat,
    /// (P, G) q_d of traded goods, the local price of local goods.
    pub consumer_price: Mat,
    /// (P, G) destination spending on traded goods, tariff included.
    pub spend: Mat,
    pub flows: Flows,
    /// (P, G) orders at origins of traded goods, demand at local markets.
    pub demand: Mat,
    /// (P, G) output of each cell.
    pub q: Mat,
    pub labour_demand: Vec<f64>,
    /// (P,) household income.
    pub income: Vec<f64>,
    /// World price index.
    pub index: f64,
    /// (P,) each province's consumer price index, its row of the world index.
    pub consumer_index: Vec<f64>,
}

/// (P, G) to flat good-major.
pub fn good_major(m: &Mat) -> Vec<f64> {
    let mut out = Vec::with_capacity(m.data.len());
    for g in 0..m.cols {
        out.extend((0..m.rows).map(|p| m[(p, g)]));
    }
    out
}

/// Flat good-major to (P, G).
pub fn cells(v: &[f64], n_p: usize, n_g: usize) -> Mat {
    Mat::from_fn(n_p, n_g, |p, g| v[g * n_p + p])
}

/// ln of each country pair's trade-cost kernel net of tariffs, flat (C, C, G) exporter x importer
/// (ADR 0264): the sum over crossings a -> b of u_a K_ab (1 + t_ab)^theta v_b, where u_a is the
/// exporter's access to gateway a averaged over its provinces by `origin` weight and v_b the
/// importer's by `destination` weight, both (P, G). With the sourcing weights w_o and E_d / Phi_d
/// as the weights, a pair's flow is its exporter's total weight times its importer's times
/// (1 + t)^-theta times this kernel. -inf where no crossing links the pair, for domestic pairs
/// and for local goods.
pub fn ln_country_kernel(inp: &Inputs, origin: &Mat, destination: &Mat) -> Vec<f64> {
    let (n_c, n_g, n_n) = (inp.n_countries(), inp.n_goods(), inp.n_gateways());
    let pc = &inp.province_country;
    let mut origin_c = vec![0.0; n_c * n_g];
    let mut destination_c = vec![0.0; n_c * n_g];
    for p in 0..inp.n_provinces() {
        for g in (0..n_g).filter(|&g| inp.traded[g]) {
            origin_c[pc[p] * n_g + g] += origin[(p, g)];
            destination_c[pc[p] * n_g + g] += destination[(p, g)];
        }
    }
    let (mut u, mut v) = (vec![0.0; n_n * n_g], vec![0.0; n_n * n_g]);
    let acc = &inp.access;
    for j in 0..acc.k.len() {
        let (p, a, g) = (acc.row[j], acc.col[j], acc.good[j]);
        let c = pc[p] * n_g + g;
        if origin_c[c] > 0.0 {
            u[a * n_g + g] += origin[(p, g)] / origin_c[c] * acc.k[j];
        }
        if destination_c[c] > 0.0 {
            v[a * n_g + g] += destination[(p, g)] / destination_c[c] * acc.k[j];
        }
    }
    let mut k = vec![0.0; n_c * n_c * n_g];
    let (cro, gc) = (&inp.crossing, &inp.gateway_country);
    for j in 0..cro.k.len() {
        let (a, b, g) = (cro.row[j], cro.col[j], cro.good[j]);
        let net = cro.k[j] * libm::pow(cro.inv_duty[j], -inp.theta[g]);
        k[(gc[a] * n_c + gc[b]) * n_g + g] += u[a * n_g + g] * net * v[b * n_g + g];
    }
    k.iter().map(|x| libm::log(*x)).collect()
}

/// numpy's `max` of |v|: NaN wins.
pub fn max_abs(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |m: f64, &x| {
        if m.is_nan() || x.is_nan() {
            f64::NAN
        } else {
            m.max(x.abs())
        }
    })
}

impl<'a> Model<'a> {
    /// The model of `inp`, buyers at Gamma P_d where the inputs carry Gamma (ADR 0200).
    pub fn new(inp: &'a Inputs) -> Result<Model<'a>, String> {
        Model::with_gamma(inp, inp.gamma.as_ref())
    }

    /// The model of `inp` with buyers at the delivered unit price of the physical arrivals,
    /// 1 / alpha_d, whatever Gamma the inputs carry: the calibration's, which fixes Gamma where
    /// it settles.
    pub fn physical(inp: &'a Inputs) -> Result<Model<'a>, String> {
        Model::with_gamma(inp, None)
    }

    fn with_gamma(inp: &'a Inputs, gamma: Option<&'a Mat>) -> Result<Model<'a>, String> {
        let (n_p, n_n) = (inp.n_provinces(), inp.n_gateways());
        let (dom, acc, cro) = (&inp.domestic, &inp.access, &inp.crossing);
        let flat = |good: &[usize], at: &[usize], n: usize| -> Vec<usize> {
            good.iter().zip(at).map(|(&g, &i)| g * n + i).collect()
        };
        let legs = LegIndex {
            d_from: flat(&dom.good, &dom.row, n_p),
            d_to: flat(&dom.good, &dom.col, n_p),
            a_prov: flat(&acc.good, &acc.row, n_p),
            a_gate: flat(&acc.good, &acc.col, n_n),
            c_from: flat(&cro.good, &cro.row, n_n),
            c_to: flat(&cro.good, &cro.col, n_n),
        };
        let (n_gp, n_gn) = (inp.n_goods() * n_p, inp.n_goods() * n_n);
        let leg_bins = LegBins {
            a_gate: Bins::new(&legs.a_gate, n_gn),
            a_prov: Bins::new(&legs.a_prov, n_gp),
            c_from: Bins::new(&legs.c_from, n_gn),
            c_to: Bins::new(&legs.c_to, n_gn),
            d_from: Bins::new(&legs.d_from, n_gp),
            d_to: Bins::new(&legs.d_to, n_gp),
        };
        let times =
            |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x * y).collect() };
        let cro_net = times(&cro.k, &cro.inv_duty);
        let cro_arrive = times(&cro_net, &cro.inv_loss);
        let after_tariff = times(&cro.k, &cro.inv_tariff);
        let minus =
            |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(x, y)| x - y).collect() };
        let cro_duty = minus(&cro.k, &after_tariff);
        let cro_export_tax = if cro.inv_tariff == cro.inv_duty {
            Vec::new()
        } else {
            minus(&after_tariff, &cro_net)
        };

        let c = &inp.province_country;
        let pop_country: Vec<usize> = inp.pop_province.iter().map(|&p| c[p]).collect();
        let country_people = bincount(
            &pop_country,
            inp.pop_population.iter().copied(),
            inp.n_countries(),
        );
        let pop_labour_share = inp
            .pop_effective
            .iter()
            .zip(&inp.pop_province)
            .map(|(e, &p)| e / inp.labour_supply[p])
            .collect();
        let pop_country_share = inp
            .pop_population
            .iter()
            .zip(&pop_country)
            .map(|(n, &k)| n / country_people[k])
            .collect();
        let weights = inp.pigl_weights()?;
        let pop_sigma = pop_country.iter().map(|&k| weights.sigma[k]).collect();

        let active_cells = inp.active_cells();
        let (base_demand, base_output) = (inp.base_demand(), inp.base_output());
        let market_floor = active_cells
            .iter()
            .map(|&i| MARKET_FLOOR * (base_demand.data[i] + base_output.data[i]))
            .collect();
        // the active market with the largest base output value: Walras's law clears it
        let price0 = inp.data_state_price();
        let value: Vec<f64> = active_cells
            .iter()
            .map(|&i| price0.data[i] * base_output.data[i])
            .collect();
        let mut dropped = 0;
        for (i, &v) in value.iter().enumerate() {
            if v > value[dropped] {
                dropped = i;
            }
        }
        let spoilage = (0..inp.n_goods())
            .map(|g| match &inp.coverage {
                Some(cover) if inp.traded[g] => inp.storage_loss[g] * cover[g],
                _ => 0.0,
            })
            .collect();
        Ok(Model {
            leg_bins,
            spoilage,
            ent_inputs: inp.ent_inputs(),
            ent_a_va: inp.ent_a_va(),
            ent_s_l: inp.ent_s_l(),
            weights,
            index_weights: inp.index_weights(),
            employed_supply: inp.employed_supply(),
            ln_floor: consumer_index(&inp.index_weights(), &inp.base_price)
                .iter()
                .zip(&inp.nonemployment)
                .map(|(i, v)| libm::log(v / i))
                .collect(),
            dropped,
            natural_rate: false,
            rho: (inp.sigma_fl - 1.0) / inp.sigma_fl,
            market_floor,
            by_labour: Vec::new(),
            active_cells,
            legs,
            ent_country: inp.ent_country(),
            pop_country,
            pop_labour_share,
            pop_country_share,
            pop_dividend_share: inp.dividend_shares(),
            pop_sigma,
            dom_zero: dom.k.iter().map(|k| 0.0 * k).collect(),
            dom_arrive: times(&dom.k, &dom.inv_tau),
            acc_arrive: times(&acc.k, &acc.inv_tau),
            cro_net,
            cro_arrive,
            cro_duty,
            cro_export_tax,
            inp,
            gamma,
        })
    }

    /// Number of unknowns: ln p of the active cells, ln w of the provinces, then the labour of
    /// the enterprises of [`Model::with_labour_unknowns`].
    pub fn n_unknowns(&self) -> usize {
        self.n_prices() + self.by_labour.len()
    }

    /// Number of prices and wages among the unknowns: active cells, then provinces.
    pub fn n_prices(&self) -> usize {
        self.active_cells.len() + self.inp.n_provinces()
    }

    /// The data state's prices (1 for traded goods, p_c for local goods, ADR 0098) and base
    /// wages.
    pub fn data_state(&self) -> Vec<f64> {
        let price = self.inp.data_state_price();
        let mut x: Vec<f64> = self
            .active_cells
            .iter()
            .map(|&i| libm::log(price.data[i]))
            .collect();
        x.extend(self.inp.w0.iter().map(|w| libm::log(*w)));
        x
    }

    /// The active market with the largest base output value, whose equation the price index
    /// replaces: with households paid the wage bill, the values of the goods markets' excess
    /// demands sum to zero (Walras's law), so one of them is implied.
    pub fn dropped_market(&self) -> usize {
        self.active_cells[self.dropped]
    }

    pub fn index_row(&self) -> usize {
        self.dropped
    }

    /// This model with employment held at the natural rate and no floor. Its root is this
    /// model's wherever every floor is slack, and Newton reaches it from the data state, where
    /// labour demand can be several times N: paid the wage bill there, households would spend
    /// it, and goods demand would follow (#993). The solvers start from it.
    pub fn at_natural_rate(&self) -> Result<Model<'a>, String> {
        let mut m = Model::with_gamma(self.inp, self.gamma)?;
        m.natural_rate = true;
        Ok(m)
    }

    /// Makes the labour of each producing enterprise an unknown whose price is over [`THIN`] times
    /// its margin on inputs at `x`, or whose output has an own-price elasticity over [`THIN`], with
    /// ln(MC / p) = 0 at that labour as its equation ([`marginal_cost`]); returns `x` in the new
    /// unknowns. Output read off such a price loses the digits that subtracting the inputs cancels
    /// (the rounding of ln p alone moves ln Q by more than the tolerance), and a small step in the
    /// price takes the whole margin. Output and marginal cost at given labour lose none. A root
    /// here is a root of the prices alone.
    ///
    /// The unknown is v = (L / L(x))^-rho: MC^(-rho / (1 - rho)) is linear in it from the edge
    /// where supply stops to capacity, so Newton follows a country down to no output.
    pub fn with_labour_unknowns(&mut self, x: &[f64]) -> Vec<f64> {
        if self.rho >= -RHO_CD {
            return x.to_vec();
        }
        let s = evaluate(x, self, &self.inp.ent_a);
        let by_labour: Vec<(usize, f64)> = (0..self.inp.ent_province.len())
            .filter(|&e| s.employment[e] > 0.0 && self.is_thin(&s, e))
            .map(|e| (e, s.employment[e]))
            .collect();
        let mut out = x[..self.n_prices()].to_vec();
        out.resize(out.len() + by_labour.len(), 1.0);
        self.set_labour(by_labour);
        out
    }

    /// Makes the labour of the enterprises `by_labour`, ascending, unknowns. Their output is
    /// positive, so its market's ln(D / Q) needs no floor, and under one it would be flat in an
    /// output far below it.
    pub(crate) fn set_labour(&mut self, by_labour: Vec<(usize, f64)>) {
        let g = self.inp.n_goods();
        for &(e, _) in &by_labour {
            let cell = self.inp.ent_province[e] * g + self.inp.ent_good[e];
            if let Ok(i) = self.active_cells.binary_search(&cell) {
                self.market_floor[i] = 0.0;
            }
        }
        self.by_labour = by_labour;
    }

    /// Whether some active cell has no output in `q`: its equation is then flat in its own price.
    pub(crate) fn flat(&self, q: &Mat) -> bool {
        self.active_cells.iter().any(|&i| q.data[i] <= 0.0)
    }

    /// What enterprise `e` pays for the inputs of one unit at `s`.
    fn input_cost(&self, s: &Evaluation, e: usize) -> f64 {
        let row: Vec<f64> = (0..self.inp.n_goods())
            .map(|k| match self.ent_inputs[(e, k)] {
                c if c > 0.0 => c * s.consumer_price[(self.inp.ent_province[e], k)],
                _ => 0.0,
            })
            .collect();
        pairwise_sum(&row)
    }

    /// Whether enterprise `e`'s price at `s` is over [`THIN`] times its margin on inputs, or the
    /// elasticity of its output in it, inputs and the wage held, is over [`THIN`]: the ratio times
    /// theta / ((1 - theta) (1 - rho)), theta labour's elasticity.
    fn is_thin(&self, s: &Evaluation, e: usize) -> bool {
        let price = s.price[(self.inp.ent_province[e], self.inp.ent_good[e])];
        let margin = price - self.input_cost(s, e);
        let supply = self.labour_over_factor(e, s.employment[e]) / (1.0 - self.rho);
        margin * THIN < price * supply.max(1.0)
    }

    /// Labour's share of value added over the fixed factor's at labour `l`, theta / (1 - theta) =
    /// s_L (l / L0)^rho / (1 - s_L).
    fn labour_over_factor(&self, e: usize, l: f64) -> f64 {
        let s_l = self.ent_s_l[e];
        s_l * libm::pow(l / self.inp.ent_l0[e], self.rho) / (1.0 - s_l)
    }

    /// ln of the marginal cost of enterprise `e` at its labour over its price at `s`.
    fn cost_over_price(&self, s: &Evaluation, e: usize) -> f64 {
        let inp = self.inp;
        let p = inp.ent_province[e];
        let (a, va0, l0, s_l) = (inp.ent_a[e], inp.ent_va0[e], inp.ent_l0[e], self.ent_s_l[e]);
        let labour = marginal_cost(s.employment[e], s.wage[p], a, va0, l0, s_l, self.rho);
        libm::log(
            (self.input_cost(s, e) + self.ent_a_va[e] * labour) / s.price[(p, inp.ent_good[e])],
        )
    }

    fn split(&self, x: &[f64]) -> (Mat, Vec<f64>) {
        let inp = self.inp;
        let n = self.active_cells.len();
        let mut price = Mat::zeros(inp.n_provinces(), inp.n_goods());
        for (&cell, v) in self.active_cells.iter().zip(&x[..n]) {
            price.data[cell] = libm::exp(*v);
        }
        (
            price,
            x[n..self.n_prices()]
                .iter()
                .map(|v| libm::exp(*v))
                .collect(),
        )
    }

    /// sum over routes o -> d of the route's leg factors times w_o, for every destination d, home
    /// route (factor 1) included: the origin-side access sums of `Kernel::origin_access_into`.
    pub fn origin_sums(&self, w: &[f64], f: Factors) -> Vec<f64> {
        let inp = self.inp;
        let l = &self.legs;
        let (n_pg, n_ng) = (w.len(), inp.n_goods() * inp.n_gateways());
        let v = bincount(
            &l.a_gate,
            f.acc.iter().zip(&l.a_prov).map(|(k, &i)| k * w[i]),
            n_ng,
        );
        let u = bincount(
            &l.c_to,
            f.cro.iter().zip(&l.c_from).map(|(k, &a)| k * v[a]),
            n_ng,
        );
        let dom = bincount(
            &l.d_to,
            f.dom.iter().zip(&l.d_from).map(|(k, &i)| k * w[i]),
            n_pg,
        );
        let acc = bincount(
            &l.a_prov,
            f.acc.iter().zip(&l.a_gate).map(|(k, &a)| k * u[a]),
            n_pg,
        );
        (0..n_pg).map(|j| w[j] + dom[j] + acc[j]).collect()
    }

    /// [`Model::origin_sums`] of good `g` alone, from its weights `w` (P,): bit-identical to the
    /// good's slice of the all-goods sums, because the legs of different goods share no bin and
    /// each bin adds its legs in table order either way.
    pub fn origin_sums_good(&self, g: usize, w: &[f64], f: Factors) -> Vec<f64> {
        let (l, lb) = (&self.legs, &self.leg_bins);
        let (n_p, n_n) = (self.inp.n_provinces(), self.inp.n_gateways());
        let (op, on) = (g * n_p, g * n_n);
        let (cells, gates) = (op..op + n_p, on..on + n_n);
        let v = lb
            .a_gate
            .gather(gates.clone(), |j| f.acc[j] * w[l.a_prov[j] - op]);
        let u = lb.c_to.gather(gates, |j| f.cro[j] * v[l.c_from[j] - on]);
        let dom = lb
            .d_to
            .gather(cells.clone(), |j| f.dom[j] * w[l.d_from[j] - op]);
        let acc = lb.a_prov.gather(cells, |j| f.acc[j] * u[l.a_gate[j] - on]);
        (0..n_p).map(|j| w[j] + dom[j] + acc[j]).collect()
    }

    /// [`Model::destination_sums`] of good `g` alone, from its weights `r` (P,); bit-identical to
    /// the good's slice of the all-goods sums (see [`Model::origin_sums_good`]).
    pub fn destination_sums_good(&self, g: usize, r: &[f64], f: Factors) -> Vec<f64> {
        let (l, lb) = (&self.legs, &self.leg_bins);
        let (n_p, n_n) = (self.inp.n_provinces(), self.inp.n_gateways());
        let (op, on) = (g * n_p, g * n_n);
        let (cells, gates) = (op..op + n_p, on..on + n_n);
        let y = lb
            .a_gate
            .gather(gates.clone(), |j| f.acc[j] * r[l.a_prov[j] - op]);
        let z = lb.c_from.gather(gates, |j| f.cro[j] * y[l.c_to[j] - on]);
        let dom = lb
            .d_from
            .gather(cells.clone(), |j| f.dom[j] * r[l.d_to[j] - op]);
        let acc = lb.a_prov.gather(cells, |j| f.acc[j] * z[l.a_gate[j] - on]);
        (0..n_p).map(|j| r[j] + dom[j] + acc[j]).collect()
    }

    /// sum over routes o -> d of the route's leg factors times r_d, for every origin o, home
    /// route included: the forward pass of `dispatch`.
    pub fn destination_sums(&self, r: &[f64], f: Factors) -> Vec<f64> {
        let inp = self.inp;
        let l = &self.legs;
        let (n_pg, n_ng) = (r.len(), inp.n_goods() * inp.n_gateways());
        let y = bincount(
            &l.a_gate,
            f.acc.iter().zip(&l.a_prov).map(|(k, &i)| k * r[i]),
            n_ng,
        );
        let z = bincount(
            &l.c_from,
            f.cro.iter().zip(&l.c_to).map(|(k, &b)| k * y[b]),
            n_ng,
        );
        let dom = bincount(
            &l.d_from,
            f.dom.iter().zip(&l.d_to).map(|(k, &i)| k * r[i]),
            n_pg,
        );
        let acc = bincount(
            &l.a_prov,
            f.acc.iter().zip(&l.a_gate).map(|(k, &a)| k * z[a]),
            n_pg,
        );
        (0..n_pg).map(|j| r[j] + dom[j] + acc[j]).collect()
    }

    fn gross(&self) -> Factors<'_> {
        let inp = self.inp;
        Factors {
            dom: &inp.domestic.k,
            acc: &inp.access.k,
            cro: &inp.crossing.k,
        }
    }

    fn arriving(&self) -> Factors<'_> {
        Factors {
            dom: &self.dom_arrive,
            acc: &self.acc_arrive,
            cro: &self.cro_arrive,
        }
    }

    /// Origin weights of active traded origins, Phi, the CES index, the buyer price and alpha,
    /// at posted prices (P, G).
    pub fn sourcing(&self, price: &Mat) -> Sourcing {
        let inp = self.inp;
        let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
        let p = good_major(price);
        let mut w = vec![0.0; n_g * n_p];
        let mut p_low = vec![f64::INFINITY; n_g];
        for g in 0..n_g {
            let act = |i: usize| inp.traded[g] && inp.active[i][g];
            // numpy's min: NaN wins.
            let p_min = (0..n_p).filter(|&i| act(i)).fold(f64::INFINITY, |m, i| {
                let v = p[g * n_p + i];
                if m.is_nan() || v.is_nan() {
                    f64::NAN
                } else {
                    m.min(v)
                }
            });
            for i in (0..n_p).filter(|&i| act(i)) {
                w[g * n_p + i] = libm::pow(p[g * n_p + i] / p_min, -inp.theta[g]);
            }
            p_low[g] = p_min;
        }
        let phi = self.origin_sums(&w, self.gross());
        let per_price: Vec<f64> = w
            .iter()
            .zip(&p)
            .map(|(&w, &p)| if w > 0.0 { w / p } else { 0.0 })
            .collect();
        let arrive = self.origin_sums(&per_price, self.arriving());
        let ces: Vec<f64> = (0..n_g * n_p)
            .map(|j| {
                let g = j / n_p;
                if phi[j] > 0.0 {
                    p_low[g] * libm::pow(phi[j], -1.0 / inp.theta[g])
                } else {
                    f64::INFINITY
                }
            })
            .collect();
        let (index, alpha): (Vec<f64>, Vec<f64>) = match self.gamma {
            Some(gamma) => {
                let gamma = good_major(gamma);
                let index: Vec<f64> = ces.iter().zip(&gamma).map(|(c, g)| g * c).collect();
                let alpha = index
                    .iter()
                    .map(|&q| if q.is_finite() { 1.0 / q } else { 0.0 })
                    .collect();
                (index, alpha)
            }
            None => {
                let alpha: Vec<f64> = arrive
                    .iter()
                    .zip(&phi)
                    .map(|(&a, &f)| if f > 0.0 { a / f } else { 0.0 })
                    .collect();
                let index = alpha
                    .iter()
                    .map(|&a| if a > 0.0 { 1.0 / a } else { f64::INFINITY })
                    .collect();
                (index, alpha)
            }
        };
        Sourcing {
            ces: cells(&ces, n_p, n_g),
            index: cells(&index, n_p, n_g),
            alpha: cells(&alpha, n_p, n_g),
            w,
            phi,
        }
    }

    /// Sourcing of `spend` (P, G), spending by destination, fully filled.
    pub fn flows(&self, price: &Mat, spend: &Mat, src: &Sourcing) -> Flows {
        let inp = self.inp;
        let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
        let n_ng = n_g * inp.n_gateways();
        let (dom, acc, cro) = (&inp.domestic, &inp.access, &inp.crossing);
        let l = &self.legs;
        let (pf, wf, phi) = (good_major(price), &src.w, &src.phi);
        let mut ef = good_major(spend);
        for g in (0..n_g).filter(|&g| !inp.traded[g]) {
            ef[g * n_p..(g + 1) * n_p].fill(0.0);
        }
        let reach: Vec<f64> = ef
            .iter()
            .zip(phi)
            .map(|(&e, &f)| if f > 0.0 { e / f } else { 0.0 })
            .collect();
        let per_price: Vec<f64> = wf
            .iter()
            .zip(&pf)
            .map(|(&w, &p)| if w > 0.0 { w / p } else { 0.0 })
            .collect();
        let net = Factors {
            dom: &dom.k,
            acc: &acc.k,
            cro: &self.cro_net,
        };
        let orders: Vec<f64> = self
            .destination_sums(&reach, net)
            .iter()
            .zip(&per_price)
            .map(|(t, p)| p * t)
            .collect();
        let home: Vec<f64> = per_price.iter().zip(&reach).map(|(p, r)| p * r).collect();
        let arrive: Vec<f64> = if self.gamma.is_some() {
            let alpha = good_major(&src.alpha);
            ef.iter()
                .zip(phi)
                .zip(&alpha)
                .map(|((&e, &f), &a)| if f > 0.0 { e * a } else { 0.0 })
                .collect()
        } else {
            self.origin_sums(&per_price, self.arriving())
                .iter()
                .zip(&reach)
                .map(|(a, r)| r * a)
                .collect()
        };
        let duty_factors = Factors {
            dom: &self.dom_zero,
            acc: &acc.k,
            cro: &self.cro_duty,
        };
        let tariff: Vec<f64> = self
            .origin_sums(wf, duty_factors)
            .iter()
            .zip(wf)
            .zip(&reach)
            .map(|((d, w), r)| r * (d - w))
            .collect();
        let paid: Vec<f64> = ef
            .iter()
            .zip(phi)
            .map(|(&e, &f)| if f > 0.0 { e } else { 0.0 })
            .collect();
        let received: Vec<f64> = pf.iter().zip(&orders).map(|(p, o)| p * o).collect();

        // Country pairs: domestic legs by province countries, crossings by gateway countries.
        let (pc, gc) = (&inp.province_country, &inp.gateway_country);
        let n_pairs = n_c * n_c * n_g;
        let gateway_sum = |values: &[f64]| {
            bincount(
                &l.a_gate,
                acc.k.iter().zip(&l.a_prov).map(|(k, &i)| k * values[i]),
                n_ng,
            )
        };
        let y = gateway_sum(&reach);
        let v = gateway_sum(wf);
        let v_units = gateway_sum(&per_price);
        let pair_dom: Vec<usize> = (0..dom.good.len())
            .map(|j| (pc[dom.row[j]] * n_c + pc[dom.col[j]]) * n_g + dom.good[j])
            .collect();
        let pair_int: Vec<usize> = (0..cro.good.len())
            .map(|j| (gc[cro.row[j]] * n_c + gc[cro.col[j]]) * n_g + cro.good[j])
            .collect();
        let pairs = |origin: &[f64], gate: &[f64]| -> Vec<f64> {
            let domestic = bincount(
                &pair_dom,
                (0..dom.good.len()).map(|j| origin[l.d_from[j]] * dom.k[j] * reach[l.d_to[j]]),
                n_pairs,
            );
            let crossing = bincount(
                &pair_int,
                (0..cro.good.len()).map(|j| gate[l.c_from[j]] * self.cro_net[j] * y[l.c_to[j]]),
                n_pairs,
            );
            domestic.iter().zip(&crossing).map(|(a, b)| a + b).collect()
        };
        Flows {
            orders: cells(&orders, n_p, n_g),
            home: cells(&home, n_p, n_g),
            arrive: cells(&arrive, n_p, n_g),
            paid: cells(&paid, n_p, n_g),
            received: cells(&received, n_p, n_g),
            tariff: cells(&tariff, n_p, n_g),
            pair_value: pairs(wf, &v),
            pair_units: pairs(&per_price, &v_units),
        }
    }

    /// (C,) the export tax each country's gateways collect on `spend` (P, G), spending by
    /// destination (ADR 0908), negative where they pay a subsidy.
    pub fn export_tax(&self, spend: &Mat, src: &Sourcing) -> Vec<f64> {
        let inp = self.inp;
        let (acc, cro, l) = (&inp.access, &inp.crossing, &self.legs);
        if self.cro_export_tax.is_empty() {
            return vec![0.0; inp.n_countries()];
        }
        let n_ng = inp.n_goods() * inp.n_gateways();
        let reach: Vec<f64> = good_major(spend)
            .iter()
            .zip(&src.phi)
            .map(|(&e, &f)| if f > 0.0 { e / f } else { 0.0 })
            .collect();
        let gateway_sum = |values: &[f64]| {
            bincount(
                &l.a_gate,
                acc.k.iter().zip(&l.a_prov).map(|(k, &i)| k * values[i]),
                n_ng,
            )
        };
        let (from, to) = (gateway_sum(&src.w), gateway_sum(&reach));
        let exporter: Vec<usize> = cro.row.iter().map(|&a| inp.gateway_country[a]).collect();
        bincount(
            &exporter,
            (0..cro.good.len()).map(|j| from[l.c_from[j]] * self.cro_export_tax[j] * to[l.c_to[j]]),
            inp.n_countries(),
        )
    }

    /// Scaled excess demand of every market, all labour markets included. A labour market's is
    /// -phi(a, b), phi the Fischer-Burmeister function, a = ln(w / floor) with the floor at the
    /// province's consumer prices, and b = (N - L*) / N the unemployment above the natural rate: zero exactly where
    /// w is at or above its floor, L* at most N and one of them binds (#993). Above the floor
    /// it is (L* - N) / N to first order. Then the equations of the labour that is an unknown
    /// ([`Model::with_labour_unknowns`]).
    pub fn excess_of(&self, s: &Evaluation) -> Vec<f64> {
        let mut r: Vec<f64> = self
            .active_cells
            .iter()
            .zip(&self.market_floor)
            .map(|(&i, eps)| libm::log((s.demand.data[i] + eps) / (s.q.data[i] + eps)))
            .collect();
        r.extend((0..s.wage.len()).map(|p| {
            let n = self.employed_supply[p];
            if self.natural_rate {
                return (s.labour_demand[p] - n) / n;
            }
            let a = libm::log(s.wage[p]) - self.ln_floor[p] - libm::log(s.consumer_index[p]);
            -fischer_burmeister(a, (n - s.labour_demand[p]) / n)
        }));
        r.extend(
            self.by_labour
                .iter()
                .map(|&(e, _)| self.cost_over_price(s, e)),
        );
        r
    }

    /// [`Model::excess_of`] with the dropped market's equation replaced by ln(world price index).
    pub fn market_residual(&self, s: &Evaluation) -> Vec<f64> {
        let mut r = self.excess_of(s);
        r[self.index_row()] = libm::log(s.index);
        r
    }
}

/// phi(a, b) = a + b - sqrt(a^2 + b^2), zero exactly where a >= 0, b >= 0 and ab = 0; in the
/// form 2ab / (a + b + sqrt(a^2 + b^2)) where a + b > 0, which does not cancel.
pub fn fischer_burmeister(a: f64, b: f64) -> f64 {
    let r = libm::hypot(a, b);
    if a + b > 0.0 {
        2.0 * a * b / (a + b + r)
    } else {
        a + b - r
    }
}

/// `production::labour_target_uncapped` of one enterprise: the frictionless wage solves on
/// uncapped targets in Rust too, which keeps labour demand responsive to the wage everywhere.
#[allow(clippy::too_many_arguments)]
fn labour_target(p_va: f64, w: f64, a: f64, va0: f64, l0: f64, s_l: f64, r: f64) -> f64 {
    let q = w * l0 / (p_va * a * va0 * s_l);
    let target = if r.abs() < RHO_CD {
        l0 * libm::pow(q, 1.0 / (s_l - 1.0))
    } else {
        let bracket = (libm::pow(q, r / (1.0 - r)) - s_l) / (1.0 - s_l);
        if bracket > 0.0 {
            l0 * libm::pow(bracket.abs(), -1.0 / r)
        } else if r < 0.0 {
            0.0
        } else {
            f64::INFINITY
        }
    };
    if p_va <= 0.0 {
        0.0
    } else if w <= 0.0 {
        f64::INFINITY
    } else {
        target
    }
}

/// w / (dVA/dL) at labour `l`, for rho < 0: the value-added price at which [`labour_target`] is
/// `l`. At no labour it is the price below which nothing is produced, w L0 / (A VA0 s_L^(1/rho)).
fn marginal_cost(l: f64, w: f64, a: f64, va0: f64, l0: f64, s_l: f64, r: f64) -> f64 {
    let share = s_l + (1.0 - s_l) * libm::pow(l / l0, -r);
    w * l0 / (a * va0 * s_l) * libm::pow(share, (r - 1.0) / r)
}

/// `production::value_added`.
fn value_added(a: f64, va0: f64, l0: f64, s_l: f64, r: f64, labour: f64) -> f64 {
    let x = labour / l0;
    if r.abs() < RHO_CD {
        a * va0 * libm::pow(x, s_l)
    } else {
        a * va0 * libm::pow((1.0 - s_l) + s_l * libm::pow(x, r), 1.0 / r)
    }
}

/// Every quantity of the steady state at the unknowns `x` ([`Model::n_unknowns`]), with
/// productivity `a` per enterprise (the inputs' A for the reference solve).
pub fn evaluate(x: &[f64], m: &Model, a: &[f64]) -> Evaluation {
    let inp = m.inp;
    let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
    let n_e = inp.ent_province.len();
    let traded = &inp.traded;
    let (price, wage) = m.split(x);
    let src = m.sourcing(&price);
    let consumer = Mat::from_fn(n_p, n_g, |p, g| {
        if traded[g] {
            src.index[(p, g)]
        } else {
            price[(p, g)]
        }
    });

    // E1, E2: frictionless labour target at the price index of inputs, output at the own price;
    // an unknown where it is one.
    let mut own = m.by_labour.iter().zip(&x[m.n_prices()..]).peekable();
    let (ep, eg) = (&inp.ent_province, &inp.ent_good);
    let coef = &m.ent_inputs;
    let mut row = vec![0.0; n_g];
    let mut sale = Vec::with_capacity(n_e);
    let mut l_star = Vec::with_capacity(n_e);
    let mut y = Vec::with_capacity(n_e);
    let mut out = Mat::zeros(n_p, n_g);
    for e in 0..n_e {
        for (k, v) in row.iter_mut().enumerate() {
            let c = coef[(e, k)];
            *v = if c > 0.0 {
                c * consumer[(ep[e], k)]
            } else {
                0.0
            };
        }
        let input_index = pairwise_sum(&row);
        let s = price[(ep[e], eg[e])];
        let (va0, l0, s_l) = (inp.ent_va0[e], inp.ent_l0[e], m.ent_s_l[e]);
        let l = match own.next_if(|((o, _), _)| *o == e) {
            Some(((_, from), v)) => from * libm::pow(v.max(0.0), -1.0 / m.rho),
            None => {
                let p_va = (s - input_index) / m.ent_a_va[e];
                labour_target(p_va, wage[ep[e]], a[e], va0, l0, s_l, m.rho)
            }
        };
        let v = value_added(a[e], va0, l0, s_l, m.rho, l) / m.ent_a_va[e];
        out[(ep[e], eg[e])] += v;
        sale.push(s);
        l_star.push(l);
        y.push(v);
    }

    // E3, enterprises: traded inputs bought at q_d, so arrivals replace use, local inputs at the
    // province price.
    let mut cost = Vec::with_capacity(n_e);
    let mut spend_int = Mat::zeros(n_p, n_g);
    let mut local_use = Mat::zeros(n_p, n_g);
    let mut local_row = vec![0.0; n_g];
    for e in 0..n_e {
        let p = ep[e];
        for k in 0..n_g {
            let c = coef[(e, k)];
            let u = c * y[e];
            let q = consumer[(p, k)];
            row[k] = if c > 0.0 && traded[k] && q.is_finite() {
                u * q
            } else {
                0.0
            };
            local_row[k] = if traded[k] { 0.0 } else { price[(p, k)] * u };
        }
        cost.push(pairwise_sum(&row) + pairwise_sum(&local_row));
        for k in 0..n_g {
            spend_int[(p, k)] += row[k];
            local_use[(p, k)] += if traded[k] { 0.0 } else { coef[(e, k)] * y[e] };
        }
    }
    let labour_demand = bincount(ep, l_star.iter().copied(), n_p);
    let mut profit: Vec<f64> = (0..n_e)
        .map(|e| sale[e] * y[e] - wage[ep[e]] * l_star[e] - cost[e])
        .collect();
    // where labour is an unknown the price is the marginal cost, and the profit is the fixed
    // factor's income at it: sales less costs would cancel nearly all their digits
    for &(e, _) in &m.by_labour {
        profit[e] = wage[ep[e]] * l_star[e] / m.labour_over_factor(e, l_star[e]);
    }

    // E3, households: PIGL per pop (ADR 0021) at its province's consumer prices and its mean
    // income per person. E4: a pop earns its effective-labour share e_k LF_k / L^s of its
    // province's wage bill w L* (w (1 - u*) L^s where labour clears), its dividend share of its country's profit pool (ADR
    // 0104; the foreign-owned part f of a positive profit paid to the host's owners, ADR 0310)
    // and market cash, and its population share of its country's rebate, the tariff share of
    // its spending and the export tax on what it ships (national ownership, as `equilibrium.rs`); rebates
    // depend on household spending, so income is a fixed point. A pop also receives its
    // country's transfer D_c = s_c Y (ADR 0100), Y world income, in proportion to its income,
    // and spends income + D_c.
    let ones = Mat::filled(n_p, n_g, 1.0);
    let duty_share = m.flows(&price, &ones, &src).tariff;
    let c = &inp.province_country;
    let kp = &inp.pop_province;
    let kc = &m.pop_country;
    let people = &inp.pop_population;
    let n_k = kp.len();
    // ADR 0091: each origin of a stored good buys its output and sells Q / (1 + delta s), the
    // rest replacing spoilage, a cash loss its country's profit pool carries (merchant rule)
    let mut country_profit = vec![0.0; n_c];
    let mut abroad = vec![0.0; n_c];
    for (e, &x) in profit.iter().enumerate() {
        let h = m.ent_country[e];
        let out = if inp.foreign.rows == 0 {
            0.0
        } else {
            inp.foreign[(h, inp.ent_good[e])] * x.max(0.0)
        };
        country_profit[h] += x - out;
        abroad[h] += out;
    }
    for (h, &paid) in abroad.iter().enumerate().filter(|(_, x)| **x > 0.0) {
        for (o, slot) in country_profit.iter_mut().enumerate() {
            *slot += inp.owners[(h, o)] * paid;
        }
    }
    for p in 0..n_p {
        for g in (0..n_g).filter(|&g| m.spoilage[g] > 0.0) {
            let share = m.spoilage[g] / (1.0 + m.spoilage[g]);
            country_profit[c[p]] -= price[(p, g)] * out[(p, g)] * share;
        }
    }
    let earned: Vec<f64> = (0..n_k)
        .map(|k| {
            let employed = if m.natural_rate {
                m.employed_supply[kp[k]]
            } else {
                labour_demand[kp[k]]
            };
            m.pop_labour_share[k] * (wage[kp[k]] * employed)
                + m.pop_dividend_share[k] * country_profit[kc[k]]
        })
        .collect();
    let duty_bill = |spend: &Mat| -> Vec<f64> {
        let rows = Mat::from_fn(n_p, n_g, |p, g| duty_share[(p, g)] * spend[(p, g)]).row_sums();
        let mut bill = bincount(c, rows, n_c);
        for (b, x) in bill.iter_mut().zip(m.export_tax(spend, &src)) {
            *b += x;
        }
        bill
    };
    let from_inputs = duty_bill(&spend_int);
    let prices_k = consumer.select_rows(kp);
    let pop_income_at = |rebate: &[f64]| -> Vec<f64> {
        (0..n_k)
            .map(|k| earned[k] + m.pop_country_share[k] * rebate[kc[k]])
            .collect()
    };
    let mut rebate = vec![0.0; n_c];
    let mut spend_hh = Mat::zeros(n_p, n_g);
    for _ in 0..MAX_REBATE_ITERATIONS {
        let pop_income = with_transfers(&pop_income_at(&rebate), kc, &inp.transfer);
        let per_person: Vec<f64> = (0..n_k)
            .map(|k| {
                if people[k] > 0.0 {
                    pop_income[k] / people[k]
                } else {
                    0.0
                }
            })
            .collect();
        let share = demand::shares(
            &m.weights,
            kc,
            &prices_k,
            &per_person,
            &m.pop_sigma,
            &inp.category,
            inp.sigma_demand,
            &inp.pigl,
        );
        spend_hh = Mat::zeros(n_p, n_g);
        for k in 0..n_k {
            for g in 0..n_g {
                spend_hh[(kp[k], g)] += if pop_income[k] > 0.0 {
                    share[(k, g)] * pop_income[k]
                } else {
                    0.0
                };
            }
        }
        let nxt: Vec<f64> = from_inputs
            .iter()
            .zip(duty_bill(&spend_hh))
            .map(|(a, b)| a + b)
            .collect();
        let done = nxt
            .iter()
            .zip(&rebate)
            .all(|(n, r)| (n - r).abs() <= REBATE_TOL * n.abs().max(1e-300));
        rebate = nxt;
        if done {
            break;
        }
    }
    let income = bincount(kp, pop_income_at(&rebate), n_p);

    let spend = Mat::from_fn(n_p, n_g, |p, g| {
        if traded[g] {
            spend_hh[(p, g)] + spend_int[(p, g)]
        } else {
            0.0
        }
    });
    let flows = m.flows(&price, &spend, &src);
    let demand = Mat::from_fn(n_p, n_g, |p, g| {
        if traded[g] {
            flows.orders[(p, g)] * (1.0 + m.spoilage[g])
        } else {
            let pr = price[(p, g)];
            let hh = if pr > 0.0 { spend_hh[(p, g)] / pr } else { 0.0 };
            hh + local_use[(p, g)]
        }
    });
    // As `EconWorld::world_price_index`: cells with no reachable origin are left out.
    let reached = |i: usize| consumer.data[i].is_finite();
    let weights: Vec<f64> = (0..n_p * n_g)
        .map(|i| {
            if reached(i) {
                m.index_weights.data[i]
            } else {
                0.0
            }
        })
        .collect();
    let weighted: Vec<f64> = (0..n_p * n_g)
        .map(|i| weights[i] * if reached(i) { consumer.data[i] } else { 0.0 })
        .collect();
    let index = pairwise_sum(&weighted) / pairwise_sum(&weights);
    let by_province = consumer_index(&m.index_weights, &consumer);

    Evaluation {
        value_added: (0..n_e).map(|e| sale[e] * y[e] - cost[e]).collect(),
        supply: Mat::from_fn(n_p, n_g, |p, g| if traded[g] { out[(p, g)] } else { 0.0 }),
        labour_demand,
        q: out,
        price,
        wage,
        employment: l_star,
        output: y,
        consumer_price: consumer,
        spend,
        flows,
        demand,
        income,
        index,
        consumer_index: by_province,
    }
}

/// (P,) each province's consumer price index: its row of the world price index's weights over
/// `price`, leaving out cells with no reachable origin.
pub fn consumer_index(weights: &Mat, price: &Mat) -> Vec<f64> {
    (0..price.rows)
        .map(|p| {
            let (w, q) = (weights.row(p), price.row(p));
            let reached = |g: &usize| q[*g].is_finite();
            let g = (0..q.len()).filter(reached);
            let num: Vec<f64> = g.clone().map(|g| w[g] * q[g]).collect();
            let den: Vec<f64> = g.map(|g| w[g]).collect();
            pairwise_sum(&num) / pairwise_sum(&den)
        })
        .collect()
}

/// What each pop spends, its `income` plus its share of its country's transfer D_c = (rho_c -
/// rho_bar) Y_c (ADRs 0100, 0315): Y_c the country's income, `share` rho_c minus its current
/// account over its GDP, rho_bar = sum_c rho_c Y_c / sum_c Y_c so the transfers net to zero, the
/// pop's share its income over its country's: it spends (1 + rho_c - rho_bar) times its income.
pub fn with_transfers(income: &[f64], country: &[usize], share: &[f64]) -> Vec<f64> {
    if share.iter().all(|&s| s == 0.0) {
        return income.to_vec();
    }
    let national = bincount(country, income.iter().copied(), share.len());
    let world = pairwise_sum(&national);
    let weighted: Vec<f64> = share.iter().zip(&national).map(|(s, y)| s * y).collect();
    let rho_bar = if world > 0.0 {
        pairwise_sum(&weighted) / world
    } else {
        0.0
    };
    income
        .iter()
        .zip(country)
        .map(|(&m, &c)| m + (share[c] - rho_bar) * m)
        .collect()
}

/// Scaled excess demand of every market at `x`, all labour markets included, at the inputs' A.
pub fn excess(x: &[f64], m: &Model) -> Vec<f64> {
    m.excess_of(&evaluate(x, m, &m.inp.ent_a))
}

/// [`excess`] with the dropped market's equation replaced by ln(world price index).
pub fn residual(x: &[f64], m: &Model) -> Vec<f64> {
    m.market_residual(&evaluate(x, m, &m.inp.ent_a))
}

#[cfg(test)]
mod marginal_cost_tests {
    use super::{labour_target, marginal_cost, value_added};

    /// The marginal cost inverts supply, and at no output is the price where supply stops.
    #[test]
    fn marginal_cost_inverts_supply_down_to_the_shutdown_price() {
        let (w, a, va0, l0, s_l) = (1.3, 0.8, 5.0, 2.0, 0.6);
        for sigma in [0.5, 0.8] {
            let r = (sigma - 1.0) / sigma;
            for x in [1e-4, 1e-2, 1.0, 5.0] {
                let p = marginal_cost(x * l0, w, a, va0, l0, s_l, r);
                let l = labour_target(p, w, a, va0, l0, s_l, r);
                assert!(
                    (l / (x * l0) - 1.0).abs() < 1e-9,
                    "sigma {sigma} x {x}: {l}"
                );
                let va = |l: f64| value_added(a, va0, l0, s_l, r, l);
                let d = 1e-5 * x * l0;
                let mpl = (va(x * l0 + d) - va(x * l0 - d)) / (2.0 * d);
                assert!(
                    (p * mpl / w - 1.0).abs() < 1e-8,
                    "sigma {sigma} x {x}: {mpl}"
                );
            }
            let edge = marginal_cost(0.0, w, a, va0, l0, s_l, r);
            assert_eq!(
                labour_target(edge * (1.0 - 1e-12), w, a, va0, l0, s_l, r),
                0.0
            );
            assert!(labour_target(edge * 1.001, w, a, va0, l0, s_l, r) > 0.0);
        }
    }
}

#[cfg(test)]
mod bin_tests {
    use super::{Bins, GATHER_CHUNK};

    /// A gather over bins of several chunks gives the scatter's sums bit for bit, on any number of
    /// threads.
    #[test]
    fn gather_is_the_scatter_bit_for_bit() {
        let n = 3 * GATHER_CHUNK + 7;
        let legs = 40 * n;
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let key: Vec<usize> = (0..legs).map(|_| (next() % n as u64) as usize).collect();
        let term: Vec<f64> = (0..legs)
            .map(|_| (next() >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 0.7)
            .collect();
        let mut scatter = vec![0.0; n];
        for (&k, t) in key.iter().zip(&term) {
            scatter[k] += t;
        }
        let bins = Bins::new(&key, n);
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        for threads in [1, 2, 4] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            let got = pool.install(|| bins.gather(0..n, |j| term[j]));
            assert_eq!(bits(&got), bits(&scatter), "{threads} threads");
        }
        let tail = bins.gather(n - 5..n, |j| term[j]);
        assert_eq!(bits(&tail), bits(&scatter[n - 5..]));
    }
}
