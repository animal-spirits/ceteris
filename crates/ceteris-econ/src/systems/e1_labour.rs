//! E1 labour: the frictionless wage, input caps on labour targets and the wage rule.

use super::*;
use crate::contract_shares;
use crate::named_goods::{self, FARMED};
use crate::segments::{Cleared, Market, Rule, Wants};
use crate::world::Spare;
use ceteris_trade::market::MARKDOWN_FROM;

/// Relative gap between labour demand and supply above which the clearing wage is taken to
/// have no root (all value-added prices nonpositive, say).
const NO_ROOT: f64 = 1e-9;

/// How often the room for the warehouse may double before a province keeps people without work (RFC 0670).
const WIDENINGS: u32 = 5;

/// The part of their normal employment `base` by which enterprises with room for `room` workers and caps `caps` must go
/// beyond that room for all of `people` to have work: 0 where the room is enough, and what fills the caps where they are not.
/// Its tangent keeps all of `people` in work.
pub(super) fn idle_share<T: Real>(room: &[T], caps: &[T], base: &[f64], people: f64) -> T {
    let hired = |more: f64| -> f64 {
        (room.iter().zip(caps).zip(base))
            .map(|((r, cap), l0)| (r.value() + more * l0).min(cap.value()))
            .sum()
    };
    if hired(0.0) >= people {
        return T::cst(0.0);
    }
    let most = 2.0 * people / base.iter().sum::<f64>().max(f64::MIN_POSITIVE);
    let (mut low, mut high) = (0.0, most);
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if hired(mid) < people {
            low = mid;
        } else {
            high = mid;
        }
    }
    let (mut work, mut slope) = (T::cst(0.0), 0.0);
    for ((&r, &cap), &l0) in room.iter().zip(caps).zip(base) {
        if r.value() + high * l0 < cap.value() {
            work += r;
            slope += l0;
        } else {
            work += cap;
        }
    }
    if high == most || slope == 0.0 {
        return T::cst(high);
    }
    T::cst(high) - (work - T::cst(work.value())) / T::cst(slope)
}

/// The frictionless wage (ADR 0089, 0093): the root of `demand(w) = natural`, `demand` the sum
/// of the uncapped labour targets, so it follows the closed form where one target alone
/// reaches the supply. With no root the search ran to an extreme, and the wage moves at most a
/// doubling or halving from `w0`.
pub(super) fn frictionless_wage<T: Real>(w0: T, natural: T, demand: impl Fn(T) -> T) -> T {
    let w1 = clearing_wage_at(w0.value(), natural, &demand);
    let (v, n) = (w1.value(), natural.value());
    if (demand(w1).value() - n).abs() > NO_ROOT * n {
        // `f64::clamp` with its bounds held at their primal outcome
        let (lo, hi) = (T::cst(0.5) * w0, T::cst(2.0) * w0);
        if v < lo.value() {
            lo
        } else if v > hi.value() {
            hi
        } else {
            w1
        }
    } else {
        w1
    }
}

/// Value-added price `(p_g - sum_k a_kg P_k) / a_VA` of a sector with input coefficients
/// `a[k]` at its own price `p_g` and input price indices `index`. Inputs with a_kg = 0 are
/// left out, so an unreachable good it does not use (infinite index) changes nothing; an
/// unreachable input gives minus infinity, and the enterprise hires no one.
pub fn value_added_price<T: Real>(p_g: T, a: impl Fn(usize) -> f64, index: &[T], a_va: f64) -> T {
    let inputs: T = (0..index.len())
        .filter(|&k| a(k) > 0.0)
        .map(|k| T::cst(a(k)) * index[k])
        .sum();
    (p_g - inputs) / T::cst(a_va)
}

/// Binding weight phi of input `k` in enterprise `e` under the run's S24 setting (ADR 0580):
/// 1 for every input under Leontief (S24 off), else the inputs' weight (ADR 0577).
fn binding<T: Real>(w: &EconWorld<T>, e: usize, k: usize) -> f64 {
    if w.params.critical_inputs {
        w.inputs.phi(e, k)
    } else {
        1.0
    }
}

/// Output at capacity `cap` that enterprise `e`'s traded inputs allow (ADR 0578):
/// min(cap, min_k [cap - phi_k max(cap - M_k / coef_k, 0)]) over the traded inputs k it uses,
/// its own good included, M_k its stock `held(k)`. An input with phi = 1 caps output at
/// M_k / coef_k, Leontief, exactly as before S24; one with phi < 1 cuts output by phi of its
/// shortfall, and with phi = 0 sets no cap. Where nothing is short the result is `cap`.
pub(super) fn traded_output<T: Real, U: Real>(
    w: &EconWorld<T>,
    e: usize,
    cap: U,
    held: impl Fn(usize) -> U,
) -> U {
    let lay = &*w.layout;
    let mut y = cap;
    for k in 0..w.inputs.goods.traded {
        let a = lay.coef[e][k];
        if a > 0.0 {
            let h = held(k) / U::cst(a);
            let phi = binding(w, e, k);
            y = if phi == 1.0 {
                y.min(h)
            } else {
                y.min(cap - U::cst(phi) * (cap - h).max(U::cst(0.0)))
            };
        }
    }
    y
}

