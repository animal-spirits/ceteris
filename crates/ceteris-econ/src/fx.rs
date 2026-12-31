//! System 231, the exchange-rate rule of the external-balance closure (ADR 0228, RFC 0366,
//! ADRs 0403 to 0407; `specs/money/SPEC.md`, P5a). Off unless `EconWorld::with_fx` set P184 and
//! P185.
//!
//! e_c(t) = m_c(t-1) exp(g_c - g* - Gamma_c Q_c(t)), with e_c numeraire per unit of c and g_c what the
//! stance of c's bank is expected to earn, g* the numeraire's ([`pull`], RFC 0624): the stance is the policy rate
//! less inflation less the neutral rate, a year, and the part of it that is a surprise lasts longer than the
//! rule's answer to inflation and slack ([`SURPRISE_MONTHS`], [`RULE_MONTHS`]);
//! Q_c = q_c the financier's balance of c in c's own units, Gamma_c = Gamma / Y_c(t) with Y_c(t)
//! the area's annual potential output at this tick's posted prices ([`nominal_output`], RFC
//! 0498), so Gamma_c Q_c is the position as a share of the area's nominal output and a
//! redenomination leaves it where it is; m_c is the expectation of the rate at equal stances and a closed position, which goes
//! back to purchasing power with a half-life of P272 where central banks set rates (RFC 0636), moves with prices while a currency
//! falls freely ([`follow_prices`], RFC 0683), and follows the rate itself with a half-life of P185 where no bank sets rates. The financier's expected log
//! excess return on holding c, g_c - g* + ln(m_c / e_c), equals Gamma_c Q_c (RFCs 0496 and 0624). ADR
//! 0622's rule has the excess return ln(1 + Gamma_c q_c e_c(t-1) / (1 + i*)), so the two agree to
//! first order in Gamma_c Q_c only at equal stances and where i* = 0 and e_c(t-1) = e_c(0). The rate is positive at every
//! position and does not read its own last value. Without monetary policy every stance is 0.

use ceteris_core::ledger::{AccountId, Flow, Ledger};
use rayon::prelude::*;

use crate::currency::Currencies;
use crate::monetary::{Policy, Regime};
use ceteris_core::real::Real;

use crate::world::{EconWorld, RESERVES, to_numeraire_wide};

/// P264, the months that a surprise by the bank is expected to last: a surprise rise of the policy rate by a point strengthens the
/// currency by 2.45% within the half hour, the median of the countries of IMF working paper 26/18, and 12 times that over the
/// point is 29.4 months (RFC 0624).
pub const SURPRISE_MONTHS: f64 = 29.4;

/// P265, the months that the bank's answer to inflation and slack is expected to last: news of a point more inflation strengthens
/// the currency by 0.2% (Clarida and Waldman 2008), and Taylor's rule answers it with half a point above inflation, so 0.2 times
/// 12 over 0.5 is 4.8 months (RFC 0624).
pub const RULE_MONTHS: f64 = 4.8;

/// P272, the months in which a rate out of line with prices is expected to go half the way back: three years, for ten currencies
/// against the dollar from 1975 to 2017 (Ca' Zorzi and Rubaszek 2020; RFC 0636).
pub const PARITY_HALF_LIFE: f64 = 36.0;

/// P333, the mean age in months of the real rates whose average counts as parity under `section.moving_parity`: that of the 20
/// years with which forecasts beat no change for eight currencies of nine (Ca' Zorzi, Muck and Rubaszek 2016; RFC 0694).
pub const PARITY_AGE: f64 = 120.0;

/// P344, how far below the rate that it held the market expects the currency of a bank that ran out of reserves, a log: by how much
/// currencies were cheaper beside those of all countries in the year of 72 devaluations, 1953 to 1983, than in the one before, over
/// their own prices (Kamin 1988, table 8, means; RFC 0701).
pub const BROKEN_PEG: f64 = 0.15;

/// P341, by how many percent of a country's trade its balance improves in the end for each percent that its currency gets cheaper in
/// real terms: what trade in the model comes to 10 to 30 years after the transfers begin to fade (RFC 0700).
pub const TRADE_ANSWER: f64 = 6.4;

