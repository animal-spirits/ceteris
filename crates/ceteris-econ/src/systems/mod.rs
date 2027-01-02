//! The P2 tick pipeline (`specs/econ/SPEC.md`, System order; `specs/trade/SPEC.md`, System
//! order): T1 deliver, E1 labour, E2 produce, E3 demand, T2 source, T3 clear, T2b dispatch,
//! T4 reprice, E4 distribute, E5 assert.
//!
//! Per-entity computations that are heavy (labour targets, the clearing wage, production)
//! run with rayon into fixed slots. Ledger operations run in parallel only on disjoint parts
//! of the ledger, each part in the order a serial pass would take: one province's run of
//! accounts per task at E2 (`ProvinceLedger`), one good's column per task at T1, T3 (local
//! goods) and T2b (goods moves). Every other ledger operation, and every tangent posting, is
//! applied serially in province, enterprise, pop or good ID order, so results do not depend on
//! the thread count.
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
use std::sync::Arc;

use rayon::prelude::*;

use crate::currency::Currencies;
use crate::fiscal::Government;
use crate::world::Post;
use ceteris_core::entity::EntityId;
use ceteris_core::event::Event;
use ceteris_core::invariant::overflow;
use ceteris_core::ledger::{AccountId, Entry, Flow, GoodColumn, Ledger, ProvinceLedger};
use ceteris_core::real::{BalanceTangents, GoodsTangents, Real};
use ceteris_core::reduce::fixed_sum;
use ceteris_core::rng::{Seed, Stream};
use ceteris_core::schedule::{Cadence, Ctx, Schedule, SystemDef, SystemId};
use ceteris_core::sim::State;
use ceteris_core::timing::{self, NONE};
use ceteris_run::{ReplayError, check_table_read};
use ceteris_trade::pipeline::Push;
use ceteris_trade::source::{HOUSEHOLD, INTERMEDIATE};
use ceteris_trade::{Kernel, Sourced, dispatch as dispatch_good, source_weighted, units_due};

use crate::demand::{PiglAt, fixed_shares};
use crate::inputs::{EconInputs, TRANSFER_YEARS};
use crate::labour::{allocate, clearing_wage_at, wage_step_at};
use crate::local;
use crate::params::{EconParams, Transfers};
use crate::production::{
    labour_for_value_added, labour_target, labour_target_uncapped, marginal_value_added, rho,
    value_added,
};
use crate::world::{
    Accounts, Buyer, DIVIDEND, EXPORT_TAX, EconWorld, FINAL_DEMAND, FOREIGN_DIVIDEND, GOV_INTEREST,
    GOV_TRANSFER, Layout, LocalClear, ONE_OFF, Order, PURCHASE, Payments, REBATE, SALE,
    SPEND_BLOCK, TARIFF, TAX, TRADE, TRANSFER, WAGE, WRITE_OFF, adjust_stock, to_minor,
    to_numeraire, to_numeraire_wide,
};

mod banking;
mod chokepoints;
mod drop_zeros;
mod e1_labour;
mod e2_produce;
mod e3_demand;
mod e4_distribute;
mod epidemics;
mod firms;
mod housing;
mod policy;
mod population;
mod reprice;
mod risk;
mod trade;

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests;

pub(crate) use banking::take_from;
pub use chokepoints::*;
pub use e1_labour::*;
pub use e2_produce::*;
pub use e3_demand::*;
pub use e4_distribute::*;
pub use epidemics::*;
pub use firms::*;
pub use housing::*;
pub use policy::*;
pub use population::*;
pub use reprice::*;
pub use risk::*;
pub use trade::*;

/// P149 months of use an enterprise keeps in stock beyond replacement and transit (owner
/// decision, 2026-10-24; a constant, outside the static digest: calibration stage 5 uses it).
pub const COVER: f64 = 1.0;

/// P229 the part of the gap between an enterprise's stock of a local good and its target that a month's order
/// closes with `section.local_refill` on: a gap lasts 2.5 months on average (Schuh 1996; ADR 1049).
pub const LOCAL_REFILL: f64 = 0.4;

/// P192 the value of non-employment as a share of the base wage, the frictionless wage's floor
/// at base consumer prices (ADR 0567, RFC 0428 D4; a constant, outside the static digest, as in
/// `ceteris_reference::io::NON_EMPLOYMENT_VALUE`).
pub const NON_EMPLOYMENT_VALUE: f64 = 0.47;

