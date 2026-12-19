//! The P2 tick pipeline (`specs/econ/SPEC.md`, System order; `specs/trade/SPEC.md`, System
//! order): T1 deliver, E1 labour, E2 produce, E3 demand, T2 source, T3 clear, T2b dispatch,
//! T4 reprice, E4 distribute, E5 assert.
//!
//! Per-entity computations that are heavy (labour targets, the clearing wage, production)
//! run with rayon into fixed slots; every ledger operation is applied afterwards, serially,
//! in province, enterprise or pop ID order, so results do not depend on the thread count.
//!
//! The ledger is the authority on quantities held. Where an account is emptied by computed
//! amounts (transit at T1, markets at T3 and T2b), the largest recipient takes the exact
//! remaining balance less what must stay, so floating-point residue never leaves a negative
//! holding.
//!
//! Buyers of traded goods are pops and enterprises, numbered in the pipeline as pops
//! `0..n_pops`, then enterprises. Within a destination province and buyer class, each buyer
//! receives and pays its share of the class's spending on the good: every buyer of a class
//! faces the same delivered prices, so its orders split over origins like the class total.

use std::cell::RefCell;

use rayon::prelude::*;

use crate::world::Post;
use ceteris_core::entity::EntityId;
use ceteris_core::event::Event;
use ceteris_core::invariant::overflow;
use ceteris_core::ledger::{AccountId, Entry, Flow, GoodColumn, Ledger};
use ceteris_core::real::{BalanceTangents, GoodsTangents, Real};
use ceteris_core::reduce::fixed_sum;
use ceteris_core::rng::Seed;
use ceteris_core::schedule::{Cadence, Ctx, Schedule, SystemDef, SystemId};
use ceteris_core::sim::State;
use ceteris_core::timing::{self, NONE};
use ceteris_run::{ReplayError, check_table_read};
use ceteris_trade::pipeline::Push;
use ceteris_trade::source::{HOUSEHOLD, INTERMEDIATE};
use ceteris_trade::{Kernel, Sourced, dispatch as dispatch_good, source_weighted};

use crate::demand::PiglAt;
use crate::inputs::{EconInputs, TRANSFER_YEARS};
use crate::labour::{allocate, clearing_wage_at, wage_step_at};
use crate::local;
use crate::params::{EconParams, Transfers};
use crate::production::{
    labour_for_value_added, labour_target, labour_target_uncapped, marginal_value_added, rho,
    value_added,
};
use crate::world::{
    Accounts, Buyer, DIVIDEND, EconWorld, FOREIGN_DIVIDEND, GOV_INTEREST, GOV_TRANSFER, Layout,
    LocalClear, ONE_OFF, Order, PURCHASE, Payments, REBATE, SALE, SPEND_BLOCK, TARIFF, TAX, TRADE,
    TRANSFER, WAGE, WRITE_OFF, adjust_stock, to_minor, to_numeraire, to_numeraire_wide,
};

/// P149 months of use an enterprise keeps in stock beyond replacement and transit (owner
/// decision, 2026-10-24; a constant, outside the static digest: calibration stage 5 uses it).
pub const COVER: f64 = 1.0;

/// P192 the value of non-employment as a share of the base wage, the frictionless wage's floor
/// at base consumer prices (ADR 0567, RFC 0428 D4; a constant, outside the static digest, as in
/// `ceteris_reference::io::NON_EMPLOYMENT_VALUE`).
pub const NON_EMPLOYMENT_VALUE: f64 = 0.47;

/// The seed of a run that names none: a lone run from the CLI or a test. An ensemble member and a
/// workbench branch run on their own seed (RFC 0517); the P2 tick draws nothing, so the seed
/// changes a state only through the regime hazards.
pub const SEED: Seed = Seed(42);

/// Relative gap between labour demand and supply above which the clearing wage is taken to
/// have no root (all value-added prices nonpositive, say).
const NO_ROOT: f64 = 1e-9;

/// The frictionless wage (ADR 0089, 0093): the root of `demand(w) = natural`, `demand` the sum
/// of the uncapped labour targets, so it follows the closed form where one target alone
/// reaches the supply. With no root the search ran to an extreme, and the wage moves at most a
/// doubling or halving from `w0`.
fn frictionless_wage<T: Real>(w0: T, natural: T, demand: impl Fn(T) -> T) -> T {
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

pub fn schedule() -> Schedule<EconWorld> {
    let def = |id, name, run| SystemDef {
        id: SystemId(id),
        name,
        cadence: Cadence::Monthly,
        run,
    };
    let at = |id, name, cadence, run| SystemDef {
        id: SystemId(id),
        name,
        cadence,
        run,
    };
    Schedule::new(vec![
        def(201, "deliver", |w, ctx| {
            w.advance_kernel();
            drift(w, ctx.tick);
            deliver(w)
        }),
        def(202, "labour", |w, ctx| {
            labour(w);
            crate::channels::after_labour(w, ctx.tick)
        }),
        def(203, "produce", |w, _| produce(w)),
        def(204, "demand", |w, _| demand(w)),
        def(205, "source", |w, _| source(w)),
        def(206, "clear", |w, _| clear(w)),
        def(207, "dispatch", |w, _| {
            dispatch(w);
            pay_sales(w)
        }),
        def(208, "reprice", |w, ctx| {
            reprice(w);
            crate::channels::after_reprice(w, ctx.tick)
        }),
        def(209, "distribute", |w, ctx| distribute(w, ctx.tick)),
        at(223, "ageing", Cadence::Annual { month: 0 }, |w, _| {
            ageing(w)
        }),
        def(220, "demography", |w, _| demography(w)),
        def(225, "wage_grid", |w, _| wage_grid(w)),
        def(227, "migration", |w, ctx| migration(w, ctx.tick)),
        def(229, "settlement", |w, _| settlement(w)),
        def(230, "monetary", monetary),
        def(231, "fx", |w, _| crate::fx::step(w)),
        def(232, "fiscal", |w, _| fiscal(w)),
        def(233, "energy_policy", |w, _| energy_policy(w)),
        def(234, "investment", |w, _| investment(w)),
        at(243, "investment_order", Cadence::Quarterly, |w, _| {
            investment_order(w)
        }),
        def(210, "assert", |w, ctx| assert_invariants(w, ctx.tick)),
    ])
}

/// Systems 201 to 209 of tick `tick` in a gradient run (ADR 0475): the release schedule's E0 to
/// E4 in its order, T4 by [`reprice_rule`] (the price anchor is off in a lifted world). The
/// mechanisms [`EconWorld::lift`] refuses are off, so their systems do nothing, and system 210
/// only checks; a release world run through this equals the schedule bit for bit.
pub fn gradient_tick<T: Real + Send + Sync + 'static>(w: &mut EconWorld<T>, tick: u32) {
    // the f64 world's `State::begin_tick`
    w.ledger.track(&[
        crate::world::WAGE,
        crate::world::DIVIDEND,
        crate::world::REBATE,
    ]);
    w.ledger.begin_tick();
    w.clear_income();
    w.scratch.flows.advance();
    w.advance_kernel();
    drift(w, tick);
    deliver(w);
    labour(w);
    crate::channels::after_labour(w, tick);
    produce(w);
    demand(w);
    source(w);
    clear(w);
    dispatch(w);
    pay_sales(w);
    reprice_rule(w);
    crate::channels::after_reprice(w, tick);
    distribute(w, tick);
}

/// Each country's multipliers of A and L0 at `tick` from the initial drift (ADR 0103, S23 and
/// P153): with fade(t) = 1 - 2^(-t / h), t = tick / 12 years, ln alpha = g_A h / ln 2 fade(t)
/// (TFP growing at g_A 2^(-t / h)) and ln phi = f fade(t) (the fixed factor F closing its log gap
/// f at half-life h). F enters VA as F / F0 = phi, and by homogeneity VA(A, F, L) =
/// VA(A phi, F0, L / phi): the multipliers are [alpha phi, phi]. Ones at tick 0, under S23 off
/// and for inputs without drifts.
pub fn drift_factors(inp: &EconInputs, params: &EconParams, tick: u32) -> Vec<[f64; 2]> {
    let c = &inp.countries;
    let n = inp.n_countries();
    if !params.drift || !inp.has_drift() {
        return vec![[1.0; 2]; n];
    }
    let h = params.drift_half_life;
    let fade = 1.0 - libm::exp2(-f64::from(tick) / 12.0 / h);
    (0..n)
        .map(|k| {
            let ln_phi = c.drift_f[k] * fade;
            let ln_alpha = c.drift_a[k] * h / std::f64::consts::LN_2 * fade;
            [libm::exp(ln_alpha + ln_phi), libm::exp(ln_phi)]
        })
        .collect()
}

/// E0: this tick's drift multipliers into `Scratch::drift`.
pub fn drift<T: Real>(w: &mut EconWorld<T>, tick: u32) {
    w.scratch.drift = drift_factors(&w.inputs, &w.params, tick);
    w.scratch.cap = match &w.capital {
        Some(c) => (0..w.inputs.n_enterprises())
            .map(|e| c.factor(e, w.inputs.ent_s_l(e)))
            .collect(),
        None => Vec::new(),
    };
}

/// Enterprise `e`'s A and L0 under this tick's drift multipliers; `cap` is its capital factor
/// (empty with capital off, ADR 0204 link).
fn tech(inp: &EconInputs, drift: &[[f64; 2]], cap: &[f64], e: usize) -> (f64, f64) {
    let [a, l0] = drift[inp.country_of(inp.enterprises.province[e] as usize)];
    let k = cap.get(e).copied().unwrap_or(1.0);
    (inp.enterprises.a[e] * a * k, inp.enterprises.l0[e] * l0)
}

fn pay(ledger: &mut Ledger, flow: Flow, from: AccountId, to: AccountId, amount: i64) {
    if amount != 0 {
        ledger.transfer(flow, from, to, amount);
    }
}

/// [`pay`] through the financiers where the accounts' currencies differ (RFC 0366); returns
/// what `to` received.
fn pay_across(
    ledger: &mut Ledger,
    cur: Option<&crate::currency::Currencies>,
    flow: Flow,
    from: AccountId,
    to: AccountId,
    amount: i64,
) -> i64 {
    match cur {
        Some(c) => c.cross(ledger, flow, from, to, amount),
        None => {
            pay(ledger, flow, from, to, amount);
            amount
        }
    }
}

/// Splits `total` minor units in proportion to `weights`, rounding the cumulative shares
/// half to even, so the parts add up to `total` exactly. Without a positive weight the last
/// part takes everything. The total may be a wide (`i128`) balance; each part is one payment
/// and must fit `i64`.
fn split(
    total: impl Into<i128>,
    weights: impl ExactSizeIterator<Item = f64> + Clone,
    out: &mut Vec<i64>,
) {
    let total: i128 = total.into();
    out.clear();
    let n = weights.len();
    let sum: f64 = weights.clone().sum();
    let (mut cum, mut paid) = (0.0, 0i128);
    for (j, w) in weights.enumerate() {
        // Cumulative rounding: each `upto` is monotone in `cum`, so with weights >= 0 every part
        // is >= 0 and the parts sum to `total` exactly, at any size (#1451).
        assert!(w >= 0.0, "split: weight {w} is not a non-negative number");
        cum += w;
        let upto = if j + 1 == n {
            total
        } else if sum > 0.0 {
            // Above 2^53 `total as f64` can round past `total`; the clamp keeps each part's
            // sign that of `total` and changes nothing below 2^53.
            let upto = (total as f64 * (cum / sum)).round_ties_even() as i128;
            if total >= 0 {
                upto.min(total)
            } else {
                upto.max(total)
            }
        } else {
            0
        };
        out.push(
            i64::try_from(upto - paid)
                .unwrap_or_else(|_| overflow("ledger overflow: a payment beyond i64".into())),
        );
        paid = upto;
    }
}

/// Index of the first largest positive value, if any.
fn largest(values: impl Iterator<Item = f64>) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (j, v) in values.enumerate() {
        if v > 0.0 && best.is_none_or(|(_, b)| v > b) {
            best = Some((j, v));
        }
    }
    best.map(|(j, _)| j)
}

