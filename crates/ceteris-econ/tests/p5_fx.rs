//! The exchange-rate rule of system 231 (RFC 0366 build step 4; ADRs 0403 to 0407), called
//! directly on a world so each case sets the financier position and the rates it needs.

use std::sync::Arc;

use ceteris_core::ledger::AccountId;
use ceteris_core::sim::State;
use ceteris_core::snapshot::{canonical, decode_canonical_with};
use ceteris_econ::fixture::small_world;
use ceteris_econ::fx;
use ceteris_econ::monetary::{CentralBank, Policy, Regime, Rule};
use ceteris_econ::redenominate::ZEROS;
use ceteris_econ::sections::switch;
use ceteris_econ::world::{GAIN_OF_A_FREE_FALL, MINT, MONEY_SCALE};
use ceteris_econ::{EconParams, EconWorld};
use ceteris_trade::TradeParams;

const RULE: Rule = Rule {
    r_star: 0.02,
    a_pi: 0.5,
    a_y: 0.5,
    pi_star: 0.02,
    lower_bound: 0.0,
};

/// Countries 0 and 1 share currency 1, 3 floats alone as currency 2; country 2 is the largest,
/// so currency 0 is the numeraire.
fn world(gamma: f64) -> EconWorld {
    let w = EconWorld::new(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    )
    .with_currencies(vec![1, 1, 0, 2])
    .with_fx(gamma, 12.0);
    assert_eq!(w.currencies.as_ref().expect("on").numeraire, 0);
    w
}

/// `w` with policy rates `annual`, every target 0: no currency has a price trend to take off them (RFC 0606).
fn with_rates(mut w: EconWorld, annual: [f64; 4]) -> EconWorld {
    let rule = Rule {
        pi_star: 0.0,
        ..RULE
    };
    let mut p = Policy::floating(4, rule);
    p.rates = annual.to_vec();
    w.monetary = Some(p);
    w
}

/// The financier of currency `c` holds `minor` of it, taken from the mint.
fn sell(w: &mut EconWorld, c: usize, minor: i64) {
    let cur = w.currencies.as_ref().expect("on");
    let (fin, mint) = (cur.financier[c], cur.mint[c]);
    w.ledger.transfer(MINT, mint, fin, minor);
}

fn e(w: &EconWorld) -> Vec<f64> {
    w.currencies.as_ref().expect("on").e.clone()
}

#[test]
fn uip_holds_exactly_without_risk_bearing_cost() {
    let mut w = with_rates(world(0.0), [0.06, 0.0, 0.024, 0.0]);
    sell(&mut w, 1, 5_000_000_000);
    fx::step(&mut w);
    // e is numeraire per unit of c: a stance 3.6 points tighter than the numeraire's, none of it a surprise
    let earn = |points: f64| libm::exp(fx::RULE_MONTHS * points / 1200.0);
    assert!(close(e(&w)[1], earn(3.6)), "{:?}", e(&w));
    assert_eq!(e(&w)[0], 1.0);
    assert!(close(e(&w)[2], earn(-2.4)), "{:?}", e(&w));
}

/// RFC 0624: a surprise rise of a point strengthens the currency by 2.45% at once, the median of the event studies, and a point
/// that the rule adds by 0.4%. A rate that only makes up for a higher neutral rate moves nothing.
#[test]
fn a_point_of_surprise_moves_the_currency_as_in_the_event_studies() {
    let rate = |own: f64, r_star: f64, surprise: f64| {
        // before a surprise the bank is where its rule wants it
        let mut w = with_rates(world(0.0), [own - surprise, 0.0, 0.02, 0.02]);
        let p = w.monetary.as_mut().expect("monetary");
        p.banks[0].regime = Regime::Float(Rule {
            r_star,
            pi_star: 0.0,
            ..RULE
        });
        if surprise != 0.0 {
            p.shock(0, surprise);
            // the first step takes the base
            for _ in 0..2 {
                p.step(&[1.0; 4], &[1.0; 4], &[1.0; 4]);
            }
            assert!((p.rates[0] - own).abs() < 1e-15);
        }
        fx::step(&mut w);
        e(&w)[1]
    };
    assert!((libm::log(rate(0.03, 0.02, 0.01)) - 0.0245).abs() < 1e-12);
    assert!((libm::log(rate(0.03, 0.02, 0.0)) - 0.004).abs() < 1e-12);
    assert_eq!(rate(0.05, 0.05, 0.0), 1.0);
}