/// The seed of a run that names none: a lone run from the CLI or a test. An ensemble member and a
/// workbench branch run on their own seed (RFC 0517). The schedule draws in six systems: the
/// monetary system (230), with regime hazards on, one uniform per country and tick on the regime
/// stream (`regime_hazard::KIND`); investment (234), with banks on, one per country with a weak bank and tick (`banks::RUN_KIND`,
/// RFC 0608); risk appetite (238), once on, two normals for the world (`risk::KIND`, RFC 0620); and migration (227), with migration on, the steps of its
/// controlled rounding on a stream per (tick, origin) (`migration::KIND`, ADR 0930); and housing (236), with
/// lending limits on, one per country and tick (`lending_limits::KIND`, RFC 0660); and epidemics (226), once on, one per
/// province and tick and two more for an outbreak (`epidemic::KIND`, RFC 0669); and chokepoints (245), once on, one per chokepoint and tick
/// (`chokepoint::KIND`, RFC 0679); the seed
/// changes a state only through these.
pub const SEED: Seed = Seed(42);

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
    let mut systems: Vec<SystemDef<EconWorld>> = econ_systems()
        .into_iter()
        .map(|s| {
            if s.id == LABOUR {
                return def(LABOUR.0, s.name, |w: &mut EconWorld, ctx| {
                    if w.params.clearing_prices {
                        w.scratch.clearing = crate::clearing::clear_prices(w);
                    }
                    w.choose_inputs(ctx.tick);
                    labour(w);
                    crate::channels::after_labour(w, ctx.tick)
                });
            }
            if s.id != REPRICE {
                return s;
            }
            def(REPRICE.0, s.name, |w, ctx| {
                reprice(w);
                crate::channels::after_reprice(w, ctx.tick)
            })
        })
        .collect();
    systems.extend([
        at(223, "education", Cadence::Annual { month: 0 }, |w, _| {
            education(w)
        }),
        def(226, "epidemics", epidemics),
        def(220, "demography", |w, _| demography(w)),
        def(225, "sectors", |w, _| sector_switching(w)),
        def(227, "migration", |w, ctx| {
            migration(w, ctx.tick, |o| {
                ctx.stream(crate::migration::KIND, EntityId(o as u32))
            })
        }),
        def(229, "settlement", |w, _| settlement(w)),
        def(230, "monetary", |w, ctx| {
            let read = w.monetary.is_some() || w.fiscal.is_some() || w.capital.is_some();
            w.scratch.made = read.then(|| policy::made_by_enterprise(w));
            policy::pay_growth(w);
            monetary(w, ctx)
        }),
        def(238, "risk_appetite", risk_appetite),
        def(231, "fx", |w, _| crate::fx::step(w)),
        def(232, "fiscal", fiscal),
        def(233, "energy_policy", |w, _| {
            energy_policy(w);
            save_for_debt(w)
        }),
        def(234, "investment", |w, ctx| {
            banking::bank_runs(w, ctx);
            investment(w)
        }),
        def(236, "housing", |w, ctx| {
            limit_lending(w, ctx);
            housing(w);
            w.scratch.made = None;
        }),
        at(243, "investment_order", Cadence::Quarterly, |w, _| {
            investment_order(w)
        }),
        def(244, "firms", |w, ctx| firms(w, ctx.tick)),
        def(245, "chokepoints", chokepoints),
        def(246, "drop_zeros", drop_zeros::log),
        def(210, "assert", |w, ctx| assert_invariants(w, ctx.tick)),
    ]);
    Schedule::new(systems)
}

/// T4's system id: the release schedule runs [`reprice`] there, which adds the money anchor to
/// [`reprice_rule`].
const REPRICE: SystemId = SystemId(208);

/// E1's system id: with clearing prices the release schedule finds the month's prices just before it.
const LABOUR: SystemId = SystemId(202);