/// The output enterprise `e`'s traded inputs allow at E1 (ADR 0266): the least, over the
/// traded inputs k it uses, its own good included, of its stock after T1 over coef_k;
/// infinite where it uses none. Local inputs cap through the same-tick chain run on these caps
/// (`ChainCaps::at`, ADR 0553). Under
/// S24 only inputs with phi = 1 count (ADR 0578): one with phi < 1 leaves output rising
/// (1 - phi) per unit of capacity past its stock, so it caps no labour, and E2 cuts output at
/// it ([`cap_output`]).
pub fn input_output<T: Real>(w: &EconWorld<T>, e: usize) -> T {
    let nt = w.inputs.goods.traded;
    let (lay, account) = (&*w.layout, w.layout.accounts.enterprise[e]);
    let mut y = T::cst(f64::INFINITY);
    for k in 0..nt {
        let a = lay.coef[e][k];
        if a > 0.0 && binding(w, e, k) == 1.0 {
            y = y.min(w.held(account, k) / T::cst(a));
        }
    }
    y
}

/// The traded inputs that set enterprise `e`'s [`input_output`], a bit per good: those whose
/// stock over coef_k is within [`SCARCEST`] (relative) of the least, among those that count
/// there (phi = 1 under S24).
pub fn scarcest_inputs<T: Real>(w: &EconWorld<T>, e: usize) -> u64 {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    assert!(
        nt <= 64,
        "the binding-input set holds at most 64 traded goods"
    );
    let (lay, account) = (&*w.layout, w.layout.accounts.enterprise[e]);
    let y = input_output(w, e).value();
    (0..ng)
        .filter(|&k| k < nt && lay.coef[e][k] > 0.0 && binding(w, e, k) == 1.0)
        .filter(|&k| w.ledger.goods(account, k) / lay.coef[e][k] <= y * (1.0 + SCARCEST))
        .fold(0, |bits, k| bits | 1 << k)
}

/// Province `i`'s same-tick local chain as E1 runs it: at the targets of the wage and on both
/// sides of it, often with the same target for an enterprise at its input cap or for the whole
/// province, whose results the last call then holds.
struct ChainCaps {
    /// The province built from this tick's ledger; its capped outputs are the last call's.
    province: local::Province,
    /// The last call's targets, none before the first.
    labour: Vec<f64>,
    /// The value added of the last call's targets.
    made: Vec<f64>,
    /// The output each enterprise's traded inputs allow at the last call's targets.
    cap: Vec<f64>,
    /// What the last call returned.
    caps: Option<Vec<f64>>,
    /// The local goods that held each enterprise's output back in the last call, a bit per good, where they are shared by
    /// contract (RFC 0667); else empty.
    missing: Vec<u64>,
}

impl ChainCaps {
    fn new<T: Real>(world: &EconWorld<T>, i: usize) -> Self {
        let cap = vec![0.0; world.layout.enterprises(i).len()];
        let critical = world.params.critical_inputs;
        ChainCaps {
            province: local::Province::new(
                &world.inputs,
                &world.layout,
                &world.ledger,
                i,
                &cap,
                critical,
            )
            .keeping(world.kept_for_homes(i)),
            labour: Vec::new(),
            made: vec![0.0; cap.len()],
            cap,
            caps: None,
            missing: Vec::new(),
        }
    }

    /// The labour each enterprise of province `i` can use where the province's same-tick local
    /// chain ([`local::fills`]) is run on the output its labour `targets` give, capped by its
    /// traded inputs as E2 caps it ([`traded_output`]): VA^-1(a_VA Y) of its chain output Y
    /// where the chain cuts that output by more than [`SCARCEST`], infinite where it does not
    /// (RFC 0423). `None` where it cuts no enterprise's output. Read on the values; the cap
    /// holds its tangents at zero. `limit` holds the enterprises' [`input_output`], which is
    /// all that their traded inputs' cap reads under Leontief.
    fn at<T: Real>(
        &mut self,
        world: &EconWorld<T>,
        i: usize,
        limit: &[T],
        targets: &[T],
        va_of: impl Fn(usize, f64) -> f64,
        labour_of: impl Fn(usize, f64) -> f64,
    ) -> Option<&[f64]> {
        let lay = &*world.layout;
        let ents = lay.enterprises(i);
        let first = self.labour.is_empty();
        let mut moved = first;
        self.labour.resize(ents.len(), 0.0);
        for (j, (e, l)) in ents.clone().zip(targets).enumerate() {
            let l = l.value();
            if !first && self.labour[j].to_bits() == l.to_bits() {
                continue;
            }
            moved = true;
            self.labour[j] = l;
            self.made[j] = va_of(e, l);
            let cap = self.made[j] / lay.a_va[e];
            self.cap[j] = if world.params.critical_inputs {
                let account = lay.accounts.enterprise[e];
                traded_output(world, e, cap, |k| world.ledger.goods(account, k))
            } else {
                cap.min(limit[j].value())
            };
        }
        if moved {
            self.province.set_cap(&self.cap);
            let mut y = Vec::new();
            let fills = local::fills(&self.province).fills;
            let shares = if world.contract_shares && fills.iter().any(|&f| f < 1.0) {
                contract_shares::share(&self.province, &local::opening(&world.inputs, lay, i))
            } else {
                None
            };
            self.missing.clear();
            match shares {
                Some(shares) => {
                    let nt = world.inputs.goods.traded;
                    self.missing.extend(shares.missing.iter().map(|m| m << nt));
                    y = shares.outputs;
                }
                None => self.province.outputs(&fills, &mut y),
            }
            let cut = self.cap.iter().zip(&y).any(|(&c, &y)| cap_cuts(c, y));
            self.caps = cut.then(|| {
                ents.zip(y.iter().zip(&self.cap))
                    .map(|(e, (&y, &c))| {
                        if cap_cuts(c, y) {
                            labour_of(e, lay.a_va[e] * y)
                        } else {
                            f64::INFINITY
                        }
                    })
                    .collect()
            });
        }
        self.caps.as_deref()
    }

