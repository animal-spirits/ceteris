//! The coupled blocks of a calibrated steady state (ADR 0267; trade SPEC, Stability region, Block
//! gain): each country's linearized tick as [`ceteris_econ::block::Map`], built from the steady
//! state, and the limits the calibration stores, measured by `ceteris_econ::block` at the
//! calibration's parameters as a run measures them at its own (ADRs 0596, 0597).

use rayon::prelude::*;

use ceteris_econ::EconParams;
use ceteris_econ::block as measure;
pub use ceteris_econ::block::*;
use ceteris_reference::demand;
use ceteris_reference::io::{Inputs, Mat};
use ceteris_reference::model::{Factors, Model, Sourcing, good_major};
use ceteris_trade::{PriceAnchor, ReLoop, TradeParams, cell_policies};

use crate::steady::{COVER, Steady};

/// The derivatives of each pop's spending at the calibrated point (`demand::elasticities`, exact
/// where central differences kept only their inputs' precision over the step, #1053): (K, G)
/// spending S, (K, G) d ln S / d ln money, and (K, G * G) d ln S_g / d ln q_h at `[g * G + h]`.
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
    let (elastic, cross) = demand::elasticities(
        &s.weights,
        &kc,
        &price,
        &per_person,
        &sigma,
        &inp.category,
        inp.sigma_demand,
        &inp.pigl,
    );
    let money = Mat::from_fn(elastic.rows, n_g, |k, g| 1.0 + elastic[(k, g)]);
    let spend = Mat::from_fn(per_person.len(), n_g, |k, g| s.pop_spend[(k, g)]);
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

/// The blocks of a calibrated steady state without the terms of the parameters their limits
/// are measured at (ADR 0597), each with its cells (good-major indices, G * P): one per country,
/// its active traded cells and its local cells with output, which the profit pool and the
/// households' income join into one block, under the storage parameters of `trade`. `s_l` per
/// enterprise.
pub fn maps(m: &Model, src: &Sourcing, s: &Steady, s_l: &[f64], trade: &TradeParams) -> Vec<Map> {
    let inp = m.inp;
    let (n_p, n_g, n_n) = (inp.n_provinces(), inp.n_goods(), inp.n_gateways());
    let n_pg = n_p * n_g;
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
    let weights = AnchorWeights::new(m, s);
    countries
        .into_iter()
        .filter(|c| !c.cells.is_empty())
        .map(|c| {
            let block = Block {
                gain: vec![],
                j: vec![],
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
                wage: Wage::Given,
            };
            let (within, across, index) = weights.of(&c.cells, &block.consumer, s, n_p);
            Map {
                cells: c.cells,
                block,
                within,
                across,
                index,
            }
        })
        .collect()
}

/// The money-anchored rule's weights of the block map that do not depend on the block or the
/// parameters (ADR 0575): the world weights p (Q + D) / 2 of the cells (P, G) good-major at the
/// calibrated sales, each good's sum of them, and each cell's weight in the world price index at
/// the calibrated consumer prices.
struct AnchorWeights {
    value: Vec<f64>,
    good_value: Vec<f64>,
    total: f64,
    weight: Mat,
    index_total: f64,
}

impl AnchorWeights {
    fn new(m: &Model, s: &Steady) -> Self {
        let inp = m.inp;
        let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
        let sales = s.sales();
        let value: Vec<f64> = (0..n_p * n_g)
            .map(|j| {
                let (p, g) = (j % n_p, j / n_p);
                s.price[(p, g)] * 0.5 * (s.supply[(p, g)] + sales[(p, g)])
            })
            .collect();
        let mut good_value = vec![0.0; n_g];
        for j in (0..n_p * n_g).filter(|&j| value[j] > 0.0) {
            good_value[j / n_p] += value[j];
        }
        let weight = inp.index_weights();
        let index_total = (0..n_p)
            .flat_map(|p| (0..n_g).map(move |g| (p, g)))
            .map(|(p, g)| weight[(p, g)] * s.consumer[(p, g)])
            .filter(|v| v.is_finite())
            .sum();
        AnchorWeights {
            total: good_value.iter().sum(),
            value,
            good_value,
            weight,
            index_total,
        }
    }

