//! Item 3 of the P5b gate, the transfer (RFC 0640 D2): every household of the small test world receives 1% of a month's income
//! once, in new money that is never taken back. The extra income of all is held against what the same households give on their own,
//! and their rule against what households in the United States spend of a lasting rise (D5). Reference households who spend a windfall
//! alike stay in the report.

use std::path::Path;
use std::sync::Arc;

use ceteris_calibrate::household_reference::{Reference, references};
use ceteris_core::sim::Sim;
use ceteris_econ::consumption::LITERATURE;
use ceteris_econ::equilibrium::Equilibrium;
use ceteris_econ::fixture::small_world;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::world::{MINOR_PER_UNIT, MINT, WAGE, to_numeraire, to_numeraire_wide};
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::EquilibriumFile;
use ceteris_trade::TradeParams;

/// Months before the transfer and after it.
const BEFORE: usize = 24;
const AFTER: usize = 180;
/// The transfer over a month's income.
const SHARE: f64 = 0.01;
/// Years over which the extra income is added up, and the part of the set's ends that its band is wider.
const YEARS: [usize; 4] = [1, 2, 3, 5];
const WIDER: f64 = 0.1;
/// The part of a lasting rise of income that households in the United States spend within the year, and its standard error (Blundell,
/// Pistaferri and Preston 2008, as in Kaplan and Violante 2010).
const LASTING: [f64; 2] = [0.64, 0.09];
/// Largest change of the extra income of any month, over the transfer, at which foresight has settled.
const SETTLED: f64 = 1e-4;

/// How prices are set in a run.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Prices {
    /// The rule and the sections that the rate-shock score runs it with (RFC 0635): the gate's.
    Gate,
    /// The rule alone.
    Rule,
    /// At what clears every market each month (RFC 0465).
    Clearing,
    /// The frictionless setting of V1, which ADR 0025 names.
    Free,
}

fn world(prices: Prices) -> EconWorld {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture/reference");
    let mut w = EconWorld::new(
        Arc::new(small_world()),
        EconParams {
            clearing_prices: prices == Prices::Clearing,
            ..match prices {
                Prices::Free => EconParams::frictionless(),
                _ => EconParams::default(),
            }
        },
        TradeParams::default(),
    );
    w.settle(&Equilibrium::read(&dir).unwrap());
    switch(&mut w, "section.consumption", 1.0).unwrap();
    if prices == Prices::Gate {
        for s in ["section.local_refill", "section.full_cost"] {
            switch(&mut w, s, 1.0).unwrap();
        }
    }
    w
}

/// What households expect to receive a month from the transfer on.
enum Expected<'a> {
    /// The rule's own: the past at `g`, the transfer left out.
    Past,
    /// Given, by month and pop.
    Given(&'a [Vec<f64>]),
}

/// A run: what each pop received each month from the transfer's on, the transfer left out, and the income of all.
struct Run {
    received: Vec<Vec<f64>>,
    income: Vec<f64>,
}

