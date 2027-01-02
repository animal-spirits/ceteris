use super::*;
use crate::fixture::small_world;
use crate::inputs::MarketElasticity;
use ceteris_core::snapshot::{canonical, decode_canonical_with};
#[allow(unused_imports)]
use ceteris_trade::goods::p2::{N as N_GOODS, TRADED as N_TRADED};

/// Trade SPEC, Invariants, Dispatch mass: the x10 stop (block pack, tick 55, cell 33982)
/// differs by 1.3e-9 of its sales, far beyond 1e-12 and the 2^-1022 floor, and passes with
/// the rounding the kernel carries for it (here twice the gap); without it, it still fails,
/// as does a real mismatch of 1e-6 at normal flows.
#[test]
fn dispatch_tolerance_covers_the_carried_rounding() {
    let (sent, sold): (f64, f64) = (1.4717616895918719e-297, 1.4717616915516175e-297);
    let gap = (sent - sold).abs();
    assert!(gap > DISPATCH_TOLERANCE * sold + f64::MIN_POSITIVE);
    assert!(gap <= dispatch_tolerance(sent, sold, 2.0 * gap));
    assert!(gap > dispatch_tolerance(sent, sold, 0.0));
    let (sent, sold): (f64, f64) = (1.0, 1.000001);
    assert!((sent - sold).abs() > dispatch_tolerance(sent, sold, 0.0));
    assert!((sent - sold).abs() > dispatch_tolerance(sent, sold, 1e-300));
}

/// Owner decision, 2026-10-25: ICIO coefficients are cost shares at base delivered prices.
/// The base prices are the world's buyer prices at tick 0, and at them every input's cost
/// share is the ICIO share, so a_VA = 1 - sum_k a_kg.
#[test]
fn coefficients_are_cost_shares_at_base_prices() {
    let inp = small_world();
    let w = EconWorld::new(
        Arc::new(inp.clone()),
        EconParams::default(),
        TradeParams::default(),
    );
    // Gamma P_d reproduces 1 / alpha_d to two roundings, within about f64::EPSILON
    // relative; twice that allowed (ADR 0200, As built)
    let base = inp.provinces.base_price.as_flat();
    for (cell, (&q, &b)) in w.price_index.iter().zip(base).enumerate() {
        assert!(
            q == b || (q - b).abs() <= 2.0 * f64::EPSILON * b,
            "cell {cell}: {q} vs {b}"
        );
    }
    assert!(
        inp.provinces
            .base_price
            .iter()
            .any(|q| q.iter().any(|&x| x > 1.0))
    );
    for e in 0..inp.n_enterprises() {
        let i = inp.enterprises.province[e] as usize;
        let (a, coef) = (inp.country_column(e), &inp.enterprises.coef[e]);
        for k in 0..N_GOODS {
            let share = coef[k] * inp.provinces.base_price[i][k];
            assert!(
                (share - a[k]).abs() <= 1e-15 * a[k],
                "enterprise {e} input {k}"
            );
        }
        let c = inp.country_of(i);
        let g = usize::from(inp.enterprises.good[e]);
        assert!((w.layout().a_va[e] - inp.a_va(c, g)).abs() <= 1e-15);
    }
}

#[test]
fn country_without_people_spends_nothing() {
    let mut inp = small_world();
    let params = EconParams::default();
    let base = base_spend(&inp, &params);
    let c = &mut inp.countries;
    c.s_l.push(c.s_l[0]);
    let (omega, io) = (c.omega[0].to_vec(), c.io[0].to_vec());
    c.omega.push(&omega);
    c.io.push(&io);
    c.unemployment.push(c.unemployment[0]);
    c.gini.push(c.gini[0]);
    let with_empty = base_spend(&inp, &params);
    assert_eq!(with_empty[..base.len()], base[..]);
    assert_eq!(with_empty[base.len()], 0.0);
}

fn world() -> EconWorld {
    EconWorld::new(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    )
}

fn money_sum(w: &EconWorld) -> i128 {
    let n = w.layout.accounts.mint.0 as usize + 1;
    (0..n as u32)
        .map(|a| w.ledger.money_wide(AccountId(a)))
        .sum()
}

#[test]
fn fixture_world_opens_balanced_ledger() {
    let mut w = world();
    assert_eq!(money_sum(&w), 0);
    w.ledger.check(0).unwrap();
    let n = w.layout.accounts.mint.0 + 1;
    for a in 0..n {
        for g in 0..N_GOODS {
            assert!(w.ledger.goods(AccountId(a), g) >= 0.0);
        }
    }
    w.end_tick(0).unwrap();
    w.begin_tick();
    w.end_tick(0).unwrap();
}

#[test]
fn world_accounts_follow_the_layout() {
    let w = world();
    let acc = &w.layout.accounts;
    let inp = small_world();
    assert_eq!(acc.pop.len(), inp.n_pops());
    assert_eq!(acc.enterprise.len(), inp.n_enterprises());
    assert_eq!(acc.market.len(), 25);
    assert_eq!(acc.gateway.len(), 7);
    assert_eq!(acc.transit.len(), N_TRADED);
    assert_eq!(acc.rebate.len(), 4);
    assert_eq!(acc.dividend.len(), 4);
    let mut all: Vec<u32> = acc
        .pop
        .iter()
        .chain(&acc.enterprise)
        .chain(&acc.market)
        .chain(&acc.gateway)
        .chain(&acc.transit)
        .chain(&acc.rebate)
        .chain(&acc.dividend)
        .map(|a| a.0)
        .collect();
    all.push(acc.mint.0);
    all.extend(acc.government.iter().map(|a| a.0));
    assert_eq!(all, (0..all.len() as u32).collect::<Vec<_>>());
}

#[test]
fn world_starts_in_the_data_state() {
    let w = world();
    let inp = small_world();
    assert!(w.markets.price.iter().all(|&p| p == 1.0));
    assert_eq!(w.wage, inp.provinces.w0);
    assert_eq!(w.employment, inp.enterprises.l0);
    for k in 0..inp.n_pops() {
        let u = inp.countries.unemployment[inp.country_of(inp.pops.province[k] as usize)];
        assert_eq!(w.employed[k], (1.0 - u) * inp.pops.labour_force[k]);
    }
    // input stocks at the order-up-to level: (1 + COVER + L_k) coef_k A VA0 / a_VA, L_k
    // the lead at load, 0 for local goods; nothing in flight
    for e in 0..inp.n_enterprises() {
        let i = inp.enterprises.province[e] as usize;
        let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / w.layout.a_va[e];
        for k in 0..N_GOODS {
            let lead = w.scratch.lead[i * N_GOODS + k];
            assert!(lead >= 0.0 && (k < N_TRADED || lead == 0.0));
            let want = (1.0 + crate::systems::COVER + lead) * inp.coef(e, k) * y0;
            let held = w.ledger.goods(w.layout.accounts.enterprise[e], k);
            assert!((held - want).abs() <= 1e-12 * y0);
        }
    }
    assert!(w.pipeline.in_flight_all().iter().all(|&u| u == 0.0));
    // origin inventories at coverage times own base output; local goods and cells
    // without a market hold none
    for i in 0..25 {
        for g in 0..N_GOODS {
            let traded = g < N_TRADED;
            let cell = i * N_GOODS + g;
            let held = w.ledger.goods(w.layout.accounts.market[i], g);
            assert_eq!(held, w.markets.inventory[cell]);
            assert_eq!(held > 0.0, traded && w.markets.active[cell], "cell {cell}");
        }
    }
    for e in 0..inp.n_enterprises() {
        let (i, g) = (
            inp.enterprises.province[e] as usize,
            usize::from(inp.enterprises.good[e]),
        );
        if g < N_TRADED {
            let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / w.layout.a_va[e];
            let held = w.markets.inventory[i * N_GOODS + g];
            let want = w.trade.coverage[g] * y0;
            assert!(
                (held - want).abs() <= 1e-12 * want,
                "{i} {g}: {held} {want}"
            );
        }
    }
    // nothing in flight; the price index starts at the data state's prices
    assert!((0..N_GOODS).all(|g| w.pipeline.in_flight(g) == 0.0));
    for i in 0..25 {
        for g in 0..N_GOODS {
            let traded = g < N_TRADED;
            let p = w.price_index[i * N_GOODS + g];
            if traded {
                // Gamma P_d at prices 1 is 1 / alpha_d there (ADR 0200): a mean of delivered
                // unit costs, each at least the price 1
                assert!(p.is_finite() && p >= 1.0, "{i} {g}: {p}");
            } else {
                assert_eq!(p, 1.0);
            }
        }
    }
}

/// Econ SPEC, Initial state (merchant stocks of the data state): a one-province economy
/// of Pitcairn's scale, the fixture's island at 1e-4 of its population and value added,
/// gets no windfall at tick 1. Its pops may hold at most their money before, one month of
/// its base value added, and the value of its whole stock and a month's output at the
/// step-clipped price. When merchants stocked coverage times the world's orders at prices 1
/// they held about 5,850 times their money.
#[test]
fn a_tiny_economy_has_no_tick_one_windfall() {
    const ISLAND: u32 = 24;
    const SCALE: f64 = 1e-4;
    let mut inp = small_world();
    for k in 0..inp.n_pops() {
        if inp.pops.province[k] == ISLAND {
            inp.pops.population[k] *= SCALE;
            inp.pops.labour_force[k] *= SCALE;
        }
    }
    inp.provinces.population[ISLAND as usize] *= SCALE;
    for e in 0..inp.n_enterprises() {
        if inp.enterprises.province[e] == ISLAND {
            inp.enterprises.va0[e] *= SCALE;
            inp.enterprises.va_target[e] *= SCALE;
        }
    }
    inp.set_base_point(&EconParams::default().edu_eff);
    let inp = Arc::new(inp);
    let trade = TradeParams::default();
    let c = inp.country_of(ISLAND as usize);
    for params in [EconParams::default(), EconParams::frictionless()] {
        let mut sim = EconWorld::sim(Arc::clone(&inp), params, trade.clone());
        let money = |w: &EconWorld| -> f64 {
            let lay = &w.layout;
            lay.country_pops[c]
                .iter()
                .map(|&k| to_numeraire(w.ledger.money(lay.accounts.pop[k as usize])))
                .sum()
        };
        let before = money(sim.world());
        let lay = Arc::clone(&sim.world().layout);
        let (mut va, mut traded) = (0.0, 0.0);
        for e in lay.enterprises(ISLAND as usize) {
            va += inp.enterprises.va0[e];
            if usize::from(inp.enterprises.good[e]) < N_TRADED {
                traded += inp.enterprises.a[e] * inp.enterprises.va0[e] / lay.a_va[e];
            }
        }
        let cover = trade.coverage.iter().copied().fold(0.0, f64::max);
        let clip = trade.c_max;
        let bound = before + va + (1.0 + cover) * libm::exp(clip) * traded;
        sim.step().unwrap();
        let after = money(sim.world());
        assert!(
            after <= bound,
            "island pops hold {after:.4e} after tick 1 against {before:.4e} before, \
             bound {bound:.4e}"
        );
    }
}

/// National ownership: each pop gets its population share of its country's profit pool.
#[test]
fn world_mints_one_month_of_base_dividends() {
    let w = world();
    let inp = small_world();
    let lay = &w.layout;
    for (c, pops) in lay.country_pops.iter().enumerate() {
        let pool: f64 = (0..inp.n_enterprises())
            .filter(|&e| inp.country_of(inp.enterprises.province[e] as usize) == c)
            .map(|e| (1.0 - inp.ent_s_l(e)) * inp.enterprises.va0[e])
            .sum();
        let people: f64 = pops.iter().map(|&k| inp.pops.population[k as usize]).sum();
        for &k in pops {
            let k = k as usize;
            let minted = to_numeraire(w.ledger.money(lay.accounts.pop[k]));
            // the profit pool only: tick 0 wages are paid at E2
            let share = inp.pops.population[k] / people;
            assert!((minted / (share * pool) - 1.0).abs() < 1e-9, "pop {k}");
            assert!((lay.ownership[k] / share - 1.0).abs() < 1e-15);
        }
    }
    assert_eq!(
        w.ledger.money(w.layout.accounts.mint),
        -w.layout
            .accounts
            .pop
            .iter()
            .map(|&a| w.ledger.money(a))
            .sum::<i64>()
    );
}

#[test]
fn world_opens_origin_markets_where_enterprises_produce() {
    let w = world();
    let inp = small_world();
    let mut without_producer = 0;
    for i in 0..25 {
        let goods: Vec<usize> = w
            .layout
            .enterprises(i)
            .map(|e| usize::from(inp.enterprises.good[e]))
            .collect();
        for g in 0..N_TRADED {
            let active = w.markets.active[i * N_GOODS + g];
            assert_eq!(active, goods.contains(&g), "province {i} good {g}");
            without_producer += usize::from(!active);
        }
        for g in [7, 8, 9] {
            assert!(w.markets.active[i * N_GOODS + g]);
        }
    }
    assert!(without_producer > 0);
}

#[test]
fn world_rounds_payments_half_to_even() {
    let half = 2.5 / MINOR_PER_UNIT;
    assert_eq!(half * MINOR_PER_UNIT, 2.5);
    assert_eq!(to_minor(half), 2);
    assert_eq!(to_minor(3.5 / MINOR_PER_UNIT), 4);
    assert_eq!(to_minor(-2.5 / MINOR_PER_UNIT), -2);
    assert_eq!(to_minor(1.2345), 12345);
    assert_eq!(to_numeraire(12345), 1.2345);
}

#[test]
fn a_payment_beyond_the_ledger_or_not_finite_is_an_overflow() {
    for value in [f64::NAN, f64::INFINITY, 1e300] {
        let p = std::panic::catch_unwind(|| to_minor(value)).unwrap_err();
        assert!(
            p.downcast_ref::<ceteris_core::invariant::Overflow>()
                .is_some()
        );
    }
}

#[test]
fn a_non_finite_wage_halts_the_tick_with_an_overflow() {
    let mut w = world();
    w.wage[0] = f64::NAN;
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    let v = sim.step().unwrap_err();
    assert_eq!((v.tick, v.invariant), (0, "overflow"));
}

#[test]
fn restore_rejects_a_financier_balance_a_peg_cannot_move_in_bounded_steps() {
    let nc = world().inputs().n_countries();
    let mut w = world().with_currencies((0..nc as u32).collect());
    let cur = w.currencies.as_ref().unwrap();
    let (mint, fin) = (cur.mint[1], cur.financier[1]);
    for _ in 0..crate::fx::MAX_ABSORB_STEPS {
        w.ledger.transfer(TRADE, mint, fin, i64::MAX);
    }
    round_trip(&w);
    w.ledger.transfer(TRADE, mint, fin, 1);
    let bytes = canonical(12, &w);
    let err = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap_err();
    assert!(err.to_string().contains("financier balance"), "{err}");
}

fn round_trip(w: &EconWorld) -> (Vec<u8>, EconWorld) {
    let bytes = canonical(12, w);
    let (tick, back) = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap();
    assert_eq!(tick, 12);
    (bytes, back)
}

/// The toy population of `w`'s provinces, its carries started as a run starts them.
fn spread_toy(w: &EconWorld) -> (crate::pop::Demography, crate::pop::Cohorts) {
    let np = w.inputs().n_provinces();
    let (d, mut c) = crate::pop::toy(np, w.inputs().n_countries());
    let country: Vec<usize> = (0..np).map(|p| w.inputs().country_of(p)).collect();
    c.spread_carries(&country);
    (d, c)
}

fn population_sim() -> Sim<EconWorld> {
    let w = world();
    let (d, c) = spread_toy(&w);
    Sim::new(
        w.with_population(d, c),
        crate::systems::schedule(),
        crate::systems::SEED,
    )
}

fn education_drivers(s: &Sim<EconWorld>) -> crate::pop::Drivers {
    let (d, _) = s.world().pop.as_ref().unwrap();
    d.education.as_ref().unwrap().drivers.clone()
}

/// #1647: system 220 adds each month's household income to the education drivers and system
/// 223 measures the year on the education tick. Tick 0's measure finds nothing; tick 12's, over
/// ticks 0 to 11 (the run's first year), is each country's reference, so its ratio is 1, and
/// tick 24's leaves the reference as it is. Without the fiscal system no education spending
/// is added and the spending ratio stays 1. The drivers survive a snapshot.
#[test]
fn education_drivers_take_the_first_year_as_reference_and_spending_needs_fiscal() {
    let nc = world().inputs().n_countries();
    let mut sim = population_sim();
    sim.run_until(12).unwrap_or_else(|v| panic!("{v}"));
    let year = education_drivers(&sim);
    assert_eq!(
        year.income_ref,
        vec![0.0; nc],
        "no year measured before tick 12"
    );
    assert!(year.persons.iter().all(|&x| x > 0.0));
    sim.run_until(13).unwrap_or_else(|v| panic!("{v}"));
    let first = education_drivers(&sim);
    assert!(first.income_ref.iter().all(|&r| r > 0.0), "{first:?}");
    assert_eq!(first.income_ratio, vec![1.0; nc]);
    sim.run_until(25).unwrap_or_else(|v| panic!("{v}"));
    let second = education_drivers(&sim);
    assert_eq!(
        second.income_ref, first.income_ref,
        "the reference is set once"
    );
    assert!(
        second
            .income_ratio
            .iter()
            .all(|r| r.is_finite() && *r > 0.0)
    );
    assert_eq!(second.spend_ratio, vec![1.0; nc]);
    assert_eq!(second.spend_ref, vec![0.0; nc]);
    assert_eq!(second.students, vec![0.0; nc]);
    let (_, back) = round_trip(sim.world());
    assert_eq!(
        back.pop.as_ref().unwrap().0,
        sim.world().pop.as_ref().unwrap().0
    );
}

/// A restore takes education drivers that are empty (nothing added yet) or have one entry per
/// country, and refuses any other length: in a world of more than one country, one-entry
/// columns would index past their end at the next population step (PR #1652 review).
#[test]
fn a_restore_refuses_education_drivers_not_sized_to_the_countries() {
    let w = world();
    let (np, nc) = (w.inputs().n_provinces(), w.inputs().n_countries());
    assert!(nc > 1, "the check needs more than one country");
    let (d, c) = crate::pop::toy(np, nc);
    let w = w.with_population(d, c);
    let with = |drivers: crate::pop::Drivers| {
        let mut w = w.clone();
        let (d, _) = w.pop.as_mut().unwrap();
        d.education.as_mut().unwrap().drivers = drivers;
        w
    };
    round_trip(&with(crate::pop::Drivers::default()));
    let mut sized = crate::pop::Drivers::default();
    sized.add_income(&vec![1.0; nc], &vec![2.0; nc]);
    let (_, back) = round_trip(&with(sized.clone()));
    assert_eq!(
        back.pop
            .as_ref()
            .unwrap()
            .0
            .education
            .as_ref()
            .unwrap()
            .drivers,
        sized
    );
    let one = with(crate::pop::Drivers::at(1.0, 1.0));
    let bytes = canonical(12, &one);
    let err = decode_canonical_with(&bytes, |d| one.restore(d)).unwrap_err();
    assert!(err.to_string().contains("education drivers"), "{err}");
}

/// #1653, RFC 0547, RFC 0556: a restore refuses mortality rows, standards and rate factors,
/// exit rates or progression rows that are not one per country of the world, naming them;
/// system 220 or 223 would index past their end or read another country's.
#[test]
fn a_restore_refuses_population_rows_not_sized_to_the_countries() {
    let w = world();
    let (np, nc) = (w.inputs().n_provinces(), w.inputs().n_countries());
    assert!(nc > 1, "the check needs more than one country");
    let (d, c) = crate::pop::toy(np, nc);
    let w = w.with_population(d, c);
    round_trip(&w);
    let mut short = w.clone();
    let (d, _) = short.pop.as_mut().unwrap();
    let b = d.mortality.as_mut().unwrap();
    b.country.pop();
    b.std_l.pop();
    b.factor.pop();
    let bytes = canonical(12, &short);
    let err = decode_canonical_with(&bytes, |d| short.restore(d)).unwrap_err();
    assert!(err.to_string().contains("mortality countries"), "{err}");
    let mut short = w.clone();
    let (d, _) = short.pop.as_mut().unwrap();
    d.ageing.as_mut().unwrap().exit.pop();
    let bytes = canonical(12, &short);
    let err = decode_canonical_with(&bytes, |d| short.restore(d)).unwrap_err();
    assert!(err.to_string().contains("ageing countries"), "{err}");
    let mut short = w;
    let (d, _) = short.pop.as_mut().unwrap();
    d.education.as_mut().unwrap().rate.pop();
    let bytes = canonical(12, &short);
    let err = decode_canonical_with(&bytes, |d| short.restore(d)).unwrap_err();
    assert!(err.to_string().contains("progression countries"), "{err}");
}