    /// (within, across, index) of the block of `cells` (good-major) whose consumer prices move
    /// at `consumer`: each cell's weight over its good's world sum and over the world sum, and
    /// each place's share of the change of the world price index.
    fn of(
        &self,
        cells: &[usize],
        consumer: &[(usize, usize)],
        s: &Steady,
        n_p: usize,
    ) -> (Vec<f64>, Vec<f64>, Vec<(usize, f64)>) {
        let mut index = Vec::new();
        if self.index_total > 0.0 {
            for &(j, place) in consumer {
                let (p, g) = (j % n_p, j / n_p);
                let iota = self.weight[(p, g)] * s.consumer[(p, g)] / self.index_total;
                if iota.is_finite() && iota != 0.0 {
                    index.push((place, iota));
                }
            }
        }
        let share = |num: f64, den: f64| if den > 0.0 { num / den } else { 0.0 };
        (
            cells
                .iter()
                .map(|&j| share(self.value[j], self.good_value[j / n_p]))
                .collect(),
            cells
                .iter()
                .map(|&j| share(self.value[j], self.total))
                .collect(),
            index,
        )
    }

    /// kappa_b of each good under `anchor` at its cap (`ceteris_econ::block::anchored_good_gains`).
    fn good_gain(&self, terms: &Terms, trade: &TradeParams, a: &PriceAnchor) -> Vec<f64> {
        measure::anchored_good_gains(terms, &self.value, trade.gain_share, a.kappa_b)
    }
}

/// The per-cell terms of the limits under `params` (`ceteris_econ::block::Terms`): J at its
/// eta as `MarketElasticity::j`, E and eps, and the coverage of each good with the stock term.
pub fn terms(m: &Model, s: &Steady, params: &EconParams, trade: &TradeParams) -> Terms {
    let inp = m.inp;
    let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
    let (response, loops) = cell_loops(m, s, trade);
    let at = |j: usize| (j % n_p, j / n_p);
    Terms {
        n_p,
        j: (0..n_p * n_g)
            .map(|j| loop_gain(s, n_p, j, params.eta, response[j], loops[j]))
            .collect(),
        demand: (0..n_p * n_g).map(|j| s.demand_elasticity[at(j)]).collect(),
        supply: (0..n_p * n_g).map(|j| s.supply_elasticity[at(j)]).collect(),
        cover: (0..n_g)
            .map(|g| {
                if inp.traded[g] && s.coverage[g] > 0.0 && !trade.stores(g) {
                    s.coverage[g]
                } else {
                    0.0
                }
            })
            .collect(),
        traded: inp.traded.clone(),
    }
}

/// The blocks of a calibrated steady state under the employment speed and wage regime of
/// `params` and the gains of `trade` ([`maps`] completed by [`Map::at`]), each with its cells.
pub fn blocks(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
) -> Vec<(Vec<usize>, Block)> {
    let terms = terms(m, s, params, trade);
    maps(m, src, s, s_l, trade)
        .into_iter()
        .map(|map| {
            let block = map.at(&terms, params, trade);
            (map.cells, block)
        })
        .collect()
}

fn mat(inp: &Inputs, v: Vec<f64>) -> Mat {
    let n_g = inp.n_goods();
    Mat::from_fn(inp.n_provinces(), n_g, |p, g| v[p * n_g + g])
}

/// The limits of every cell (P, G) the calibration stores (ADRs 0267, 0574, 0575, 0591, 0841;
/// #1052), each measured by `ceteris_econ::block` from the blocks of `maps`: the block limit,
/// the anchored block limits of a_o and kappa_b from the joint scan at P177, the anchored block
/// limit of kappa_m at their caps under each mode, and the stock limit of each rule under each
/// mode, at the default parameters of each mode and the default anchor.
pub struct CalibratedLimits {
    /// `[mode]`: default, frictionless.
    pub block: [Mat; 2],
    /// `[mode]`: the anchored block limit of kappa_m (#1052).
    pub nominal: [Mat; 2],
    /// `[mode]`: the anchored block limit of a_o (ADRs 0575, 0840).
    pub anchored: [Mat; 2],
    /// `[mode]`: the anchored block limit of kappa_b (ADR 0841).
    pub good: [Mat; 2],
    /// `[rule][mode]`: the stock-flow rule, the money-anchored rule.
    pub stock: [[Mat; 2]; 2],
}

