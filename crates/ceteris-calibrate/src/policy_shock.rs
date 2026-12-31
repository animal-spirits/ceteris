//! Scoring of the policy-rate shock (RFC 0451, ADRs 0619 to 0621, #1099): P5a gate item 2, and
//! its credit criterion at the P5b gate (RFC 0504, ADR 0774).
//!
//! Inputs are paired responses, branch minus baseline per ensemble member, at months
//! `h = 0..=HORIZON` after the shock. A sign criterion is met when the 90% bootstrap interval of
//! the members' window means lies wholly on its side of zero; a timing criterion is read on the
//! ensemble mean path, and so is the output depth band. Every response holds exactly
//! [`MEMBERS`] members. A run with no stock of private loans has
//! no credit response and does not meet the credit criterion.
//!
//! [`measure`] runs the shock of ADR 0619 on a world and reads those responses (#1188).

use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;

use ceteris_core::ledger::AccountId;
use ceteris_core::rng::Seed;
use ceteris_econ::ensemble::run_pair_path;
use ceteris_econ::monetary::Regime;
use ceteris_econ::world::{PURCHASE, SALE};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_run::effects::{BOOTSTRAP_LEVEL, BOOTSTRAP_REPS, bootstrap_mean};
use ceteris_run::ensemble::ParamPrior;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use ceteris_trade::{N_CLASSES, TradeParams};

use crate::short_run::rho_of_half_life;

/// P209: size of the shock, annual (100 bp).
pub const P209: f64 = 0.01;
/// Run month of the shock edit (ADR 0619); month `h = 0` is the first month the rate carries it.
pub const SHOCK_MONTH: u32 = 12;
/// The sections the gate configuration switches on at tick 0, in order (ADR 0619, RFC 0502):
/// the investment rule carries the policy rate to demand through the cost of capital, and stocks of local goods
/// that refill at once would let small countries swing until the ledger overflows (RFC 0618), as would sellers who never look
/// at their costs (RFC 0626). Households save (RFC 0635).
pub const SECTIONS: [&str; 8] = [
    "section.monetary",
    "section.currencies",
    "section.fx",
    "section.capital",
    "section.investment_rule",
    "section.local_refill",
    "section.full_cost",
    "section.consumption",
];
/// What the P5b gate switches on besides [`SECTIONS`]: the banks whose loans it reads (RFC 0504), the homes that most of
/// those loans are for (RFC 0631), pay-outs that move slowly (RFC 0642) and households that buy less while money is dear
/// (RFC 0653).
pub const BANKS: [&str; 4] = [
    "section.banks",
    "section.housing",
    "section.payouts",
    "section.dear_money",
];

/// Months scored after the shock month.
pub const HORIZON: usize = 48;
/// Members of the gate ensemble, each response's exact size (ADR 0621).
pub const MEMBERS: usize = 32;

/// Months in which the output trough must fall.
pub const OUTPUT_TROUGH: RangeInclusive<usize> = 6..=30;
/// Months over which mean output must be below baseline.
pub const OUTPUT_MEAN: RangeInclusive<usize> = 6..=24;
/// Smallest and largest output trough depth, as a log difference.
pub const OUTPUT_DEPTH: RangeInclusive<f64> = 0.001..=0.03;
/// Months over which the mean price level must be below baseline.
pub const PRICES_MEAN: RangeInclusive<usize> = 24..=48;
/// Months over which the mean effective exchange rate must be appreciated.
pub const FX_IMPACT: RangeInclusive<usize> = 0..=2;
/// Months in which the largest appreciation must fall.
pub const FX_PEAK: RangeInclusive<usize> = 0..=36;
/// Months over which mean real private credit must be below baseline.
pub const CREDIT_MEAN: RangeInclusive<usize> = 12..=36;

/// Paired log responses, `[member][h]` with `h` in `0..=HORIZON`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Responses {
    /// Real value added of the shocked country.
    pub output: Vec<Vec<f64>>,
    /// Its consumer price level.
    pub prices: Vec<Vec<f64>>,
    /// Its nominal effective exchange rate, up is appreciation.
    pub fx: Vec<Vec<f64>>,
    /// Real stock of loans to its private non-financial agents; `None` when the run has none.
    pub credit: Option<Vec<Vec<f64>>>,
    /// What its households buy in a month over the price level (RFC 0640 D3); no criterion reads it.
    pub purchases: Vec<Vec<f64>>,
}