/// #1647: with the fiscal system on, system 232 adds each month's education spending (the
/// education share of revenue) and the persons in bands 10-14 to 30-34, and system 223
/// measures spending per student against the first year's.
#[test]
fn education_drivers_measure_spending_per_student_with_fiscal_on() {
    let w = world();
    let (np, nc) = (w.inputs().n_provinces(), w.inputs().n_countries());
    let (d, c) = crate::pop::toy(np, nc);
    let mut sim = Sim::new(
        w.with_population(d, c).with_fiscal(government(nc)),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    sim.run_until(12).unwrap_or_else(|v| panic!("{v}"));
    let year = education_drivers(&sim);
    assert!(year.spend.iter().any(|&x| x > 0.0), "{year:?}");
    assert!(year.students.iter().all(|&x| x > 0.0));
    sim.run_until(25).unwrap_or_else(|v| panic!("{v}"));
    let second = education_drivers(&sim);
    assert!(second.spend_ref.iter().any(|&r| r > 0.0), "{second:?}");
    assert!(
        second
            .spend_ratio
            .iter()
            .all(|r| r.is_finite() && *r >= 0.0)
    );
    assert!(
        (0..nc).any(|c| second.spend_ref[c] > 0.0 && second.spend_ratio[c] != 1.0),
        "a second year measured against the first: {second:?}"
    );
}

#[test]
fn population_runs_conserved_and_changes_the_hash() {
    let mut on = population_sim();
    let before = on.world().pop.as_ref().unwrap().1.total();
    on.run_until(25).unwrap_or_else(|v| panic!("{v}"));
    let after = on.world().pop.as_ref().unwrap().1.total();
    assert_ne!(before, after);
    let mut off = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
    off.run_until(25).unwrap_or_else(|v| panic!("{v}"));
    assert_ne!(on.state_hash(), off.state_hash());
    let mut again = population_sim();
    again.run_until(25).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(on.state_hash(), again.state_hash());
}

#[test]
fn population_off_adds_nothing_to_the_snapshot() {
    let off = world();
    let on = population_sim();
    assert!(canonical(0, on.world()).len() > canonical(0, &off).len());
}

/// The workforce follows the cohorts (RFC 0583, #1293): the first month has the pack's people, bit
/// for bit, and later ones the pack's participation on the persons then of working age, which
/// moves the economy. The numbers survive a snapshot.
#[test]
fn the_workforce_follows_the_cohorts() {
    let mut a = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
    let mut b = population_sim();
    let workers = |s: &Sim<EconWorld>, i: usize| {
        let (_, cohorts) = s.world().pop.as_ref().unwrap();
        cohorts.in_bands(i, crate::pop::WORKING_BANDS) as f64
    };
    let start: Vec<f64> = (0..world().inputs().n_provinces())
        .map(|i| workers(&b, i))
        .collect();
    a.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    b.run_until(1).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(a.world().people.labour_force, b.world().people.labour_force);
    assert_eq!(a.world().income, b.world().income);
    b.run_until(30).unwrap_or_else(|v| panic!("{v}"));
    let before: Vec<f64> = (0..start.len()).map(|i| workers(&b, i)).collect();
    a.run_until(31).unwrap_or_else(|v| panic!("{v}"));
    b.run_until(31).unwrap_or_else(|v| panic!("{v}"));
    let w = b.world();
    for i in 0..start.len() {
        let lf = |p: &crate::people::People| p.labour_force[w.layout.pops(i)].iter().sum::<f64>();
        let ratio = lf(&w.people) / lf(&a.world().people);
        // the toy's levels do not change alike, so the ratio is near the persons', not at it
        assert!(
            (ratio / (before[i] / start[i]) - 1.0).abs() < 0.05,
            "province {i}: labour force x{ratio}, persons x{}",
            before[i] / start[i]
        );
        assert!(ratio != 1.0);
    }
    assert_ne!(a.world().wage, w.wage);
    let (_, back) = round_trip(w);
    assert_eq!(back.people, w.people);
}

/// A tenth more people in one country, at the same money: more work is done there, more is made,
/// and the wage is lower than without them.
#[test]
fn more_people_make_more_at_a_lower_wage() {
    let run = |more: bool| {
        let w = world();
        let (_, c) = crate::pop::toy(w.inputs().n_provinces(), w.inputs().n_countries());
        let mut w = w.with_population(crate::pop::Demography::default(), c);
        if more {
            let own: Vec<bool> = (0..w.inputs.n_provinces())
                .map(|i| w.inputs.country_of(i) == 0)
                .collect();
            let (_, c) = w.pop.as_mut().unwrap();
            let n = c.counts().iter().enumerate().map(|(j, &n)| {
                let grown = own[j / crate::pop::CELLS];
                if grown { n + n / 10 } else { n }
            });
            let n = n.collect();
            c.replace_counts(n);
        }
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        let (output, potential) = crate::systems::output_and_potential(w);
        let own = (0..w.inputs.n_provinces()).filter(|&i| w.inputs.country_of(i) == 0);
        let (mut bill, mut work) = (0.0, 0.0);
        for i in own {
            let l = w.employment[w.layout.enterprises(i)].iter().sum::<f64>();
            bill += w.wage[i] * l;
            work += l;
        }
        [output[0], work, bill / work, potential[0]]
    };
    let (few, many) = (run(false), run(true));
    let change = [0, 1, 2, 3].map(|k| 100.0 * (many[k] / few[k] - 1.0));
    eprintln!("output, work, wage and potential with a tenth more people: {change:?}%");
    assert!(change[0] > 0.0 && change[1] > change[0] && change[2] < 0.0);
    // what a tenth more labour can make: more than now, and less than a tenth
    assert!(change[3] > change[0] && change[3] < 10.0);
}

#[test]
fn population_state_round_trips() {
    let mut sim = population_sim();
    sim.run_until(13).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world();
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.pop, w.pop);
    assert_eq!(back.people, w.people);
}

fn disease_sim(incidence: f64) -> Sim<EconWorld> {
    use crate::disease::{N_DISEASE, tests::params};
    let mut sim = population_sim();
    let np = sim.world().inputs().n_provinces();
    let mut par = params();
    par.iter_mut().for_each(|k| k.incidence = incidence);
    let mut dis = Disease::zero(np, par);
    dis.prevalence.fill(0.02);
    let w = std::mem::replace(sim.world_mut(), world());
    *sim.world_mut() = EconWorld {
        disease: Some((dis, vec![[0.3; N_DISEASE]; np])),
        ..w
    };
    sim
}

/// With disease off the population run is unchanged; on, prevalence kills beyond the cause
/// group path, conservation holds and the section survives a snapshot.
#[test]
fn disease_off_equals_status_quo_and_on_adds_deaths() {
    let mut off = population_sim();
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let mut on = disease_sim(0.002);
    on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let total = |s: &Sim<EconWorld>| s.world().pop.as_ref().unwrap().1.total();
    assert!(total(&on) < total(&off));
    let (dis, _) = on.world().disease.as_ref().unwrap();
    assert!(dis.prevalence.iter().any(|&x| x != 0.02));
    let (bytes, back) = round_trip(on.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.disease, on.world().disease);

    let mut none = disease_sim(0.002);
    none.world_mut().disease = None;
    none.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(none.state_hash(), off.state_hash());
}

fn migration_sim(cap: u64) -> Sim<EconWorld> {
    let w = world();
    let (np, nc) = (w.inputs().n_provinces(), w.inputs().n_countries());
    let (d, c) = spread_toy(&w);
    let cost: Vec<f64> = (0..np * np)
        .map(|k| if k / np == k % np { 0.0 } else { 0.5 })
        .collect();
    let choice = crate::migration::ChoiceSet::dense(&cost, np);
    let mut m = Migration::new(choice, nc, 0.95, 0.7, 0.02);
    m.spread_carries(&c);
    m.chi = 1.0;
    m.z = 0.3;
    m.accounts.iter_mut().for_each(|a| a.cap = cap);
    Sim::new(
        w.with_population(d, c).with_migration(m),
        crate::systems::schedule(),
        crate::systems::SEED,
    )
}

/// Migration compares wages in the numeraire (ADR 0714, #1358): a currency at rate 2 whose
/// wages are halved moves the same persons as the same world at unit rates.
#[test]
fn migration_compares_wages_in_the_numeraire() {
    let unit = {
        let mut sim = migration_sim(50);
        let w = std::mem::replace(sim.world_mut(), world());
        w.with_currencies(vec![0, 1, 2, 3])
    };
    let mut apart = unit.clone();
    for i in 0..apart.inputs().n_provinces() {
        if apart.inputs().country_of(i) == 1 {
            apart.wage[i] *= 0.5;
        }
    }
    let cur = apart.currencies.as_mut().unwrap();
    cur.e[cur.of_country[1] as usize] = 2.0;
    let mut unit = unit;
    let before = unit.pop.as_ref().unwrap().1.clone();
    let draws = |o: usize| {
        crate::systems::SEED.stream(
            0,
            ceteris_core::schedule::SystemId(227),
            crate::migration::KIND,
            ceteris_core::entity::EntityId(o as u32),
        )
    };
    crate::systems::migration(&mut unit, 0, draws);
    assert_ne!(unit.pop.as_ref().unwrap().1, before);
    crate::systems::migration(&mut apart, 0, draws);
    assert_eq!(apart.pop.as_ref().unwrap().1, unit.pop.as_ref().unwrap().1);
    assert_eq!(apart.migration, unit.migration);
}

/// Migration moves persons between provinces only: with no births or deaths the total is
/// fixed, the cells change, and the end-of-tick conservation check stays green.
#[test]
fn migration_conserves_persons_and_moves_cells() {
    for cap in [u64::MAX, 50] {
        let mut sim = migration_sim(cap);
        sim.world_mut().pop.as_mut().unwrap().0 = Default::default();
        let before = sim.world().pop.as_ref().unwrap().1.clone();
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let after = &sim.world().pop.as_ref().unwrap().1;
        assert_eq!(before.total(), after.total());
        assert_ne!(&before, after);
    }
}

#[test]
fn migration_is_deterministic_and_round_trips() {
    let (mut a, mut b) = (migration_sim(50), migration_sim(50));
    a.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    b.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(a.state_hash(), b.state_hash());
    let (bytes, back) = round_trip(a.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.migration, a.world().migration);
    assert!(back.migration.unwrap().diaspora.iter().sum::<u64>() > 0);
}

/// Migration (227) reads the wage E1 set (coupling register row 14): with the wage channel
/// held at a recorded path, doubling province 0's wage on that path draws persons into it.
#[test]
fn a_higher_wage_draws_migrants() {
    use crate::channels::Channel;
    let sim = || {
        let mut s = migration_sim(u64::MAX);
        s.world_mut().pop.as_mut().unwrap().0 = Default::default();
        s
    };
    let mut base = sim();
    base.world_mut().scratch.channels.record_from(0);
    base.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let path = base.world_mut().scratch.channels.take_record().unwrap();
    let totals = |raise: f64| {
        let mut path = path.clone();
        path.wage.iter_mut().for_each(|row| row[0] *= raise);
        let mut s = sim();
        s.world_mut()
            .scratch
            .channels
            .shut(Arc::new(path), &[Channel::Wages]);
        s.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        s.world().pop.as_ref().unwrap().1.province_totals()
    };
    let (held, raised) = (totals(1.0), totals(2.0));
    assert_eq!(held.iter().sum::<u64>(), raised.iter().sum::<u64>());
    assert!(raised[0] > held[0], "{} not above {}", raised[0], held[0]);
}

fn settlement_sim() -> Sim<EconWorld> {
    use crate::settlement::{N_CLASS, Settlement};
    let mut sim = migration_sim(50);
    let (np, cells) = (sim.world().inputs().n_provinces(), crate::pop::CELLS);
    let counts = sim.world().pop.as_ref().unwrap().1.counts().to_vec();
    let persons = (0..np)
        .flat_map(|p| {
            let t: u64 = counts[p * cells..(p + 1) * cells].iter().sum();
            [t / 2, t / 4, t - t / 2 - t / 4]
        })
        .collect();
    let mut st = Settlement::new(persons, vec![1e6; np * N_CLASS]);
    st.income = vec![2_000.0; sim.world().inputs().n_countries()];
    st.enabled = true;
    st.mu_move = 0.05;
    st.agglomeration = [0.0, 0.05, 0.1];
    st.cost = vec![0.1; np];
    sim.world_mut().settlement = Some(st);
    sim
}

/// RFCs 0562 and 0563 (ADRs 0930, 0933, 0938): with deaths, births, ageing, migration and
/// settlement on, a binding cap and irregular migration, the state hash and every snapshot hash are bit-identical across runs and at 1, 3
/// and all threads, and the carries are state: the run moved them.
#[test]
fn migration_hashes_agree_at_one_three_and_all_threads() {
    let run = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let mut sim = settlement_sim();
            sim.run_until(26).unwrap_or_else(|v| panic!("{v}"));
            let (_, cohorts) = sim.world().pop.as_ref().unwrap();
            let moved = |v: &&[f64]| v.iter().any(|&k| k != 0.0);
            assert!(cohorts.carries().iter().all(moved));
            let m = sim.world().migration.as_ref().unwrap();
            assert!(m.departure.iter().any(|&k| k != 0.0));
            assert!(m.irregular.iter().any(|&k| k != 0.0));
            assert!(m.accounts.iter().all(|a| a.used <= a.cap));
            assert!(m.accounts.iter().any(|a| a.used > 0));
            (sim.state_hash(), sim.snapshot_hashes())
        })
    };
    let all = std::thread::available_parallelism().map_or(4, |n| n.get());
    let one = run(1);
    assert_eq!(one.1.len(), 26 / 12 + 1);
    assert_eq!(one, run(1));
    assert_eq!(one, run(3));
    assert_eq!(one, run(all));
}

/// With settlement off (`None`) the migration run is unchanged; on, classes follow the
/// cohort totals per province, move persons, and the section survives a snapshot.
#[test]
fn settlement_off_equals_status_quo_and_on_moves_classes_within_provinces() {
    let mut off = migration_sim(50);
    let mut none = settlement_sim();
    none.world_mut().settlement = None;
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    none.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(off.state_hash(), none.state_hash());

    let mut on = settlement_sim();
    let before = on.world().settlement.clone().unwrap();
    on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let w = on.world();
    let st = w.settlement.as_ref().unwrap();
    let cohorts = &w.pop.as_ref().unwrap().1;
    assert_ne!(st.persons, before.persons);
    for p in 0..st.n_provinces() {
        let class: u64 = st.persons[p * 3..p * 3 + 3].iter().sum();
        let cell: u64 = cohorts.counts()[p * crate::pop::CELLS..(p + 1) * crate::pop::CELLS]
            .iter()
            .sum();
        assert_eq!(class, cell);
    }
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.settlement.as_ref(), Some(st));
}

/// Settlement (229) reads the economy through income (coupling register row 16): with the
/// wage channel held at a recorded path, doubling every wage of country 0 after the first tick
/// raises its real wage index, lowers the class premium and leaves fewer of its persons in
/// cities.
#[test]
fn a_higher_real_wage_lowers_the_city_share() {
    use crate::channels::Channel;
    let mut base = settlement_sim();
    base.world_mut().scratch.channels.record_from(0);
    base.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let path = base.world_mut().scratch.channels.take_record().unwrap();
    let inputs = base.world().inputs().clone();
    let mine: Vec<usize> = (0..inputs.n_provinces())
        .filter(|&p| inputs.country_of(p) == 0)
        .collect();
    let city_share = |raise: f64| {
        let mut path = path.clone();
        path.wage.iter_mut().skip(1).for_each(|row| {
            mine.iter().for_each(|&p| row[p] *= raise);
        });
        let mut s = settlement_sim();
        s.world_mut()
            .scratch
            .channels
            .shut(Arc::new(path), &[Channel::Wages]);
        s.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let st = s.world().settlement.as_ref().unwrap();
        let (city, all) = mine.iter().fold((0u64, 0u64), |(c, a), &p| {
            let cell = &st.persons[p * 3..p * 3 + 3];
            (c + cell[2], a + cell.iter().sum::<u64>())
        });
        city as f64 / all as f64
    };
    let (held, raised) = (city_share(1.0), city_share(2.0));
    assert!(raised < held, "{raised} not below {held}");
}

/// The class premia survive a province wage under the utility floor: the floor applies to the
/// province wage, so scaling every wage down by 1e-30 moves the same persons.
#[test]
fn a_province_wage_under_the_floor_keeps_the_class_premia() {
    let step = |scale: f64| {
        let mut s = settlement_sim();
        let w = s.world_mut();
        w.wage.iter_mut().for_each(|x| *x *= scale);
        crate::systems::settlement(w);
        w.settlement.clone().unwrap().persons
    };
    assert_eq!(step(1e-30), step(1.0));
}

#[test]
fn restore_rejects_a_settlement_that_does_not_fit_the_world() {
    let mut w = settlement_sim().world().clone();
    w.settlement.as_mut().unwrap().income.push(2_000.0);
    let bytes = canonical(12, &w);
    let err = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap_err();
    assert!(err.to_string().contains("settlement countries"), "{err}");
}

fn monetary_sim() -> Sim<EconWorld> {
    use crate::monetary::{Policy, Rule};
    let w = world();
    let rule = Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let nc = w.inputs().n_countries();
    Sim::new(
        w.with_monetary(Policy::floating(nc, rule)),
        crate::systems::schedule(),
        crate::systems::SEED,
    )
}

/// With policy off the run is the status quo; on, with a target of 0, the real economy is untouched, each country
/// gets a rate that moves off its start value, and the section survives a snapshot. A target above 0 is the trend that
/// pay is measured against, so fewer changes of it are cuts (RFC 0703).
#[test]
fn monetary_off_equals_status_quo_and_on_sets_policy_rates() {
    let mut off = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
    let mut on = monetary_sim();
    for bank in &mut on.world_mut().monetary.as_mut().unwrap().banks {
        if let crate::monetary::Regime::Float(rule) = &mut bank.regime {
            rule.pi_star = 0.0;
        }
    }
    let start = on.world().monetary.clone().unwrap().rates;
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let w = on.world();
    assert_eq!(w.wage, off.world().wage);
    assert_eq!(w.employment, off.world().employment);
    let m = w.monetary.as_ref().unwrap();
    assert_ne!(m.rates, start);
    assert!(m.rates.iter().all(|r| r.is_finite()));
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.monetary.as_ref(), Some(m));
}

/// The monetary world with the HLW r* filter on, starting from r* = 2%.
fn hlw_world(w: EconWorld) -> EconWorld {
    let estimates = vec![crate::hlw::tests::estimate(0.02); w.inputs().n_countries()];
    let m = w.monetary.clone().unwrap().with_hlw(&estimates);
    w.with_monetary(m)
}

/// With the filter on, r* is re-estimated each year, so the policy rates differ from the
/// fixed-intercept run while the real economy is untouched; replay and snapshot are exact.
#[test]
fn hlw_on_updates_r_star_annually_and_off_changes_nothing() {
    let sim = |hlw: bool| {
        let mut s = monetary_sim();
        if hlw {
            s = Sim::new(
                hlw_world(s.world().clone()),
                crate::systems::schedule(),
                crate::systems::SEED,
            );
        }
        s.run_until(26).unwrap_or_else(|v| panic!("{v}"));
        s
    };
    let (off, on, again) = (sim(false), sim(true), sim(true));
    let (m0, m1) = (
        off.world().monetary.as_ref().unwrap(),
        on.world().monetary.as_ref().unwrap(),
    );
    assert_eq!(on.world().wage, off.world().wage);
    let star = |m: &crate::monetary::Policy| match m.banks[0].regime {
        crate::monetary::Regime::Float(r) => r.r_star,
        _ => unreachable!(),
    };
    assert_eq!(star(m0), 0.02);
    assert_ne!(star(m1), 0.02);
    assert_ne!(m1.rates, m0.rates);
    assert_eq!(on.world().monetary, again.world().monetary);
    let (bytes, back) = round_trip(on.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.monetary.as_ref(), Some(m1));
}

fn hazard_sim(scale: f64) -> Sim<EconWorld> {
    Sim::new(
        world().with_monetary(hazard_policy(scale)),
        crate::systems::schedule(),
        crate::systems::SEED,
    )
}

