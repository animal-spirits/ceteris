//! The price-gain cap of coupled blocks of markets (ADR 0267; trade SPEC, Stability region, Block
//! gain): each country's traded and local cells, joined through the tick by substitution between
//! origins of a good, by its enterprises' input orders, input costs and wages, and by its
//! households' income and demand, are linearized together; a block beyond the margin m (P03d) of
//! its stability limit that ADR 0263 gives each market alone gets its limit gain stored, and runs
//! cap each of its cells at the share m of it.

use rayon::prelude::*;

use ceteris_econ::EconParams;
use ceteris_reference::demand;
use ceteris_reference::io::{Inputs, Mat};
use ceteris_reference::model::{Factors, Model, Sourcing, good_major};
use ceteris_trade::{PriceAnchor, ReLoop, TradeParams, cell_policies};

use crate::steady::{COVER, Steady};

/// Ticks of the linear map over which the spectral radius is measured; the growth rate is read
/// over the second half, after the transient of the start vector.
pub const ITERATIONS: usize = 4000;
/// A block counts as stable while its measured spectral radius is at most 1 + TOLERANCE (P157):
/// a market capped by ADR 0263 sits at its own limit (radius 1) in the test map at gains / m, and
/// the measurement reads a radius to about 1e-3 at ITERATIONS.
pub const TOLERANCE: f64 = 2e-3;
/// Halvings of the scale interval [0, 1]: a scale to 2^-12.
pub const BISECTIONS: usize = 12;
/// Relative step of the central differences of household demand.
const STEP: f64 = 1e-5;

/// How a block's wages move (econ SPEC, Wages).
#[derive(Clone, Debug, PartialEq)]
pub enum Wage {
    /// Held at the steady state: the map at given wages, as J2 is.
    Given,
    /// Frictionless: each province's wage clears its labour market within the tick.
    Clearing,
    /// The wage rule dlnw = kappa_w x (P39) on last tick's wage, at the gain of a rise and of a
    /// cut, (1 - delta_w) kappa_w (P40): the block is stable when the map is under both. Each
    /// province's gains are capped as the run caps them (econ SPEC, Wage rule): scaled by
    /// min(1, 2 share / (kappa_w Lambda_p)), share the gain share P03d and Lambda_p = sum L beta
    /// of its enterprises.
    Rule {
        /// kappa_w, the gain of a rise.
        rise: f64,
        /// (1 - delta_w) kappa_w, the gain of a cut.
        cut: f64,
        /// The gain share P03d of the cap.
        share: f64,
    },
}

/// An enterprise of the block's country.
#[derive(Clone, Debug, PartialEq)]
pub struct Enterprise {
    /// Block index of the cell it sells in and its share of that cell's output; `None` when it
    /// sells in no cell of the block.
    pub own: Option<(usize, f64)>,
    /// Elasticity of its output to its own price at given wage and input prices.
    pub eps: f64,
    /// Block index of its province (labour market).
    pub province: usize,
    /// beta = eps a_VA, the elasticity of its output to the wage.
    pub wage: f64,
    /// L0 / (L^s s_L): its weight in its province's excess labour demand per unit of output.
    pub labour: f64,
}

/// An input of an enterprise at a place: a traded slot (orders through the order-up-to position)
/// or a local cell (drawn from this tick's output).
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub enterprise: usize,
    /// Place index: a cell below the block's cell count, else a slot.
    pub place: usize,
    /// At a slot spend / Phi_d, so that sum_s u_is v is the share of i's orders it places; at a
    /// local cell its draw over the cell's output.
    pub v: f64,
    /// c: eps times the input's cost share, the elasticity of its output to the place's price.
    pub cost: f64,
    /// Its spending there over the country's profit pool.
    pub spend: f64,
}

/// A route of a cell's good to a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub slot: usize,
    pub cell: usize,
    /// The cell's share of the slot's buyer price index.
    pub a: f64,
    /// Units the cell ships per unit of the slot's z over its orders.
    pub u: f64,
    /// d L_s / d x_cell, the move of the slot's expected months in transit with the cell's price:
    /// -theta a (lag - L_s), lag 0 at home and 1 over a domestic leg.
    pub lead: f64,
}

/// A province's labour market and households.
#[derive(Clone, Debug, PartialEq)]
pub struct Province {
    /// sum L0 / L^s = 1 - u*: employment over labour supply.
    pub employed: f64,
    /// Its wage bill over the country's profit pool.
    pub bill: f64,
}

/// Households' demand of one province at one place (a slot or a local cell), each term over the
/// slot's Phi_d (z units) or the cell's output (e units).
#[derive(Clone, Debug, PartialEq)]
pub struct Household {
    pub province: usize,
    pub place: usize,
    /// Spending change per relative change of the province's wage bill.
    pub wage: f64,
    /// Spending change per relative change of the country's profit pool, paid last tick.
    pub pool: f64,
    /// Spending: the units term, units = spending / price.
    pub spend: f64,
    /// (place, spending change per log price of the place at this tick's E3).
    pub prices: Vec<(usize, f64)>,
}

/// A competitively stored good's origin cell (ADR 0091; trade SPEC, Storage loop and Block gain):
/// its stock deviation sigma = dS / S* and its expectation pi^e_og are states of the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub cell: usize,
    /// rho = 1 / (1 + delta s), the share of output that buyers take at the steady state.
    pub rho: f64,
    /// P56 delta and P02 s.
    pub delta: f64,
    pub cover: f64,
    /// psi c = psi zeta (k + delta), the storage order's response to cover (P144, P145).
    pub pull: f64,
    /// P144 psi.
    pub psi: f64,
    /// P146 g_s.
    pub gain: f64,
    /// Under the storage switch (RFC 0419, ADR 0541) the cell's loop
    /// ([`TradeParams::re_loop`]), which replaces `pull`, `psi` and `gain`, with the normal
    /// supply's deviation n in place of pi.
    pub re: Option<ReLoop>,
}

/// A cell with the stock term (ADR 0574; trade SPEC, Block stock limit): coverage s > 0 and its
/// good not competitively stored. Its stock deviation sigma = dS / S* is a state of the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Stocked {
    pub cell: usize,
    /// P02 s_g.
    pub cover: f64,
    /// L2_cell, its per-market kappa2 limit at its price gain, read up to [`STOCK_UPTO`].
    pub limit: f64,
}

/// The money-anchored rule's price step in the block (ADR 0575): each cell's step is
/// own_i (e_i - l_g) + good_gain_g (l_g - lbar) - nominal nu, with l_g and lbar the means of e
/// over the block's cells at their world weights and nu the block's places' share of the index.
/// A gain scale multiplies own_i alone: the block limit of a_o is read at the good gains and
/// the anchor gain as run (ADR 0591).
#[derive(Clone, Debug, PartialEq)]
pub struct Anchored {
    /// a_o of each cell at its cap (ADR 0562).
    pub own: Vec<f64>,
    /// Each cell's good.
    pub good: Vec<usize>,
    /// kappa_b of each good at its cap (ADR 0563), by good.
    pub good_gain: Vec<f64>,
    /// Each cell's weight p (Q + D) / 2 over its good's world sum.
    pub within: Vec<f64>,
    /// Each cell's weight p (Q + D) / 2 over the world sum of all markets.
    pub across: Vec<f64>,
    /// P177 kappa_m.
    pub nominal: f64,
    /// (place, its share of the change of the world price index).
    pub index: Vec<(usize, f64)>,
}

/// The largest stock gain a cell's per-market limit is read to: a step that closes the whole
/// relative stock gap in one tick.
pub const STOCK_UPTO: f64 = 1.0;

/// The grid steps over [0, U] on which [`Block::stock_limit`] looks for the first unstable
/// stock level, a power of 2.
pub const STOCK_SCAN: usize = 16;