/// P280, a central bank's foreign reserves at the start over a year's output of its currency's countries: total reserves less gold
/// of 34 middle-income countries, 1975 to 2003 (Jeanne and Ranciere 2006; RFC 0647). A currency whose own are in the pack starts with those (RFC 0651).
pub const RESERVES_START: f64 = 0.094;

/// What the stance of country `c`'s bank is expected to earn, a log: its surprise for P264 months and the rest for P265 (RFC 0624).
pub fn pull(p: &Policy, c: usize) -> f64 {
    let surprise = p.surprise(c);
    (RULE_MONTHS * (p.stance(c) - surprise) + SURPRISE_MONTHS * surprise) / 12.0
}

/// Whether `y` can scale P184: finite and positive.
pub(crate) fn is_scale(y: f64) -> bool {
    y.is_finite() && y > 0.0
}

/// Per currency, Y_c(t): the annual potential value added of the currency's countries at this
/// tick's posted prices, in the currency's own units (RFC 0498). Each enterprise's base value
/// added VA0, valued at the data state's price of its output, times its productivity and capital
/// factors since then and the posted price of its output over the data state's; 12 times the
/// monthly sum. Potential, not output, so employment does not enter; posted prices are set at
/// T4, before system 231, so the scale never reads the rate it scales. A retired currency has
/// no country and 0. The productivity and capital factors are this tick's from system E0, as
/// every system after it reads them; a world restored from a snapshot holds them only once a
/// tick has run E0 again.
pub fn nominal_output(w: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let cur = w.currencies.as_ref().expect("areas need currencies");
    let ng = inp.n_goods();
    let of = |i: usize, e: usize| {
        let growth =
            w.scratch.drift[inp.country_of(i)][0] * w.scratch.cap.get(e).copied().unwrap_or(1.0);
        let price = w.markets.price[i * ng + usize::from(inp.enterprises.good[e])]
            / inp.base_output_price(e);
        12.0 * inp.enterprises.va0[e] * (growth * price)
    };
    (w.provinces_by(&cur.of_country, cur.e.len()).par_iter())
        .map(|own| {
            let own = own.iter().map(|&i| i as usize);
            own.flat_map(|i| w.layout.enterprises(i).map(move |e| (i, e)))
                .fold(0.0, |y, (i, e)| y + of(i, e))
        })
        .collect()
}

/// Gives each central bank but the numeraire's its own reserves of the pack (RFC 0651), P280 without them (RFC 0647), issued by the numeraire's mint before the first
/// tick (RFC 0454). A bank that has some already gets none.
pub(crate) fn fund_reserves(w: &mut EconWorld) {
    let y = nominal_output(w);
    let cur = w.currencies.as_ref().expect("reserves need currencies");
    let mint = cur.mint[cur.numeraire as usize];
    let starts = w.inputs().monetary.as_deref().unwrap_or_default();
    let share: Vec<f64> = (0..y.len())
        .map(|c| (starts.get(c).and_then(|s| s.reserves)).unwrap_or(RESERVES_START))
        .collect();
    for (c, y) in y.iter().enumerate() {
        let account = cur.reserve[c];
        if c as u32 == cur.numeraire || cur.retired[c] || w.ledger.money_wide(account) != 0 {
            continue;
        }
        let amount = (share[c] * y * cur.e[c] / to_numeraire_wide(1)).round() as i128;
        move_wide(&mut w.ledger, RESERVES, mint, account, amount);
    }
}

/// The rate that clears the financier's position `q` (its balance of c) given the
/// expectation `expected` of the rate and what holding c is expected to earn over the numeraire,
/// `carry`, a log: positive for every finite `q`, and
/// `expected exp(carry)` exactly where `gamma_c * q` is zero. Where the premium
/// factor alone over- or underflows but the rate fits f64, the rate is taken in logs.
pub fn rate(expected: f64, carry: f64, gamma_c: f64, q: f64) -> f64 {
    let parity = expected * libm::exp(carry);
    // a closed position carries no premium even where Gamma_c is past f64 (Y_c subnormal)
    let premium = if q == 0.0 { 0.0 } else { gamma_c * q };
    let e = parity * libm::exp(-premium);
    if (e.is_finite() && e > 0.0) || !(parity.is_finite() && parity > 0.0) {
        return e;
    }
    libm::exp(libm::log(parity) - premium)
}