/// Floating policy with every bank but the first pegged to it, regime hazards on at `scale`.
fn hazard_policy(scale: f64) -> crate::monetary::Policy {
    use crate::monetary::{Policy, Regime, RegimeHazards, Rule};
    use crate::regime_hazard::TransitionHazards;
    let rule = Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let nc = world().inputs().n_countries();
    let mut policy = Policy::floating(nc, rule);
    for b in policy.banks.iter_mut().skip(1) {
        b.regime = Regime::HardPeg {
            anchor: 0,
            fallback: rule,
        };
    }
    // Only the move to a free float has a large intercept: every peg breaks within a few months.
    let mut beta = [[-20.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 4];
    beta[3][0] = 2.0;
    policy.with_hazards(RegimeHazards {
        model: TransitionHazards { scale, beta },
        anchors: vec![0; nc],
    })
}

/// With the regime hazards on, an ensemble member's seed picks the switches: two members
/// break the pegs in different months, and one member twice gives the same state, bit for
/// bit (RFC 0517).
#[test]
fn a_member_seed_picks_the_regime_switches() {
    let inputs = Arc::new(small_world());
    let base = (EconParams::default(), TradeParams::default());
    let run = |seed| {
        let mut s = crate::ensemble::member_sim(&inputs, &base, &[], seed).unwrap();
        let w = s.world().clone().with_monetary(hazard_policy(0.05));
        *s.world_mut() = w;
        s.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let breaks = s.world().monetary.as_ref().unwrap().peg_break_month.clone();
        (breaks, s.state_hash())
    };
    let (a, ha) = run(7);
    let (again, h_again) = run(7);
    let (b, hb) = run(8);
    assert_eq!((&a, ha), (&again, h_again));
    assert_ne!(a, b);
    assert_ne!(ha, hb);
}

/// Hazards at zero keep every peg; switched on, pegs break to floats, the break is recorded,
/// the real economy is untouched, and the section survives a snapshot.
#[test]
fn regime_hazards_off_keep_pegs_and_on_break_them() {
    use crate::monetary::Regime;
    let mut off = hazard_sim(0.0);
    let mut on = hazard_sim(1.0);
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let pegs = |s: &Sim<EconWorld>| {
        s.world().monetary.as_ref().unwrap().banks[1..]
            .iter()
            .filter(|b| matches!(b.regime, Regime::HardPeg { .. }))
            .count()
    };
    assert!(pegs(&off) > 0);
    assert_eq!(pegs(&on), 0);
    let m = on.world().monetary.as_ref().unwrap();
    assert!(m.peg_break_month[1] != u32::MAX);
    assert_eq!(on.world().wage, off.world().wage);
    let w = on.world();
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.monetary, w.monetary);
}

/// With the regime hazards on, system 230 logs each regime switch a bank makes, at its tick
/// with its country and new class, and nothing else; the log survives a snapshot and replays
/// from one (RFC 0509).
#[test]
fn regime_switches_are_logged_one_event_each() {
    use crate::monetary::Regime;
    use crate::regime_hazard::RegimeClass;
    let class = |r: &Regime| match r {
        Regime::HardPeg { .. } => Some(RegimeClass::HardPeg),
        Regime::Float(_) => Some(RegimeClass::FreeFloat),
        Regime::Follower { .. } => None,
    };
    let mut on = hazard_sim(1.0);
    assert!(on.world().logging());
    let mut seen = Vec::new();
    while on.tick() < 14 {
        let before: Vec<_> = on.world().monetary.as_ref().unwrap().banks.clone();
        let t = on.tick();
        on.step().unwrap_or_else(|v| panic!("{v}"));
        let after = &on.world().monetary.as_ref().unwrap().banks;
        for (c, (b, a)) in before.iter().zip(after).enumerate() {
            if class(&b.regime) != class(&a.regime) {
                seen.push((t, c as u32, class(&a.regime).unwrap().index() as f64));
            }
        }
    }
    assert!(!seen.is_empty());
    let events = on.world().events().events();
    let logged: Vec<_> = events
        .iter()
        .map(|e| (e.tick, e.subject.0, e.value))
        .collect();
    assert_eq!(logged, seen);
    assert!(events.iter().all(|e| {
        e.system == ceteris_core::schedule::SystemId(230) && e.kind == crate::events::REGIME_SWITCH
    }));

    let w = on.world();
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.events(), w.events());

    let log = w.events().clone();
    on.seek(12).unwrap();
    on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(on.world().events(), &log);
}

/// With the hazards at zero the log is on and empty, and a snapshot without it is refused;
/// with the hazards off (monetary policy on) or every section off nothing is logged and the
/// snapshot has no log section, so its bytes are those it had before the log (RFC 0509).
#[test]
fn no_hazards_log_no_events() {
    let tag = crate::events::SNAPSHOT_TAG.to_le_bytes();
    let mut zero = hazard_sim(0.0);
    zero.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let w = zero.world();
    assert!(w.logging());
    assert!(w.events().events().is_empty());
    let (bytes, back) = round_trip(w);
    assert_eq!(back.events(), w.events());
    let (rest, section) = bytes.split_at(bytes.len() - 8);
    assert_eq!(section, [tag, [0; 4]].concat());
    let err = decode_canonical_with(rest, |d| w.restore(d)).unwrap_err();
    assert!(err.to_string().contains("no event log"), "{err}");

    let mut plain = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
    for sim in [&mut monetary_sim(), &mut plain] {
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        assert!(!w.logging());
        assert!(w.events().events().is_empty());
        let (bytes, back) = round_trip(w);
        assert_ne!(bytes[bytes.len() - 8..bytes.len() - 4], tag);
        assert!(back.events().events().is_empty());
    }
}

fn government(nc: usize) -> crate::fiscal::Government {
    use crate::fiscal::{
        CORPORATE, EXCISES, Fiscal, Government, Instrument, N_REVENUE, PERSONAL_INCOME, ROYALTIES,
        VAT,
    };
    let mut instruments = [Instrument {
        rate: 0.0,
        base: 0,
        informality: 0.0,
        capacity: 0.0,
    }; N_REVENUE];
    for (i, rate) in [
        (PERSONAL_INCOME, 0.2),
        (VAT, 0.15),
        (CORPORATE, 0.25),
        (EXCISES, 0.03),
        (ROYALTIES, 0.1),
    ] {
        instruments[i] = Instrument {
            rate,
            base: 0,
            informality: 0.2,
            capacity: 0.6,
        };
    }
    let fiscal = Fiscal {
        instruments,
        compliance: 0.9,
        depreciation: 0.001,
        build_rate: 0.5,
    };
    let mut capacity = [0.0; N_REVENUE];
    capacity[VAT] = 0.02;
    let mut g = Government::uniform(
        nc,
        fiscal,
        [0.3, 0.2, 0.2, 0.2, 0.1, 0.05, 0.05, 0.0],
        capacity,
        0.004,
    );
    g.extractive = vec![1, 2];
    g
}