/// T1: goods due this tick move from the transit accounts to their buyers: pops consume
/// them on arrival, enterprises add them to their input stocks.
pub fn deliver<T: Real + Send + Sync + 'static>(w: &mut EconWorld<T>) {
    w.start_refresh();
    let lay = &*w.layout;
    let acc = &lay.accounts;
    let n_buyers = w.pipeline.n_buyers();
    let n_pops = acc.pop.len();
    w.scratch.due.copy_from_slice(w.pipeline.pop_due());
    let in_flight = w.pipeline.in_flight_all();
    let due = &w.scratch.due;
    let account = |b: usize| {
        if b < n_pops {
            acc.pop[b]
        } else {
            acc.enterprise[b - n_pops]
        }
    };
    let n_traded = acc.transit.len();
    let goods_t = w.goods_t.as_ref();
    let zero = T::cst(0.0);
    // each traded good on its own ledger column, in parallel: its deliveries in buyer order,
    // then its largest, as one good after another; the tangent postings of each good are
    // applied after every good in good order (ADR 0479)
    {
        let _span = timing::span("deliver.take", NONE);
        w.ledger.take_columns(0..n_traded, &mut w.scratch.stock);
    }
    let posts: Vec<Vec<Post<T>>> = w
        .scratch
        .stock
        .par_iter_mut()
        .map(|stock| {
            let mut posts = Vec::new();
            let g = stock.good();
            let transit = acc.transit[g];
            let run = &due[g * n_buyers..(g + 1) * n_buyers];
            // the first largest delivery, as `largest` finds it
            let mut last: Option<(usize, f64)> = None;
            for (b, x) in run.iter().enumerate() {
                let x = x.value();
                if x > 0.0 && last.is_none_or(|(_, v)| x > v) {
                    last = Some((b, x));
                }
            }
            // the transit holding with its tangents as the deliveries draw it down
            let mut held = GoodsTangents::held(goods_t, transit, g, stock.goods(transit));
            let mut receive = |stock: &mut GoodColumn, b: usize, x: T| {
                stock.ship(transit, account(b), x.value());
                if b < n_pops {
                    stock.destroy(account(b), x.value());
                }
                if T::TANGENTS {
                    posts.push(Post::Ship(transit, account(b), g, x));
                    if b < n_pops {
                        posts.push(Post::Destroy(account(b), g, x));
                    }
                }
            };
            for (b, &x) in run.iter().enumerate() {
                if x.value() > 0.0 && last.is_some_and(|(l, _)| l != b) {
                    let x = x.min(held).with_value(x.value().min(stock.goods(transit)));
                    receive(stock, b, x);
                    held = (held - x).with_value(stock.goods(transit));
                }
            }
            // the largest delivery takes what the account holds beyond the goods still in flight
            if let Some((b, _)) = last {
                let x = (held - in_flight[g])
                    .max(zero)
                    .with_value((stock.goods(transit) - in_flight[g].value()).max(0.0));
                receive(stock, b, x);
            }
            posts
        })
        .collect();
    {
        let _span = timing::span("deliver.put", NONE);
        w.ledger.put_columns(&w.scratch.stock);
    }
    for p in posts.into_iter().flatten() {
        p.apply(w);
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
fn traded_output<T: Real, U: Real>(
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
/// infinite where it uses none. Local inputs set no cap: the same-tick chain bounds their use
/// within the tick, and a bound from last tick's chain either rehires a cut enterprise every
/// other tick or holds a province whose local goods all fell to zero there for good. Under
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

/// The labour each enterprise of province `i` can use where the province's same-tick local
/// chain ([`local::fills`]) is run on the output its labour `targets` give, capped by its traded
/// inputs as E2 caps it ([`traded_output`]): VA^-1(a_VA Y) of its chain output Y where the chain cuts that
/// output by more than [`SCARCEST`], infinite where it does not (RFC 0423). `None` where it cuts
/// no enterprise's output. Read on the values; the cap holds its tangents at zero. `province`
/// is province i's [`local::Province`] built from this tick's ledger; its capped outputs are
/// overwritten.
fn local_caps<T: Real>(
    world: &EconWorld<T>,
    i: usize,
    province: &RefCell<local::Province>,
    targets: &[T],
    va_of: impl Fn(usize, f64) -> f64,
    labour_of: impl Fn(usize, f64) -> f64,
) -> Option<Vec<f64>> {
    let lay = &*world.layout;
    let ents = lay.enterprises(i);
    let cap: Vec<f64> = ents
        .clone()
        .zip(targets)
        .map(|(e, l)| {
            let account = lay.accounts.enterprise[e];
            let held = |k| world.ledger.goods(account, k);
            traded_output(world, e, va_of(e, l.value()) / lay.a_va[e], held)
        })
        .collect();
    let mut province = province.borrow_mut();
    province.set_cap(&cap);
    let mut y = Vec::new();
    province.outputs(&local::fills(&province).fills, &mut y);
    if !cap.iter().zip(&y).any(|(&c, &y)| cap_cuts(c, y)) {
        return None;
    }
    Some(
        ents.zip(y.iter().zip(&cap))
            .map(|(e, (&y, &c))| {
                if cap_cuts(c, y) {
                    labour_of(e, lay.a_va[e] * y)
                } else {
                    f64::INFINITY
                }
            })
            .collect(),
    )
}

/// Relative rounding within which a traded input ties for the scarcest (ADR 0266): stocks of
/// the same months of use of every input (the data state before RFC 0513) give ratios that
/// agree only to the last bits.
pub const SCARCEST: f64 = 1e-9;
/// Step in ln w of the central difference that reads a province's labour-demand slope Lambda_i.
const SLOPE_STEP: f64 = 1e-6;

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
/// current wage, each capped at the labour that produces the output its inputs allow
/// ([`input_output`], ADR 0266), then the wage (wage rule on expected inflation and excess
/// demand against the natural rate u*, or when frictionless the wage at which the capped
/// labour demand is (1 - u*) L^s, ADR 0089), employment toward L* and employed pops. For E3 it
/// keeps, per enterprise, the traded inputs whose cap cut its target (`Scratch::short`) and
/// the employment it would have without the caps (`Scratch::notional`).
pub fn labour<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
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
    type PerProvince<T> = (T, Vec<T>, bool, Vec<T>, Vec<u64>);
    let tech = |e: usize| {
        let (a, l0) = tech(inp, drift, kfac, e);
        (T::cst(a), T::cst(l0))
    };
    let results: Vec<PerProvince<T>> = (0..inp.n_provinces())
        .into_par_iter()
        .map(|i| {
            let c = inp.country_of(i);
            let u_star = inp.countries.u_star[c];
            let supply = lay.labour_supply[i];
            let c = |x: f64| T::cst(x);
            let row = i * ng..(i + 1) * ng;
            let (p, p_in) = (&price[row.clone()], &index[row.clone()]);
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
            let equipped: Vec<T> = ents
                .clone()
                .map(|e| {
                    let va = c(lay.a_va[e]) * input_output(world, e);
                    let (a, l0) = tech(e);
                    labour_for_value_added(va, a, c(ent.va0[e]), l0, c(inp.ent_s_l(e)), r)
                })
                .collect();
            let targets = |w: T| -> Vec<T> {
                ents.clone()
                    .zip(p_va.iter().zip(&equipped))
                    .map(|(e, (&pv, &cap))| {
                        let (s_l, (a, l0)) = (c(inp.ent_s_l(e)), tech(e));
                        labour_target(pv, w, a, c(ent.va0[e]), l0, s_l, r, c(supply)).min(cap)
                    })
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
            // the province's local chain, built once from this tick's ledger: each call of
            // local_caps changes only its capped outputs (#1092)
            let province = RefCell::new(local::Province::new(
                inp,
                lay,
                &world.ledger,
                i,
                &vec![0.0; ents.len()],
                world.params.critical_inputs,
            ));
            // the targets, each capped too at what the province's local chain lets it use at
            // the output they give (RFC 0423)
            let chained = |t: Vec<T>| -> Vec<T> {
                match local_caps(world, i, &province, &t, va_of, labour_of) {
                    None => t,
                    Some(lc) => t.into_iter().zip(lc).map(|(t, l)| t.min(c(l))).collect(),
                }
            };
            let w0 = wage[i];
            // the floor z w0 P / P0 at the province's consumer prices, grown with its A
            // multiplier as the reference grows it with productivity (ADRs 0566 to 0568):
            // below it labour is not supplied, so the province takes unemployment above u*;
            // on the market index, as P0 holds no fuel wedge (ADR 0643)
            let floor = {
                let a = &lay.index_weights[i * ng..(i + 1) * ng];
                let (num, den) = a
                    .iter()
                    .zip(p_in)
                    .filter(|(_, p)| p.is_finite())
                    .fold((c(0.0), 0.0), |(n, d), (&a, &p)| (n + c(a) * p, d + a));
                c(lay.wage_floor[i] * drift[inp.country_of(i)][0]) * num / c(den)
            };
            let floored = |w: T| if w.value() < floor.value() { floor } else { w };
            let (w1, t, clipped) = if params.frictionless {
                let natural = c((1.0 - u_star) * supply);
                let free = |e: usize, pv: T, w: T| {
                    let (s_l, (a, l0)) = (c(inp.ent_s_l(e)), tech(e));
                    labour_target_uncapped(pv, w, a, c(ent.va0[e]), l0, s_l, r)
                };
                let hiring = || {
                    ents.clone()
                        .zip(p_va.iter().zip(&equipped))
                        .filter(|&(_, (&pv, &cap))| pv.value() > 0.0 && cap.value() > 0.0)
                };
                let demand =
                    |w: T| -> T { ents.clone().zip(&p_va).map(|(e, &pv)| free(e, pv, w)).sum() };
                let w1 = frictionless_wage(w0, natural, demand);
                // Where no input cap binds at the wage that clears without them, it clears with
                // them: the search on the capped demand would find it too, but by another path
                // and so to other bits. Else the wage clears on the capped targets.
                let unbound =
                    ents.clone()
                        .zip(p_va.iter().zip(&equipped))
                        .all(|(e, (&pv, &cap))| {
                            pv.value() <= 0.0 || free(e, pv, w1).value() < cap.value()
                        });
                let w1 = if unbound {
                    w1
                } else {
                    let demand = |w: T| -> T {
                        ents.clone()
                            .zip(p_va.iter().zip(&equipped))
                            .map(|(e, (&pv, &cap))| free(e, pv, w).min(cap))
                            .sum()
                    };
                    let w1 = frictionless_wage(w0, natural, demand);
                    // Rationed: every enterprise that would hire is at its input cap, so demand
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
                        .zip(p_va.iter().zip(&equipped))
                        .map(|(e, (&pv, &cap))| free(e, pv, w).min(cap))
                        .collect()
                };
                let w1 = if local_caps(world, i, &province, &at(w1), va_of, labour_of).is_none() {
                    w1
                } else {
                    let w2 = frictionless_wage(w0, natural, |w: T| T::fixed_sum(&chained(at(w))));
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
                (w1, chained(targets(w1)), false)
            } else {
                let t = chained(targets(w0));
                let excess = (T::fixed_sum(&t) - c(supply)) / c(supply);
                // wage gain cap (econ SPEC, Wage rule): at most the share P03d of the
                // province's limit 2 / Lambda_i, Lambda_i = -dx_i / d ln w of the targets,
                // held at its primal
                let at = |h: f64| T::fixed_sum(&chained(targets(w0 * c(h).exp()))).value();
                let slope = (at(-SLOPE_STEP) - at(SLOPE_STEP)) / (2.0 * SLOPE_STEP * supply);
                let kappa_w = if params.kappa_w * slope > 2.0 * gain_share {
                    c(2.0 * gain_share / slope)
                } else {
                    kappa_w
                };
                let clipped = (kappa_w.value() * (excess.value() + u_star)).abs() > c_max;
                // the floor bounds the step after the clip and the rigidity, a rise to it
                // unclipped (RFC 0429)
                let w1 = floored(wage_step_at(
                    w0,
                    excess,
                    c(u_star),
                    world.expected_inflation_at(i),
                    kappa_w,
                    delta_w,
                    c_max,
                    smooth,
                ));
                (w1, t, clipped)
            };
            let mut l = vec![c(0.0); t.len()];
            allocate(&t, &prev[ents.clone()], eta, c(supply), &mut l);
            // the wage the targets were set at
            let wt = if params.frictionless { w1 } else { w0 };
            let free: Vec<T> = ents
                .clone()
                .zip(&p_va)
                .map(|(e, &pv)| {
                    let (a, l0) = tech(e);
                    let s_l = c(inp.ent_s_l(e));
                    labour_target(pv, wt, a, c(ent.va0[e]), l0, s_l, r, c(supply))
                })
                .collect();
            let short: Vec<u64> = ents
                .clone()
                .zip(free.iter().zip(&equipped))
                .map(|(e, (&f, &cap))| {
                    if cap_cuts(f.value(), cap.value()) {
                        scarcest_inputs(world, e)
                    } else {
                        0
                    }
                })
                .collect();
            let notional = if short.iter().any(|&s| s != 0) {
                let mut n = vec![c(0.0); t.len()];
                allocate(&free, &prev[ents], eta, c(supply), &mut n);
                n
            } else {
                l.clone()
            };
            (w1, l, clipped, notional, short)
        })
        .collect();
    for (i, (w1, l, clipped, notional, short)) in results.into_iter().enumerate() {
        w.scratch.notional[lay.enterprises(i)].copy_from_slice(&notional);
        w.scratch.short[lay.enterprises(i)].copy_from_slice(&short);
        w.wage[i] = w1;
        w.wage_clip_ticks[i] += u32::from(clipped);
        w.employment[lay.enterprises(i)].copy_from_slice(&l);
        let employed = T::fixed_sum(&l) / T::cst(lay.labour_supply[i]);
        for k in lay.pops(i) {
            w.employed[k] = T::cst(inp.pops.labour_force[k]) * employed;
        }
    }
}

/// E2: Leontief output from employment, traded input stocks and the same-tick chain of local
/// goods ([`local::chain`], per province). Output is sold to the province's market (the origin
/// market of a traded good) at its current price and becomes the market's supply Q; traded
/// inputs used are destroyed from stock; each local input is drawn from this tick's output at
/// the province market, paid at its price, and the rest of its use from the enterprise's
/// stock. Wages are paid to the pops of the province by effective employed labour.
pub fn produce<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    {
        let _span = timing::span("e2.cap", NONE);
        cap_output(w);
    }
    let (inp, lay) = (
        std::sync::Arc::clone(&w.inputs),
        std::sync::Arc::clone(&w.layout),
    );
    let (inp, lay) = (&*inp, &*lay);
    let acc = &lay.accounts;
    let edu_eff = w.params.edu_eff;
    let zero = T::cst(0.0);

    w.markets.supply.fill(zero);
    w.scratch.drawn.fill(zero);
    {
        let _span = timing::span("e2.local_chain", NONE);
        local::chain_all(w);
    }
    let _span = timing::span("e2.provinces", NONE);
    let np = inp.n_provinces();
    let ranges: Vec<[std::ops::Range<usize>; 3]> = (0..np)
        .map(|i| {
            [
                account_run(&acc.pop, lay.pops(i)),
                account_run(&acc.enterprise, lay.enterprises(i)),
                account_run(&acc.market, i..i + 1),
            ]
        })
        .collect();
    // every province's tables are contiguous runs, so each task owns its own slices
    let sc = &mut w.scratch;
    let from_output = &sc.from_output;
    let produced = &sc.produced;
    let setup = timing::span("e2.setup", NONE);
    let mut tasks: Vec<ProduceTask<'_, T>> = {
        let ents = (0..np).map(|i| lay.enterprises(i));
        let pops = (0..np).map(|i| lay.pops(i));
        let mut ledgers = w.ledger.province_slices(&ranges).into_iter();
        let mut before =
            split_runs(&mut sc.input_before, ents.clone().map(|r| r.len() * ng)).into_iter();
        let mut used =
            split_runs(&mut sc.input_used, ents.clone().map(|r| r.len() * ng)).into_iter();
        let mut output = split_runs(&mut w.output, ents.clone().map(|r| r.len())).into_iter();
        let mut sales = split_runs(&mut w.sales, ents.clone().map(|r| r.len())).into_iter();
        let mut paid = split_runs(&mut sc.income_paid, pops.clone().map(|r| r.len())).into_iter();
        let mut drawn = split_runs(&mut sc.drawn, (0..np).map(|_| ng)).into_iter();
        let mut supply = split_runs(&mut w.markets.supply, (0..np).map(|_| ng)).into_iter();
        (0..np)
            .map(|i| ProduceTask {
                i,
                pops: lay.pops(i),
                ents: lay.enterprises(i),
                ledger: ledgers.next().expect("one ledger per province"),
                input_before: before.next().expect("one slice per province"),
                input_used: used.next().expect("one slice per province"),
                output: output.next().expect("one slice per province"),
                sales: sales.next().expect("one slice per province"),
                income_paid: paid.next().expect("one slice per province"),
                drawn: drawn.next().expect("one slice per province"),
                supply: supply.next().expect("one slice per province"),
                energy_drawn: Vec::new(),
                posts: Vec::new(),
            })
            .collect()
    };
    let (price, wage, employment, employed) =
        (&w.markets.price, &w.wage, &w.employment, &w.employed);
    let goods_t = w.goods_t.as_ref();
    let on_sales = w.trade.anchor.is_some_and(|a| a.e3);
    let energy = w.energy.as_ref().map(|p| p.goods);
    drop(setup);
    let run = timing::span("e2.run", NONE);
    tasks.par_iter_mut().for_each(|t| {
        let i = t.i;
        let market = acc.market[i];
        let effective: Vec<T> = t
            .pops
            .clone()
            .map(|k| T::cst(edu_eff[usize::from(inp.pops.edu[k])]) * employed[k])
            .collect();
        let effective_sum: T = if T::TANGENTS {
            effective.iter().copied().sum()
        } else {
            zero
        };
        // the market's local goods tangents as this province's postings move them
        let mut at_market: Vec<T> = if T::TANGENTS {
            (nt..ng)
                .map(|k| GoodsTangents::held(goods_t, market, k, 0.0))
                .collect()
        } else {
            Vec::new()
        };
        let mut parts = Vec::new();
        for e in t.ents.clone() {
            let (g, y) = (usize::from(inp.enterprises.good[e]), produced[e]);
            let (account, cell) = (acc.enterprise[e], i * ng + g);
            let (le, lk) = (e - t.ents.start, t.pops.start);
            for k in 0..nt {
                let a = lay.coef[e][k];
                let held = t.ledger.goods(account, k);
                let before = GoodsTangents::held(goods_t, account, k, held);
                let qty = (T::cst(a) * y).min(before);
                if a > 0.0 {
                    t.ledger.destroy(account, k, qty.value());
                    t.post(Post::Destroy(account, k, qty));
                }
                t.input_before[le * ng + k] = before;
                let used = held - t.ledger.goods(account, k);
                t.input_used[le * ng + k] = if a > 0.0 {
                    qty.with_value(used)
                } else {
                    T::cst(used)
                };
            }
            t.output[le] = y;
            if y.value() > 0.0 {
                t.ledger.create(account, g, y.value());
                t.ledger.ship(account, market, g, y.value());
                t.post(Post::Create(account, g, y));
                t.post(Post::Ship(account, market, g, y));
                if T::TANGENTS && g >= nt {
                    at_market[g - nt] += y.tangent();
                }
            }
            if !on_sales {
                let sale = price[cell] * y;
                t.sales[le] = sale;
                pay_in(&mut t.ledger, SALE, market, account, to_minor(sale.value()));
                t.post(Post::Money(market, account, sale));
            }
            t.supply[g] += y;

            let bill = wage[i] * employment[e];
            split(
                to_minor(bill.value()),
                effective.iter().map(|x| x.value()),
                &mut parts,
            );
            for (j, (k, &part)) in t.pops.clone().zip(parts.iter()).enumerate() {
                pay_in(&mut t.ledger, WAGE, account, acc.pop[k], part);
                t.income_paid[k - lk] = (t.income_paid[k - lk].checked_add(part))
                    .unwrap_or_else(|| overflow("ledger overflow: income paid beyond i64".into()));
                if T::TANGENTS && effective_sum.value() > 0.0 {
                    let share = bill * effective[j] / effective_sum;
                    t.post(Post::Money(account, acc.pop[k], share));
                    t.post(Post::Income(k, share));
                }
            }
        }
        // local inputs: this tick's output at the market first, the stock second
        for e in t.ents.clone() {
            let account = acc.enterprise[e];
            let le = e - t.ents.start;
            for k in nt..ng {
                let (at, cell) = (e * ng + k, i * ng + k);
                let need = T::cst(lay.coef[e][k]) * produced[e];
                let stock = GoodsTangents::held(goods_t, account, k, t.ledger.goods(account, k));
                let mut there = T::cst(t.ledger.goods(market, k));
                if T::TANGENTS {
                    there += at_market[k - nt];
                }
                let take = from_output[at].min(there);
                if take.value() > 0.0 {
                    t.ledger.ship(market, account, k, take.value());
                    let value = price[cell] * take;
                    pay_in(
                        &mut t.ledger,
                        PURCHASE,
                        account,
                        market,
                        to_minor(value.value()),
                    );
                    t.drawn[k] += take;
                    if energy.is_some_and(|e| e.contains(&k)) {
                        t.energy_drawn.push((account, k, take.value()));
                    }
                    t.post(Post::Ship(market, account, k, take));
                    t.post(Post::Money(account, market, value));
                    if T::TANGENTS {
                        at_market[k - nt] = at_market[k - nt] - take.tangent();
                    }
                }
                // (need - take) clamped to [0, stock], the bound held at its primal outcome
                let rest = need - take;
                let rest = if rest.value() < 0.0 {
                    zero
                } else if rest.value() > stock.value() {
                    stock
                } else {
                    rest
                };
                let used = take + rest;
                if used.value() > 0.0 {
                    t.ledger.destroy(account, k, used.value());
                    t.post(Post::Destroy(account, k, used));
                }
                t.input_before[le * ng + k] = stock + take;
                t.input_used[le * ng + k] = used;
            }
        }
    });
    drop(run);
    let _put = timing::span("e2.put", NONE);
    let mut posts = Vec::new();
    let mut energy_drawn = Vec::new();
    let mut energy_drawn_ends = Vec::with_capacity(np);
    let done = tasks
        .into_iter()
        .map(|t| {
            posts.extend(t.posts);
            energy_drawn.extend(t.energy_drawn);
            energy_drawn_ends.push(energy_drawn.len() as u32);
            t.ledger.finish()
        })
        .collect();
    w.scratch.energy_drawn = energy_drawn;
    w.scratch.energy_drawn_ends = energy_drawn_ends;
    w.ledger.put_province_slices(done);
    for p in posts {
        p.apply(w);
    }
    if on_sales {
        for (c, &y) in w.consigned.iter_mut().zip(&w.output) {
            *c += y;
        }
    }
}

/// E3 package (RFC 0342): after clearing, each market pays its producers p for the units it sold,
/// this tick's output first (pro rata), then the unpaid backlog (pro rata); unsold traded units
/// stay owed up to the market's stock, unsold local units perish.
pub fn pay_sales<T: Real>(w: &mut EconWorld<T>) {
    if !w.trade.anchor.is_some_and(|a| a.e3) {
        return;
    }
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let ng = inp.n_goods();
    let m = &w.markets;
    let zero = T::cst(0.0);
    for i in 0..inp.n_provinces() {
        for g in 0..ng {
            let cell = i * ng + g;
            let ents: Vec<usize> = lay
                .enterprises(i)
                .filter(|&e| usize::from(inp.enterprises.good[e]) == g)
                .collect();
            if ents.is_empty() {
                continue;
            }
            let fresh: T = ents.iter().map(|&e| w.output[e]).sum();
            let back: T = ents.iter().map(|&e| w.consigned[e] - w.output[e]).sum();
            let sold = m.sales[cell];
            let f = sold.min(fresh);
            let b = (sold - f).min(back).max(zero);
            for &e in &ents {
                let prior = w.consigned[e] - w.output[e];
                let units = if fresh.value() > 0.0 {
                    w.output[e] / fresh * f
                } else {
                    zero
                } + if back.value() > 0.0 {
                    prior / back * b
                } else {
                    zero
                };
                w.consigned[e] = (w.consigned[e] - units).max(zero);
                let sale = m.price[cell] * units;
                w.sales[e] = sale;
                let (market, ent) = (acc.market[i], acc.enterprise[e]);
                pay(&mut w.ledger, SALE, market, ent, to_minor(sale.value()));
                if let Some(t) = w.balance_t.as_mut() {
                    t.transfer(market, ent, sale);
                }
            }
            let owed: T = ents.iter().map(|&e| w.consigned[e]).sum();
            let cap = if m.is_traded(cell) {
                m.inventory[cell]
            } else {
                zero
            };
            if owed.value() > cap.value() {
                let r = if owed.value() > 0.0 { cap / owed } else { zero };
                for &e in &ents {
                    w.consigned[e] = w.consigned[e] * r;
                }
            }
        }
    }
}

/// One province's slices of E2's tables and its accounts.
struct ProduceTask<'a, T: Real> {
    i: usize,
    pops: std::ops::Range<usize>,
    ents: std::ops::Range<usize>,
    ledger: ceteris_core::ledger::ProvinceLedger<'a>,
    input_before: &'a mut [T],
    input_used: &'a mut [T],
    output: &'a mut [T],
    sales: &'a mut [T],
    income_paid: &'a mut [i64],
    drawn: &'a mut [T],
    supply: &'a mut [T],
    /// Under system 233, each enterprise's units of a local energy good drawn here, as
    /// (account, good, units) in enterprise order.
    energy_drawn: Vec<(AccountId, usize, f64)>,
    /// The task's tangent postings in a gradient run, in order; empty in release.
    posts: Vec<Post<T>>,
}

impl<T: Real> ProduceTask<'_, T> {
    fn post(&mut self, p: Post<T>) {
        if T::TANGENTS {
            self.posts.push(p);
        }
    }
}

fn pay_in(
    ledger: &mut ceteris_core::ledger::ProvinceLedger<'_>,
    flow: Flow,
    from: AccountId,
    to: AccountId,
    amount: i64,
) {
    if amount != 0 {
        ledger.transfer(flow, from, to, amount);
    }
}

/// The account ids of `accounts[range]` as one run of the ledger's account space.
fn account_run(accounts: &[AccountId], range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let ids = &accounts[range];
    let Some(first) = ids.first() else {
        return 0..0;
    };
    let start = first.0 as usize;
    assert!(
        ids.iter()
            .enumerate()
            .all(|(j, a)| a.0 as usize == start + j),
        "province accounts are not one run"
    );
    start..start + ids.len()
}

/// `slice` cut into consecutive pieces of the given lengths.
fn split_runs<T>(mut slice: &mut [T], lens: impl Iterator<Item = usize>) -> Vec<&mut [T]> {
    lens.map(|n| {
        let (head, rest) = std::mem::take(&mut slice).split_at_mut(n);
        slice = rest;
        head
    })
    .collect()
}

/// E2's first step: each enterprise's output capped by capacity and its traded input stocks
/// ([`traded_output`]), into `Scratch::produced`, the start of the same-tick chain.
pub fn cap_output<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let world = &*w;
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let r = rho(w.seeds.param::<T>("econ.sigma_fl", w.params.sigma_fl));
    let (ledger, employment, goods_t) = (&w.ledger, &w.employment, w.goods_t.as_ref());
    let capped: Vec<T> = (0..inp.n_enterprises())
        .into_par_iter()
        .map(|e| {
            let ent = &inp.enterprises;
            let (s_l, (a, l0)) = (
                inp.ent_s_l(e),
                tech(inp, &w.scratch.drift, &w.scratch.cap, e),
            );
            let c = |x| T::cst(x);
            let va = value_added(c(a), c(ent.va0[e]), c(l0), c(s_l), r, employment[e]);
            let account = acc.enterprise[e];
            let held = |k| GoodsTangents::held(goods_t, account, k, ledger.goods(account, k));
            traded_output(world, e, va / c(lay.a_va[e]), held)
        })
        .collect();
    w.scratch.produced.copy_from_slice(&capped);
}

/// The buyer price of every province and good: the price index plus, on each energy good, the
/// wedge of the province's country (system 233, ADRs 0278, 0640); `None` while the energy
/// policy is off, when the buyer price is the price index.
pub(crate) fn buyer_index<T: Real>(w: &EconWorld<T>) -> Option<Vec<T>> {
    let p = w.energy.as_ref()?;
    let (inp, ng) = (&*w.inputs, w.inputs.n_goods());
    let mut v = w.price_index.clone();
    for i in 0..inp.n_provinces() {
        let wedges = &p.countries[inp.country_of(i)];
        for (&g, &wedge) in p.goods.iter().zip(&wedges.wedge) {
            v[i * ng + g] += T::cst(to_numeraire_wide(wedge));
        }
    }
    Some(v)
}

/// E3: refreshes the buyer prices at the current prices, then posts demand on top of the
/// local goods drawn at E2, which count as demand at their province markets. Households
/// spend their whole money balance with PIGL across categories and CES within them
/// (`Layout::pop_demand`, ADR 0021) at the buyer price q_d of traded goods (ADR 0200) and the
/// posted price of local goods. Enterprises order up to an inventory
/// position (stock plus goods on order) of `(1 + COVER + L) coef_k Y_plan,k` of each input k:
/// orders `(target - stock_k - on_order_k)`, at least zero, where L is the expected months in
/// transit of the input to the province (0 for local goods), so where L = 0 this is a fixed
/// two-month rule. Y_plan,k is VA(L_notional) / a_VA, the output E1's employment without the
/// input cap would give, for a traded input whose cap cut the enterprise's labour at E1
/// (`Scratch::short`), and VA(L) / a_VA at this tick's employment for every other input
/// (effective demand, Benassy 1975; owner decision 2026-10-30T22:43Z, ADR 0266). Owner
/// decisions, 2026-10-24: planning on realized output Y, which a short input caps, let one
/// shortage cut the next order and the next output; a fixed target that counts goods on order
/// cannot hold a month in transit. Traded orders are spending, units times q_d, so the units
/// ordered are the units that arrive; local orders are units at the province market. With
/// capital on, each enterprise's target adds its pipeline's goods need n_k at full progress
/// ([`crate::investment::Capital::need`]): `(1 + COVER + L)(coef_k Y_plan,k + n_k)`, which system 234
/// draws from the stock; pops then keep their fixed investment share unspent (`Layout::pop_demand_at`).
pub fn demand<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let one_off = pay_one_offs(w);
    w.refresh_price_index();
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let n_pops = inp.n_pops();
    let zero = T::cst(0.0);
    let r = rho(w.seeds.param::<T>("econ.sigma_fl", w.params.sigma_fl));
    // with capital on, enterprises buy the investment goods (system 234), not pops
    let firms_invest = w.capital.is_some();
    // the consumption rule's spending per pop (RFC 0480); off, each pop spends its balance
    let budget: Option<Vec<f64>> = w.consumption.as_mut().map(|c| {
        let b = (0..n_pops)
            .map(|k| {
                let o = one_off.as_ref().map_or(0, |o| o[k]);
                let spend = c.step(k, w.ledger.money(acc.pop[k]), o);
                lay.spend_in_full(inp, k, spend, firms_invest)
            })
            .collect();
        c.started = true;
        b
    });
    // households choose at the buyer price, market price plus the energy wedge (system 233)
    let buyer_index = buyer_index(w);
    let sc = &mut w.scratch;
    let (ledger, params, index) = (&w.ledger, &w.params, &w.price_index);
    let (balance_t, goods_t) = (w.balance_t.as_ref(), w.goods_t.as_ref());
    let money_of = |a| BalanceTangents::held(balance_t, a, to_numeraire(ledger.money(a)));
    let row = |i: usize| &index[i * ng..(i + 1) * ng];
    let buyer = buyer_index.as_deref().unwrap_or(index);
    let buyer_row = |i: usize| &buyer[i * ng..(i + 1) * ng];
    // the price-only part of PIGL once per province, for all its pops
    let at: Vec<PiglAt<T>> = (0..inp.n_provinces())
        .into_par_iter()
        .map(|i| lay.pigl_at(inp, params, i, buyer_row(i)))
        .collect();
    sc.pop_demand
        .par_chunks_mut(ng)
        .zip(sc.pop_spend.par_chunks_mut(ng))
        .enumerate()
        .for_each(|(k, (x, spend))| {
            let i = inp.pops.province[k] as usize;
            let prices = row(i);
            lay.pop_demand_at(
                inp,
                k,
                &at[i],
                buyer_row(i),
                match &budget {
                    Some(b) => T::cst(b[k]),
                    None => money_of(acc.pop[k]),
                },
                firms_invest,
                x,
            );
            for g in 0..ng {
                spend[g] = if g < nt && x[g].value() > 0.0 {
                    x[g] * prices[g]
                } else {
                    zero
                };
            }
        });
    let (pipeline, lead) = (&w.pipeline, &sc.lead);
    let (short, notional, drift, kfac) = (&sc.short, &sc.notional, &sc.drift, &sc.cap);
    let employment = &w.employment;
    let capital = w.capital.as_ref();
    sc.ent_order
        .par_chunks_mut(ng)
        .zip(sc.ent_spend.par_chunks_mut(ng))
        .enumerate()
        .for_each(|(e, (orders, spend))| {
            let ent = &inp.enterprises;
            let i = ent.province[e] as usize;
            let (prices, s_l, (a, l0)) = (row(i), inp.ent_s_l(e), tech(inp, drift, kfac, e));
            let (a, va0, l0, s_l) = (T::cst(a), T::cst(ent.va0[e]), T::cst(l0), T::cst(s_l));
            let output = |l: T| value_added(a, va0, l0, s_l, r, l) / lay.a_va[e];
            let capacity = output(employment[e]);
            let free = if short[e] != 0 {
                output(notional[e])
            } else {
                capacity
            };
            let mut need = Vec::new();
            if let Some(c) = capital {
                need.resize(ng, 0.0);
                c.need(e, &mut need);
            }
            for k in 0..ng {
                let a = lay.coef[e][k];
                let n = need.get(k).copied().unwrap_or(0.0);
                let order = if a > 0.0 || n > 0.0 {
                    let account = acc.enterprise[e];
                    let held = GoodsTangents::held(goods_t, account, k, ledger.goods(account, k));
                    let on_order = pipeline.on_order(n_pops + e, k);
                    let target = T::cst(1.0 + COVER) + lead[i * ng + k];
                    let plan = if short[e] & 1 << k != 0 {
                        free
                    } else {
                        capacity
                    };
                    let wanted = if n > 0.0 {
                        target * (plan * a + T::cst(n))
                    } else {
                        target * a * plan
                    };
                    (wanted - held - on_order).max(zero)
                } else {
                    zero
                };
                orders[k] = order;
                spend[k] = if k < nt && order.value() > 0.0 && prices[k].is_finite() {
                    order * prices[k]
                } else {
                    zero
                };
            }
        });
    // local goods: demand at the province market, in pop then enterprise order
    w.markets.demand.copy_from_slice(&sc.drawn);
    for i in 0..inp.n_provinces() {
        for g in nt..ng {
            let cell = i * ng + g;
            for k in lay.pops(i) {
                w.markets.demand[cell] += sc.pop_demand[k * ng + g];
            }
            for e in lay.enterprises(i) {
                w.markets.demand[cell] += sc.ent_order[e * ng + g];
            }
        }
    }
}

/// T2: spreads each destination's spending on every traded good over the active origins at
/// posted prices (`ceteris_trade::source`) and places the orders at the origin markets.
pub fn source<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    source_inputs(w);
    source_kernel(w);
    source_commit(w);
}

/// The sourcing kernel of every traded good, one task per good.
pub(crate) fn source_kernel<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (lay, kernel, target) = (&*w.layout, &*w.kernel, &*w.target);
    let sc = &mut w.scratch;
    let weight_price = &w.weight_price;
    sc.sourced
        .par_iter_mut()
        .zip(&sc.columns)
        .enumerate()
        .for_each(|(g, (sourced, col))| {
            let sticky = (!weight_price.is_empty()).then_some(ceteris_trade::Sticky {
                weight_price: &col.weight_price[..],
                target,
            });
            source_weighted(
                kernel,
                g,
                &col.price,
                sticky,
                &col.active,
                &lay.gamma[g],
                if col.spend_num.is_empty() {
                    &col.spend
                } else {
                    &col.spend_num
                },
                sourced,
            );
        });
}

/// Rate of each province's currency under the currency layer; empty without it, which leaves
/// the kernel's inputs as they are.
pub(crate) fn province_rates(
    cur: &Option<crate::currency::Currencies>,
    inp: &EconInputs,
) -> Vec<f64> {
    cur.as_ref().map_or_else(Vec::new, |c| {
        (0..inp.n_provinces())
            .map(|i| c.e[c.of_country[inp.country_of(i)] as usize])
            .collect()
    })
}