/// Runs the world with `share` of a month's income paid to each pop at the start of month [`BEFORE`].
fn run(prices: Prices, share: f64, expected: &Expected) -> Run {
    let mut sim = Sim::new(world(prices), schedule(), SEED);
    sim.run_until(BEFORE as u32)
        .unwrap_or_else(|v| panic!("{v}"));
    let pops = sim.world().inputs().n_pops();
    let own: Vec<f64> = sim.world().consumption.as_ref().unwrap().expected.clone();
    // expected income is set here from now on
    sim.world_mut().consumption.as_mut().unwrap().rule.g = 0.0;
    let mut out = Run {
        received: Vec::new(),
        income: Vec::new(),
    };
    let mut past = own;
    for month in 0..AFTER {
        let w = sim.world_mut();
        let acc = w.layout().accounts.clone();
        let mut held: Vec<f64> = (0..pops)
            .map(|k| {
                to_numeraire(w.ledger.money(acc.pop[k]) - w.consumption.as_ref().unwrap().after[k])
            })
            .collect();
        if let Expected::Given(path) = expected {
            w.consumption
                .as_mut()
                .unwrap()
                .expected
                .clone_from(&path[month]);
        } else {
            w.consumption.as_mut().unwrap().expected.clone_from(&past);
        }
        if month == 0 && share > 0.0 {
            for k in 0..pops {
                let minor = (w.income[k] * share * MINOR_PER_UNIT).round() as i64;
                w.ledger.transfer(MINT, acc.mint, acc.pop[k], minor);
            }
        }
        sim.run_until((BEFORE + month + 1) as u32)
            .unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        let at: std::collections::BTreeMap<u32, usize> =
            (0..pops).map(|k| (acc.pop[k].0, k)).collect();
        for x in w.ledger.journal().iter().filter(|x| x.flow == WAGE) {
            if let Some(&k) = at.get(&x.to.0) {
                held[k] += to_numeraire_wide(i128::from(x.amount));
            }
        }
        for (p, y) in past.iter_mut().zip(&held) {
            *p += LITERATURE.g * (y - *p);
        }
        out.received.push(held);
        out.income.push(w.income.iter().sum());
    }
    out
}

/// Expected income by month and pop where each expects what it will receive, `received`, weighted forward at `g` as the rule
/// weights the past; after the last month it stays as it is there.
fn foreseen(received: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let mut next = received.last().unwrap().clone();
    let mut path: Vec<Vec<f64>> = (received.iter().rev())
        .map(|y| {
            for (e, y) in next.iter_mut().zip(y) {
                *e += LITERATURE.g * (y - *e);
            }
            next.clone()
        })
        .collect();
    path.reverse();
    path
}

/// The extra income of all by month, over the transfer.
fn extra(base: &Run, with: &Run, transfer: f64) -> Vec<f64> {
    (with.income.iter().zip(&base.income))
        .map(|(a, b)| (a - b) / transfer)
        .collect()
}

fn by_year(months: &[f64]) -> Vec<f64> {
    months.chunks(12).map(|y| y.iter().sum()).collect()
}

/// The extra income by year of a world in which what is spent this month is income next month and nothing else happens, over a
/// transfer to all: the households' rule alone, with foresight or with its own expectations.
fn households_alone(foresight: bool) -> Vec<f64> {
    let r = LITERATURE;
    // long enough that the last month, which foresight carries on, does not reach the years read
    let months = 1200;
    let run = |ahead: Option<&[f64]>| {
        let (mut held, mut expected, mut spent) = (0.0, 0.0, 0.0);
        (0..months)
            .map(|t| {
                let income = spent;
                expected = ahead.map_or(expected + r.g * (income - expected), |e| e[t]);
                let received = income + f64::from(u8::from(t == 0));
                spent = r.a1 * (received - expected)
                    + expected
                    + r.lambda * (held - r.wstar * expected);
                held += received - spent;
                income
            })
            .collect::<Vec<f64>>()
    };
    let mut income = run(None);
    if foresight {
        for _ in 0..60 {
            let mut next = *income.last().unwrap();
            let mut ahead: Vec<f64> = (income.iter().rev())
                .map(|y| {
                    next += r.g * (y - next);
                    next
                })
                .collect();
            ahead.reverse();
            income = run(Some(&ahead));
        }
    }
    by_year(&income)
}

/// The part of a lasting rise of income that the households' rule spends within the year.
fn spent_of_a_lasting_rise(foresight: bool) -> f64 {
    let r = LITERATURE;
    let (mut held, mut expected) = (0.0, if foresight { 1.0 } else { 0.0 });
    let spent: f64 = (0..12)
        .map(|_| {
            expected += r.g * (1.0 - expected);
            let spent = r.a1 * (1.0 - expected) + expected + r.lambda * (held - r.wstar * expected);
            held += 1.0 - spent;
            spent
        })
        .sum();
    spent / 12.0
}