/// Every instrument from its own payer, on the ledger as in the budget (ADRs 0870, 0871 and
/// 0873), with an export tax, a one-off transfer, energy wedges and subsidies in the same ticks.
/// The end of each tick checks every country's postings against its budget; here the payers:
/// trade taxes from the rebate account, which pays pops nothing, royalties from the producers of
/// extractive goods alone, excises from pops, and interest on the debt the tick opened with.
#[test]
fn government_budget_equals_its_ledger_postings_every_tick() {
    use crate::edit::apply_edit;
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    use crate::fiscal::{EXCISES, ROYALTIES, SEIGNIORAGE, TARIFFS};
    let unit = MINOR_PER_UNIT as i128 / 20;
    let w = fiscal_world();
    let nc = w.inputs().n_countries();
    let mut sim = Sim::new(
        w.with_energy_policy(EnergyPolicy {
            goods: [1, 2, 7],
            countries: vec![
                EnergyWedges {
                    wedge: [unit, -unit, unit],
                    ..EnergyWedges::default()
                };
                nc
            ],
        }),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    let mut seen = [0i128; crate::fiscal::N_REVENUE];
    let mut interest = 0;
    for t in 1..=14 {
        if t == 3 {
            apply_edit(sim.world_mut(), &one_off_edit("one_off.0", 0.5)).unwrap();
            apply_edit(sim.world_mut(), &one_off_edit("export_tax.0.1.0", 0.1)).unwrap();
        }
        let debt: Vec<i128> = (sim.world().layout.accounts.government.iter())
            .map(|&a| -sim.world().ledger.money_wide(a))
            .collect();
        sim.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        let (acc, inp) = (&w.layout.accounts, w.inputs());
        let received = |flows: &[Flow], from: &dyn Fn(AccountId) -> bool, to: AccountId| {
            (w.ledger.journal().iter())
                .filter(|x| flows.contains(&x.flow) && from(x.from) && x.to == to)
                .map(|x| i128::from(x.amount))
                .sum::<i128>()
        };
        assert!(w.ledger.journal().iter().all(|x| x.flow != REBATE));
        for (c, b) in w.scratch.fiscal.budgets.iter().enumerate() {
            let (gov, rebate) = (acc.government[c], acc.rebate[c]);
            let paid_out = (w.ledger.journal().iter())
                .filter(|x| x.flow == EXPORT_TAX && x.from == rebate)
                .map(|x| i128::from(x.amount))
                .sum::<i128>();
            let duties = received(&[TARIFF, EXPORT_TAX], &|_| true, rebate) - paid_out;
            assert_eq!(b.revenue[TARIFFS], duties);
            assert_eq!(received(&[TAX], &|a| a == rebate, gov), duties);
            assert_eq!(w.ledger.money_wide(rebate), 0);
            let mines = |a: AccountId| {
                (acc.enterprise.iter().zip(&inp.enterprises.good))
                    .any(|(&e, &g)| e == a && [1, 2].contains(&g))
            };
            let from_mines = received(&[TAX], &mines, gov);
            assert!(from_mines >= b.revenue[ROYALTIES]);
            assert_eq!(b.revenue[SEIGNIORAGE], 0);
            let rate = w.fiscal.as_ref().unwrap().interest_rate[c];
            assert_eq!(b.interest, (debt[c] as f64 * rate).round() as i128);
            interest += b.interest;
            for (s, r) in seen.iter_mut().zip(&b.revenue) {
                *s += r;
            }
        }
    }
    assert!(seen[TARIFFS] > 0 && seen[EXCISES] > 0 && seen[ROYALTIES] > 0);
    assert!(interest > 0);
}

/// With the fiscal system off the government accounts stay at zero; on, each country collects
/// revenue from the tick's bases, runs the 10% deficit its spending shares imply into debt
/// that its ledger account holds as a negative balance (RFC 0454),
/// builds VAT capacity, moves pops' money and so the real economy, and the section survives a
/// snapshot next to the monetary one.
#[test]
fn fiscal_off_equals_status_quo_and_on_books_the_government_account() {
    use crate::fiscal::{CORPORATE, N_REVENUE, PERSONAL_INCOME, VAT};
    let mut off = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
    let w = monetary_sim().world().clone();
    let nc = w.inputs().n_countries();
    let mut on = Sim::new(
        w.with_fiscal(government(nc)),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    // The corporate base is the country's profit pool: its enterprises' payouts and its
    // markets' signed cash flow. The island's market builds stock after the opening price
    // step, so its pool is negative from tick 2 until about tick 13 (longer under the 0.3
    // price clip, RFC 0371), and a check at the last tick alone would test that timing. Each
    // country's bases are checked as seen at some tick of the run.
    let mut seen = vec![[false; N_REVENUE]; on.world().inputs().n_countries()];
    for t in 1..=14 {
        on.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        let g = on.world().fiscal.as_ref().unwrap();
        for (s, f) in seen.iter_mut().zip(&g.fiscal) {
            for (i, x) in f.instruments.iter().enumerate() {
                s[i] |= x.base > 0;
            }
        }
    }
    let w = on.world();
    let quo = off.world();
    for &a in &quo.layout.accounts.government {
        assert_eq!(quo.ledger.money_wide(a), 0);
    }
    let pops = |w: &EconWorld| -> Vec<i64> {
        w.layout
            .accounts
            .pop
            .iter()
            .map(|&a| w.ledger.money(a))
            .collect()
    };
    assert_ne!(pops(w), pops(quo));
    assert_ne!(w.employment, quo.employment);
    let g = w.fiscal.as_ref().unwrap();
    for ((f, &a), s) in g
        .fiscal
        .iter()
        .zip(&w.layout.accounts.government)
        .zip(&seen)
    {
        for i in [PERSONAL_INCOME, VAT, CORPORATE] {
            assert!(s[i], "instrument {i} has no base");
        }
        assert!(f.revenue(PERSONAL_INCOME) > 0);
        assert!(w.ledger.money_wide(a) < 0, "no debt");
        assert!(f.instruments[VAT].capacity > 0.6);
        assert!(f.instruments[PERSONAL_INCOME].capacity < 0.6);
    }
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.fiscal.as_ref(), Some(g));
    assert_eq!(back.monetary, w.monetary);
}

/// The fiscal-only world the energy wedges and state cells switch on from.
fn fiscal_world() -> EconWorld {
    let nc = world().inputs().n_countries();
    monetary_sim().world().clone().with_fiscal(government(nc))
}

/// On top of the fiscal system, an excise books revenue to each government account from the
/// buyers and a subsidy books a cost against the fiscal-only run, households' demand moves
/// with the buyer price, and the section survives a snapshot.
#[test]
fn energy_wedges_book_the_government_account_against_the_fiscal_only_run() {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    let nc = world().inputs().n_countries();
    let run = |wedge: [i128; 3]| {
        let policy = EnergyPolicy {
            goods: [1, 2, 7],
            countries: vec![
                EnergyWedges {
                    wedge,
                    ..EnergyWedges::default()
                };
                nc
            ],
        };
        let mut sim = Sim::new(
            fiscal_world().with_energy_policy(policy),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        sim
    };
    let mut off = Sim::new(
        fiscal_world(),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let unit = MINOR_PER_UNIT as i128 / 20;
    let excise = run([unit, 0, unit]);
    let subsidy = run([-unit, -unit, 0]);
    let gov = |w: &EconWorld| -> Vec<i128> {
        w.layout
            .accounts
            .government
            .iter()
            .map(|&a| w.ledger.money_wide(a))
            .collect()
    };
    let sum = |w: &EconWorld| gov(w).iter().sum::<i128>();
    assert!(sum(excise.world()) > sum(off.world()));
    assert!(sum(subsidy.world()) < sum(off.world()));
    let pops = |w: &EconWorld| -> Vec<i64> {
        w.layout
            .accounts
            .pop
            .iter()
            .map(|&a| w.ledger.money(a))
            .collect()
    };
    assert_ne!(pops(excise.world()), pops(off.world()));
    assert_ne!(
        excise.world().scratch.pop_demand,
        off.world().scratch.pop_demand
    );
    let (bytes, back) = round_trip(excise.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.energy, excise.world().energy);
}

fn one_off_edit(target: &str, value: f64) -> ceteris_run::Edit {
    use ceteris_run::{Edit, EditKind, EditOp, EditSource};
    Edit {
        tick: 0,
        source: EditSource::User,
        god: false,
        kind: EditKind::Policy,
        target: target.into(),
        value,
        op: EditOp::Set,
        query: None,
    }
}

/// The fiscal run with the consumption rule at the literature start until tick `until`,
/// paying `v` per person in country 0 at tick `at` when `v` is some.
fn one_off_sim(v: Option<f64>, at: u32, until: u32) -> Sim<EconWorld> {
    let mut w = fiscal_world();
    crate::sections::switch(&mut w, "section.consumption", 1.0).unwrap();
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    while sim.tick() < until {
        if sim.tick() == at
            && let Some(v) = v
        {
            crate::edit::apply_edit(sim.world_mut(), &one_off_edit("one_off.0", v)).unwrap();
        }
        sim.step().unwrap_or_else(|e| panic!("{e}"));
    }
    sim
}

/// RFC 0481 tests 1 and 2: `one_off.<country>` pays exactly `round_half_even(v x population x
/// MINOR_PER_UNIT)` from the country's government account at the edit's tick, under
/// [`ONE_OFF`] alone and split by population, and the tick's invariants hold; expected income
/// at that tick is the run's without the transfer, bit for bit.
#[test]
fn a_one_off_transfer_pays_by_population_and_leaves_expected_income() {
    let (at, v) = (3, 25.0);
    let without = one_off_sim(None, at, at + 1);
    let with = one_off_sim(Some(v), at, at + 1);
    let w = with.world();
    let (inp, lay) = (w.inputs(), w.layout());
    let pops = &lay.country_pops[0];
    let population = |k: u32| inp.pops.population[k as usize];
    let people: f64 = pops.iter().map(|&k| population(k)).sum();
    let total = (v * people * MINOR_PER_UNIT).round_ties_even() as i64;
    let paid: Vec<&Entry> = (w.ledger.journal().iter())
        .filter(|x| x.flow == ONE_OFF)
        .collect();
    assert_eq!(paid.len(), pops.len());
    assert_eq!(paid.iter().map(|x| x.amount).sum::<i64>(), total);
    for (x, &k) in paid.iter().zip(pops) {
        let to = lay.accounts.pop[k as usize];
        assert_eq!((x.from, x.to), (lay.accounts.government[0], to));
        let share = total as f64 * population(k) / people;
        assert!(
            (x.amount as f64 - share).abs() <= 1.0,
            "pop {k}: {x:?} vs {share}"
        );
    }
    assert!(w.fiscal.as_ref().unwrap().one_off.iter().all(|&x| x == 0));
    let ye = |s: &Sim<EconWorld>| -> Vec<u64> {
        let c = s.world().consumption.as_ref().unwrap();
        c.expected.iter().map(|x| x.to_bits()).collect()
    };
    assert_eq!(ye(&with), ye(&without));
    assert_ne!(with.state_hash(), without.state_hash());
}

/// RFC 0481 test 3: refused without the fiscal system, for a country out of range and for a
/// value that is not finite and positive or whose total does not fit the ledger.
#[test]
fn a_one_off_transfer_needs_the_fiscal_system_and_a_positive_amount() {
    use crate::edit::{EditError, apply_edit};
    assert_eq!(
        apply_edit(&mut world(), &one_off_edit("one_off.0", 1.0)),
        Err(EditError::NeedsSection {
            target: "one_off.0".into(),
            needs: "fiscal policy".into(),
        })
    );
    let mut w = fiscal_world();
    let n = w.inputs().n_countries();
    let past = format!("one_off.{n}");
    for (target, v) in [
        (past.as_str(), 1.0),
        ("one_off.0", 0.0),
        ("one_off.0", -1.0),
        ("one_off.0", f64::NAN),
        ("one_off.0", f64::INFINITY),
        ("one_off.0", 1e300),
    ] {
        assert_eq!(
            apply_edit(&mut w, &one_off_edit(target, v)),
            Err(EditError::OutOfRange(target.into())),
            "{v}"
        );
    }
    assert_eq!(
        apply_edit(&mut w, &one_off_edit("one_off.0.1", 1.0)),
        Err(EditError::UnknownTarget("one_off.0.1".into()))
    );
    assert_eq!(w.fiscal.as_ref().unwrap().one_off, vec![0; n]);
    apply_edit(&mut w, &one_off_edit("one_off.0", 1.0)).unwrap();
    assert!(w.fiscal.as_ref().unwrap().one_off[0] > 0);
}

/// RFC 0481 test 4: a run with a one-off transfer is bit-identical across thread counts, and
/// from a snapshot taken at the end of the transfer's tick.
#[test]
fn a_one_off_transfer_replays_across_threads_and_a_snapshot() {
    let (at, until) = (3, 16);
    let run = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| one_off_sim(Some(25.0), at, until).state_hash())
    };
    assert_eq!(run(1), run(4));
    let mut sim = one_off_sim(Some(25.0), at, at + 1);
    let bytes = canonical(sim.tick(), sim.world());
    let record = |sim: &mut Sim<EconWorld>| {
        let mut out = Vec::new();
        while sim.tick() < until {
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            out.push(sim.state_hash());
        }
        out
    };
    let continuous = record(&mut sim);
    let mut back = one_off_sim(None, at, 0);
    back.load(&bytes).unwrap();
    assert_eq!(record(&mut back), continuous);
}

/// Government and investment shares that leave households no share of final demand are
/// refused at load: with capital on, the consumption rule's spending is grossed up by the
/// investment share kept, which needs a positive household share.
#[test]
#[should_panic(expected = "leave households")]
fn shares_that_leave_households_nothing_are_refused() {
    let mut inp = crate::fixture::invest_world();
    let c = &mut inp.countries;
    let omega = c.omega[0].to_vec();
    for (x, w) in c.inv[0].iter_mut().zip(&omega) {
        *x = 0.9 * w;
    }
    inp.validate();
}

/// The government and investment rows are on the scale of `omega`, so the load check
/// reads them over its total as the layout's split does: the same rows scaled together
/// load as before.
#[test]
fn shares_on_the_scale_of_omega_load() {
    let mut inp = crate::fixture::invest_world();
    let c = &mut inp.countries;
    let scaled = |rows: &Rows<f64>| {
        let mut r = rows.iter().map(<[f64]>::to_vec).collect::<Vec<_>>();
        r[0].iter_mut().for_each(|x| *x *= 10.0);
        Rows::from_rows(rows.width(), r)
    };
    (c.omega, c.gov, c.inv) = (scaled(&c.omega), scaled(&c.gov), scaled(&c.inv));
    inp.validate();
}

/// With the consumption rule on, a pop's energy wedge, excise or subsidy, settles its
/// purchases at the buyer price: it moves the rule's carried balance by what it moves the
/// pop's money, so the next month's receipts leave it out.
#[test]
fn energy_wedges_settle_the_consumption_carried_balance() {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    let nc = world().inputs().n_countries();
    let unit = MINOR_PER_UNIT as i128 / 20;
    let money = |w: &EconWorld| -> Vec<i64> {
        (w.layout.accounts.pop.iter())
            .map(|&a| w.ledger.money(a))
            .collect()
    };
    for sign in [1, -1] {
        let wedge = [sign * unit, sign * 3 * unit, sign * unit];
        let policy = EnergyPolicy {
            goods: [1, 2, 7],
            countries: vec![
                EnergyWedges {
                    wedge,
                    ..EnergyWedges::default()
                };
                nc
            ],
        };
        let mut w = fiscal_world().with_energy_policy(policy);
        crate::sections::switch(&mut w, "section.consumption", 1.0).unwrap();
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world_mut();
        let (paid, carried) = (money(w), w.consumption.as_ref().unwrap().after.clone());
        crate::systems::energy_policy(w);
        let diff =
            |a: &[i64], b: &[i64]| -> Vec<i64> { a.iter().zip(b).map(|(x, y)| x - y).collect() };
        let moved = diff(&money(w), &paid);
        assert!(
            moved.iter().any(|&m| m.signum() == -sign as i64),
            "{moved:?}"
        );
        assert_eq!(
            diff(&w.consumption.as_ref().unwrap().after, &carried),
            moved
        );
    }
}

/// System 233 on one destination basis (ADRs 0640 to 0642, #631). With a wedge in country 0
/// alone, one more pass of the system on the state a tick left moves country 0's government by
/// the wedge times the units bought in country 0 that tick, rounded half to even once: of a
/// traded good the delivered units arriving there (home and pipeline), of a local good the
/// units its markets sold. Each buyer there pays its share by its units, households and
/// enterprises alike, and no account of another country moves, so its imports pay and its
/// exports do not. The buyer price carries the wedge in country 0 only.
#[test]
fn energy_wedge_is_paid_on_the_units_bought_in_the_country() {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    use crate::systems::{energy_policy, wedge_amount};
    let nc = world().inputs().n_countries();
    assert!(nc >= 2);
    let unit = MINOR_PER_UNIT as i128 / 20;
    let goods = [1, 2, 7];
    let mut countries = vec![EnergyWedges::default(); nc];
    countries[0] = EnergyWedges {
        wedge: [unit, 3 * unit, unit],
        ..EnergyWedges::default()
    };
    let mut sim = Sim::new(
        fiscal_world().with_energy_policy(EnergyPolicy { goods, countries }),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world_mut();
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    assert!(goods.iter().any(|&g| g < nt) && goods.iter().any(|&g| g >= nt));
    let np = w.inputs.n_provinces();
    let home: Vec<usize> = (0..np).filter(|&i| w.inputs.country_of(i) == 0).collect();
    // per buyer account, the minor units it owes on this tick's energy purchases
    let mut owed: std::collections::BTreeMap<u32, i128> = Default::default();
    let mut total = 0i128;
    for (j, &g) in goods.iter().enumerate() {
        let wedge = [unit, 3 * unit, unit][j];
        let mut buyers: Vec<(AccountId, f64)> = Vec::new();
        let mut independent = 0.0;
        for &i in &home {
            if g < nt {
                let p = &w.scratch.payments[g];
                let lo = if i == 0 {
                    0
                } else {
                    p.order_ends[i - 1] as usize
                };
                for o in &p.orders[lo..p.order_ends[i] as usize] {
                    buyers.push((o.account, o.home + o.slots.iter().sum::<f64>()));
                }
                let r = &w.scratch.sourced[g];
                independent += r.arrive.iter().map(|a| a[i][0] + a[i][1]).sum::<f64>();
            } else {
                let sc = &w.scratch;
                for (units, ends) in [
                    (&sc.energy_drawn, &sc.energy_drawn_ends),
                    (&sc.energy_bought, &sc.energy_bought_ends),
                ] {
                    let lo = if i == 0 { 0 } else { ends[i - 1] as usize };
                    let mine = units[lo..ends[i] as usize].iter().filter(|x| x.1 == g);
                    buyers.extend(mine.map(|&(account, _, units)| (account, units)));
                }
                independent += w.markets.sales[i * ng + g];
            }
        }
        let units: f64 = buyers.iter().map(|b| b.1).sum();
        assert!(units > 0.0, "good {g} bought in country 0");
        assert!(
            (units - independent).abs() <= 1e-9 * independent,
            "good {g}: buyers' units {units} against the kernel's or the market's {independent}"
        );
        let amount = wedge_amount(wedge, units);
        total += amount;
        // the cumulative shares rounded half to even, as `split` does
        let (mut cum, mut paid) = (0.0, 0i128);
        for (k, &(a, u)) in buyers.iter().enumerate() {
            cum += u;
            let upto = if k + 1 == buyers.len() {
                amount
            } else {
                (amount as f64 * (cum / units)).round_ties_even() as i128
            };
            *owed.entry(a.0).or_default() += upto - paid;
            paid = upto;
        }
    }
    let n = w.layout.accounts.mint.0 as usize + 1;
    let before: Vec<i128> = (0..n as u32)
        .map(|a| w.ledger.money_wide(AccountId(a)))
        .collect();
    energy_policy(w);
    let gov0 = w.layout.accounts.government[0];
    let (mut households, mut enterprises) = (0, 0);
    for a in 0..n as u32 {
        let change = w.ledger.money_wide(AccountId(a)) - before[a as usize];
        let want = if AccountId(a) == gov0 {
            total
        } else {
            -owed.get(&a).copied().unwrap_or(0)
        };
        assert_eq!(change, want, "account {a}");
        if want < 0 {
            if w.layout.accounts.pop.contains(&AccountId(a)) {
                households += 1;
            } else if w.layout.accounts.enterprise.contains(&AccountId(a)) {
                enterprises += 1;
            }
        }
    }
    assert!(households > 0 && enterprises > 0);
    let buyer = crate::systems::buyer_index(w).unwrap();
    for i in 0..np {
        for g in 0..ng {
            let j = goods.iter().position(|&x| x == g);
            let add = match (w.inputs.country_of(i), j) {
                (0, Some(j)) => to_numeraire_wide([unit, 3 * unit, unit][j]),
                _ => 0.0,
            };
            let (b, p) = (buyer[i * ng + g], w.price_index[i * ng + g]);
            assert!(
                b == p + add || (b.is_nan() && p.is_nan()),
                "province {i} good {g}"
            );
        }
    }
    // enterprises value their inputs at that buyer price: the same labour step without the
    // policy hires differently in country 0 and the same elsewhere
    let mut with = w.clone();
    let mut without = w.clone();
    without.energy = None;
    crate::systems::labour(&mut with);
    crate::systems::labour(&mut without);
    let lay = &w.layout;
    let in_country = |c: usize| -> Vec<f64> {
        (0..np)
            .filter(|&i| w.inputs.country_of(i) == c)
            .flat_map(|i| lay.enterprises(i))
            .flat_map(|e| [with.employment[e], without.employment[e]])
            .collect()
    };
    let pairs = |v: Vec<f64>| v.chunks(2).map(|p| (p[0], p[1])).collect::<Vec<_>>();
    assert!(pairs(in_country(0)).iter().any(|(a, b)| a != b));
    for c in 1..nc {
        assert!(
            pairs(in_country(c)).iter().all(|(a, b)| a == b),
            "country {c}"
        );
    }
}

/// Wedges that the base prices already hold (ADR 1001) leave every buyer price at the market's to
/// rounding at base prices, whatever good they are on, and a later rise moves it by the rise
/// over what buyers paid at the base.
#[test]
fn base_energy_wedges_move_no_choice_until_they_change() {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    let nc = world().inputs().n_countries();
    let unit = MINOR_PER_UNIT as i128 / 2;
    let at = |wedge: [i128; 3]| {
        let mut w = fiscal_world().with_energy_policy(EnergyPolicy {
            // one good stands for two
            goods: [1, 1, 7],
            countries: vec![
                EnergyWedges {
                    wedge,
                    base: [0, unit, unit],
                };
                nc
            ],
        });
        let base = w.inputs().provinces.base_price.clone();
        for (p, q) in w.price_index.iter_mut().zip(base.iter().flatten()) {
            *p = *q;
        }
        (crate::systems::buyer_index(&w).unwrap(), w.price_index)
    };
    let near = |a: f64, b: f64| a == b || (a / b - 1.0).abs() < 1e-14;
    let (same, base) = at([0, unit, unit]);
    assert!(same.iter().zip(&base).all(|(q, p)| near(*q, *p)));
    let (risen, _) = at([unit, unit, unit]);
    let ng = world().inputs().n_goods();
    for (k, (q, p)) in risen.iter().zip(&base).enumerate() {
        let want = if k % ng == 1 && p.is_finite() {
            p * (p + 1.0) / (p + 0.5)
        } else {
            *p
        };
        assert!(near(*q, want), "cell {k}: {q} for {want}");
    }
}

/// On top of the fiscal system, the state share of each enterprise's payout books to its
/// government account instead of the pops, a share below the threshold changes nothing
/// against the fiscal-only run, and the section survives a snapshot.
#[test]
fn state_cells_post_profits_to_the_government_account_against_the_fiscal_only_run() {
    use crate::state_cells::StateCells;
    let n_ent = world().inputs().n_enterprises();
    let run = |share: f64| {
        let cells = StateCells {
            share: vec![share; n_ent],
        };
        let mut sim = Sim::new(
            fiscal_world().with_state_cells(cells),
            crate::systems::schedule(),
            crate::systems::SEED,
        );
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        sim
    };
    let mut off = Sim::new(
        fiscal_world(),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    let below = run(0.04);
    let on = run(0.5);
    let gov = |w: &EconWorld| -> i128 {
        w.layout
            .accounts
            .government
            .iter()
            .map(|&a| w.ledger.money_wide(a))
            .sum()
    };
    // this government spends more than it takes, of the profits too, so its debt moves either way (ADR 1216)
    let paid = &on.world().scratch.fiscal.dividends;
    assert!(paid.iter().all(|&x| x > 0), "{paid:?}");
    assert_ne!(gov(on.world()), gov(off.world()));
    assert_eq!(gov(below.world()), gov(off.world()));
    let pops = |w: &EconWorld| -> Vec<i64> {
        w.layout
            .accounts
            .pop
            .iter()
            .map(|&a| w.ledger.money(a))
            .collect()
    };
    assert_eq!(pops(below.world()), pops(off.world()));
    assert_ne!(pops(on.world()), pops(off.world()));
    let (bytes, back) = round_trip(on.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.state_cells, on.world().state_cells);
}

/// The government account is untouched while fiscal is off (ADR 0359), so neither switch
/// that posts to it can be turned on without fiscal (#630).
#[test]
#[should_panic(expected = "energy policy needs the fiscal system")]
fn energy_policy_without_fiscal_is_refused() {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    let nc = world().inputs().n_countries();
    let _ = world().with_energy_policy(EnergyPolicy {
        goods: [1, 2, 7],
        countries: vec![
            EnergyWedges {
                wedge: [1, 0, 0],
                ..EnergyWedges::default()
            };
            nc
        ],
    });
}

#[test]
#[should_panic(expected = "state cells need the fiscal system")]
fn state_cells_without_fiscal_are_refused() {
    let n_ent = world().inputs().n_enterprises();
    let _ = world().with_state_cells(crate::state_cells::StateCells {
        share: vec![0.5; n_ent],
    });
}

/// A run whose state cells were switched on without a fiscal system after them halts in its first month (ADR 1217).
#[test]
#[should_panic(expected = "needs `section.fiscal` or `section.energy_policy` on after it")]
fn state_cells_without_a_government_halt_the_run() {
    let mut w = world();
    w.state_cells = Some(crate::state_cells::StateCells {
        share: vec![0.5; w.inputs().n_enterprises()],
    });
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    let _ = sim.step();
}

/// With energy wedges or state cells on, only fiscal flows move the government account, which
/// `end_tick` checks every tick (RFC 0454; #630); each switch moves the debt off the
/// fiscal-only run, so the check is not met by the switch doing nothing.
#[test]
fn energy_and_state_cells_move_the_debt_through_fiscal_flows() {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    let base = world();
    let (nc, n_ent) = (base.inputs().n_countries(), base.inputs().n_enterprises());
    let unit = MINOR_PER_UNIT as i128 / 20;
    let energy = EnergyPolicy {
        goods: [1, 2, 7],
        countries: vec![
            EnergyWedges {
                wedge: [unit, -unit, unit],
                ..EnergyWedges::default()
            };
            nc
        ],
    };
    let cells = crate::state_cells::StateCells {
        share: vec![0.5; n_ent],
    };
    let fiscal = monetary_sim().world().clone().with_fiscal(government(nc));
    let debts = |w: EconWorld| -> Vec<i128> {
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        let mut out = Vec::new();
        while sim.tick() < 14 {
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            let w = sim.world();
            for &a in &w.layout.accounts.government {
                out.push(-w.ledger.money_wide(a));
            }
        }
        out
    };
    let only = debts(fiscal.clone());
    for (name, w) in [
        ("energy", fiscal.clone().with_energy_policy(energy.clone())),
        (
            "state cells",
            fiscal.clone().with_state_cells(cells.clone()),
        ),
        (
            "both",
            fiscal.with_energy_policy(energy).with_state_cells(cells),
        ),
    ] {
        assert_ne!(debts(w), only, "{name} left the debt unchanged");
    }
}

fn invest_world() -> EconWorld {
    EconWorld::new(
        Arc::new(crate::fixture::invest_world()),
        EconParams::default(),
        TradeParams::default(),
    )
}

/// Off, capital adds nothing; on, each enterprise's pipeline accumulates capital from its
/// orders (permit lag, then Erlang stages) with goods it buys and draws from its stocks,
/// and the section survives a snapshot.
#[test]
fn capital_off_equals_status_quo_and_on_accumulates_through_the_pipeline() {
    let run = |w: EconWorld| {
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        sim
    };
    let off = run(invest_world());
    let mut w = invest_world();
    w.open_capital(2, 4.0, 0.01, 1);
    let k0: f64 = w
        .capital
        .as_ref()
        .unwrap()
        .pipelines
        .iter()
        .map(|p| p.capital())
        .sum();
    assert!(k0 > 0.0);
    let on = run(w);
    assert!(off.world().capital.is_none());
    let c = on.world().capital.as_ref().unwrap();
    let k: f64 = c.pipelines.iter().map(|p| p.capital()).sum();
    assert!(k > 0.5 * k0, "capital {k} of {k0} at switch-on");
    assert_ne!(
        canonical(12, &{
            let mut w = on.world().clone();
            w.capital = None;
            w
        }),
        canonical(12, off.world()),
        "capital on bought nothing"
    );
    let (bytes, back) = round_trip(on.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.capital, on.world().capital);
}

/// Switched on, each country orders what its pops would spend at the fixed investment
/// shares,
/// split over its enterprises by gross operating surplus, at a mix that costs one unit of
/// money per unit of capital at the switch-on prices; pops then keep that share unspent.
#[test]
fn capital_orders_take_over_the_pops_investment_spending() {
    let mut w = invest_world();
    let (order, mix) = w.capital_orders();
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let ng = inp.n_goods();
    let nc = inp.n_countries();
    let (mut ordered, mut spent) = (vec![0.0; nc], vec![0.0; nc]);
    for e in 0..inp.n_enterprises() {
        let i = inp.enterprises.province[e] as usize;
        ordered[inp.country_of(i)] += order[e];
        if order[e] > 0.0 {
            let price = &w.price_index[i * ng..(i + 1) * ng];
            let cost: f64 = (0..ng).map(|g| mix[e][g] * price[g]).sum();
            assert!((cost - 1.0).abs() < 1e-12, "enterprise {e}: {cost}");
        }
    }
    let mut x = vec![0.0; ng];
    for k in 0..inp.n_pops() {
        let i = inp.pops.province[k] as usize;
        let c = inp.country_of(i);
        let money = to_numeraire(w.ledger.money(lay.accounts.pop[k]));
        let price = &w.price_index[i * ng..(i + 1) * ng];
        let at = lay.pigl_at(inp, &w.params, i, price);
        spent[c] += lay.pigl[c].inv.iter().sum::<f64>() * money;
        let saved = lay.pigl[c].inv.iter().sum::<f64>();
        for (firms_invest, kept) in [(false, 0.0), (true, saved)] {
            lay.pop_demand_at(
                inp,
                k,
                &at,
                price,
                money,
                firms_invest,
                [0.0; 2],
                inp.pops.population[k],
                &mut x,
            );
            let total: f64 = (0..ng).map(|g| x[g] * price[g]).sum();
            let want = money * (1.0 - kept);
            assert!(
                (total - want).abs() <= 1e-9 * money,
                "pop {k}: {total} of {want}"
            );
        }
    }
    for e in 0..inp.n_enterprises() {
        let i = inp.enterprises.province[e] as usize;
        let c = inp.country_of(i);
        spent[c] += lay.pigl[c].inv.iter().sum::<f64>() * w.wage[i] * w.employment[e];
    }
    assert!(spent.iter().sum::<f64>() > 0.0);
    for c in 0..nc {
        assert!(
            (ordered[c] - spent[c]).abs() <= 1e-9 * spent[c],
            "country {c}"
        );
    }
}

/// On, capital changes output: orders above those at switch-on grow the stock and so
/// output.
#[test]
fn capital_on_changes_output_through_production() {
    let total = |scale: f64| {
        let mut w = invest_world();
        w.open_capital(2, 4.0, 0.01, 1);
        for o in &mut w.capital.as_mut().unwrap().order {
            *o *= scale;
        }
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        sim.world().output.iter().sum::<f64>()
    };
    let (steady, boosted) = (total(1.0), total(3.0));
    assert!(boosted > steady * (1.0 + 1e-6), "{boosted} vs {steady}");
}

#[test]
fn capital_off_adds_nothing_to_the_snapshot() {
    let a = canonical(12, &world());
    let mut w = world();
    w.capital = None;
    assert_eq!(canonical(12, &w), a);
}

#[test]
fn currencies_off_adds_nothing_to_the_snapshot() {
    let a = canonical(12, &world());
    let mut w = world();
    w.currencies = None;
    assert_eq!(canonical(12, &w), a);
}

/// Switched on with every rate at 1 (RFC 0366 build step 2): each currency's accounts sum
/// to zero at the start, the world accounts are numeraire, the run is reproducible, and the
/// section survives a snapshot. Separate areas expect their own inflation (ADR 0484), so
/// only a one-currency layer equals the world without it
/// (`one_currency_area_expectation_equals_the_p2_rule`).
#[test]
fn currency_layer_at_unit_rates_opens_balanced_and_round_trips() {
    // countries 0 and 1 share a currency; 2 and 3 float alone
    let on = || world().with_currencies(vec![0, 0, 1, 2]);
    let w = on();
    let c = w.currencies.as_ref().expect("on");
    assert_eq!(c.mint.len(), 3);
    assert_eq!(c.mint[c.numeraire as usize], w.layout.accounts.mint);
    assert!(c.balances(&w.ledger).iter().all(|&b| b == 0));
    assert!(c.e.iter().chain(&c.m).all(|&x| x == 1.0));
    let acc = &w.layout.accounts;
    assert_eq!(c.of_account[acc.pop[0].0 as usize], 0);
    let last_pop = *acc.pop.last().expect("pops");
    let last = w
        .inputs()
        .country_of(w.inputs().pops.province[w.inputs().n_pops() - 1] as usize);
    assert_eq!(c.of_account[last_pop.0 as usize], c.of_country[last]);
    assert_ne!(c.of_account[last_pop.0 as usize], c.numeraire);

    let b = run_14(on());
    let again = run_14(on());
    assert_eq!(canonical(12, again.world()), canonical(12, b.world()));
    let (bytes, back) = round_trip(b.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.currencies, b.world().currencies);
}

fn run_14(w: EconWorld) -> Sim<EconWorld> {
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    sim
}

/// One currency for every country is one area, the world: at every tick its expected
/// inflation, and the world's beside it, is the world-wide rule's without the layer bit for
/// bit, and so is the real economy (RFC 0398, ADR 0484), where the area weighs prices as the world does (ADR 1278).
#[test]
fn one_currency_area_expectation_equals_the_p2_rule() {
    let nc = world().inputs().n_countries();
    let sim = |w: EconWorld| Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    let mut start = world();
    let lay = Arc::make_mut(&mut start.layout);
    lay.basket.clone_from(&lay.index_weights);
    let (mut on, mut off) = (sim(start.with_currencies(vec![0; nc])), sim(world()));
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    for t in 1..=14 {
        on.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        off.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        let (a, b) = (off.world(), on.world());
        let want = a.expected_inflation.to_bits();
        let area = b.currencies.as_ref().expect("on").expected_inflation[0];
        assert_eq!(area.to_bits(), want, "tick {t}");
        assert_eq!(b.expected_inflation.to_bits(), want, "tick {t}");
        assert_eq!(bits(&a.output), bits(&b.output), "tick {t}");
        assert_eq!(bits(&a.sales), bits(&b.sales), "tick {t}");
        assert_eq!(bits(&a.price_index), bits(&b.price_index), "tick {t}");
        assert_eq!(bits(&a.wage), bits(&b.wage), "tick {t}");
    }
    assert_ne!(on.world().expected_inflation, 0.0);
}

/// A world with a currency per country, `steps` ticks in, and an entrant and host: the
/// first country whose currency is not the numeraire enters the next country's.
fn entry_world(steps: u32) -> (Sim<EconWorld>, usize, usize) {
    let nc = world().inputs().n_countries();
    let mut sim = Sim::new(
        world().with_currencies((0..nc as u32).collect()),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    sim.run_until(steps).unwrap_or_else(|v| panic!("{v}"));
    let cur = sim.world().currencies.as_ref().expect("on");
    let c = (0..nc)
        .find(|&c| cur.of_country[c] != cur.numeraire)
        .expect("a non-numeraire country");
    (sim, c, (c + 1) % nc)
}

/// Every currency's accounts sum to zero at and after an entry; the entrant's accounts all
/// carry the host's currency, its old one retires with its mint empty, and the entrant's
/// bank follows the host's (RFC 0472, ADRs 0673, 0674, 0676).
#[test]
fn union_entry_conserves_money_per_currency() {
    use crate::monetary::{Policy, Regime, Rule};
    let (mut sim, c, h) = entry_world(3);
    let nc = sim.world().inputs().n_countries();
    let rule = Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let w = sim.world_mut();
    *w = w.clone().with_monetary(Policy::floating(nc, rule));
    let x = w.currencies.as_ref().unwrap().of_country[c] as usize;
    w.enter_union(c, h);
    let w = sim.world();
    let cur = w.currencies.as_ref().unwrap();
    assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
    let u = cur.of_country[h];
    assert_eq!(cur.of_country[c], u);
    assert!(cur.retired[x]);
    assert_eq!(w.ledger.money_wide(cur.mint[x]), 0);
    assert_eq!(w.ledger.money_wide(cur.reserve[x]), 0);
    let owner = crate::currency::account_countries(
        w.ledger.n_accounts(),
        &w.layout.accounts,
        &w.inputs.network.gateway_country,
        &w.countries_of_holders(),
    );
    for (a, &o) in owner.iter().enumerate() {
        if o == Some(c) {
            assert_eq!(cur.of_account[a], u, "account {a}");
        }
    }
    let bank_u = cur.bank[u as usize] as usize;
    assert_eq!(
        w.monetary.as_ref().unwrap().banks[c].regime,
        Regime::Follower { anchor: bank_u }
    );
    for t in 4..=14 {
        sim.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        let w = sim.world();
        let cur = w.currencies.as_ref().unwrap();
        assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0), "tick {t}");
    }
}

/// An entrant that leaves others in its currency keeps that currency, whose bank passes to
/// the largest country left when the entrant held it (ADR 0676).
#[test]
fn union_entry_from_a_shared_currency_keeps_it_and_passes_its_bank() {
    let w = world().with_currencies(vec![0, 1, 1, 2]);
    let cur = w.currencies.as_ref().unwrap();
    let gdp = w.inputs().base_gdp();
    assert!(gdp[2] > gdp[1], "{gdp:?}");
    assert_eq!(cur.bank, vec![0, 2, 3]);
    let mut other = w.clone();
    other.enter_union(1, 0);
    assert_eq!(other.currencies.as_ref().unwrap().bank, vec![0, 2, 3]);
    let mut w = w.clone();
    w.enter_union(2, 0);
    let cur = w.currencies.as_ref().unwrap();
    assert_eq!(cur.of_country, vec![0, 1, 0, 2]);
    assert_eq!(cur.bank, vec![0, 1, 3]);
    assert!(!cur.retired[1]);
    assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
}

/// A shared currency's rate is set by its largest country on the whole area's prices and output,
/// wherever that country sits in the list (#1433: American Samoa set the dollar's rate, so a
/// United States shock moved no exchange rate).
#[test]
fn a_shared_currency_follows_its_largest_country_and_the_areas_data() {
    let mut inputs = small_world();
    let gdp = inputs.base_gdp();
    let us = (0..gdp.len()).fold(0, |a, c| if gdp[c] > gdp[a] { c } else { a });
    let small = 0;
    assert!(
        us > small,
        "the largest country must not come first: {gdp:?}"
    );
    let map: Vec<u32> = (0..gdp.len())
        .scan(0, |next, k| {
            Some(if k == small || k == us {
                0
            } else {
                *next += 1;
                *next
            })
        })
        .collect();
    inputs.currencies = Some(crate::inputs::CurrencyMap {
        codes: (0..gdp.len() - 1).map(|c| format!("C{c}")).collect(),
        of_country: map,
        periods: Vec::new(),
    });
    let inputs = crate::fixture::with_banks(inputs, crate::fixture::TAYLOR_1993);
    let mut w = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    for s in ["section.monetary", "section.currencies", "section.fx"] {
        crate::sections::switch(&mut w, s, 1.0).unwrap();
    }
    let cur = w.currencies.as_ref().unwrap();
    assert_eq!((cur.numeraire, cur.bank[0]), (0, us as u32));
    let policy = w.monetary.as_ref().unwrap();
    assert!(policy.sets_its_rate(us) && !policy.sets_its_rate(small));

    let edit = |country: usize| ceteris_run::Edit {
        tick: 0,
        source: ceteris_run::EditSource::User,
        god: false,
        kind: ceteris_run::EditKind::Policy,
        target: format!("rate_shock.{country}"),
        value: 0.01,
        op: ceteris_run::EditOp::Set,
        query: None,
    };
    let mut shocked = w.clone();
    assert_eq!(
        crate::edit::apply_edit(&mut shocked, &edit(small)),
        Err(crate::edit::EditError::FollowsRate(format!(
            "rate_shock.{small}"
        )))
    );
    crate::edit::apply_edit(&mut shocked, &edit(us)).unwrap();
    let run = |w: EconWorld| {
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        // the first step is the baseline, the second carries the shock
        sim.run_until(2).unwrap_or_else(|v| panic!("{v}"));
        sim
    };
    let (base, shocked) = (run(w), run(shocked));
    let (base, shocked) = (base.world(), shocked.world());
    let rate = |w: &EconWorld, k: usize| w.monetary.as_ref().unwrap().rates[k];
    for k in [us, small] {
        assert!((rate(shocked, k) - rate(base, k) - 0.01).abs() < 1e-12);
    }
    let e = |w: &EconWorld| w.currencies.as_ref().unwrap().e.clone();
    for (c, (a, b)) in e(shocked).iter().zip(e(base)).enumerate().skip(1) {
        assert!(*a < b, "currency {c} does not fall against the shocked one");
    }
    let seen = crate::systems::observe_areas(base);
    let (output, _) = crate::systems::output_and_potential(base);
    assert_eq!(seen.output[us], output[small] + output[us]);
    assert_eq!(seen.level[us], seen.level[small]);
}

fn floating(w: EconWorld) -> EconWorld {
    let rule = crate::monetary::Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let nc = w.inputs().n_countries();
    w.with_monetary(crate::monetary::Policy::floating(nc, rule))
}

/// The entrant's old regime and neutral-rate filter pass to its heir, and the banks that
/// anchored on it re-point to the heir, so none is left following a follower (#1304 and
/// #1307 reviews): C1's bank passes from country 1 to country 2, which floats as 1 did with
/// 1's filter, and C2's peg on 1 moves to 2.
#[test]
fn union_entry_passes_the_regime_to_the_heir() {
    use crate::monetary::{Regime, policy_rates};
    let mut w = floating(world().with_currencies(vec![0, 1, 1, 2]));
    let prior = w.monetary.as_ref().unwrap().banks[1].regime;
    let peg = Regime::HardPeg {
        anchor: 1,
        fallback: match prior {
            Regime::Float(rule) => rule,
            _ => unreachable!("floating"),
        },
    };
    let banks = &mut w.monetary.as_mut().unwrap().banks;
    banks[2].regime = Regime::Follower { anchor: 1 };
    banks[3].regime = peg;
    let mut w = hlw_world(w);
    let filters = w.monetary.as_ref().unwrap().hlw.clone();
    w.enter_union(1, 0);
    let hlw = &w.monetary.as_ref().unwrap().hlw;
    assert_eq!((&hlw[1], &hlw[2]), (&filters[2], &filters[1]));
    let banks = &w.monetary.as_ref().unwrap().banks;
    assert_eq!(banks[1].regime, Regime::Follower { anchor: 0 });
    assert_eq!(banks[2].regime, prior);
    assert!(matches!(banks[3].regime, Regime::HardPeg { anchor: 2, .. }));
    let rates = policy_rates(banks, &[0.03; 4], &[0.01; 4]);
    assert!(rates.iter().all(|&r| r > 0.0), "{rates:?}");
}

/// A host whose bank anchored on the entrant takes the entrant's regime when X retires,
/// rather than following itself, and an entrant into a host that follows another bank
/// follows that bank (#1304 review).
#[test]
fn union_entry_never_leaves_a_bank_following_itself() {
    use crate::monetary::Regime;
    let mut w = floating(world().with_currencies(vec![0, 1, 2, 3]));
    let prior = w.monetary.as_ref().unwrap().banks[1].regime;
    let banks = &mut w.monetary.as_mut().unwrap().banks;
    banks[2].regime = Regime::Follower { anchor: 1 };
    banks[3].regime = Regime::Follower { anchor: 0 };
    let mut into_follower = w.clone();
    w.enter_union(1, 2);
    let banks = &w.monetary.as_ref().unwrap().banks;
    assert_eq!(banks[2].regime, prior);
    assert_eq!(banks[1].regime, Regime::Follower { anchor: 2 });
    into_follower.enter_union(1, 3);
    let banks = &into_follower.monetary.as_ref().unwrap().banks;
    assert_eq!(banks[1].regime, Regime::Follower { anchor: 0 });
    assert_eq!(banks[2].regime, Regime::Follower { anchor: 3 });
}

/// The E3 refresh values origin prices at their rates and a destination's buyer prices in
/// its own currency (econ SPEC, Currencies; #1357): a currency at rate 2 whose posted
/// prices are halved leaves every other destination's index as at unit rates and halves its
/// own.
#[test]
fn price_refresh_converts_at_the_rates() {
    let unit = world().with_currencies(vec![0, 1, 2, 3]);
    let mut apart = unit.clone();
    assert!(apart.weight_price.is_empty());
    let ng = apart.inputs().n_goods();
    let of = |w: &EconWorld, i: usize| w.inputs().country_of(i);
    for i in 0..apart.inputs().n_provinces() {
        if of(&apart, i) == 1 {
            for p in &mut apart.markets.price[i * ng..(i + 1) * ng] {
                *p *= 0.5;
            }
        }
    }
    let cur = apart.currencies.as_mut().unwrap();
    cur.e[cur.of_country[1] as usize] = 2.0;
    let (mut unit, mut apart) = (unit, apart);
    unit.refresh_price_index();
    apart.refresh_price_index();
    for i in 0..unit.inputs().n_provinces() {
        let scale = if of(&unit, i) == 1 { 0.5 } else { 1.0 };
        for c in i * ng..(i + 1) * ng {
            assert_eq!(
                apart.price_index[c],
                unit.price_index[c] * scale,
                "cell {c}"
            );
        }
    }
}

/// A currency that retires into the numeraire hands its reserves, numeraire money, to the
/// numeraire's financier, so the numeraire still holds none of its own and the ledger view
/// still opens (#1304 review).
#[test]
fn union_entry_into_the_numeraire_keeps_its_reserves_empty() {
    let w = world().with_currencies(vec![0, 1, 2, 3]);
    let cur = w.currencies.as_ref().unwrap();
    let n = cur.numeraire;
    let host = cur.of_country.iter().position(|&k| k == n).unwrap();
    let c = (host + 1) % 4;
    let mut sim = Sim::new(
        w.with_reserves(c, 1_000),
        crate::systems::schedule(),
        crate::systems::SEED,
    );
    sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
    sim.world_mut().enter_union(c, host);
    let w = sim.world();
    let cur = w.currencies.as_ref().unwrap();
    assert_eq!(w.ledger.money_wide(cur.reserve[n as usize]), 0);
    assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
    let _ = crate::sfc::LedgerView::new(w);
    sim.run_until(6).unwrap_or_else(|v| panic!("{v}"));
}

/// With every rate at 1, the expectation gain at 0 and the money anchor and monetary policy
/// off, an entry changes no output, sales, price or wage (RFC 0472, ADRs 0673, 0675).
#[test]
fn union_entry_at_unit_rates_moves_nothing_real() {
    let run = |enter: bool| {
        let (mut sim, c, h) = entry_world(0);
        let w = sim.world_mut();
        w.trade.expectation_gain = 0.0;
        w.trade.anchor = None;
        assert!(w.monetary.is_none());
        sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        if enter {
            sim.world_mut().enter_union(c, h);
        }
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        sim
    };
    let (a, b) = (run(false), run(true));
    let (a, b) = (a.world(), b.world());
    assert_ne!(
        a.currencies.as_ref().unwrap().of_country,
        b.currencies.as_ref().unwrap().of_country
    );
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!(bits(&a.output), bits(&b.output));
    assert_eq!(bits(&a.sales), bits(&b.sales));
    assert_eq!(bits(&a.price_index), bits(&b.price_index));
    assert_eq!(bits(&a.wage), bits(&b.wage));
}

/// A snapshot taken after an entry restores the merged layer, and the run from it gives the
/// continuous run's hashes (ADR 0674).
#[test]
fn union_entry_snapshot_replays() {
    let (mut sim, c, h) = entry_world(3);
    sim.world_mut().enter_union(c, h);
    sim.run_until(8).unwrap_or_else(|v| panic!("{v}"));
    let bytes = canonical(sim.tick(), sim.world());
    let record = |sim: &mut Sim<EconWorld>| {
        let mut out = Vec::new();
        while sim.tick() < 16 {
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            out.push(sim.state_hash());
        }
        out
    };
    let continuous = record(&mut sim);
    let (mut back, _, _) = entry_world(0);
    back.load(&bytes).unwrap();
    assert_eq!(back.world().currencies, {
        let (mut again, _, _) = entry_world(3);
        again.world_mut().enter_union(c, h);
        again.run_until(8).unwrap_or_else(|v| panic!("{v}"));
        again.world().currencies.clone()
    });
    assert_eq!(record(&mut back), continuous);
}

/// The cross-rate entry fixture (ADR 0715): the investment fixture with a currency per
/// country (or, `shared`, countries 1 and 2 sharing one, country 1 entering 0's), monetary and fiscal policy, energy wedges (odd, so halving ties), the
/// consumption rule, capital, the investment rule, the E3 money anchor and sourcing at
/// partial adjustment on. The entrant is the first country
/// off the numeraire and the host the next.
fn cross_rate_world(shared: bool) -> (EconWorld, usize, usize) {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    let inputs = Arc::new(crate::fixture::with_skills(crate::fixture::invest_world()));
    let nc = inputs.n_countries();
    let of_country = if shared {
        assert_eq!(nc, 4);
        vec![0, 1, 1, 2]
    } else {
        (0..nc as u32).collect()
    };
    let unit = MINOR_PER_UNIT as i128 / 20 + 1;
    let mut trade = TradeParams::default();
    trade.rho.fill(0.5);
    trade.anchor = Some(ceteris_trade::PriceAnchor {
        e3: true,
        ..Default::default()
    });
    let w =
        floating(EconWorld::new(inputs, EconParams::default(), trade).with_currencies(of_country))
            .with_fiscal(government(nc))
            .with_energy_policy(EnergyPolicy {
                goods: [1, 2, 7],
                countries: vec![
                    EnergyWedges {
                        wedge: [unit, -unit, unit],
                        ..EnergyWedges::default()
                    };
                    nc
                ],
            });
    let mut w = w;
    for s in [
        "section.skills",
        "section.sector_switching",
        "section.consumption",
        "section.capital",
        "section.investment_rule",
    ] {
        crate::sections::switch(&mut w, s, 1.0).unwrap();
    }
    if shared {
        return (w, 1, 0);
    }
    let cur = w.currencies.as_ref().unwrap();
    let c = (0..nc)
        .find(|&c| cur.of_country[c] != cur.numeraire)
        .expect("a non-numeraire country");
    w.endow_reserves(c, 7 * MINOR_PER_UNIT as i64 + 1);
    (w, c, (c + 1) % nc)
}

/// At r = 2 and 1/2 an entry restates the entrant (ADRs 0712, 0713, 0715): every converted
/// f64 level is exactly r times its value before, integer amounts exact at 2 and within half
/// a minor unit at 1/2, the unit factor r; quantities and every other country's levels are unchanged, also for an entrant
/// whose old currency carries on.
#[test]
fn union_entry_at_a_cross_rate_converts_the_entrant() {
    for shared in [false, true] {
        let (w, c, h) = cross_rate_world(shared);
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        sim.run_until(7).unwrap_or_else(|v| panic!("{v}"));
        let base = sim.world().clone();
        let inp = Arc::clone(&base.inputs);
        let (ng, nt) = (inp.n_goods(), inp.goods.traded);
        let mine = |i: usize| inp.country_of(i) == c;
        let ent = |e: usize| mine(inp.enterprises.province[e] as usize);
        let pop = |k: usize| mine(inp.pops.province[k] as usize);
        let owner = crate::currency::account_countries(
            base.ledger.n_accounts(),
            &base.layout.accounts,
            &base.inputs.network.gateway_country,
            &base.countries_of_holders(),
        );
        let near = |a: i128, b: i128, r: f64| {
            if r == 2.0 {
                a == 2 * b
            } else {
                (a as f64 - b as f64 * r).abs() <= 0.5
            }
        };
        let g = base.fiscal.as_ref().unwrap();
        assert!(
            g.fiscal[c].instruments.iter().any(|x| x.base != 0),
            "{:?}",
            g.fiscal[c].instruments
        );
        for r in [2.0, 0.5] {
            let mut before = base.clone();
            before.fiscal.as_mut().unwrap().one_off[c] = 3;
            let cur = before.currencies.as_mut().unwrap();
            let (x, u) = (cur.of_country[c] as usize, cur.of_country[h] as usize);
            if x as u32 == cur.numeraire {
                cur.e[u] = cur.e[x] / r;
            } else {
                cur.e[x] = r * cur.e[u];
            }
            let mut after = before.clone();
            after.enter_union(c, h);
            for i in 0..inp.n_provinces() {
                let s = if mine(i) { r } else { 1.0 };
                for cell in i * ng..(i + 1) * ng {
                    assert_eq!(after.markets.price[cell], before.markets.price[cell] * s);
                    assert_eq!(after.price_index[cell], before.price_index[cell] * s);
                    let g = cell % ng;
                    if g < nt {
                        let at = inp.country_of(i) * ng + g;
                        assert_eq!(after.smooth[at], before.smooth[at]);
                        let weight = before.weight_price[cell] * s;
                        assert_eq!(after.weight_price[cell], weight);
                    }
                    let (a, b) = (
                        after.anchor_chain.as_ref().unwrap(),
                        before.anchor_chain.as_ref().unwrap(),
                    );
                    assert_eq!(a.price[cell], b.price[cell] * s);
                }
                assert_eq!(after.wage[i], before.wage[i] * s);
            }
            let (ca, cb) = (
                after.consumption.as_ref().unwrap(),
                before.consumption.as_ref().unwrap(),
            );
            for k in 0..inp.n_pops() {
                let s = if pop(k) { r } else { 1.0 };
                assert_eq!(after.income[k], before.income[k] * s);
                assert_eq!(ca.expected[k], cb.expected[k] * s);
                assert!(near(i128::from(ca.after[k]), i128::from(cb.after[k]), s));
                assert_eq!(after.employed[k], before.employed[k]);
            }
            let (ra, rb) = (
                after.capital.as_ref().unwrap().rule.as_ref().unwrap(),
                before.capital.as_ref().unwrap().rule.as_ref().unwrap(),
            );
            for e in 0..inp.n_enterprises() {
                let s = if ent(e) { r } else { 1.0 };
                assert_eq!(after.sales[e], before.sales[e] * s);
                assert_eq!(after.profit[e], before.profit[e] * s);
                assert_eq!(after.output[e], before.output[e]);
                assert_eq!(after.employment[e], before.employment[e]);
                assert_eq!(ra.sums(e), rb.sums(e).map(|v| v * s));
            }
            let (pa, pb) = (
                after.monetary.as_ref().unwrap(),
                before.monetary.as_ref().unwrap(),
            );
            let (seen_a, seen_b) = (
                crate::systems::observe_areas(&after),
                crate::systems::observe_areas(&before),
            );
            for k in 0..inp.n_countries() {
                let s = if k == c { r } else { 1.0 };
                // the inflation and growth each bank has yet to read are the ones it had
                for (a, b, seen_a, seen_b) in [
                    (pa.level[k], pb.level[k], seen_a.level[k], seen_b.level[k]),
                    (
                        pa.past[k][pa.months as usize % 12],
                        pb.past[k][pb.months as usize % 12],
                        seen_a.level[k],
                        seen_b.level[k],
                    ),
                    (
                        pa.base_output[k],
                        pb.base_output[k],
                        seen_a.output[k],
                        seen_b.output[k],
                    ),
                ] {
                    let (now, was) = (seen_a / a, seen_b / b);
                    assert!((now / was - 1.0).abs() <= 1e-12, "country {k}: {now} {was}");
                }
                let (fa, fb) = (
                    &after.fiscal.as_ref().unwrap().fiscal[k],
                    &before.fiscal.as_ref().unwrap().fiscal[k],
                );
                for (a, b) in fa.instruments.iter().zip(&fb.instruments) {
                    assert!(near(a.base, b.base, s), "{} {}", a.base, b.base);
                }
                let (ea, eb) = (
                    after.energy.as_ref().unwrap().countries[k].wedge,
                    before.energy.as_ref().unwrap().countries[k].wedge,
                );
                for (a, b) in ea.iter().zip(&eb) {
                    assert!(near(*a, *b, s), "{a} {b}");
                }
                let (fa, fb) = (
                    after.fiscal.as_ref().unwrap(),
                    before.fiscal.as_ref().unwrap(),
                );
                assert!(near(
                    i128::from(fa.one_off[k]),
                    i128::from(fb.one_off[k]),
                    s
                ));
                let unit = after.currencies.as_ref().unwrap().unit[k];
                assert_eq!(unit, s);
            }
            let (ca, cb) = (
                after.currencies.as_ref().unwrap(),
                before.currencies.as_ref().unwrap(),
            );
            if ca.retired[x] {
                let held = |w: &EconWorld, a| w.ledger.money_wide(a);
                let moved = held(&before, cb.reserve[x]);
                assert!(moved > 0);
                assert_eq!(held(&after, ca.reserve[x]), 0);
                if u as u32 == cb.numeraire {
                    let got = cb
                        .convert_wide(x, u, held(&before, cb.financier[x]))
                        .unwrap();
                    assert_eq!(
                        held(&after, ca.financier[u]),
                        held(&before, cb.financier[u]) + got + moved
                    );
                } else {
                    assert_eq!(
                        held(&after, ca.reserve[u]),
                        held(&before, cb.reserve[u]) + moved
                    );
                }
            }
            for (a, o) in owner.iter().enumerate() {
                if *o == Some(c) {
                    let id = AccountId(a as u32);
                    let (m, n) = (after.ledger.money_wide(id), before.ledger.money_wide(id));
                    assert!(near(m, n, r), "account {a}: {m} {n}");
                }
            }
        }
    }
}

/// An entry whose rates are not finite and positive, or whose converted balances would leave
/// their range, is refused before anything changes (#1366).
#[test]
fn union_entry_out_of_range_is_refused_and_changes_nothing() {
    use ceteris_run::{Edit, EditKind, EditOp, EditSource};
    let (w, c, h) = cross_rate_world(false);
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.run_until(7).unwrap_or_else(|v| panic!("{v}"));
    let target = format!("currency_union.{c}.{h}");
    let edit = Edit {
        tick: 7,
        source: EditSource::Replay,
        god: false,
        kind: EditKind::Policy,
        target: target.clone(),
        value: 1.0,
        op: EditOp::Set,
        query: None,
    };
    assert!(sim.world().union_entry_fits(c, h));
    for scale in [1e300, f64::INFINITY, f64::NAN, 0.0] {
        let mut w = sim.world().clone();
        let cur = w.currencies.as_mut().unwrap();
        let (x, u) = (cur.of_country[c] as usize, cur.of_country[h] as usize);
        cur.e[x] = scale * cur.e[u];
        let before = canonical(7, &w);
        assert!(!w.union_entry_fits(c, h), "{scale}");
        assert_eq!(
            crate::edit::apply_edit(&mut w, &edit),
            Err(crate::edit::EditError::OutOfRange(target.clone())),
            "{scale}"
        );
        assert_eq!(canonical(7, &w), before, "{scale}");
    }
}

/// Redenomination is neutral across an entry (ADR 0715): the fixture with its entrant
/// redenominated by 2 at tick 0 and its rate at 1/2, rates held, follows the unconverted
/// fixture over ticks 1 to 48 across an entry into the host's union at tick 24 (cross rate
/// 1/2 against 1): every country's quantities and numeraire values agree within 1e-4
/// relative, the tolerance fixed in advance.
#[test]
fn redenomination_is_neutral_across_an_entry() {
    const TOLERANCE: f64 = 1e-4;
    let run = |k: f64| {
        let (mut w, c, h) = cross_rate_world(false);
        if k != 1.0 {
            let x = w.currencies.as_ref().unwrap().of_country[c] as usize;
            w.redenominate(x, 1.0 / k);
        }
        let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        let mut out = Vec::new();
        while sim.tick() < 48 {
            if sim.tick() == 24 {
                sim.world_mut().enter_union(c, h);
            }
            sim.step().unwrap_or_else(|v| panic!("{v}"));
            out.push(observe(sim.world()));
        }
        out
    };
    fn observe(w: &EconWorld) -> Vec<(&'static str, Vec<f64>)> {
        let inp = w.inputs();
        let cur = w.currencies.as_ref().unwrap();
        let rate = |k: usize| cur.e[cur.of_country[k] as usize];
        let at = |i: usize| rate(inp.country_of(i));
        let ng = inp.n_goods();
        let ent = |e: usize| at(inp.enterprises.province[e] as usize);
        let pop = |k: usize| at(inp.pops.province[k] as usize);
        vec![
            ("output", w.output.clone()),
            ("employment", w.employment.clone()),
            ("employed", w.employed.clone()),
            (
                "price",
                (0..w.markets.price.len())
                    .map(|j| w.markets.price[j] * at(j / ng))
                    .collect(),
            ),
            (
                "price_index",
                (0..w.price_index.len())
                    .map(|j| w.price_index[j] * at(j / ng))
                    .collect(),
            ),
            (
                "wage",
                w.wage.iter().enumerate().map(|(i, &v)| v * at(i)).collect(),
            ),
            (
                "sales",
                w.sales
                    .iter()
                    .enumerate()
                    .map(|(e, &v)| v * ent(e))
                    .collect(),
            ),
            (
                "income",
                w.income
                    .iter()
                    .enumerate()
                    .map(|(k, &v)| v * pop(k))
                    .collect(),
            ),
            (
                "ledger",
                (0..w.ledger.n_accounts())
                    .map(|a| {
                        let b = w.ledger.money_wide(AccountId(a as u32));
                        b as f64 * cur.e[cur.of_account[a] as usize]
                    })
                    .collect(),
            ),
        ]
    }
    let (a, b) = (run(1.0), run(2.0));
    let mut worst = (0.0f64, "", 0, 0);
    for (t, (a, b)) in a.iter().zip(&b).enumerate() {
        for ((name, a), (_, b)) in a.iter().zip(b) {
            for (j, (&x, &y)) in a.iter().zip(b).enumerate() {
                let gap = if x == y {
                    0.0
                } else if x.is_finite() && y.is_finite() {
                    (x - y).abs() / x.abs().max(y.abs()).max(f64::MIN_POSITIVE)
                } else {
                    f64::INFINITY
                };
                if gap > worst.0 {
                    worst = (gap, name, t + 1, j);
                }
            }
        }
    }
    assert!(worst.0 <= TOLERANCE, "{worst:?}");
}

/// RFC 0498 D3: after an entry at cross rate r the host currency's scale is its own output
/// plus the entrant's at r, and the next rate uses it. Gamma_c fixed when the rule opened
/// kept the host's output alone.
#[test]
fn a_union_entry_scales_p184_by_the_unions_output() {
    for r in [1.0, 2.0] {
        let (mut sim, c, _) = entry_world(3);
        let w = sim.world_mut();
        w.open_fx(1.0, 12.0).unwrap();
        let cur = w.currencies.as_mut().unwrap();
        let x = cur.of_country[c] as usize;
        let h = (0..cur.of_country.len())
            .find(|&k| k != c && cur.of_country[k] != cur.numeraire)
            .expect("a host off the numeraire");
        let u = cur.of_country[h] as usize;
        cur.e[x] = r;
        let before = crate::fx::nominal_output(w);
        w.enter_union(c, h);
        let after = crate::fx::nominal_output(w);
        let want = before[u] + before[x] * r;
        assert!((after[u] - want).abs() <= 1e-12 * want, "{r}: {after:?}");
        assert_eq!(after[x], 0.0);
        let cur = w.currencies.as_ref().unwrap();
        let (fin, mint, m) = (cur.financier[u], cur.mint[u], cur.m[u]);
        let q = w.ledger.money_wide(fin);
        let short = (0.2 * want * MINOR_PER_UNIT).round() as i128;
        crate::fx::move_wide(&mut w.ledger, MINT, fin, mint, short + q);
        crate::fx::step(w);
        let e = w.currencies.as_ref().unwrap().e[u];
        let want = m * libm::exp(0.2);
        assert!((e - want).abs() <= 1e-9 * want, "{r}: {e} {want}");
    }
}

/// A retired currency has no area: its index is NaN and its pi^e and last index stay as
/// they were; an area with no observation keeps its last index (#1300 review).
#[test]
fn an_area_with_no_observation_keeps_its_expectation() {
    let (mut sim, c, h) = entry_world(3);
    let x = sim.world().currencies.as_ref().unwrap().of_country[c] as usize;
    sim.world_mut().enter_union(c, h);
    let last = sim.world().currencies.as_ref().unwrap().price_level[x];
    assert!(sim.world().area_price_index()[x].is_nan());
    sim.run_until(8).unwrap_or_else(|v| panic!("{v}"));
    let cur = sim.world().currencies.as_ref().unwrap();
    assert_eq!(cur.expected_inflation[x], 0.0);
    assert_eq!(cur.price_level[x].to_bits(), last.to_bits());
    assert!(cur.expected_inflation.iter().all(|p| p.is_finite()));
    let mut level = vec![1.0, 2.0];
    keep_observed(&mut level, &[3.0, f64::NAN]);
    assert_eq!(level, vec![3.0, 2.0]);
}

/// Inflation that everyone comes to expect goes into the month's wages and prices: with 1% more of it both rise by about
/// that much more within the month.
#[test]
fn expected_inflation_goes_into_wages_and_prices() {
    let after = |expected: f64| {
        let mut w = world();
        w.expected_inflation = expected;
        let mut s = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
        s.step().unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        let mean = |x: Vec<f64>| x.iter().map(|&x| libm::log(x)).sum::<f64>() / x.len() as f64;
        let price = (w.markets.price.iter().zip(&w.markets.active))
            .filter(|(_, active)| **active)
            .map(|(&p, _)| p)
            .collect();
        (mean(w.wage.clone()), mean(price))
    };
    let ((wage, price), (more_wage, more_price)) = (after(0.0), after(0.01));
    for (x, y) in [(wage, more_wage), (price, more_price)] {
        assert!((y - x - 0.01).abs() < 0.003, "{x} {y}");
    }
}

/// An area's expected inflation moves only with its own index, at the gain P45; a pegged
/// area, and one following a pegged area, takes its anchor's (RFC 0398, ADRs 0484, 0485).
#[test]
fn area_expectations_follow_their_own_index_and_pegs_their_anchor() {
    use crate::monetary::{Policy, Regime, Rule};
    let rule = Rule {
        r_star: 0.02,
        a_pi: 0.5,
        a_y: 0.5,
        pi_star: 0.02,
        lower_bound: 0.0,
    };
    let w = world();
    let nc = w.inputs().n_countries();
    assert_eq!(nc, 4);
    let mut policy = Policy::floating(nc, rule);
    policy.banks[2].regime = Regime::HardPeg {
        anchor: 0,
        fallback: rule,
    };
    policy.banks[3].regime = Regime::Follower { anchor: 2 };
    let mut w = w.with_currencies(vec![0, 1, 2, 3]).with_monetary(policy);
    let g = w.trade.expectation_gain;
    let ng = w.inputs().n_goods();
    let lift = |w: &mut EconWorld, country: usize, by: f64| {
        let inp = Arc::clone(&w.inputs);
        for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == country) {
            for p in &mut w.price_index[i * ng..(i + 1) * ng] {
                *p *= by;
            }
        }
    };
    let pi = |w: &EconWorld| w.currencies.as_ref().unwrap().expected_inflation.clone();

    let before = w.area_price_index();
    lift(&mut w, 0, 1.02);
    let after = w.area_price_index();
    w.update_expectation();
    let want = g * libm::log(after[0] / before[0]);
    assert!(want > 0.0);
    assert_eq!(pi(&w), vec![want, 0.0, want, want]);

    lift(&mut w, 1, 0.99);
    let moved = w.area_price_index();
    w.update_expectation();
    let one = g * libm::log(moved[1] / after[1]);
    let zero = want + g * (0.0 - want);
    assert_eq!(pi(&w), vec![zero, one, zero, zero]);
    let in_3 = (0..w.inputs().n_provinces())
        .find(|&i| w.inputs().country_of(i) == 3)
        .expect("a province");
    assert_eq!(w.expected_inflation_at(in_3), zero);
}

#[test]
fn state_cells_off_adds_nothing_to_the_snapshot() {
    let a = canonical(12, &world());
    let mut w = world();
    w.state_cells = None;
    assert_eq!(canonical(12, &w), a);
}

#[test]
fn energy_off_adds_nothing_to_the_snapshot() {
    let a = canonical(12, &world());
    let mut w = world();
    w.energy = None;
    assert_eq!(canonical(12, &w), a);
}

#[test]
fn fiscal_off_adds_nothing_to_the_snapshot() {
    let a = canonical(12, &world());
    let mut w = world();
    w.fiscal = None;
    assert_eq!(canonical(12, &w), a);
}

#[test]
fn monetary_off_adds_nothing_to_the_snapshot() {
    let a = canonical(12, &world());
    let mut w = world();
    w.monetary = None;
    assert_eq!(canonical(12, &w), a);
}

#[test]
fn migration_off_leaves_the_population_run_unchanged() {
    let mut on = migration_sim(u64::MAX);
    on.world_mut().migration = None;
    let mut off = population_sim();
    on.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    off.run_until(14).unwrap_or_else(|v| panic!("{v}"));
    assert_eq!(on.state_hash(), off.state_hash());
}

/// Every switched-on module forks and threads like the status quo (ADR 0097): a seek back
/// to tick 14 restores the tick-12 snapshot and replays to the hashes of the continuous run
/// at every tick, and 1 and 4 threads give the same hashes.
#[test]
fn switched_on_modules_replay_from_a_snapshot_at_any_thread_count() {
    use crate::energy_policy::{EnergyPolicy, EnergyWedges};
    let base = world();
    let (nc, n_ent) = (base.inputs().n_countries(), base.inputs().n_enterprises());
    let invest = invest_world();
    let capital = {
        let mut w = invest.clone();
        w.open_capital(2, 4.0, 0.01, 1);
        w.capital.unwrap()
    };
    let energy = EnergyPolicy {
        goods: [1, 2, 7],
        countries: vec![
            EnergyWedges {
                wedge: [3, -2, 1],
                ..EnergyWedges::default()
            };
            nc
        ],
    };
    let cells = crate::state_cells::StateCells {
        share: vec![0.4; n_ent],
    };
    let monetary = monetary_sim().world().clone();
    let worlds: Vec<(&str, EconWorld)> = vec![
        ("population", population_sim().world().clone()),
        ("disease", disease_sim(0.002).world().clone()),
        ("migration", migration_sim(50).world().clone()),
        ("settlement", settlement_sim().world().clone()),
        ("segments", rfc0584::world_with(true, true)),
        ("hazards", hazard_sim(1.0).world().clone()),
        ("fiscal", monetary.clone().with_fiscal(government(nc))),
        ("hlw", hlw_world(monetary.clone())),
        ("energy", fiscal_world().with_energy_policy(energy.clone())),
        (
            "state cells",
            fiscal_world().with_state_cells(cells.clone()),
        ),
        ("capital", invest.clone().with_capital(capital.clone())),
        (
            "capital in production",
            invest.clone().with_capital({
                let mut c = capital.clone();
                c.order.iter_mut().for_each(|o| *o *= 3.0);
                c
            }),
        ),
        (
            "all",
            migration_sim(50)
                .world()
                .clone()
                .with_monetary(monetary.monetary.clone().unwrap())
                .with_fiscal(government(nc))
                .with_energy_policy(energy)
                .with_state_cells(cells)
                .with_capital(capital),
        ),
    ];
    let hashes = |w: &EconWorld, threads: usize, from: Option<u32>| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let mut sim = Sim::new(w.clone(), crate::systems::schedule(), crate::systems::SEED);
            let record = |sim: &mut Sim<EconWorld>| {
                let mut out = Vec::new();
                while sim.tick() < 40 {
                    sim.step().unwrap_or_else(|v| panic!("{v}"));
                    out.push((sim.tick(), sim.state_hash()));
                }
                out
            };
            let continuous = record(&mut sim);
            match from {
                Some(t) => {
                    sim.seek(t).unwrap();
                    record(&mut sim)
                }
                None => continuous,
            }
        })
    };
    for (name, w) in &worlds {
        let continuous = hashes(w, 4, None);
        assert_eq!(hashes(w, 1, None), continuous, "{name}: 1 thread");
        let replayed = hashes(w, 4, Some(14));
        assert_eq!(
            replayed[..],
            continuous[14..],
            "{name}: replay from tick 14"
        );
    }
}