/// The per-good columns [`source`] reads: spending by class, posted prices, active origins and
/// the smoothed prices.
pub(crate) fn source_inputs<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let np = inp.n_provinces();
    let sc = &mut w.scratch;
    let (ent_spend, pop_spend) = (&sc.ent_spend, &sc.pop_spend);
    let (markets, weight_price) = (&w.markets, &w.weight_price);
    let rate = province_rates(&w.currencies, inp);
    let rate = &rate[..];
    sc.columns.par_iter_mut().enumerate().for_each(|(g, col)| {
        col.spend.clear();
        col.spend.extend((0..np).map(|d| {
            let mut s = [T::cst(0.0); 2];
            for e in lay.enterprises(d) {
                s[INTERMEDIATE] += ent_spend[e * ng + g];
            }
            for k in lay.pops(d) {
                s[HOUSEHOLD] += pop_spend[k * ng + g];
            }
            s
        }));
        col.gather(&markets.price, &markets.active, g, ng);
        col.gather_weight(weight_price, g, ng);
        col.prices_to_numeraire(rate);
        col.spend_to_numeraire(rate);
    });
}

/// Writes the orders of the `sourced` columns into the markets' demand.
pub(crate) fn source_commit<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let np = w.inputs.n_provinces();
    let sc = &mut w.scratch;
    for (g, (sourced, col)) in sc.sourced.iter().zip(&sc.columns).enumerate() {
        for o in 0..np {
            let cell = o * ng + g;
            sc.class_spend[cell] = col.spend[o];
            w.markets.demand_int[cell] = sourced.orders[o][INTERMEDIATE];
            w.markets.demand_hh[cell] = sourced.orders[o][HOUSEHOLD];
        }
    }
}

/// T3: clears every active market. The origin markets of the storable goods first lose their
/// stock's spoilage, destroyed in the ledger, and place the merchants' storage orders
/// (`Markets::store`, ADR 0091). Origin markets of traded goods clear their orders
/// against output and merchant stock (S' = S + Q - sales), a shortfall shared between buyer
/// classes by `EconParams::rationing`; the fills are dispatched at T2b. Province markets of
/// local goods hand out what the same-tick chain left of their output (E2): enterprise input
/// orders (refilling stocks) and households share it by `EconParams::rationing`, pro rata
/// within each class; unsold output perishes. Buyers of local goods pay the posted price;
/// households consume what they receive, enterprises stock it.
pub fn clear<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    w.markets.store(&w.trade, &mut w.scratch.spoiled);
    for (cell, &loss) in w.scratch.spoiled.iter().enumerate() {
        if loss.value() > 0.0 {
            let market = acc.market[cell / ng];
            w.ledger.destroy(market, cell % ng, loss.value());
            if let Some(s) = w.goods_t.as_mut() {
                s.destroy(market, cell % ng, loss);
            }
        }
    }
    w.markets.clear(w.params.rationing, &mut w.scratch.fill);
    w.markets.clear_local(&mut w.scratch.spoiled);
    // the local goods in parallel, each on its own ledger column: a good's goods moves read and
    // write only that good, in province order; its purchases are collected per province and
    // posted in province then good order, as one good after another within each province paid
    let sc = &mut w.scratch;
    {
        let _span = timing::span("clear.take", NONE);
        w.ledger.take_columns(nt..ng, &mut sc.stock);
    }
    sc.local.resize_with(ng - nt, LocalClear::default);
    let (m, rationing) = (&w.markets, w.params.rationing);
    let (spoiled, drawn) = (&sc.spoiled, &sc.drawn);
    let (pop_demand, ent_order) = (&sc.pop_demand, &sc.ent_order);
    let goods_t = w.goods_t.as_ref();
    let zero = T::cst(0.0);
    let energy = w.energy.as_ref().map(|p| p.goods);
    // the tangent postings of each good, applied after every good in good order (ADRs 0473, 0479)
    let posts: Vec<Vec<Post<T>>> = (&mut sc.stock, &mut sc.local)
        .into_par_iter()
        .map(|(stock, out)| {
            let mut posts = Vec::new();
            let g = stock.good();
            let LocalClear {
                buyers,
                entries,
                ends,
                bought,
                bought_ends,
            } = out;
            entries.clear();
            ends.clear();
            bought.clear();
            bought_ends.clear();
            // the units each buyer takes of an energy good, for system 233's destination basis
            let record = energy.is_some_and(|e| e.contains(&g));
            for i in 0..inp.n_provinces() {
                let market = acc.market[i];
                let cell = i * ng + g;
                if m.active[cell] {
                    let keep = spoiled[cell];
                    let price = m.price[cell];
                    let rest = (m.supply[cell] - drawn[cell]).max(zero);
                    // the market's holding with its tangents as this province's moves change it
                    let mut held = GoodsTangents::held(goods_t, market, g, stock.goods(market));
                    buyers.clear();
                    for k in lay.pops(i) {
                        buyers.push((acc.pop[k], pop_demand[k * ng + g], true));
                    }
                    for e in lay.enterprises(i) {
                        buyers.push((acc.enterprise[e], ent_order[e * ng + g], false));
                    }
                    let total = |households: bool| -> T {
                        buyers
                            .iter()
                            .filter(|b| b.2 == households)
                            .map(|b| b.1)
                            .sum()
                    };
                    let (orders, households) = (total(false), total(true));
                    let [fill_orders, fill_households] = rationing.fill(rest, orders, households);
                    for b in buyers.iter_mut() {
                        b.1 = b.1 * if b.2 { fill_households } else { fill_orders };
                    }
                    if let Some(last) = largest(buyers.iter().map(|b| b.1.value())) {
                        let n = buyers.len();
                        buyers.swap(last, n - 1);
                        for (j, &(buyer, allocation, consumes)) in buyers.iter().enumerate() {
                            let there = stock.goods(market);
                            let q = if j + 1 == n {
                                // the largest buyer takes the market's balance beyond what stays
                                (held - keep)
                                    .max(zero)
                                    .with_value((there - keep.value()).max(0.0))
                            } else {
                                allocation
                                    .min(held)
                                    .with_value(allocation.value().min(there))
                            };
                            if q.value() > 0.0 {
                                if record {
                                    bought.push((buyer, q.value()));
                                }
                                stock.ship(market, buyer, q.value());
                                held = (held - q).with_value(stock.goods(market));
                                if T::TANGENTS {
                                    posts.push(Post::Ship(market, buyer, g, q));
                                }
                                if consumes {
                                    stock.destroy(buyer, q.value());
                                    if T::TANGENTS {
                                        posts.push(Post::Destroy(buyer, g, q));
                                    }
                                }
                            }
                            let value = price * q;
                            let amount = to_minor(value.value());
                            if amount != 0 {
                                entries.push(Entry {
                                    flow: PURCHASE,
                                    from: buyer,
                                    to: market,
                                    amount,
                                });
                                if T::TANGENTS {
                                    posts.push(Post::Money(buyer, market, value));
                                }
                            }
                        }
                    }
                    let rest = stock.goods(market);
                    if rest > 0.0 {
                        stock.destroy(market, rest);
                        if T::TANGENTS {
                            posts.push(Post::Destroy(market, g, held.with_value(rest)));
                        }
                    }
                }
                ends.push(entries.len() as u32);
                bought_ends.push(bought.len() as u32);
            }
            posts
        })
        .collect();
    {
        let _span = timing::span("clear.put", NONE);
        w.ledger.put_columns(&sc.stock);
    }
    sc.local_entries.clear();
    for i in 0..inp.n_provinces() {
        for l in &sc.local {
            let lo = if i == 0 { 0 } else { l.ends[i - 1] as usize };
            sc.local_entries
                .extend_from_slice(&l.entries[lo..l.ends[i] as usize]);
        }
    }
    w.ledger.post(&sc.local_entries, &mut sc.post);
    for p in posts.into_iter().flatten() {
        p.apply(w);
    }
}

/// Spending on traded goods per enterprise, per pop and per destination cell by class
/// (`Scratch::ent_spend`, `pop_spend`, `class_spend`).
#[derive(Clone, Copy)]
struct Spending<'a, T> {
    /// Goods per row of `class` and per block of `enterprise` and `pop`.
    goods: usize,
    /// `Scratch::ent_spend_t` and `pop_spend_t`, blocked good-major.
    enterprise: &'a [T],
    pop: &'a [T],
    class: &'a [[T; 2]],
}

/// Index of buyer `i`'s spending on good `g` in a blocked good-major array.
fn blocked(i: usize, g: usize, goods: usize) -> usize {
    (i / SPEND_BLOCK) * SPEND_BLOCK * goods + g * SPEND_BLOCK + i % SPEND_BLOCK
}

/// Regroups `rows` (`[buyer * goods + g]`) into `out` by blocks of `SPEND_BLOCK` buyers, good
/// major inside a block; each block is one task, reading its rows once.
fn transpose_spend<T: Real + Send + Sync>(rows: &[T], goods: usize, out: &mut [T]) {
    out.par_chunks_mut(SPEND_BLOCK * goods)
        .zip(rows.par_chunks(SPEND_BLOCK * goods))
        .for_each(|(block, rows)| {
            for (i, row) in rows.chunks_exact(goods).enumerate() {
                for (g, &x) in row.iter().enumerate() {
                    block[g * SPEND_BLOCK + i] = x;
                }
            }
        });
}

/// Buyers of good `g` in province `d` with positive spending, enterprises then pops.
fn buyers_of<T: Real>(
    lay: &Layout,
    spend: Spending<T>,
    d: usize,
    g: usize,
    out: &mut Vec<Buyer<T>>,
) {
    let acc = &lay.accounts;
    let n_pops = acc.pop.len();
    out.clear();
    for e in lay.enterprises(d) {
        let spend = spend.enterprise[blocked(e, g, spend.goods)];
        if spend.value() > 0.0 {
            out.push(Buyer {
                account: acc.enterprise[e],
                index: n_pops + e,
                class: INTERMEDIATE,
                spend,
            });
        }
    }
    for k in lay.pops(d) {
        let spend = spend.pop[blocked(k, g, spend.goods)];
        if spend.value() > 0.0 {
            out.push(Buyer {
                account: acc.pop[k],
                index: k,
                class: HOUSEHOLD,
                spend,
            });
        }
    }
}

/// Each buyer's share of good `g`'s dispatch `r` at its destination, in province and buyer
/// order: what it may take home now, what it gets in each pipeline slot, and its payment to
/// the destination market, a ledger entry (left out when zero, as `pay` leaves it).
fn buyer_orders<T: Real>(
    lay: &Layout,
    spend: Spending<T>,
    g: usize,
    r: &Sourced<T>,
    p: &mut Payments<T>,
    (detail, e): (bool, &[f64]),
) {
    let acc = &lay.accounts;
    p.orders.clear();
    p.order_ends.clear();
    p.entries.clear();
    p.posts.clear();
    p.buyer_amt.clear();
    if !detail {
        p.buyer_amt.resize(acc.pop.len() + acc.enterprise.len(), 0);
    }
    for d in 0..acc.market.len() {
        let (cell, market) = (d * spend.goods + g, acc.market[d]);
        buyers_of(lay, spend, d, g, &mut p.buyers);
        for b in &p.buyers {
            let share = b.spend / spend.class[cell][b.class];
            let slots = std::array::from_fn(|s| r.arrive[s + 1][d][b.class] * share);
            p.orders.push(Order {
                account: b.account,
                buyer: b.index,
                household: b.class == HOUSEHOLD,
                home: r.arrive[0][d][b.class] * share,
                home_shipped: r.home[d][b.class] * share,
                slots,
            });
            let value = r.paid_by_class[d][b.class] * share / e.get(d).copied().unwrap_or(1.0);
            let amount = to_minor(value.value());
            if T::TANGENTS && amount != 0 {
                p.posts.push(Post::Money(b.account, market, value));
            }
            if detail {
                if amount != 0 {
                    p.entries.push(Entry {
                        flow: PURCHASE,
                        from: b.account,
                        to: market,
                        amount,
                    });
                }
            } else {
                p.buyer_amt[b.index] = amount;
            }
        }
        p.order_ends.push(p.orders.len() as u32);
    }
}

/// T2b: ships the filled orders of every traded good (`ceteris_trade::dispatch`). Home
/// purchases go straight from the market to their buyers (pops consume them), the shipped
/// units turned into delivered units by selection (ADR 0200: created or destroyed at the
/// buyer); shipments enter the transit account and each buyer's pipeline, due at t + slot, in
/// delivered units, so the transit account is brought to the pipeline: what the losses melt is
/// destroyed and what selection adds is created. Both are tallied per good for the selection
/// invariant (`Scratch::dispatch_made`). Each buyer pays its filled spending, origin price times
/// (1 + t) per shipped unit, to its destination market, rounded half to even per buyer and
/// good; the market passes it on: domestic legs to the origin market, international legs
/// through the gateways of both countries (rounded per leg, gateway splits cumulatively, so
/// each gateway nets to zero), the tariff to its country's rebate account. Unfilled spending
/// stays with the buyer. Records the country-pair flows.
pub fn dispatch<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    {
        let _span = timing::span("t2b.gather_all", NONE);
        dispatch_gather(w);
    }
    {
        let _span = timing::span("t2b.kernel_all", NONE);
        dispatch_kernel(w);
    }
    dispatch_finish(w);
}

/// The per-good columns of the dispatch kernel: posted prices and the fill ratios.
pub(crate) fn dispatch_gather<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let np = w.kernel.n_provinces();
    let sc = &mut w.scratch;
    transpose_spend(&sc.pop_spend, ng, &mut sc.pop_spend_t);
    transpose_spend(&sc.ent_spend, ng, &mut sc.ent_spend_t);
    let (fill, markets) = (&sc.fill, &w.markets);
    let rate = province_rates(&w.currencies, &w.inputs);
    let rate = &rate[..];
    sc.columns.par_iter_mut().enumerate().for_each(|(g, col)| {
        col.gather(&markets.price, &markets.active, g, ng);
        col.prices_to_numeraire(rate);
        col.fill.clear();
        col.fill.extend((0..np).map(|o| fill[o * ng + g]));
    });
}

/// The dispatch kernel of every traded good, one task per good.
pub(crate) fn dispatch_kernel<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let kernel = &*w.kernel;
    let sc = &mut w.scratch;
    sc.sourced
        .par_iter_mut()
        .zip(&sc.columns)
        .enumerate()
        .for_each(|(g, (r, col))| {
            let _span = timing::span("t2b.kernel", g as u32);
            dispatch_good(kernel, g, &col.price, &col.fill, r);
        });
}

pub(crate) fn dispatch_finish<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let inp = std::sync::Arc::clone(&w.inputs);
    let lay = std::sync::Arc::clone(&w.layout);
    let kernel = std::sync::Arc::clone(&w.kernel);
    let (inp, lay, kernel) = (&*inp, &*lay, &*kernel);
    let acc = &lay.accounts;
    let np = kernel.n_provinces();
    let detail = w.scratch.detail;
    let border_rates = w.currencies.as_ref().map(|c| Border::new(c, &inp.network));
    let border = border_rates.as_ref();
    let e_prov: &[f64] = border.map_or(&[], |b| &b.prov);
    let sc = &mut w.scratch;
    let (markets, net) = (&w.markets, &inp.network);
    let spending = Spending {
        goods: ng,
        enterprise: &sc.ent_spend_t,
        pop: &sc.pop_spend_t,
        class: &sc.class_spend,
    };
    // each good's goods moves run in its own task, on its own ledger column: they read and
    // write only that good, in the same order as one good after another
    let nt = sc.payments.len();
    {
        let _span = timing::span("t2b.take", NONE);
        w.ledger.take_columns(0..nt, &mut sc.stock);
    }
    let (inventory, goods_t) = (&markets.inventory, w.goods_t.as_ref());
    let goods_span = timing::span("t2b.goods", NONE);
    (
        &mut sc.sourced,
        &mut sc.columns,
        &mut sc.payments,
        sc.flows.current(),
        &mut sc.stock,
    )
        .into_par_iter()
        .enumerate()
        .for_each(|(g, (r, col, legs, flows, stock))| {
            let gi = g as u32;
            let _good = timing::span("t2b.good", gi);
            let r = &*r;
            let record = || {
                let _span = timing::span("t2b.record", gi);
                let (pc, gc) = (&net.province_country, &net.gateway_country);
                flows.record(kernel, pc, gc, g, &col.price, r);
            };
            if detail {
                // the buyers' entries come before the legs' in one list
                rayon::join(record, || {
                    let _span = timing::span("t2b.legs", gi);
                    buyer_orders(lay, spending, g, r, legs, (detail, e_prov));
                    trade_legs(inp, acc, kernel, g, r, legs, (detail, g == 0, border));
                });
            } else {
                // netted: the buyers' and the legs' amounts are separate vectors, so the legs
                // run on their own `Payments` holding those vectors meanwhile
                let mut apart = Payments {
                    edge_amt: std::mem::take(&mut legs.edge_amt),
                    topo: std::mem::take(&mut legs.topo),
                    at_gateway: std::mem::take(&mut legs.at_gateway),
                    from_gateway: std::mem::take(&mut legs.from_gateway),
                    parts: std::mem::take(&mut legs.parts),
                    ..Payments::default()
                };
                rayon::join(record, || {
                    rayon::join(
                        || {
                            let _span = timing::span("t2b.buyers", gi);
                            buyer_orders(lay, spending, g, r, legs, (detail, e_prov));
                        },
                        || {
                            let _span = timing::span("t2b.legs", gi);
                            trade_legs(
                                inp,
                                acc,
                                kernel,
                                g,
                                r,
                                &mut apart,
                                (detail, g == 0, border),
                            );
                        },
                    )
                });
                legs.edge_amt = apart.edge_amt;
                legs.topo = apart.topo;
                legs.at_gateway = apart.at_gateway;
                legs.from_gateway = apart.from_gateway;
                legs.parts = apart.parts;
                legs.posts.append(&mut apart.posts);
            }
            let _span = timing::span("t2b.moves", gi);
            goods_moves(acc, np, ng, inventory, goods_t, legs, stock);
        });
    drop(goods_span);
    if let Some(paths) = &net.sea_paths {
        let _span = timing::span("t2b.sea", NONE);
        // each good's sea zones are those of the legs its kernel was built on (ADR 0655)
        let on_bulk: Vec<bool> = (0..sc.sourced.len())
            .map(|g| {
                net.bulk
                    .as_ref()
                    .is_some_and(|b| b.classes[usize::from(w.trade.theta_class[g])])
            })
            .collect();
        let price: Vec<&[T]> = sc.columns.iter().map(|c| &c.price[..]).collect();
        sc.flows
            .record_sea(kernel, paths, &on_bulk, &inp.weight, &price, &sc.sourced);
    }
    let moves_span = timing::span("t2b.apply", NONE);
    {
        let _span = timing::span("t2b.put", NONE);
        w.ledger.put_columns(&w.scratch.stock);
    }
    let sourced = std::mem::take(&mut w.scratch.sourced);
    let mut payments = std::mem::take(&mut w.scratch.payments);
    for (g, (r, legs)) in sourced.iter().zip(&payments).enumerate() {
        for d in 0..np {
            w.scratch.dispatched[d * ng + g] = r.shipped[d];
        }
        w.scratch.dispatch_made[g] = legs.made;
        w.scratch.dispatch_due[g] = r.selected - r.lost;
        w.scratch.dispatch_scale[g] = r.shipped.iter().copied().sum::<T>()
            + r.arrive.iter().flatten().map(|a| a[0] + a[1]).sum::<T>();
    }
    let pushes: Vec<&[Push<T>]> = payments.iter().map(|p| &p.pushes[..]).collect();
    w.pipeline.push_all(&pushes);
    drop(moves_span);
    // every good's buyers' payments, then its legs; nothing above reads money
    {
        let _span = timing::span("t2b.post", NONE);
        if detail {
            let mut blocks: Vec<&mut Vec<Entry>> =
                payments.iter_mut().map(|p| &mut p.entries).collect();
            w.ledger.post_blocks(&mut blocks, &mut w.scratch.post);
        } else {
            let sc = &mut w.scratch;
            net_legs(
                lay,
                &payments,
                &mut sc.buyer_tot,
                &mut sc.edge_tot,
                &mut sc.netted,
            );
            w.ledger.post_blocks(&mut [&mut sc.netted], &mut sc.post);
        }
    }
    // the shadows after the ledger, every good's postings in good order
    for p in payments.iter_mut().flat_map(|p| p.posts.drain(..)) {
        p.apply(w);
    }
    let _transit = timing::span("t2b.transit", NONE);
    // each transit account is brought to the goods now in flight: the losses melt what it
    // holds beyond them, selection adds what they hold beyond it
    let in_flight = w.pipeline.in_flight_cached();
    for (g, &transit) in acc.transit.iter().enumerate() {
        let held = GoodsTangents::held(w.goods_t.as_ref(), transit, g, w.ledger.goods(transit, g));
        let change = in_flight[g] - held;
        adjust_stock(&mut w.ledger, transit, g, change.value());
        if let Some(s) = w.goods_t.as_mut() {
            s.create(transit, g, change);
        }
        w.scratch.dispatch_made[g] += change;
    }
    w.scratch.sourced = sourced;
    w.scratch.payments = payments;
}

/// Chunk of buyers or legs summed over goods in one task by [`net_legs`].
const NET_CHUNK: usize = 1 << 12;

/// `out[j] = sum over goods of column(good)[lo + j]` for the chunk starting at `lo`; the sum of
/// a leg's rounded amounts is asserted to fit `i64`.
fn sum_columns(out: &mut [i64], lo: usize, columns: &[&[i64]]) {
    out.fill(0);
    for col in columns {
        for (t, &x) in out.iter_mut().zip(&col[lo..]) {
            *t = t.checked_add(x).expect("netted leg overflows i64");
        }
    }
}

/// Netted T2b journal (RFC 0316): the goods' rounded payments summed per buyer and per network
/// leg, as one entry each with a non-zero total, purchases in buyer order (province by province,
/// enterprises then pops) and then trade and tariff legs in the network's leg order. Sums of
/// rounded amounts, so every balance equals the per-leg posting's.
fn net_legs<T: Real>(
    lay: &Layout,
    payments: &[Payments<T>],
    buyer_tot: &mut Vec<i64>,
    edge_tot: &mut Vec<i64>,
    out: &mut Vec<Entry>,
) {
    out.clear();
    let Some(first) = payments.first() else {
        return;
    };
    let acc = &lay.accounts;
    let n_pops = acc.pop.len();
    let buyers: Vec<&[i64]> = payments.iter().map(|p| &p.buyer_amt[..]).collect();
    buyer_tot.resize(buyers[0].len(), 0);
    buyer_tot
        .par_chunks_mut(NET_CHUNK)
        .enumerate()
        .for_each(|(k, t)| sum_columns(t, k * NET_CHUNK, &buyers));
    for d in 0..acc.market.len() {
        let market = acc.market[d];
        let ents = lay.enterprises(d).map(|e| (acc.enterprise[e], n_pops + e));
        let pops = lay.pops(d).map(|k| (acc.pop[k], k));
        for (account, i) in ents.chain(pops) {
            if buyer_tot[i] != 0 {
                out.push(Entry {
                    flow: PURCHASE,
                    from: account,
                    to: market,
                    amount: buyer_tot[i],
                });
            }
        }
    }
    let edges: Vec<&[i64]> = payments.iter().map(|p| &p.edge_amt[..]).collect();
    assert!(
        edges.iter().all(|e| e.len() == first.topo.len()),
        "goods differ in network legs"
    );
    edge_tot.resize(first.topo.len(), 0);
    edge_tot
        .par_chunks_mut(NET_CHUNK)
        .enumerate()
        .for_each(|(k, t)| sum_columns(t, k * NET_CHUNK, &edges));
    for (&(flow, from, to), &amount) in first.topo.iter().zip(edge_tot.iter()) {
        if amount != 0 {
            out.push(Entry {
                flow,
                from,
                to,
                amount,
            });
        }
    }
}

