//! The coupled-block map of the price-gain cap (ADR 0267; trade SPEC, Stability region, Block
//! gain) and its measurement: each country's traded and local cells, joined through the tick by
//! substitution between origins of a good, by its enterprises' input orders, input costs and
//! wages, and by its households' income and demand, linearized together. The calibration builds
//! each block's parameter-free terms ([`Map`]) and stores them (ADR 0597); the limits are
//! measured from them at the calibration's parameters and, in a run whose kappa1 (P03a), P03d,
//! eta (P41), wage parameters (P39, P40), mode or anchor gains differ, at the run's own (ADR
//! 0596), by the one rule of ADR 0267.

use rayon::prelude::*;

use ceteris_trade::{PriceAnchor, ReLoop, TradeParams};

use crate::krylov;
use crate::params::EconParams;

/// Ticks of the linear map over which the spectral radius is measured; the growth rate is read
/// over the second half, after the transient of the start vector.
pub const ITERATIONS: usize = 4000;
/// A block counts as stable while its measured spectral radius is at most 1 + TOLERANCE (P157):
/// a market capped by ADR 0263 sits at its own limit (radius 1) in the test map at gains / m, and
/// the measurement reads a radius to about 1e-3 at ITERATIONS.
pub const TOLERANCE: f64 = 2e-3;
/// Arnoldi steps of the radius screen in [`Block::stable_at`] (#1090).
pub const SCREEN_STEPS: usize = 60;
/// The screen calls a map stable where its Ritz radius is at most 1 + TOLERANCE - SCREEN_BELOW.
/// Over 13,490 radius passes of eight CI-pack members the Ritz radius understated the measured
/// radius by at most 7.5e-3, so the band is twice that, rounded up (#1090). The screen never
/// calls a map unstable: Ritz values of a non-normal map can lie outside its spectrum, and over
/// the same passes the Ritz radius overstated a stable map's radius by up to 5.2e-2.
pub const SCREEN_BELOW: f64 = 0.015;
/// Halvings of the scale interval [0, 1]: a scale to 2^-12.
pub const BISECTIONS: usize = 12;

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
    /// Index of the enterprise in [`Block::enterprises`].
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
    /// Slot index: the slot is place cells + slot.
    pub slot: usize,
    /// Block index of the cell that ships.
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
    /// Index of the province in [`Block::provinces`].
    pub province: usize,
    /// Place index: a cell below the block's cell count, else a slot.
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
    /// Block index of the cell.
    pub cell: usize,
    /// rho = 1 / (1 + delta s), the share of output that buyers take at the steady state.
    pub rho: f64,
    /// P56 delta.
    pub delta: f64,
    /// P02 s, the good's coverage.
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
    /// Block index of the cell.
    pub cell: usize,
    /// P02 s_g.
    pub cover: f64,
    /// L2_cell, its per-market kappa2 limit at its price gain, read up to [`STOCK_UPTO`].
    pub limit: f64,
}

/// The money-anchored rule's price step in the block (ADR 0575): each cell's step is
/// own_i (e_i - l_g) + good_gain_g (l_g - lbar) - nominal nu, with l_g and lbar the means of e
/// over the block's cells at their world weights and nu the block's places' share of the index.
/// A gain scale multiplies the whole step, own_i, good_gain_g and nominal together (ADR 0840).
/// A stored cell's expectation moves by g_s toward this whole step, as a run's does (RFC 0495).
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

/// Equal steps from a block's scaled gains up to its edge on which [`Block::scale`] checks it
/// stable (#1050).
pub const SCALE_SCAN: usize = 16;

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
    /// The enterprises of the block's country.
    pub enterprises: Vec<Enterprise>,
    /// H_s of each slot: the months of use the order-up-to position holds, 1 + cover + lead.
    pub hold: Vec<f64>,
    /// Each enterprise's inputs at the block's places.
    pub inputs: Vec<Input>,
    /// The routes of the block's cells to its slots.
    pub routes: Vec<Route>,
    /// The provinces of the block's country.
    pub provinces: Vec<Province>,
    /// Households' demand of each province at each place.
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
    /// How the block's wages move.
    pub wage: Wage,
}

/// Start vector of the measurement: fixed, and with no symmetry a block could keep it off an
/// unstable mode (splitmix64 of the state index, in [-1, 1)).
pub fn start(i: usize) -> f64 {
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
    kernel: Kernel,
}

/// The demand and route terms of the map as compact runs, read in the order the block lists
/// them, so each sum adds the same terms in the same order as the lists (#1121).
struct Kernel {
    /// (i, end): the demand terms from the previous run's end to `end` all order at cell i.
    demand_runs: Vec<(u32, u32)>,
    demand_j: Vec<u32>,
    demand_d: Vec<f64>,
    /// (slot, end): the routes from the previous run's end to `end` all go to `slot`.
    route_runs: Vec<(u32, u32)>,
    route_cell: Vec<u32>,
    route_a: Vec<f64>,
    route_lead: Vec<f64>,
    route_u: Vec<f64>,
}