    /// Whether the last call's targets left every local good with room.
    fn has_room(&self) -> bool {
        self.caps.is_none() && self.province.has_room(NEAR)
    }
}

/// -d(sum of targets) / d ln w in closed form, in workers, where the local chain holds no enterprise back: with its capital given,
/// an enterprise on its own demand curve has the elasticity sigma / (1 - s), s = w L / (p_VA VA) the share of labour, and one held
/// by its inputs or its sales has 0. `target` holds the targets under those caps, `made` their value added, `wanted` the targets
/// at the wage `w` alone. Within [`NEAR`] of its cap an enterprise counts as on its curve, so there this is an upper bound; not
/// finite and positive where the form has no value.
fn slope_with_room(
    sigma: f64,
    w: f64,
    p_va: impl Iterator<Item = f64>,
    wanted: impl Iterator<Item = f64>,
    target: impl Iterator<Item = f64>,
    made: &[f64],
) -> f64 {
    let each = p_va.zip(wanted).zip(target).zip(made);
    each.filter(|&(((p, wanted), l), _)| p > 0.0 && wanted <= l * (1.0 + NEAR))
        .map(|(((p, _), l), va)| {
            let share = w * l / (p * va);
            if share < 1.0 {
                sigma / (1.0 - share) * l
            } else {
                f64::INFINITY
            }
        })
        .sum()
}

/// P343, the part of the gap to the jobs that pay best that a farm closes in a month under `section.slow_farms`: 1 - 0.755^(1/12), from
/// the land under rice in 32 countries, 1992 to 2010, which changes the fastest of four crops (RFC 0702).
pub const FARM_SPEED: f64 = 0.0232;

/// P350, the most of its workers that an enterprise lets go in a month under `section.slow_layoffs`: what left all employers of the United
/// States in March 2020, the most of any month since December 2000 (BLS, JOLTS; RFC 0706).
pub const MOST_LEAVE: f64 = 0.097;

/// Relative distance from a cap within which [`slope_with_room`] counts an enterprise as on its own demand curve, and from a full
/// local chain within which it may hold one back.
const NEAR: f64 = 1e-3;

/// Relative rounding within which a traded input ties for the scarcest (ADR 0266): stocks of
/// the same months of use of every input (the data state before RFC 0513) give ratios that
/// agree only to the last bits.
pub const SCARCEST: f64 = 1e-9;
/// Step in ln w of the central difference for a province's labour-demand slope (E1 wage gain cap).
const GAIN_CAP_SLOPE_STEP: f64 = 1e-6;
/// What [`slope_with_room`] is multiplied by before it settles that the gain cap is slack.
const SLOPE_MARGIN: f64 = 1.25;

/// Whether the input cap cut a labour target (ADR 0266, `Scratch::short`): the target without
/// the cap exceeds the cap by more than [`SCARCEST`], relative. Frictionless, the rationed wage
/// is the marginal value product of the marginal enterprise at its cap, so its target equals
/// its cap up to the rounding of two closed forms; within the margin the target counts as
/// capped by nothing, and its inputs are ordered on output that differs from notional output
/// by at most the margin.
pub fn cap_cuts(target: f64, cap: f64) -> bool {
    target > cap * (1.0 + SCARCEST)
}