/// The linearized tick of one country's cells (trade SPEC, Block gain). With x the log price
/// deviations of the cells, q the output deviations of the enterprises, omega the provinces'
/// log wage deviations, W the wage bills', P the profit pool's, y the buyer prices of the slots
/// and a place's price that of its cell or slot:
///
/// ```text
/// y_s,t   = sum_(o -> s) a_os x_o,t
/// q*_k    = eps_k x_own(k),t - sum_(places of k) c_kr price_r,t-1
/// omega_t = sum_k L_k q*_k / sum_k L_k beta_k            (Clearing; omega_(t-1) under the rule)
/// omega_t = omega_t-1 + kappa_w sum_k L_k (q*_k - beta_k omega_t-1)               (Rule)
/// q_k     = (1 - eta) q_k,t-1 + eta (q*_k - beta_k omega)
/// W_p     = omega_p,t + sum_(k at p) L_k q_k / employed_p
/// L_s,t   = sum_(o -> s) l_os x_o,t                              expected months in transit
/// z_s     = sum_(k at s) v_ks (q_k + H_s (q_k - q_k,t-1) + L_s,t - L_s,t-1) + households
/// o_i     = - sum_j E_ij x_j + sum_s u_is z_s + draws + households       orders over Q
/// e_i     = o_i - sum_(k own i) w_k q_k [+ rho ((delta s - psi c) sigma_i + psi pi_i) stored]
/// P_t     = sum_i R_i (x_i + o_i / r_i) - sum_p B_p W_p - sum_inputs spend (price + units)
/// x_i,t+1 = x_i,t + kappa_i e_i
/// sigma_i,t+1 = (1 - delta) sigma_i + (q_i / rho - o_i / r_i) / s                    stored
/// pi_i,t+1    = (1 - g_s) pi_i + g_s kappa_i e_i                                     stored
/// ```
///
/// with r_i the storage order's factor on a stored cell's orders (1 elsewhere): o_i / r_i is
/// the relative change of its buyers' orders D, which its sales and so its revenue follow.
/// Under the storage switch (RFC 0419, ADR 0541) a stored cell's r_i is rho R and its states
/// are (sigma, n), n the normal supply's deviation, with its loop's coefficients
/// ([`TradeParams::re_loop`]):
///
/// ```text
/// e_i     = o_i - a sum_(k own i) w_k q_k + C' sigma_i - lambda I' m n_i
/// n_i,t+1 = (1 - g_n) n_i + g_n sum_(k own i) w_k q_k
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// kappa_cell of each cell (ADR 0263).
    pub gain: Vec<f64>,
    /// J of each cell, the loop gain kappa_cell is capped by (`MarketElasticity::j`).
    pub j: Vec<f64>,
    /// (cell (P, G) good-major, place): where each of the country's (province, good) consumer
    /// prices moves with the block, as its households buy there.
    pub consumer: Vec<(usize, usize)>,
    /// (i, j, E_ij): elasticity of the units ordered at traded cell i to the price of j at given
    /// units of each buyer.
    pub demand: Vec<(usize, usize, f64)>,
    pub enterprises: Vec<Enterprise>,
    /// H_s of each slot: the months of use the order-up-to position holds, 1 + cover + lead.
    pub hold: Vec<f64>,
    pub inputs: Vec<Input>,
    pub routes: Vec<Route>,
    pub provinces: Vec<Province>,
    pub households: Vec<Household>,
    /// R_i of each cell, its sales over the country's profit pool.
    pub revenue: Vec<f64>,
    /// r_i of each cell: the storage order's factor on its orders' elasticity
    /// (`TradeParams::order_response`), 1 for a cell whose good is not stored.
    pub response: Vec<f64>,
    /// The stored cells, whose stock and expectation (normal supply under the switch) are
    /// states.
    pub stored: Vec<Stored>,
    /// The cells with the stock term, whose stock is a state (ADR 0574).
    pub stocked: Vec<Stocked>,
    /// The stock level K: each stocked cell's stock gain is min(K, L2_cell); 0 leaves the term
    /// out (the map of ADR 0267).
    pub stock: f64,
    /// The money-anchored rule's step in place of kappa_i e_i (ADR 0575).
    pub anchored: Option<Anchored>,
    pub wage: Wage,
}