/// The expectation `m` of a rate a month on, `decay` of the way to `goal`: a weighted mean of the two, so a
/// positive rate leaves a positive expectation at every `decay` in (0, 1]. Where both terms
/// round to zero (both at the subnormal floor) the smaller of the two stands in: still in the
/// interval the mean lies in, and positive.
pub fn anchor(m: f64, goal: f64, decay: f64) -> f64 {
    let a = (1.0 - decay) * m + decay * goal;
    if a == 0.0 && m > 0.0 && goal > 0.0 {
        return m.min(goal);
    }
    a
}

/// Moves the expected rate of each currency that falls freely (`free`), and of every other one while the numeraire does, by what its
/// prices rose less than the numeraire's since last month, `inflation` a log per currency (RFC 0683).
pub(crate) fn follow_prices(cur: &mut Currencies, inflation: &[f64], free: &[bool]) {
    let n = cur.numeraire as usize;
    for (c, m) in cur.m.iter_mut().enumerate() {
        if c != n && !cur.retired[c] && (free[c] || free[n]) {
            // positive however long prices rise
            *m = (*m * libm::exp(inflation[n] - inflation[c])).max(f64::MIN_POSITIVE);
        }
    }
}

/// Moves what counts as parity by what each country's transfers `lost` this month, in the numeraire: trade has to bring in as much more,
/// which takes a currency that is cheaper by that over P341 times what its countries trade with others, half their exports and imports.
pub(crate) fn follow_transfers<T: Real>(w: &mut EconWorld<T>, lost: &[f64]) {
    let Some(cur) = w.currencies.as_ref().filter(|cur| cur.fx.is_some()) else {
        return;
    };
    let of = |c: usize| cur.of_country[c] as usize;
    let mut trade = vec![0.0; cur.e.len()];
    for good in w.scratch.flows.current() {
        for (pair, value) in good.pair_value.iter().enumerate() {
            let (from, to) = (of(pair / lost.len()), of(pair % lost.len()));
            if from != to {
                trade[from] += value / 2.0;
                trade[to] += value / 2.0;
            }
        }
    }
    let mut less = vec![0.0; trade.len()];
    for (c, x) in lost.iter().enumerate() {
        less[of(c)] += x;
    }
    let cheaper = |a: usize| {
        if trade[a] > 0.0 {
            less[a] / (TRADE_ANSWER * trade[a])
        } else {
            0.0
        }
    };
    let numeraire = cheaper(cur.numeraire as usize);
    let by: Vec<f64> = (0..trade.len())
        .map(|a| libm::exp(numeraire - cheaper(a)))
        .collect();
    let cur = w.currencies.as_mut().expect("checked");
    let n = cur.numeraire as usize;
    let base = &mut cur.fx.as_mut().expect("checked").base;
    for (a, (base, by)) in base.iter_mut().zip(by).enumerate() {
        if a != n {
            *base *= by;
        }
    }
}

/// The most `i64` transfers a peg's [`trade`] makes for one balance: far past any position a run
/// reaches (one transfer moves about 9.2e14 numeraire units), so a restored balance beyond it is
/// refused rather than moved step by step.
pub const MAX_ABSORB_STEPS: u128 = 1 << 12;

/// Whether a peg's [`trade`] moves `balance` in at most [`MAX_ABSORB_STEPS`] transfers.
pub fn absorbable(balance: i128) -> bool {
    balance.unsigned_abs() <= MAX_ABSORB_STEPS * u128::from(i64::MAX.unsigned_abs())
}

/// Moves `amount` from `from` to `to` under `flow` in `i64` transfers; a negative amount moves
/// the other way.
pub(crate) fn move_wide(
    ledger: &mut Ledger,
    flow: Flow,
    from: AccountId,
    to: AccountId,
    amount: i128,
) {
    let mut left = amount;
    while left != 0 {
        let step = left.clamp(-i128::from(i64::MAX), i128::from(i64::MAX)) as i64;
        if step > 0 {
            ledger.transfer(flow, from, to, step);
        } else {
            ledger.transfer(flow, to, from, -step);
        }
        left -= i128::from(step);
    }
}