#[test]
fn restore_rejects_invalid_sourcing_state() {
    let mut w = world();
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let cell = (0..w.markets.price.len())
        .find(|&cell| cell % ng < nt && w.markets.active[cell])
        .unwrap();
    let rejects = |w: &EconWorld, field: &str| {
        let bytes = canonical(12, w);
        let err = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap_err();
        assert!(err.to_string().contains(field), "{err}");
    };
    let posted = w.markets.price[cell];
    for price in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        w.markets.price[cell] = price;
        rejects(&w, "active traded market price");
    }
    w.markets.price[cell] = posted;
    for rate in [-0.1, 0.0, 1.1, f64::NAN, f64::INFINITY] {
        w.trade.rho[0] = rate;
        rejects(&w, "short-run adjustment rate");
    }
    w.trade.rho.fill(0.5);
    w.advance_smoothing();
    for smooth in [f64::NAN, f64::NEG_INFINITY, f64::MAX] {
        w.smooth[w.inputs.country_of(cell / ng) * ng + cell % ng] = smooth;
        rejects(&w, "smoothed price");
    }
}

#[test]
fn encode_restore_round_trip() {
    let mut w = world();
    // move every kind of dynamic state off the data state
    w.wage[3] = 1.7;
    w.employment[5] *= 0.9;
    w.employed[2] *= 0.95;
    w.income[1] = 12.5;
    w.output[4] = 3.0;
    w.sales[4] = 2.0;
    w.profit[4] = -1.0;
    w.markets.price[17] = 0.8;
    w.markets.demand[17] = 4.0;
    w.pipeline.push(3, 7, 2, 0.5);
    w.price_index[4] = 0.75;
    w.expected_inflation = 0.004;
    w.price_level = 1.3;
    w.wage_clip_ticks[2] = 5;
    w.markets.clip_ticks[17] = 3;
    let (bytes, back) = round_trip(&w);
    assert_eq!(canonical(12, &back), bytes);
    assert!(Arc::ptr_eq(&back.inputs, &w.inputs));
    assert!(Arc::ptr_eq(&back.kernel, &w.kernel));
    assert_eq!(back.wage, w.wage);
    assert_eq!(back.pipeline, w.pipeline);
    assert_eq!(back.price_index, w.price_index);
    assert_eq!(back.expected_inflation, w.expected_inflation);
    assert_eq!(back.price_level, w.price_level);
    assert_eq!(back.wage_clip_ticks, w.wage_clip_ticks);
    assert_eq!(back.markets.clip_ticks, w.markets.clip_ticks);
}