/// T2b's goods moves of one traded good on its ledger column, buyer by buyer in destination
/// order: home purchases now (households consume what they hold), shipments queued for the
/// pipeline in `legs.pushes`, then what leaves each origin market beyond its home sales and
/// its carried stock into transit. Sets `legs.made`, the goods selection created.
#[allow(clippy::too_many_arguments)]
fn goods_moves<T: Real>(
    acc: &Accounts,
    np: usize,
    ng: usize,
    inventory: &[T],
    goods_t: Option<&GoodsTangents<T>>,
    legs: &mut Payments<T>,
    stock: &mut GoodColumn,
) {
    let g = stock.good();
    let transit = acc.transit[g];
    let zero = T::cst(0.0);
    let mut made = zero;
    let mut first = 0;
    legs.pushes.clear();
    for d in 0..np {
        let market = acc.market[d];
        // the market's holding with its tangents as this province's moves change it
        let mut held = GoodsTangents::held(goods_t, market, g, stock.goods(market));
        // buyers at d: home purchases now, shipments into the pipeline
        let end = legs.order_ends[d] as usize;
        for o in &legs.orders[first..end] {
            let shipped = o
                .home_shipped
                .min(held)
                .with_value(o.home_shipped.value().min(stock.goods(market)));
            if shipped.value() > 0.0 {
                stock.ship(market, o.account, shipped.value());
                held = (held - shipped).with_value(stock.goods(market));
                let home = if shipped.value() == o.home_shipped.value() {
                    o.home
                } else {
                    o.home * (shipped / o.home_shipped)
                };
                let change = home - shipped;
                if change.value() >= 0.0 {
                    stock.create(o.account, change.value());
                } else {
                    stock.destroy(o.account, -change.value());
                }
                made += change;
                if T::TANGENTS {
                    legs.posts.push(Post::Ship(market, o.account, g, shipped));
                    legs.posts.push(Post::Create(o.account, g, change));
                }
                if o.household {
                    // pops hold nothing between purchases, so they consume what they hold:
                    // `home` itself can differ from it by the rounding of the adjustment
                    let there = stock.goods(o.account);
                    stock.destroy(o.account, there);
                    if T::TANGENTS {
                        let before = GoodsTangents::held(goods_t, o.account, g, 0.0);
                        let all = (before + shipped + change).with_value(there);
                        legs.posts.push(Post::Destroy(o.account, g, all));
                    }
                }
            }
            for (slot, &units) in o.slots.iter().enumerate() {
                if units.value() > 0.0 {
                    legs.pushes.push((slot as u8 + 1, o.buyer as u32, units));
                }
            }
        }
        first = end;
        // what leaves the origin market beyond its home sales and its carried stock
        let carried = inventory[d * ng + g];
        let x = (held - carried)
            .max(zero)
            .with_value((stock.goods(market) - carried.value()).max(0.0));
        if x.value() > 0.0 {
            stock.ship(market, transit, x.value());
            if T::TANGENTS {
                legs.posts.push(Post::Ship(market, transit, g, x));
            }
        }
    }
    legs.made = made;
}

/// The exchange rates of the dispatch under the currency layer (RFC 0366): the kernel works in
/// the numeraire, so each leg's value is divided by the rate of the currency it is paid in.
struct Border<'a> {
    cur: &'a crate::currency::Currencies,
    /// Rate of each province's currency.
    prov: Vec<f64>,
    /// Currency of each gateway.
    gate_cur: Vec<u32>,
}

impl<'a> Border<'a> {
    fn new(cur: &'a crate::currency::Currencies, net: &ceteris_trade::Network) -> Self {
        let cur_of = |c: u16| cur.of_country[usize::from(c)];
        let gate_cur: Vec<u32> = net.gateway_country.iter().map(|&c| cur_of(c)).collect();
        Self {
            cur,
            prov: net
                .province_country
                .iter()
                .map(|&c| cur.e[cur_of(c) as usize])
                .collect(),
            gate_cur,
        }
    }
}

/// The money legs of good `g`'s dispatch `r` in minor units, rounded half to even per leg,
/// as ledger entries in payment order, after the buyers' ([`buyer_orders`]): destinations
/// pay origins and their gateways, each gateway splits what it takes in over the legs that
/// fed it ([`split`]), so it pays out exactly that, and destinations pay tariffs to their
/// country's rebate account. In detail mode zero amounts are left out, as `pay` leaves them;
/// otherwise every leg's amount goes to `edge_amt` in the order the network fixes, the same
/// for every good, and `topo` (when `topo` is set) names the legs.
#[allow(clippy::too_many_arguments)]
fn trade_legs<T: Real>(
    inp: &EconInputs,
    acc: &Accounts,
    kernel: &Kernel,
    g: usize,
    r: &Sourced<T>,
    p: &mut Payments<T>,
    (detail, topo, border): (bool, bool, Option<&Border>),
) {
    let (np, ng) = (kernel.n_provinces(), kernel.n_gateways());
    let e_prov = |d: usize| border.map_or(1.0, |b| b.prov[d]);
    let gk = kernel.good(g);
    let (entries, edge_amt, legs_of) = (&mut p.entries, &mut p.edge_amt, &mut p.topo);
    let posts = &mut p.posts;
    edge_amt.clear();
    legs_of.clear();
    // a leg's amount in minor units, its tangents (the rounding held) posted beside it
    let mut leg = |flow: Flow, from: AccountId, to: AccountId, amount: i64, value: T| {
        if T::TANGENTS {
            posts.push(Post::Money(from, to, value));
        }
        if detail {
            if amount != 0 {
                entries.push(Entry {
                    flow,
                    from,
                    to,
                    amount,
                });
            }
        } else {
            edge_amt.push(amount);
            if topo {
                legs_of.push((flow, from, to));
            }
        }
    };
    for o in 0..np {
        let lo = gk.domestic.offsets[o] as usize;
        for (j, e) in gk.domestic.row(o).iter().enumerate() {
            let value = r.domestic_value[lo + j] / e_prov(o);
            let (from, to) = (acc.market[e.col as usize], acc.market[o]);
            leg(TRADE, from, to, to_minor(value.value()), value);
        }
    }
    p.at_gateway.clear();
    p.at_gateway.resize(ng, 0);
    // what each gateway takes in, with tangents; split over its legs as `split` splits the
    // minor units, each part's tangent its weight's share of the total's. The tangent carriers
    // keep numeraire values, since a product's tangent reads its factors' values
    let mut at_t = vec![T::cst(0.0); if T::TANGENTS { ng } else { 0 }];
    for d in 0..np {
        let lo = gk.access.offsets[d] as usize;
        for (j, e) in gk.access.row(d).iter().enumerate() {
            let b = e.col as usize;
            let value = r.access_in_value[lo + j] / e_prov(d);
            let amount = to_minor(value.value());
            leg(TRADE, acc.market[d], acc.gateway[b], amount, value);
            p.at_gateway[b] += amount;
            if T::TANGENTS {
                at_t[b] += value;
            }
        }
    }
    let share = |total: T, w: T, sum: T| {
        if T::TANGENTS && sum.value() > 0.0 {
            total * w / sum
        } else {
            T::cst(0.0)
        }
    };
    p.from_gateway.clear();
    p.from_gateway.resize(ng, 0);
    let mut from_t = vec![T::cst(0.0); if T::TANGENTS { ng } else { 0 }];
    for b in 0..ng {
        let legs = kernel.crossings_by_target().column(b);
        let weights = legs
            .iter()
            .map(|&(_, j)| r.crossing_value[j as usize].value());
        split(p.at_gateway[b], weights, &mut p.parts);
        let sum: T = if T::TANGENTS {
            legs.iter()
                .map(|&(_, j)| r.crossing_value[j as usize])
                .sum()
        } else {
            T::cst(0.0)
        };
        for (&(a, j), &part) in legs.iter().zip(p.parts.iter()) {
            let a = a as usize;
            let part_t = if T::TANGENTS {
                share(
                    at_t.get(b).copied().unwrap_or_default(),
                    r.crossing_value[j as usize],
                    sum,
                )
            } else {
                T::cst(0.0)
            };
            match border {
                Some(bd) if bd.gate_cur[b] != bd.gate_cur[a] => {
                    // the destination gateway pays its financier, the origin's pays the origin
                    // gateway the converted amount
                    let (from, to) = (bd.gate_cur[b], bd.gate_cur[a]);
                    let got = bd.cur.convert(from, to, part);
                    let got_t = part_t * (bd.cur.e[from as usize] / bd.cur.e[to as usize]);
                    leg(
                        TRADE,
                        acc.gateway[b],
                        bd.cur.financier[from as usize],
                        part,
                        part_t,
                    );
                    leg(
                        TRADE,
                        bd.cur.financier[to as usize],
                        acc.gateway[a],
                        got,
                        got_t,
                    );
                    p.from_gateway[a] += got;
                    if T::TANGENTS {
                        from_t[a] += got_t;
                    }
                }
                _ => {
                    leg(TRADE, acc.gateway[b], acc.gateway[a], part, part_t);
                    p.from_gateway[a] += part;
                    if T::TANGENTS {
                        from_t[a] += part_t;
                    }
                }
            }
        }
    }
    for a in 0..ng {
        let legs = kernel.access_by_gateway().column(a);
        let weights = legs
            .iter()
            .map(|&(_, j)| r.access_out_value[j as usize].value());
        split(p.from_gateway[a], weights, &mut p.parts);
        let sum: T = if T::TANGENTS {
            legs.iter()
                .map(|&(_, j)| r.access_out_value[j as usize])
                .sum()
        } else {
            T::cst(0.0)
        };
        for (&(o, j), &part) in legs.iter().zip(p.parts.iter()) {
            let part_t = if T::TANGENTS {
                share(
                    from_t.get(a).copied().unwrap_or_default(),
                    r.access_out_value[j as usize],
                    sum,
                )
            } else {
                T::cst(0.0)
            };
            leg(TRADE, acc.gateway[a], acc.market[o as usize], part, part_t);
        }
    }
    for d in 0..np {
        let rebate = acc.rebate[inp.country_of(d)];
        let value = r.tariff[d] / e_prov(d);
        leg(
            TARIFF,
            acc.market[d],
            rebate,
            to_minor(value.value()),
            value,
        );
    }
}

/// The currency of each province, 0 for all without the currency layer, and how many there are.
fn currency_groups(w: &EconWorld) -> (Vec<usize>, usize) {
    match &w.currencies {
        None => (vec![0; w.inputs.n_provinces()], 1),
        Some(c) => (
            (0..w.inputs.n_provinces())
                .map(|i| c.of_country[w.inputs.country_of(i)] as usize)
                .collect(),
            c.e.len(),
        ),
    }
}

/// The local-price index of each currency's cells: the world price index's weighted mean over
/// the cells of its provinces, in cell order.
fn local_indices(w: &EconWorld, group: &[usize], n: usize) -> Vec<f64> {
    let ng = w.inputs.n_goods();
    let (mut num, mut den) = (vec![0.0; n], vec![0.0; n]);
    for (c, (&a, &p)) in w
        .layout
        .index_weights
        .iter()
        .zip(&w.price_index)
        .enumerate()
    {
        if p.is_finite() {
            num[group[c / ng]] += a * p;
            den[group[c / ng]] += a;
        }
    }
    num.iter().zip(&den).map(|(n, d)| n / d).collect()
}

/// The anchor's index under the E3 package (trade SPEC, Money-anchored rule), one per currency:
/// the level of the last repricing moved by the base-weight-by-last-price weighted mean log
/// change over cells bought at both repricings. Traded cells with a finite buyer price are
/// bought, local cells when they sold; a price nobody pays does not move the index.
fn chained_index(w: &mut EconWorld, group: &[usize], n: usize) -> Vec<f64> {
    let ng = w.inputs.n_goods();
    let traded = w.inputs.goods.traded;
    let bought: Vec<bool> = (0..w.price_index.len())
        .map(|c| w.price_index[c].is_finite() && (c % ng < traded || w.markets.sales[c] > 0.0))
        .collect();
    let levels = match &w.anchor_chain {
        None => local_indices(w, group, n),
        Some(prev) => {
            let before = match &w.currencies {
                Some(c) => c.chain_level.clone(),
                None => vec![prev.level],
            };
            let (mut num, mut den) = (vec![0.0; n], vec![0.0; n]);
            for (c, &now) in bought.iter().enumerate() {
                if now && prev.bought[c] {
                    let share = w.layout.index_weights[c] * prev.price[c];
                    num[group[c / ng]] += share * libm::log(w.price_index[c] / prev.price[c]);
                    den[group[c / ng]] += share;
                }
            }
            (0..n)
                .map(|g| before[g] * libm::exp(if den[g] > 0.0 { num[g] / den[g] } else { 0.0 }))
                .collect()
        }
    };
    w.anchor_chain = Some(crate::world::AnchorChain {
        price: w.price_index.clone(),
        bought,
        level: levels[0],
    });
    if let Some(c) = &mut w.currencies {
        c.chain_level = levels.clone();
    }
    levels
}

/// Re-takes the money anchor's I0 and M0 of the currencies `which` at the current index and
/// money, as at a money edit (trade SPEC, Money-anchored rule; ADR 0675 at a union entry);
/// nothing before the anchor's first repricing, which takes them.
pub(crate) fn retake_money_anchor(w: &mut EconWorld, which: &[usize]) {
    let Some(a) = w.trade.anchor else {
        return;
    };
    if w.currencies
        .as_ref()
        .is_none_or(|c| c.base_index.is_empty())
    {
        return;
    }
    let (group, n) = currency_groups(w);
    let index = if a.e3 {
        w.currencies.as_ref().expect("checked").chain_level.clone()
    } else {
        local_indices(w, &group, n)
    };
    let c = w.currencies.as_mut().expect("checked");
    for &g in which {
        c.base_index[g] = index[g];
        c.base_money[g] = -crate::world::to_numeraire_wide(w.ledger.money_wide(c.mint[g]));
    }
}

/// kappa_m (ln(I / I0) - ln(M / M0)) of each province's currency (ADR 0338; ADR 0404: each
/// currency anchors on its own money stock and local index), kappa_m as run (#1052).
fn anchor_nominal(w: &mut EconWorld, a: &ceteris_trade::PriceAnchor) -> Vec<f64> {
    let (group, n) = currency_groups(w);
    let index = if a.e3 {
        chained_index(w, &group, n)
    } else {
        local_indices(w, &group, n)
    };
    let money: Vec<f64> = match &w.currencies {
        Some(c) => c
            .mint
            .iter()
            .map(|&m| -crate::world::to_numeraire_wide(w.ledger.money_wide(m)))
            .collect(),
        None => vec![w.money_issued()],
    };
    let base: Vec<(f64, f64)> = match &mut w.currencies {
        Some(c) => {
            if c.base_index.is_empty() {
                (c.base_index, c.base_money) = (index.clone(), money.clone());
            }
            c.base_index
                .iter()
                .copied()
                .zip(c.base_money.iter().copied())
                .collect()
        }
        None => vec![*w.anchor_base.get_or_insert((index[0], money[0]))],
    };
    let kappa_m = w.layout.nominal_gain;
    let per_currency: Vec<f64> = (0..n)
        .map(|g| kappa_m * (libm::log(index[g] / base[g].0) - libm::log(money[g] / base[g].1)))
        .collect();
    group.iter().map(|&g| per_currency[g]).collect()
}

/// T4: the stock-flow price rule with expected inflation on every active market (cells
/// without a market keep their price, which nothing reads), then the update of expected
/// inflation from the world price index (ADR 0019).
pub fn reprice(w: &mut EconWorld) {
    if let Some(a) = w.trade.anchor {
        let nominal = anchor_nominal(w, &a);
        let rate = province_rates(&w.currencies, &w.inputs);
        let lay = &w.layout;
        w.markets.reprice_anchored(
            &w.trade,
            &a,
            &nominal,
            &rate,
            &lay.anchor_gain_cap,
            &lay.good_gain_cap,
            &lay.inventory_gain,
        );
        w.update_expectation();
        return;
    }
    reprice_rule(w);
}

/// T4 without the money anchor, which a gradient run has off ([`EconWorld::lift`]).
pub fn reprice_rule<T: Real>(w: &mut EconWorld<T>) {
    let gain = T::csts(&w.layout.price_gain);
    let stock_gain = T::csts(&w.layout.inventory_gain);
    let pi: Vec<T> = (0..w.inputs.n_provinces())
        .map(|i| w.expected_inflation_at(i))
        .collect();
    w.markets
        .reprice_with(&w.trade, &gain, &stock_gain, |i| pi[i]);
    w.update_expectation();
}

/// E4 (national ownership, owner 2026-10-25; limited liability of enterprises, owner
/// 2026-10-26; loss write-off, ADR 0112): every enterprise pays its balance into its country's
/// profit pool when the balance is positive and otherwise keeps it, so a loss stays with the
/// enterprise as retained losses, which later cash flow repays before anything is paid out;
/// every province market pays its signed cash flow (ADR 0112, Markets). Each country pays its
/// pool and its rebate account (tariffs) to its pops by population share N_k / N_c, so both
/// end the tick at zero. Each pool is one i128 sum, split once per tick by [`split`]: the
/// cumulative population shares of the country's pops in ID order rounded half to even, so the
/// parts add up to the pool exactly. With foreign owners (ADR 0310) the foreign-owned share f
/// of each positive enterprise payout goes to the world dividend account instead ([`split`]
/// of the payout by 1 - f and f), which pays each host's total over its owners' pools by its
/// parent vector before the pools pay their pops. Then the transfers of tick `tick`
/// ([`transfer`]), then [`write_off`]. Records each pop's income of the tick, and as each
/// enterprise's profit its balance before the payout (this tick's cash flow less any loss it
/// carries).
pub fn distribute<T: Real>(w: &mut EconWorld<T>, tick: u32) {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    // the pops' purchases have settled: what they receive from here to the next E3 is receipts
    if let Some(c) = &mut w.consumption {
        for (k, after) in c.after.iter_mut().enumerate() {
            *after = w.ledger.money(acc.pop[k]);
        }
    }
    let bt = &mut w.balance_t;
    let mut parts = Vec::new();
    let mut parts_t = Vec::new();
    let n_abroad = if acc.foreign.is_some() {
        inp.n_countries()
    } else {
        0
    };
    let mut abroad: Vec<i128> = vec![0; n_abroad];
    let mut abroad_t = vec![T::cst(0.0); if T::TANGENTS { n_abroad } else { 0 }];
    for i in 0..inp.n_provinces() {
        let c = inp.country_of(i);
        let pool = acc.dividend[c];
        for e in lay.enterprises(i) {
            let ent = acc.enterprise[e];
            let cash = w.ledger.money(ent);
            let cash_t = held_t(bt, ent, i128::from(cash));
            w.profit[e] = cash_t;
            let mut paid = cash.max(0);
            let paid_t = if cash > 0 { cash_t } else { T::cst(0.0) };
            if let Some(cells) = &w.state_cells {
                assert!(
                    !T::TANGENTS,
                    "state cells carry no tangents (lift rejects them)"
                );
                let state = cells.state_part(e, paid);
                pay(&mut w.ledger, DIVIDEND, ent, acc.government[c], state);
                paid -= state;
            }
            let f = inp.ent_foreign(e);
            match acc.foreign {
                Some(account) if paid > 0 && f > 0.0 => {
                    split(paid, [1.0 - f, f].into_iter(), &mut parts);
                    pay(&mut w.ledger, DIVIDEND, ent, pool, parts[0]);
                    let received = pay_across(
                        &mut w.ledger,
                        w.currencies.as_ref(),
                        FOREIGN_DIVIDEND,
                        ent,
                        account,
                        parts[1],
                    );
                    abroad[c] += i128::from(received);
                    if T::TANGENTS {
                        split_t(paid_t, &[T::cst(1.0 - f), T::cst(f)], &mut parts_t);
                        post_t(bt, ent, pool, parts_t[0]);
                        post_t(bt, ent, account, parts_t[1]);
                        abroad_t[c] += parts_t[1];
                    }
                }
                _ => {
                    pay(&mut w.ledger, DIVIDEND, ent, pool, paid);
                    post_t(bt, ent, pool, paid_t);
                }
            }
        }
        let market = acc.market[i];
        let wide = w.ledger.money_wide(market);
        let cash = i64::try_from(wide).unwrap_or_else(|_| {
            overflow("ledger overflow: a market's cash beyond one payment".into())
        });
        pay(&mut w.ledger, DIVIDEND, market, pool, cash);
        let cash_t = held_t(bt, market, wide);
        post_t(bt, market, pool, cash_t);
    }
    if let Some(account) = acc.foreign {
        for (h, &total) in abroad.iter().enumerate().filter(|(_, x)| **x > 0) {
            let owners = &inp.countries.owners[h];
            split(total, owners.iter().copied(), &mut parts);
            if T::TANGENTS {
                let weights: Vec<T> = owners.iter().map(|&o| T::cst(o)).collect();
                split_t(abroad_t[h], &weights, &mut parts_t);
            }
            for (o, &part) in parts.iter().enumerate() {
                pay_across(
                    &mut w.ledger,
                    w.currencies.as_ref(),
                    FOREIGN_DIVIDEND,
                    account,
                    acc.dividend[o],
                    part,
                );
                if T::TANGENTS {
                    post_t(bt, account, acc.dividend[o], parts_t[o]);
                }
            }
        }
    }
    if let Some(government) = &mut w.fiscal {
        assert!(
            !T::TANGENTS,
            "fiscal policy carries no tangents (lift rejects it)"
        );
        for (c, (&pool, &gov)) in acc.dividend.iter().zip(&acc.government).enumerate() {
            let base = if lay.country_pops[c].is_empty() {
                0
            } else {
                w.ledger.money_wide(pool).max(0)
            };
            let tax = government.corporate_tax(c, base);
            let tax = i64::try_from(tax)
                .unwrap_or_else(|_| overflow("ledger overflow: corporate tax beyond i64".into()));
            pay(&mut w.ledger, TAX, pool, gov, tax);
        }
    }
    for (c, pops) in lay.country_pops.iter().enumerate() {
        for (flow, payer) in [(DIVIDEND, acc.dividend[c]), (REBATE, acc.rebate[c])] {
            // the pool by dividend share (by wealth, ADR 0104), the rebate by population
            let weights = pops.iter().map(|&k| {
                let k = k as usize;
                if flow == DIVIDEND && !inp.pops.dividend.is_empty() {
                    inp.pops.dividend[k]
                } else {
                    inp.pops.population[k]
                }
            });
            let total = w.ledger.money_wide(payer);
            split(total, weights.clone(), &mut parts);
            if T::TANGENTS {
                let weights: Vec<T> = weights.map(T::cst).collect();
                split_t(held_t(bt, payer, total), &weights, &mut parts_t);
            }
            for (j, (&k, &part)) in pops.iter().zip(parts.iter()).enumerate() {
                pay(&mut w.ledger, flow, payer, acc.pop[k as usize], part);
                let paid = &mut w.scratch.income_paid[k as usize];
                *paid = (paid.checked_add(part))
                    .unwrap_or_else(|| overflow("ledger overflow: income paid beyond i64".into()));
                if T::TANGENTS {
                    post_t(bt, payer, acc.pop[k as usize], parts_t[j]);
                    w.scratch.income_t[k as usize] += parts_t[j].tangent();
                }
            }
        }
    }
    transfer(w, tick);
    let income: Vec<T> = (0..w.income.len()).map(|k| w.income_paid(k)).collect();
    w.income = income;
    write_off(w);
}

/// The balance of `a`, `minor` units in the ledger, with its tangents from `shadow`.
fn held_t<T: Real>(shadow: &Option<BalanceTangents<T>>, a: AccountId, minor: i128) -> T {
    BalanceTangents::held(shadow.as_ref(), a, to_numeraire_wide(minor))
}

/// Posts the tangents of a payment of `x` to `shadow`, if any.
fn post_t<T: Real>(shadow: &mut Option<BalanceTangents<T>>, from: AccountId, to: AccountId, x: T) {
    if let Some(m) = shadow {
        m.transfer(from, to, x);
    }
}

/// The tangents of [`split`] and [`largest_remainder`]: `total` in parts `total * w / sum`,
/// the rounding held; the last part takes everything without a positive sum, as in [`split`].
fn split_t<T: Real>(total: T, weights: &[T], out: &mut Vec<T>) {
    out.clear();
    let sum: T = weights.iter().copied().sum();
    let n = weights.len();
    out.extend(weights.iter().enumerate().map(|(j, &w)| {
        if sum.value() > 0.0 {
            total * w / sum
        } else if j + 1 == n {
            total
        } else {
            T::cst(0.0)
        }
    }));
}

/// Months of the half-life with which the observed transfer path fades after 2024 (ADR 0100:
/// ten years; not tuned).
pub const TRANSFER_HALF_LIFE: f64 = 120.0;