/// The gate a score is read for: P5a without the credit criterion, P5b with it (ADR 0774).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Item 2 of the P5a gate: output, prices, the exchange rate and members.
    P5a,
    /// The P5b gate: the P5a criteria and [`Criterion::CreditBelow`].
    P5b,
}

/// The criteria of the shock, in the order [`score`] returns them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Criterion {
    /// The ensemble mean output path is lowest in [`OUTPUT_TROUGH`].
    OutputTroughTiming,
    /// Mean output over [`OUTPUT_MEAN`] is below baseline.
    OutputBelow,
    /// The ensemble mean trough depth lies in [`OUTPUT_DEPTH`].
    OutputDepth,
    /// The mean price level over [`PRICES_MEAN`] is below baseline.
    PricesBelow,
    /// The mean effective rate over [`FX_IMPACT`] is appreciated.
    FxAppreciatesOnImpact,
    /// The ensemble mean appreciation is largest in [`FX_PEAK`].
    FxPeakTiming,
    /// Mean real private credit over [`CREDIT_MEAN`] is below baseline.
    CreditBelow,
    /// Every present response holds exactly [`MEMBERS`] members.
    Members,
}

/// One criterion's outcome: the statistic it was read on and whether it is met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// Which criterion.
    pub criterion: Criterion,
    /// The window mean, the trough or peak month, or the depth.
    pub value: f64,
    /// Whether the criterion is met.
    pub met: bool,
}

/// Every criterion `gate` reads on `r`, with the bootstrap keyed by `seed`.
///
/// # Panics
///
/// If a present response has no members or a member's path is not `HORIZON + 1` long.
pub fn score(r: &Responses, seed: Seed, gate: Gate) -> Vec<Check> {
    let output_mean = mean_path(&r.output);
    let trough = argext(&output_mean, |a, b| a < b);
    let depth = -output_mean[trough];
    let fx_mean = mean_path(&r.fx);
    let peak = argext(&fx_mean, |a, b| a > b);
    let below = |x: &[Vec<f64>], w: &RangeInclusive<usize>| sign(x, w, seed, -1.0);
    let check = |criterion, (value, met)| Check {
        criterion,
        value,
        met,
    };
    let checks = vec![
        check(
            Criterion::OutputTroughTiming,
            (trough as f64, OUTPUT_TROUGH.contains(&trough)),
        ),
        check(Criterion::OutputBelow, below(&r.output, &OUTPUT_MEAN)),
        check(
            Criterion::OutputDepth,
            (depth, OUTPUT_DEPTH.contains(&depth)),
        ),
        check(Criterion::PricesBelow, below(&r.prices, &PRICES_MEAN)),
        check(
            Criterion::FxAppreciatesOnImpact,
            sign(&r.fx, &FX_IMPACT, seed, 1.0),
        ),
        check(
            Criterion::FxPeakTiming,
            (peak as f64, FX_PEAK.contains(&peak)),
        ),
        check(
            Criterion::CreditBelow,
            r.credit
                .as_ref()
                .map_or((f64::NAN, false), |c| below(c, &CREDIT_MEAN)),
        ),
        check(Criterion::Members, {
            let n = r.output.len();
            let same = [&r.prices, &r.fx]
                .into_iter()
                .chain(r.credit.as_ref())
                .all(|x| x.len() == n);
            (n as f64, same && n == MEMBERS)
        }),
    ];
    checks
        .into_iter()
        .filter(|c| gate == Gate::P5b || c.criterion != Criterion::CreditBelow)
        .collect()
}

/// Whether households of the shocked country buy less on average over [`OUTPUT_MEAN`], read as [`Criterion::OutputBelow`] is
/// (RFC 0640 D3), and the mean.
pub fn purchases_below(r: &Responses, seed: Seed) -> (f64, bool) {
    sign(&r.purchases, &OUTPUT_MEAN, seed, -1.0)
}

fn edit(tick: u32, kind: EditKind, target: String, value: f64) -> Edit {
    Edit {
        tick,
        source: EditSource::User,
        god: false,
        kind,
        target,
        value,
        op: EditOp::Set,
        query: None,
    }
}

/// Half-life in months of the sourcing inertia (S12) of the gate configuration, the small test pack's fit to the ratio of trade's
/// answers after one year and ten (ADR 0589, RFC 0635). A run has none unless asked.
pub const SOURCING_HALF_LIFE: f64 = 30.6;