/// Systems 201 to 209 (E0 to E4) in their order, on any number type, with T4 by
/// the rule and full cost. [`schedule`] runs them with T4 by [`reprice`], and [`gradient_tick`] as
/// they are.
pub fn econ_systems<T: Real + Send + Sync + 'static>() -> Vec<SystemDef<EconWorld<T>>> {
    let def = |id, name, run| SystemDef {
        id: SystemId(id),
        name,
        cadence: Cadence::Monthly,
        run,
    };
    vec![
        def(201, "deliver", |w, ctx| {
            w.advance_kernel();
            w.scratch.hours = (w.epidemics.iter().flat_map(|x| &x.idle))
                .map(|idle| 1.0 - idle)
                .collect();
            if let Some((_, cohorts)) = &w.pop {
                let before = w.people.supply.clone();
                w.people.read(&w.inputs, &w.params.edu_eff, cohorts);
                w.scratch.output_growth = labour_growth(w, &before);
            }
            let mut dearer = Vec::new();
            if w.grows() {
                let world = w.growth.as_mut().map_or(1.0, |g| g.step());
                let mut by = vec![world; w.inputs.n_countries()];
                let people =
                    (w.catch_up.as_ref()).map(|_| crate::catch_up::human_capital(&w.schooling()));
                if let (Some(c), Some(people)) = (&mut w.catch_up, people) {
                    let caught_up = c.step(&people);
                    by.iter_mut().zip(caught_up).for_each(|(b, x)| *b *= x);
                }
                if let Some(s) = &w.sector_growth {
                    let (parts, size) = w.sector_parts(&s.recipes.sector);
                    let (apart, costs) = (w.sector_growth.as_mut())
                        .map(|s| s.step(&parts, &size))
                        .unwrap_or_default();
                    by.iter_mut().zip(apart).for_each(|(b, x)| *b *= x);
                    let (costs, basket) = w.beside_the_basket(costs);
                    w.scratch.price_trend = costs;
                    if let Some(s) = &mut w.sector_growth {
                        (s.dearer.iter_mut().zip(&basket)).for_each(|(sum, x)| *sum += x);
                    }
                    dearer = basket;
                    w.fit_recipes();
                    if let (Some(c), Some(s)) = (&mut w.capital, &mut w.sector_growth) {
                        let (inp, to) = (&*w.inputs, s.orders(&parts));
                        c.redirect(|e| {
                            let country = inp.country_of(inp.enterprises.province[e] as usize);
                            let good = usize::from(inp.enterprises.good[e]);
                            to[country * crate::sector_growth::N
                                + usize::from(s.recipes.sector[good])]
                        });
                    }
                }
                if let Some(c) = &mut w.capital {
                    let (inp, by) = (&*w.inputs, &by);
                    c.keep_pace(|e| by[inp.country_of(inp.enterprises.province[e] as usize)]);
                }
                if w.pop.is_none() {
                    w.scratch.output_growth = vec![1.0; w.inputs.n_countries()];
                }
                (w.scratch.output_growth.iter_mut().zip(by)).for_each(|(x, b)| *x *= b);
                w.save_fuel();
            }
            // what a country makes gets cheaper beside what its people buy, at whose prices central banks aim
            let mut growth = w.scratch.output_growth.clone();
            (growth.iter_mut().zip(&dearer)).for_each(|(x, d)| *x *= libm::exp(-d));
            w.grow_money(&growth);
            drift(w, ctx.tick);
            deliver(w)
        }),
        def(LABOUR.0, "labour", |w, ctx| {
            w.choose_inputs(ctx.tick);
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
        def(REPRICE.0, "reprice", |w, ctx| {
            reprice_gradient(w);
            crate::channels::after_reprice(w, ctx.tick)
        }),
        def(209, "distribute", |w, ctx| distribute(w, ctx.tick)),
    ]
}

/// Systems 201 to 209 of tick `tick` in a gradient run (ADR 0475): [`econ_systems`] after the
/// start of the tick, so T4 is `reprice_gradient` (the price anchor is off in a lifted world). The
/// mechanisms [`EconWorld::lift`] refuses are off, so their systems do nothing, and system 210
/// only checks; a release world run through this equals the schedule bit for bit.
pub fn gradient_tick<T: Real + Send + Sync + 'static>(w: &mut EconWorld<T>, tick: u32) {
    w.open_tick();
    Schedule::new(econ_systems()).run_tick(w, SEED, tick);
}

/// Each country's multipliers of A and L0 at `tick` from the initial drift (ADR 0103, S23 and
/// P153): with fade(t) = 1 - 2^(-t / h), t = tick / 12 years, ln alpha = g_A h / ln 2 fade(t)
/// (TFP growing at g_A 2^(-t / h)). Capital does not drift (RFC 0596), so L0's is 1. Ones at tick
/// 0, under S23 off and for inputs without drifts.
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
            let ln_alpha = c.drift_a[k] * h / std::f64::consts::LN_2 * fade;
            [libm::exp(ln_alpha), 1.0]
        })
        .collect()
}