fn slow_world(rho: f64) -> EconWorld {
    let trade = TradeParams {
        rho: vec![rho; ceteris_trade::N_CLASSES],
        ..TradeParams::default()
    };
    EconWorld::new(Arc::new(small_world()), EconParams::default(), trade)
}

fn tariffs_up(w: &mut EconWorld) {
    let mut wedges = w.inputs().wedges.clone();
    wedges.tariff.iter_mut().for_each(|t| *t = 0.25);
    w.set_wedges(wedges);
}

/// ADR 0027: a settled lagged kernel is its target bit for bit, so at any rho the steady
/// state and every tick without a policy change equal the instant path's.
#[test]
fn lagged_kernel_without_a_change_equals_instant() {
    let mut slow = slow_world(0.1);
    let mut fast = world();
    for _ in 0..3 {
        slow.advance_kernel();
    }
    assert_eq!(slow.kernel().crossing_k(), fast.kernel().crossing_k());
    assert_eq!(slow.kernel().crossing_k(), slow.target.crossing_k());
    fast.advance_kernel();
}

/// `inv_loss inv_duty` of every crossing, in the order of [`Kernel::crossing_k`].
fn per_unit(k: &Kernel) -> Vec<f64> {
    (0..k.n_goods())
        .filter_map(|g| k.try_good(g))
        .flat_map(|gk| gk.crossings.iter().map(|e| e.inv_loss * e.inv_duty))
        .collect()
}