fn index(i: usize) -> u32 {
    u32::try_from(i).expect("block index fits in u32")
}

/// Run ends of `keys`: (key, end) for each maximal run of equal consecutive keys.
fn runs(keys: impl Iterator<Item = usize>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (at, key) in keys.enumerate() {
        let (key, end) = (index(key), index(at + 1));
        match out.last_mut() {
            Some(last) if last.0 == key => last.1 = end,
            _ => out.push((key, end)),
        }
    }
    out
}

impl Block {
    /// The number of the block's cells.
    pub fn cells(&self) -> usize {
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
            kernel: self.kernel(),
        }
    }

    fn kernel(&self) -> Kernel {
        Kernel {
            demand_runs: runs(self.demand.iter().map(|d| d.0)),
            demand_j: self.demand.iter().map(|d| index(d.1)).collect(),
            demand_d: self.demand.iter().map(|d| d.2).collect(),
            route_runs: runs(self.routes.iter().map(|r| r.slot)),
            route_cell: self.routes.iter().map(|r| index(r.cell)).collect(),
            route_a: self.routes.iter().map(|r| r.a).collect(),
            route_lead: self.routes.iter().map(|r| r.lead).collect(),
            route_u: self.routes.iter().map(|r| r.u).collect(),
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
        let kern = &w.kernel;
        let mut start = 0;
        for &(slot, end) in &kern.route_runs {
            let (slot, end) = (slot as usize, end as usize);
            let (mut now, mut then, mut lead) = (w.now[n + slot], w.then[n + slot], w.lead[slot]);
            let cells = &kern.route_cell[start..end];
            for ((&c, &a), &l) in cells
                .iter()
                .zip(&kern.route_a[start..end])
                .zip(&kern.route_lead[start..end])
            {
                let c = c as usize;
                now += a * x[c];
                then += a * xp[c];
                lead += l * (x[c] - xp[c]);
            }
            (w.now[n + slot], w.then[n + slot], w.lead[slot]) = (now, then, lead);
            start = end;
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
        let mut start = 0;
        for &(i, end) in &kern.demand_runs {
            let (i, end) = (i as usize, end as usize);
            let mut e = w.e[i];
            for (&j, &d) in kern.demand_j[start..end]
                .iter()
                .zip(&kern.demand_d[start..end])
            {
                e -= d * x[j as usize];
            }
            w.e[i] = e;
            start = end;
        }
        let mut start = 0;
        for &(slot, end) in &kern.route_runs {
            let (z, end) = (w.z[slot as usize], end as usize);
            for (&c, &u) in kern.route_cell[start..end]
                .iter()
                .zip(&kern.route_u[start..end])
            {
                w.e[c as usize] += u * z;
            }
            start = end;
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
                    w.flow[i] = scale
                        * (a.own[i] * (w.e[i] - lg) + a.good_gain[g] * (lg - lbar)
                            - a.nominal * nu);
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
                log_growth += libm::log(norm);
            }
            state.iter_mut().for_each(|v| *v /= norm);
        }
        libm::exp(log_growth / (ITERATIONS - ITERATIONS / 2) as f64)
    }

    /// Spectral radius at gains `scale` kappa_i and employment speed `eta` (P41): the largest
    /// over the wage gains of the block's regime.
    pub fn spectral_radius(&self, scale: f64, eta: f64) -> f64 {
        let radii: Vec<f64> = self
            .wage_gains()
            .into_par_iter()
            .map(|g| self.radius_at(scale, eta, g))
            .collect();
        radii.into_iter().fold(0.0, f64::max)
    }

    /// Whether the map at gains `scale` kappa_i is stable: its measured radius is at most 1 +
    /// TOLERANCE (P157), the one criterion of the scale and the limits, for every wage gain of
    /// the block's regime.
    pub fn stable_at(&self, scale: f64, eta: f64) -> bool {
        self.wage_gains()
            .into_par_iter()
            .all(|g| self.stable_one(scale, eta, g))
    }

    /// The radius screen (#1090): where the largest Ritz value of SCREEN_STEPS Arnoldi steps from
    /// the measurement's start vector is at most 1 + TOLERANCE - SCREEN_BELOW the map is stable;
    /// otherwise, or where the QR iteration does not converge, the power measurement of
    /// ITERATIONS ticks decides, as before.
    fn stable_one(&self, scale: f64, eta: f64, wage_gain: f64) -> bool {
        let limit = 1.0 + TOLERANCE;
        match self.ritz_at(scale, eta, wage_gain) {
            Some(r) if r <= limit - SCREEN_BELOW => true,
            _ => self.radius_at(scale, eta, wage_gain) <= limit,
        }
    }

    /// The largest Ritz value of the map at gains `scale` kappa_i and wage gain `wage_gain` after
    /// SCREEN_STEPS Arnoldi steps from [`start`] ([`krylov::ritz_radius`]).
    pub fn ritz_at(&self, scale: f64, eta: f64, wage_gain: f64) -> Option<f64> {
        let dim = self.dimension();
        let first: Vec<f64> = (0..dim).map(start).collect();
        let mut work = self.work();
        krylov::ritz_radius(dim, SCREEN_STEPS, &first, |x, y| {
            self.step(scale, eta, wage_gain, x, y, &mut work)
        })
    }

    /// The block's gain scale b in [0, 1] at employment speed `eta` and margin `share` (P03d)
    /// (ADRs 0267, 0598): the largest b at which the map is stable at gains b kappa_i / m (1
    /// where it is stable at kappa_i / m, else the bisection's lower end on a grid of
    /// 2^-BISECTIONS, a scale at which it is stable and unstable one grid step above), checked
    /// stable on SCALE_SCAN equal steps from the run's gains b kappa_i up to that edge. Where a
    /// step is unstable (the stable range need not be one interval: a block can leave its region
    /// at intermediate gains and come back at larger ones, #1050), the edge is searched again
    /// below that step. Where no lower edge holds its steps (the block is unstable at small
    /// gains, which no cap from above mends), b is the first bisection's. A block unstable at
    /// every scale of the grid has no stable scale: 0.
    pub fn scale(&self, eta: f64, share: f64) -> f64 {
        self.checked_scale(eta, share).0
    }

    /// [`Block::scale`], and whether the map is known stable at it: the scan's first step is the
    /// scale itself, so a scale the scan held is checked there and its callers need no second
    /// radius pass (#1055); `false` for a scale the scan did not hold.
    pub fn checked_scale(&self, eta: f64, share: f64) -> (f64, bool) {
        segment_scale(|x| self.stable_at(x, eta), share)
    }

    /// The block at kappa_m `kappa_m` under the money-anchored rule (ADR 0575).
    fn with_nominal(&self, kappa_m: f64) -> Block {
        let mut block = self.clone();
        if let Some(a) = &mut block.anchored {
            a.nominal = kappa_m;
        }
        block
    }

    /// What holds an anchored block outside its region at every kappa_m (#1375): its radius at
    /// kappa_m 0 with a_o as built, the same with the stored cells' expectation gain g_s 0, and
    /// with every kappa_b 0. Read only where [`nominal_limits`] fails.
    fn anchored_modes(&self, eta: f64) -> String {
        let base = self.with_nominal(0.0);
        let mut still = base.clone();
        still.stored.iter_mut().for_each(|st| st.gain = 0.0);
        let mut flat = base.clone();
        if let Some(a) = &mut flat.anchored {
            a.good_gain.iter_mut().for_each(|g| *g = 0.0);
        }
        format!(
            "radius at kappa_m 0 {}, with g_s 0 {}, with kappa_b 0 {}",
            base.spectral_radius(1.0, eta),
            still.spectral_radius(1.0, eta),
            flat.spectral_radius(1.0, eta)
        )
    }
}