/// The year of `x` with the largest value.
fn peak(x: &[f64]) -> usize {
    (0..x.len()).max_by(|&a, &b| x[a].total_cmp(&x[b])).unwrap()
}

/// What of RFC 0640 is not met with `prices`: against the households' rule alone (D5), and in sign and peak against the extra
/// income by year of each reference household (D2), whose sizes are printed beside it.
fn missed(prices: Prices, references: &[Vec<f64>]) -> Vec<String> {
    let base = run(prices, 0.0, &Expected::Past);
    let transfer = SHARE * base.income[0];
    let first = run(prices, SHARE, &Expected::Past);
    let own = extra(&base, &first, transfer);
    let own_years = by_year(&own);
    println!(
        "{prices:?}, own expectations, by year: {:.2?}",
        &own_years[..5]
    );

    // foresight: each run expects what the one before received
    let (mut ahead, mut last) = (foreseen(&first.received), own);
    let mut change = f64::MAX;
    let mut rounds = 0;
    while change > SETTLED {
        assert!(rounds < 60, "foresight does not settle: {change}");
        let with = run(prices, SHARE, &Expected::Given(&ahead));
        let now = extra(&base, &with, transfer);
        change = (now.iter().zip(&last)).fold(0.0, |m, (a, b)| m.max((a - b).abs()));
        (ahead, last) = (foreseen(&with.received), now);
        rounds += 1;
    }
    let years = by_year(&last);
    println!(
        "{prices:?}, foresight after {rounds} rounds: {:.2?}",
        &years[..5]
    );

    let alone = households_alone(true);
    println!(
        "the households' rule alone: own expectations {:.2?}, foresight {:.2?}",
        &households_alone(false)[..5],
        &alone[..5]
    );

    let sum = |y: &[f64], n: usize| y[..n].iter().sum::<f64>();
    let mut missed = Vec::new();
    for n in YEARS {
        let ends = (references.iter().map(|y| sum(y, n)))
            .fold((f64::MAX, f64::MIN), |m, x| (m.0.min(x), m.1.max(x)));
        let (low, high) = (ends.0 * (1.0 - WIDER), ends.1 * (1.0 + WIDER));
        let got = sum(&years, n);
        let own = sum(&alone, n);
        println!(
            "{prices:?}, {n} years: {got:.2}, its households alone {own:.2}, the reference {low:.2} to {high:.2}"
        );
        if (got / own - 1.0).abs() > WIDER {
            missed.push(format!("{got:.2} for {own:.2} after {n} years"));
        }
    }
    if own_years[..5].iter().any(|&y| y <= 0.0) {
        missed.push(format!("a year without extra income: {own_years:?}"));
    }
    let late = |y: &Vec<f64>| peak(&y[..5]).abs_diff(peak(&own_years[..5])) > 1;
    if references.iter().all(late) {
        missed.push(format!("largest in year {}", peak(&own_years[..5]) + 1));
    }
    missed
}

#[test]
#[ignore = "gate measurement of P5b item 3, a minute in release (#736)"]
fn the_economy_answers_a_payment_as_its_own_households_do() {
    let set: Vec<Reference> = references(LITERATURE.wstar).unwrap();
    let years: Vec<Vec<f64>> = (set.iter())
        .map(|r| {
            let quarters = r.after_a_transfer().unwrap();
            quarters.chunks(4).map(|q| q.iter().sum()).collect()
        })
        .collect();
    for (r, y) in set.iter().zip(&years) {
        println!(
            "reference {:?}, kinds {:.3?}, spends {:.2?} of a windfall and {:.2?} of a lasting rise: {:.2?}",
            r.risk,
            r.kinds,
            r.spent,
            r.spent_of_a_rise(),
            &y[..5]
        );
    }
    for other in [Prices::Gate, Prices::Rule, Prices::Free] {
        println!("{other:?}: {:?}", missed(other, &years));
    }
    let clearing = missed(Prices::Clearing, &years);
    assert!(clearing.is_empty(), "{clearing:?}");
}