/// The trade parameters of the gate configuration: `inputs`' own with [`SOURCING_HALF_LIFE`] for every class.
pub fn trade_params(inputs: &EconInputs) -> TradeParams {
    TradeParams {
        rho: [rho_of_half_life(SOURCING_HALF_LIFE); N_CLASSES],
        ..inputs.trade_params()
    }
}

/// The sections that `gate` switches on, in order: [`SECTIONS`], [`BANKS`] at the P5b gate and those of `extra`, less the ones
/// that `extra` names with a minus in front.
///
/// # Panics
///
/// If `extra` leaves out a section that neither gate has.
pub fn sections<'a>(gate: Gate, extra: &[&'a str]) -> Vec<&'a str> {
    let banks = (gate == Gate::P5b).then_some(BANKS).into_iter().flatten();
    let mut on: Vec<&str> = SECTIONS.into_iter().chain(banks).collect();
    for &s in extra {
        match s.strip_prefix('-') {
            Some(out) => {
                let known = SECTIONS.contains(&out) || BANKS.contains(&out);
                assert!(known, "no gate has {out}");
                on.retain(|&o| o != out);
            }
            None => on.push(s),
        }
    }
    on
}

/// The baseline and branch logs of `gate`: its [`sections`] at tick 0 in both, and in the branch [`P209`] on `country`'s rate at
/// [`SHOCK_MONTH`].
pub fn logs(country: usize, gate: Gate, extra: &[&str]) -> (Vec<Edit>, Vec<Edit>) {
    let baseline: Vec<Edit> = sections(gate, extra)
        .into_iter()
        .map(|s| edit(0, EditKind::Switch, s.into(), 1.0))
        .collect();
    let mut branch = baseline.clone();
    branch.push(edit(
        SHOCK_MONTH,
        EditKind::Policy,
        format!("rate_shock.{country}"),
        P209,
    ));
    (baseline, branch)
}

/// The country of `w` with the largest base value added whose bank floats, once monetary
/// policy is on; `None` when none floats.
pub fn largest_floating(w: &EconWorld) -> Option<usize> {
    let m = w.monetary.as_ref()?;
    let inp = w.inputs();
    let mut va = vec![0.0; inp.n_countries()];
    for (e, &v) in inp.enterprises.va0.iter().enumerate() {
        va[inp.country_of(inp.enterprises.province[e] as usize)] += v;
    }
    (0..va.len())
        .filter(|&c| matches!(m.banks[c].regime, Regime::Float(_)))
        .max_by(|&a, &b| va[a].total_cmp(&va[b]).then(b.cmp(&a)))
}

/// One month of one member, read for `country`.
#[derive(Clone, Debug)]
struct Obs {
    /// Real value added: output at each enterprise's base value-added coefficient.
    va: f64,
    /// Consumer price level, as monetary policy reads it.
    level: f64,
    /// Log value of each country's currency, numeraire per unit; empty without currencies.
    log_e: Vec<f64>,
    /// Trade (exports plus imports, over the flow window) with each partner country.
    trade: Vec<f64>,
    /// Real private credit: enterprises' term loans and overdrafts and households' mortgages over the price level (RFC 0631);
    /// `None` without banks.
    credit: Option<f64>,
    /// What households paid for goods over the price level.
    purchases: f64,
    /// The first currency of the run that dropped zeros, and the month (RFC 0686).
    dropped_zeros: Option<(u32, u32)>,
}