/// E0: this tick's multipliers of A and L0 into `Scratch::drift`: the initial drift's, and on A
/// public capital's with the fiscal system on (ADR 0977), and the growth of the world (RFC 0681) and of a country that catches up (RFC 0691),
/// which takes the place of the drift. With capital on, which grows
/// alike, an enterprise's A takes the labour share of that growth: the rest is taken off its factor from capital.
pub fn drift<T: Real>(w: &mut EconWorld<T>, tick: u32) {
    w.scratch.drift = if w.catch_up.is_some() {
        vec![[1.0; 2]; w.inputs.n_countries()]
    } else {
        drift_factors(&w.inputs, &w.params, tick)
    };
    if let Some(g) = &w.fiscal {
        for (d, k) in w.scratch.drift.iter_mut().zip(&g.public_capital) {
            d[0] *= k.productivity(g.public_elasticity);
        }
    }
    w.scratch.cap = if w.capital.is_none() && w.firms.is_none() {
        Vec::new()
    } else {
        let (capital, firms) = (w.capital.as_ref(), w.firms.as_ref());
        let inp = &*w.inputs;
        (0..inp.n_enterprises())
            .into_par_iter()
            .with_min_len(256)
            .map(|e| {
                capital.map_or(1.0, |c| c.factor(e, inp.ent_s_l(e)))
                    * firms.map_or(1.0, |f| f.factor(e))
            })
            .collect()
    };
    if w.grows() {
        // without capital productivity takes all of the growth; with it, which grows alike, the labour share (Uzawa 1961)
        let level: Vec<f64> = (0..w.inputs.n_countries()).map(|c| w.grown(c)).collect();
        for (d, &x) in w.scratch.drift.iter_mut().zip(&level) {
            d[0] *= libm::exp(x);
        }
        if w.capital.is_some() {
            let inp = &*w.inputs;
            for (e, k) in w.scratch.cap.iter_mut().enumerate() {
                let x = level[inp.country_of(inp.enterprises.province[e] as usize)];
                *k *= libm::exp(x * inp.ent_s_l(e)) / libm::exp(x);
            }
        }
        // a sector's workers have the capital of any other's, so what sets it apart is all productivity
        if let Some(s) = &w.sector_growth {
            let inp = &*w.inputs;
            w.scratch.cap.resize(inp.n_enterprises(), 1.0);
            for (e, k) in w.scratch.cap.iter_mut().enumerate() {
                let c = inp.country_of(inp.enterprises.province[e] as usize);
                let good = usize::from(inp.enterprises.good[e]);
                *k *= libm::exp(s.level[usize::from(s.recipes.sector[good])] - s.mix[c]);
            }
        }
    }
}

/// Each country's output over last month's as its labour supply moves from `before` (ADR 1011):
/// an enterprise's value added is its wage bill over its labour share, and grows by that share
/// of its province's labour growth (Solow 1957).
fn labour_growth<T: Real>(w: &EconWorld<T>, before: &[f64]) -> Vec<f64> {
    let inp = &*w.inputs;
    let (mut added, mut more) = (vec![0.0; inp.n_countries()], vec![0.0; inp.n_countries()]);
    for (e, &i) in inp.enterprises.province.iter().enumerate() {
        let i = i as usize;
        let (c, bill) = (inp.country_of(i), w.wage_bill(e));
        added[c] += bill / inp.ent_s_l(e);
        more[c] += bill * (w.people.supply[i] / before[i] - 1.0);
    }
    let over = |(&x, y): (&f64, f64)| if y > 0.0 { 1.0 + x / y } else { 1.0 };
    more.iter().zip(added).map(over).collect()
}

/// Enterprise `e`'s A and L0 under this tick's drift multipliers; `cap` is its factor from
/// capital and from its firms (empty with both off, ADR 0204, RFC 0590).
pub(crate) fn tech(inp: &EconInputs, drift: &[[f64; 2]], cap: &[f64], e: usize) -> (f64, f64) {
    let [a, l0] = drift[inp.country_of(inp.enterprises.province[e] as usize)];
    let k = cap.get(e).copied().unwrap_or(1.0);
    (inp.enterprises.a[e] * a * k, inp.enterprises.l0[e] * l0)
}