/// Country `c`'s transfer ratio rho_c, minus its current account over its GDP, at tick `tick`
/// under `mode` (ADRs 0100, 0315, S22): the 2000 ratio (`FixedShares`), the ratio of the tick's
/// year 2000 + tick / 12 (`ObservedPath`), which after the last year fades as rho_c(2024)
/// 2^-((tick - 299) / 120), or 0 (`Off`, or inputs without ratios).
pub fn transfer_share(inp: &EconInputs, mode: Transfers, c: usize, tick: u32) -> f64 {
    let countries = &inp.countries;
    match mode {
        Transfers::Off => 0.0,
        Transfers::FixedShares => countries.transfer.get(c).copied().unwrap_or(0.0),
        Transfers::ObservedPath => {
            if countries.transfer_path.is_empty() {
                return 0.0;
            }
            let path = &countries.transfer_path[c];
            let year = tick as usize / 12;
            if year < TRANSFER_YEARS {
                path[year]
            } else {
                let last = (TRANSFER_YEARS * 12 - 1) as f64;
                path[TRANSFER_YEARS - 1]
                    * libm::exp2(-(f64::from(tick) - last) / TRANSFER_HALF_LIFE)
            }
        }
    }
}

/// Fails if the step to tick `tick` reads a pack table keyed by calendar date (ADR 0241): a
/// default run reads dates at t0 only. The one such read is the observed transfer path, by
/// year, under S22 `ObservedPath` (a lab setting, [`transfer_share`]), and only in a world
/// whose transfers are on ([`transfer`] returns first otherwise).
pub fn check_calendar_blind(
    inp: &EconInputs,
    params: &EconParams,
    tick: u32,
) -> Result<(), ReplayError> {
    let observed = params.transfers == Transfers::ObservedPath
        && crate::world::transfers_on(inp, params)
        && !inp.countries.transfer_path.is_empty();
    check_table_read("transfer_path", observed, tick)
}