/// A currency whose prices have a trend 6 points a year above the numeraire's, and a rate as much higher, trades at its
/// expectation: the trend is not a gain on holding it (RFC 0606).
#[test]
fn a_higher_target_alone_moves_no_rate() {
    let mut w = with_rates(world(0.0), [0.0625, 0.0, 0.0, 0.0]);
    let banks = &mut w.monetary.as_mut().expect("monetary").banks;
    banks[0].regime = Regime::Float(Rule {
        pi_star: 0.0625,
        ..RULE
    });
    fx::step(&mut w);
    assert_eq!(e(&w), [1.0; 3]);
}

#[test]
fn a_policy_rate_rise_moves_the_rate_along_the_differential() {
    // ADR 0228: a rise appreciates on impact, then the rate returns with the stance.
    // `rise` months at the higher own rate, then back to the numeraire's rate.
    let path = |i_c: f64, rise: usize| {
        let mut w = with_rates(world(0.0), [0.024, 0.0, 0.024, 0.0]);
        (0..6)
            .map(|t| {
                if t < rise {
                    w.monetary.as_mut().expect("m").rates[0] = i_c;
                } else {
                    w.monetary.as_mut().expect("m").rates[0] = 0.024;
                }
                fx::step(&mut w);
                e(&w)[1]
            })
            .collect::<Vec<_>>()
    };
    let (low, high) = (path(0.03, 1), path(0.06, 1));
    assert!(high[0] > low[0] && low[0] > 1.0, "{low:?} {high:?}");
    // the expectation leaves out what the stance adds (RFC 0624), so the rate is back once the stance is
    assert!(high[1..].iter().all(|&e| close(e, 1.0)), "{high:?}");
    // at equal rates nothing moves
    assert!(path(0.024, 6).iter().all(|&e| e == 1.0));
}

/// The financier of currency `c` is short `share` of the currency's annual nominal output Y_c
/// (RFC 0498; Y_c(0) at the data state), so Gamma_c Q_c = -`share` at P184 = 1.
fn short(w: &mut EconWorld, c: usize, share: f64) {
    let y = fx::nominal_output(w)[c];
    let unit = (1.0 / ceteris_econ::world::to_numeraire_wide(1)).round();
    sell(w, c, -((share * y * unit).round() as i64));
}

fn close(got: f64, want: f64) -> bool {
    (got - want).abs() <= 1e-9 * want.abs()
}

#[test]
fn a_surplus_position_appreciates_by_its_log_premium() {
    let mut w = world(1.0);
    short(&mut w, 2, 0.5);
    fx::step(&mut w);
    let e = e(&w)[2];
    assert!(close(e, libm::exp(0.5)), "{e}");
}

/// RFC 0496 D1: to first order in Gamma_c Q_c the rule is ADR 0622's, m / (1 + Gamma_c Q_c) at
/// zero policy rates; the two differ by about half the square of the position.
#[test]
fn near_a_zero_position_the_rule_is_adr_0622s_to_first_order() {
    for x in [-0.02, -0.005, 0.005, 0.02] {
        let mut w = world(1.0);
        short(&mut w, 2, -x);
        fx::step(&mut w);
        let (new, old) = (e(&w)[2], 1.0 / (1.0 + x));
        assert!(
            (new - old).abs() <= 0.55 * x * x,
            "{x}: {new} against {old}"
        );
        assert!(
            (new - old).abs() >= 0.45 * x * x,
            "{x}: {new} against {old}"
        );
    }
}

/// The position ADR 0622's rule had no positive rate for (#1188): short its annual base output
/// or more, at or past that rule's pole.
#[test]
fn a_surplus_position_past_the_old_pole_has_a_positive_rate() {
    for share in [1.0, 1.5, 5.0, 50.0, 600.0] {
        let mut w = world(1.0);
        short(&mut w, 2, share);
        fx::step(&mut w);
        let e = e(&w)[2];
        assert!(e.is_finite() && close(e, libm::exp(share)), "{share}: {e}");
    }
    // and a deficit of any size keeps it above zero
    for share in [1.0, 50.0, 600.0] {
        let mut w = world(1.0);
        short(&mut w, 2, -share);
        fx::step(&mut w);
        let e = e(&w)[2];
        assert!(e > 0.0 && close(e, libm::exp(-share)), "{share}: {e}");
    }
}