fn observe(w: &EconWorld, country: usize) -> Obs {
    let inp = w.inputs();
    let nc = inp.n_countries();
    let ents = &inp.enterprises;
    let mine: Vec<usize> = (0..ents.province.len())
        .filter(|&e| inp.country_of(ents.province[e] as usize) == country)
        .collect();
    let va = mine.iter().map(|&e| ents.a_va[e] * w.output[e]).sum();
    let level = ceteris_econ::systems::price_levels(w)[country];
    // read at tick 0 too, before the sections are on
    let log_e = w.currencies.as_ref().map_or_else(Vec::new, |cur| {
        (0..nc)
            .map(|c| libm::log(cur.e[cur.of_country[c] as usize]))
            .collect()
    });
    let ng = inp.n_goods();
    let flows = w.scratch.flows.mean();
    let trade = if flows.pair_value.is_empty() {
        vec![0.0; nc]
    } else {
        (0..nc)
            .map(|j| {
                (0..ng)
                    .map(|g| {
                        flows.pair_value[(country * nc + j) * ng + g]
                            + flows.pair_value[(j * nc + country) * ng + g]
                    })
                    .sum()
            })
            .collect()
    };
    let pops: BTreeSet<AccountId> = (w.layout().accounts.pop.iter().enumerate())
        .filter(|&(k, _)| inp.country_of(inp.pops.province[k] as usize) == country)
        .map(|(_, &a)| a)
        .collect();
    let paid: i64 = (w.ledger.journal().iter())
        .filter(|x| (x.flow == SALE || x.flow == PURCHASE) && pops.contains(&x.from))
        .map(|x| x.amount)
        .sum();
    Obs {
        dropped_zeros: w.first_to_drop_zeros(),
        va,
        purchases: paid as f64 / level,
        level,
        log_e,
        trade,
        credit: w.banks.as_ref().map(|b| {
            let lent = |e: usize| {
                let overdraft = -w.ledger.money(w.layout().accounts.enterprise[e]).min(0);
                i128::from(b.loans[e]) + i128::from(overdraft)
            };
            let homes: i128 = (b.books[country].iter())
                .flat_map(|k| k.mortgages.iter())
                .sum();
            (mine.iter().map(|&e| lent(e)).sum::<i128>() + homes) as f64 / level
        }),
    }
}

/// Nominal effective exchange rate of `country`, up is appreciation: the trade-weighted mean
/// over partner countries of its currency's log value against theirs.
fn neer(o: &Obs, weights: &[f64], country: usize) -> f64 {
    weights
        .iter()
        .zip(&o.log_e)
        .map(|(w, e)| w * (o.log_e[country] - e))
        .sum()
}

/// The shock of ADR 0619 on `country` over `seeds`, one member at a time under common random
/// numbers, read as [`Responses`] at months `h = 0..=HORIZON` after it. Effective-rate weights
/// are each member's baseline trade with its partners over the year before the shock. `gate` is the
/// gate the run is for, with the sections of `extra` on beside its own ([`logs`]); credit is read where it has banks.
///
/// # Errors
///
/// Every member whose edits do not apply, whose run breaks an invariant or in which a currency drops zeros, after all have run, or a country with no
/// trade before the shock.
pub fn measure(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    country: usize,
    (gate, extra): (Gate, &[&str]),
    seeds: &[u64],
) -> Result<Responses, String> {
    let (baseline, branch) = logs(country, gate, extra);
    let first = SHOCK_MONTH + 1;
    let ticks = first + HORIZON as u32;
    let mut r = Responses::default();
    let mut stopped: Vec<String> = Vec::new();
    for &seed in seeds {
        let pair = run_pair_path(
            inputs,
            base,
            priors,
            (&baseline, &branch),
            &[seed],
            (ticks, 1),
            |w| observe(w, country),
        );
        let pair = match pair {
            Ok(pair) => pair,
            Err(e) => {
                stopped.push(format!("member {seed}: {e:?}"));
                continue;
            }
        };
        let (b, s) = (&pair.baseline[0].outcome, &pair.branch[0].outcome);
        let last = [b, s].map(|path| path.last().and_then(|(_, o)| o.dropped_zeros));
        if let Some((currency, month)) = last.into_iter().flatten().next() {
            stopped.push(format!(
                "member {seed}: prices ran away, currency {currency} drops zeros in month {month}"
            ));
            continue;
        }
        let at = |path: &[(u32, Obs)], tick: u32| -> Result<Obs, String> {
            path.iter()
                .find(|(t, _)| *t == tick)
                .map(|(_, o)| o.clone())
                .ok_or_else(|| format!("member {seed}: no record at tick {tick}"))
        };
        let mut weights = at(b, SHOCK_MONTH)?.trade;
        weights[country] = 0.0;
        let total: f64 = weights.iter().sum();
        if total.is_nan() || total <= 0.0 {
            return Err(format!("member {seed}: country {country} has no trade"));
        }
        weights.iter_mut().for_each(|w| *w /= total);
        let (mut y, mut p, mut fx, mut credit) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut purchases = Vec::new();
        for h in 0..=HORIZON as u32 {
            let (ob, os) = (at(b, first + h)?, at(s, first + h)?);
            y.push(libm::log(os.va) - libm::log(ob.va));
            p.push(libm::log(os.level) - libm::log(ob.level));
            purchases.push(libm::log(os.purchases) - libm::log(ob.purchases));
            fx.push(neer(&os, &weights, country) - neer(&ob, &weights, country));
            if let (Some(b), Some(s)) = (ob.credit, os.credit) {
                credit.push(libm::log(s) - libm::log(b));
            }
        }
        r.output.push(y);
        r.prices.push(p);
        r.fx.push(fx);
        r.purchases.push(purchases);
        if !credit.is_empty() {
            r.credit.get_or_insert_default().push(credit);
        }
    }
    if stopped.is_empty() {
        Ok(r)
    } else {
        Err(stopped.join("; "))
    }
}