/// E4 transfers (ADR 0100 as amended by ADRs 0299, 0300, 0315 and 0318 to 0321): each country's D_c =
/// (rho_c - rho_bar) Y_c, Y_c its pops' income of the previous tick (`EconWorld::income`; the
/// tick's own where the world has none, at the first tick of a data-state start) and rho_bar =
/// sum_c rho_c Y_c / Y, Y = sum_c Y_c, so the transfers net to zero. With s_c = D_c / Y, each
/// paying country (s_c < 0) puts round_half_even(|s_c| Y) minor units into the world transfer
/// account, its pops in proportion to the income credited to them this tick; the account pays
/// their total out over the receiving countries in proportion to s_c, and each over its pops the
/// same way ([`split`]), so it ends at zero. Nothing without the account
/// (`world::transfers_on`).
pub fn transfer<T: Real>(w: &mut EconWorld<T>, tick: u32) {
    let Some(account) = w.layout.accounts.transfer else {
        return;
    };
    if w.params.transfers == Transfers::Off {
        return;
    }
    let income_k: Vec<T> =
        if fixed_sum(&w.income.iter().map(|x| x.value()).collect::<Vec<_>>()) > 0.0 {
            w.income.clone()
        } else {
            (0..w.scratch.income_paid.len())
                .map(|k| w.income_paid(k))
                .collect()
        };
    // the tangents of the weights by income paid: a pop's income where positive
    let weight_t: Vec<T> = if T::TANGENTS {
        (0..w.scratch.income_paid.len())
            .map(|k| {
                if w.scratch.income_paid[k] > 0 {
                    w.income_paid(k)
                } else {
                    T::cst(0.0)
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let mode = w.params.transfers;
    let bt = &mut w.balance_t;
    let rate = |c: usize| {
        w.currencies
            .as_ref()
            .map_or(1.0, |cur| cur.e[cur.of_country[c] as usize])
    };
    // in the numeraire: the incomes are in each country's currency; the tangents beside the
    // values, which a sum's order does not change
    let national: Vec<f64> = lay
        .country_pops
        .iter()
        .enumerate()
        .map(|(c, pops)| {
            rate(c)
                * fixed_sum(
                    &pops
                        .iter()
                        .map(|&k| income_k[k as usize].value())
                        .collect::<Vec<_>>(),
                )
        })
        .collect();
    let world = fixed_sum(&national);
    let rho: Vec<f64> = (0..inp.n_countries())
        .map(|c| transfer_share(inp, mode, c, tick))
        .collect();
    let weighted: Vec<f64> = rho.iter().zip(&national).map(|(r, y)| r * y).collect();
    let rho_bar = if world > 0.0 {
        fixed_sum(&weighted) / world
    } else {
        0.0
    };
    let share: Vec<f64> = (0..inp.n_countries())
        .map(|c| {
            if world > 0.0 {
                (rho[c] - rho_bar) * national[c] / world
            } else {
                0.0
            }
        })
        .collect();
    let (share_t, world_t): (Vec<T>, T) = if T::TANGENTS {
        let national_t: Vec<T> = lay
            .country_pops
            .iter()
            .enumerate()
            .map(|(c, pops)| {
                let sum: T = pops.iter().map(|&k| income_k[k as usize]).sum();
                (sum * T::cst(rate(c))).with_value(national[c])
            })
            .collect();
        let world_t = national_t.iter().copied().sum::<T>().with_value(world);
        let rho_bar_t = if world > 0.0 {
            let weighted: T = rho
                .iter()
                .zip(&national_t)
                .map(|(&r, &y)| T::cst(r) * y)
                .sum();
            (weighted / world_t).with_value(rho_bar)
        } else {
            T::cst(0.0)
        };
        let share_t = (0..inp.n_countries())
            .map(|c| {
                if world > 0.0 {
                    ((T::cst(rho[c]) - rho_bar_t) * national_t[c] / world_t).with_value(share[c])
                } else {
                    T::cst(0.0)
                }
            })
            .collect();
        (share_t, world_t)
    } else {
        (Vec::new(), T::cst(world))
    };
    let income = |k: u32| w.scratch.income_paid[k as usize].max(0) as f64;
    let income_t =
        |pops: &[u32]| -> Vec<T> { pops.iter().map(|&k| weight_t[k as usize]).collect() };
    let (mut parts, mut parts_t) = (Vec::new(), Vec::new());
    let mut paid: i128 = 0;
    let mut paid_t = T::cst(0.0);
    for (c, pops) in lay.country_pops.iter().enumerate() {
        if share[c] >= 0.0 || pops.is_empty() {
            continue;
        }
        let amount = to_minor(-share[c] * world);
        split(amount, pops.iter().map(|&k| income(k)), &mut parts);
        if T::TANGENTS {
            split_t(-share_t[c] * world_t, &income_t(pops), &mut parts_t);
        }
        let e_c = rate(c);
        for (j, (&k, &part)) in pops.iter().zip(parts.iter()).enumerate() {
            // the parts are numeraire; the pop pays its own currency
            let local = if e_c == 1.0 {
                part
            } else {
                (part as f64 / e_c).round_ties_even() as i64
            };
            paid += i128::from(pay_across(
                &mut w.ledger,
                w.currencies.as_ref(),
                TRANSFER,
                acc.pop[k as usize],
                account,
                local,
            ));
            if T::TANGENTS {
                post_t(bt, acc.pop[k as usize], account, parts_t[j]);
                paid_t += parts_t[j];
            }
        }
    }
    let receivers: Vec<usize> = (0..inp.n_countries())
        .filter(|&c| share[c] > 0.0 && !lay.country_pops[c].is_empty())
        .collect();
    let mut amounts = Vec::new();
    split(paid, receivers.iter().map(|&c| share[c]), &mut amounts);
    let mut amounts_t = Vec::new();
    if T::TANGENTS {
        let weights: Vec<T> = receivers.iter().map(|&c| share_t[c]).collect();
        split_t(paid_t, &weights, &mut amounts_t);
    }
    for (r, (&c, &amount)) in receivers.iter().zip(&amounts).enumerate() {
        let pops = &lay.country_pops[c];
        split(amount, pops.iter().map(|&k| income(k)), &mut parts);
        if T::TANGENTS {
            split_t(amounts_t[r], &income_t(pops), &mut parts_t);
        }
        for (j, (&k, &part)) in pops.iter().zip(parts.iter()).enumerate() {
            pay_across(
                &mut w.ledger,
                w.currencies.as_ref(),
                TRANSFER,
                account,
                acc.pop[k as usize],
                part,
            );
            if T::TANGENTS {
                post_t(bt, account, acc.pop[k as usize], parts_t[j]);
            }
        }
    }
}

/// An enterprise's loss cap read in its country's unit, `u` its unit factor (ADR 0713);
/// `i64::MAX`, write-offs off, stays off.
fn loss_cap(cap: i64, u: f64) -> i64 {
    if u == 1.0 || cap == i64::MAX {
        cap
    } else {
        (cap as f64 * u).round_ties_even() as i64
    }
}

/// The loss write-off of E4 (ADR 0112): per country, the excess of every enterprise's retained
/// loss over its cap (`Layout::ent_loss_cap`, times the country's unit factor) is written off against the country's pops in
/// proportion to their positive money, never taking a pop below zero. Where the pops hold less than the excess, what they hold is
/// written off, shared over the holders by their excess, and the rest stays with them. Both
/// sides are exact [`largest_remainder`] splits of one total per country, moved through the
/// country's profit pool account, which ends at zero. The total is an aggregate, kept `i128`
/// (ADR 0106); each part is bounded by its own weight, so it fits `i64`.
pub fn write_off<T: Real>(w: &mut EconWorld<T>) {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let bt = &mut w.balance_t;
    let unit = w.currencies.as_ref().map(|c| c.unit.as_slice());
    let mut holders: Vec<Vec<(AccountId, i64, T)>> = vec![Vec::new(); inp.n_countries()];
    for i in 0..inp.n_provinces() {
        let c = inp.country_of(i);
        let u = unit.map_or(1.0, |u| u[c]);
        for e in lay.enterprises(i) {
            let ent = acc.enterprise[e];
            let cash = w.ledger.money(ent);
            let cap = loss_cap(lay.ent_loss_cap[e], u);
            let excess = (-cash).saturating_sub(cap);
            if excess > 0 {
                let excess_t = if T::TANGENTS {
                    T::cst(-to_numeraire(cap)) - held_t(bt, ent, i128::from(cash))
                } else {
                    T::cst(0.0)
                };
                holders[c].push((ent, excess, excess_t));
            }
        }
    }
    let (mut weights, mut parts, mut parts_t) = (Vec::new(), Vec::new(), Vec::new());
    let mut weights_t: Vec<T> = Vec::new();
    for (c, holders) in holders.iter().enumerate().filter(|(_, h)| !h.is_empty()) {
        let pool = acc.dividend[c];
        let pops = &lay.country_pops[c];
        weights.clear();
        weights.extend(
            pops.iter()
                .map(|&k| w.ledger.money(acc.pop[k as usize]).max(0)),
        );
        let held: i128 = weights.iter().map(|&m| i128::from(m)).sum();
        let excess: i128 = holders.iter().map(|&(_, x, _)| i128::from(x)).sum();
        let total = held.min(excess);
        if total == 0 {
            continue;
        }
        let total_t = if T::TANGENTS {
            weights_t.clear();
            weights_t.extend(pops.iter().zip(&weights).map(|(&k, &m)| {
                if m > 0 {
                    held_t(bt, acc.pop[k as usize], i128::from(m))
                } else {
                    T::cst(0.0)
                }
            }));
            if held <= excess {
                weights_t.iter().copied().sum()
            } else {
                holders.iter().map(|&(_, _, x)| x).sum()
            }
        } else {
            T::cst(0.0)
        };
        largest_remainder(total, &weights, &mut parts);
        if T::TANGENTS {
            split_t(total_t, &weights_t, &mut parts_t);
        }
        for (j, (&k, &part)) in pops.iter().zip(parts.iter()).enumerate() {
            pay(&mut w.ledger, WRITE_OFF, acc.pop[k as usize], pool, part);
            if T::TANGENTS {
                post_t(bt, acc.pop[k as usize], pool, parts_t[j]);
            }
        }
        weights.clear();
        weights.extend(holders.iter().map(|&(_, x, _)| x));
        largest_remainder(total, &weights, &mut parts);
        if T::TANGENTS {
            weights_t.clear();
            weights_t.extend(holders.iter().map(|&(_, _, x)| x));
            split_t(total_t, &weights_t, &mut parts_t);
        }
        for (j, (&(account, _, _), &part)) in holders.iter().zip(parts.iter()).enumerate() {
            pay(&mut w.ledger, WRITE_OFF, pool, account, part);
            if T::TANGENTS {
                post_t(bt, pool, account, parts_t[j]);
            }
        }
    }
}

/// Splits `total` minor units over nonnegative `weights` (summing to at least `total`) by the
/// largest remainder: each part is the floor of its exact share, and the units left over go
/// one each to the largest remainders, ties to the first. The parts add up to `total`, and
/// none exceeds the ceiling of its share, so none exceeds its weight.
fn largest_remainder(total: i128, weights: &[i64], out: &mut Vec<i64>) {
    let sum: i128 = weights.iter().map(|&x| i128::from(x)).sum();
    assert!(
        (0..=sum).contains(&total),
        "largest remainder: total within the weights"
    );
    let (total_u, sum_u) = (total.unsigned_abs(), sum.unsigned_abs());
    out.clear();
    let mut remainders: Vec<(u128, usize)> = Vec::with_capacity(weights.len());
    for (j, &x) in weights.iter().enumerate() {
        let (q, r) = mul_div(
            u64::try_from(x).expect("nonnegative weight"),
            total_u,
            sum_u,
        );
        out.push(i64::try_from(q).expect("part within its weight"));
        remainders.push((r, j));
    }
    let left = total - out.iter().map(|&p| i128::from(p)).sum::<i128>();
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, j) in remainders
        .iter()
        .take(usize::try_from(left).expect("nonnegative"))
    {
        out[j] += 1;
    }
}

/// x t / s as (floor, remainder), exactly, for t <= s: binary long division over the bits of x,
/// the remainder kept below s, since x t can exceed `u128`.
fn mul_div(x: u64, t: u128, s: u128) -> (u64, u128) {
    if t == 0 {
        return (0, 0);
    }
    let (mut q, mut r) = (0u64, 0u128);
    for bit in (0..64).rev() {
        // r < s throughout, so each step subtracts s at most once and never overflows
        q <<= 1;
        if r >= s - r {
            r -= s - r;
            q |= 1;
        } else {
            r += r;
        }
        if (x >> bit) & 1 == 1 {
            if r >= s - t {
                r -= s - t;
                q += 1;
            } else {
                r += t;
            }
        }
    }
    (q, r)
}

/// System 223 (`specs/pop/SPEC.md`, RFC 0510): ageing, then education progression, on the
/// ageing tick (`Cadence::Annual { month: 0 }`), right before system 220. Persons only change
/// cells within their province. A no-op when population is off.
pub fn ageing(w: &mut EconWorld) {
    if let Some((d, cohorts)) = &mut w.pop {
        d.year(cohorts);
    }
}

/// System 220 (`specs/pop/SPEC.md`): mortality with disease's excess hazard, fertility and the
/// disease step, every tick; system 223 ages the cohorts before it on the ageing tick. Checks
/// each province's change against its births less deaths. A no-op when population is off.
pub fn demography(w: &mut EconWorld) {
    let Some((d, cohorts)) = &mut w.pop else {
        return;
    };
    let before = cohorts.province_totals();
    let extra = w.disease.as_ref().map(|(dis, cov)| dis.excess_q(cov));
    let flows = d.month_with(cohorts, extra.as_deref());
    if let Some((dis, cov)) = &mut w.disease {
        dis.step(cov);
    }
    let at = |v: &[u64], p: usize| i128::from(v.get(p).copied().unwrap_or(0));
    w.pop_drift = breach(&before, &cohorts.province_totals(), |p| {
        at(&flows.births, p) - at(&flows.deaths, p)
    });
}

/// The first province whose head count changed by other than `expected`, with the excess.
fn breach(before: &[u64], after: &[u64], expected: impl Fn(usize) -> i128) -> Option<(usize, i64)> {
    before
        .iter()
        .zip(after)
        .enumerate()
        .find_map(|(p, (&b, &a))| {
            let excess = i128::from(a) - i128::from(b) - expected(p);
            (excess != 0).then(|| (p, i64::try_from(excess).unwrap_or(i64::MAX)))
        })
}

/// System 227 (`specs/pop/SPEC.md`): internal migration and capped international admissions on
/// the cohort cells. A no-op when population or migration is off. Moves persons between
/// provinces only, so each province's change must equal its arrivals less departures. Wages
/// are compared in the numeraire, at each province's currency rate (ADR 0714).
pub fn migration(w: &mut EconWorld, tick: u32) {
    let rate = province_rates(&w.currencies, &w.inputs);
    let (Some((_, cohorts)), Some(m)) = (&mut w.pop, &mut w.migration) else {
        return;
    };
    let country: Vec<usize> = (0..w.inputs.n_provinces())
        .map(|i| w.inputs.country_of(i))
        .collect();
    let wage: Vec<f64> = if rate.is_empty() {
        w.wage.clone()
    } else {
        w.wage.iter().zip(&rate).map(|(&x, &e)| x * e).collect()
    };
    let before = cohorts.province_totals();
    let net = m.step(cohorts, &wage, &country, tick);
    let moved = breach(&before, &cohorts.province_totals(), |p| i128::from(net[p]));
    w.pop_drift = w.pop_drift.or(moved);
}

/// System 225 (`specs/pop/SPEC.md`, P4 C1 and C2): monthly split of the province wages over
/// sectors and skills and sector switching on them. A no-op when the wage grid is off.
pub fn wage_grid(w: &mut EconWorld) {
    if let Some(g) = &mut w.wage_grid {
        g.step(&w.wage);
    }
}

/// System 229 (`specs/pop/SPEC.md`, P4 D3): monthly settlement class step after migration. Class
/// counts follow the cohort totals per province; classes only trade persons among themselves.
/// Each class reads the province wage times its premium P213 at the country's income, which
/// moves with the person-weighted real wage (ADRs 0698, 0700). A no-op when settlement is off.
pub fn settlement(w: &mut EconWorld) {
    let (Some((_, cohorts)), true) = (&w.pop, w.settlement.is_some()) else {
        return;
    };
    let totals: Vec<u64> = (0..cohorts.n_provinces())
        .map(|p| {
            cohorts.counts()[p * crate::pop::CELLS..(p + 1) * crate::pop::CELLS]
                .iter()
                .sum()
        })
        .collect();
    let level = price_levels(w);
    let inp = &*w.inputs;
    let (mut num, mut den) = (vec![0.0; inp.n_countries()], vec![0.0; inp.n_countries()]);
    for (p, (&x, &n)) in w.wage.iter().zip(&totals).enumerate() {
        let c = inp.country_of(p);
        num[c] += x * n as f64;
        den[c] += n as f64;
    }
    let real: Vec<f64> = num
        .iter()
        .zip(&den)
        .zip(&level)
        .map(|((n, d), l)| n / d / l)
        .collect();
    let s = w.settlement.as_mut().expect("checked above");
    s.sync_totals(&totals);
    let premia = s.premia(&real);
    let wage: Vec<f64> = w
        .wage
        .iter()
        .enumerate()
        .flat_map(|(p, &x)| {
            let x = x.max(crate::settlement::WAGE_FLOOR);
            premia[inp.country_of(p)].map(|r| x * libm::exp(r))
        })
        .collect();
    s.step(&wage);
}

/// Each country's consumer price level: the consumption-weighted mean of its provinces' buyer
/// price indices, over the cells with a finite price. The level monetary policy reads (system
/// 230) and the P5a gate scores (ADR 0620).
pub fn price_levels(w: &EconWorld) -> Vec<f64> {
    let nc = w.inputs.n_countries();
    let ng = w.inputs.n_goods();
    let (mut num, mut den) = (vec![0.0; nc], vec![0.0; nc]);
    for (c, (&a, &p)) in w
        .layout
        .index_weights
        .iter()
        .zip(&w.price_index)
        .enumerate()
    {
        if p.is_finite() {
            let country = w.inputs.country_of(c / ng);
            num[country] += a * p;
            den[country] += a;
        }
    }
    num.iter().zip(&den).map(|(n, d)| n / d).collect()
}

/// Each country's real value added at this tick's employment and its potential, value added
/// at every enterprise's natural-rate employment L0 (ADR 0686), both under this tick's
/// productivity and capital. At L = L0 the production function gives A VA0 exactly.
pub fn output_and_potential(w: &EconWorld) -> (Vec<f64>, Vec<f64>) {
    let inp = &*w.inputs;
    let nc = inp.n_countries();
    let r = rho(w.seeds.param::<f64>("econ.sigma_fl", w.params.sigma_fl));
    let (mut output, mut potential) = (vec![0.0; nc], vec![0.0; nc]);
    for (e, &l) in w.employment.iter().enumerate() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        let (a, l0) = tech(inp, &w.scratch.drift, &w.scratch.cap, e);
        let va0 = inp.enterprises.va0[e];
        output[c] += value_added(a, va0, l0, inp.ent_s_l(e), r, l);
        potential[c] += a * va0;
    }
    (output, potential)
}

/// System 230 (`specs/money/SPEC.md`, P5 B1): monthly policy rate of each country's bank from
/// its price level and output gap. Reads the world, changes only the policy state and, with the
/// regime hazards on, appends each regime switch to the event log in country order (RFC 0509).
/// A no-op when monetary policy is off.
pub fn monetary(w: &mut EconWorld, ctx: &Ctx) {
    let Some(policy) = &w.monetary else {
        return;
    };
    let nc = policy.banks.len();
    let level = price_levels(w);
    let (output, potential) = output_and_potential(w);
    let reserves: Vec<f64> = (0..nc)
        .map(|c| {
            w.currencies
                .as_ref()
                .map_or(0.0, |cur| cur.reserves(&w.ledger, c))
        })
        .collect();
    if let Some(policy) = &mut w.monetary {
        policy.step(&level, &output, &potential);
        if policy.hazards.is_some() {
            let u: Vec<f64> = (0..nc)
                .map(|c| {
                    ctx.stream(crate::regime_hazard::KIND, EntityId(c as u32))
                        .uniform()
                })
                .collect();
            for (c, class) in policy.switch_regimes(&u, &reserves) {
                w.events.push(Event {
                    tick: ctx.tick,
                    system: ctx.system,
                    kind: crate::events::REGIME_SWITCH,
                    subject: EntityId(c as u32),
                    value: class.index() as f64,
                });
            }
        }
    }
}

/// System 232 (`specs/money/SPEC.md`, P5 C1; ADRs 0359 to 0363): monthly collection and
/// spending through each country's government account. The income and payroll base is the pops'
/// wage income (their province's wage bill by effective labour, as the E-step splits it), the
/// VAT base their spending; corporate tax was collected from the profit pool at E4
/// ([`distribute`]). Each of these taxes is taken from the pops of its base by
/// [`largest_remainder`] over their minor-unit amounts; any other instrument from pops by
/// population (#546). Spending is paid to pops by population and interest by dividend share
/// ([`split`], as the E4 payouts). The deficit leaves the account negative. A country without
/// pops has no base and no budget. A no-op when the fiscal system is off.
pub fn fiscal(w: &mut EconWorld) {
    use crate::fiscal::{CORPORATE, N_REVENUE, PAYROLL, PERSONAL_INCOME, VAT};
    let Some(government) = &mut w.fiscal else {
        return;
    };
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let (ng, n_pops) = (inp.n_goods(), inp.n_pops());
    let mut province_bill = vec![0.0; inp.n_provinces()];
    for (e, &p) in inp.enterprises.province.iter().enumerate() {
        province_bill[p as usize] += w.wage[p as usize] * w.employment[e];
    }
    let effective: Vec<f64> = (0..n_pops)
        .map(|k| w.params.edu_eff[usize::from(inp.pops.edu[k])] * w.employed[k])
        .collect();
    let mut province_effective = vec![0.0; inp.n_provinces()];
    for (k, &x) in effective.iter().enumerate() {
        province_effective[inp.pops.province[k] as usize] += x;
    }
    let wage_income: Vec<i64> = (0..n_pops)
        .map(|k| {
            let i = inp.pops.province[k] as usize;
            if province_effective[i] > 0.0 {
                to_minor(province_bill[i] * effective[k] / province_effective[i])
            } else {
                0
            }
        })
        .collect();
    let spending: Vec<i64> = w
        .scratch
        .pop_spend
        .chunks(ng)
        .map(|x| to_minor(x.iter().sum::<f64>()))
        .collect();
    let base = |amounts: &[i64], pops: &[u32]| -> i128 {
        pops.iter().map(|&k| i128::from(amounts[k as usize])).sum()
    };
    let bases: Vec<[Option<i128>; N_REVENUE]> = lay
        .country_pops
        .iter()
        .map(|pops| {
            if pops.is_empty() {
                return [Some(0); N_REVENUE];
            }
            let mut b = [None; N_REVENUE];
            b[PERSONAL_INCOME] = Some(base(&wage_income, pops));
            b[PAYROLL] = b[PERSONAL_INCOME];
            b[VAT] = Some(base(&spending, pops));
            b
        })
        .collect();
    let debt: Vec<i128> = (lay.accounts.government.iter())
        .map(|&a| -w.ledger.money_wide(a))
        .collect();
    let budgets = government.step(&bases, &debt);

    let acc = &lay.accounts;
    let (mut weights, mut parts) = (Vec::new(), Vec::new());
    for (c, (b, pops)) in budgets.iter().zip(&lay.country_pops).enumerate() {
        let gov = acc.government[c];
        for (tax, amounts) in [
            (b.revenue[PERSONAL_INCOME], &wage_income),
            (b.revenue[PAYROLL], &wage_income),
            (b.revenue[VAT], &spending),
        ] {
            weights.clear();
            weights.extend(pops.iter().map(|&k| amounts[k as usize]));
            largest_remainder(tax, &weights, &mut parts);
            for (&k, &part) in pops.iter().zip(&parts) {
                pay(&mut w.ledger, TAX, acc.pop[k as usize], gov, part);
            }
        }
        let other: i128 = (0..N_REVENUE)
            .filter(|&r| ![PERSONAL_INCOME, PAYROLL, VAT, CORPORATE].contains(&r))
            .map(|r| b.revenue[r])
            .sum();
        let population = pops.iter().map(|&k| inp.pops.population[k as usize]);
        let wealth = pops.iter().map(|&k| {
            let k = k as usize;
            if inp.pops.dividend.is_empty() {
                inp.pops.population[k]
            } else {
                inp.pops.dividend[k]
            }
        });
        split(other, population.clone(), &mut parts);
        for (&k, &part) in pops.iter().zip(&parts) {
            pay(&mut w.ledger, TAX, acc.pop[k as usize], gov, part);
        }
        split(b.spending, population, &mut parts);
        for (&k, &part) in pops.iter().zip(&parts) {
            pay(&mut w.ledger, GOV_TRANSFER, gov, acc.pop[k as usize], part);
        }
        split(b.interest, wealth, &mut parts);
        for (&k, &part) in pops.iter().zip(&parts) {
            pay(&mut w.ledger, GOV_INTEREST, gov, acc.pop[k as usize], part);
        }
    }
}

/// Pays the one-off transfers due ([`crate::fiscal::Government::one_off`], RFC 0481) from each
/// government account to its pops, split by population as the fiscal transfers are, and returns
/// each pop's part, which expected income leaves out (ADR 0711); `None` when none is due.
fn pay_one_offs<T: Real>(w: &mut EconWorld<T>) -> Option<Vec<i64>> {
    let g = w.fiscal.as_mut()?;
    if g.one_off.iter().all(|&x| x == 0) {
        return None;
    }
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let (mut got, mut parts) = (vec![0; inp.n_pops()], Vec::new());
    for (c, pops) in lay.country_pops.iter().enumerate() {
        let total = std::mem::take(&mut g.one_off[c]);
        let population = pops.iter().map(|&k| inp.pops.population[k as usize]);
        split(total, population, &mut parts);
        for (&k, &part) in pops.iter().zip(&parts) {
            pay(
                &mut w.ledger,
                ONE_OFF,
                acc.government[c],
                acc.pop[k as usize],
                part,
            );
            got[k as usize] = part;
        }
    }
    Some(got)
}

/// System 234 (P5 D1, ADR 0204, #534): each enterprise places its order and its pipeline
/// draws the goods it needs this tick from the enterprise's stocks, bought with its input
/// orders at E3 ([`demand`]); the work moves on by the covered share ([`crate::investment::fill`]) and
/// the goods drawn are destroyed as capital put in place. With the 7.4 order rule on, the rule
/// then adds the tick ([`investment_observation`]) to the quarter's sums (RFC 0477); system 243
/// ([`investment_order`]) refreshes the orders at the quarter's end. A no-op when capital is off.
pub fn investment(w: &mut EconWorld) {
    let Some(c) = &w.capital else {
        return;
    };
    let obs = c.rule.is_some().then(|| investment_observation(w));
    let c = w.capital.as_mut().expect("checked");
    let ng = w.inputs.n_goods();
    let (ledger, acc) = (std::cell::RefCell::new(&mut w.ledger), &w.layout.accounts);
    let work = c.invest(
        ng,
        |e, g| ledger.borrow().goods(acc.enterprise[e], g),
        |e, g, q| ledger.borrow_mut().destroy(acc.enterprise[e], g, q),
    );
    if let Some(obs) = obs {
        let capital: Vec<f64> = c.pipelines.iter().map(|p| p.capital()).collect();
        let rule = c.rule.as_mut().expect("checked");
        rule.step(&obs, &work, &capital);
    }
}

/// System 243 (`specs/money/SPEC.md`, RFC 0510): at a calendar quarter's end, after system 234,
/// the 7.4 order rule writes the next quarter's per-tick orders from the quarter's sums and each
/// country's area expected inflation over a year ([`OrderRule::refresh`], RFC 0477). A no-op
/// when the rule is off.
///
/// [`OrderRule::refresh`]: crate::investment_rule::OrderRule::refresh
pub fn investment_order(w: &mut EconWorld) {
    if !w.capital.as_ref().is_some_and(|c| c.rule.is_some()) {
        return;
    }
    let inp = &*w.inputs;
    let mut inflation = vec![0.0; inp.n_countries()];
    for i in 0..inp.n_provinces() {
        inflation[inp.country_of(i)] = 12.0 * w.expected_inflation_at(i);
    }
    let c = w.capital.as_mut().expect("checked");
    let rule = c.rule.as_mut().expect("checked");
    rule.refresh(&inflation, &mut c.order);
}

/// What the 7.4 order rule reads at system 234 (RFC 0477): each enterprise's profit in
/// numeraire, each pipeline's cost of a unit of capital at its province's buyer prices through
/// its mix (goods without a finite price left out), each country's real value added
/// ([`output_and_potential`]), its cost of capital at its policy rate and corporate tax rate
/// ([`crate::investment_rule::cost_of_capital`]; 0 for a system that is off).
pub fn investment_observation(w: &EconWorld) -> crate::investment_rule::Observation {
    let inp = &*w.inputs;
    let (nc, ng) = (inp.n_countries(), inp.n_goods());
    let c = w.capital.as_ref().expect("capital on");
    let unit_price = c
        .mix
        .iter()
        .enumerate()
        .map(|(j, mix)| {
            let i = inp.enterprises.province[j / c.classes] as usize;
            let price = &w.price_index[i * ng..(i + 1) * ng];
            mix.iter()
                .zip(price)
                .filter(|(_, p)| p.is_finite())
                .map(|(m, p)| m * p)
                .sum()
        })
        .collect();
    let cost = (0..nc)
        .map(|k| {
            let i = w.monetary.as_ref().map_or(0.0, |m| m.rates[k]);
            let tau = w.fiscal.as_ref().map_or(0.0, |g| {
                g.fiscal[k].instruments[crate::fiscal::CORPORATE].rate
            });
            crate::investment_rule::cost_of_capital(i, tau)
        })
        .collect();
    crate::investment_rule::Observation {
        profit: w.profit.clone(),
        unit_price,
        output: output_and_potential(w).0,
        cost,
    }
}

/// System 233 (`specs/money/SPEC.md`, P5 C3; ADRs 0278, 0640 to 0642): the energy wedges held at
/// their t0 rates, on one destination basis. Every buyer in a country, household or enterprise,
/// chose at the buyer price, market price plus the wedge ([`demand`], [`labour`]), and pays the
/// wedge on the units it bought this tick: of a local good the units an enterprise drew at E2
/// ([`produce`]) and the units each buyer took at clearing ([`clear`]), of a traded good the
/// delivered units of its order, home and pipeline ([`dispatch`]). So an import pays it and an
/// export does not. For each country and energy good the amount is the wedge times those units,
/// summed in province then buyer order and rounded half to even once, and [`split`] shares it over
/// the buyers by their units, the parts adding up to it exactly; an excise is paid to the country's
/// government account under TAX, a subsidy from it under GOV_TRANSFER (ADR 0360). A pop's part
/// settles its purchases, so it moves the consumption rule's carried balance `A`, not its next
/// receipts (RFC 0480). A no-op when the energy policy is off.
pub fn energy_policy(w: &mut EconWorld) {
    let Some(policy) = &w.energy else {
        return;
    };
    let (inp, lay, sc) = (&*w.inputs, &*w.layout, &w.scratch);
    let (nt, acc) = (inp.goods.traded, &lay.accounts);
    let (mut buyers, mut parts) = (Vec::new(), Vec::new());
    for (c, wedges) in policy.countries.iter().enumerate() {
        let gov = acc.government[c];
        for (&g, &wedge) in policy.goods.iter().zip(&wedges.wedge) {
            if wedge == 0 {
                continue;
            }
            buyers.clear();
            for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == c) {
                if g < nt {
                    let p = &sc.payments[g];
                    let lo = if i == 0 {
                        0
                    } else {
                        p.order_ends[i - 1] as usize
                    };
                    for o in &p.orders[lo..p.order_ends[i] as usize] {
                        buyers.push((o.account, o.home + o.slots.iter().sum::<f64>()));
                    }
                } else {
                    let (d, ends) = (&sc.energy_drawn, &sc.energy_drawn_ends);
                    let lo = if i == 0 { 0 } else { ends[i - 1] as usize };
                    for &(account, k, units) in &d[lo..ends[i] as usize] {
                        if k == g {
                            buyers.push((account, units));
                        }
                    }
                    let l = &sc.local[g - nt];
                    let lo = if i == 0 {
                        0
                    } else {
                        l.bought_ends[i - 1] as usize
                    };
                    buyers.extend_from_slice(&l.bought[lo..l.bought_ends[i] as usize]);
                }
            }
            let units: f64 = buyers.iter().map(|b| b.1).sum();
            if units <= 0.0 {
                continue;
            }
            let amount = wedge_amount(wedge, units);
            split(amount, buyers.iter().map(|b| b.1), &mut parts);
            for (&(account, _), &part) in buyers.iter().zip(&parts) {
                let paid = if wedge > 0 {
                    pay(&mut w.ledger, TAX, account, gov, part);
                    -part
                } else {
                    pay(&mut w.ledger, GOV_TRANSFER, gov, account, part);
                    part
                };
                // the wedge settles a pop's purchases at the buyer price, so the consumption
                // rule's carried balance moves with it rather than next month's receipts
                if let Some(c) = &mut w.consumption
                    && let Some(k) = pop_of(acc, account)
                {
                    c.after[k] += paid;
                }
            }
        }
    }
}

/// The pop whose account is `a`, if any.
fn pop_of(acc: &Accounts, a: AccountId) -> Option<usize> {
    let k = a.0.checked_sub(acc.pop.first()?.0)? as usize;
    (acc.pop.get(k) == Some(&a)).then_some(k)
}

/// `|wedge| units` in minor units, the product rounded half to even (IEEE 754
/// roundTiesToEven); `wedge` is minor units per physical unit.
pub(crate) fn wedge_amount(wedge: i128, units: f64) -> i128 {
    let amount = (wedge.unsigned_abs() as f64 * units).round_ties_even();
    assert!(
        amount < i128::MAX as f64,
        "energy wedge amount {amount} does not fit the ledger"
    );
    amount as i128
}

/// E5: the invariants are checked by `State::end_tick` after the schedule; debug builds also
/// check them here, so a violation stops the run inside the tick that caused it.
pub fn assert_invariants(w: &mut EconWorld, tick: u32) {
    if cfg!(debug_assertions)
        && let Err(v) = w.end_tick(tick)
    {
        panic!("{v}");
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::{cap_cuts, loss_cap};

    /// RFC 0510 (#1485): the econ schedule reaches both cadences. System 243, the order rule's
    /// refresh, is quarterly right after 234 and fires at ticks 2, 5, 8, ...; system 223,
    /// ageing and education, is annual in month 0 right before 220 and fires at ticks 0, 12, 24.
    /// With the rule on, a run has refreshed once per quarter's end it has passed, and with
    /// population on, tick 0 ages the cohorts as `Demography::step` does.
    #[test]
    fn the_schedule_runs_quarterly_and_annual_systems_on_their_months() {
        use ceteris_core::schedule::Cadence;
        use ceteris_core::sim::Sim;
        let s = super::schedule();
        let ids: Vec<u16> = s.systems().iter().map(|d| d.id.0).collect();
        let at = |id: u16| ids.iter().position(|&x| x == id).expect("system scheduled");
        let def = |id: u16| &s.systems()[at(id)];
        assert_eq!(def(243).cadence, Cadence::Quarterly);
        assert_eq!(at(243), at(234) + 1);
        assert_eq!(def(223).cadence, Cadence::Annual { month: 0 });
        assert_eq!(at(223) + 1, at(220));
        assert_eq!(at(223), at(209) + 1);
        let due = |id: u16| {
            (0..36)
                .filter(|&t| def(id).cadence.due(t))
                .collect::<Vec<_>>()
        };
        assert_eq!(due(243), (0..12).map(|q| 3 * q + 2).collect::<Vec<_>>());
        assert_eq!(due(223), vec![0, 12, 24]);
        for d in s.systems() {
            if ![223, 243].contains(&d.id.0) {
                assert_eq!(d.cadence, Cadence::Monthly, "system {}", d.id.0);
            }
        }

        let mut w = crate::EconWorld::new(
            std::sync::Arc::new(crate::fixture::with_banks(
                crate::fixture::invest_world(),
                crate::fixture::TAYLOR_1993,
            )),
            crate::EconParams::default(),
            ceteris_trade::TradeParams::default(),
        );
        for x in [
            "section.monetary",
            "section.capital",
            "section.investment_rule",
        ] {
            crate::sections::switch(&mut w, x, 1.0).unwrap();
        }
        let mut sim = Sim::new(w, super::schedule(), super::SEED);
        for t in 0..9 {
            sim.run_until(t + 1).unwrap_or_else(|v| panic!("{v}"));
            let rule = sim.world().capital.as_ref().unwrap().rule.as_ref().unwrap();
            assert_eq!(rule.refreshes, (t + 1) / 3, "after tick {t}");
        }

        let inputs = std::sync::Arc::new(crate::fixture::small_world());
        let (d, c) = crate::pop::toy(inputs.n_provinces());
        let mut kernel = c.clone();
        d.step(&mut kernel, 0);
        let w = crate::EconWorld::new(
            inputs.clone(),
            crate::EconParams::default(),
            inputs.trade_params(),
        )
        .with_population(d, c);
        let mut sim = Sim::new(w, super::schedule(), super::SEED);
        sim.run_until(1).unwrap_or_else(|v| panic!("{v}"));
        let (_, cohorts) = sim.world().pop.as_ref().unwrap();
        assert_eq!(cohorts.counts(), kernel.counts());
    }

    /// A loss cap scales with the unit factor, ties to even; `i64::MAX`, write-offs off, stays
    /// off at any factor (#1366).
    #[test]
    fn loss_cap_scales_except_when_off() {
        assert_eq!(loss_cap(5, 1.0), 5);
        assert_eq!(loss_cap(5, 0.5), 2);
        assert_eq!(loss_cap(7, 2.0), 14);
        for u in [0.5, 2.0, 1e-3] {
            assert_eq!(loss_cap(i64::MAX, u), i64::MAX);
        }
    }

    /// A target at its cap, one unit in the last place either side, decides as at the cap: the
    /// cap did not cut it. Beyond the margin it did; an infinite cap never cuts.
    #[test]
    fn a_target_at_its_cap_decides_the_same_under_a_one_ulp_perturbation() {
        for cap in [1.0f64, 0.37, 2.5e3, 7.1e-4] {
            for target in [cap, cap.next_up(), cap.next_down()] {
                assert!(!cap_cuts(target, cap), "target {target} at cap {cap}");
            }
            assert!(!cap_cuts(cap * (1.0 + 0.5e-9), cap));
            assert!(cap_cuts(cap * (1.0 + 2e-9), cap));
            assert!(!cap_cuts(cap, f64::INFINITY));
        }
    }

    use super::*;
    #[allow(unused_imports)]
    use ceteris_trade::goods::p2::{N as N_GOODS, TRADED as N_TRADED};

    /// At natural-rate employment output is potential; employment 10% below it in one country
    /// opens a smaller output gap there, as s_L < 1, where the employment proxy read log 0.9
    /// (ADR 0686), and leaves the other countries at zero.
    #[test]
    fn the_output_gap_is_value_added_over_its_level_at_natural_employment() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut w = EconWorld::new(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        let country = |w: &EconWorld, e: usize| {
            w.inputs
                .country_of(w.inputs.enterprises.province[e] as usize)
        };
        w.employment = w.inputs.enterprises.l0.clone();
        let (out, pot) = output_and_potential(&w);
        for (y, p) in out.iter().zip(&pot) {
            assert!((y / p - 1.0).abs() < 1e-12, "{y} {p}");
        }
        for e in 0..w.inputs.n_enterprises() {
            if country(&w, e) == 0 {
                w.employment[e] *= 0.9;
            }
        }
        let (out, pot) = output_and_potential(&w);
        let gap: Vec<f64> = out
            .iter()
            .zip(&pot)
            .map(|(y, p)| libm::log(y / p))
            .collect();
        assert!(libm::log(0.9) < gap[0] && gap[0] < 0.0, "{}", gap[0]);
        assert!(gap[1..].iter().all(|g| g.abs() < 1e-12));
    }

    /// Capital reaches the gap by weighting each enterprise's labour gap (coupling register row
    /// 1): it scales output and potential alike, so it moves the gap only where enterprises'
    /// employment ratios differ.
    #[test]
    fn capital_weights_the_output_gap() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut w = EconWorld::new(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        let n = w.inputs.n_enterprises();
        let home: Vec<usize> = (0..n)
            .filter(|&e| {
                w.inputs
                    .country_of(w.inputs.enterprises.province[e] as usize)
                    == 0
            })
            .collect();
        assert!(home.len() > 1);
        let gap = |w: &EconWorld| {
            let (out, pot) = output_and_potential(w);
            libm::log(out[0] / pot[0])
        };
        w.employment = w.inputs.enterprises.l0.clone();
        w.scratch.cap = vec![1.0; n];
        w.scratch.cap[home[0]] = 2.0;
        assert!(
            gap(&w).abs() < 1e-12,
            "at natural employment capital leaves no gap"
        );
        w.employment[home[0]] *= 0.9;
        let base = {
            w.scratch.cap[home[0]] = 1.0;
            gap(&w)
        };
        w.scratch.cap[home[0]] = 2.0;
        assert!(gap(&w) < base, "{} not below {base}", gap(&w));
    }

    #[test]
    fn a_split_is_exact_and_non_negative_beyond_two_to_the_53() {
        let mut out = Vec::new();
        for total in [(1i128 << 53) + 1, i128::from(i64::MAX) - 3, 1 << 60] {
            for weights in [
                vec![1.0, 0.0, 2.5, 1e-300, 0.0],
                vec![0.1, 0.2, 0.3, 0.4],
                vec![3.0, 0.0],
            ] {
                split(total, weights.iter().copied(), &mut out);
                assert_eq!(out.iter().map(|&p| i128::from(p)).sum::<i128>(), total);
                assert!(out.iter().all(|&p| p >= 0), "{total} {weights:?} {out:?}");
            }
        }
    }

    #[test]
    #[should_panic(expected = "not a non-negative number")]
    fn a_split_refuses_a_nan_weight() {
        split(10, [1.0, f64::NAN].into_iter(), &mut Vec::new());
    }

    #[test]
    fn largest_remainder_is_exact_and_bounded_by_the_weights() {
        let mut out = Vec::new();
        largest_remainder(7, &[0, 3, 0, 5], &mut out);
        assert_eq!(out.iter().sum::<i64>(), 7);
        assert_eq!((out[0], out[2]), (0, 0), "zero weights get nothing");
        assert!(out[1] <= 3 && out[3] <= 5);
        // 5 over equal weights: 1 each and the two leftover units to the first two (ties)
        largest_remainder(5, &[4, 4, 4], &mut out);
        assert_eq!(out, [2, 2, 1]);
        // the whole weight: every part is its weight
        largest_remainder(9, &[2, 7], &mut out);
        assert_eq!(out, [2, 7]);
        let weights = [1, 2, 3, 1_000_000_007, i64::MAX / 4];
        for total in [0, 1, 17, 999, 1_000_000_000] {
            largest_remainder(total, &weights, &mut out);
            assert_eq!(out.iter().sum::<i64>(), total as i64);
            assert!(out.iter().zip(&weights).all(|(p, w)| 0 <= *p && p <= w));
        }
    }

    /// A total beyond i64 over weights near i64::MAX (ADR 0106), where total x weight exceeds
    /// u128: exact, and each part within its weight.
    #[test]
    fn largest_remainder_takes_a_wide_total() {
        let mut out = Vec::new();
        let weights = [i64::MAX; 64].map(|w| w - 3);
        let mut weights = weights.to_vec();
        weights.extend([1, 0, i64::MAX / 3, 12_345]);
        let sum: i128 = weights.iter().map(|&x| i128::from(x)).sum();
        for total in [sum, sum - 1, sum / 2 + 7, i128::from(i64::MAX) + 1, 5] {
            largest_remainder(total, &weights, &mut out);
            assert_eq!(out.iter().map(|&p| i128::from(p)).sum::<i128>(), total);
            assert!(out.iter().zip(&weights).all(|(p, w)| 0 <= *p && p <= w));
        }
        largest_remainder(sum, &weights, &mut out);
        assert_eq!(out, weights, "the whole weight: every part is its weight");
    }

    #[test]
    fn mul_div_is_exact() {
        for (x, t, s) in [
            (7u64, 5u128, 9u128),
            (u64::MAX, u128::MAX / 3, u128::MAX / 2),
            (u64::MAX, u128::MAX, u128::MAX),
            (12_345, 0, 1),
        ] {
            let (q, r) = mul_div(x, t, s);
            // x t = q s + r, checked in 256 bits as (high, low) halves of 128
            let wide = |a: u128, b: u128| {
                let (al, ah, bl, bh) = (a as u64 as u128, a >> 64, b as u64 as u128, b >> 64);
                let (ll, lh, hl, hh) = (al * bl, al * bh, ah * bl, ah * bh);
                let mid = (ll >> 64) + (lh as u64 as u128) + (hl as u64 as u128);
                let lo = (ll as u64 as u128) | (mid << 64);
                let hi = hh + (lh >> 64) + (hl >> 64) + (mid >> 64);
                (hi, lo)
            };
            let (h1, l1) = wide(u128::from(x), t);
            let (h2, l2) = wide(u128::from(q), s);
            let (l3, carry) = l2.overflowing_add(r);
            assert_eq!((h1, l1), (h2 + u128::from(carry), l3), "{x} {t} {s}");
            assert!(r < s);
        }
    }

    /// Cobb-Douglas targets L* = L0 (w L0 / (p A VA0 s_L))^(1 / (s_L - 1)): with u* = 0 and a
    /// second enterprise hiring no one, the clearing wage is where the first alone hires L^s.
    /// Capped at L^s, its demand equals the supply on every lower wage, and the search stopped
    /// at the first one it tried.
    #[test]
    fn frictionless_wage_matches_closed_form_when_one_target_reaches_supply() {
        let (a, va0, l0, s_l, supply) = (1.3, 100.0, 50.0, 0.6, 80.0);
        let p_va = [1.7, -0.3];
        let closed = p_va[0] * a * va0 * s_l / l0 * libm::pow(supply / l0, s_l - 1.0);
        let uncapped = |w: f64| -> f64 {
            p_va.iter()
                .map(|&p| labour_target_uncapped(p, w, a, va0, l0, s_l, 0.0))
                .sum()
        };
        let capped = |w: f64| -> f64 {
            p_va.iter()
                .map(|&p| labour_target(p, w, a, va0, l0, s_l, 0.0, supply))
                .sum()
        };
        for w0 in [
            0.1 * closed,
            0.9 * closed,
            closed,
            1.5 * closed,
            10.0 * closed,
        ] {
            let w = frictionless_wage(w0, supply, uncapped);
            assert!(
                (w / closed - 1.0).abs() < 1e-12,
                "from {w0}: {w} vs {closed}"
            );
        }
        assert_eq!(
            crate::labour::clearing_wage(0.1 * closed, supply, capped),
            0.1 * closed
        );
    }

    #[test]
    fn split_adds_up_exactly() {
        let mut out = Vec::new();
        split(10, [1.0, 1.0, 1.0].into_iter(), &mut out);
        assert_eq!(out.iter().sum::<i64>(), 10);
        assert!(out.iter().all(|&p| (3..=4).contains(&p)));
        split(-7, [0.2, 0.3, 0.5].into_iter(), &mut out);
        assert_eq!(out.iter().sum::<i64>(), -7);
        split(5, [0.0, 0.0].into_iter(), &mut out);
        assert_eq!(out, [0, 5]);
        split(0, [0.4, 0.6].into_iter(), &mut out);
        assert_eq!(out, [0, 0]);
    }

    /// ADR 0103: TFP grows at g_A 2^(-t / h) and F closes half its gap f by one half-life, so
    /// at t = h the log multipliers are g_A h / (2 ln 2) and f / 2, and at t = 2h three quarters
    /// of the totals g_A h / ln 2 and f.
    #[test]
    fn drift_fades_with_half_life() {
        use crate::fixture::small_world;

        let mut inp = small_world();
        let n = inp.n_countries();
        let g: Vec<f64> = (0..n).map(|k| 0.01 * (k as f64 + 1.0)).collect();
        let f: Vec<f64> = (0..n).map(|k| 0.2 - 0.15 * k as f64).collect();
        (inp.countries.drift_a, inp.countries.drift_f) = (g.clone(), f.clone());
        let params = EconParams::default();
        let h = params.drift_half_life;
        for (years, done) in [(h, 0.5), (2.0 * h, 0.75)] {
            let factors = drift_factors(&inp, &params, (12.0 * years) as u32);
            for k in 0..n {
                let [a, l0] = factors[k];
                let ln_phi = f[k] * done;
                let ln_alpha = g[k] * h / std::f64::consts::LN_2 * done;
                assert!((l0.ln() - ln_phi).abs() < 1e-14, "country {k}: {l0}");
                assert!(
                    (a.ln() - ln_alpha - ln_phi).abs() < 1e-14,
                    "country {k}: {a}"
                );
            }
        }
        // the rate halves every half-life: the log multiplier's monthly step at t = h is half
        // its step at t = 0
        let step = |t: u32| {
            let (now, next) = (
                drift_factors(&inp, &params, t),
                drift_factors(&inp, &params, t + 1),
            );
            next[0][0].ln() - next[0][1].ln() - (now[0][0].ln() - now[0][1].ln())
        };
        let ratio = step((12.0 * h) as u32) / step(0);
        assert!((ratio - 0.5).abs() < 1e-2, "{ratio}");
    }

    /// ADR 0103: the drift is zero at the data state's first tick and with S23 off.
    #[test]
    fn drift_factors_are_one_at_tick_0_and_when_off() {
        use crate::fixture::small_world;

        let mut inp = small_world();
        let n = inp.n_countries();
        (inp.countries.drift_a, inp.countries.drift_f) = (vec![0.03; n], vec![0.1; n]);
        let off = EconParams {
            drift: false,
            ..EconParams::default()
        };
        assert_eq!(
            drift_factors(&inp, &EconParams::default(), 0),
            vec![[1.0; 2]; n]
        );
        assert_eq!(drift_factors(&inp, &off, 120), vec![[1.0; 2]; n]);
        assert_ne!(
            drift_factors(&inp, &EconParams::default(), 1),
            vec![[1.0; 2]; n]
        );
    }

    #[test]
    fn unreachable_inputs_hire_no_one_and_unused_ones_change_nothing() {
        let mut index = [1.0; N_GOODS];
        index[3] = f64::INFINITY;
        let a = |k: usize| [0.1, 0.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1][k];
        let used = value_added_price(2.0, a, &index, 0.6);
        assert_eq!(used, f64::NEG_INFINITY);
        let target = labour_target(used, 1.0, 1.0, 10.0, 5.0, 0.6, rho(0.8), 100.0);
        assert_eq!(target, 0.0);
        let b = |k: usize| if k == 3 { 0.0 } else { a(k) };
        assert!((value_added_price(2.0, b, &index, 0.6) - 1.8 / 0.6).abs() < 1e-15);
    }

    /// ADR 0266: an enterprise with no stock of the traded inputs it uses, its own good
    /// included, hires no one; local inputs set no cap; with inputs to spare every target, and so the wage and employment,
    /// are the same whatever the stocks.
    #[test]
    fn labour_is_capped_at_what_inputs_allow() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let inputs = Arc::new(small_world());
        for params in [EconParams::frictionless(), EconParams::default()] {
            let fresh = EconWorld::new(Arc::clone(&inputs), params.clone(), TradeParams::default());
            let lay = Arc::clone(&fresh.layout);
            let e = (0..fresh.inputs.n_enterprises())
                .find(|&e| (0..N_GOODS).any(|k| (k < N_TRADED) && lay.coef[e][k] > 0.0))
                .expect("an enterprise using a traded input");
            let with_stocks = |factor: f64| {
                let mut w = fresh.clone();
                for (u, &account) in lay.accounts.enterprise.iter().enumerate() {
                    for k in (0..N_GOODS).filter(|&k| lay.coef[u][k] > 0.0) {
                        let held = w.ledger.goods(account, k);
                        w.ledger.create(account, k, held * (factor - 1.0));
                    }
                }
                w
            };
            let ample = |factor: f64| {
                let mut w = with_stocks(factor);
                labour(&mut w);
                (w.wage, w.employment)
            };
            let (wage, employment) = ample(100.0);
            assert!(employment[e] > 0.0);
            let (wage_more, employment_more) = ample(1e4);
            assert_eq!(wage, wage_more);
            assert_eq!(employment, employment_more);

            let mut w = with_stocks(100.0);
            let account = lay.accounts.enterprise[e];
            let own = usize::from(w.inputs.enterprises.good[e]);
            for k in (0..N_GOODS).filter(|&k| (k < N_TRADED) && lay.coef[e][k] > 0.0) {
                let held = w.ledger.goods(account, k);
                w.ledger.destroy(account, k, held);
            }
            assert_eq!(input_output(&w, e), 0.0);
            let prev = w.employment[e];
            labour(&mut w);
            assert_eq!(w.employment[e], prev + params.eta * (0.0 - prev));

            // local inputs: none in stock and none in the province's last output caps nothing
            let mut w = with_stocks(100.0);
            let i = w.inputs.enterprises.province[e] as usize;
            let k = (N_TRADED..N_GOODS)
                .find(|&k| k != own && lay.coef[e][k] > 0.0)
                .expect("a local input");
            let held = w.ledger.goods(account, k);
            w.ledger.destroy(account, k, held);
            w.markets.supply[i * N_GOODS + k] = 0.0;
            let traded = (0..N_GOODS)
                .filter(|&g| (g < N_TRADED) && lay.coef[e][g] > 0.0)
                .map(|g| w.ledger.goods(account, g) / lay.coef[e][g])
                .fold(f64::INFINITY, f64::min);
            assert_eq!(input_output(&w, e), traded);
            labour(&mut w);
            assert_eq!((w.wage, w.employment), (wage, employment));
        }
    }

    /// Sets every enterprise's input stocks to one month of base use, coef_k A VA0 / a_VA, the
    /// data state's stocks before RFC 0513 (ADR 0266), for the tests whose scenario is that
    /// start. Bit for bit what that start created: each holding is emptied and the month
    /// created on the empty slot.
    fn one_month_of_inputs(w: &mut EconWorld) {
        let (inp, lay) = (
            std::sync::Arc::clone(&w.inputs),
            std::sync::Arc::clone(&w.layout),
        );
        for e in 0..inp.n_enterprises() {
            let account = lay.accounts.enterprise[e];
            let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / lay.a_va[e];
            for k in 0..inp.n_goods() {
                let held = w.ledger.goods(account, k);
                if held != 0.0 {
                    w.ledger.destroy(account, k, held);
                }
                let q = lay.coef[e][k] * y0;
                if q > 0.0 {
                    w.ledger.create(account, k, q);
                }
            }
        }
    }

    /// ADR 0266: the fixture's data state with one month of base inputs
    /// (`one_month_of_inputs`) has every enterprise at its cap L0, and frictionless labour
    /// demand is flat at (1 - u*) L^s below the lowest marginal value product at the caps,
    /// w_top, which there is w0. The wage stays where it clears (not at the bottom of the flat
    /// stretch, near 1e-58) and comes down to w_top from above it.
    #[test]
    fn rationed_frictionless_wage_is_the_last_one_that_clears() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut fresh = EconWorld::new(
            Arc::new(small_world()),
            EconParams::frictionless(),
            TradeParams::default(),
        );
        one_month_of_inputs(&mut fresh);
        let (w0, l0) = (fresh.wage.clone(), fresh.employment.clone());
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x / y - 1.0).abs() < 1e-9);
        let mut w = fresh.clone();
        labour(&mut w);
        assert!(close(&w.wage, &w0), "{:?} vs {w0:?}", w.wage);
        assert!(close(&w.employment, &l0));
        let mut w = fresh.clone();
        w.wage.iter_mut().for_each(|x| *x *= 2.0);
        labour(&mut w);
        assert!(close(&w.wage, &w0), "{:?} vs {w0:?}", w.wage);
        assert!(close(&w.employment, &l0));
    }

    /// ADR 0266, owner decision 2026-10-30T22:43Z (Benassy 1975): an enterprise whose labour is
    /// cut by a short traded input k orders k on its notional output, VA(L_notional) / a_VA, and
    /// every other input on its constrained output, VA(L) / a_VA at this tick's employment.
    /// L_notional is the employment E1 gives the same world with k to spare.
    #[test]
    fn short_input_is_ordered_on_notional_output_and_the_rest_on_constrained_output() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut w = EconWorld::new(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        one_month_of_inputs(&mut w);
        let lay = Arc::clone(&w.layout);
        let coef = lay.coef.clone();
        let used = |e: usize| {
            let row = coef[e].to_vec();
            (0..N_GOODS).filter(move |&k| row[k] > 0.0)
        };
        let e = (0..w.inputs.n_enterprises())
            .find(|&e| used(e).filter(|&k| k < N_TRADED).count() >= 2)
            .expect("an enterprise using two traded inputs");
        let k = used(e).find(|&k| k < N_TRADED).expect("a traded input");
        // a month and a half of every input, and half a month of k
        for (u, &account) in lay.accounts.enterprise.iter().enumerate() {
            for g in used(u) {
                let held = w.ledger.goods(account, g);
                w.ledger.create(account, g, 0.5 * held);
            }
        }
        let mut spare = w.clone();
        labour(&mut spare);
        assert!(spare.scratch.short.iter().all(|&s| s == 0));
        let account = lay.accounts.enterprise[e];
        let held = w.ledger.goods(account, k);
        w.ledger.destroy(account, k, held * 2.0 / 3.0);
        labour(&mut w);
        assert_eq!(w.scratch.short[e], 1 << k);
        assert_eq!(w.scratch.notional[e], spare.employment[e]);
        assert!(w.employment[e] < 0.99 * spare.employment[e]);

        produce(&mut w);
        demand(&mut w);
        let ent = &w.inputs.enterprises;
        let i = ent.province[e] as usize;
        let s_l = w.inputs.ent_s_l(e);
        let r = rho(w.params.sigma_fl);
        let output = |l: f64| value_added(ent.a[e], ent.va0[e], ent.l0[e], s_l, r, l) / lay.a_va[e];
        let (notional, constrained) = (output(spare.employment[e]), output(w.employment[e]));
        let mut others = 0;
        for g in used(e) {
            let plan = if g == k { notional } else { constrained };
            let target = 1.0 + COVER + w.scratch.lead[i * N_GOODS + g];
            let held = w.ledger.goods(account, g);
            let on_order = w.pipeline.on_order(w.inputs.n_pops() + e, g);
            let want = (target * lay.coef[e][g] * plan - held - on_order).max(0.0);
            let got = w.scratch.ent_order[e * N_GOODS + g];
            assert!(
                (got - want).abs() <= 1e-12 * want.max(1.0),
                "good {g}: order {got}, want {want}"
            );
            others += usize::from(g != k && want > 0.0);
        }
        assert!(
            others > 0,
            "no other input ordered: the test checks nothing there"
        );
    }

    #[test]
    fn largest_takes_the_first_maximum() {
        assert_eq!(largest([0.0, 2.0, 1.0, 2.0].into_iter()), Some(1));
        assert_eq!(largest([0.0, -1.0].into_iter()), None);
    }

    /// T4 on a lifted world (ADR 0475): the Dual values equal the f64 run bit for bit, and the
    /// tangents of every posted price and of expected inflation, seeded in expected inflation
    /// and in one market's supply, match central differences.
    #[test]
    fn dual_gradients_of_repricing_match_central_differences() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_core::real::Dual;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut sim = EconWorld::sim(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world().clone();
        let at = |cell: usize, pi: f64, q: f64| {
            let mut f = w.clone();
            f.expected_inflation = pi;
            f.markets.supply[cell] = q;
            reprice_rule(&mut f);
            let mut out = f.markets.price.clone();
            out.push(f.expected_inflation);
            out
        };
        let pi = w.expected_inflation;
        // an active market whose price its supply moves (no binding clip)
        let cell = (0..w.markets.price.len())
            .find(|&i| {
                let q = w.markets.supply[i];
                w.markets.active[i] && q > 0.0 && at(i, pi, q * 1.01)[i] != at(i, pi, q)[i]
            })
            .expect("an active market whose price its supply moves");
        let at = |pi: f64, q: f64| at(cell, pi, q);
        let q = w.markets.supply[cell];
        let mut d = w.lift::<Dual<2>>();
        d.expected_inflation = Dual::var(pi, 0);
        d.markets.supply[cell] = Dual::var(q, 1);
        reprice_rule(&mut d);
        let mut dual = d.markets.price.clone();
        dual.push(d.expected_inflation);
        let base = at(pi, q);
        for (x, y) in dual.iter().zip(&base) {
            assert_eq!(x.v.to_bits(), y.to_bits());
        }
        let (h0, h1) = (1e-6, 1e-6 * q);
        let (up0, dn0) = (at(pi + h0, q), at(pi - h0, q));
        let (up1, dn1) = (at(pi, q + h1), at(pi, q - h1));
        let mut moved = 0;
        for (i, x) in dual.iter().enumerate() {
            let fd = [
                (up0[i] - dn0[i]) / (2.0 * h0),
                (up1[i] - dn1[i]) / (2.0 * h1),
            ];
            for (j, (&t, f)) in x.d.iter().zip(fd).enumerate() {
                assert!(
                    (t - f).abs() <= 1e-6 * (1.0 + f.abs()),
                    "output {i} slot {j}: dual {t} fd {f}"
                );
            }
            moved += usize::from(x.d[1] != 0.0);
        }
        assert!(
            dual[cell].d[1] != 0.0,
            "the seeded market's price moves with its supply"
        );
        assert!(moved >= 1 && dual[cell].d[0] != 0.0);
    }

    /// E1 on a lifted world, with and without wage frictions: the Dual values equal the f64
    /// run bit for bit, and the tangents of every wage, employment, employed labour force and
    /// notional employment, seeded in one market's price and in expected inflation, match
    /// central differences.
    #[test]
    fn dual_gradients_of_labour_match_central_differences() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_core::real::Dual;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        for params in [EconParams::default(), EconParams::frictionless()] {
            let mut sim = EconWorld::sim(
                Arc::new(small_world()),
                params.clone(),
                TradeParams::default(),
            );
            sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
            let w = sim.world().clone();
            let ng = w.inputs.n_goods();
            // the price of the first enterprise's own good in its province
            let e = 0;
            let cell = w.inputs.enterprises.province[e] as usize * ng
                + usize::from(w.inputs.enterprises.good[e]);
            let outputs = |w: &EconWorld<f64>| -> Vec<f64> {
                [&w.wage, &w.employment, &w.employed, &w.scratch.notional]
                    .into_iter()
                    .flatten()
                    .copied()
                    .collect()
            };
            let at = |p: f64, pi: f64| {
                let mut f = w.clone();
                f.markets.price[cell] = p;
                f.expected_inflation = pi;
                labour(&mut f);
                outputs(&f)
            };
            let (p, pi) = (w.markets.price[cell], w.expected_inflation);
            let mut d = w.lift::<Dual<2>>();
            d.markets.price[cell] = Dual::var(p, 0);
            d.expected_inflation = Dual::var(pi, 1);
            labour(&mut d);
            let dual: Vec<Dual<2>> = [&d.wage, &d.employment, &d.employed, &d.scratch.notional]
                .into_iter()
                .flatten()
                .copied()
                .collect();
            let base = at(p, pi);
            for (x, y) in dual.iter().zip(&base) {
                assert_eq!(x.v.to_bits(), y.to_bits());
            }
            let (h0, h1) = (1e-6 * p, 1e-6);
            let (up0, dn0) = (at(p + h0, pi), at(p - h0, pi));
            let (up1, dn1) = (at(p, pi + h1), at(p, pi - h1));
            let mut moved = [0; 2];
            for (i, x) in dual.iter().enumerate() {
                let fd = [
                    (up0[i] - dn0[i]) / (2.0 * h0),
                    (up1[i] - dn1[i]) / (2.0 * h1),
                ];
                for (j, (&t, f)) in x.d.iter().zip(fd).enumerate() {
                    // also an elasticity error of 1e-8: the clearing wage's slope is a central
                    // difference, so a total pinned at the natural rate keeps a tangent of
                    // that order where the difference quotient sees none
                    let tol = 1e-5 * (1.0 + f.abs()) + 1e-8 * x.v.abs() / [p, 1.0][j];
                    assert!(
                        (t - f).abs() <= tol,
                        "frictionless {} output {i} slot {j}: dual {t} fd {f}",
                        params.frictionless
                    );
                    moved[j] += usize::from(t != 0.0);
                }
            }
            assert!(moved[0] > 0, "the price moves employment");
            assert!(
                params.frictionless || moved[1] > 0,
                "expected inflation moves wages"
            );
        }
    }

    /// E3's price refresh in a gradient run: the delivered price index and the lead of every
    /// cell follow a traded market's posted price as central differences of the release code,
    /// and keep its values bit for bit.
    #[test]
    fn dual_price_refresh_matches_central_differences() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_core::real::Dual;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        fn refreshed<T: Real + Send + Sync>(w: &mut EconWorld<T>) -> Vec<T> {
            w.refresh_price_index();
            let index = w.price_index.iter().filter(|x| x.is_finite());
            index.chain(&w.scratch.lead).copied().collect()
        }

        let mut sim = EconWorld::sim(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world().clone();
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        let cell = (0..w.markets.price.len())
            .find(|&c| c % ng < nt && w.markets.active[c])
            .expect("an active traded market");
        let p = w.markets.price[cell];
        let at = |p: f64| {
            let mut f = w.clone();
            f.markets.price[cell] = p;
            refreshed(&mut f)
        };
        let mut d = w.lift::<Dual<1>>();
        d.markets.price[cell] = Dual::var(p, 0);
        let dual = refreshed(&mut d);
        let release = at(p);
        assert_eq!(dual.len(), release.len());
        for (x, y) in dual.iter().zip(&release) {
            assert_eq!(x.v.to_bits(), y.to_bits());
        }
        let h = 1e-6 * p;
        let (up, down) = (at(p + h), at(p - h));
        let scale = release.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
        assert!(
            dual.iter().any(|x| x.d[0] != 0.0),
            "the price moves nothing"
        );
        for (i, x) in dual.iter().enumerate() {
            let fd = (up[i] - down[i]) / (2.0 * h);
            let tol = 1e-6 * fd.abs().max(x.d[0].abs()) + 1e-8 * scale / p;
            assert!(
                (x.d[0] - fd).abs() <= tol,
                "output {i}: dual {} vs {fd}",
                x.d[0]
            );
        }
    }

    /// Tangents of `run`'s quantities and money (each run returns both), run at tick 24 of the
    /// small world after its systems before production, against central differences, in the
    /// price of the first market cell `pick` offers and the employment of the first employer
    /// that sit together at a smooth point: no output at a kink of the hard clips or of a stock
    /// at 0 within the step (the clips become soft at RFC 0392 step 4), seen as one-sided slopes
    /// that differ by O(1) rather than O(h). Values
    /// are bit-equal to the f64 run. Both move at a relative step of 1e-4, money with a rounding
    /// term of 64 minor units (each flow rounds to the minor unit; quantities read money, whose
    /// rounding a smaller step would resolve).
    fn check_tangents(
        pick: impl Fn(&EconWorld) -> Vec<usize>,
        run: impl Fn(&mut EconWorld) -> [Vec<f64>; 2],
        run_dual: impl Fn(
            &mut EconWorld<ceteris_core::real::Dual<2>>,
        ) -> [Vec<ceteris_core::real::Dual<2>>; 2],
    ) {
        check_tangents_in(crate::fixture::small_world(), pick, run, run_dual);
    }

    /// [`check_tangents`] in the world of `inputs`.
    fn check_tangents_in(
        inputs: EconInputs,
        pick: impl Fn(&EconWorld) -> Vec<usize>,
        run: impl Fn(&mut EconWorld) -> [Vec<f64>; 2],
        run_dual: impl Fn(
            &mut EconWorld<ceteris_core::real::Dual<2>>,
        ) -> [Vec<ceteris_core::real::Dual<2>>; 2],
    ) {
        use crate::params::EconParams;
        use ceteris_core::real::Dual;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut sim = EconWorld::sim(
            Arc::new(inputs),
            EconParams::default(),
            TradeParams::default(),
        );
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        let tick = sim.tick();
        let mut w = sim.world().clone();
        // the next tick's systems before production, in release
        w.advance_kernel();
        drift(&mut w, tick);
        deliver(&mut w);
        labour(&mut w);
        crate::channels::after_labour(&mut w, tick);
        // the refresh begun at T1 read the prices before the seed moves them: take it, so that
        // E3 recomputes the index from the moved prices
        w.refresh_price_index();
        let at = |cell: usize, e: usize, x: [f64; 2]| {
            let mut f = w.clone();
            f.markets.price[cell] = x[0];
            f.employment[e] = x[1];
            run(&mut f)
        };
        let scale = |v: &[f64]| v.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
        let step = |x: f64| 1e-4 * x;
        // a money balance rounds each flow to the minor unit: 64 units of slack per difference
        let rounding = [0.0, 64.0 / crate::world::MINOR_PER_UNIT];
        let shifted = |base: [f64; 2], s: usize, h: f64| {
            let (mut up, mut down) = (base, base);
            up[s] += h;
            down[s] -= h;
            (up, down)
        };
        let smooth = |cell: usize, e: usize, base: [f64; 2], s: usize| {
            let h = step(base[s]);
            let (up, down) = shifted(base, s, h);
            let [mid, up, down] = [at(cell, e, base), at(cell, e, up), at(cell, e, down)];
            (0..2).all(|kind| {
                let (mid, up, down) = (&mid[kind], &up[kind], &down[kind]);
                let tol = 1e-8 * scale(mid) / base[s] + 2.0 * rounding[kind] / h;
                (0..mid.len()).all(|i| {
                    let (right, left) = ((up[i] - mid[i]) / h, (mid[i] - down[i]) / h);
                    (right - left).abs() <= 1e-2 * right.abs().max(left.abs()) + tol
                })
            })
        };
        let (cell, e, base) = pick(&w)
            .into_iter()
            .flat_map(|cell| {
                (0..w.employment.len())
                    .filter(|&e| w.employment[e] > 0.0)
                    .map(move |e| (cell, e))
            })
            .map(|(cell, e)| (cell, e, [w.markets.price[cell], w.employment[e]]))
            .find(|&(cell, e, base)| smooth(cell, e, base, 0) && smooth(cell, e, base, 1))
            .expect("a market cell and an employing enterprise at a smooth point");
        let mut d = w.lift::<Dual<2>>();
        d.markets.price[cell] = Dual::var(base[0], 0);
        d.employment[e] = Dual::var(base[1], 1);
        let dual = run_dual(&mut d);
        let release = at(cell, e, base);
        let fd: Vec<_> = (0..2)
            .map(|s| {
                let h = step(base[s]);
                let (up, down) = shifted(base, s, h);
                (h, at(cell, e, up), at(cell, e, down))
            })
            .collect();
        for kind in 0..2 {
            let (dual, release) = (&dual[kind], &release[kind]);
            assert_eq!(dual.len(), release.len());
            for (x, y) in dual.iter().zip(release) {
                assert_eq!(x.v.to_bits(), y.to_bits());
            }
            let scale = scale(release);
            for (s, (h, up, down)) in fd.iter().enumerate() {
                let (up, down) = (&up[kind], &down[kind]);
                let slack = rounding[kind] / (2.0 * h);
                if !dual.is_empty() {
                    let moved = dual.iter().any(|x| x.d[s] != 0.0);
                    assert!(moved, "{kind} slot {s} moves nothing");
                }
                for (i, x) in dual.iter().enumerate() {
                    let fd = (up[i] - down[i]) / (2.0 * h);
                    let tol = 1e-5 * fd.abs().max(x.d[s].abs()) + 1e-8 * scale / base[s];
                    let msg = || format!("{kind} slot {s} output {i}: dual {} vs {fd}", x.d[s]);
                    assert!((x.d[s] - fd).abs() <= tol + slack, "{}", msg());
                }
            }
        }
    }

    /// The active traded cells, in order.
    fn traded_cell(w: &EconWorld) -> Vec<usize> {
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        (0..w.markets.price.len())
            .filter(|&c| c % ng < nt && w.markets.active[c])
            .collect()
    }

    /// The active local cells that sold last tick, in order.
    fn local_cell(w: &EconWorld) -> Vec<usize> {
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        let m = &w.markets;
        (0..m.price.len())
            .filter(|&c| c % ng >= nt && m.active[c] && m.sales[c] > 0.0)
            .collect()
    }

    /// Goods held and money of every pop, enterprise and market account.
    fn holdings<T: Real>(w: &EconWorld<T>) -> [Vec<T>; 2] {
        let acc = &w.layout.accounts;
        let accounts = || acc.pop.iter().chain(&acc.enterprise).chain(&acc.market);
        let goods = accounts()
            .flat_map(|&a| (0..w.inputs.n_goods()).map(move |g| w.held(a, g)))
            .collect();
        [goods, accounts().map(|&a| w.money(a)).collect()]
    }

    fn demanded<T: Real + Send + Sync>(w: &mut EconWorld<T>) -> [Vec<T>; 2] {
        demand(w);
        source(w);
        let (sc, m) = (&w.scratch, &w.markets);
        let classes = sc.class_spend.iter().flatten();
        let q = [
            &sc.pop_demand,
            &sc.pop_spend,
            &sc.ent_order,
            &sc.ent_spend,
            &m.demand,
            &m.demand_int,
            &m.demand_hh,
        ]
        .into_iter()
        .flatten()
        .chain(classes)
        .copied()
        .collect();
        [q, Vec::new()]
    }

    fn cleared<T: Real + Send + Sync>(w: &mut EconWorld<T>) -> [Vec<T>; 2] {
        produce(w);
        let [mut q, _] = demanded(w);
        clear(w);
        let (sc, m) = (&w.scratch, &w.markets);
        let fill = sc.fill.iter().flatten();
        q.extend(
            [&m.sales, &m.inventory, &m.demand, &sc.spoiled]
                .into_iter()
                .flatten()
                .chain(fill)
                .copied(),
        );
        let [goods, money] = holdings(w);
        q.extend(goods);
        [q, money]
    }

    fn dispatched<T: Real + Send + Sync>(w: &mut EconWorld<T>) -> [Vec<T>; 2] {
        let [mut q, _] = cleared(w);
        dispatch(w);
        pay_sales(w);
        let sc = &w.scratch;
        q.extend(
            [
                &sc.dispatched,
                &sc.dispatch_made,
                &sc.dispatch_due,
                &sc.dispatch_scale,
                &w.consigned,
                &w.sales,
            ]
            .into_iter()
            .flatten()
            .copied(),
        );
        q.extend((1..=4).flat_map(|t| w.pipeline.scheduled(t).iter().copied()));
        let [goods, money] = holdings(w);
        let acc = &w.layout.accounts;
        q.extend(goods);
        q.extend((0..acc.transit.len()).map(|g| w.held(acc.transit[g], g)));
        let others = acc.gateway.iter().chain(&acc.rebate);
        let mut money = money;
        money.extend(others.map(|&a| w.money(a)));
        [q, money]
    }

    fn distributed<T: Real + Send + Sync>(w: &mut EconWorld<T>) -> [Vec<T>; 2] {
        dispatched(w);
        // a loss beyond enterprise 0's cap, a constant moved to a pop, so the write-off runs
        let (ent, pop) = (w.layout.accounts.enterprise[0], w.layout.accounts.pop[0]);
        let loss = 3 * w.layout.ent_loss_cap[0];
        w.ledger.transfer(WRITE_OFF, ent, pop, loss);
        distribute(w, 24);
        let [_, mut money] = holdings(w);
        let acc = &w.layout.accounts;
        let pools = acc.dividend.iter().chain(&acc.rebate);
        let others = pools.chain(&acc.transfer).chain(&acc.foreign);
        money.extend(others.map(|&a| w.money(a)));
        money.extend(w.income.iter().chain(&w.profit).copied());
        [Vec::new(), money]
    }

    /// The tick after [`distributed`] up to its deliveries: E0 and T1.
    fn delivered<T: Real + Send + Sync + 'static>(w: &mut EconWorld<T>) -> [Vec<T>; 2] {
        let [_, money] = distributed(w);
        w.advance_kernel();
        drift(w, 25);
        deliver(w);
        let [mut goods, _] = holdings(w);
        let acc = &w.layout.accounts;
        goods.extend((0..acc.transit.len()).map(|g| w.held(acc.transit[g], g)));
        goods.extend(w.pipeline.in_flight_all());
        [goods, money]
    }

    /// T1 tangents, the tick after the seeds: every account's goods, transit included, and the
    /// goods still in flight after the deliveries.
    #[test]
    fn dual_delivery_matches_central_differences() {
        check_tangents(traded_cell, delivered, delivered);
        check_tangents(local_cell, delivered, delivered);
    }

    /// E4 tangents: every account's money (pools, transfers and foreign owners included), each
    /// pop's income and each enterprise's profit after the payout, transfers and write-off.
    #[test]
    fn dual_distribution_matches_central_differences() {
        check_tangents(traded_cell, distributed, distributed);
        check_tangents(local_cell, distributed, distributed);
        // transfers between two paying and two receiving countries, and foreign owners: goods 1
        // to 6 of country 0 30% owned by country 1, those of the others 10% by country 0
        let mut inp = crate::fixture::small_world();
        let nc = inp.n_countries();
        let ng = inp.n_goods();
        inp.countries.transfer = vec![0.02, -0.012, -0.013, 0.005];
        let f = |c: usize, g: usize| match (c, (1..=6).contains(&g)) {
            (_, false) => 0.0,
            (0, true) => 0.3,
            _ => 0.1,
        };
        inp.countries.foreign = ceteris_core::rows::Rows::from_flat(
            (0..nc)
                .flat_map(|c| (0..ng).map(move |g| f(c, g)))
                .collect(),
            ng,
        );
        inp.countries.owners = ceteris_core::rows::Rows::from_flat(
            (0..nc)
                .flat_map(|h| (0..nc).map(move |o| f64::from(u8::from(o == usize::from(h == 0)))))
                .collect(),
            nc,
        );
        inp.validate();
        assert!(inp.has_transfers() && inp.has_foreign());
        check_tangents_in(inp, traded_cell, distributed, distributed);
    }

    /// T2b tangents: shipments, selection, the pipeline, consignments, sales, every account's
    /// goods (transit included) and money (gateways and rebates included) after dispatch.
    #[test]
    fn dual_dispatch_matches_central_differences() {
        check_tangents(traded_cell, dispatched, dispatched);
        check_tangents(local_cell, dispatched, dispatched);
    }

    /// E2 to T3 tangents: sales, stocks, fills and spoilage, and every account's goods and money
    /// after production and clearing, in employment and an active local price, and in an active
    /// traded price.
    #[test]
    fn dual_clearing_matches_central_differences() {
        check_tangents(local_cell, cleared, cleared);
        check_tangents(traded_cell, cleared, cleared);
    }

    /// E2's tangents against central differences: outputs, sales, supply, draws, input use and
    /// holdings in an enterprise's employment and its province's price of a local input it uses,
    /// and money balances and income, whose minor-unit rounding takes a wider step.
    #[test]
    fn dual_gradients_of_production_match_central_differences() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_core::real::Dual;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        fn quantities<T: Real>(w: &EconWorld<T>) -> Vec<T> {
            let sc = &w.scratch;
            let mut v: Vec<T> = [
                &w.output,
                &w.sales,
                &w.markets.supply,
                &sc.drawn,
                &sc.input_before,
                &sc.input_used,
                &sc.from_output,
                &sc.produced,
            ]
            .into_iter()
            .flatten()
            .copied()
            .collect();
            let acc = &w.layout.accounts;
            for &a in acc.enterprise.iter().chain(&acc.market) {
                v.extend((0..w.inputs.n_goods()).map(|g| w.held(a, g)));
            }
            v
        }
        fn money<T: Real>(w: &EconWorld<T>) -> Vec<T> {
            let acc = &w.layout.accounts;
            let mut v: Vec<T> = acc
                .enterprise
                .iter()
                .chain(&acc.market)
                .chain(&acc.pop)
                .map(|&a| w.money(a))
                .collect();
            v.extend((0..w.inputs.n_pops()).map(|k| w.income_paid(k)));
            v
        }

        let mut sim = EconWorld::sim(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world().clone();
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        let uses = |e: usize| (nt..ng).find(|&k| w.layout.coef[e][k] > 0.0);
        let e = (0..w.inputs.n_enterprises())
            .find(|&e| w.employment[e] > 0.0 && uses(e).is_some())
            .expect("an employer using a local input");
        let cell = w.inputs.enterprises.province[e] as usize * ng + uses(e).expect("a local input");
        let at = |l: f64, p: f64| {
            let mut f = w.clone();
            f.employment[e] = l;
            f.markets.price[cell] = p;
            produce(&mut f);
            (quantities(&f), money(&f))
        };
        let (l, p) = (w.employment[e], w.markets.price[cell]);
        let mut d = w.lift::<Dual<2>>();
        d.employment[e] = Dual::var(l, 0);
        d.markets.price[cell] = Dual::var(p, 1);
        produce(&mut d);
        let (dq, dm) = (quantities(&d), money(&d));
        let (bq, bm) = at(l, p);
        for (x, y) in dq.iter().zip(&bq).chain(dm.iter().zip(&bm)) {
            assert_eq!(x.v.to_bits(), y.to_bits());
        }
        // money moves in minor units: a step of 1e-3, and a rounding term of one unit per flow
        for (dual, rel, which) in [(&dq, 1e-6, 0), (&dm, 1e-3, 1)] {
            let h = [rel * l, rel * p];
            let pick = |r: (Vec<f64>, Vec<f64>)| if which == 0 { r.0 } else { r.1 };
            let (up0, dn0) = (pick(at(l + h[0], p)), pick(at(l - h[0], p)));
            let (up1, dn1) = (pick(at(l, p + h[1])), pick(at(l, p - h[1])));
            let mut moved = [0; 2];
            for (i, x) in dual.iter().enumerate() {
                let fd = [
                    (up0[i] - dn0[i]) / (2.0 * h[0]),
                    (up1[i] - dn1[i]) / (2.0 * h[1]),
                ];
                for (j, (&t, f)) in x.d.iter().zip(fd).enumerate() {
                    let rounding = if which == 1 {
                        64.0 / crate::world::MINOR_PER_UNIT / (2.0 * h[j])
                    } else {
                        0.0
                    };
                    assert!(
                        (t - f).abs() <= 1e-5 * (1.0 + f.abs()) + rounding,
                        "{} {i} slot {j}: dual {t} fd {f}",
                        ["quantity", "money"][which]
                    );
                    moved[j] += usize::from(t != 0.0);
                }
            }
            assert!(moved[0] > 0 && moved[1] > 0, "{moved:?}");
        }
    }

    /// The P2 golden world after tick 24 and the number of the tick that follows.
    fn p2_at_24() -> (EconWorld, u32) {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut sim = EconWorld::sim(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        (sim.world().clone(), sim.tick())
    }

    /// The outputs a gradient check reads: posted prices, wages, employment, employed labour,
    /// output, sales and pops' income.
    fn outputs<T: Real>(w: &EconWorld<T>) -> Vec<T> {
        [
            &w.markets.price,
            &w.wage,
            &w.employment,
            &w.employed,
            &w.output,
            &w.sales,
            &w.income,
        ]
        .into_iter()
        .flatten()
        .copied()
        .collect()
    }

    /// Posted prices and wages, the outputs no rounding reaches within a tick.
    fn prices_and_wages<T: Real>(w: &EconWorld<T>) -> Vec<T> {
        w.markets.price.iter().chain(&w.wage).copied().collect()
    }

    /// The seeded parameters of the P2 gradient checks (ADR 0474): step 3's three (ADR 0529),
    /// and step 4's four with the value-added elasticity (ADR 0532).
    const SEEDED: [&str; 3] = ["econ.kappa_w", "econ.delta_w", "econ.eta"];
    const SEEDED_4: [&str; 4] = ["econ.kappa_w", "econ.delta_w", "econ.eta", "econ.sigma_fl"];

    fn param<'a>(p: &'a mut crate::params::EconParams, name: &str) -> &'a mut f64 {
        match name {
            "econ.kappa_w" => &mut p.kappa_w,
            "econ.delta_w" => &mut p.delta_w,
            "econ.eta" => &mut p.eta,
            "econ.sigma_fl" => &mut p.sigma_fl,
            _ => unreachable!("{name} is not seeded"),
        }
    }

    /// The values of the parameters `names` in `w`.
    fn seeded_values<const N: usize>(w: &EconWorld, names: [&str; N]) -> [f64; N] {
        let mut p = w.params.clone();
        names.map(|n| *param(&mut p, n))
    }

    /// `w` with the parameters `names` at `theta`, run through `ticks` gradient ticks from
    /// `tick`.
    fn run_at<const N: usize>(
        w: &EconWorld,
        tick: u32,
        ticks: u32,
        names: [&str; N],
        theta: [f64; N],
    ) -> EconWorld {
        let mut f = w.clone();
        for (n, v) in names.into_iter().zip(theta) {
            *param(&mut f.params, n) = v;
        }
        for k in 0..ticks {
            gradient_tick(&mut f, tick + k);
        }
        f
    }

    /// `w` lifted with the parameters `names` seeded in their order, run through `ticks`
    /// gradient ticks from `tick`.
    fn run_dual<const N: usize>(
        w: &EconWorld,
        tick: u32,
        ticks: u32,
        names: [&str; N],
    ) -> EconWorld<ceteris_core::real::Dual<N>> {
        use ceteris_core::real::Seeds;
        let mut d = w.lift();
        d.seeds = Seeds::new(names.iter().map(|s| s.to_string()).collect());
        for k in 0..ticks {
            gradient_tick(&mut d, tick + k);
        }
        d
    }

    /// Twelve gradient ticks of the P2 golden world from tick 24 (ADR 0096, RFC 0392): run in
    /// `f64` they equal the release schedule bit for bit, ledger included, and the `Dual<3>`
    /// run with the wage-rule speeds and the employment speed seeded has those values as its
    /// primal.
    #[test]
    fn dual_primal_equals_the_f64_calibration_build() {
        use crate::fixture::small_world;
        use crate::params::EconParams;
        use ceteris_trade::TradeParams;
        use std::sync::Arc;

        let mut sim = EconWorld::sim(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        let (w, tick) = (sim.world().clone(), sim.tick());
        sim.run_until(36).unwrap_or_else(|v| panic!("{v}"));
        let release = sim.world();
        let f = run_at(&w, tick, 12, SEEDED, seeded_values(&w, SEEDED));
        let d = run_dual(&w, tick, 12, SEEDED);
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&outputs(&f)), bits(&outputs(release)));
        assert_eq!(f.ledger, release.ledger);
        let primal: Vec<f64> = outputs(&d).iter().map(|x| x.v).collect();
        assert_eq!(bits(&primal), bits(&outputs(release)));
        assert_eq!(d.ledger, release.ledger);
    }

    /// RFC 0415 D1: from tick 24 of the P2 golden world, one gradient tick (E0 to E4) with the
    /// wage-rule speeds and the employment speed seeded; the tangents of every posted price and
    /// wage match central differences under common random numbers (the same world, cloned)
    /// with h = 1e-6 max(1, |theta_j|), to 1e-6 relative to max(1, |fd|) (ADR 0096). Each seed
    /// moves some price or wage.
    #[test]
    fn dual_gradients_match_central_finite_differences_under_crn_to_1e_6() {
        let (w, tick) = p2_at_24();
        let base = seeded_values(&w, SEEDED);
        let d = run_dual(&w, tick, 1, SEEDED);
        let dual = prices_and_wages(&d);
        for j in 0..3 {
            let h = 1e-6 * base[j].abs().max(1.0);
            let (mut up, mut down) = (base, base);
            up[j] += h;
            down[j] -= h;
            let up = prices_and_wages(&run_at(&w, tick, 1, SEEDED, up));
            let down = prices_and_wages(&run_at(&w, tick, 1, SEEDED, down));
            let mut moved = 0;
            for (i, x) in dual.iter().enumerate() {
                let fd = (up[i] - down[i]) / (2.0 * h);
                assert!(
                    (x.d[j] - fd).abs() <= 1e-6 * fd.abs().max(1.0),
                    "{} output {i}: dual {} fd {fd}",
                    SEEDED[j],
                    x.d[j]
                );
                moved += usize::from(x.d[j] != 0.0);
            }
            assert!(moved > 0, "{} moves no price or wage", SEEDED[j]);
        }
    }

    /// RFC 0415's measurement, run by hand (`--ignored --nocapture`): the largest gap between
    /// tangents and central differences per output block (prices, wages, employment, employed,
    /// output, sales, income) after 1, 3 and 12 gradient ticks, at three steps. Gaps that
    /// shrink tenfold with each tenfold step are the differences resolving the ledger's and
    /// the floors' rounding, which the tangents hold at derivative 1 (ADR 0473).
    #[test]
    #[ignore]
    fn full_tick_gradient_gaps() {
        let (w, tick) = p2_at_24();
        let base = seeded_values(&w, SEEDED);
        let lens = [
            w.markets.price.len(),
            w.wage.len(),
            w.employment.len(),
            w.employed.len(),
            w.output.len(),
            w.sales.len(),
            w.income.len(),
        ];
        for ticks in [1u32, 3, 12] {
            let dual = outputs(&run_dual(&w, tick, ticks, SEEDED));
            for j in 0..3 {
                for rel in [1e-6, 1e-5, 1e-4] {
                    let h = rel * base[j].abs().max(1.0);
                    let (mut up, mut down) = (base, base);
                    up[j] += h;
                    down[j] -= h;
                    let up = outputs(&run_at(&w, tick, ticks, SEEDED, up));
                    let down = outputs(&run_at(&w, tick, ticks, SEEDED, down));
                    let mut start = 0;
                    let gaps: Vec<String> = lens
                        .iter()
                        .map(|&n| {
                            let gap = (start..start + n).fold(0.0f64, |m, i| {
                                let fd = (up[i] - down[i]) / (2.0 * h);
                                m.max((dual[i].d[j] - fd).abs() / fd.abs().max(1.0))
                            });
                            start += n;
                            format!("{gap:.1e}")
                        })
                        .collect();
                    eprintln!("{ticks} {} {rel:e}: {}", SEEDED[j], gaps.join(" "));
                }
            }
        }
    }

    /// The lengths of the seven output blocks of [`outputs`], in its order.
    fn block_lengths(w: &EconWorld) -> [usize; 7] {
        [
            w.markets.price.len(),
            w.wage.len(),
            w.employment.len(),
            w.employed.len(),
            w.output.len(),
            w.sales.len(),
            w.income.len(),
        ]
    }

    /// ADR 0530's temperature: the largest of 1e-2, 1e-3 and 1e-4 at which posted prices and
    /// wages after 12 gradient ticks of `w` from `tick` in the smoothed build differ from the
    /// release build by at most 1e-3 relative; `None` if none does.
    fn smoothing_temperature(w: &EconWorld, tick: u32) -> Option<f64> {
        let at = |smooth| {
            let mut s = w.clone();
            s.markets.smooth = smooth;
            prices_and_wages(&run_at(&s, tick, 12, SEEDED, seeded_values(w, SEEDED)))
        };
        let release = at(None);
        [1e-2, 1e-3, 1e-4].into_iter().find(|&tau| {
            let gap = at(Some(tau))
                .iter()
                .zip(&release)
                .fold(0.0f64, |m, (s, r)| m.max((s / r - 1.0).abs()));
            eprintln!("tau {tau:e}: largest relative gap to release {gap:e}");
            gap <= 1e-3
        })
    }

    /// ADR 0530: the smoothed build of the P2 golden world from tick 24 has a temperature
    /// within the bias budget, and with the switch off a lifted world carries none.
    #[test]
    fn smoothed_build_has_a_temperature_within_the_bias_budget() {
        let (w, tick) = p2_at_24();
        assert_eq!(w.markets.smooth, None);
        let tau = smoothing_temperature(&w, tick);
        assert!(
            tau.is_some(),
            "no temperature keeps prices and wages within 1e-3"
        );
        let mut s = w.clone();
        s.markets.smooth = tau;
        assert_eq!(s.lift::<ceteris_core::real::Dual<1>>().markets.smooth, tau);
    }

    /// ADRs 0532 and 0534: on the smoothed build at ADR 0530's temperature, 12 gradient ticks
    /// of the P2 golden world from tick 24 with four seeds. Each output is judged against
    /// central differences D(h) on the ladder h = 10^-k max(1, |theta|), k = 6 to 3, with the
    /// bound e(h) = |D(h) - D(10 h)| (Stepleman and Winarsky 1979): a component passes at an h
    /// with e(h) <= 1e-3 max(1, |D(h)|) and |dual - D(h)| <= 1e-6 max(1, |D(h)|) + e(h). No price
    /// or wage may be unresolved; the count of the rounded outputs is reported per block. Each
    /// seed moves some price or wage.
    #[test]
    fn smoothed_build_gradients_over_12_ticks_match_the_h_ladder() {
        const BLOCKS: [&str; 7] = [
            "prices",
            "wages",
            "employment",
            "employed",
            "output",
            "sales",
            "income",
        ];
        let (mut w, tick) = p2_at_24();
        w.markets.smooth = smoothing_temperature(&w, tick);
        assert!(w.markets.smooth.is_some());
        let base = seeded_values(&w, SEEDED_4);
        let dual = outputs(&run_dual(&w, tick, 12, SEEDED_4));
        let lens = block_lengths(&w);
        let strict = lens[0] + lens[1];
        for j in 0..4 {
            // D(10^-k max(1, |theta|)) for k = 2 to 6, at index 6 - k
            let ladder: Vec<Vec<f64>> = (2..=6)
                .rev()
                .map(|k| {
                    let h = 10f64.powi(-k) * base[j].abs().max(1.0);
                    let (mut up, mut down) = (base, base);
                    up[j] += h;
                    down[j] -= h;
                    let up = outputs(&run_at(&w, tick, 12, SEEDED_4, up));
                    let down = outputs(&run_at(&w, tick, 12, SEEDED_4, down));
                    up.iter()
                        .zip(&down)
                        .map(|(u, d)| (u - d) / (2.0 * h))
                        .collect()
                })
                .collect();
            let mut unresolved = [0usize; 7];
            let mut moved = 0;
            let (mut block, mut end) = (0, lens[0]);
            for (i, x) in dual.iter().enumerate() {
                while i >= end {
                    block += 1;
                    end += lens[block];
                }
                let x = x.d[j];
                if i < strict {
                    moved += usize::from(x != 0.0);
                }
                let resolved = (0..4).any(|k| {
                    let d = ladder[k][i];
                    let e = (d - ladder[k + 1][i]).abs();
                    let scale = d.abs().max(1.0);
                    e <= 1e-3 * scale && (x - d).abs() <= 1e-6 * scale + e
                });
                unresolved[block] += usize::from(!resolved);
            }
            assert!(moved > 0, "{} moves no price or wage", SEEDED_4[j]);
            assert_eq!(
                unresolved[..2],
                [0, 0],
                "{} leaves prices or wages unresolved",
                SEEDED_4[j]
            );
            eprintln!(
                "{}: unresolved {}",
                SEEDED_4[j],
                BLOCKS
                    .iter()
                    .zip(unresolved.iter().zip(lens))
                    .map(|(b, (u, n))| format!("{b} {u}/{n}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }

    /// #1244: persons moved from one province to another without a migration flow leave the
    /// total unchanged and are still caught, at the first province they left.
    #[test]
    fn a_breach_that_nets_to_zero_across_provinces_is_caught() {
        let before = [10, 20, 30];
        assert_eq!(breach(&before, &[11, 19, 30], |_| 0), Some((0, 1)));
        assert_eq!(breach(&before, &[11, 19, 30], |p| [1, -1, 0][p]), None);
        assert_eq!(breach(&before, &[10, 20, 31], |_| 0), Some((2, 1)));
    }
}