/// What is left to refuse is a rate f64 cannot hold: a position of some 700 years of base
/// output or more.
#[test]
#[should_panic(expected = "outside the f64 range of the rate rule")]
fn a_rate_outside_f64_is_refused() {
    let mut w = world(1.0);
    short(&mut w, 2, 800.0);
    fx::step(&mut w);
}

/// The state the full pack reached in member seed 5 of the policy-shock gate run (#1188,
/// main 939ad4d): currency 84 with e 5.976 and m 1.587 and a short position that ADR 0622's
/// rule valued at Gamma_c Q_c = -1.396, past its pole at -1.1218 (the numeraire's rate at
/// 0.1218 a month, as there), and priced at -5.79. The position is 1.396 / 5.976 = 0.2336 of
/// annual base output: at equal stances the rate is positive and is the expectation times the premium.
#[test]
fn the_full_packs_position_past_the_old_pole_has_a_positive_rate() {
    let (e_last, m_last, gq_old) = (5.976_266_626_026_367_5, 1.587_233_607_273_316_2, 1.396);
    let mut w = world(1.0);
    short(&mut w, 2, gq_old / e_last);
    let cur = w.currencies.as_mut().expect("on");
    (cur.e[2], cur.m[2]) = (e_last, m_last);
    // ADR 0622's rule on this state
    let old = fx::rate(m_last, 0.0, 1.0, 0.0) / (1.0 + 0.121_849_730_113_062_8 - gq_old);
    assert!(old < 0.0, "{old}");
    fx::step(&mut w);
    let e = e(&w)[2];
    let want = m_last * libm::exp(gq_old / e_last);
    assert!(e > 0.0 && close(e, want), "{e} against {want}");
}

/// RFC 0496 D2: the position enters at base parity, so the rate does not read its own last
/// value.
#[test]
fn the_rate_does_not_read_its_own_last_value() {
    let run = |e_last: f64| {
        let mut w = world(1.0);
        short(&mut w, 2, 0.3);
        w.currencies.as_mut().expect("on").e[2] = e_last;
        fx::step(&mut w);
        e(&w)[2]
    };
    assert_eq!(run(1.0), run(6.0));
}

/// A position held at 40% of annual base output carried ADR 0622's rule to its pole in three
/// months with no further trade, the rate feeding its own premium. Held now, the premium is a
/// fixed point: each month the rate stands at the same multiple exp(0.4) of its expectation,
/// so it rises at a constant rate, (1 - 2^(-1/12)) (exp(0.4) - 1) a month, and stays finite
/// over a 1,500-month run. (No rule that charges a held position a premium has a fixed rate
/// under ADR 0405's expectation at equal policy rates: the expectation follows the rate.)
#[test]
fn a_held_surplus_position_has_a_fixed_premium_and_a_finite_rate() {
    let mut w = world(1.0);
    short(&mut w, 2, 0.4);
    let growth = 1.0 + (1.0 - libm::exp2(-1.0 / 12.0)) * (libm::exp(0.4) - 1.0);
    let mut last = 1.0;
    for t in 0..1500 {
        let m = w.currencies.as_ref().expect("on").m[2];
        fx::step(&mut w);
        let e = e(&w)[2];
        assert!(
            e.is_finite() && close(e / m, libm::exp(0.4)),
            "{t}: {e} on {m}"
        );
        if t > 0 {
            assert!(close(e / last, growth), "{t}: {}", e / last);
        }
        last = e;
    }
    // back at a zero position the rate stops where it is
    short(&mut w, 2, -0.4);
    let cur = w.currencies.as_mut().expect("on");
    cur.m[2] = cur.e[2];
    fx::step(&mut w);
    assert_eq!(e(&w)[2], last);
}