/// E1: labour targets L* at the current own price, last tick's input price indices and the
/// current wage (under fixed prices, ADR 0911, the demand-led targets with the wage held),
/// each capped at the labour that produces the output its inputs allow
/// ([`input_output`], ADR 0266), then the wage (wage rule on expected inflation and excess
/// demand against the natural rate u*, or when frictionless the wage at which the capped
/// labour demand is (1 - u*) L^s, ADR 0089), employment toward L* and employed pops. For E3 it
/// keeps, per enterprise, the traded inputs whose cap cut its target (`Scratch::short`) and
/// the employment it would have without the caps (`Scratch::notional`).
pub fn labour<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    w.answer_oil_prices();
    if let Some(s) = &mut w.segments {
        s.read(&w.inputs, &w.people, &w.params.edu_eff);
    }
    let ng = w.inputs.n_goods();
    if let Some(f) = &mut w.forecasts {
        let orders: Vec<f64> = w.markets.demand.iter().map(|d| d.value()).collect();
        f.learn(&orders);
    }
    let world = &*w;
    let (inp, lay, params) = (&*w.inputs, &*w.layout, &w.params);
    let (c_max, gain_share) = (w.trade.c_max_wage, w.trade.gain_share);
    // the wage rule's speeds, the employment speed and sigma_fl, through the seed list (ADR 0474)
    let seed = |name: &str, v: f64| w.seeds.param::<T>(name, v);
    let (kappa_w, delta_w, eta) = (
        seed("econ.kappa_w", params.kappa_w),
        seed("econ.delta_w", params.delta_w),
        seed("econ.eta", params.eta),
    );
    let r = rho(seed("econ.sigma_fl", params.sigma_fl));
    let (price, wage, prev) = (&w.markets.price, &w.wage, &w.employment);
    let smooth = w.markets.smooth;
    let index = &w.price_index;
    // enterprises value their inputs at the buyer price, energy wedge included (ADR 0640)
    let buyer = buyer_index(w);
    let input_index = buyer.as_deref().unwrap_or(index);
    let (drift, kfac) = (&w.scratch.drift, &w.scratch.cap);
    type PerProvince<T> = (
        T,
        Vec<T>,
        bool,
        Vec<T>,
        Vec<u64>,
        Vec<T>,
        Option<Cleared>,
        Vec<Spare<T>>,
    );
    let tech = |e: usize| {
        let (a, l0) = tech(inp, drift, kfac, e);
        (T::cst(a), T::cst(l0))
    };
    // under fixed prices (ADR 0911) the targets follow last tick's demand at each origin market
    let fixed = params.fixed_prices;
    let q_floor = if fixed {
        w.markets.floors()
    } else {
        Vec::new()
    };
    let people = &w.people;
    let (demand, stock, trade) = (&w.markets.demand, &w.markets.inventory, &w.trade);
    // makers stop at a full warehouse where sellers mark down, once a run has its first orders and unless prices clear every
    // market (RFC 0670)
    let stops =
        w.markets.markdowns && !params.clearing_prices && demand.iter().any(|d| d.value() > 0.0);
    let nt = inp.goods.traded;
    // what moves each country's wage floors with its real wage (RFC 0661); 1 with the section off
    let outside = if w.outside_option {
        crate::outside_option::scales(w, input_index, |c| drift[c][0])
    } else {
        vec![1.0; inp.n_countries()]
    };
    let mut slow = vec![false; ng];
    if world.slow_farms {
        for g in named_goods::of(&inp.goods, &FARMED) {
            slow[g] = true;
        }
    }
    let slow = slow.contains(&true).then_some(&slow[..]);
    let kept = world.slow_layoffs && !params.frictionless;
    // what oil fields make goes by their wells, and not by what one more worker would earn (RFC 0712)
    let wells = match &world.oil_market {
        Some(m) => m.answers(inp.n_enterprises()),
        None => vec![None; inp.n_enterprises()],
    };
    let results: Vec<PerProvince<T>> = (0..inp.n_provinces())
        .into_par_iter()
        .map(|i| {
            let c = inp.country_of(i);
            let u_star = inp.countries.u_star[c];
            let supply = people.supply[i];
            let c = |x: f64| T::cst(x);
            let row = i * ng..(i + 1) * ng;
            let p = &price[row.clone()];
            let p_inputs = &input_index[row];
            let ents = lay.enterprises(i);
            let p_va: Vec<T> = ents
                .clone()
                .map(|e| {
                    let g = usize::from(inp.enterprises.good[e]);
                    value_added_price(p[g], |k| lay.coef[e][k], p_inputs, lay.a_va[e])
                })
                .collect();
            let ent = &inp.enterprises;
            let limit: Vec<T> = ents.clone().map(|e| input_output(world, e)).collect();
            let equipped: Vec<T> = ents
                .clone()
                .zip(&limit)
                .map(|(e, &limit)| {
                    let va = c(lay.a_va[e]) * limit;
                    let (a, l0) = tech(e);
                    labour_for_value_added(va, a, c(ent.va0[e]), l0, c(inp.ent_s_l(e)), r)
                })
                .collect();
            let wanted = |e: usize, pv: T, w: T| {
                let (s_l, (a, l0)) = (c(inp.ent_s_l(e)), tech(e));
                if let Some(x) = wells[e] {
                    let va = a * c(ent.va0[e] * libm::exp(x));
                    return labour_for_value_added(va, a, c(ent.va0[e]), l0, s_l, r).min(c(supply));
                }
                labour_target(pv, w, a, c(ent.va0[e]), l0, s_l, r, c(supply))
            };
            let wants = |w: T| -> Vec<T> {
                ents.clone()
                    .zip(&p_va)
                    .map(|(e, &pv)| wanted(e, pv, w))
                    .collect()
            };
            let capped = |wants: &[T]| -> Vec<T> {
                wants
                    .iter()
                    .zip(&equipped)
                    .map(|(&l, &cap)| l.min(cap))
                    .collect()
            };
            let rv = r.value();
            let va_of = |e: usize, l: f64| {
                let (a, l0) = tech(e);
                value_added(a.value(), ent.va0[e], l0.value(), inp.ent_s_l(e), rv, l)
            };
            let labour_of = |e: usize, va: f64| {
                let (a, l0) = tech(e);
                labour_for_value_added(va, a.value(), ent.va0[e], l0.value(), inp.ent_s_l(e), rv)
            };
            // the province's local chain, built once from this tick's ledger (#1092)
            let chain = RefCell::new(ChainCaps::new(world, i));
            // the targets, each capped too at what the province's local chain lets it use at
            // the output they give (RFC 0423)
            let chained = |t: Vec<T>| -> Vec<T> {
                match chain
                    .borrow_mut()
                    .at(world, i, &limit, &t, va_of, labour_of)
                {
                    None => t,
                    Some(lc) => t.iter().zip(lc).map(|(t, &l)| t.min(c(l))).collect(),
                }
            };
            // the targets with those of farms so near to last month's jobs that the speed eta moves them by FARM_SPEED (RFC 0702), and
            // no enterprise's so low that eta takes more than MOST_LEAVE of its jobs (RFC 0706)
            let paced = |t: Vec<T>| -> Vec<T> {
                if slow.is_none() && !kept {
                    return t;
                }
                (t.into_iter().zip(ents.clone()))
                    .map(|(t, e)| {
                        if slow.is_some_and(|s| s[usize::from(ent.good[e])]) {
                            prev[e] + c(FARM_SPEED) / eta * (t - prev[e])
                        } else if kept {
                            t.max(prev[e] * (c(1.0) - c(MOST_LEAVE) / eta))
                        } else {
                            t
                        }
                    })
                    .collect()
            };
            let w0 = wage[i];
            // the floor z w0 P / P0 at the province's consumer prices, grown with its A
            // multiplier as the reference grows it with productivity (ADRs 0566 to 0568):
            // below it labour is not supplied, so the province takes unemployment above u*;
            // at the buyer price, which holds the base fuel wedge as P0 does (ADR 1002)
            let floor = {
                let a = &lay.index_weights[i * ng..(i + 1) * ng];
                let (num, den) = a
                    .iter()
                    .zip(p_inputs)
                    .filter(|(_, p)| p.is_finite())
                    .fold((c(0.0), 0.0), |(n, d), (&a, &p)| (n + c(a) * p, d + a));
                let c_i = inp.country_of(i);
                c(lay.wage_floor[i] * drift[c_i][0] * outside[c_i]) * num / c(den)
            };
            let floored = |w: T| if w.value() < floor.value() { floor } else { w };
            // the labour each enterprise's production needs at its current capital and input
            // coefficients for its share, by base output A VA0 / a_VA, of its origin market's
            // Q*: D (1 - kappa2_cell (S - S*) / S*_eff), S* = coverage D, where the price rule
            // has a stock term, else D; at most the province's labour supply (ADR 0911). An
            // enterprise with no base output has no share and needs no labour; a market with
            // no demand and a floor of 0 has a Q* of 0, not 0 / 0
            let for_output = |needed: &dyn Fn(usize, usize) -> T| -> Vec<T> {
                let base = |e: usize| tech(e).0 * c(ent.va0[e] / lay.a_va[e]);
                ents.clone()
                    .map(|e| {
                        if base(e).value() == 0.0 {
                            return c(0.0);
                        }
                        let g = usize::from(ent.good[e]);
                        let q_star = needed(i * ng + g, g);
                        let total: T = ents
                            .clone()
                            .filter(|&k| usize::from(ent.good[k]) == g)
                            .map(base)
                            .sum();
                        let y = q_star * base(e) / total;
                        let (a, l0) = tech(e);
                        let s_l = c(inp.ent_s_l(e));
                        let l = labour_for_value_added(
                            c(lay.a_va[e]) * y,
                            a,
                            c(ent.va0[e]),
                            l0,
                            s_l,
                            r,
                        );
                        l.min(c(supply))
                    })
                    .collect()
            };
            let stocked = |g: usize| g < nt && trade.coverage[g] > 0.0 && !trade.stores(g);
            let demand_led = || {
                for_output(&|cell, g| {
                    let d = demand[cell];
                    if !stocked(g) {
                        return d;
                    }
                    let target = c(trade.coverage[g]) * d;
                    let scale = target.max(c(q_floor[g]));
                    if scale.value() == 0.0 {
                        return c(0.0);
                    }
                    let gap = (stock[cell] - target) / scale;
                    (d * (c(1.0) - c(lay.inventory_gain[cell]) * gap)).max(c(0.0))
                })
            };
            // the labour for what each enterprise expects to sell and to add to its market's stock (RFC 0621); where the
            // wage clears the labour market it binds in local goods alone, which no stock can hold (RFC 0652)
            let expected: Option<Vec<T>> = world.forecasts.as_ref().map(|f| {
                let labour = for_output(&|cell, g| {
                    let coverage = if stocked(g) { trade.coverage[g] } else { 0.0 };
                    c(f.output(cell, coverage, stock[cell].value()))
                });
                (labour.into_iter().zip(ents.clone()))
                    .map(|(l, e)| {
                        let holds_back = params.frictionless && usize::from(ent.good[e]) < nt;
                        if holds_back || wells[e].is_some() {
                            c(f64::INFINITY)
                        } else {
                            l
                        }
                    })
                    .collect()
            });
            // and for the month's orders and the stock from which sellers mark down
            let room = stops.then(|| {
                for_output(&|cell, g| {
                    if !stocked(g) {
                        return c(f64::INFINITY);
                    }
                    let most = c(1.0 + MARKDOWN_FROM * trade.coverage[g]) * demand[cell];
                    (most - stock[cell]).max(c(0.0))
                })
            });
            // where everyone has work, those whom nobody else in the province can use go on for the warehouse, with room for
            // `people` workers in all
            let natural = (1.0 - u_star) * supply;
            let room_for = |people: f64| {
                let mut room = room.clone()?;
                if params.frictionless {
                    let caps: Vec<T> = (0..room.len())
                        .map(|j| {
                            if p_va[j].value() > 0.0 {
                                let sells = expected.as_ref().map_or(c(f64::INFINITY), |x| x[j]);
                                equipped[j].min(sells)
                            } else {
                                c(0.0)
                            }
                        })
                        .collect();
                    let base = &ent.l0[ents.clone()];
                    let more = idle_share(&room, &caps, base, people);
                    for (x, l0) in room.iter_mut().zip(base) {
                        *x += more * c(*l0);
                    }
                }
                Some(room)
            };
            let sellable_by = |people: f64| -> Option<Vec<T>> {
                match (&expected, room_for(people)) {
                    (Some(a), Some(b)) => Some(a.iter().zip(b).map(|(&a, b)| a.min(b)).collect()),
                    (a, b) => a.clone().or(b),
                }
            };
            let mut sellable = sellable_by(natural);
            let sold = |most: &Option<Vec<T>>, t: Vec<T>| -> Vec<T> {
                match most {
                    None => t,
                    Some(most) => t.into_iter().zip(most).map(|(l, &m)| l.min(m)).collect(),
                }
            };
            let shortage = |free: &[T]| -> Vec<u64> {
                ents.clone()
                    .zip(free.iter().zip(&equipped))
                    .map(|(e, (&f, &cap))| {
                        if cap_cuts(f.value(), cap.value()) {
                            scarcest_inputs(world, e)
                        } else {
                            0
                        }
                    })
                    .collect()
            };
            // the local goods each enterprise is short of at the targets `free`, and its employment if it had them (RFC 0667)
            let unserved = |free: &[T], short: &mut [u64]| -> Vec<T> {
                if !world.contract_shares {
                    return Vec::new();
                }
                let t = capped(free);
                let mut chain = chain.borrow_mut();
                chain.at(world, i, &limit, &t, va_of, labour_of);
                for (s, m) in short.iter_mut().zip(&chain.missing) {
                    *s |= m;
                }
                let mut n = vec![c(0.0); t.len()];
                allocate(&t, &prev[ents.clone()], eta, c(supply), &mut n);
                n
            };
            // what labour `able`, that of enterprises which could sell it all, makes of the output of `l`
            let spare = |able: &[T], l: &[T]| -> Vec<Spare<T>> {
                (ents.clone().zip(able.iter().zip(l)))
                    .map(|(e, (&able, &l))| {
                        let (a, l0) = tech(e);
                        let s_l = c(inp.ent_s_l(e));
                        let of = |l: T| value_added(a, c(ent.va0[e]), l0, s_l, r, l);
                        let made = of(l);
                        let able = if able == l { made } else { of(able) };
                        if made.value() > able.value() * 1e-9 {
                            Spare::Times((able / made).max(c(1.0)))
                        } else {
                            Spare::Units(able / c(lay.a_va[e]))
                        }
                    })
                    .collect()
            };
            // segments by skill and sector (RFC 0584): the targets above, each enterprise at its
            // own cost of labour; a world with them has no tangents to carry
            if let Some(segments) = &world.segments {
                let market = Market {
                    province: i,
                    enterprises: ents.clone(),
                    good: &ent.good,
                    wage: w0.value(),
                    floor: floor.value(),
                    u_star,
                    expected_inflation: world.expected_inflation_at(i).value() + world.pay_asked(i),
                    kappa_w: params.kappa_w,
                    delta_w: params.delta_w,
                    trend: world.price_trend_at(i),
                    c_max,
                    smooth,
                    gain_share,
                    eta: params.eta,
                    slow,
                    slow_layoffs: kept,
                    rule: if fixed {
                        Rule::Held
                    } else if params.frictionless {
                        Rule::Clearing
                    } else {
                        Rule::Sticky
                    },
                };
                let led: Vec<T> = if fixed { demand_led() } else { Vec::new() };
                let values = |v: &[T]| v.iter().map(|x| x.value()).collect::<Vec<f64>>();
                let lifted = |v: &[f64]| v.iter().map(|&x| c(x)).collect::<Vec<T>>();
                let clear = |most: Option<&Vec<T>>| {
                    segments.clear(
                        &market,
                        &Wants {
                            at: &|e, w| {
                                let j = e - ents.start;
                                if fixed {
                                    led[j].value()
                                } else {
                                    let most = most.map_or(f64::INFINITY, |m| m[j].value());
                                    wanted(e, p_va[j], c(w)).value().min(most)
                                }
                            },
                            caps: &values(&equipped),
                            chained: &|l| values(&chained(lifted(&l))),
                        },
                    )
                };
                let cleared = clear(sellable.as_ref());
                let spare = match &sellable {
                    Some(_) => spare(&lifted(&clear(None).labour), &lifted(&cleared.labour)),
                    None => Vec::new(),
                };
                let free = lifted(&cleared.free);
                let mut short = shortage(&free);
                let served = unserved(&free, &mut short);
                return (
                    c(cleared.wage),
                    lifted(&cleared.labour),
                    cleared.clipped,
                    lifted(&cleared.notional),
                    short,
                    served,
                    Some(cleared),
                    spare,
                );
            }
            // what enterprises want at last month's wage, where the wage is sticky
            let posted = (!fixed && !params.frictionless).then(|| wants(w0));
            // the wage, the targets, whether the wage step was clipped, and the targets without
            // the caps at the wage they were set at
            let (w1, t, clipped, free) = if fixed {
                // no wage moves; the targets are capped by the input caps (ADRs 0266, 0578)
                // and by the province's local chain (ADR 0266 as RFC 0423 amends it)
                let free = demand_led();
                (w0, chained(capped(&free)), false, free)
            } else if params.frictionless {
                let clear = |sellable: &Option<Vec<T>>| {
                    // what its inputs equip and what it can sell cap an enterprise alike
                    let most = sold(sellable, equipped.clone());
                    let free = |e: usize, pv: T, w: T| {
                        let (s_l, (a, l0)) = (c(inp.ent_s_l(e)), tech(e));
                        labour_target_uncapped(pv, w, a, c(ent.va0[e]), l0, s_l, r)
                    };
                    let hiring = || {
                        ents.clone()
                            .zip(p_va.iter().zip(&most))
                            .filter(|&(_, (&pv, &cap))| pv.value() > 0.0 && cap.value() > 0.0)
                    };
                    let demand = |w: T| -> T {
                        ents.clone().zip(&p_va).map(|(e, &pv)| free(e, pv, w)).sum()
                    };
                    let w1 = frictionless_wage(w0, c(natural), demand);
                    // Where no cap binds at the wage that clears without them, it clears with
                    // them: the search on the capped demand would find it too, but by another path
                    // and so to other bits. Else the wage clears on the capped targets.
                    let unbound =
                        ents.clone()
                            .zip(p_va.iter().zip(&most))
                            .all(|(e, (&pv, &cap))| {
                                pv.value() <= 0.0 || free(e, pv, w1).value() < cap.value()
                            });
                    let w1 = if unbound {
                        w1
                    } else {
                        let demand = |w: T| -> T {
                            ents.clone()
                                .zip(p_va.iter().zip(&most))
                                .map(|(e, (&pv, &cap))| free(e, pv, w).min(cap))
                                .sum()
                        };
                        let w1 = frictionless_wage(w0, c(natural), demand);
                        // Rationed: every enterprise that would hire is at its cap, so demand
                        // is flat around w1 and every wage up to the lowest marginal value product
                        // at the caps clears; the last wage is kept where it does, else the
                        // highest that does is taken (ADR 0266).
                        let interior = hiring().any(|(e, (&pv, &cap))| {
                            cap.value() == f64::INFINITY || free(e, pv, w1).value() < cap.value()
                        });
                        let top = hiring()
                            .map(|(e, (&pv, &cap))| {
                                let (a, l0) = tech(e);
                                let s_l = c(inp.ent_s_l(e));
                                pv * marginal_value_added(a, c(ent.va0[e]), l0, s_l, r, cap)
                            })
                            .reduce(T::min);
                        match top {
                            Some(top) if !interior => top.min(w0),
                            _ => w1,
                        }
                    };
                    // Where the local chain cuts no enterprise's output at the targets of w1, w1
                    // stands, bit for bit. Else the wage clears on the targets the chain allows at
                    // each wage: a producer of a local input that would hire at w supplies it, so an
                    // enterprise short of it hires only what it equips (RFC 0423).
                    let at = |w: T| -> Vec<T> {
                        ents.clone()
                            .zip(p_va.iter().zip(&most))
                            .map(|(e, (&pv, &cap))| free(e, pv, w).min(cap))
                            .collect()
                    };
                    let w1 = if chain
                        .borrow_mut()
                        .at(world, i, &limit, &at(w1), va_of, labour_of)
                        .is_none()
                    {
                        w1
                    } else {
                        let w2 =
                            frictionless_wage(w0, c(natural), |w: T| T::fixed_sum(&chained(at(w))));
                        let caps: Vec<T> = chained(at(w2))
                            .into_iter()
                            .zip(ents.clone().zip(&p_va))
                            .map(|(l, (e, &pv))| {
                                let free = free(e, pv, w2);
                                if l.value() < free.value() {
                                    l
                                } else {
                                    c(f64::INFINITY)
                                }
                            })
                            .collect();
                        let hiring = ents
                            .clone()
                            .zip(p_va.iter().zip(&caps))
                            .filter(|&(_, (&pv, &cap))| pv.value() > 0.0 && cap.value() > 0.0);
                        let interior = hiring
                            .clone()
                            .any(|(_, (_, &cap))| cap.value() == f64::INFINITY);
                        let top = hiring
                            .map(|(e, (&pv, &cap))| {
                                let (a, l0) = tech(e);
                                let s_l = c(inp.ent_s_l(e));
                                pv * marginal_value_added(a, c(ent.va0[e]), l0, s_l, r, cap)
                            })
                            .reduce(T::min);
                        match top {
                            Some(top) if !interior => top.min(w0),
                            // no enterprise can hire at any wage: nothing clears, the last wage is
                            // kept (RFC 0423)
                            None => w0,
                            _ => w2,
                        }
                    };
                    let w1 = floored(w1);
                    let free = sold(sellable, wants(w1));
                    (w1, chained(capped(&free)), false, free)
                };
                let mut cleared = clear(&sellable);
                // inputs from the province can keep the makers with room short, so the room for the warehouse widens until
                // everyone has work (RFC 0670)
                for k in 1..=WIDENINGS {
                    let work = T::fixed_sum(&cleared.1).value();
                    if !stops || work >= natural * (1.0 - NO_ROOT) {
                        break;
                    }
                    let wider = sellable_by(natural * f64::from(1u32 << k));
                    let next = clear(&wider);
                    if T::fixed_sum(&next.1).value() > work {
                        (cleared, sellable) = (next, wider);
                    }
                }
                cleared
            } else {
                let posted = posted.as_deref().unwrap_or_default();
                let free = sold(&sellable, posted.to_vec());
                let targets = capped(&free);
                let t = chained(targets.clone());
                let excess = (T::fixed_sum(&t) - c(supply)) / c(supply);
                // wage gain cap (econ SPEC, Wage rule): at most the share P03d of the
                // province's limit 2 / Lambda_i, Lambda_i = -dx_i / d ln w of the targets,
                // held at its primal
                let binds = |slope: f64| params.kappa_w * slope > 2.0 * gain_share;
                let slope = || {
                    let at = |h: f64| {
                        let wants = wants(w0 * c(h).exp());
                        T::fixed_sum(&chained(capped(&sold(&sellable, wants)))).value()
                    };
                    (at(-GAIN_CAP_SLOPE_STEP) - at(GAIN_CAP_SLOPE_STEP))
                        / (2.0 * GAIN_CAP_SLOPE_STEP * supply)
                };
                // the difference takes two more runs of the local chain, and is only asked for where the closed form does not
                // show that the cap is far from binding
                let near = slope_with_room(
                    params.sigma_fl,
                    w0.value(),
                    p_va.iter().map(|p| p.value()),
                    posted.iter().map(|l| l.value()),
                    targets.iter().map(|l| l.value()),
                    &chain.borrow().made,
                ) / supply;
                let slack = !binds(near * SLOPE_MARGIN) && chain.borrow().has_room();
                debug_assert!(!slack || !binds(slope()), "{near} is below the slope");
                let kappa_w = if slack {
                    kappa_w
                } else {
                    match slope() {
                        slope if binds(slope) => c(2.0 * gain_share / slope),
                        _ => kappa_w,
                    }
                };
                let clipped = (kappa_w.value() * (excess.value() + u_star)).abs() > c_max;
                // the floor bounds the step after the clip and the rigidity, a rise to it
                // unclipped (RFC 0429)
                let w1 = floored(wage_step_at(
                    w0,
                    excess,
                    c(u_star),
                    world.expected_inflation_at(i) + c(world.pay_asked(i)),
                    kappa_w,
                    delta_w,
                    c_max,
                    smooth,
                    world.price_trend_at(i),
                ));
                (w1, t, clipped, free)
            };
            let (t, free) = (paced(t), paced(free));
            let mut l = vec![c(0.0); t.len()];
            allocate(&t, &prev[ents.clone()], eta, c(supply), &mut l);
            let mut short = shortage(&free);
            let served = unserved(&free, &mut short);
            let notional = if short.iter().any(|&s| s != 0) {
                let mut n = vec![c(0.0); t.len()];
                allocate(&free, &prev[ents.clone()], eta, c(supply), &mut n);
                n
            } else {
                l.clone()
            };
            let spare = if sellable.is_some() {
                let mut able = vec![c(0.0); l.len()];
                let wants =
                    posted.unwrap_or_else(|| wants(if params.frictionless { w1 } else { w0 }));
                let t = paced(chained(capped(&wants)));
                allocate(&t, &prev[lay.enterprises(i)], eta, c(supply), &mut able);
                spare(&able, &l)
            } else {
                Vec::new()
            };
            (w1, l, clipped, notional, short, served, None, spare)
        })
        .collect();
    w.scratch.spare.clear();
    if w.forecasts.is_some() || w.markets.markdowns {
        w.scratch
            .spare
            .resize(ng * w.inputs.n_provinces(), Spare::Times(T::cst(1.0)));
    }
    if w.contract_shares {
        w.scratch
            .served
            .resize(w.inputs.n_enterprises(), T::cst(0.0));
    }
    for (i, (w1, l, clipped, notional, short, served, cleared, spare)) in
        results.into_iter().enumerate()
    {
        if !served.is_empty() {
            w.scratch.served[lay.enterprises(i)].copy_from_slice(&served);
        }
        w.scratch.notional[lay.enterprises(i)].copy_from_slice(&notional);
        w.scratch.short[lay.enterprises(i)].copy_from_slice(&short);
        w.wage[i] = w1;
        for (e, &spare) in lay.enterprises(i).zip(&spare) {
            w.scratch.spare[i * ng + usize::from(w.inputs.enterprises.good[e])] = spare;
        }
        w.wage_clip_ticks[i] += u32::from(clipped);
        w.employment[lay.enterprises(i)].copy_from_slice(&l);
        let employed = T::fixed_sum(&l) / T::cst(w.people.supply[i]);
        let by_skill = w
            .segments
            .as_mut()
            .zip(cleared)
            .map(|(s, c)| s.put(i, lay.enterprises(i), &c));
        for k in lay.pops(i) {
            let employed = match (&w.segments, by_skill) {
                (Some(s), Some(rate)) => T::cst(rate[s.skill_of(w.inputs.pops.edu[k])]),
                _ => employed,
            };
            w.employed[k] = T::cst(w.people.labour_force[k]) * employed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{labour_target, slope_with_room};
    use crate::production::{rho, value_added};

    /// The closed form is the central difference of the capped targets, for makers on their own curve, one at its cap and one
    /// that sells below its cost.
    #[test]
    fn the_slope_with_room_is_the_slope_of_the_targets() {
        let (a, l0, w, supply) = (1.3, 2.0, 0.9, 50.0);
        let p = [1.0, 1.4, 1.2, -0.1];
        let s_l = [0.6, 0.35, 0.7, 0.5];
        let cap = [f64::INFINITY, f64::INFINITY, 1.0, f64::INFINITY];
        for sigma in [0.5, 0.8, 1.0, 1.3] {
            let r = rho(sigma);
            let wants = |w: f64| -> Vec<f64> {
                (0..4)
                    .map(|j| labour_target(p[j], w, a, 3.0, l0, s_l[j], r, supply))
                    .collect()
            };
            let capped =
                |v: &[f64]| -> Vec<f64> { v.iter().zip(cap).map(|(l, c)| l.min(c)).collect() };
            let total = |h: f64| capped(&wants(w * libm::exp(h))).iter().sum::<f64>();
            let (wanted, target) = (wants(w), capped(&wants(w)));
            assert!(
                wanted[2] > 1.1 && wanted[..2].iter().all(|&l| l > 0.0 && l < supply),
                "{wanted:?}"
            );
            let made: Vec<f64> = (0..4)
                .map(|j| value_added(a, 3.0, l0, s_l[j], r, target[j]))
                .collect();
            let near = slope_with_room(
                sigma,
                w,
                p.into_iter(),
                wanted.iter().copied(),
                target.iter().copied(),
                &made,
            );
            let slope = (total(-1e-5) - total(1e-5)) / 2e-5;
            assert!(
                (near / slope - 1.0).abs() < 1e-7,
                "sigma {sigma}: {near} {slope}"
            );
        }
    }
}