/// Item 2 is met when every criterion is.
pub fn met(checks: &[Check]) -> bool {
    checks.iter().all(|c| c.met)
}

fn checked(x: &[Vec<f64>]) {
    assert!(!x.is_empty(), "a response needs at least one member");
    assert!(
        x.iter().all(|m| m.len() == HORIZON + 1),
        "each member's path covers months 0 to {HORIZON}"
    );
}

fn mean_path(x: &[Vec<f64>]) -> Vec<f64> {
    checked(x);
    (0..=HORIZON)
        .map(|h| x.iter().map(|m| m[h]).sum::<f64>() / x.len() as f64)
        .collect()
}

/// The first month whose value beats every earlier one under `better`.
fn argext(path: &[f64], better: impl Fn(f64, f64) -> bool) -> usize {
    (1..path.len()).fold(
        0,
        |best, h| {
            if better(path[h], path[best]) { h } else { best }
        },
    )
}

/// The window mean and whether its interval lies wholly on the side of `side` (+1 or -1).
fn sign(x: &[Vec<f64>], w: &RangeInclusive<usize>, seed: Seed, side: f64) -> (f64, bool) {
    checked(x);
    let n = (w.end() - w.start() + 1) as f64;
    let means: Vec<f64> = x
        .iter()
        .map(|m| m[w.clone()].iter().sum::<f64>() / n)
        .collect();
    let i = bootstrap_mean(&means, seed, BOOTSTRAP_REPS, BOOTSTRAP_LEVEL);
    let met = if side > 0.0 { i.lo > 0.0 } else { i.hi < 0.0 };
    (i.mean, met)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minus_leaves_a_section_out() {
        let on = sections(Gate::P5a, &["-section.consumption", "section.growth"]);
        assert_eq!(on[..7], SECTIONS[..7]);
        assert_eq!(on[7..], ["section.growth"]);
        assert_eq!(sections(Gate::P5b, &[]).len(), SECTIONS.len() + BANKS.len());
    }

    /// A textbook response: output troughs at 18 months at -0.5%, prices fall from month 12,
    /// the currency appreciates 1% on impact and decays, credit falls from month 6; members
    /// differ by small offsets.
    fn textbook(members: usize) -> Responses {
        let path = |f: &dyn Fn(f64) -> f64, k: usize| -> Vec<f64> {
            (0..=HORIZON)
                .map(|h| f(h as f64) * (1.0 + 0.01 * k as f64))
                .collect()
        };
        let each = |f: &dyn Fn(f64) -> f64| (0..members).map(|k| path(f, k)).collect();
        let hump = |h: f64| -0.005 * (h / 18.0) * libm::exp(1.0 - h / 18.0);
        let late = |h: f64| {
            if h < 12.0 {
                0.0
            } else {
                -0.001 * (h - 11.0) / 37.0
            }
        };
        let fx = |h: f64| 0.01 * libm::pow(0.9_f64, h);
        let credit = |h: f64| if h < 6.0 { 0.0005 } else { -0.002 };
        Responses {
            output: each(&hump),
            prices: each(&late),
            fx: each(&fx),
            credit: Some(each(&credit)),
            purchases: each(&hump),
        }
    }

    /// The fixture world with investment demand and its own currency and bank per country, as the
    /// gate configuration needs.
    fn fixture() -> Arc<EconInputs> {
        use ceteris_econ::fixture::{TAYLOR_1993, invest_world, with_banks};
        Arc::new(with_banks(invest_world(), TAYLOR_1993))
    }

    /// The shock runs end to end: the gate's sections switch on, the shocked country is found,
    /// and every response covers months 0 to 48; with the shock the effective rate moves on
    /// impact, while a branch equal to its baseline answers exactly zero everywhere.
    #[test]
    fn the_shock_runs_and_moves_the_exchange_rate_on_impact() {
        let inputs = fixture();
        let base = (EconParams::default(), TradeParams::default());
        let mut w = EconWorld::new(Arc::clone(&inputs), base.0.clone(), base.1.clone());
        for e in &logs(0, Gate::P5a, &[]).0 {
            ceteris_econ::edit::apply_edit(&mut w, e).unwrap();
        }
        let c = largest_floating(&w).expect("every bank floats");
        let r = measure(&inputs, &base, &[], c, (Gate::P5a, &[]), &[0, 1]).unwrap();
        assert_eq!(r.output.len(), 2);
        assert!(
            r.output
                .iter()
                .chain(&r.prices)
                .chain(&r.fx)
                .all(|m| m.len() == HORIZON + 1)
        );
        assert!(r.credit.is_none());
        assert!(r.fx.iter().all(|m| m[0] != 0.0), "{:?}", r.fx);
        let checks = score(&r, Seed(1), Gate::P5b);
        assert_eq!(checks.len(), 8);
        assert!(!met(&checks));
    }

    /// At the P5b gate the run has banks, and the loans of the shocked country's enterprises answer the shock.
    #[test]
    fn the_p5b_gate_reads_private_credit() {
        let mut inputs = (*fixture()).clone();
        let banks = ceteris_econ::fixture::united_states_banks();
        inputs.banks = Some(Arc::new(vec![Some(banks); inputs.n_countries()]));
        let base = (EconParams::default(), TradeParams::default());
        let r = measure(&Arc::new(inputs), &base, &[], 0, (Gate::P5b, &[]), &[0, 1]).unwrap();
        let credit = r.credit.as_ref().expect("the gate switches banks on");
        assert_eq!(credit.len(), 2);
        assert!(credit.iter().all(|m| m.len() == HORIZON + 1));
        assert!(credit.iter().flatten().all(|x| x.is_finite()));
        assert!(credit.iter().any(|m| m.iter().any(|&x| x != 0.0)));
        assert!(
            (score(&r, Seed(1), Gate::P5b).iter())
                .any(|c| c.criterion == Criterion::CreditBelow && c.value.is_finite())
        );
    }

    /// The gate's sections carry the rate to demand and on to production: within the first
    /// year after the shock both the investment rule's orders and the shocked country's real
    /// value added differ from the baseline's (RFC 0502 D1).
    #[test]
    fn the_shock_moves_investment_orders_and_output_within_a_year() {
        let inputs = fixture();
        let base = (EconParams::default(), TradeParams::default());
        let (baseline, branch) = logs(0, Gate::P5a, &[]);
        let read = |w: &EconWorld| {
            let orders = w.capital.as_ref().map(|c| c.order.iter().sum::<f64>());
            (orders, observe(w, 0).va)
        };
        let pair = run_pair_path(
            &inputs,
            &base,
            &[],
            (&baseline, &branch),
            &[0],
            (SHOCK_MONTH + 12, 1),
            read,
        )
        .unwrap();
        let year = |path: &[(u32, (Option<f64>, f64))]| -> (Vec<f64>, Vec<f64>) {
            path.iter()
                .filter(|(t, _)| *t > SHOCK_MONTH)
                .map(|(t, (o, va))| (o.unwrap_or_else(|| panic!("no capital at tick {t}")), *va))
                .unzip()
        };
        let (b, s) = (
            year(&pair.baseline[0].outcome),
            year(&pair.branch[0].outcome),
        );
        assert_eq!(b.0.len(), 12);
        assert!(
            b.0.iter().zip(&s.0).any(|(x, y)| x != y),
            "{:?} {:?}",
            b.0,
            s.0
        );
        assert!(
            b.1.iter().zip(&s.1).any(|(x, y)| x != y),
            "{:?} {:?}",
            b.1,
            s.1
        );
    }

    /// Renaming the numeraire adds one constant to every log value, so the effective rate,
    /// a weighted mean of cross rates, is the same for the numeraire and for any other country
    /// (RFC 0502 D2).
    #[test]
    fn the_effective_rate_does_not_depend_on_the_numeraire() {
        let weights = [0.0, 0.5, 0.3, 0.2];
        let log_e = vec![0.0, -0.4, 0.7, 1.9];
        let at = |log_e: Vec<f64>| Obs {
            dropped_zeros: None,
            purchases: 1.0,
            va: 1.0,
            level: 1.0,
            log_e,
            trade: Vec::new(),
            credit: None,
        };
        let shifted: Vec<f64> = log_e.iter().map(|e| e - log_e[2]).collect();
        let (a, b) = (
            neer(&at(log_e), &weights, 0),
            neer(&at(shifted), &weights, 0),
        );
        assert!((a - b).abs() < 1e-15, "{a} {b}");
        assert!(
            (a - (0.5 * 0.4 - 0.3 * 0.7 - 0.2 * 1.9)).abs() < 1e-15,
            "{a}"
        );
    }

    #[test]
    fn a_textbook_response_meets_every_criterion() {
        let checks = score(&textbook(32), Seed(1), Gate::P5b);
        assert!(met(&checks), "{checks:?}");
        assert_eq!(checks[0].value, 18.0);
        assert!((checks[2].value - 0.005).abs() < 1e-3);
    }

    #[test]
    fn a_run_without_private_loans_meets_p5a_item_2_and_not_the_p5b_credit_criterion() {
        let mut r = textbook(MEMBERS);
        r.credit = None;
        let p5a = score(&r, Seed(1), Gate::P5a);
        assert!(met(&p5a), "{p5a:?}");
        assert!(p5a.iter().all(|c| c.criterion != Criterion::CreditBelow));
        let checks = score(&r, Seed(1), Gate::P5b);
        assert!(!met(&checks));
        assert_eq!(
            checks
                .iter()
                .filter(|c| !c.met)
                .map(|c| c.criterion)
                .collect::<Vec<_>>(),
            [Criterion::CreditBelow]
        );
    }

    #[test]
    fn an_early_trough_a_tiny_response_and_a_depreciation_each_fail() {
        let mut early = textbook(32);
        for m in &mut early.output {
            m[2] = -0.02;
        }
        let failed = |r: &Responses| -> Vec<Criterion> {
            score(r, Seed(1), Gate::P5b)
                .into_iter()
                .filter(|c| !c.met)
                .map(|c| c.criterion)
                .collect()
        };
        assert_eq!(failed(&early), [Criterion::OutputTroughTiming]);

        let mut tiny = textbook(32);
        for m in &mut tiny.output {
            m.iter_mut().for_each(|x| *x *= 0.1);
        }
        assert_eq!(failed(&tiny), [Criterion::OutputDepth]);

        let mut weak = textbook(32);
        for m in &mut weak.fx {
            m.iter_mut().for_each(|x| *x = -*x);
        }
        assert!(failed(&weak).contains(&Criterion::FxAppreciatesOnImpact));
    }

    #[test]
    fn a_price_puzzle_in_the_first_year_is_not_scored() {
        let mut r = textbook(32);
        for m in &mut r.prices {
            m[..12].iter_mut().for_each(|x| *x = 0.002);
        }
        assert!(met(&score(&r, Seed(1), Gate::P5b)));
    }

    #[test]
    fn a_zero_response_meets_no_sign_criterion() {
        let zero = vec![vec![0.0; HORIZON + 1]; 32];
        let r = Responses {
            output: zero.clone(),
            prices: zero.clone(),
            fx: zero.clone(),
            credit: Some(zero.clone()),
            purchases: zero,
        };
        let checks = score(&r, Seed(1), Gate::P5b);
        for c in [1, 3, 4, 6] {
            assert!(!checks[c].met, "{:?}", checks[c]);
        }
    }

    /// One member's textbook response passes every other criterion with a zero-width interval,
    /// so the ensemble size is a criterion of its own.
    #[test]
    fn a_response_short_of_32_members_does_not_meet_item_2() {
        for n in [1, MEMBERS - 1] {
            let checks = score(&textbook(n), Seed(1), Gate::P5b);
            assert!(!met(&checks));
            let failed: Vec<_> = checks
                .iter()
                .filter(|c| !c.met)
                .map(|c| c.criterion)
                .collect();
            assert_eq!(failed, [Criterion::Members], "{n} members");
        }
        let mut uneven = textbook(MEMBERS);
        uneven.fx.pop();
        assert!(!met(&score(&uneven, Seed(1), Gate::P5b)));
    }
}