/// RFC 0636: where central banks set rates, a currency whose prices rise by a tenth is expected to lose half of that in three
/// years, and a held position moves it once and for all.
#[test]
fn a_dear_currency_is_expected_back_in_line_with_prices() {
    let mut w = with_rates(world(1.0), [0.02; 4]);
    w.currencies.as_mut().expect("on").price_level[2] *= 1.1;
    for _ in 0..36 {
        fx::step(&mut w);
    }
    let m = w.currencies.as_ref().expect("on").m[2];
    assert!(close(m, 0.5 + 0.5 / 1.1), "{m}");
    short(&mut w, 2, 0.4);
    for _ in 0..1500 {
        fx::step(&mut w);
    }
    assert!(close(e(&w)[2], libm::exp(0.4) / 1.1), "{:?}", e(&w));
}

/// A month in which every price of currency 2 rises by `k`, to `level`, as its bank and the expectations see it.
fn a_month_of_rises(w: &mut EconWorld, level: &mut f64, k: f64) {
    *level *= k;
    inflate(w, 2, k);
    let of_country = &w.currencies.as_ref().expect("on").of_country;
    let rises: Vec<bool> = of_country.iter().map(|&c| c == 2).collect();
    let ng = w.inputs().n_goods();
    for i in 0..w.inputs().n_provinces() {
        if rises[w.inputs().country_of(i)] {
            let paid = &mut w.price_index[i * ng..(i + 1) * ng];
            paid.iter_mut().for_each(|p| *p *= k);
        }
    }
    if let Some(policy) = &mut w.monetary {
        let levels: Vec<f64> = (rises.iter())
            .map(|&r| if r { *level } else { 1.0 })
            .collect();
        policy.step(&levels, &[1.0; 4], &[1.0; 4]);
    }
    w.update_expectation();
}

/// RFC 0683: once prices have risen by 40% in a year the currency falls as they rise, so what it is too dear by is less than that
/// year and comes back with P272. Without central banks it doesn't read prices.
#[test]
fn a_currency_falls_with_its_prices_once_they_rise_fast() {
    for k in [1.05, 1.1, 1.5] {
        let too_dear = |mut w: EconWorld| {
            w.rebase_price_level();
            let mut level = 1.0;
            a_month_of_rises(&mut w, &mut level, 1.0);
            let mut gaps = Vec::new();
            for _ in 0..60 {
                a_month_of_rises(&mut w, &mut level, k);
                fx::step(&mut w);
                // the expected rate, which the bank's stance does not move
                gaps.push(libm::log(w.currencies.as_ref().expect("on").m[2] * level));
            }
            gaps
        };
        let gaps = too_dear(with_rates(world(1.0), [0.02; 4]));
        let most = gaps.iter().copied().fold(0.0, f64::max);
        assert!(most < libm::log(1.4) + 2.0 * libm::log(k), "{k}: {most}");
        // at 50% a month the first month is past the line, and nothing is left out of line
        assert!(gaps[59] < 0.6 * gaps[23] + 1e-9, "{k}: {}", gaps[59]);
        let alone = too_dear(world(1.0));
        assert!((alone[59] - 60.0 * libm::log(k)).abs() < 1e-6);
    }
}

/// RFC 0683: once a country's prices have risen by more than 40% in a year, people learn its inflation at P324, and at P45 again
/// a year after its prices stop. The other countries stay at P45.
#[test]
fn people_learn_faster_while_a_currency_falls_freely() {
    let mut w = with_rates(world(1.0), [0.02; 4]);
    w.rebase_price_level();
    let mut level = 1.0;
    let expected = |w: &EconWorld| {
        let cur = w.currencies.as_ref().expect("on");
        cur.expected_inflation.clone()
    };
    let slow = TradeParams::default().expectation_gain;
    a_month_of_rises(&mut w, &mut level, 1.0);
    for t in 1..=60 {
        // 5% a month passes 40% in the seventh month
        let k = if t <= 24 { 1.05 } else { 1.0 };
        let before = expected(&w);
        a_month_of_rises(&mut w, &mut level, k);
        let after = expected(&w);
        assert_eq!(before[..2], after[..2]);
        let gain = (after[2] - before[2]) / (libm::log(k) - before[2]);
        // the year still holds more than 40% five months after prices stop
        let free = (7..=24 + 5).contains(&t);
        let want = if free { GAIN_OF_A_FREE_FALL } else { slow };
        assert!((gain - want).abs() < 1e-9, "month {t}: {gain}");
    }
}