/// The numeraire value, in minor units, of `amount` minor units of a currency at `rate`; `None`
/// where `amount` or its value is not [`absorbable`], so a trade at an extreme rate posts nothing.
fn value_at(amount: i128, rate: f64) -> Option<i128> {
    let value = (amount as f64 * rate).round();
    // the cast saturates, and an f64 bound would round up past the budget, so the integer is
    // checked
    (absorbable(amount) && value.is_finite() && absorbable(value as i128)).then_some(value as i128)
}

/// Currency `c`'s bank takes `amount` of c from its financier for `value` of reserves (RFC 0454):
/// c from the financier to the mint, and `value` from the bank's reserve account to the
/// numeraire's financier, both under [`RESERVES`]. A negative amount is the bank selling c for
/// reserves. `value` is [`value_at`] of `amount`, so both legs are absorbable.
pub(crate) fn trade(cur: &Currencies, ledger: &mut Ledger, c: usize, amount: i128, value: i128) {
    move_wide(ledger, RESERVES, cur.financier[c], cur.mint[c], amount);
    let numeraire = cur.financier[cur.numeraire as usize];
    move_wide(ledger, RESERVES, cur.reserve[c], numeraire, value);
}

/// The most of c that `reserves` buy at `parity`, with its value: the integer value is at most
/// the balance (the f64 quotient can round past it near 2^53), and none where no amount is
/// absorbable.
pub(crate) fn sellable(reserves: i128, parity: f64) -> Option<(i128, i128)> {
    let avail = reserves.max(0);
    let quotient = (avail as f64 / parity).floor();
    if !(quotient.is_finite() && quotient >= 0.0) {
        return None;
    }
    let mut sold = quotient as i128;
    loop {
        let value = value_at(sold, parity)?;
        if value <= avail {
            return Some((sold, value));
        }
        // the excess over the balance, in c, at least one unit
        sold -= (((value - avail) as f64 / parity).ceil() as i128).max(1);
        if sold < 0 {
            return None;
        }
    }
}