/// A measurement and, for the anchored scan, its block limit of kappa_b beside it.
type Pair = (Vec<f64>, Vec<f64>);

impl CalibratedLimits {
    /// Measures every stored limit from the blocks of `maps` at the steady state `s` of `m`.
    pub fn measure(
        m: &Model,
        s: &Steady,
        maps: &[Map],
        trade: &TradeParams,
    ) -> Result<CalibratedLimits, String> {
        let inp = m.inp;
        let default = PriceAnchor::default();
        let weights = AnchorWeights::new(m, s);
        let modes = [EconParams::default(), EconParams::frictionless()];
        let terms = modes.clone().map(|params| terms(m, s, &params, trade));
        let good_gain = terms
            .each_ref()
            .map(|t| weights.good_gain(t, trade, &default));
        // the four first measurements are independent: measured in parallel, their errors read
        // in the order block, anchored of each mode; the anchored is the joint scan at P177
        // (ADR 0841)
        let measured: Vec<Result<Pair, String>> = (0..4)
            .into_par_iter()
            .map(|i| {
                let mode = i / 2;
                if i % 2 == 0 {
                    measure::limits(maps, &terms[mode], &modes[mode], trade).map(|v| (v, vec![]))
                } else {
                    measure::anchored_limits(
                        maps,
                        &terms[mode],
                        &modes[mode],
                        trade,
                        &default,
                        &good_gain[mode],
                    )
                    .map(|l| (l.own, l.good))
                }
            })
            .collect();
        let (mut block, mut anchored, mut good) = (Vec::new(), Vec::new(), Vec::new());
        for (i, v) in measured.into_iter().enumerate() {
            let (v, g) = v?;
            if i % 2 == 0 {
                block.push(v);
            } else {
                anchored.push(v);
                good.push(g);
            }
        }
        // kappa_b of each good as run, then kappa_m's limit at those caps (ADR 0841)
        let run_good: Vec<Vec<f64>> = (0..2)
            .map(|mode| measure::run_good_gains(&good_gain[mode], &good[mode], trade.gain_share))
            .collect();
        let nominal: Vec<Vec<f64>> = (0..2)
            .into_par_iter()
            .map(|mode| {
                measure::nominal_limits(
                    maps,
                    &terms[mode],
                    &modes[mode],
                    trade,
                    &default,
                    &run_good[mode],
                    &anchored[mode],
                )
            })
            .collect::<Result<_, _>>()?;
        let anchor: Vec<PriceAnchor> = nominal
            .iter()
            .map(|limit| PriceAnchor {
                kappa_m: measure::nominal_gain(limit, trade.gain_share, default.kappa_m),
                ..default
            })
            .collect();
        // each rule's stock limit at its run gains under each mode's block limit of that rule
        // (ADRs 0574, 0575, 0591)
        let stock: Vec<Mat> = (0..4)
            .into_par_iter()
            .map(|i| {
                let (anchored_rule, mode) = (i / 2 == 1, i % 2);
                let (price_limit, a) = if anchored_rule {
                    (
                        &anchored[mode],
                        Some((&anchor[mode], run_good[mode].as_slice())),
                    )
                } else {
                    (&block[mode], None)
                };
                mat(
                    inp,
                    measure::stock_limits(maps, &terms[mode], &modes[mode], trade, price_limit, a),
                )
            })
            .collect();
        let mut stock = stock.into_iter();
        let mut next = || stock.next().expect("four stock limits");
        let stock = [[next(), next()], [next(), next()]];
        let pair = |v: Vec<Vec<f64>>| {
            let [a, b]: [Vec<f64>; 2] = v.try_into().expect("two modes");
            [mat(inp, a), mat(inp, b)]
        };
        Ok(CalibratedLimits {
            block: pair(block),
            nominal: pair(nominal),
            anchored: pair(anchored),
            good: pair(good),
            stock,
        })
    }
}

/// The block limit gain of every cell (P, G) under `params` (ADR 0267,
/// `ceteris_econ::block::limits`).
pub fn limits(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
) -> Result<Mat, String> {
    let maps = maps(m, src, s, s_l, trade);
    measure::limits(&maps, &terms(m, s, params, trade), params, trade).map(|v| mat(m.inp, v))
}