/// RFC 0636: trade that takes 30.6 months to go half the way brings a currency back after a shock to its position. With an
/// expectation that follows the rate over 12 months the same loop swings ever wider.
#[test]
fn a_currency_settles_when_trade_is_slow() {
    let mut w = with_rates(world(1.0), [0.02; 4]);
    short(&mut w, 2, 0.1);
    let rho = 1.0 - libm::exp2(-1.0 / 30.6);
    let mut seen = 0.0;
    for _ in 0..600 {
        fx::step(&mut w);
        seen += rho * (libm::log(e(&w)[2]) - seen);
        // a rate 1% too high costs 0.1% of a year's output a month in lost trade
        short(&mut w, 2, -0.1 * seen);
    }
    assert!(libm::log(e(&w)[2]).abs() < 1e-3, "{:?}", e(&w));
}

/// RFC 0694: where parity moves, a currency that starts dear comes back only in part, as what it was dear by counts among the real
/// rates of the last 20 years.
#[test]
fn a_moving_parity_keeps_part_of_a_real_change() {
    let kept = |on: bool| {
        let mut w = with_rates(world(1.0), [0.02; 4]);
        w.moving_parity = on;
        w.currencies.as_mut().expect("on").m[2] = 1.02;
        for _ in 0..1200 {
            fx::step(&mut w);
        }
        libm::log(e(&w)[2]) / libm::log(1.02)
    };
    // parity goes 1/P333 of the way to the rate a month, and the rate 1 - 2^(-1/P272) of the way to parity
    let (up, down) = (
        1.0 / fx::PARITY_AGE,
        1.0 - libm::exp2(-1.0 / fx::PARITY_HALF_LIFE),
    );
    assert!(
        (kept(true) / (up / (up + down)) - 1.0).abs() < 0.005,
        "{}",
        kept(true)
    );
    assert!(kept(false).abs() < 1e-6);
}

/// RFC 0694: a deficit that lasts moves the currency on where parity moves, and by its premium alone where it does not.
#[test]
fn a_lasting_deficit_moves_a_moving_parity_on() {
    let rate = |on: bool, months: u32| {
        let mut w = with_rates(world(1.0), [0.02; 4]);
        w.moving_parity = on;
        short(&mut w, 2, 0.01);
        for _ in 0..months {
            fx::step(&mut w);
        }
        libm::log(e(&w)[2])
    };
    assert!((rate(false, 480) / rate(false, 240) - 1.0).abs() < 0.02);
    assert!(rate(true, 480) / rate(true, 240) > 1.5);
}

/// RFC 0694: both sections go on in a restored run as if it had not stopped, and a parity needs currencies.
#[test]
fn moving_parity_and_fading_transfers_survive_a_snapshot() {
    let on = [
        "section.moving_parity",
        "section.fading_transfers",
        "section.slow_farms",
        "section.slow_layoffs",
    ];
    let mut w = world(1.0);
    for s in on {
        switch(&mut w, s, 1.0).unwrap();
    }
    w.transfer_fade = Some(0.7);
    w.currencies.as_mut().expect("on").m[2] = 1.2;
    fx::step(&mut w);
    let bytes = canonical(1, &w);
    let (_, back) = decode_canonical_with(&bytes, |d| w.restore(d)).unwrap();
    assert!(back.moving_parity && back.slow_farms && back.slow_layoffs);
    assert_eq!(back.transfer_fade, Some(0.7));
    let next = |mut w: EconWorld| {
        fx::step(&mut w);
        canonical(2, &w)
    };
    assert_eq!(next(w), next(back));
    let mut bare = EconWorld::new(
        Arc::new(small_world()),
        EconParams::default(),
        TradeParams::default(),
    );
    assert!(switch(&mut bare, on[0], 1.0).is_err());
}

/// Annual base value added Y_c(0) of currency `c`'s countries, from the inputs.
fn base_output(w: &EconWorld, c: usize) -> f64 {
    let inp = w.inputs();
    let cur = w.currencies.as_ref().expect("on");
    (0..inp.n_enterprises())
        .filter(|&e| {
            let k = inp.country_of(inp.enterprises.province[e] as usize);
            cur.of_country[k] as usize == c
        })
        .map(|e| 12.0 * inp.enterprises.va0[e])
        .sum()
}