/// [`tech`] of enterprise `e` at the hours that its workers put in this month, where an epidemic keeps them at home (ADR 1204).
/// Hiring goes by [`tech`]: those at home are still employed.
pub(crate) fn tech_at_work<T: Real>(w: &EconWorld<T>, e: usize) -> (f64, f64) {
    let inp = &*w.inputs;
    let (a, l0) = tech(inp, &w.scratch.drift, &w.scratch.cap, e);
    let hours = w.hours(inp.enterprises.province[e] as usize);
    (at_hours(a, hours, inp.ent_s_l(e)), l0)
}

/// The productivity `a` of workers with the labour share `s_l` who put in the part `hours` of their hours.
fn at_hours(a: f64, hours: f64, s_l: f64) -> f64 {
    if hours == 1.0 {
        a
    } else {
        a * libm::pow(hours, s_l)
    }
}

pub(crate) fn pay(ledger: &mut Ledger, flow: Flow, from: AccountId, to: AccountId, amount: i64) {
    if amount != 0 {
        ledger.transfer(flow, from, to, amount);
    }
}

/// A payment through the financiers where the accounts' currencies differ (RFC 0366), its entries made by `pay` in turn, those of 0
/// too; returns what `to` receives.
fn entries_across(
    cur: Option<&crate::currency::Currencies>,
    from: AccountId,
    to: AccountId,
    amount: i64,
    mut pay: impl FnMut(AccountId, AccountId, i64),
) -> i64 {
    match cur {
        Some(c) => c.cross_by(from, to, amount, pay),
        None => {
            pay(from, to, amount);
            amount
        }
    }
}

/// Splits `total` minor units in proportion to `weights`, rounding the cumulative shares
/// half to even, so the parts add up to `total` exactly. Without a positive weight the last
/// part takes everything. The total may be a wide (`i128`) balance; each part is one payment
/// and must fit `i64`.
pub(crate) fn split(
    total: impl Into<i128>,
    weights: impl ExactSizeIterator<Item = f64> + Clone,
    out: &mut Vec<i64>,
) {
    let total: i128 = total.into();
    let n = weights.len();
    let sum: f64 = weights.clone().sum();
    // Cumulative rounding: each `upto` is monotone in `cum`, so with weights >= 0 every part
    // is >= 0 and the parts sum to `total` exactly, at any size (#1451).
    let shares = weights.scan(0.0, |cum, w| {
        assert!(w >= 0.0, "split: weight {w} is not a non-negative number");
        *cum += w;
        Some(if sum > 0.0 { *cum / sum } else { 0.0 })
    });
    out.clear();
    // an f64 holds a total to 2^53 and its parts exactly, and `i64` their sums
    if let Some(total) = i64::try_from(total)
        .ok()
        .filter(|t| t.unsigned_abs() <= 1 << 53)
    {
        let (whole, mut paid) = (total as f64, 0);
        for (j, share) in shares.enumerate() {
            let upto = if j + 1 == n {
                total
            } else {
                (whole * share).round_ties_even() as i64
            };
            out.push(upto - paid);
            paid = upto;
        }
        return;
    }
    let mut paid = 0i128;
    for (j, share) in shares.enumerate() {
        let upto = if j + 1 == n {
            total
        } else {
            // Above 2^53 `total as f64` can round past `total`; the clamp keeps each part's
            // sign that of `total` and changes nothing below 2^53.
            let upto = (total as f64 * share).round_ties_even() as i128;
            if total >= 0 {
                upto.min(total)
            } else {
                upto.max(total)
            }
        };
        out.push(
            i64::try_from(upto - paid)
                .unwrap_or_else(|_| overflow("ledger overflow: a payment beyond i64".into())),
        );
        paid = upto;
    }
}

/// [`split`] in two.
fn split_two(total: i64, weights: [f64; 2]) -> [i64; 2] {
    let [a, b] = weights;
    assert!(
        a >= 0.0 && b >= 0.0,
        "split: weights {a} and {b} are not non-negative numbers"
    );
    let sum = a + b;
    let share = if sum > 0.0 { a / sum } else { 0.0 };
    let first = (total as f64 * share).round_ties_even() as i64;
    // above 2^53 `total as f64` can round past `total`
    let first = if total >= 0 {
        first.min(total)
    } else {
        first.max(total)
    };
    [first, total - first]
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

/// E5: the invariants are checked by `State::end_tick` after the schedule; debug builds also
/// check them here, so a violation stops the run inside the tick that caused it.
pub fn assert_invariants(w: &mut EconWorld, tick: u32) {
    if cfg!(debug_assertions)
        && let Err(v) = w.end_tick(tick)
    {
        panic!("{v}");
    }
}