pub fn step(w: &mut EconWorld) {
    let Some(cur) = &mut w.currencies else {
        return;
    };
    let Some(fx) = cur.fx.clone() else {
        return;
    };
    let bank_of = cur.bank_country();
    let numeraire = cur.numeraire as usize;
    let moving = w.moving_parity;
    let pull = |m: &Option<Policy>, bank: usize| m.as_ref().map_or(0.0, |p| pull(p, bank));
    let pull_star = pull(&w.monetary, bank_of[numeraire]);
    let y = nominal_output(w);
    let cur = w.currencies.as_mut().expect("checked");
    let kept = w.lent_deficits.as_mut().map(|x| {
        if x.kept.is_empty() {
            let held = |c: usize| to_numeraire_wide(w.ledger.money_wide(cur.reserve[c]));
            x.kept = (0..y.len())
                .map(|c| {
                    if y[c] > 0.0 {
                        held(c) / (y[c] * cur.e[c])
                    } else {
                        0.0
                    }
                })
                .collect();
        }
        &x.kept
    });
    let prices = cur.price_level.clone();
    let level = |c: usize| prices[c] / fx.base[c];
    let parity_decay = 1.0 - libm::exp2(-1.0 / PARITY_HALF_LIFE);
    let parity_of =
        |p: &Policy, bank: usize, of_country: &[u32], e: &[f64]| match p.banks[bank].regime {
            Regime::HardPeg { anchor, .. } => Some(p.parity(bank) * e[of_country[anchor] as usize]),
            _ => None,
        };
    for (c, &bank) in bank_of.iter().enumerate() {
        // a retired currency keeps its last e and m (ADR 0674)
        if c as u32 == cur.numeraire || cur.retired[c] {
            continue;
        }
        let pegged =
            (w.monetary.as_ref()).and_then(|p| parity_of(p, bank, &cur.of_country, &cur.e));
        let mut broke = false;
        let held = match (pegged, &mut w.monetary) {
            (Some(parity), Some(p)) => {
                let mut position = w.ledger.money_wide(cur.financier[c]);
                let reserves = w.ledger.money_wide(cur.reserve[c]);
                if let Some(kept) = kept {
                    let (lent, held) = (to_numeraire_wide(position), to_numeraire_wide(reserves));
                    let taken =
                        crate::lent_deficits::taken(lent, held / parity, kept[c] * y[c], y[c]);
                    if taken != lent {
                        position = (taken / to_numeraire_wide(1)).round() as i128;
                    }
                }
                let cost = value_at(position, parity);
                // the f64 test can pass a cost the integer balance does not hold (both round to
                // one f64), and a cost past the transfer budget cannot be paid at all
                let pressure = match cost {
                    Some(cost) if cost <= reserves => to_numeraire_wide(cost),
                    _ => f64::INFINITY,
                };
                if p.banks[bank].defend(pressure, to_numeraire_wide(reserves)) {
                    let cost = cost.expect("a defended cost is absorbable");
                    trade(cur, &mut w.ledger, c, position, cost);
                    true
                } else {
                    // the bank sells what is left before it floats, within its reserves
                    if let Some((sold, value)) = sellable(reserves, parity) {
                        trade(cur, &mut w.ledger, c, sold, value);
                    }
                    if moving {
                        cur.m[c] = parity * libm::exp(-BROKEN_PEG);
                        broke = true;
                    }
                    false
                }
            }
            // a bank that gives its peg up leaves its currency below the rate it held by the part of P344 that what lenders hold is of
            // the most that they take: at that most it is as one that ran out of reserves (RFC 0705)
            (None, Some(p)) => {
                let lent = to_numeraire_wide(w.ledger.money_wide(cur.financier[c]));
                broke = moving && p.just_left_peg(bank) && lent > 0.0;
                if broke {
                    let part = (lent / (crate::lent_deficits::LENT * y[c])).min(1.0);
                    cur.m[c] = cur.e[c] * libm::exp(-BROKEN_PEG * part);
                }
                false
            }
            _ => false,
        };
        let e = if held {
            pegged.expect("held implies a peg")
        } else {
            // the balance in c's own units over the area's nominal output, never at the last
            // rate: a position revalued at the rate it sets feeds that rate back into its own
            // premium (RFC 0496)
            assert!(
                is_scale(y[c]),
                "currency {c} has nominal potential output {}, no scale for P184",
                y[c]
            );
            let gamma_c = fx.gamma / y[c];
            let q = to_numeraire_wide(w.ledger.money_wide(cur.financier[c]));
            let carry = pull(&w.monetary, bank) - pull_star;
            let e = rate(cur.m[c], carry, gamma_c, q);
            // the rule is positive at every position; what is left to refuse is a rate outside
            // f64: a premium that carries the rate itself past about 1e308 or below about
            // 5e-324 (#1188)
            assert!(
                e.is_finite() && e > 0.0,
                "currency {c} has rate {e}, outside the f64 range of the rate rule: Gamma_c Q_c \
                 = {} (m_c {}, e_c {} last tick, carry {carry})",
                gamma_c * q,
                cur.m[c],
                cur.e[c],
            );
            e
        };
        let mut parity = level(numeraire) / level(c);
        if moving {
            let fx = cur.fx.as_mut().expect("checked");
            if broke {
                fx.base[c] *= cur.m[c] / parity;
                parity = cur.m[c];
            }
            fx.base[c] *= libm::pow(e / parity, 1.0 / PARITY_AGE);
        }
        cur.m[c] = if w.monetary.is_some() {
            anchor(cur.m[c], parity, parity_decay)
        } else {
            // no bank holds prices, so they say nothing about the rate, which has only its own past
            anchor(cur.m[c], e, fx.decay)
        };
        cur.e[c] = e;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_premium_past_the_range_of_exp_still_gives_a_rate_that_fits() {
        // exp(-750) underflows to zero, the rate 1e100 exp(-750) is about 1.9e-226 (#1404 review)
        let e = rate(1e100, 0.0, 1.0, 750.0);
        let want = libm::exp(libm::log(1e100) - 750.0);
        assert!(
            e > 0.0 && (e - want).abs() <= 1e-12 * want,
            "{e} against {want}"
        );
        // and the other way: exp(750) overflows, 1e-100 exp(750) is about 5.3e225
        let e = rate(1e-100, 0.0, 1.0, -750.0);
        let want = libm::exp(libm::log(1e-100) + 750.0);
        assert!(
            e.is_finite() && (e - want).abs() <= 1e-12 * want,
            "{e} against {want}"
        );
        // a rate truly outside f64 is still not finite and positive, for `step` to refuse
        assert_eq!(rate(1.0, 0.0, 1.0, 800.0), 0.0);
        // the plain product is kept where it fits
        assert_eq!(rate(2.0, 0.01, 0.0, 5.0), 2.0 * libm::exp(0.01));
    }

    #[test]
    fn a_closed_position_is_at_parity_where_the_scale_is_past_f64() {
        // Gamma_c = 1 / 1e-310 is infinite; inf * 0 would be NaN (#1420)
        let gamma_c = 1.0_f64 / 1e-310;
        assert!(gamma_c.is_infinite());
        assert_eq!(rate(2.0, 0.01, gamma_c, 0.0), 2.0 * libm::exp(0.01));
        assert_eq!(rate(1.0, 0.0, gamma_c, -0.0), 1.0);
        // a nonzero position at that scale is truly outside f64, for `step` to refuse
        assert_eq!(rate(1.0, 0.0, gamma_c, 0.01), 0.0);
    }

    #[test]
    fn a_positive_rate_leaves_a_positive_expectation_at_full_decay() {
        // m + decay (e - m) cancels to zero here (#1404 review)
        let e = rate(1.0, 0.0, 1.0, 50.0);
        assert!(e > 0.0);
        assert_eq!(anchor(1.0, e, 1.0), e);
        assert!(anchor(1.0, e, 0.5) > 0.0);
    }

    #[test]
    fn positive_subnormals_leave_a_positive_expectation() {
        // each half of the smallest subnormal rounds to zero (#1422)
        let tiny = f64::from_bits(1);
        assert_eq!(anchor(tiny, tiny, 0.5), tiny);
        assert_eq!(anchor(tiny, f64::from_bits(3), 0.5), f64::from_bits(2));
        assert_eq!(anchor(0.0, 0.0, 0.5), 0.0);
    }

    #[test]
    fn a_value_past_the_transfer_budget_is_none() {
        assert_eq!(value_at(-2_000, 1.5), Some(-3_000));
        // a restored parity of 1e20 on a position of -2e18 (#1203 review)
        assert_eq!(value_at(-2_000_000_000_000_000_000, 1e20), None);
        assert_eq!(value_at(1, f64::INFINITY), None);
        assert_eq!(value_at(1, f64::NAN), None);
        let budget = MAX_ABSORB_STEPS as i128 * i128::from(i64::MAX);
        assert_eq!(value_at(budget + 1, 1.0), None);
        // the budget itself rounds up to 2^75 in f64, one transfer past it (#1205 review)
        assert_eq!(value_at(budget, 1.0), None);
        assert!(value_at(budget / 2, 1.0).is_some());
    }

    #[test]
    fn what_is_sold_never_costs_more_than_the_reserves() {
        // near 2^53 the f64 quotient rounds past the balance
        let reserves: i128 = 9_007_199_254_740_995;
        for parity in [1.0, 0.999_999_999_9, 1.000_000_000_1, 0.3, 7.0] {
            let (sold, value) = sellable(reserves, parity).expect("absorbable");
            assert!(value <= reserves && value == value_at(sold, parity).unwrap());
            // within a few units of all of it
            assert!(
                reserves - value <= 4 * parity.ceil() as i128,
                "{parity}: {value}"
            );
        }
        assert_eq!(sellable(-5, 1.0), Some((0, 0)));
        assert_eq!(sellable(1, 0.0), None);
    }
}