/// Start vector of the measurement: fixed, and with no symmetry a block could keep it off an
/// unstable mode (splitmix64 of the state index, in [-1, 1)).
fn start(i: usize) -> f64 {
    let mut z = (i as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// The work vectors of one step of the map.
struct Work {
    now: Vec<f64>,
    then: Vec<f64>,
    target: Vec<f64>,
    q: Vec<f64>,
    num: Vec<f64>,
    den: Vec<f64>,
    set_at: Vec<f64>,
    omega: Vec<f64>,
    bill: Vec<f64>,
    z: Vec<f64>,
    lead: Vec<f64>,
    e: Vec<f64>,
    made: Vec<f64>,
    orders: Vec<f64>,
    flow: Vec<f64>,
    level: Vec<f64>,
}

impl Block {
    fn cells(&self) -> usize {
        self.gain.len()
    }

    /// Length of the state: x, x_t-1, q_t-1, omega_t-1, P_t-1, then (sigma, pi) of each stored
    /// cell and sigma of each stocked cell.
    pub fn dimension(&self) -> usize {
        2 * self.cells()
            + self.enterprises.len()
            + self.provinces.len()
            + 1
            + 2 * self.stored.len()
            + self.stocked.len()
    }

    /// The gains of the wage rule the map is measured at: one, or a rise and a cut.
    fn wage_gains(&self) -> Vec<f64> {
        match self.wage {
            Wage::Given | Wage::Clearing => vec![0.0],
            Wage::Rule { rise, cut, .. } => vec![rise, cut],
        }
    }

    fn work(&self) -> Work {
        let (n, n_e, n_p) = (self.cells(), self.enterprises.len(), self.provinces.len());
        let places = n + self.hold.len();
        Work {
            now: vec![0.0; places],
            then: vec![0.0; places],
            target: vec![0.0; n_e],
            q: vec![0.0; n_e],
            num: vec![0.0; n_p],
            den: vec![0.0; n_p],
            set_at: vec![0.0; n_p],
            omega: vec![0.0; n_p],
            bill: vec![0.0; n_p],
            z: vec![0.0; self.hold.len()],
            lead: vec![0.0; self.hold.len()],
            e: vec![0.0; n],
            made: vec![0.0; n],
            orders: vec![0.0; n],
            flow: vec![0.0; n],
            level: vec![0.0; self.anchored.as_ref().map_or(0, |a| a.good_gain.len())],
        }
    }

    /// One tick of the map at gains `scale` kappa_i, employment speed `eta` and wage gain
    /// `wage_gain`, from `state` to `next` (layout of [`Block::dimension`]).
    fn step(
        &self,
        scale: f64,
        eta: f64,
        wage_gain: f64,
        state: &[f64],
        next: &mut [f64],
        w: &mut Work,
    ) {
        let (n, n_e, n_p) = (self.cells(), self.enterprises.len(), self.provinces.len());
        let (x, rest) = state.split_at(n);
        let (xp, rest) = rest.split_at(n);
        let (qp, rest) = rest.split_at(n_e);
        let (wp, pool, held) = (&rest[..n_p], rest[n_p], &rest[n_p + 1..]);
        w.now[..n].copy_from_slice(x);
        w.then[..n].copy_from_slice(xp);
        w.now[n..].iter_mut().for_each(|v| *v = 0.0);
        w.then[n..].iter_mut().for_each(|v| *v = 0.0);
        w.lead.iter_mut().for_each(|v| *v = 0.0);
        for r in &self.routes {
            w.now[n + r.slot] += r.a * x[r.cell];
            w.then[n + r.slot] += r.a * xp[r.cell];
            w.lead[r.slot] += r.lead * (x[r.cell] - xp[r.cell]);
        }
        for (k, ent) in self.enterprises.iter().enumerate() {
            w.target[k] = ent.own.map_or(0.0, |(i, _)| ent.eps * x[i]);
        }
        for input in &self.inputs {
            w.target[input.enterprise] -= input.cost * w.then[input.place];
        }
        // w.set_at: the wage the targets are set at; w.omega: the wage paid this tick
        w.num.iter_mut().for_each(|v| *v = 0.0);
        w.den.iter_mut().for_each(|v| *v = 0.0);
        for (k, ent) in self.enterprises.iter().enumerate() {
            w.num[ent.province] += ent.labour * w.target[k];
            w.den[ent.province] += ent.labour * ent.wage;
        }
        for (p, &last) in wp.iter().enumerate() {
            let (num, den) = (w.num[p], w.den[p]);
            (w.set_at[p], w.omega[p]) = match self.wage {
                Wage::Given => (0.0, 0.0),
                Wage::Clearing if den > 0.0 => (num / den, num / den),
                Wage::Clearing => (0.0, 0.0),
                Wage::Rule { rise, share, .. } => {
                    let cap = if rise * den > 2.0 * share {
                        2.0 * share / (rise * den)
                    } else {
                        1.0
                    };
                    (last, last + cap * wage_gain * (num - den * last))
                }
            };
            w.bill[p] = w.omega[p];
        }
        for (k, ent) in self.enterprises.iter().enumerate() {
            let p = ent.province;
            w.q[k] = (1.0 - eta) * qp[k] + eta * (w.target[k] - ent.wage * w.set_at[p]);
            let employed = self.provinces[p].employed;
            if employed > 0.0 {
                w.bill[p] += ent.labour * w.q[k] / employed;
            }
        }
        w.z.iter_mut().for_each(|v| *v = 0.0);
        w.e.iter_mut().for_each(|v| *v = 0.0);
        let mut new_pool = 0.0;
        for input in &self.inputs {
            let k = input.enterprise;
            let units = if input.place < n {
                w.e[input.place] += input.v * w.q[k];
                w.q[k]
            } else {
                let s = input.place - n;
                let units = w.q[k] + self.hold[s] * (w.q[k] - qp[k]) + w.lead[s];
                w.z[s] += input.v * units;
                units
            };
            new_pool -= input.spend * (w.now[input.place] + units);
        }
        for h in &self.households {
            let mut d = h.wage * w.bill[h.province] + h.pool * pool - h.spend * w.now[h.place];
            for &(r, c) in &h.prices {
                d += c * w.now[r];
            }
            if h.place < n {
                w.e[h.place] += d;
            } else {
                w.z[h.place - n] += d;
            }
        }
        for &(i, j, d) in &self.demand {
            w.e[i] -= d * x[j];
        }
        for r in &self.routes {
            w.e[r.cell] += r.u * w.z[r.slot];
        }
        w.made.iter_mut().for_each(|v| *v = 0.0);
        for (k, ent) in self.enterprises.iter().enumerate() {
            if let Some((i, share)) = ent.own {
                w.made[i] += share * w.q[k];
            }
        }
        w.orders.copy_from_slice(&w.e);
        // revenue follows the buyers' orders o / r_i (sales), not the storage order in o; at
        // r_i = 1 this is x + made + e bit for bit
        for ((((e, &made), &r), &x), &resp) in
            w.e.iter_mut()
                .zip(&w.made)
                .zip(&self.revenue)
                .zip(x)
                .zip(&self.response)
        {
            *e -= made;
            new_pool += r * (x + made / resp + *e / resp);
        }
        for (k, st) in self.stored.iter().enumerate() {
            let (i, sigma, pi) = (st.cell, held[2 * k], held[2 * k + 1]);
            w.e[i] += match st.re {
                None => st.rho * ((st.delta * st.cover - st.pull) * sigma + st.psi * pi),
                Some(lp) => (1.0 - lp.supply) * w.made[i] + lp.stock * sigma - lp.normal * pi,
            };
        }
        for (p, prov) in self.provinces.iter().enumerate() {
            new_pool -= prov.bill * w.bill[p];
        }
        let (nx, rest) = next.split_at_mut(n);
        let (nxp, rest) = rest.split_at_mut(n);
        let (nqp, rest) = rest.split_at_mut(n_e);
        match &self.anchored {
            None => {
                for (((nx, &x), &g), &e) in nx.iter_mut().zip(x).zip(&self.gain).zip(&w.e) {
                    *nx = x + scale * g * e;
                }
            }
            Some(a) => {
                w.level.iter_mut().for_each(|v| *v = 0.0);
                let mut lbar = 0.0;
                for i in 0..n {
                    w.level[a.good[i]] += a.within[i] * w.e[i];
                    lbar += a.across[i] * w.e[i];
                }
                let nu: f64 = a.index.iter().map(|&(r, iota)| iota * w.now[r]).sum();
                for i in 0..n {
                    let (g, lg) = (a.good[i], w.level[a.good[i]]);
                    w.flow[i] = scale * a.own[i] * (w.e[i] - lg) + a.good_gain[g] * (lg - lbar)
                        - a.nominal * nu;
                    nx[i] = x[i] + w.flow[i];
                }
            }
        }
        nxp.copy_from_slice(x);
        nqp.copy_from_slice(&w.q);
        rest[..n_p].copy_from_slice(&w.omega);
        rest[n_p] = new_pool;
        let (next_held, next_stock) = rest[n_p + 1..].split_at_mut(2 * self.stored.len());
        let stock = &held[2 * self.stored.len()..];
        for (k, st) in self.stocked.iter().enumerate() {
            let i = st.cell;
            next_stock[k] = stock[k] + (w.made[i] - w.orders[i]) / st.cover;
            nx[i] -= self.stock.min(st.limit) * (next_stock[k] - w.orders[i]);
        }
        for (k, st) in self.stored.iter().enumerate() {
            let (i, resp) = (st.cell, self.response[st.cell]);
            let (sigma, pi) = (held[2 * k], held[2 * k + 1]);
            next_held[2 * k] =
                (1.0 - st.delta) * sigma + (w.made[i] / st.rho - w.orders[i] / resp) / st.cover;
            next_held[2 * k + 1] = match st.re {
                None if self.anchored.is_some() => (1.0 - st.gain) * pi + st.gain * w.flow[i],
                None => (1.0 - st.gain) * pi + st.gain * scale * self.gain[i] * w.e[i],
                Some(lp) => (1.0 - lp.gain) * pi + lp.gain * w.made[i],
            };
        }
    }

    /// One tick of the map from `state` (for tests of the measurement).
    pub fn apply(&self, scale: f64, eta: f64, wage_gain: f64, state: &[f64]) -> Vec<f64> {
        let mut next = vec![0.0; self.dimension()];
        self.step(scale, eta, wage_gain, state, &mut next, &mut self.work());
        next
    }

    /// Spectral radius at gains `scale` kappa_i and wage gain `wage_gain`, as the growth rate of
    /// the map's iterates over the second half of ITERATIONS ticks.
    pub fn radius_at(&self, scale: f64, eta: f64, wage_gain: f64) -> f64 {
        let dim = self.dimension();
        let mut state: Vec<f64> = (0..dim).map(start).collect();
        let mut next = vec![0.0; dim];
        let mut work = self.work();
        let mut log_growth = 0.0;
        for t in 0..ITERATIONS {
            self.step(scale, eta, wage_gain, &state, &mut next, &mut work);
            std::mem::swap(&mut state, &mut next);
            let norm = state.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if norm == 0.0 {
                return 0.0;
            }
            if t >= ITERATIONS / 2 {
                log_growth += norm.ln();
            }
            state.iter_mut().for_each(|v| *v /= norm);
        }
        (log_growth / (ITERATIONS - ITERATIONS / 2) as f64).exp()
    }

    /// Spectral radius at gains `scale` kappa_i and employment speed `eta` (P41): the largest
    /// over the wage gains of the block's regime.
    pub fn spectral_radius(&self, scale: f64, eta: f64) -> f64 {
        self.wage_gains()
            .into_iter()
            .map(|g| self.radius_at(scale, eta, g))
            .fold(0.0, f64::max)
    }

    /// Whether the map at gains `scale` kappa_i is stable: its measured radius is at most 1 +
    /// TOLERANCE (P157), the one criterion of the scale and the limits.
    fn stable_at(&self, scale: f64, eta: f64) -> bool {
        self.spectral_radius(scale, eta) <= 1.0 + TOLERANCE
    }

    /// The block's gain scale b in [0, 1] at employment speed `eta` and margin `share` (P03d):
    /// 1 where the map is stable at gains kappa_i / m, else the bisection's lower end on a grid
    /// of 2^-BISECTIONS, a scale at which it is stable at gains b kappa_i / m and unstable one
    /// grid step above. A block unstable at every scale of the grid has no stable scale: 0.
    pub fn scale(&self, eta: f64, share: f64) -> f64 {
        let stable = |b: f64| self.stable_at(b / share, eta);
        if stable(1.0) {
            return 1.0;
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..BISECTIONS {
            let mid = 0.5 * (lo + hi);
            if stable(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }
}

/// The derivatives of each pop's spending at the calibrated point (`demand::shares` by central
/// differences): (K, G) spending S, (K, G) d ln S / d ln money, and (K, G * G) d ln S_g / d ln q_h
/// at `[g * G + h]`.
fn pop_derivatives(m: &Model, s: &Steady) -> (Mat, Mat, Mat) {
    let inp = m.inp;
    let n_g = inp.n_goods();
    let kc = inp.pop_country();
    let sigma_c = inp.within_sigma();
    let sigma: Vec<f64> = kc.iter().map(|&c| sigma_c[c]).collect();
    let price = s.consumer.select_rows(&inp.pop_province);
    // each pop spends its income and its transfer (ADR 0100)
    let per_person: Vec<f64> = s
        .pop_spending()
        .iter()
        .zip(&inp.pop_population)
        .map(|(&i, &n)| if n > 0.0 { i / n } else { 0.0 })
        .collect();
    let shares = |price: &Mat, income: &[f64]| {
        demand::shares(
            &s.weights,
            &kc,
            price,
            income,
            &sigma,
            &inp.category,
            inp.sigma_demand,
            &inp.pigl,
        )
    };
    let log_diff = |up: &Mat, down: &Mat, k: usize, g: usize| {
        let (u, d) = (up[(k, g)], down[(k, g)]);
        if u > 0.0 && d > 0.0 {
            (u / d).ln() / (2.0 * STEP)
        } else {
            0.0
        }
    };
    let n_k = per_person.len();
    let scaled = |f: f64| per_person.iter().map(|x| x * f).collect::<Vec<f64>>();
    let (up, down) = (
        shares(&price, &scaled(STEP.exp())),
        shares(&price, &scaled((-STEP).exp())),
    );
    let money = Mat::from_fn(n_k, n_g, |k, g| 1.0 + log_diff(&up, &down, k, g));
    let mut cross = Mat::zeros(n_k, n_g * n_g);
    for h in 0..n_g {
        let at = |f: f64| {
            let mut p = price.clone();
            for k in 0..n_k {
                p[(k, h)] *= f;
            }
            shares(&p, &per_person)
        };
        let (up, down) = (at(STEP.exp()), at((-STEP).exp()));
        for k in 0..n_k {
            for g in 0..n_g {
                cross[(k, g * n_g + h)] = log_diff(&up, &down, k, g);
            }
        }
    }
    let spend = Mat::from_fn(n_k, n_g, |k, g| s.pop_spend[(k, g)]);
    (spend, money, cross)
}

/// One country's linearization; indices are the country's own.
#[derive(Default)]
struct Country {
    cells: Vec<usize>,
    demand: Vec<(usize, usize, f64)>,
    enterprises: Vec<Enterprise>,
    hold: Vec<f64>,
    inputs: Vec<Input>,
    routes: Vec<Route>,
    provinces: Vec<Province>,
    households: Vec<Household>,
    revenue: Vec<f64>,
    response: Vec<f64>,
    stored: Vec<Stored>,
    consumer: Vec<(usize, usize)>,
}

/// The storage order's factor r of each cell (P, G) good-major and its loop under the storage
/// switch (RFC 0419), at its policy over the active cells.
fn cell_loops(m: &Model, s: &Steady, trade: &TradeParams) -> (Vec<f64>, Vec<Option<ReLoop>>) {
    let inp = m.inp;
    let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
    let n_pg = n_p * n_g;
    // each cell's loop under the storage switch (RFC 0419), at its policy over the active cells
    // (`cell_policies`, province-major as the run's markets)
    let re = trade.re_storage.as_ref().map(|_| {
        let n = n_p * n_g;
        let active: Vec<bool> = (0..n)
            .map(|c| inp.traded[c % n_g] && inp.active[c / n_g][c % n_g])
            .collect();
        let e: Vec<f64> = (0..n)
            .map(|c| s.demand_elasticity[(c / n_g, c % n_g)])
            .collect();
        cell_policies(trade, &active, &e).unwrap_or_else(|e| panic!("{e}"))
    });
    let loops: Vec<Option<ReLoop>> = (0..n_pg)
        .map(|j| {
            let (p, g) = (j % n_p, j / n_p);
            let c = re.as_ref()?[p * n_g + g].as_ref()?;
            Some(trade.re_loop(g, c.steady))
        })
        .collect();
    // the storage order's factor on each cell's order terms (ADR 0091; trade SPEC, Block gain):
    // the good's, or under the switch the stored cell's rho R
    let response = (0..n_pg)
        .map(|j| match loops[j] {
            Some(lp) => lp.demand,
            None if trade.re_storage.is_some() && trade.stores(j / n_p) => 1.0,
            None => trade.order_response(j / n_p),
        })
        .collect();
    (response, loops)
}

/// J of cell j (P, G) good-major at employment speed `eta`, as `MarketElasticity::j`: under the
/// switch the supply term carries the loop's a.
fn loop_gain(s: &Steady, n_p: usize, j: usize, eta: f64, response: f64, lp: Option<ReLoop>) -> f64 {
    let (p, g) = (j % n_p, j / n_p);
    let a = lp.map_or(1.0, |lp| lp.supply);
    s.demand_elasticity[(p, g)] * response + a * eta * s.supply_elasticity[(p, g)] / (2.0 - eta)
}

/// The blocks of a calibrated steady state under the employment speed and wage regime of
/// `params` and the gains of `trade`, each with its cells (good-major indices, G * P): one per
/// country, its active traded cells and its local cells with output, which the profit pool and
/// the households' income join into one block. `s_l` per enterprise.
pub fn blocks(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
) -> Vec<(Vec<usize>, Block)> {
    let inp = m.inp;
    let (n_p, n_g, n_n) = (inp.n_provinces(), inp.n_goods(), inp.n_gateways());
    let n_pg = n_p * n_g;
    let eta = params.eta;
    let country = &inp.province_country;
    let traded_cell = |j: usize| inp.traded[j / n_p] && inp.active[j % n_p][j / n_p];
    let local_cell = |j: usize| {
        let (p, g) = (j % n_p, j / n_p);
        !inp.traded[g] && inp.active[p][g] && s.supply[(p, g)] > 0.0
    };
    let spend = good_major(&Mat::from_fn(n_p, n_g, |p, g| {
        if inp.traded[g] {
            s.spend_int[(p, g)] + s.spend_hh[(p, g)]
        } else {
            0.0
        }
    }));
    let reach: Vec<f64> = (0..n_pg)
        .map(|j| {
            if inp.traded[j / n_p] && src.phi[j] > 0.0 {
                spend[j] / src.phi[j]
            } else {
                0.0
            }
        })
        .collect();
    let rp: Vec<f64> = (0..n_pg)
        .map(|j| {
            if reach[j] > 0.0 {
                reach[j] / src.phi[j]
            } else {
                0.0
            }
        })
        .collect();
    let (dom, acc, cro) = (&inp.domestic, &inp.access, &inp.crossing);
    let cro_net: Vec<f64> = cro
        .k
        .iter()
        .zip(&cro.inv_duty)
        .map(|(k, d)| k * d)
        .collect();
    let t = m.destination_sums(
        &reach,
        Factors {
            dom: &dom.k,
            acc: &acc.k,
            cro: &cro_net,
        },
    );
    // Squared routes beyond an origin's gateway (as in `elasticity::demand`): z2_a sums over
    // crossings a -> b and access legs b -> d of the squared factors times rp_d.
    let mut y2 = vec![0.0; n_g * n_n];
    for l in 0..acc.k.len() {
        let (a, d) = (
            acc.good[l] * n_n + acc.col[l],
            acc.good[l] * n_p + acc.row[l],
        );
        y2[a] += acc.k[l] * acc.k[l] * rp[d];
    }
    let mut z2 = vec![0.0; n_g * n_n];
    for l in 0..cro.k.len() {
        let g = cro.good[l];
        z2[g * n_n + cro.row[l]] += cro_net[l] * cro.k[l] * y2[g * n_n + cro.col[l]];
    }
    // Origins of the destination's country reaching it at home or over one domestic leg.
    let mut incoming: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n_pg];
    for j in (0..n_pg).filter(|&j| traded_cell(j)) {
        incoming[j].push((j, 1.0));
    }
    for l in 0..dom.k.len() {
        let (from, to) = (
            dom.good[l] * n_p + dom.row[l],
            dom.good[l] * n_p + dom.col[l],
        );
        if traded_cell(from) && country[dom.row[l]] == country[dom.col[l]] {
            incoming[to].push((from, dom.k[l]));
        }
    }
    let mut via_gate: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n_g * n_n];
    for l in 0..acc.k.len() {
        let j = acc.good[l] * n_p + acc.row[l];
        if traded_cell(j) {
            via_gate[acc.good[l] * n_n + acc.col[l]].push((j, acc.k[l]));
        }
    }
    // T2_ij of pairs of one country's origins of a good, i != j, over shared last legs.
    let mut pairs: Vec<(usize, usize, f64)> = Vec::new();
    let mut add_pairs = |list: &[(usize, f64)], weight: f64| {
        for &(i, ki) in list {
            for &(j, kj) in list {
                if i != j && country[i % n_p] == country[j % n_p] {
                    pairs.push((i, j, ki * kj * weight));
                }
            }
        }
    };
    for d in (0..n_pg).filter(|&d| rp[d] > 0.0) {
        add_pairs(&incoming[d], rp[d]);
    }
    for a in (0..n_g * n_n).filter(|&a| z2[a] > 0.0) {
        add_pairs(&via_gate[a], z2[a]);
    }
    // a stable sort: the pairs of one (i, j) keep their order, so T2 adds them alike on any pool
    pairs.par_sort_by_key(|&(i, j, _)| (i, j));

    let (response, loops) = cell_loops(m, s, trade);
    let re_loop = |j: usize| loops[j];
    // The country's profit pool, its denominator: sum (1 - s_L) a_VA V.
    let n_c = inp.n_countries();
    let mut pool0 = vec![0.0; n_c];
    for (e, &p) in inp.ent_province.iter().enumerate() {
        pool0[country[p]] += (1.0 - s_l[e]) * s.a_va[e] * s.value[e];
    }
    let per_pool = |c: usize, x: f64| if pool0[c] > 0.0 { x / pool0[c] } else { 0.0 };

    let mut countries: Vec<Country> = (0..n_c).map(|_| Country::default()).collect();
    // revenue at the steady state is p D, D = Q / (1 + delta s) at a stored good's origin
    let sales = s.sales();
    let mut local = vec![usize::MAX; n_pg];
    for j in (0..n_pg).filter(|&j| traded_cell(j) || local_cell(j)) {
        let (p, g) = (j % n_p, j / n_p);
        let c = &mut countries[country[p]];
        local[j] = c.cells.len();
        c.cells.push(j);
        c.revenue
            .push(per_pool(country[p], s.price[(p, g)] * sales[(p, g)]));
        c.response.push(response[j]);
        if traded_cell(j) && trade.stores(g) {
            let (delta, cover) = (trade.storage_loss[g], trade.coverage[g]);
            c.stored.push(Stored {
                cell: local[j],
                rho: 1.0 / (1.0 + delta * cover),
                delta,
                cover,
                pull: trade.speculation[g] * trade.convenience[g] * (trade.storage_cost[g] + delta),
                psi: trade.speculation[g],
                gain: trade.storage_gain,
                re: re_loop(j),
            });
        }
        if traded_cell(j) {
            c.demand.push((
                local[j],
                local[j],
                s.demand_elasticity[(p, g)] * response[j],
            ));
        }
    }
    let mut k = 0;
    while k < pairs.len() {
        let (i, j) = (pairs[k].0, pairs[k].1);
        let mut t2 = 0.0;
        while k < pairs.len() && (pairs[k].0, pairs[k].1) == (i, j) {
            t2 += pairs[k].2;
            k += 1;
        }
        if t[i] > 0.0 {
            let v = -(1.0 + inp.theta[i / n_p]) * src.w[j] * t2 / t[i] * response[i];
            countries[country[i % n_p]]
                .demand
                .push((local[i], local[j], v));
        }
    }
    // Provinces: every province of a country with an enterprise or a pop.
    let mut province_of = vec![usize::MAX; n_p];
    let mut add_province = |p: usize, countries: &mut [Country]| {
        if province_of[p] == usize::MAX {
            let c = &mut countries[country[p]];
            province_of[p] = c.provinces.len();
            c.provinces.push(Province {
                employed: 0.0,
                bill: 0.0,
            });
        }
        province_of[p]
    };
    for &p in inp.ent_province.iter().chain(&inp.pop_province) {
        add_province(p, &mut countries);
    }
    // Slots: each country's (province, traded good) where its enterprises or households buy.
    let mut slot_of = vec![usize::MAX; n_pg];
    let mut slot = |d: usize, c: &mut Country| -> usize {
        if slot_of[d] == usize::MAX {
            let (p, h) = (d % n_p, d / n_p);
            slot_of[d] = c.hold.len();
            c.hold.push(1.0 + COVER + s.lead[(p, h)]);
            for &(i, kid) in &incoming[d] {
                let u = if t[i] > 0.0 {
                    kid / t[i] * response[i]
                } else {
                    0.0
                };
                let a = src.w[i] * kid / src.phi[d];
                let lag = if i % n_p == p { 0.0 } else { 1.0 };
                c.routes.push(Route {
                    slot: slot_of[d],
                    cell: local[i],
                    a,
                    u,
                    lead: -inp.theta[h] * a * (lag - s.lead[(p, h)]),
                });
            }
        }
        c.cells.len() + slot_of[d]
    };
    // Cells and slots are numbered per country before places are named: every cell exists now.
    for (e, &s_le) in s_l.iter().enumerate() {
        let p = inp.ent_province[e];
        let ci = country[p];
        let c = &mut countries[ci];
        let a_va = s.a_va[e];
        let eps = s_le * inp.sigma_fl / ((1.0 - s_le) * a_va);
        let own_cell = inp.ent_good[e] * n_p + p;
        let own =
            (local[own_cell] != usize::MAX && s.supply[(p, inp.ent_good[e])] > 0.0).then(|| {
                (
                    local[own_cell],
                    s.output[e] / s.supply[(p, inp.ent_good[e])],
                )
            });
        let labour = s.l0[e] / (inp.labour_supply[p] * s_le);
        let prov = province_of[p];
        c.provinces[prov].employed += s.l0[e] / inp.labour_supply[p];
        c.provinces[prov].bill += per_pool(ci, s_le * a_va * s.value[e]);
        let k = c.enterprises.len();
        c.enterprises.push(Enterprise {
            own,
            eps,
            province: prov,
            wage: eps * a_va,
            labour,
        });
        for h in 0..n_g {
            let d = h * n_p + p;
            let (place, spend, v) = if inp.traded[h] {
                let spend = s.ent_spend[(e, h)];
                if spend <= 0.0 {
                    continue;
                }
                (slot(d, c), spend, spend / src.phi[d])
            } else {
                let units = s.coef[(e, h)] * s.output[e];
                if units <= 0.0 || local[d] == usize::MAX {
                    continue;
                }
                let spend = units * s.price[(p, h)];
                (local[d], spend, units / s.supply[(p, h)])
            };
            let cost = eps * spend / s.value[e];
            c.inputs.push(Input {
                enterprise: k,
                place,
                v,
                cost: if cost.is_finite() { cost } else { 0.0 },
                spend: per_pool(ci, spend),
            });
        }
    }
    // Households: each province's pops, their spending at each place and its derivatives.
    let (pop_spend, money, cross) = pop_derivatives(m, s);
    let dividend_share = inp.dividend_shares();
    let mut pops_of: Vec<Vec<usize>> = vec![Vec::new(); n_p];
    for (k, &p) in inp.pop_province.iter().enumerate() {
        pops_of[p].push(k);
    }
    for p in 0..n_p {
        let ci = country[p];
        let c = &mut countries[ci];
        // the place of each good in the province, where its price moves with the block
        let place: Vec<Option<usize>> = (0..n_g)
            .map(|h| {
                let d = h * n_p + p;
                if inp.traded[h] {
                    (!incoming[d].is_empty()).then(|| slot(d, c))
                } else {
                    (local[d] != usize::MAX).then_some(local[d])
                }
            })
            .collect();
        for (g, at) in place.iter().enumerate() {
            if let Some(at) = at {
                c.consumer.push((g * n_p + p, *at));
            }
        }
        for g in 0..n_g {
            let Some(at) = place[g] else { continue };
            let d = g * n_p + p;
            // local goods: the value of the cell's output, so that spending over it is the
            // households' share of its units at p_c (ADR 0098)
            let norm = if inp.traded[g] {
                src.phi[d]
            } else {
                s.price[(p, g)] * s.supply[(p, g)]
            };
            let (mut wage, mut pool, mut spend) = (0.0, 0.0, 0.0);
            let mut prices = vec![0.0; n_g];
            for &k in &pops_of[p] {
                let (sk, income) = (pop_spend[(k, g)], s.pop_income[k] + s.pop_transfer[k]);
                if sk <= 0.0 || income <= 0.0 {
                    continue;
                }
                let dividend = dividend_share[k] * pool0[ci];
                wage += sk * money[(k, g)] * s.pop_wage[k] / income;
                pool += sk * money[(k, g)] * dividend / income;
                spend += sk;
                for (h, v) in prices.iter_mut().enumerate() {
                    *v += sk * cross[(k, g * n_g + h)];
                }
            }
            if spend <= 0.0 {
                continue;
            }
            c.households.push(Household {
                province: province_of[p],
                place: at,
                wage: wage / norm,
                pool: pool / norm,
                spend: spend / norm,
                prices: (0..n_g)
                    .filter_map(|h| place[h].map(|r| (r, prices[h] / norm)))
                    .filter(|&(_, v)| v != 0.0)
                    .collect(),
            });
        }
    }
    let j_of = |j: usize| loop_gain(s, n_p, j, eta, response[j], re_loop(j));
    let wage = if params.frictionless {
        Wage::Clearing
    } else {
        Wage::Rule {
            rise: params.kappa_w,
            cut: (1.0 - params.delta_w) * params.kappa_w,
            share: trade.gain_share,
        }
    };
    countries
        .into_iter()
        .filter(|c| !c.cells.is_empty())
        .map(|c| {
            let block = Block {
                gain: c.cells.iter().map(|&j| trade.price_gain(j_of(j))).collect(),
                j: c.cells.iter().map(|&j| j_of(j)).collect(),
                consumer: c.consumer,
                demand: c.demand,
                enterprises: c.enterprises,
                hold: c.hold,
                inputs: c.inputs,
                routes: c.routes,
                provinces: c.provinces,
                households: c.households,
                revenue: c.revenue,
                response: c.response,
                stored: c.stored,
                stocked: vec![],
                stock: 0.0,
                anchored: None,
                wage: wage.clone(),
            };
            (c.cells, block)
        })
        .collect()
}

/// The block limit gain of every cell (P, G) under `params` (ADR 0267): for a cell of a block
/// whose scale b (Block::scale) is below 1, b kappa_cell / m, the gain at which its block is at
/// the edge of stability, with the map checked stable at gains b kappa_cell; infinite for a cell
/// of a block already within its margin and for a cell in no block (inactive cells). A block
/// with no stable scale on the grid, or unstable at its scaled gains, is an error.
pub fn limits(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
) -> Result<Mat, String> {
    let n_p = m.inp.n_provinces();
    let blocks = blocks(m, src, s, s_l, params, trade);
    let scales: Vec<f64> = blocks
        .par_iter()
        .map(|(_, block)| block.scale(params.eta, trade.gain_share))
        .collect();
    let mut out = Mat::filled(n_p, m.inp.n_goods(), f64::INFINITY);
    for ((cells, block), &b) in blocks.iter().zip(&scales) {
        if b == 1.0 {
            continue;
        }
        if b == 0.0 {
            return Err(format!(
                "the block of cell {} is unstable at every gain scale down to 2^-{BISECTIONS}",
                cells[0]
            ));
        }
        if !block.stable_at(b, params.eta) {
            return Err(format!(
                "the block of cell {} has radius {} at its scaled gains (scale {b})",
                cells[0],
                block.spectral_radius(b, params.eta)
            ));
        }
        for (&j, &kappa) in cells.iter().zip(&block.gain) {
            out[(j % n_p, j / n_p)] = b * kappa / trade.gain_share;
        }
    }
    Ok(out)
}

impl Block {
    /// The block's stock limit K_b at employment speed `eta` (ADR 0574), read as the per-market
    /// limit is: with its gains and stocked cells as built, the first stock level on a grid of
    /// U / STOCK_SCAN at which the map is unstable, U the largest L2_cell, refined by bisection
    /// within the grid step before it to 2^-BISECTIONS U, so the map is stable at K_b and at
    /// every grid level below it; infinite where no level up to U is unstable. The stable range
    /// need not be one interval (a single market leaves its region and comes back at larger
    /// kappa2), so the first exit is the limit, not a boundary a bisection of [0, U] finds.
    pub fn stock_limit(&self, eta: f64) -> f64 {
        let top = self.stocked.iter().fold(0.0f64, |m, st| m.max(st.limit));
        if top <= 0.0 {
            return f64::INFINITY;
        }
        let stable = |k: f64| {
            Block {
                stock: k,
                ..self.clone()
            }
            .stable_at(1.0, eta)
        };
        let step = top / STOCK_SCAN as f64;
        let Some(i) = (1..=STOCK_SCAN).find(|&i| !stable(i as f64 * step)) else {
            return f64::INFINITY;
        };
        let (mut lo, mut hi) = ((i - 1) as f64 * step, i as f64 * step);
        for _ in 0..BISECTIONS - STOCK_SCAN.ilog2() as usize {
            let mid = 0.5 * (lo + hi);
            if stable(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }
}

/// The stock limit K_b of every cell (P, G) under `params` (ADR 0574): the map of each block
/// at the run's price gains, min(kappa_cell, m L) with L `price_limit` the block limit of the
/// same mode, or under `anchor` the money-anchored rule's step at its capped gains (ADR 0575),
/// with the stock state of each stocked cell (traded, coverage s_g > 0, good not competitively
/// stored) and stock gains min(K, L2_cell), L2_cell its per-market kappa2 limit at its price
/// gain (a_o under the anchor, ADR 0573) read up to [`STOCK_UPTO`]. Infinite for a cell of a
/// block with no stocked cell or stable at the top of the range, and for a cell in no block.
/// The money-anchored rule's terms of the block map that do not depend on the block (ADR 0575):
/// the world weights p (Q + D) / 2 of the cells (P, G) good-major at the calibrated sales, each
/// good's sum of them, kappa_b of each good at its cap 2 m / J_g (ADR 0563;
/// `world::good_gain_caps`), and each cell's weight in the world price index at the calibrated
/// consumer prices.
struct AnchorTerms {
    value: Vec<f64>,
    good_value: Vec<f64>,
    total: f64,
    good_gain: Vec<f64>,
    weight: Mat,
    index_total: f64,
    nominal: f64,
}

impl AnchorTerms {
    fn new(
        m: &Model,
        s: &Steady,
        params: &EconParams,
        trade: &TradeParams,
        a: &PriceAnchor,
    ) -> Self {
        let inp = m.inp;
        let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
        let n_pg = n_p * n_g;
        let (response, loops) = cell_loops(m, s, trade);
        let sales = s.sales();
        let value: Vec<f64> = (0..n_pg)
            .map(|j| {
                let (p, g) = (j % n_p, j / n_p);
                s.price[(p, g)] * 0.5 * (s.supply[(p, g)] + sales[(p, g)])
            })
            .collect();
        let (mut num, mut good_value) = (vec![0.0; n_g], vec![0.0; n_g]);
        for j in (0..n_pg).filter(|&j| value[j] > 0.0) {
            num[j / n_p] += value[j] * loop_gain(s, n_p, j, params.eta, response[j], loops[j]);
            good_value[j / n_p] += value[j];
        }
        let good_gain = (0..n_g)
            .map(|g| {
                let cap = if num[g] > 0.0 {
                    2.0 * trade.gain_share * good_value[g] / num[g]
                } else {
                    f64::INFINITY
                };
                a.kappa_b.min(cap)
            })
            .collect();
        let weight = inp.index_weights();
        let index_total = (0..n_p)
            .flat_map(|p| (0..n_g).map(move |g| (p, g)))
            .map(|(p, g)| weight[(p, g)] * s.consumer[(p, g)])
            .filter(|v| v.is_finite())
            .sum();
        AnchorTerms {
            total: good_value.iter().sum(),
            value,
            good_value,
            good_gain,
            weight,
            index_total,
            nominal: a.kappa_m,
        }
    }

    /// The anchored step of the block of `cells` (good-major), `own` each cell's a_o.
    fn step(
        &self,
        cells: &[usize],
        block: &Block,
        own: Vec<f64>,
        s: &Steady,
        n_p: usize,
    ) -> Anchored {
        let mut index = Vec::new();
        if self.index_total > 0.0 {
            for &(j, place) in &block.consumer {
                let (p, g) = (j % n_p, j / n_p);
                let iota = self.weight[(p, g)] * s.consumer[(p, g)] / self.index_total;
                if iota.is_finite() && iota != 0.0 {
                    index.push((place, iota));
                }
            }
        }
        let share = |num: f64, den: f64| if den > 0.0 { num / den } else { 0.0 };
        Anchored {
            own,
            good: cells.iter().map(|&j| j / n_p).collect(),
            good_gain: self.good_gain.clone(),
            within: cells
                .iter()
                .map(|&j| share(self.value[j], self.good_value[j / n_p]))
                .collect(),
            across: cells
                .iter()
                .map(|&j| share(self.value[j], self.total))
                .collect(),
            nominal: self.nominal,
            index,
        }
    }
}

/// a_o of each cell of the block of `cells` (good-major): kappa_r / E_g (P03a) capped at the
/// share m (P03d) of its J2 limit 2 / J and of `block_limit` (ADR 0562), as a run caps it.
fn own_gains(
    inp: &Inputs,
    cells: &[usize],
    block: &Block,
    trade: &TradeParams,
    a: &PriceAnchor,
    block_limit: Option<&Mat>,
) -> Vec<f64> {
    let n_p = inp.n_provinces();
    let share = trade.gain_share;
    cells
        .iter()
        .zip(&block.j)
        .map(|(&j, &jj)| {
            let g = j / n_p;
            let raw = if inp.traded[g] {
                a.kappa_r_traded / (trade.theta[g] + 1.0)
            } else {
                a.kappa_r_local
            };
            let cap = block_limit.map_or(f64::INFINITY, |l| share * l[(j % n_p, g)]);
            raw.min(2.0 * share / jj).min(cap)
        })
        .collect()
}

/// The block limit gain of a_o of every cell (P, G) under the money-anchored rule `anchor` and
/// `params` (ADR 0591): the map of each block under that rule's own step (ADR 0575) at kappa2 0,
/// a_o at the share m (P03d) of its J2 limit, kappa_b at its cap (ADR 0563) and kappa_m as run;
/// for a cell of a block whose scale b of a_o (Block::scale) is below 1, b a_o / m, else
/// infinite, as [`limits`] reads kappa_cell. Infinite for a cell in no block. A block with no
/// stable scale on the grid, or unstable at its scaled gains, is an error.
pub fn anchored_limits(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
    anchor: &PriceAnchor,
) -> Result<Mat, String> {
    let n_p = m.inp.n_provinces();
    let terms = AnchorTerms::new(m, s, params, trade, anchor);
    let blocks: Vec<(Vec<usize>, Block)> = blocks(m, src, s, s_l, params, trade)
        .into_iter()
        .map(|(cells, block)| {
            let own = own_gains(m.inp, &cells, &block, trade, anchor, None);
            let anchored = Some(terms.step(&cells, &block, own, s, n_p));
            (cells, Block { anchored, ..block })
        })
        .collect();
    let scales: Vec<f64> = blocks
        .par_iter()
        .map(|(_, block)| block.scale(params.eta, trade.gain_share))
        .collect();
    let mut out = Mat::filled(n_p, m.inp.n_goods(), f64::INFINITY);
    for ((cells, block), &b) in blocks.iter().zip(&scales) {
        if b == 1.0 {
            continue;
        }
        if b == 0.0 {
            return Err(format!(
                "the anchored block of cell {} is unstable at every gain scale down to 2^-{BISECTIONS}",
                cells[0]
            ));
        }
        if !block.stable_at(b, params.eta) {
            return Err(format!(
                "the anchored block of cell {} has radius {} at its scaled gains (scale {b})",
                cells[0],
                block.spectral_radius(b, params.eta)
            ));
        }
        let own = &block.anchored.as_ref().expect("anchored").own;
        for (&j, &a_o) in cells.iter().zip(own) {
            out[(j % n_p, j / n_p)] = b * a_o / trade.gain_share;
        }
    }
    Ok(out)
}

/// The stock limit K_b of every cell (P, G) under `params` (ADR 0574): the map of each block
/// at the run's price gains, min(kappa_cell, m L) with L `price_limit` the block limit of the
/// same mode, or under `anchor` the money-anchored rule's step at its capped gains (ADR 0575),
/// a_o capped at the share m of `price_limit`, there the anchored block limit of the same mode
/// (ADR 0591), with the stock state of each stocked cell (traded, coverage s_g > 0, good not
/// competitively stored) and stock gains min(K, L2_cell), L2_cell its per-market kappa2 limit at
/// its price gain (a_o under the anchor, ADR 0573) read up to [`STOCK_UPTO`]. Infinite for a
/// cell of a block with no stocked cell or stable at the top of the range, and for a cell in no
/// block.
#[allow(clippy::too_many_arguments)]
pub fn stock_limits(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
    price_limit: &Mat,
    anchor: Option<&PriceAnchor>,
) -> Mat {
    let inp = m.inp;
    let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
    let share = trade.gain_share;
    let eta = params.eta;
    let blocks = blocks(m, src, s, s_l, params, trade);
    let terms = anchor.map(|a| AnchorTerms::new(m, s, params, trade, a));
    let mut out = Mat::filled(n_p, n_g, f64::INFINITY);
    let limits: Vec<f64> = blocks
        .par_iter()
        .map(|(cells, block)| {
            let at = |j: usize| (j % n_p, j / n_p);
            let gain: Vec<f64> = cells
                .iter()
                .zip(&block.gain)
                .map(|(&j, &k)| k.min(share * price_limit[at(j)]))
                .collect();
            let own: Vec<f64> = anchor.map_or_else(Vec::new, |a| {
                own_gains(inp, cells, block, trade, a, Some(price_limit))
            });
            let stocked: Vec<Stocked> = cells
                .iter()
                .enumerate()
                .filter_map(|(k, &j)| {
                    let (p, g) = at(j);
                    let cover = s.coverage[g];
                    if !inp.traded[g] || !inp.active[p][g] || cover <= 0.0 || trade.stores(g) {
                        return None;
                    }
                    let k1 = if anchor.is_some() { own[k] } else { gain[k] };
                    let limit = ceteris_trade::stability::kappa2_limit(
                        s.demand_elasticity[(p, g)],
                        eta,
                        s.supply_elasticity[(p, g)],
                        cover,
                        k1,
                        STOCK_UPTO,
                    )
                    .unwrap_or(STOCK_UPTO);
                    Some(Stocked {
                        cell: k,
                        cover,
                        limit,
                    })
                })
                .collect();
            let anchored = terms
                .as_ref()
                .map(|t| t.step(cells, block, own.clone(), s, n_p));
            Block {
                gain,
                stocked,
                stock: 0.0,
                anchored,
                ..block.clone()
            }
            .stock_limit(eta)
        })
        .collect();
    for ((cells, _), &k) in blocks.iter().zip(&limits) {
        for &j in cells {
            out[(j % n_p, j / n_p)] = k;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const KAPPA1: f64 = 0.05;
    const SHARE: f64 = 0.5;

    fn enterprise(own: usize, eps: f64) -> Enterprise {
        Enterprise {
            own: Some((own, 1.0)),
            eps,
            province: 0,
            wage: 0.0,
            labour: 0.0,
        }
    }

    fn market(e: f64, eps: f64) -> Block {
        Block {
            gain: vec![KAPPA1],
            demand: vec![(0, 0, e)],
            enterprises: vec![enterprise(0, eps)],
            hold: vec![],
            inputs: vec![],
            routes: vec![],
            provinces: vec![Province {
                employed: 0.0,
                bill: 0.0,
            }],
            households: vec![],
            revenue: vec![0.0],
            response: vec![1.0],
            stored: vec![],
            stocked: vec![],
            stock: 0.0,
            anchored: None,
            j: vec![e],
            consumer: vec![],
            wage: Wage::Given,
        }
    }

    /// Two markets, each with one enterprise: A buys B's good as an input (one slot, all its
    /// supply from B), which is most of B's orders, and B's price is half of A's cost.
    fn coupled() -> Block {
        let (eps_a, eps_b) = (12.0, 4.0);
        Block {
            gain: vec![KAPPA1, KAPPA1],
            demand: vec![(0, 0, 6.0), (1, 1, 12.0)],
            enterprises: vec![enterprise(0, eps_a), enterprise(1, eps_b)],
            hold: vec![3.0],
            inputs: vec![Input {
                enterprise: 0,
                place: 2,
                v: 1.0,
                cost: 0.5 * eps_a,
                spend: 0.0,
            }],
            routes: vec![Route {
                slot: 0,
                cell: 1,
                a: 1.0,
                u: 0.8,
                lead: 0.0,
            }],
            revenue: vec![0.0, 0.0],
            response: vec![1.0, 1.0],
            ..market(0.0, 0.0)
        }
    }

    fn alone(b: &Block, i: usize) -> Block {
        let e = b.demand.iter().find(|d| d.0 == i && d.1 == i).unwrap().2;
        market(e, b.enterprises[i].eps)
    }

    /// One market with one enterprise at given wages is the SPEC's single-market map (Stability
    /// region, kappa2 0): frictionless its root is 1 - kappa1 (E + eps), and at any eta its scale
    /// is 1 at the ADR 0263 gain, which puts it at the share m of its J2 limit.
    #[test]
    fn single_market_is_the_j2_map() {
        let b = market(10.0, 6.0);
        for s in [0.5, 1.0, 2.0, 2.4] {
            let want = (1.0 - s * KAPPA1 * 16.0).abs();
            let got = b.spectral_radius(s, 1.0);
            assert!((got - want).abs() < 1e-3, "scale {s}: {got} vs {want}");
        }
        for eta in [0.3, 1.0] {
            for (e, eps) in [(10.0, 6.0), (17.0, 30.0), (36.0, 25.0)] {
                let j = e + eta * eps / (2.0 - eta);
                let gain = KAPPA1 * (2.0 * SHARE / (KAPPA1 * j)).min(1.0);
                let b = Block {
                    gain: vec![gain],
                    ..market(e, eps)
                };
                assert_eq!(b.scale(eta, SHARE), 1.0, "eta {eta}, E {e}, eps {eps}");
                assert!(b.spectral_radius(1.0, eta) < 1.0);
            }
        }
    }

    /// ADR 0574: one stocked market at given wages is the SPEC's single-market map with its
    /// stock term (Stability region): it is stable inside the market's kappa2 limit and unstable
    /// outside it, and its block stock limit read up to 1 is that limit, the first exit, though
    /// the region comes back at larger kappa2; both read to the measurement's resolution (P157;
    /// the radius at the limit itself reads 1 to about 1e-3).
    #[test]
    fn single_stocked_market_is_the_stability_region() {
        let mut checked = 0;
        for eta in [0.3, 1.0] {
            for (e, eps, cover) in [(0.6, 2.61, 1.0), (2.0, 1.0, 1.5), (5.0, 0.5, 0.5)] {
                let b = market(e, eps);
                let k1 = b.gain[0];
                let Some(l2) =
                    ceteris_trade::stability::kappa2_limit(e, eta, eps, cover, k1, STOCK_UPTO)
                else {
                    continue;
                };
                let at = |k: f64, limit: f64| Block {
                    stocked: vec![Stocked {
                        cell: 0,
                        cover,
                        limit,
                    }],
                    stock: k,
                    ..b.clone()
                };
                let case = format!("eta {eta}, E {e}, eps {eps}, cover {cover}, L2 {l2}");
                assert!(at(0.9 * l2, STOCK_UPTO).stable_at(1.0, eta), "{case}");
                assert!(!at(1.1 * l2, STOCK_UPTO).stable_at(1.0, eta), "{case}");
                // read over the whole range, the first exit is the market's limit
                let k = at(0.0, STOCK_UPTO).stock_limit(eta);
                assert!((0.9 * l2..1.1 * l2).contains(&k), "{case}: K_b {k}");
                // read up to the market's own limit, nothing caps it further
                assert_eq!(at(0.0, l2).stock_limit(eta), f64::INFINITY, "{case}");
                checked += 1;
            }
        }
        assert!(
            checked >= 4,
            "{checked} cases with a limit below {STOCK_UPTO}"
        );
    }

    /// ADR 0574: a block stable at the top of its stock range has no stock limit, and one
    /// with no stocked cell has none either.
    #[test]
    fn a_block_stable_at_its_cells_limits_has_no_stock_limit() {
        let b = market(0.6, 2.61);
        assert_eq!(b.stock_limit(0.3), f64::INFINITY);
        let small = Block {
            stocked: vec![Stocked {
                cell: 0,
                cover: 1.0,
                limit: 1e-4,
            }],
            ..b
        };
        assert_eq!(small.stock_limit(0.3), f64::INFINITY);
    }

    /// ADR 0575: the money-anchored step of a cell whose good and world means it does not move
    /// (weights 0) at own gain kappa_cell and no nominal term is the stock-flow step, bit for
    /// bit, stock term included; the good level then moves it as kappa_b (l_g - lbar).
    #[test]
    fn anchored_step_reduces_to_the_stock_flow_step() {
        let stocked = vec![Stocked {
            cell: 1,
            cover: 1.2,
            limit: 0.3,
        }];
        let flow = Block {
            stocked: stocked.clone(),
            stock: 0.05,
            ..coupled()
        };
        let anchored = |within: f64, across: f64| Block {
            anchored: Some(Anchored {
                own: flow.gain.clone(),
                good: vec![0, 1],
                good_gain: vec![0.3, 0.3],
                within: vec![within; 2],
                across: vec![across; 2],
                nominal: 0.0,
                index: vec![],
            }),
            ..flow.clone()
        };
        let state: Vec<f64> = (0..flow.dimension()).map(start).collect();
        let want = flow.apply(1.0, 0.3, 0.0, &state);
        assert_eq!(anchored(0.0, 0.0).apply(1.0, 0.3, 0.0, &state), want);
        // each cell its good's whole world weight, the two goods half the world: l_g = e_i,
        // lbar the mean of the two, so each step is kappa_b (e_i - lbar) less the stock term
        let got = anchored(1.0, 0.5).apply(1.0, 0.3, 0.0, &state);
        let bare = Block {
            stock: 0.0,
            ..flow.clone()
        }
        .apply(1.0, 0.3, 0.0, &state);
        let e: Vec<f64> = (0..2)
            .map(|i| (bare[i] - state[i]) / flow.gain[i])
            .collect();
        assert!((got[0] - state[0] - 0.3 * (e[0] - 0.5 * (e[0] + e[1]))).abs() < 1e-12);
    }

    /// ADR 0591: a gain scale moves the anchored step's own term alone. With no good or world
    /// weight the anchored block's scale of a_o is the stock-flow block's at gains a_o; with each
    /// cell its good's whole weight the own term is 0 and the scale leaves the step unchanged.
    #[test]
    fn anchored_scale_moves_the_own_gain_alone() {
        let flow = Block {
            gain: coupled().gain.iter().map(|k| 8.0 * k).collect(),
            ..coupled()
        };
        let anchored = |within: f64, across: f64| Block {
            anchored: Some(Anchored {
                own: flow.gain.clone(),
                good: vec![0, 1],
                good_gain: vec![0.3, 0.3],
                within: vec![within; 2],
                across: vec![across; 2],
                nominal: 0.0,
                index: vec![],
            }),
            ..flow.clone()
        };
        let b = flow.scale(0.3, SHARE);
        assert!(b > 0.0 && b < 1.0, "{b}");
        assert_eq!(anchored(0.0, 0.0).scale(0.3, SHARE), b);
        let state: Vec<f64> = (0..flow.dimension()).map(start).collect();
        let at = |scale: f64| anchored(1.0, 0.5).apply(scale, 0.3, 0.0, &state);
        assert_eq!(at(0.5)[..2], at(1.0)[..2]);
    }

    /// A clearing wage absorbs a price move of the province's only enterprise: its output does
    /// not answer its price, and the map is the market's demand alone, root 1 - kappa1 E.
    #[test]
    fn a_clearing_wage_absorbs_the_own_price() {
        let (e, eps, a_va) = (10.0, 6.0, 0.4);
        let mut b = market(e, eps);
        b.wage = Wage::Clearing;
        b.enterprises[0].wage = eps * a_va;
        b.enterprises[0].labour = 1.0;
        b.provinces[0].employed = 0.95;
        for s in [1.0, 2.0, 3.5] {
            let want = (1.0 - s * KAPPA1 * e).abs();
            let got = b.spectral_radius(s, 1.0);
            assert!((got - want).abs() < 1e-3, "scale {s}: {got} vs {want}");
        }
    }

    /// Each market of the pair is stable alone and inside its margin, the pair is unstable at
    /// the same gains; its scale makes it stable with the margin m, and the scaled map decays.
    #[test]
    fn coupled_pair_is_scaled_into_its_margin() {
        let b = coupled();
        for eta in [0.3, 1.0] {
            for i in 0..2 {
                let a = alone(&b, i);
                assert_eq!(a.scale(eta, SHARE), 1.0, "market {i} alone, eta {eta}");
                assert!(a.spectral_radius(1.0 / SHARE, eta) < 1.0);
            }
        }
        assert!(
            b.spectral_radius(1.0, 1.0) > 1.01,
            "{}",
            b.spectral_radius(1.0, 1.0)
        );
        let s = b.scale(1.0, SHARE);
        assert!(s < 1.0, "scale {s}");
        assert!(b.spectral_radius(s / SHARE, 1.0) <= 1.0 + TOLERANCE);
        assert!(b.spectral_radius(s, 1.0) < 1.0);
        assert!(b.spectral_radius((s + 2.0 / 4096.0) / SHARE, 1.0) > 1.0 + TOLERANCE);
    }

    /// Without coupling a pair keeps its gains.
    #[test]
    fn uncoupled_pair_keeps_its_gains() {
        let mut b = coupled();
        b.hold.clear();
        b.inputs.clear();
        b.routes.clear();
        for eta in [0.3, 1.0] {
            assert_eq!(b.scale(eta, SHARE), 1.0);
        }
    }

    /// A wage rule that overshoots by itself (kappa_w sum L beta = 3, root -2, its cap moved out
    /// of the way) is unstable at every price gain: no scale of the grid is stable, and the scale
    /// says so with 0 instead of the smallest grid step, at which the block is unstable.
    #[test]
    fn a_block_unstable_at_every_scale_has_scale_zero() {
        let mut b = market(10.0, 6.0);
        b.wage = Wage::Rule {
            rise: 3.0,
            cut: 3.0,
            share: f64::INFINITY,
        };
        b.enterprises[0].wage = 1.0;
        b.enterprises[0].labour = 1.0;
        b.provinces[0].employed = 0.95;
        let tiny = 0.5f64.powi(BISECTIONS as i32);
        assert!(b.spectral_radius(tiny / SHARE, 1.0) > 1.0 + TOLERANCE);
        assert_eq!(b.scale(1.0, SHARE), 0.0);
    }

    /// Agriculture's origin market with competitive storage at the approved values (ADR 0091):
    /// its orders' elasticity carries the factor r, its stock and expectation are states.
    fn stored_market(e: f64, eps: f64, kappa: f64) -> Block {
        let p = TradeParams::default().with_storage();
        let (delta, cover) = (p.storage_loss[0], p.coverage[0]);
        let r = p.order_response(0);
        Block {
            gain: vec![kappa],
            response: vec![r],
            stored: vec![Stored {
                cell: 0,
                rho: 1.0 / (1.0 + delta * cover),
                delta,
                cover,
                pull: p.speculation[0] * p.convenience[0] * (p.storage_cost[0] + delta),
                psi: p.speculation[0],
                gain: p.storage_gain,
                re: None,
            }],
            ..market(e * r, eps)
        }
    }

    /// Spectral radius of a 4 x 4 map by power iteration.
    fn radius4(m: [[f64; 4]; 4]) -> f64 {
        let mut v = [1.0, 0.3, -0.7, 0.2];
        let mut log = 0.0;
        for t in 0..8000 {
            let w: [f64; 4] = std::array::from_fn(|i| (0..4).map(|j| m[i][j] * v[j]).sum());
            let norm = w.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            if t >= 4000 {
                log += norm.ln();
            }
            v = w.map(|x| x / norm);
        }
        (log / 4000.0).exp()
    }

    /// One stored market at given wages is the Storage loop's 4 x 4 map of (x, q, sigma, pi)
    /// (trade SPEC; `stability::storage_matrix`): the radii agree, inside and outside.
    #[test]
    fn stored_market_is_the_storage_loop() {
        let p = TradeParams::default().with_storage();
        let st = crate::stability::Storage {
            delta: p.storage_loss[0],
            cost: p.storage_cost[0],
            zeta: p.convenience[0],
            psi: p.speculation[0],
            gain: p.storage_gain,
        };
        for (e, eta, eps, kappa) in [
            (0.6, 0.3, 2.61, 0.05),
            (8.68, 0.3, 1.5, 0.05),
            (4.0, 1.0, 1.5, 0.1),
            (8.68, 1.0, 2.0, 0.15),
            (8.68, 0.3, 1.5, 0.2),
        ] {
            let want = radius4(crate::stability::storage_matrix(
                e,
                eta,
                eps,
                p.coverage[0],
                kappa,
                st,
            ));
            let got = stored_market(e, eps, kappa).spectral_radius(1.0, eta);
            assert!(
                (got - want).abs() < 1e-3,
                "E {e} eta {eta} eps {eps} kappa {kappa}: block {got}, storage loop {want}"
            );
        }
    }

    /// Under the storage switch (RFC 0419, ADR 0541) one stored market at given wages is the
    /// 4 x 4 map M_RE of (x, q, sigma, n) (`stability::storage_matrix_re`): the radii agree,
    /// inside and outside.
    #[test]
    fn stored_market_under_the_switch_is_the_re_loop() {
        let p = TradeParams {
            re_storage: Some(ceteris_trade::ReStorage {
                sigma: vec![0.0727; TradeParams::default().goods.n()],
                normal_gain: ceteris_trade::ReStorage::NORMAL_GAIN,
            }),
            ..TradeParams::default().with_storage()
        };
        let n = p.goods.n();
        let active: Vec<bool> = (0..n).map(|g| g == 0).collect();
        let (delta, cover) = (p.storage_loss[0], p.coverage[0]);
        let mut outside = 0;
        for (e, eta, eps, kappa) in [
            (0.6, 0.3, 2.61, 0.05),
            (8.68, 0.3, 1.5, 0.05),
            (4.0, 1.0, 1.5, 0.1),
            (8.68, 1.0, 2.0, 0.15),
            (8.68, 0.3, 1.5, 0.2),
            (0.6, 1.0, 30.4, 0.3),
        ] {
            let cells = cell_policies(&p, &active, &vec![e; n]).unwrap();
            let lp = p.re_loop(0, cells[0].as_ref().unwrap().steady);
            let mut b = stored_market(e, eps, kappa);
            b.response = vec![lp.demand];
            b.demand = vec![(0, 0, e * lp.demand)];
            b.stored[0].re = Some(lp);
            let want = radius4(crate::stability::storage_matrix_re(
                e, eta, eps, cover, kappa, delta, lp,
            ));
            let got = b.spectral_radius(1.0, eta);
            outside += usize::from(want > 1.0);
            assert!(
                (got - want).abs() < 1e-3,
                "E {e} eta {eta} eps {eps} kappa {kappa}: block {got}, M_RE {want}"
            );
        }
        assert!(outside > 0, "no case outside the region");
    }

    /// A stored cell's revenue follows its buyers' orders D, not the storage order that the
    /// factor r adds to its orders (ADR 0091; trade SPEC, Block gain): from a price deviation x
    /// with no supply response, the pool moves by R (x - E x), E the buyers' elasticity, where
    /// the orders' gap e = -r E x.
    #[test]
    fn stored_revenue_follows_the_buyers_orders() {
        let (e, x) = (2.0, 0.01);
        let mut b = stored_market(e, 0.0, KAPPA1);
        b.revenue = vec![0.3];
        let r = b.response[0];
        assert!(r > 1.2, "factor {r}");
        let mut state = vec![0.0; b.dimension()];
        state[0] = x;
        let next = b.apply(1.0, 0.3, 0.0, &state);
        let pool = next[2 * b.cells() + b.enterprises.len() + b.provinces.len()];
        let want = 0.3 * (x - e * x);
        assert!((pool - want).abs() < 1e-15, "pool {pool}, want {want}");
        // the price moves on the whole gap, storage order included
        assert!((next[0] - (x - KAPPA1 * r * e * x)).abs() < 1e-15);
    }

    /// Under the wage rule the map is measured at the gain of a rise and of a cut, and the
    /// radius is the larger.
    #[test]
    fn the_rule_takes_the_larger_radius_of_its_branches() {
        let mut b = market(10.0, 6.0);
        b.enterprises[0].wage = 2.4;
        b.enterprises[0].labour = 1.0;
        b.provinces[0].employed = 0.95;
        b.wage = Wage::Rule {
            rise: 0.1,
            cut: 0.05,
            share: SHARE,
        };
        let (rise, cut) = (b.radius_at(1.0, 0.3, 0.1), b.radius_at(1.0, 0.3, 0.05));
        assert_ne!(rise, cut);
        assert_eq!(b.spectral_radius(1.0, 0.3), rise.max(cut));
    }

    /// The wage gain cap: a rule past its own limit (kappa_w sum L beta = 3) runs at the share
    /// m of the limit, kappa_w sum L beta = 2 m, and its block is stable at every scale up to 1.
    #[test]
    fn the_rule_is_capped_at_the_share_of_its_limit() {
        let mut b = market(10.0, 6.0);
        b.enterprises[0].wage = 1.0;
        b.enterprises[0].labour = 1.0;
        b.provinces[0].employed = 0.95;
        b.wage = Wage::Rule {
            rise: 3.0,
            cut: 3.0,
            share: SHARE,
        };
        let mut capped = b.clone();
        capped.wage = Wage::Rule {
            rise: 2.0 * SHARE,
            cut: 2.0 * SHARE,
            share: f64::INFINITY,
        };
        let state: Vec<f64> = (0..b.dimension()).map(start).collect();
        let (a, c) = (
            b.apply(1.0, 1.0, 3.0, &state),
            capped.apply(1.0, 1.0, 2.0 * SHARE, &state),
        );
        for (x, y) in a.iter().zip(&c) {
            assert!((x - y).abs() <= 1e-15 * x.abs().max(1.0), "{x} vs {y}");
        }
        assert!(b.spectral_radius(1.0, 1.0) <= 1.0 + TOLERANCE);
    }
}