/// `share` of currency `c`'s annual base output in minor units, a balance fixed in its units.
fn short_minor(w: &EconWorld, c: usize, share: f64) -> i64 {
    let unit = (1.0 / ceteris_econ::world::to_numeraire_wide(1)).round();
    (share * base_output(w, c) * unit).round() as i64
}

/// Every posted price of currency `c`'s countries times `k`.
fn inflate(w: &mut EconWorld, c: usize, k: f64) {
    let (np, ng) = (w.inputs().n_provinces(), w.inputs().n_goods());
    for i in 0..np {
        let country = w.inputs().country_of(i);
        if w.currencies.as_ref().expect("on").of_country[country] as usize == c {
            for p in &mut w.markets.price[i * ng..(i + 1) * ng] {
                *p *= k;
            }
        }
    }
}

/// RFC 0498 D1 and D2: at the data state Y_c is the annual base value added of the currency's
/// countries, so Gamma_c is P184 / Y_c(0) there, whatever the countries' price levels.
#[test]
fn at_the_data_state_the_scale_is_annual_base_value_added() {
    let w = world(1.0);
    let y = fx::nominal_output(&w);
    for (c, y) in y.iter().enumerate() {
        assert_eq!(*y, base_output(&w, c), "currency {c}");
    }
    let mut inp = small_world();
    inp.set_price_levels(vec![1.0, 0.5, 2.0, 0.25], &TradeParams::default());
    let w = EconWorld::new(Arc::new(inp), EconParams::default(), TradeParams::default())
        .with_currencies(vec![1, 1, 0, 2])
        .with_fx(1.0, 12.0);
    let y = fx::nominal_output(&w);
    for (c, y) in y.iter().enumerate() {
        let want = base_output(&w, c);
        assert!((y - want).abs() <= 1e-12 * want, "currency {c}: {y} {want}");
    }
}

/// RFC 0498 D1: prices and the balance times k, a redenomination or a past inflation with the
/// real position unchanged, leave the premium where it was. At base parity it was k times
/// larger.
#[test]
fn a_redenomination_leaves_the_premium_unchanged() {
    for k in [2.0, 100.0] {
        let mut w = world(1.0);
        let q = short_minor(&w, 2, 0.3);
        inflate(&mut w, 2, k);
        sell(&mut w, 2, -((q as f64 * k) as i64));
        fx::step(&mut w);
        let e = e(&w)[2];
        assert!(close(e, libm::exp(0.3)), "{k}: {e}");
    }
}

/// RFC 0498 D1: the same balance after the currency's prices doubled is half the share of
/// nominal output, and the premium halves; another currency's prices do not enter.
#[test]
fn own_inflation_shrinks_the_premium_of_a_fixed_balance() {
    let mut w = world(1.0);
    let q = short_minor(&w, 2, 0.3);
    inflate(&mut w, 2, 2.0);
    inflate(&mut w, 1, 5.0);
    sell(&mut w, 2, -q);
    fx::step(&mut w);
    let e = e(&w)[2];
    assert!(close(e, libm::exp(0.15)), "{e}");
}

/// RFC 0498 D1: potential output twice the base halves the premium of the same balance, and
/// employment, which potential does not read, leaves it where it is.
#[test]
fn potential_growth_shrinks_the_premium_and_employment_does_not_enter() {
    let run = |growth: f64, employment: f64| {
        let mut w = world(1.0);
        let q = short_minor(&w, 2, 0.3);
        w.scratch.drift[3][0] = growth;
        for l in &mut w.employment {
            *l *= employment;
        }
        sell(&mut w, 2, -q);
        fx::step(&mut w);
        e(&w)[2]
    };
    assert!(close(run(2.0, 1.0), libm::exp(0.15)), "{}", run(2.0, 1.0));
    assert_eq!(run(1.0, 0.5), run(1.0, 1.0));
    assert!(close(run(1.0, 0.5), libm::exp(0.3)));
}