/// RFC 0640 D5: what households spend of a lasting rise of their income within the year is what was found in the United States,
/// within two standard errors, whether they foresee it or learn it.
#[test]
fn households_spend_of_a_lasting_rise_what_the_survey_found() {
    let [found, error] = LASTING;
    for foresight in [false, true] {
        let spent = spent_of_a_lasting_rise(foresight);
        assert!((spent - found).abs() < 2.0 * error, "{foresight}: {spent}");
    }
}

/// RFC 0641: money that stays raises the world's prices by about as much as the money of all rises, at no time in ten years by
/// more than twice that. A seller that asked the cost of a full plant for one order too many took them to five times it.
#[test]
fn a_payment_to_all_moves_prices_no_more_than_twice_the_money() {
    let path = |share: f64| {
        let mut sim = Sim::new(world(Prices::Gate), schedule(), SEED);
        sim.run_until(BEFORE as u32)
            .unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world_mut();
        let acc = w.layout().accounts.clone();
        let mut minted = 0.0;
        for (k, &a) in acc.pop.iter().enumerate() {
            let minor = (w.income[k] * share * MINOR_PER_UNIT).round() as i64;
            if minor > 0 {
                w.ledger.transfer(MINT, acc.mint, a, minor);
            }
            minted += to_numeraire(minor);
        }
        let money: f64 = (acc.pop.iter().chain(&acc.enterprise))
            .map(|&a| to_numeraire_wide(w.ledger.money_wide(a)))
            .sum();
        let levels: Vec<f64> = (1..=120)
            .map(|month| {
                sim.run_until((BEFORE + month) as u32)
                    .unwrap_or_else(|v| panic!("{v}"));
                sim.world().world_price_index()
            })
            .collect();
        (minted / (money - minted), levels)
    };
    let ((_, base), (more, with)) = (path(0.0), path(0.1));
    let rise = base.iter().zip(&with).map(|(a, b)| b / a - 1.0);
    let most = rise.fold(0.0, f64::max);
    assert!(more > 0.005 && most > 0.5 * more, "{more} {most}");
    assert!(most < 2.0 * more, "prices {most}, money {more}");
}

/// RFC 0641: at rest no seller's price is below the cost of what is ordered, so a settled world stays where it is with the section on.
#[test]
fn a_world_at_rest_does_not_move() {
    let mut w = world(Prices::Free);
    switch(&mut w, "section.consumption", 0.0).unwrap();
    switch(&mut w, "section.full_cost", 1.0).unwrap();
    let start = w.markets.price.clone();
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(60).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world();
    let far = (start.iter().zip(&w.markets.price))
        .zip(&w.markets.active)
        .filter(|(_, on)| **on)
        .fold(0.0f64, |m, ((a, b), _)| m.max((b / a - 1.0).abs()));
    assert!(far < 1e-9, "{far}");
    // an enterprise that employs more than normal sells above the full cost, where the asked cost stops
    let over: Vec<f64> = (ceteris_econ::full_cost::unit_costs(w).into_iter())
        .map(|(x, cost)| cost / w.markets.price[x] - 1.0)
        .collect();
    assert!(over.iter().all(|&d| d < 1e-6), "{over:?}");
    assert!(over.iter().any(|&d| d > -1e-6), "{over:?}");
}

/// RFC 0640 D5: with prices that clear every market the world passes on what its households spend. Its extra income after a
/// payment to all is what their rule gives alone, within the tolerance of D2.
#[test]
fn with_clearing_prices_the_world_adds_up_its_households() {
    let base = run(Prices::Clearing, 0.0, &Expected::Past);
    let with = run(Prices::Clearing, SHARE, &Expected::Past);
    let world = by_year(&extra(&base, &with, SHARE * base.income[0]));
    let alone = households_alone(false);
    for n in YEARS {
        let [w, a] = [&world, &alone].map(|y| y[..n].iter().sum::<f64>());
        assert!((w / a - 1.0).abs() < WIDER, "{n} years: {w} for {a}");
    }
}
