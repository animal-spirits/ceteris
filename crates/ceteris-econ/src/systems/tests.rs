use super::{cap_cuts, loss_cap};

/// RFC 0510 (#1485): the econ schedule reaches both cadences. System 243, the order rule's
/// refresh, is quarterly right after 234 and fires at ticks 2, 5, 8, ...; system 223,
/// education, is annual in month 0 before 226, epidemics, and 220 and fires at ticks 0, 12, 24. With the
/// rule on, a run has refreshed once per quarter's end it has passed, and with population on,
/// tick 0 steps the cohorts as `Demography::step` does.
#[test]
fn the_schedule_runs_quarterly_and_annual_systems_on_their_months() {
    use ceteris_core::schedule::Cadence;
    use ceteris_core::sim::Sim;
    let s = super::schedule();
    let ids: Vec<u16> = s.systems().iter().map(|d| d.id.0).collect();
    let at = |id: u16| ids.iter().position(|&x| x == id).expect("system scheduled");
    let def = |id: u16| &s.systems()[at(id)];
    assert_eq!(def(243).cadence, Cadence::Quarterly);
    assert_eq!(at(236), at(234) + 1);
    assert_eq!(at(243), at(236) + 1);
    assert_eq!(def(223).cadence, Cadence::Annual { month: 0 });
    assert_eq!(at(226), at(223) + 1);
    assert_eq!(at(220), at(226) + 1);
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
    let (d, c) = crate::pop::toy(inputs.n_provinces(), inputs.n_countries());
    let mut kernel = c.clone();
    let country: Vec<usize> = (0..inputs.n_provinces())
        .map(|p| inputs.country_of(p))
        .collect();
    d.step_in(&mut kernel, 0, &country, None);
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
fn a_split_in_two_is_the_split() {
    let mut out = Vec::new();
    for total in [0, 1, 7, 100_001, -7, (1 << 53) + 1, i64::MAX, i64::MIN + 1] {
        for f in [0.0, 1e-300, 0.1, 0.5, 0.7, 1.0] {
            split(total, [1.0 - f, f].into_iter(), &mut out);
            assert_eq!(split_two(total, [1.0 - f, f]), out[..], "{total} {f}");
        }
    }
    split(5, [0.0, 0.0].into_iter(), &mut out);
    assert_eq!(split_two(5, [0.0, 0.0]), out[..]);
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
        (u64::MAX, u128::from(u64::MAX), u128::from(u64::MAX) + 5),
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

/// ADR 0103: TFP grows at g_A 2^(-t / h), so at t = h its log multiplier is g_A h / (2 ln 2) and
/// at t = 2h three quarters of the total g_A h / ln 2; the fixed factor does not move (RFC 0596).
#[test]
fn drift_fades_with_half_life() {
    use crate::fixture::small_world;

    let mut inp = small_world();
    let n = inp.n_countries();
    let g: Vec<f64> = (0..n).map(|k| 0.01 * (k as f64 + 1.0)).collect();
    inp.countries.drift_a = g.clone();
    let params = EconParams::default();
    let h = params.drift_half_life;
    for (years, done) in [(h, 0.5), (2.0 * h, 0.75)] {
        let factors = drift_factors(&inp, &params, (12.0 * years) as u32);
        for k in 0..n {
            let [a, l0] = factors[k];
            let ln_alpha = g[k] * h / std::f64::consts::LN_2 * done;
            assert_eq!(l0, 1.0);
            assert!((a.ln() - ln_alpha).abs() < 1e-14, "country {k}: {a}");
        }
    }
    // the rate halves every half-life: the log multiplier's monthly step at t = h is half
    // its step at t = 0
    let step = |t: u32| {
        let (now, next) = (
            drift_factors(&inp, &params, t),
            drift_factors(&inp, &params, t + 1),
        );
        next[0][0].ln() - now[0][0].ln()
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
    inp.countries.drift_a = vec![0.03; n];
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
        // a local good is refilled over months (RFC 0602)
        let pace = if g < N_TRADED { 1.0 } else { LOCAL_REFILL };
        let want = pace * (target * lay.coef[e][g] * plan - held - on_order).max(0.0);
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

/// A world of `inputs` under `econ.fixed_prices` (ADR 0911).
fn fixed_world(inputs: crate::inputs::EconInputs) -> crate::world::EconWorld {
    use ceteris_run::{Edit, EditKind, EditOp, EditSource};
    let mut w = crate::world::EconWorld::new(
        std::sync::Arc::new(inputs),
        crate::params::EconParams::default(),
        ceteris_trade::TradeParams::default(),
    );
    let on = Edit {
        tick: 0,
        source: EditSource::User,
        god: false,
        kind: EditKind::Switch,
        target: "econ.fixed_prices".into(),
        value: 1.0,
        op: EditOp::Set,
        query: None,
    };
    crate::edit::apply_edit(&mut w, &on).unwrap();
    w
}

/// E1 alone at tick 0 on `w` and on `w` lifted: the employment of each, the lifted run's
/// primal.
fn labour_f64_and_dual(w: &crate::world::EconWorld) -> (Vec<f64>, Vec<f64>) {
    use ceteris_core::real::Real;
    let (mut f, mut d) = (w.clone(), w.lift::<ceteris_core::real::Dual<1>>());
    super::drift(&mut f, 0);
    super::labour(&mut f);
    super::drift(&mut d, 0);
    super::labour(&mut d);
    let primal = d.employment.iter().map(|x| x.value()).collect();
    (f.employment, primal)
}

/// Under fixed prices (ADR 0911) a traded market with no demand and no supply anywhere has a
/// stock target of 0 over a floor of 0: its producers' targets are 0 in a gradient run as in
/// `f64`, not the NaN of 0 / 0, which `Dual::max` keeps where `f64::max` drops it.
#[test]
fn a_fixed_price_target_on_a_market_with_no_demand_is_zero_in_a_gradient_run() {
    let mut w = fixed_world(crate::fixture::small_world());
    let ng = w.inputs.n_goods();
    let g = 0;
    assert!(w.trade.coverage[g] > 0.0 && !w.trade.stores(g));
    for i in 0..w.inputs.n_provinces() {
        w.markets.demand[i * ng + g] = 0.0;
        w.markets.supply[i * ng + g] = 0.0;
    }
    let (f, d) = labour_f64_and_dual(&w);
    for (e, (x, y)) in f.iter().zip(&d).enumerate() {
        assert!(y.is_finite() && x == y, "enterprise {e}: {y} vs {x}");
    }
}

/// Under fixed prices (ADR 0911) an enterprise with no production base (VA0 0) produces no
/// share of its market's demand and needs no labour for it: its employment does not rise to
/// the province's labour supply, and the gradient run stays finite.
#[test]
fn a_fixed_price_enterprise_with_no_production_base_needs_no_labour() {
    let mut inputs = crate::fixture::small_world();
    let e0 = 0;
    inputs.enterprises.va0[e0] = 0.0;
    let w = fixed_world(inputs);
    let before = w.employment[e0];
    let (f, d) = labour_f64_and_dual(&w);
    assert!(f[e0] <= before, "{} from {before}", f[e0]);
    for (e, (x, y)) in f.iter().zip(&d).enumerate() {
        assert!(y.is_finite() && x == y, "enterprise {e}: {y} vs {x}");
    }
}

/// Under fixed prices (ADR 0911) the targets are capped by the province's local chain as the
/// wage rule's are (ADR 0266, as RFC 0423 amends it): after three ticks, with local demand
/// cut to a fifth, so local producers make a fifth of what their users need, and no local
/// input in stock, at an employment speed of 1 no enterprise employs more labour than its
/// output of the tick needs (161 did without the cap).
#[test]
fn fixed_price_targets_are_capped_by_the_local_chain() {
    use crate::production::{labour_for_value_added, rho};
    let mut s = ceteris_core::sim::Sim::new(
        fixed_world(crate::fixture::small_world()),
        super::schedule(),
        super::SEED,
    );
    s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
    let w = s.world_mut();
    w.params.eta = 1.0;
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    for (c, d) in w.markets.demand.iter_mut().enumerate() {
        if c % ng >= nt {
            *d *= 0.2;
        }
    }
    // no stock of a local input, so this tick's local output is all there is
    for e in 0..w.inputs.n_enterprises() {
        let a = w.layout.accounts.enterprise[e];
        for k in nt..ng {
            let q = w.ledger.goods(a, k);
            if q > 0.0 {
                w.ledger.destroy(a, k, q);
            }
        }
    }
    s.step().unwrap_or_else(|v| panic!("{v}"));
    let w = s.world();
    let (inp, r) = (&*w.inputs, rho(w.params.sigma_fl));
    let idle: Vec<(usize, f64, f64)> = (0..inp.n_enterprises())
        .filter_map(|e| {
            let (a, l0) = super::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
            let y = w.layout.a_va[e] * w.scratch.produced[e];
            let need = labour_for_value_added(y, a, inp.enterprises.va0[e], l0, inp.ent_s_l(e), r);
            let l = w.employment[e];
            (l > need * (1.0 + 1e-6) + 1e-9).then_some((e, l, need))
        })
        .collect();
    assert!(
        idle.is_empty(),
        "{} idle: {:?}",
        idle.len(),
        &idle[..idle.len().min(5)]
    );
}

/// The local chain is read at the labour targets, before labour supply rations them (RFC 0572
/// D1). Rationing scales a province's targets alike, so with ordinary stocks of local inputs no
/// enterprise of a rationed province holds labour its output does not need, under fixed prices
/// and under the wage rule, at an employment speed of 1.
#[test]
fn a_province_short_of_labour_holds_none_idle_while_local_stocks_last() {
    use crate::production::{labour_for_value_added, rho};
    let ordinary = || {
        crate::world::EconWorld::new(
            std::sync::Arc::new(crate::fixture::small_world()),
            crate::params::EconParams::default(),
            ceteris_trade::TradeParams::default(),
        )
    };
    for fixed in [true, false] {
        let w = if fixed {
            fixed_world(crate::fixture::small_world())
        } else {
            ordinary()
        };
        let mut s = ceteris_core::sim::Sim::new(w, super::schedule(), super::SEED);
        s.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        let w = s.world_mut();
        w.params.eta = 1.0;
        let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
        for c in 0..w.markets.demand.len() {
            if c % ng < nt {
                w.markets.demand[c] *= 3.0;
                if !fixed {
                    w.markets.price[c] *= 1.8;
                }
            }
        }
        s.step().unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        let (inp, r) = (&*w.inputs, rho(w.params.sigma_fl));
        let mut rationed = 0;
        for i in 0..inp.n_provinces() {
            let ents = w.layout.enterprises(i);
            let hired: f64 = ents.clone().map(|e| w.employment[e]).sum();
            if hired < w.layout.labour_supply[i] * (1.0 - 1e-9) {
                continue;
            }
            rationed += 1;
            for e in ents {
                let (a, l0) = super::tech(inp, &w.scratch.drift, &w.scratch.cap, e);
                let va = w.layout.a_va[e] * w.scratch.produced[e];
                let need =
                    labour_for_value_added(va, a, inp.enterprises.va0[e], l0, inp.ent_s_l(e), r);
                let l = w.employment[e];
                assert!(
                    l <= need * (1.0 + 1e-6) + 1e-9,
                    "fixed {fixed}, enterprise {e}: {l} for {need}"
                );
            }
        }
        assert!(
            rationed >= 20,
            "fixed {fixed}: {rationed} provinces rationed"
        );
    }
}

/// RFC 0553 D3: a government purchase is split over the country's provinces by population by
/// the largest remainder, ties to the first province, parts adding up to the total; with no
/// population the last province takes it all, as [`split`] gives it.
#[test]
fn a_government_purchase_is_split_over_provinces_by_largest_remainder() {
    let parts = |total: i64, population: &[f64]| {
        let mut out = Vec::new();
        super::e3_demand::province_split(total, population.iter().copied(), &mut out);
        out
    };
    assert_eq!(parts(3, &[1.0, 3.0, 3.0]), [1, 1, 1]);
    assert_eq!(parts(7, &[0.2, 0.4, 0.36, 0.04]), [1, 3, 3, 0]);
    assert_eq!(parts(10, &[1.0, 1.0, 1.0]), [4, 3, 3]);
    assert_eq!(parts(5, &[0.0, 0.0]), [0, 5]);
    assert_eq!(parts(0, &[2.0, 1.0]), [0, 0]);
    let big = i64::MAX / 3;
    assert_eq!(parts(big, &[1.0, 2.0, 3.0, 5.0]).iter().sum::<i64>(), big);
}

/// RFC 0670: the room beyond the warehouse's own moves with the room and the caps, so that all of the people stay in work
/// when a parameter moves.
#[test]
fn the_tangent_of_the_idle_share_keeps_everyone_in_work() {
    use ceteris_core::real::Dual;
    let dual = |v: f64, d: f64| Dual::<1> { v, d: [d] };
    let base = [10.0, 20.0, 30.0];
    let at = |h: f64| {
        let room = [5.0 + 0.3 * h, 8.0 - 0.1 * h, 1.0 + 0.2 * h];
        let caps = [6.0 + 0.5 * h, 40.0, 50.0 + h];
        super::e1_labour::idle_share(&room, &caps, &base, 40.0)
    };
    let room = [dual(5.0, 0.3), dual(8.0, -0.1), dual(1.0, 0.2)];
    let caps = [dual(6.0, 0.5), dual(40.0, 0.0), dual(50.0, 1.0)];
    let more = super::e1_labour::idle_share(&room, &caps, &base, 40.0);
    assert_eq!(more.v.to_bits(), at(0.0).to_bits());
    let slope = (at(1e-4) - at(-1e-4)) / 2e-4;
    assert!((more.d[0] - slope).abs() < 1e-8, "{} {slope}", more.d[0]);
    // 6 + 0.5 h + 8 - 0.1 h + 1 + 0.2 h + 50 x = 40
    assert!((more.v - 0.5).abs() < 1e-12 && (more.d[0] + 0.012).abs() < 1e-12);
    // enough room, or caps that keep some without work: nothing to fill
    let none = super::e1_labour::idle_share(&room, &caps, &base, 10.0);
    assert_eq!((none.v, none.d[0]), (0.0, 0.0));
    assert_eq!(
        super::e1_labour::idle_share(&room, &caps, &base, 100.0).d[0],
        0.0
    );
}

/// RFC 0684: the work that an enterprise's stocks do not reach for costs nothing this month, whatever its goods are priced at.
#[test]
fn work_without_materials_is_no_spending() {
    let mut w = EconWorld::new(
        Arc::new(crate::fixture::invest_world()),
        EconParams::default(),
        ceteris_trade::TradeParams::default(),
    );
    crate::sections::switch(&mut w, "section.capital", 1.0).unwrap();
    let mut sim = ceteris_core::sim::Sim::new(w, schedule(), SEED);
    sim.run_until(6).unwrap();
    let w = sim.world_mut();
    let n = w.output.len();
    let ng = w.inputs.n_goods();
    let mut need = vec![0.0; ng];
    let e = (0..n)
        .find(|&e| {
            w.capital.as_ref().unwrap().need(e, &mut need);
            need.iter().any(|&x| x > 0.0)
        })
        .expect("an enterprise with work due");
    let g = need.iter().position(|&x| x > 0.0).unwrap();
    let account = w.layout.accounts.enterprise[e];
    let done = |w: &mut EconWorld| {
        w.scratch.work_due = vec![1000.0; n];
        super::e4_distribute::work_done(w)[e]
    };
    for (k, x) in need.iter().enumerate() {
        w.ledger.create(account, k, 2.0 * x);
    }
    assert_eq!(done(w), 1000.0);
    let held = w.ledger.goods(account, g);
    w.ledger.destroy(account, g, held - 0.25 * need[g]);
    assert!((done(w) - 250.0).abs() < 1e-6);
    let held = w.ledger.goods(account, g);
    w.ledger.destroy(account, g, held);
    assert_eq!(done(w), 0.0);
}