/// The block limit gain of a_o of every cell (P, G) under the money-anchored rule `anchor` and
/// `params` from the joint scan (ADRs 0591, 0840, `ceteris_econ::block::anchored_limits`),
/// kappa_b of each good at its cap (ADR 0563).
pub fn anchored_limits(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
    anchor: &PriceAnchor,
) -> Result<Mat, String> {
    let maps = maps(m, src, s, s_l, trade);
    let terms = terms(m, s, params, trade);
    let good_gain = AnchorWeights::new(m, s).good_gain(&terms, trade, anchor);
    measure::anchored_limits(&maps, &terms, params, trade, anchor, &good_gain)
        .map(|l| mat(m.inp, l.own))
}

/// The block of each of [`maps`] under the money-anchored rule `anchor` and `params` at the
/// run's gains (`ceteris_econ::block::anchored_blocks`), kappa_b of each good at its cap (ADR
/// 0563): the blocks [`anchored_limits`] scans.
pub fn anchored_blocks(
    m: &Model,
    src: &Sourcing,
    s: &Steady,
    s_l: &[f64],
    params: &EconParams,
    trade: &TradeParams,
    anchor: &PriceAnchor,
) -> Vec<Block> {
    let maps = maps(m, src, s, s_l, trade);
    let terms = terms(m, s, params, trade);
    let good_gain = AnchorWeights::new(m, s).good_gain(&terms, trade, anchor);
    measure::anchored_blocks(&maps, &terms, params, trade, anchor, &good_gain)
}

/// The stock limit K_b of every cell (P, G) under `params` (ADR 0574,
/// `ceteris_econ::block::stock_limits`) at the block limit `price_limit` of the same mode, or
/// under `anchor` the anchored one (ADR 0591).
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
    let maps = maps(m, src, s, s_l, trade);
    let terms = terms(m, s, params, trade);
    let good_gain = anchor.map(|a| AnchorWeights::new(m, s).good_gain(&terms, trade, a));
    let a = anchor.zip(good_gain.as_deref());
    mat(
        m.inp,
        measure::stock_limits(&maps, &terms, params, trade, &price_limit.data, a),
    )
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

    /// ADR 0840: a gain scale multiplies the whole anchored step. With no good or world weight
    /// the anchored block's scale of a_o is the stock-flow block's at gains a_o; with each cell
    /// its good's whole weight the own term is 0 and the scale still moves the good-level term,
    /// each price's step at scale 0.5 half its step at 1.
    #[test]
    fn anchored_scale_multiplies_the_whole_step() {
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
        let step = |scale: f64| {
            let next = anchored(1.0, 0.5).apply(scale, 0.3, 0.0, &state);
            [next[0] - state[0], next[1] - state[1]]
        };
        let (half, whole) = (step(0.5), step(1.0));
        for i in 0..2 {
            assert!(whole[i] != 0.0);
            assert!(
                (half[i] - 0.5 * whole[i]).abs() <= 1e-15 * whole[i].abs(),
                "{i}"
            );
        }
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

    /// The radius screen (#1090) decides as the power measurement does, on the coupled pair and
    /// a single market over scales either side of their edges, and decides a share of them alone.
    #[test]
    fn the_radius_screen_decides_as_the_power_measurement() {
        let limit = 1.0 + TOLERANCE;
        let mut screened = 0;
        for b in [coupled(), market(10.0, 6.0)] {
            for eta in [0.3, 1.0] {
                for k in 1..=60 {
                    let s = k as f64 * 0.05;
                    let power = b.spectral_radius(s, eta) <= limit;
                    assert_eq!(b.stable_at(s, eta), power, "scale {s}, eta {eta}");
                    if b.ritz_at(s, eta, 0.0)
                        .is_some_and(|r| r <= limit - ceteris_econ::block::SCREEN_BELOW)
                    {
                        screened += 1;
                    }
                }
            }
        }
        assert!(screened > 0);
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
                log += libm::log(norm);
            }
            v = w.map(|x| x / norm);
        }
        libm::exp(log / 4000.0)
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