/// An area with no nominal output has no scale for P184, and the run stops by name.
#[test]
#[should_panic(expected = "no scale for P184")]
fn a_currency_without_nominal_output_is_refused() {
    let mut w = world(1.0);
    inflate(&mut w, 2, 0.0);
    fx::step(&mut w);
}

#[test]
fn a_deficit_depreciates_and_a_surplus_appreciates() {
    let mut w = world(1.0);
    sell(&mut w, 1, 1_000_000_000_000);
    sell(&mut w, 2, -1_000_000_000_000);
    fx::step(&mut w);
    let e = e(&w);
    assert!(e[1] < 1.0 && e[2] > 1.0, "{e:?}");
    assert_eq!(e[0], 1.0);
    let cur = w.currencies.as_ref().expect("on");
    assert!(cur.balances(&w.ledger).iter().all(|&b| b == 0));
}

#[test]
fn the_deficit_closes_as_the_position_returns_to_zero() {
    let mut w = world(1.0);
    sell(&mut w, 1, 1_000_000_000_000);
    fx::step(&mut w);
    let deep = e(&w)[1];
    let fin = w.currencies.as_ref().expect("on").financier[1];
    let held = w.ledger.money_wide(fin) as i64;
    let mint = w.currencies.as_ref().expect("on").mint[1];
    w.ledger.transfer(MINT, fin, mint, held);
    for _ in 0..24 {
        fx::step(&mut w);
    }
    assert!((e(&w)[1] - 1.0).abs() < (deep - 1.0).abs());
}

fn peg(w: &mut EconWorld, reserves: i64) {
    let regime = Regime::HardPeg {
        anchor: 2,
        fallback: RULE,
    };
    let p = w.monetary.as_mut().expect("monetary");
    p.banks[3] = CentralBank {
        regime,
        short_term_external_debt: 1.0,
    };
    w.endow_reserves(3, reserves);
}

/// Every currency's accounts sum to zero.
fn balanced(w: &EconWorld) -> bool {
    let cur = w.currencies.as_ref().expect("on");
    cur.balances(&w.ledger).iter().all(|&b| b == 0)
}

/// Country 3 pegs currency 2 to the numeraire at parity 1, so both legs of each trade are equal.
#[test]
fn a_peg_trades_the_position_against_its_reserves_then_breaks() {
    let mut w = with_rates(world(1.0), [0.024, 0.024, 0.024, 0.024]);
    let reserves = 10_000;
    peg(&mut w, reserves);
    let cur = w.currencies.as_ref().expect("on");
    let (res, fin, numeraire) = (cur.reserve[2], cur.financier[2], cur.financier[0]);
    let moved = 4_000;
    sell(&mut w, 2, moved);
    fx::step(&mut w);
    assert_eq!(e(&w)[2], 1.0);
    assert_eq!(w.ledger.money_wide(fin), 0);
    assert_eq!(w.ledger.money_wide(res), i128::from(reserves - moved));
    assert_eq!(w.ledger.money_wide(numeraire), i128::from(moved));
    assert!(balanced(&w));

    // an inflow: the bank sells its currency and buys reserves
    let mint = w.currencies.as_ref().expect("on").mint[2];
    w.ledger.transfer(MINT, fin, mint, moved);
    fx::step(&mut w);
    assert_eq!(e(&w)[2], 1.0);
    assert_eq!(w.ledger.money_wide(res), i128::from(reserves));
    assert!(balanced(&w));

    // an outflow beyond the reserves: the bank sells what is left, then floats
    sell(&mut w, 2, 4 * moved);
    fx::step(&mut w);
    let p = w.monetary.as_ref().expect("m");
    assert_eq!(p.banks[3].regime, Regime::Float(RULE));
    assert_eq!(w.ledger.money_wide(res), 0);
    assert_eq!(w.ledger.money_wide(fin), i128::from(4 * moved - reserves));
    assert!(e(&w)[2] < 1.0);
    assert!(balanced(&w));
}