/// The first crossing from gateway 6.
fn first_crossing(gk: &ceteris_trade::kernel::GoodKernel) -> ceteris_trade::kernel::Crossing {
    gk.crossings.at(gk.crossings.row(6).start)
}

/// ADRs 0027 and 0633, closed form: a tariff edit keeps each crossing's quantity weight
/// `Q = k inv_loss inv_duty`, so its k becomes `K0 (1 + t)` at once, and at tick n it is
/// `ln K* + (1 - rho)^n (ln K0' - ln K*)` from that `K0'`; the other crossing fields follow
/// at once.
#[test]
fn tariff_edit_moves_crossings_along_the_closed_form() {
    let rho = 0.2;
    let mut w = slow_world(rho);
    let k0 = w.kernel().crossing_k();
    let unit0 = per_unit(w.kernel());
    tariffs_up(&mut w);
    let unit1 = per_unit(&w.target);
    assert!(
        unit0.iter().zip(&unit1).any(|(a, b)| a != b),
        "the edit moves some duty"
    );
    let before: Vec<f64> = k0
        .iter()
        .zip(unit0.iter().zip(&unit1))
        .map(|(&k, (&a, &b))| if k > 0.0 { k * a / b } else { k })
        .collect();
    for (&k, &want) in w.kernel().crossing_k().iter().zip(&before) {
        assert!(
            (k - want).abs() <= 1e-12 * want.abs(),
            "the quantity weight holds through the edit: {k} vs {want}"
        );
    }
    let target = w.target.crossing_k();
    assert!(
        before.iter().zip(&target).any(|(a, b)| a != b),
        "the edit moves some k"
    );
    let duty = first_crossing(w.target.good(6)).inv_duty;
    assert_eq!(first_crossing(w.kernel().good(6)).inv_duty, duty);
    for n in 1..=6 {
        w.advance_kernel();
        let decay = (1.0 - rho).powi(n);
        for ((&k, &kb), &kt) in w.kernel().crossing_k().iter().zip(&before).zip(&target) {
            if kb > 0.0 && kt > 0.0 {
                let want = kt.ln() + decay * (kb.ln() - kt.ln());
                assert!(
                    (k.ln() - want).abs() < 1e-9,
                    "tick {n}: {} vs {want}",
                    k.ln()
                );
            }
        }
    }
    for _ in 0..400 {
        w.advance_kernel();
    }
    assert_eq!(
        w.kernel().crossing_k(),
        target,
        "settles on the target exactly"
    );
}

fn price_index_at(k: &Kernel, g: usize, d: usize) -> f64 {
    let np = k.n_provinces();
    let mut out = Sourced::new();
    ceteris_trade::source(
        k,
        g,
        &vec![1.0; np],
        &vec![true; np],
        &vec![1.0; np],
        &vec![[1.0, 0.0]; np],
        &mut out,
    );
    out.price_index[d]
}

/// ADRs 0027 and 0633, the elasticity path: with every border at one tariff the foreign
/// part of a destination's access through the lagged kernel scales with
/// `f = ((1 + t1) / (1 + t0))^-theta` at the target, and at tick n by
/// `(1 + t1)^(1 - (theta + 1) s)` with `s = 1 - (1 - rho)^n`: up by the duty while the
/// quantities hold, then down to f, so the ex-tariff response is `(theta + 1) s`.
#[test]
fn tariff_elasticity_path_matches_closed_form() {
    let (rho, g, d) = (0.25, 0, 0);
    let mut w = slow_world(rho);
    let flat = |w: &mut EconWorld, t: f32| {
        let mut wedges = w.inputs().wedges.clone();
        wedges.tariff.iter_mut().for_each(|x| *x = t);
        w.set_wedges(wedges);
    };
    flat(&mut w, 0.0);
    for _ in 0..400 {
        w.advance_kernel();
    }
    let theta = w.kernel().theta(g);
    let phi0 = price_index_at(w.kernel(), g, d).powf(-theta);
    flat(&mut w, 0.25);
    let phi_end = price_index_at(&w.target, g, d).powf(-theta);
    let f = 1.25f64.powf(-theta);
    // phi = home + abroad f^s: two points fix both parts
    let abroad = (phi0 - phi_end) / (1.0 - f);
    let home = phi0 - abroad;
    assert!(abroad > 0.0 && home > 0.0, "home {home} abroad {abroad}");
    for n in 1..=8 {
        w.advance_kernel();
        let s = 1.0 - (1.0 - rho).powi(n);
        let want = home + abroad * 1.25f64.powf(1.0 - (theta + 1.0) * s);
        let got = price_index_at(w.kernel(), g, d).powf(-theta);
        assert!((got / want - 1.0).abs() < 1e-9, "tick {n}: {got} vs {want}");
    }
}

/// RFC 0715: a duty reaches the buyer at once under S12, at the shares that they still hold: the first month's price rises by at
/// least as much as that of buyers who have already changed, and by no more than the duty.
#[test]
fn a_duty_reaches_a_slow_buyer_at_once() {
    let (mut slow, mut fast) = (slow_world(0.2), world());
    slow.refresh_price_index();
    let before = slow.price_index.clone();
    tariffs_up(&mut slow);
    tariffs_up(&mut fast);
    slow.advance_kernel();
    fast.advance_kernel();
    slow.refresh_price_index();
    fast.refresh_price_index();
    let mut above = 0;
    for ((&was, &pays), &least) in before.iter().zip(&slow.price_index).zip(&fast.price_index) {
        if was.is_finite() {
            assert!(pays >= least * (1.0 - 1e-12) && pays <= 1.25 * was * (1.0 + 1e-12));
            above += usize::from(pays > least * (1.0 + 1e-9));
        }
    }
    assert!(above > 0);
}

/// ADR 1295: under S12 buyers choose among a country's sellers by their posted prices, and hold what they buy from the country:
/// after one of its sellers has become dearer, all of them weigh the same part less than their prices say.
#[test]
fn buyers_are_free_within_a_country_and_slow_between_countries() {
    let mut w = slow_world(0.1);
    let (inp, ng) = (Arc::clone(&w.inputs), w.inputs.n_goods());
    let sellers = |c: usize| {
        let own = (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == c);
        own.filter(|&i| w.markets.active[i * ng])
            .collect::<Vec<_>>()
    };
    let own = (0..inp.n_countries())
        .map(sellers)
        .find(|own| own.len() > 1);
    let own = own.expect("a country with two sellers");
    w.advance_kernel();
    w.markets.price[own[0] * ng] *= 1.5;
    w.advance_kernel();
    let gap = |i: usize| w.weight_price[i * ng] / w.markets.price[i * ng];
    assert!(gap(own[0]) < 1.0 - 1e-6, "{}", gap(own[0]));
    for &i in &own {
        assert!((gap(i) / gap(own[0]) - 1.0).abs() < 1e-12);
    }
    let others = (0..inp.n_provinces()).filter(|&i| inp.country_of(i) != inp.country_of(own[0]));
    for i in others.filter(|&i| w.markets.active[i * ng]) {
        assert_eq!(gap(i), 1.0);
    }
}

/// Sourcing answers a fall of an exchange rate as it does the same cut of every price of the country: the shares read the
/// same delivered prices in the numeraire, a part `rho` of the way in logs in the first month.
#[test]
fn sticky_sourcing_is_as_slow_for_an_exchange_rate_as_for_a_price() {
    let nc = small_world().n_countries() as u32;
    let mut held = slow_world(0.1).with_currencies((0..nc).collect());
    held.advance_kernel();
    let (inp, ng) = (Arc::clone(&held.inputs), held.inputs.n_goods());
    let c = 1;
    let mine = |cell: usize| inp.country_of(cell / ng) == c;
    let (mut rate, mut price) = (held.clone(), held.clone());
    rate.currencies.as_mut().unwrap().e[c] *= 0.5;
    for (cell, p) in price.markets.price.iter_mut().enumerate() {
        *p *= if mine(cell) { 0.5 } else { 1.0 };
    }
    rate.advance_kernel();
    price.advance_kernel();
    assert_eq!(rate.smooth, price.smooth);
    let mut seen = 0;
    for cell in 0..held.markets.price.len() {
        let g = cell % ng;
        if g >= inp.goods.traded || !held.markets.active[cell] || !mine(cell) {
            continue;
        }
        assert_eq!(rate.weight_price[cell] * 0.5, price.weight_price[cell]);
        let whole = (held.kernel.theta(g) + 1.0) * libm::log(2.0);
        let at = inp.country_of(cell / ng) * ng + g;
        let moved = rate.smooth[at] - held.smooth[at];
        assert!((moved - 0.1 * whole).abs() < 1e-9 * whole, "{moved}");
        seen += 1;
    }
    assert!(seen > 0);
}

/// Sticky sourcing keeps every invariant while a tariff is phased in, and settles on the
/// target's prices.
#[test]
fn sticky_sourcing_runs_through_a_tariff_edit() {
    let trade = TradeParams {
        rho: vec![0.2; ceteris_trade::N_CLASSES],
        ..TradeParams::default()
    };
    let mut sim = EconWorld::sim(Arc::new(small_world()), EconParams::default(), trade);
    sim.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    let mut wedges = sim.world_mut().inputs().wedges.clone();
    wedges.tariff.iter_mut().for_each(|x| *x = 0.25);
    sim.world_mut().set_wedges(wedges);
    sim.run_until(200).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world_mut();
    assert_eq!(w.kernel().crossing_k(), w.target.crossing_k());
    assert!(!w.smooth.is_empty());
}

/// The smoothed prices are snapshot state; the prices the shares read follow from them.
#[test]
fn smoothed_prices_round_trip() {
    let trade = TradeParams {
        rho: vec![0.2; ceteris_trade::N_CLASSES],
        ..TradeParams::default()
    };
    let mut sim = EconWorld::sim(Arc::new(small_world()), EconParams::default(), trade);
    sim.run_until(10).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world_mut();
    assert!(
        w.weight_price
            .iter()
            .zip(&w.markets.price)
            .any(|(a, b)| a != b)
    );
    let (bytes, mut back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.smooth, w.smooth);
    // the next tick start rebuilds the prices of the shares from the state
    w.advance_kernel();
    back.advance_kernel();
    assert_eq!(back.weight_price, w.weight_price);
}

/// `small_world` with competitive storage at the approved values and market elasticities
/// `e` at every cell, as a calibration leaves them, and its trade parameters with the
/// storage switch at agriculture's shock (ADR 0536) when `re` holds.
fn stored(e: f64, re: bool) -> (EconInputs, TradeParams) {
    let mut inp = small_world();
    inp.storage = true;
    // the elasticities below stand for a calibration under the switch (RFC 0419 D7)
    inp.re_storage = re;
    inp.supply_shock_sigma = Some(vec![0.0727; N_GOODS]);
    let n = inp.n_provinces() * inp.n_goods();
    inp.market_elasticity = Some(MarketElasticity {
        demand: vec![e; n],
        supply: vec![1.0; n],
        limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
        blocks: None,
    });
    let trade = inp.trade_params();
    assert_eq!(trade.re_storage.is_some(), re);
    (inp, trade)
}

/// ADR 0542: with the switch off nothing of it is encoded, so the snapshot is the switch-on
/// snapshot less the switch's parameters and normal supplies, and the digest is the status
/// quo's; the goldens, unchanged, show the run is.
#[test]
fn re_storage_off_equals_status_quo() {
    let (inp_off, off) = stored(0.6, false);
    let (inp_on, on) = stored(0.6, true);
    let w_off = EconWorld::new(Arc::new(inp_off), EconParams::default(), off.clone());
    let w_on = EconWorld::new(Arc::new(inp_on), EconParams::default(), on.clone());
    assert!(w_off.markets.re.is_none());
    assert_ne!(w_on.digest, w_off.digest);
    let mut e = Encoder::default();
    encode_re_storage(&mut e, on.re_storage.as_ref().unwrap());
    e.f64s(&w_on.markets.re.as_ref().unwrap().normal);
    let extra = e.into_bytes().len();
    assert_eq!(
        canonical(12, &w_on).len(),
        canonical(12, &w_off).len() + extra
    );
}

/// RFC 0419: a world under the switch keeps every invariant for 36 ticks off its data state,
/// orders other stocks than without it, and its normal supplies are snapshot state.
#[test]
fn re_storage_runs_and_round_trips() {
    let run = |re| {
        let (inp, trade) = stored(0.6, re);
        let mut sim = EconWorld::sim(Arc::new(inp), EconParams::default(), trade);
        sim.run_until(36).unwrap_or_else(|v| panic!("{v}"));
        sim
    };
    let mut sim = run(true);
    let off = run(false);
    let w = sim.world_mut();
    let re = w.markets.re.clone().unwrap();
    let stored: Vec<usize> = (0..re.cells.len())
        .filter(|&i| re.cells[i].is_some())
        .collect();
    assert!(!stored.is_empty());
    assert!(stored.iter().all(|&i| re.normal[i] > 0.0));
    assert!(
        stored
            .iter()
            .any(|&i| w.markets.storage[i] != off.world().markets.storage[i])
    );
    let (bytes, back) = round_trip(w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.markets.re, w.markets.re);
}

/// RFC 0419 (ADR 0541): under the switch a stored market's price gain is at its loop's J,
/// E rho R + a eta eps / (2 - eta), and every other market's is the status quo's.
#[test]
fn re_storage_price_gains_carry_the_loop() {
    let (inp, on) = stored(0.6, true);
    let (_, off) = stored(0.6, false);
    let params = EconParams::default();
    let cells = re_cells(&inp, &on).unwrap();
    let k_on = price_gains(&inp, &params, &on, Some(&cells));
    let k_off = price_gains(&inp, &params, &off, None);
    let ng = inp.n_goods();
    let mut stored = 0;
    for (i, cell) in cells.iter().enumerate() {
        match cell {
            Some(c) => {
                let lp = on.re_loop(i % ng, c.steady);
                let j = 0.6 * lp.demand + lp.supply * params.eta / (2.0 - params.eta);
                assert_eq!(k_on[i], on.price_gain(j), "cell {i}");
                stored += 1;
            }
            None if !on.stores(i % ng) => assert_eq!(k_on[i], k_off[i], "cell {i}"),
            None => {}
        }
    }
    assert!(stored > 0);
}

/// ADR 0535: the switch reads the calibration's elasticities, so inputs without them refuse.
#[test]
#[should_panic(expected = "the storage switch reads the calibration's market elasticities")]
fn re_storage_refuses_inputs_without_elasticities() {
    let (mut inp, trade) = stored(0.6, true);
    inp.market_elasticity = None;
    EconWorld::new(Arc::new(inp), EconParams::default(), trade);
}

/// Lagged crossings are snapshot state.
#[test]
fn lagged_kernel_round_trips() {
    let mut w = slow_world(0.2);
    tariffs_up(&mut w);
    w.advance_kernel();
    assert_ne!(w.kernel().crossing_k(), w.target.crossing_k());
    let (bytes, back) = round_trip(&w);
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.kernel().crossing_k(), w.kernel().crossing_k());
    assert_eq!(back.target.crossing_k(), w.target.crossing_k());
}

/// Parameters are snapshot state: a world under other parameters restores a snapshot
/// under the snapshot's, its kernel and layout rebuilt.
#[test]
fn restore_takes_the_snapshots_parameters() {
    let w = world();
    let bytes = canonical(0, &w);
    let others = [
        (
            EconParams {
                write_off_months: 6.0,
                ..EconParams::default()
            },
            TradeParams::default(),
        ),
        (
            EconParams::default(),
            TradeParams {
                c_max: 0.2,
                ..TradeParams::default()
            },
        ),
        (
            EconParams::default(),
            TradeParams {
                theta: vec![6.0; N_GOODS],
                ..TradeParams::default()
            },
        ),
        (EconParams::frictionless(), TradeParams::default()),
    ];
    for (k, (params, trade)) in others.into_iter().enumerate() {
        let other = EconWorld::new(Arc::new(small_world()), params, trade);
        let (_, back) = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap();
        assert_eq!(back.params, w.params, "world {k}");
        assert_eq!(back.trade, w.trade, "world {k}");
        assert_eq!(back.digest(), w.digest(), "world {k}");
        assert_eq!(back.layout.price_gain, w.layout.price_gain, "world {k}");
        assert_eq!(back.layout.ent_loss_cap, w.layout.ent_loss_cap, "world {k}");
        assert_eq!(canonical(0, &back), bytes, "world {k}");
    }
}

/// S24 is snapshot state where the inputs carry binding weights (ADR 0580): a world with
/// the switch off restores it on, as the snapshot ran.
#[test]
fn restore_takes_the_snapshots_critical_inputs() {
    let mut inputs = small_world();
    let (nc, n) = (inputs.n_countries(), N_GOODS * N_GOODS);
    inputs.countries.phi = Rows::from_rows(n, vec![vec![0.5; n]; nc]);
    let inputs = Arc::new(inputs);
    let on = EconParams {
        critical_inputs: true,
        ..EconParams::default()
    };
    let w = EconWorld::new(Arc::clone(&inputs), on, TradeParams::default());
    let off = EconWorld::new(inputs, EconParams::default(), TradeParams::default());
    assert_ne!(off.digest(), w.digest());
    let bytes = canonical(0, &w);
    let (_, back) = decode_canonical_with(&bytes, |d| off.restore(d)).unwrap();
    assert!(back.params.critical_inputs);
    assert_eq!(back.digest(), w.digest());
    assert_eq!(canonical(0, &back), bytes);
}

/// S24 needs binding weights (ADR 0580): inputs without them refuse it at load.
#[test]
#[should_panic(expected = "S24 critical inputs needs binding weights")]
fn critical_inputs_without_weights_are_refused() {
    let on = EconParams {
        critical_inputs: true,
        ..EconParams::default()
    };
    EconWorld::new(Arc::new(small_world()), on, TradeParams::default());
}

#[test]
fn restore_rejects_other_inputs() {
    let w = world();
    let bytes = canonical(0, &w);
    let mut inputs = small_world();
    inputs.weight[0] *= 1.01;
    let other = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    let err = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap_err();
    assert!(err.0.contains("other inputs"), "{err}");
}

/// The anchored rule's block limits set its gains, so a world that differs only in them is
/// other inputs (#1052).
#[test]
fn restore_rejects_other_anchored_block_limits() {
    let (inp, trade) = stored(0.6, false);
    let w = EconWorld::new(Arc::new(inp.clone()), EconParams::default(), trade.clone());
    let bytes = canonical(0, &w);
    for which in 0..3 {
        let mut other = inp.clone();
        let m = other.market_elasticity.as_mut().unwrap();
        let limits = match which {
            0 => &mut m.anchored_limit,
            1 => &mut m.nominal_limit,
            _ => &mut m.good_limit,
        };
        limits[0][0] = 0.1;
        let other = EconWorld::new(Arc::new(other), EconParams::default(), trade.clone());
        let err = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap_err();
        assert!(err.0.contains("other inputs"), "{err}");
    }
}

/// A network the restoring run has never had cannot be named back.
#[test]
fn restore_rejects_a_network_the_run_has_not_had() {
    let w = world();
    let bytes = canonical(0, &w);
    let mut inputs = small_world();
    inputs.network.crossings[0].hours += 1.0;
    let other = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    assert_eq!(other.base_digest, w.base_digest);
    let err = decode_canonical_with(&bytes, |d| other.restore(d)).unwrap_err();
    assert!(err.0.contains("network"), "{err}");
}

/// ADR 0263: J = E + eta eps / (2 - eta) at the run's eta caps the gain of the markets
/// above J_ref = 2 m / kappa1 (20 at the defaults); inputs without a calibration run kappa1
/// everywhere, and P03d reaches the static digest only with a calibration.
#[test]
fn gain_per_cell_follows_eta() {
    let trade = TradeParams::default();
    let mut inputs = small_world();
    let n = inputs.n_provinces() * N_GOODS;
    for params in [EconParams::default(), EconParams::frictionless()] {
        assert!(
            price_gains(&inputs, &params, &trade, None)
                .iter()
                .all(|&k| k == trade.kappa1)
        );
    }
    let other_share = TradeParams {
        gain_share: 0.25,
        ..trade.clone()
    };
    let digest = |inp: &EconInputs, t: &TradeParams| static_digest(inp, &EconParams::default(), t);
    assert_eq!(digest(&inputs, &trade), digest(&inputs, &other_share));

    // cell 0: E 11.57, eps 30.4 (J 16.92 default, 41.97 frictionless); cell 1: E 25, eps 0
    let (mut demand, mut supply) = (vec![1.0; n], vec![0.0; n]);
    (demand[0], supply[0], demand[1]) = (11.57, 30.4, 25.0);
    inputs.market_elasticity = Some(MarketElasticity {
        demand,
        supply,
        limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
        blocks: None,
    });
    assert_ne!(digest(&inputs, &trade), digest(&inputs, &other_share));
    let default = price_gains(&inputs, &EconParams::default(), &trade, None);
    let frictionless = price_gains(&inputs, &EconParams::frictionless(), &trade, None);
    assert_eq!(default[0], trade.kappa1);
    assert!((frictionless[0] - 1.0 / (11.57 + 30.4)).abs() < 1e-16);
    for gains in [&default, &frictionless] {
        assert!((gains[1] - 1.0 / 25.0).abs() < 1e-16);
        assert!(gains[2..].iter().all(|&k| k == trade.kappa1));
    }
    let mut w = EconWorld::new(Arc::new(inputs), EconParams::frictionless(), trade.clone());
    assert_eq!(w.layout().price_gain, frictionless);
    let mut net = w.inputs().network.clone();
    for l in &mut net.crossings {
        l.cost_per_t *= 4.0;
    }
    w.set_network(net);
    assert_eq!(w.layout().price_gain, frictionless);
}