/// The scale b in [0, 1] of a gain at margin `share` (P03d) under `stable`, the map's stability
/// at the gain scaled by its argument (ADRs 0267, 0598), as [`Block::scale`] reads it, and
/// whether the map is known stable at b: the scan's first step is b itself.
fn segment_scale(stable: impl Fn(f64) -> bool + Sync, share: f64) -> (f64, bool) {
    // `unstable`: a scale already measured unstable, not measured again
    let edge = |top: f64, unstable: Option<f64>| {
        if unstable != Some(top / share) && stable(top / share) {
            return top;
        }
        let (mut lo, mut hi) = (0.0, top);
        for _ in 0..BISECTIONS {
            let mid = 0.5 * (lo + hi);
            if stable(mid / share) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    };
    let first = edge(1.0, None);
    let mut b = first;
    for _ in 0..BISECTIONS {
        if b == 0.0 {
            return (first, false);
        }
        let step = (b / share - b) / SCALE_SCAN as f64;
        // the steps are measured in parallel; the first unstable one in order is the same
        match (0..SCALE_SCAN)
            .into_par_iter()
            .map(|k| b + k as f64 * step)
            .find_first(|&x| !stable(x))
        {
            None => return (b, true),
            Some(x) => b = edge(x * share, Some(x)),
        }
    }
    (first, false)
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

/// One block's terms that do not depend on the parameters its limits are measured at (ADR 0597;
/// calibration format 13): its cells and the block map without the gains, J, wage regime, stock
/// term and anchored step, which [`Map::at`] and the limits fill in at a parameter set, and the
/// money-anchored rule's weights of its cells (ADR 0575).
#[derive(Clone, Debug, PartialEq)]
pub struct Map {
    /// Its cells (P, G) good-major.
    pub cells: Vec<usize>,
    /// The block with `gain`, `j` and `stocked` empty, `stock` 0, `anchored` `None` and `wage`
    /// [`Wage::Given`].
    pub block: Block,
    /// Each cell's weight p (Q + D) / 2 over its good's world sum.
    pub within: Vec<f64>,
    /// Each cell's weight p (Q + D) / 2 over the world sum of all markets.
    pub across: Vec<f64>,
    /// (place, its share of the change of the world price index).
    pub index: Vec<(usize, f64)>,
}

/// The per-cell terms of the limits at one parameter set, every cell (P, G) good-major: cell j
/// is province j % n_p and good j / n_p.
#[derive(Clone, Debug, PartialEq)]
pub struct Terms {
    /// The number of provinces.
    pub n_p: usize,
    /// J of each cell at the parameter set's eta (`MarketElasticity::j`).
    pub j: Vec<f64>,
    /// E of each cell.
    pub demand: Vec<f64>,
    /// eps of each cell.
    pub supply: Vec<f64>,
    /// P02 s_g of each good with the stock term (traded, coverage above 0, not competitively
    /// stored), 0 for every other good.
    pub cover: Vec<f64>,
    /// Whether each good is traded.
    pub traded: Vec<bool>,
}

impl Terms {
    /// The number of goods.
    pub fn n_g(&self) -> usize {
        self.traded.len()
    }

    /// Index of cell `j` (good-major) in a (P, G) province-major vector.
    fn at(&self, j: usize) -> usize {
        (j % self.n_p) * self.n_g() + j / self.n_p
    }
}

/// The wage regime of the block map under `params` (econ SPEC, Wages), the wage cap's share
/// P03d from `trade`.
fn wage(params: &EconParams, trade: &TradeParams) -> Wage {
    if params.frictionless {
        Wage::Clearing
    } else {
        Wage::Rule {
            rise: params.kappa_w,
            cut: (1.0 - params.delta_w) * params.kappa_w,
            share: trade.gain_share,
        }
    }
}

impl Map {
    /// The block at a parameter set: each cell's J of `terms` and its gain kappa_cell =
    /// `trade.price_gain(J)` (ADR 0263), and the wage regime of `params`.
    pub fn at(&self, terms: &Terms, params: &EconParams, trade: &TradeParams) -> Block {
        let j: Vec<f64> = self.cells.iter().map(|&c| terms.j[c]).collect();
        Block {
            gain: j.iter().map(|&j| trade.price_gain(j)).collect(),
            j,
            wage: wage(params, trade),
            ..self.block.clone()
        }
    }
}

/// The block limit gain of every cell (P, G) province-major under `params` and `trade` (ADR
/// 0267): for a cell of a block whose scale b ([`Block::scale`]) is below 1, b kappa_cell / m,
/// the gain at which its block is at the edge of stability, with the map checked stable at gains
/// b kappa_cell; infinite for a cell of a block already within its margin and for a cell in no
/// block. A block with no stable scale on the grid, or unstable at its scaled gains (the scale 1
/// included, #1181), is an error.
pub fn limits(
    maps: &[Map],
    terms: &Terms,
    params: &EconParams,
    trade: &TradeParams,
) -> Result<Vec<f64>, String> {
    let blocks: Vec<Block> = maps
        .par_iter()
        .map(|m| m.at(terms, params, trade))
        .collect();
    let scales: Vec<(f64, bool)> = blocks
        .par_iter()
        .map(|block| block.checked_scale(params.eta, trade.gain_share))
        .collect();
    let mut out = vec![f64::INFINITY; terms.n_p * terms.n_g()];
    let eta = params.eta;
    for ((map, block), &(b, checked)) in maps.iter().zip(&blocks).zip(&scales) {
        check_scale(
            "price",
            map.cells[0],
            (b, checked),
            || block.stable_at(b, eta),
            || block.spectral_radius(b, eta),
        )?;
        if b < 1.0 {
            for (&j, &kappa) in map.cells.iter().zip(&block.gain) {
                out[terms.at(j)] = b * kappa / trade.gain_share;
            }
        }
    }
    Ok(out)
}

/// kappa_b of each good under the money-anchored rule at its cap 2 m / J_g (ADR 0563), J_g the
/// mean J of `terms` over the good's cells weighted by `value` (each cell's p (Q + D) / 2,
/// good-major), cells of value 0 left out: the one definition the calibration and a run measure
/// the anchored limits at.
pub fn anchored_good_gains(terms: &Terms, value: &[f64], share: f64, kappa_b: f64) -> Vec<f64> {
    let (n_p, n_g) = (terms.n_p, terms.n_g());
    let (mut num, mut den) = (vec![0.0; n_g], vec![0.0; n_g]);
    for j in (0..n_p * n_g).filter(|&j| value[j] > 0.0) {
        den[j / n_p] += value[j];
        num[j / n_p] += value[j] * terms.j[j];
    }
    num.iter()
        .zip(&den)
        .map(|(&n, &d)| {
            let cap = if n > 0.0 {
                2.0 * share * d / n
            } else {
                f64::INFINITY
            };
            kappa_b.min(cap)
        })
        .collect()
}

/// a_o of each cell of `block` (`map`'s): kappa_r / E_g (P03a) capped at the share m (P03d) of
/// its J2 limit 2 / J and of `limit` (ADR 0562), as a run caps it.
fn own_gains(
    map: &Map,
    block: &Block,
    terms: &Terms,
    trade: &TradeParams,
    a: &PriceAnchor,
    limit: Option<&[f64]>,
) -> Vec<f64> {
    let share = trade.gain_share;
    map.cells
        .iter()
        .zip(&block.j)
        .map(|(&j, &jj)| {
            let g = j / terms.n_p;
            let raw = if terms.traded[g] {
                a.kappa_r_traded / (trade.theta[g] + 1.0)
            } else {
                a.kappa_r_local
            };
            let cap = limit.map_or(f64::INFINITY, |l| share * l[terms.at(j)]);
            raw.min(2.0 * share / jj).min(cap)
        })
        .collect()
}

/// The money-anchored rule's step of `map`'s block (ADR 0575), `own` each cell's a_o and
/// `good_gain` kappa_b of each good at its cap (ADR 0563).
fn anchored(map: &Map, n_p: usize, own: Vec<f64>, good_gain: &[f64], a: &PriceAnchor) -> Anchored {
    Anchored {
        own,
        good: map.cells.iter().map(|&j| j / n_p).collect(),
        good_gain: good_gain.to_vec(),
        within: map.within.clone(),
        across: map.across.clone(),
        nominal: a.kappa_m,
        index: map.index.clone(),
    }
}

/// The block of each of `maps` under the money-anchored rule `anchor` (ADR 0575) at kappa2 0:
/// a_o at the share m (P03d) of its J2 limit, kappa_b of each good at `good_gain` (its cap, ADR
/// 0563) and kappa_m of `anchor`, the run's gains that [`anchored_limits`] scans.
pub fn anchored_blocks(
    maps: &[Map],
    terms: &Terms,
    params: &EconParams,
    trade: &TradeParams,
    anchor: &PriceAnchor,
    good_gain: &[f64],
) -> Vec<Block> {
    maps.par_iter()
        .map(|m| {
            let block = m.at(terms, params, trade);
            let own = own_gains(m, &block, terms, trade, anchor, None);
            let anchored = Some(anchored(m, terms.n_p, own, good_gain, anchor));
            Block { anchored, ..block }
        })
        .collect()
}

/// An error where the block of `cell` has no stable scale on the grid (`b` 0) or, the scan not
/// having held it, is not `stable` at b (where no segment of its stable range lies at or below
/// the run's gain, #1052), the scale 1 included, `radius` its radius there.
fn check_scale(
    what: &str,
    cell: usize,
    (b, checked): (f64, bool),
    stable: impl FnOnce() -> bool,
    radius: impl FnOnce() -> f64,
) -> Result<(), String> {
    if b == 0.0 {
        return Err(format!(
            "the {what} block of cell {cell} is unstable at every gain scale down to \
             2^-{BISECTIONS}"
        ));
    }
    if !checked && !stable() {
        return Err(format!(
            "the {what} block of cell {cell} has radius {} at its scaled gains (scale {b})",
            radius()
        ));
    }
    Ok(())
}

/// The anchored block limits of every cell (P, G) province-major from the joint scan of the
/// money-anchored rule's gains (ADRs 0591, 0840; [`anchored_limits`]).
#[derive(Clone, Debug, PartialEq)]
pub struct AnchoredLimits {
    /// L^a_cell, the block limit of a_o: b a_o / m where the block's joint scale b is below 1,
    /// else infinite.
    pub own: Vec<f64>,
    /// K^b_cell, the block limit of kappa_b of the cell's good: b kappa_b,g / m where b is below
    /// 1, else infinite.
    pub good: Vec<f64>,
}

/// The block limits of a_o and kappa_b of every cell (P, G) province-major under the
/// money-anchored rule `anchor`, `params` and `trade` (ADRs 0591, 0840): the map of each block
/// under that rule's own step (ADR 0575) at kappa2 0, a_o at the share m (P03d) of its J2 limit,
/// kappa_b of each good at `good_gain` (its cap min(P178, 2 m / J_g), ADR 0563) and kappa_m of
/// `anchor` (P177), the three scaled together by the block's scale b ([`Block::scale`]); for a
/// cell of a block whose b is below 1, b a_o / m and b kappa_b,g / m, else infinite, as
/// [`limits`] reads kappa_cell. Infinite for a cell in no block. A block with no stable scale on
/// the grid, or unstable at its scaled gains (the scale 1 included, #1052), is an error.
pub fn anchored_limits(
    maps: &[Map],
    terms: &Terms,
    params: &EconParams,
    trade: &TradeParams,
    anchor: &PriceAnchor,
    good_gain: &[f64],
) -> Result<AnchoredLimits, String> {
    let blocks = anchored_blocks(maps, terms, params, trade, anchor, good_gain);
    let scales: Vec<(f64, bool)> = blocks
        .par_iter()
        .map(|block| block.checked_scale(params.eta, trade.gain_share))
        .collect();
    let (eta, share) = (params.eta, trade.gain_share);
    let n = terms.n_p * terms.n_g();
    let mut out = AnchoredLimits {
        own: vec![f64::INFINITY; n],
        good: vec![f64::INFINITY; n],
    };
    for ((map, block), &(b, checked)) in maps.iter().zip(&blocks).zip(&scales) {
        check_scale(
            "anchored",
            map.cells[0],
            (b, checked),
            || block.stable_at(b, eta),
            || block.spectral_radius(b, eta),
        )?;
        if b < 1.0 {
            let own = &block.anchored.as_ref().expect("anchored").own;
            for (&j, &a_o) in map.cells.iter().zip(own) {
                out.own[terms.at(j)] = b * a_o / share;
                out.good[terms.at(j)] = b * good_gain[j / terms.n_p] / share;
            }
        }
    }
    Ok(out)
}

/// kappa_b of each good in a run under the money-anchored rule (ADR 0841): `good_gain`, its cap
/// min(P178, 2 m / J_g) ([`anchored_good_gains`]), capped again at the share `share` (P03d) of
/// the smallest block limit K^b_cell of the good's cells in `limit` ([`anchored_limits`], (P, G)
/// province-major).
pub fn run_good_gains(good_gain: &[f64], limit: &[f64], share: f64) -> Vec<f64> {
    let n_g = good_gain.len();
    let mut out = good_gain.to_vec();
    for (i, &l) in limit.iter().enumerate() {
        out[i % n_g] = out[i % n_g].min(share * l);
    }
    out
}

/// The block limit of kappa_m (P177) of every cell (P, G) province-major under the money-anchored
/// rule `anchor`, `params` and `trade` (ADRs 0613, 0841): the map of each block as
/// [`anchored_limits`] builds it, a_o capped at the share m of its anchored block limit in
/// `own_limit` and kappa_b of each good at `good_gain`, the run's ([`run_good_gains`]), with
/// kappa_m scaled from b P177, b the block's joint scale (1 where `own_limit` is infinite); for a
/// cell of a block whose scale c of kappa_m ([`segment_scale`], read as [`Block::scale`] reads
/// a_o's) has c b below 1, c b kappa_m / m, else infinite. Infinite for a cell in no block, and
/// for every cell at kappa_m 0, which leaves no gain to cap (#1181). Every block is then checked
/// at the run's gains, kappa_m at [`nominal_gain`] of these limits (ADR 0841). A block with no
/// stable scale of kappa_m on the grid, unstable at its scale or unstable at the run's gains is
/// an error; with no stable scale the error adds the block's radius at kappa_m 0, with g_s 0 and
/// with kappa_b 0 (#1375).
pub fn nominal_limits(
    maps: &[Map],
    terms: &Terms,
    params: &EconParams,
    trade: &TradeParams,
    anchor: &PriceAnchor,
    good_gain: &[f64],
    own_limit: &[f64],
) -> Result<Vec<f64>, String> {
    let mut out = vec![f64::INFINITY; terms.n_p * terms.n_g()];
    let (eta, k, share) = (params.eta, anchor.kappa_m, trade.gain_share);
    // each block with a_o at its run cap, and its joint scale b read back from that cap
    let (blocks, joint): (Vec<Block>, Vec<f64>) = maps
        .par_iter()
        .map(|m| {
            let block = m.at(terms, params, trade);
            let full = own_gains(m, &block, terms, trade, anchor, None);
            let own = own_gains(m, &block, terms, trade, anchor, Some(own_limit));
            let b = full
                .iter()
                .zip(&own)
                .filter(|&(&f, _)| f > 0.0)
                .fold(1.0f64, |b, (&f, &o)| b.min(o / f));
            let anchored = Some(anchored(m, terms.n_p, own, good_gain, anchor));
            (Block { anchored, ..block }, b)
        })
        .unzip();
    if k > 0.0 {
        let stable = |block: &Block, c: f64| block.with_nominal(c * k).stable_at(1.0, eta);
        let scales: Vec<(f64, bool)> = blocks
            .par_iter()
            .zip(&joint)
            .map(|(block, &b)| segment_scale(|c| stable(block, c * b), share))
            .collect();
        for (((map, block), &(c, checked)), &b) in maps.iter().zip(&blocks).zip(&scales).zip(&joint)
        {
            check_scale(
                "anchored nominal",
                map.cells[0],
                (c, checked),
                || stable(block, c * b),
                || block.with_nominal(c * b * k).spectral_radius(1.0, eta),
            )
            .map_err(|e| {
                if c == 0.0 {
                    format!("{e}; {}", block.anchored_modes(eta))
                } else {
                    e
                }
            })?;
            if c * b < 1.0 {
                for &j in &map.cells {
                    out[terms.at(j)] = c * b * k / share;
                }
            }
        }
    }
    let run = nominal_gain(&out, share, k);
    for (map, block) in maps.iter().zip(&blocks) {
        let at_run = block.with_nominal(run);
        if !at_run.stable_at(1.0, eta) {
            return Err(format!(
                "the anchored block of cell {} has radius {} at the run's gains (kappa_m {run})",
                map.cells[0],
                at_run.spectral_radius(1.0, eta)
            ));
        }
    }
    Ok(out)
}

/// kappa_m of a run under the money-anchored rule (#1052): P177 `kappa_m` capped at the share
/// `share` (P03d) of the smallest block limit of kappa_m in `limit` ([`nominal_limits`]), one
/// value for every currency as P177 is.
pub fn nominal_gain(limit: &[f64], share: f64, kappa_m: f64) -> f64 {
    limit.iter().fold(kappa_m, |k, &l| k.min(share * l))
}

/// The stock limit K_b of every cell (P, G) province-major under `params` and `trade` (ADR
/// 0574): the map of each block at the run's price gains, min(kappa_cell, m L) with L
/// `price_limit` the block limit of the same parameters, or under `anchor` (with kappa_b of each
/// good at its cap) the money-anchored rule's step at its capped gains (ADR 0575), a_o capped at
/// the share m of `price_limit`, there the anchored block limit (ADR 0591), with the stock state
/// of each stocked cell (a good with coverage in `terms`) and stock gains min(K, L2_cell),
/// L2_cell its per-market kappa2 limit at its price gain (a_o under the anchor, ADR 0573) read up
/// to [`STOCK_UPTO`]. Infinite for a cell of a block with no stocked cell or stable at the top of
/// the range, and for a cell in no block.
pub fn stock_limits(
    maps: &[Map],
    terms: &Terms,
    params: &EconParams,
    trade: &TradeParams,
    price_limit: &[f64],
    anchor: Option<(&PriceAnchor, &[f64])>,
) -> Vec<f64> {
    let share = trade.gain_share;
    let eta = params.eta;
    let limits: Vec<f64> = maps
        .par_iter()
        .map(|map| {
            let block = map.at(terms, params, trade);
            let gain: Vec<f64> = map
                .cells
                .iter()
                .zip(&block.gain)
                .map(|(&j, &k)| k.min(share * price_limit[terms.at(j)]))
                .collect();
            let own: Vec<f64> = anchor.map_or_else(Vec::new, |(a, _)| {
                own_gains(map, &block, terms, trade, a, Some(price_limit))
            });
            let stocked: Vec<Stocked> = map
                .cells
                .iter()
                .enumerate()
                .filter_map(|(k, &j)| {
                    let cover = terms.cover[j / terms.n_p];
                    if cover <= 0.0 {
                        return None;
                    }
                    let k1 = if anchor.is_some() { own[k] } else { gain[k] };
                    let limit = ceteris_trade::stability::kappa2_limit(
                        terms.demand[j],
                        eta,
                        terms.supply[j],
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
            let anchored = anchor.map(|(a, good_gain)| anchored(map, terms.n_p, own, good_gain, a));
            Block {
                gain,
                stocked,
                stock: 0.0,
                anchored,
                ..block
            }
            .stock_limit(eta)
        })
        .collect();
    let mut out = vec![f64::INFINITY; terms.n_p * terms.n_g()];
    for (map, &k) in maps.iter().zip(&limits) {
        for &j in &map.cells {
            out[terms.at(j)] = k;
        }
    }
    out
}

/// A component of the limits a run reads, at the parameters it is measured at (ADR 0596).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    /// The block limit of kappa_cell ([`limits`]).
    Price,
    /// The block limit of kappa_m under the money-anchored rule ([`nominal_limits`]), at the
    /// caps of [`Limit::Anchored`].
    Nominal,
    /// The block limits of a_o and kappa_b under the money-anchored rule from its joint scan
    /// ([`anchored_limits`]), L^a_cell then K^b_cell in one vector.
    Anchored,
    /// The block stock limit of the stock-flow rule (`false`) or the money-anchored rule
    /// (`true`) ([`stock_limits`]).
    Stock(bool),
}

/// The parameters the limits depend on (ADR 0596): the mode, eta (P41), the wage rule's gains
/// (P39, P40; none frictionless, where wages clear), kappa1 (P03a), P03d and, under the
/// money-anchored rule, its gains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Whether the run is frictionless.
    pub frictionless: bool,
    /// P41 eta.
    pub eta: f64,
    /// (kappa_w, delta_w) of the wage rule (P39, P40); `None` when frictionless.
    pub wage: Option<(f64, f64)>,
    /// P03a kappa1.
    pub kappa1: f64,
    /// P03d, the gain share of the cap.
    pub gain_share: f64,
    /// The money-anchored rule's gains (kappa_r traded, kappa_r local, kappa_b, kappa_m);
    /// `None` without the anchor.
    pub anchor: Option<[f64; 4]>,
}

impl Point {
    /// The point of a run under `params` and `trade`.
    pub fn of(params: &EconParams, trade: &TradeParams) -> Point {
        Point {
            frictionless: params.frictionless,
            eta: params.eta,
            wage: (!params.frictionless).then_some((params.kappa_w, params.delta_w)),
            kappa1: trade.kappa1,
            gain_share: trade.gain_share,
            anchor: trade
                .anchor
                .map(|a| [a.kappa_r_traded, a.kappa_r_local, a.kappa_b, a.kappa_m]),
        }
    }

    /// Whether `component` at this point is the calibration's (`EconParams::default` or
    /// `EconParams::frictionless`, the default kappa1, P03d and anchor gains), whose limits the
    /// calibration stores: the anchor's gains count for the anchored rule's components only.
    pub fn is_calibrated(&self, component: Limit) -> bool {
        let params = if self.frictionless {
            EconParams::frictionless()
        } else {
            EconParams::default()
        };
        let anchored = matches!(
            component,
            Limit::Nominal | Limit::Anchored | Limit::Stock(true)
        );
        let calibrated = Point {
            anchor: anchored.then(|| {
                let a = PriceAnchor::default();
                [a.kappa_r_traded, a.kappa_r_local, a.kappa_b, a.kappa_m]
            }),
            ..Point::of(&params, &TradeParams::default())
        };
        let here = Point {
            anchor: if anchored { self.anchor } else { None },
            ..*self
        };
        here == calibrated
    }
}

/// The limits measured at one point.
type Measured = (Limit, Point, std::sync::Arc<Vec<f64>>);

/// The block map of a calibration (ADR 0597) and the limits measured from it at each point a
/// run in this process asked for (ADR 0596).
pub struct BlockMap {
    /// The calibration's block maps, one per block.
    pub maps: Vec<Map>,
    measured: std::sync::Mutex<Vec<Measured>>,
    digest: std::sync::OnceLock<ceteris_core::snapshot::Hash>,
}

impl BlockMap {
    /// A block map with `maps` and no limits measured yet.
    pub fn new(maps: Vec<Map>) -> BlockMap {
        BlockMap {
            maps,
            measured: std::sync::Mutex::new(Vec::new()),
            digest: std::sync::OnceLock::new(),
        }
    }

    /// The hash of the maps.
    pub(crate) fn digest(&self) -> ceteris_core::snapshot::Hash {
        *self
            .digest
            .get_or_init(|| crate::kept_limits::digest(&self.maps))
    }

    /// `component` at `point`, measured by `measure` unless an earlier asker in this process has
    /// measured it. Runs that ask for the same at the same time each measure it (the measurement
    /// is deterministic, so all get the same limits): no asker waits on another, as a run inside
    /// a rayon pool whose measurement steals the other's task could not.
    pub fn measured(
        &self,
        component: Limit,
        point: Point,
        measure: impl FnOnce(&[Map]) -> Vec<f64>,
    ) -> Vec<f64> {
        let Ok(v) = self.try_measured(component, point, |maps| {
            Ok::<_, std::convert::Infallible>(measure(maps))
        });
        v
    }

    /// [`BlockMap::measured`] with a measurement that can fail: an error is returned and nothing
    /// is kept, so the next asker measures again.
    pub fn try_measured<E>(
        &self,
        component: Limit,
        point: Point,
        measure: impl FnOnce(&[Map]) -> Result<Vec<f64>, E>,
    ) -> Result<Vec<f64>, E> {
        let find = |list: &[(Limit, Point, std::sync::Arc<Vec<f64>>)]| {
            list.iter()
                .find(|(c, p, _)| *c == component && *p == point)
                .map(|(_, _, v)| std::sync::Arc::clone(v))
        };
        let lock = || self.measured.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = find(&lock()) {
            return Ok(v.to_vec());
        }
        let v = measure(&self.maps)?;
        let mut list = lock();
        if find(&list).is_none() {
            list.push((component, point, std::sync::Arc::new(v.clone())));
        }
        Ok(v)
    }
}

impl PartialEq for BlockMap {
    fn eq(&self, other: &Self) -> bool {
        self.maps == other.maps
    }
}

impl std::fmt::Debug for BlockMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BlockMap({} blocks)", self.maps.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1052: the segment scan on a stable set that is one interval away from 0 keeps the run's
    /// gain and its edge inside it, and one that lies wholly above the run's gain, which no
    /// scale at or below 1 reaches, keeps the first bisection's edge, unchecked.
    #[test]
    fn segment_scale_on_a_stable_set_away_from_zero() {
        let (b, checked) = segment_scale(|x| (0.15..=0.75).contains(&x), 0.5);
        assert!(checked);
        assert!(
            (0.15..=0.375).contains(&b) && (0.74..=0.75).contains(&(b / 0.5)),
            "{b}"
        );
        assert_eq!(segment_scale(|x| x >= 1.35, 0.5), (1.0, false));
    }

    /// #1181: a block stable at 1 / m but not at its own gains keeps the scale 1 unchecked, and
    /// the check fails loud there instead of leaving its cells an infinite limit; a scale the scan
    /// held, or one the map holds, passes.
    #[test]
    fn check_scale_fails_at_an_unstable_unchecked_scale_1() {
        let stable = |x: f64| x >= 1.35;
        let scale = segment_scale(stable, 0.5);
        assert_eq!(scale, (1.0, false));
        let e = check_scale("price", 7, scale, || stable(scale.0), || 1.02).unwrap_err();
        assert_eq!(
            e,
            "the price block of cell 7 has radius 1.02 at its scaled gains (scale 1)"
        );
        assert!(check_scale("price", 7, (1.0, true), || false, || 1.02).is_ok());
        assert!(check_scale("price", 7, (1.0, false), || true, || 0.9).is_ok());
        let e = check_scale("price", 7, (0.0, false), || true, || 0.9).unwrap_err();
        assert!(e.contains("unstable at every gain scale"), "{e}");
    }
}