/// RFC 0701: where parity moves, the market expects a currency whose bank ran out of reserves at P344 below the rate it held, and
/// prices alone don't bring it back up.
#[test]
fn a_peg_that_breaks_starts_its_float_cheaper() {
    let rate = |moving: bool, months: usize| {
        let mut w = with_rates(world(1.0), [0.024; 4]);
        w.moving_parity = moving;
        peg(&mut w, 0);
        sell(&mut w, 2, 1);
        for _ in 0..months {
            fx::step(&mut w);
        }
        e(&w)[2]
    };
    for months in [1, 24] {
        let cheaper = libm::log(rate(false, months) / rate(true, months));
        assert!(
            (cheaper - fx::BROKEN_PEG).abs() < 1e-3,
            "{months}: {cheaper}"
        );
    }
}

/// Near 2^53 a defence the f64 test passes can cost one unit more than the reserves hold: the
/// bank then sells what it holds and floats, and its reserves never go negative (#1203 review).
#[test]
fn a_peg_never_spends_more_reserves_than_it_holds() {
    let mut w = with_rates(world(1.0), [0.024, 0.024, 0.024, 0.024]);
    let reserves = 9_007_199_254_740_995;
    peg(&mut w, reserves);
    let res = w.currencies.as_ref().expect("on").reserve[2];
    sell(&mut w, 2, reserves + 1);
    fx::step(&mut w);
    // one unit can stay: the odd balance has no f64 of its own
    assert!((0..=1).contains(&w.ledger.money_wide(res)));
    let p = w.monetary.as_ref().expect("m");
    assert_eq!(p.banks[3].regime, Regime::Float(RULE));
    assert!(balanced(&w));
}

#[test]
fn rates_and_expectations_survive_a_snapshot() {
    let mut w = with_rates(world(1.0), [0.06, 0.03, 0.024, 0.0]);
    sell(&mut w, 1, 1_000_000_000_000);
    for _ in 0..3 {
        fx::step(&mut w);
    }
    let bytes = canonical(7, &w);
    let fresh = world(1.0);
    let (_, back) = decode_canonical_with(&bytes, |d| State::restore(&fresh, d)).expect("decodes");
    assert_eq!(back.currencies, w.currencies);
    assert!(back.currencies.as_ref().expect("on").fx.is_some());
    assert_eq!(canonical(7, &back), bytes);
}

/// RFC 0686: a currency drops three zeros in the month after its prices pass a hundred times the opening's: its prices and its
/// balances are a thousandth, its rate a thousand times the old one, and the month's journal has the change. The numeraire never does.
#[test]
fn a_currency_drops_zeros_when_its_prices_run_away() {
    let mut w = with_rates(world(1.0), [0.02; 4]);
    w.rebase_price_level();
    let mut level = 1.0;
    a_month_of_rises(&mut w, &mut level, 99.9);
    let before = w.clone();
    w.begin_tick();
    assert_eq!(w.currencies, before.currencies);
    a_month_of_rises(&mut w, &mut level, 1.01);
    assert_eq!(w.due_to_drop_zeros(), [2]);
    let before = w.clone();
    w.begin_tick();
    let (old, new) = (
        before.currencies.as_ref().unwrap(),
        w.currencies.as_ref().unwrap(),
    );
    assert_eq!(new.price_level[2], old.price_level[2] / ZEROS);
    assert_eq!((new.e[2], new.m[2]), (old.e[2] * ZEROS, old.m[2] * ZEROS));
    assert_eq!(
        (&new.e[..2], &new.price_level[..2]),
        (&old.e[..2], &old.price_level[..2])
    );
    assert!(balanced(&w));
    let mut moved = 0;
    for k in 0..w.ledger.n_accounts() {
        let (was, is) = (
            before.ledger.money_wide(AccountId(k as u32)),
            w.ledger.money_wide(AccountId(k as u32)),
        );
        if old.of_account[k] != 2 {
            assert_eq!(was, is);
        } else if AccountId(k as u32) != old.mint[2] {
            assert!((was as f64 / ZEROS - is as f64).abs() <= 0.5, "{was} {is}");
            moved += usize::from(was != is);
        }
    }
    let entries = w
        .ledger
        .journal()
        .iter()
        .filter(|e| e.flow == MONEY_SCALE)
        .count();
    assert!(moved > 0 && entries >= moved, "{moved} {entries}");
    assert!(w.due_to_drop_zeros().is_empty());
    w.currencies.as_mut().unwrap().price_level[0] *= 2.0 * ZEROS;
    assert!(w.due_to_drop_zeros().is_empty());
}