/// #1193: scaling the gains as run scales each parameter and its cap together, so a capped
/// gain min(p, c) runs at k min(p, c) (a_o, capped here, and kappa_m, capped at m K^m);
/// one term at 0 zeros its gain, an uncapped one included, and holds every other.
#[test]
fn scale_price_gains_scales_each_gain_as_run() {
    let trade = TradeParams {
        anchor: Some(ceteris_trade::PriceAnchor::default()),
        kappa2: 0.3,
        ..TradeParams::default()
    };
    let mut inputs = small_world();
    let n = inputs.n_provinces() * N_GOODS;
    inputs.market_elasticity = Some(MarketElasticity {
        demand: vec![1.0; n],
        supply: vec![0.0; n],
        limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        anchored_limit: [vec![0.01; n], vec![0.01; n]],
        good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        nominal_limit: [vec![0.01; n], vec![0.01; n]],
        stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
        blocks: None,
    });
    let base = EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
    let a = base.trade().anchor.unwrap();
    let run = |w: &EconWorld, i: usize| {
        let a = w.trade().anchor.unwrap();
        let raw = if w.markets.is_traded(i) {
            a.kappa_r_traded / (w.trade().theta[i % N_GOODS] + 1.0)
        } else {
            a.kappa_r_local
        };
        raw.min(w.layout().anchor_gain_cap[i])
    };
    assert!(base.layout().nominal_gain < a.kappa_m, "kappa_m capped");
    assert!(
        (0..n).all(|i| run(&base, i) < a.kappa_r_local),
        "a_o capped"
    );
    let mut half = base.clone();
    half.scale_price_gains(&GainScale::all(0.5));
    let (b, h) = (base.layout(), half.layout());
    assert_eq!(h.nominal_gain, 0.5 * b.nominal_gain);
    for i in 0..n {
        assert_eq!(run(&half, i), 0.5 * run(&base, i), "a_o of cell {i}");
        assert_eq!(h.price_gain[i], 0.5 * b.price_gain[i]);
        assert_eq!(h.inventory_gain[i], 0.5 * b.inventory_gain[i]);
    }
    let mut off = base.clone();
    off.scale_price_gains(&GainScale {
        good_level: 0.0,
        ..GainScale::all(1.0)
    });
    assert!(off.layout().good_gain_cap.iter().all(|&c| c == 0.0));
    assert_eq!(off.trade().anchor.unwrap().kappa_b, 0.0);
    assert_eq!(off.layout().nominal_gain, b.nominal_gain);
    assert_eq!(off.layout().anchor_gain_cap, b.anchor_gain_cap);
}

/// Per-market inventory gain: kappa2 in every cell without a calibration and 0 at kappa2
/// 0; with one, every stocked cell keeps (kappa1_cell, kappa2_cell) inside its region at
/// the run's eta, oil's cells capped in the default mode (limit about 0.04 at total demand
/// E 0.6), and local goods keep kappa2.
#[test]
fn inventory_gain_per_cell_stays_inside_the_region() {
    let trade = TradeParams {
        kappa2: 0.3,
        ..TradeParams::default()
    };
    let mut inputs = small_world();
    let n = inputs.n_provinces() * N_GOODS;
    let params = EconParams::default();
    assert!(
        inventory_gains(&inputs, &params, &trade, None)
            .iter()
            .all(|&k| k == 0.3)
    );
    inputs.market_elasticity = Some(MarketElasticity {
        demand: vec![0.6; n],
        supply: vec![2.61; n],
        limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
        blocks: None,
    });
    assert!(
        inventory_gains(&inputs, &params, &TradeParams::default(), None)
            .iter()
            .all(|&k| k == 0.0)
    );
    for params in [EconParams::default(), EconParams::frictionless()] {
        let k1 = price_gains(&inputs, &params, &trade, None);
        let k2 = inventory_gains(&inputs, &params, &trade, None);
        for i in 0..n {
            let g = i % N_GOODS;
            let cover = trade.coverage[g];
            if cover == 0.0 {
                assert_eq!(k2[i], 0.3);
                continue;
            }
            assert!(k2[i] <= 0.3);
            let inside =
                ceteris_trade::stability::stable(0.6, params.eta, 2.61, cover, k1[i], k2[i]);
            assert!(inside, "cell {i}: {} {}", k1[i], k2[i]);
            if g == 1 && !params.frictionless {
                assert!(k2[i] < 0.05, "cell {i}: {}", k2[i]);
            }
        }
    }
    let w = EconWorld::new(Arc::new(inputs), params, trade.clone());
    assert_eq!(
        w.layout().inventory_gain,
        inventory_gains(w.inputs(), w.params(), &trade, None)
    );
}

/// ADR 0267: each cell's gain is the per-market cap at the run's settings, capped at the
/// share P03d of its block's limit gain under the run's wage regime: at the defaults the
/// limit's share, and continuous in kappa1, P03d and eta around them, so a kappa1 just off
/// the default keeps the block cap.
#[test]
fn block_limit_caps_the_gain_continuously() {
    let trade = TradeParams::default();
    let mut inputs = small_world();
    let n = inputs.n_provinces() * N_GOODS;
    // cell 0: J 16.92 default (uncapped), 41.97 frictionless (capped at 1 / 41.97)
    let (mut demand, mut supply) = (vec![1.0; n], vec![0.0; n]);
    (demand[0], supply[0]) = (11.57, 30.4);
    let (mut default, mut frictionless) = (vec![f64::INFINITY; n], vec![f64::INFINITY; n]);
    // limits of blocks scaled by 0.5 (default) and 0.5, 0.25 (frictionless)
    default[0] = 0.5 * trade.kappa1 / trade.gain_share;
    frictionless[0] = 0.5 * trade.price_gain(11.57 + 30.4) / trade.gain_share;
    frictionless[1] = 0.25 * trade.kappa1 / trade.gain_share;
    inputs.market_elasticity = Some(MarketElasticity {
        demand,
        supply,
        limit: [default, frictionless],
        anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
        blocks: None,
    });
    let gain = |params: &EconParams, trade: &TradeParams| price_gains(&inputs, params, trade, None);
    let at_default = gain(&EconParams::default(), &trade);
    assert_eq!(at_default[0], 0.5 * trade.kappa1);
    assert!(at_default[1..].iter().all(|&k| k == trade.kappa1));
    let at_frictionless = gain(&EconParams::frictionless(), &trade);
    assert!((at_frictionless[0] - 0.5 / (11.57 + 30.4)).abs() < 1e-16);
    assert_eq!(at_frictionless[1], 0.25 * trade.kappa1);
    // just off the default kappa1 the gains move by the relative change of kappa1 at most
    let near = TradeParams {
        kappa1: 0.0500000001,
        ..trade.clone()
    };
    let moved = near.kappa1 / trade.kappa1 - 1.0;
    for params in [EconParams::default(), EconParams::frictionless()] {
        let (a, b) = (gain(&params, &trade), gain(&params, &near));
        for (x, y) in a.iter().zip(&b) {
            assert!((x - y).abs() <= 1.01 * moved * x, "{x} vs {y}");
        }
    }
    // a larger kappa1 raises the unblocked cells only; a larger P03d raises the cap with it
    let fast = TradeParams {
        kappa1: 0.1,
        ..trade.clone()
    };
    let g = gain(&EconParams::default(), &fast);
    assert_eq!((g[0], g[1]), (0.5 * trade.kappa1, fast.kappa1));
    let wide = TradeParams {
        gain_share: 0.75,
        ..trade.clone()
    };
    let g = gain(&EconParams::default(), &wide);
    assert!((g[0] - 0.75 * trade.kappa1).abs() < 1e-16);
    // at another eta the per-market cap moves with eta and the block cap stays
    let other_eta = EconParams {
        eta: 0.5,
        ..EconParams::default()
    };
    let g = gain(&other_eta, &trade);
    let per_market = trade.price_gain(11.57 + 0.5 * 30.4 / 1.5);
    assert_eq!(g[0], per_market.min(0.5 * trade.kappa1));
    let digest = |inp: &EconInputs| inp.digest();
    let mut unscaled = inputs.clone();
    unscaled.market_elasticity.as_mut().unwrap().limit =
        [vec![f64::INFINITY; n], vec![f64::INFINITY; n]];
    assert_ne!(digest(&inputs), digest(&unscaled));
}

/// A storage loss without speculation is an untargeted stock that spoils (ADR 0091; trade
/// SPEC, Competitive storage): refused.
#[test]
#[should_panic(expected = "no speculation intensity")]
fn storage_loss_without_speculation_is_refused() {
    let mut trade = TradeParams::default();
    trade.storage_loss[0] = 0.003;
    EconWorld::new(Arc::new(small_world()), EconParams::default(), trade);
}

/// A data-state start keeps the calibration's price gains, whose block limits were
/// computed at its storage parameters (ADR 0267): a speculation intensity of its own is
/// refused.
#[test]
#[should_panic(expected = "market elasticities were computed under the default structural")]
fn data_state_start_refuses_elasticities_of_other_storage_parameters() {
    let mut inputs = small_world();
    let n = inputs.n_provinces() * N_GOODS;
    inputs.market_elasticity = Some(MarketElasticity {
        demand: vec![1.0; n],
        supply: vec![0.0; n],
        limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
        blocks: None,
    });
    let mut trade = TradeParams::default();
    trade.speculation[5] = 5.714;
    EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
}

#[test]
#[should_panic(expected = "market elasticities were computed under the default structural")]
fn data_state_start_refuses_elasticities_of_other_structural_parameters() {
    let mut inputs = small_world();
    let n = inputs.n_provinces() * N_GOODS;
    inputs.market_elasticity = Some(MarketElasticity {
        demand: vec![1.0; n],
        supply: vec![0.0; n],
        limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        anchored_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        good_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        nominal_limit: [vec![f64::INFINITY; n], vec![f64::INFINITY; n]],
        stock: std::array::from_fn(|_| std::array::from_fn(|_| vec![f64::INFINITY; n])),
        blocks: None,
    });
    let params = EconParams {
        sigma_demand: EconParams::default().sigma_demand + 0.5,
        ..EconParams::default()
    };
    EconWorld::new(Arc::new(inputs), params, TradeParams::default());
}

#[test]
fn digest_changes_with_inputs() {
    let base = small_world();
    let d = base.digest();
    let mut changed = small_world();
    changed.pops.labour_force[3] += 1.0;
    assert_ne!(changed.digest(), d);
    let mut changed = small_world();
    changed.network.crossings[0].hours += 1.0;
    assert_ne!(changed.digest(), d);
    let mut changed = small_world();
    changed.wedges.tariff[2] = 0.5;
    assert_ne!(changed.digest(), d);

    let (p, t) = (EconParams::default(), TradeParams::default());
    let s = static_digest(&base, &p, &t);
    assert_ne!(static_digest(&changed, &p, &t), s);
    let p2 = EconParams {
        eta: 0.31,
        ..EconParams::default()
    };
    assert_ne!(static_digest(&base, &p2, &t), s);
    let mut t2 = TradeParams::default();
    t2.coverage[2] = 2.5;
    assert_ne!(static_digest(&base, &p, &t2), s);
}

#[test]
fn set_network_rebuilds_the_kernel_and_the_digest() {
    let mut w = world();
    let (digest, island) = (w.digest(), 24 * N_GOODS + 6);
    let before = w.price_index[island];
    let mut net = w.inputs().network.clone();
    w.set_network(net.clone());
    assert_eq!(w.digest(), digest);
    for l in &mut net.crossings {
        l.cost_per_t *= 4.0;
    }
    w.set_network(net.clone());
    assert_ne!(w.digest(), digest);
    assert_eq!(w.inputs().network.crossings, net.crossings);
    let loss = first_crossing(w.kernel().good(6)).inv_loss;
    let base = Kernel::build(&net, &w.inputs().weight, &w.inputs().wedges, w.trade());
    assert_eq!(loss, first_crossing(base.good(6)).inv_loss);
    // the buyer prices of the last E3 stand; at the next refresh the island's machinery,
    // all imported, costs more
    assert_eq!(w.price_index[island], before);
    w.refresh_price_index();
    assert!(w.price_index[island] > before);
    let snapshot = canonical(0, &w);
    let back = decode_canonical_with(&snapshot, |d| w.restore(d))
        .unwrap()
        .1;
    assert_eq!(back.digest(), w.digest());
}

#[test]
#[should_panic(expected = "keep the provinces and gateways")]
fn set_network_keeps_provinces_and_gateways() {
    let mut w = world();
    let mut net = w.inputs().network.clone();
    net.gateway_country.push(0);
    w.set_network(net);
}

#[test]
fn world_end_tick_catches_broken_state() {
    let fresh = world();
    let mut w = fresh.clone();
    w.markets.price[11] = f64::NAN;
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "price bounds");
    let mut w = fresh.clone();
    w.wage[0] = 0.0;
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "price bounds");
    let mut w = fresh.clone();
    w.employed[0] = 1e12;
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "labour");
    let mut w = fresh.clone();
    w.employment[0] = 1e12;
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "labour");
    let mut w = fresh.clone();
    w.markets.inventory[0] += 1.0;
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "inventory");
    let mut w = fresh.clone();
    w.pipeline.push(1, 0, 0, 1.0);
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "transit");
    let mut w = fresh;
    let (g, m) = (w.layout.accounts.gateway[0], w.layout.accounts.mint);
    w.ledger.transfer(TRADE, m, g, 1);
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "gateway clearing");
}

/// #911: every accounting identity `end_tick` checks names its own violation when one is
/// planted on a world that passes: persons beyond births less deaths, income the journal
/// did not credit, money moved between currencies without the financiers, and a government
/// account moved by a flow that is not fiscal.
#[test]
fn end_tick_catches_planted_accounting_violations() {
    let fresh = world();
    fresh.end_tick(0).unwrap();
    let mut w = fresh.clone();
    w.pop_drift = Some((0, 1));
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "cohort conservation");
    let mut w = fresh.clone();
    w.scratch.income_paid[0] += 1;
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "income");

    let nc = fresh.inputs().n_countries();
    let union: Vec<u32> = (0..nc as u32).map(|c| c.saturating_sub(1)).collect();
    let fx = fresh.clone().with_currencies(union);
    fx.end_tick(0).unwrap();
    let mut w = fx.clone();
    let mint = w.currencies.as_ref().unwrap().mint.clone();
    w.ledger.transfer(TRADE, mint[0], mint[1], 1);
    w.ledger.check(0).unwrap();
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "currency money");

    let fiscal = fresh.with_fiscal(government(nc));
    fiscal.end_tick(0).unwrap();
    let mut w = fiscal;
    let (gov, m) = (w.layout.accounts.government[0], w.layout.accounts.mint);
    let opened = w.clone();
    w.ledger.transfer(TRADE, m, gov, 1);
    assert_eq!(w.end_tick(0).unwrap_err().invariant, "budget");
    // after a tick, a tax, a transfer or interest beyond the budget, and a budget never set
    let mut sim = Sim::new(opened, crate::systems::schedule(), crate::systems::SEED);
    sim.run_until(2).unwrap_or_else(|v| panic!("{v}"));
    let ran = sim.world().clone();
    ran.end_tick(2).unwrap();
    for flow in [TAX, GOV_TRANSFER, GOV_INTEREST] {
        let mut w = ran.clone();
        w.ledger.transfer(flow, w.layout.accounts.pop[0], gov, 1);
        assert_eq!(w.end_tick(2).unwrap_err().invariant, "budget");
    }
    let mut w = ran.clone();
    let holders = w.fiscal.as_ref().unwrap().debt_holders[0];
    w.ledger.transfer(GOV_DEBT, gov, holders, 1);
    assert_eq!(w.end_tick(2).unwrap_err().invariant, "budget");
    let mut w = ran;
    w.scratch.fiscal.budgets.clear();
    assert_eq!(w.end_tick(2).unwrap_err().invariant, "budget");
}

/// E3's price refresh begun at T1 (`EconWorld::start_refresh`) equals computing it at E3:
/// a schedule whose demand system discards the begun refresh first, so E3 recomputes it
/// serially, gives the same buyer price index, lead and state hash, bit for bit, each tick.
#[test]
fn a_refresh_begun_at_t1_equals_computing_it_at_e3() {
    use ceteris_core::schedule::{Ctx, Schedule, SystemDef, SystemId};
    fn serial_demand(w: &mut EconWorld, _: &Ctx) {
        if let Some(slot) = w.scratch.refresh.0.take() {
            let parts = Refresh::wait(&slot).expect("background price refresh failed");
            (w.scratch.sourced, w.scratch.columns) = (parts.sourced, parts.columns);
        }
        crate::systems::demand(w)
    }
    let serial = Schedule::new(
        crate::systems::schedule()
            .systems()
            .iter()
            .map(|s| SystemDef {
                id: s.id,
                name: s.name,
                cadence: s.cadence,
                run: if s.id == SystemId(204) {
                    serial_demand
                } else {
                    s.run
                },
            })
            .collect(),
    );
    let mut overlapped = Sim::new(world(), crate::systems::schedule(), crate::systems::SEED);
    let mut computed = Sim::new(world(), serial, crate::systems::SEED);
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    for t in 1..=13 {
        overlapped.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        computed.run_until(t).unwrap_or_else(|v| panic!("{v}"));
        let (a, b) = (overlapped.world(), computed.world());
        assert_eq!(
            bits(&a.price_index),
            bits(&b.price_index),
            "tick {t}: index"
        );
        assert_eq!(
            bits(&a.scratch.lead),
            bits(&b.scratch.lead),
            "tick {t}: lead"
        );
        assert_eq!(overlapped.state_hash(), computed.state_hash(), "tick {t}");
    }
}

/// A world is not built under parameters outside their rules' domains (#1449).
#[test]
#[should_panic(expected = "outside its rule's domain")]
fn a_world_refuses_parameters_outside_their_domains() {
    let params = EconParams {
        sigma_demand: f64::NAN,
        ..EconParams::default()
    };
    EconWorld::new(Arc::new(small_world()), params, TradeParams::default());
}

mod rfc0465;
mod rfc0553;
mod rfc0575;
mod rfc0576;
mod rfc0577;
mod rfc0584;
mod rfc0586;
mod rfc0587;
mod rfc0589;
mod rfc0590;
mod rfc0591;
mod rfc0592;
mod rfc0597;
mod rfc0599;
mod rfc0600;
mod rfc0601;
mod rfc0602;
mod rfc0603;
mod rfc0605;
mod rfc0608;
mod rfc0609;
mod rfc0610;
mod rfc0611;
mod rfc0612;
mod rfc0613;
mod rfc0615;
mod rfc0617;
mod rfc0620;
mod rfc0621;
mod rfc0622;
mod rfc0623;
mod rfc0625;
mod rfc0626;
mod rfc0628;
mod rfc0629;
mod rfc0631;
mod rfc0634;
mod rfc0641;
mod rfc0642;
mod rfc0643;
mod rfc0644;
mod rfc0645;
mod rfc0647;
mod rfc0649;
mod rfc0650;
mod rfc0652;
mod rfc0653;
mod rfc0654;
mod rfc0655;
mod rfc0656;
mod rfc0659;
mod rfc0660;
mod rfc0661;
mod rfc0667;
mod rfc0669;
mod rfc0670;
mod rfc0679;
mod rfc0680;
mod rfc0681;
mod rfc0684;
mod rfc0691;
mod rfc0693;
mod rfc0695;
mod rfc0700;
mod rfc0702;
mod rfc0703;
mod rfc0704;
mod rfc0705;
mod rfc0706;
mod rfc0707;
mod rfc0709;
mod rfc0711;
mod rfc0712;
mod rfc0716;
mod rfc0719;
mod rfc0720;
mod rfc0724;
mod rfc0725;
mod rfc0726;
mod rfc0727;
mod rfc0728;
mod rfc0731;
mod rfc0732;
mod rfc0734;
mod rfc0736;
