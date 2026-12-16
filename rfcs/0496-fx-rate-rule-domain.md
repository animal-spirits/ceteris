# RFC 0496. The exchange-rate rule is positive at every financier position

Status: accepted
Date: 2026-12-14
Design sections: 9.2, 9.9; money SPEC (P5a exchange rates)
Release: 1.0, P5a (#1188)
Research: [The domain of the exchange-rate rule: a rate that is positive at every financier position](../docs/research/fx-rate-rule-domain-2026-12-14.md)

## Summary

ADR 0622's rule, `e_c = m_c (1 + i_c) / (1 + i* + Gamma_c Q_c)` with `Q_c = q_c e_c(t-1)`, has a
pole at Gamma_c Q_c = -(1 + i*), and it values the financier's position at the rate the rule
last set, so a held short position raises the rate, the rate raises the position's value, and
the value reaches the pole with no trade. Member seed 5 of the full-pack policy-shock gate run
(RFC 0451) stopped there at the step to tick 58: Gamma_c Q_c = -1.396 against -1.1218, rate
-5.79 (main 939ad4d). The study finds that Gabaix and Maggiori (2015) measure the position in
the foreign currency, not at the numeraire value, that their form has the same pole as the 100%
bound on a short position's simple return, and that they exclude the case by assumption. This
RFC states the premium on the log return, which has no bound to cross, and values the position
at base parity. The member prior (P03d, U(0, 1)) and the ensemble are unchanged.

## Decisions

### D1. The form of the rule

Options:

- A. Solve the rule in e_c(t) with Q_c valued at the rate being set: no real root once
  4 Gamma_c |q_c| m_c exceeds 1 (short 0.25 Y_c at parity; none for the Mac's state).
- B. Floor Gamma_c Q_c above the pole, the excess left on the financier's account: the rate
  keeps its sign, but the floor is a new register parameter that sets how fast a floored rate
  grows (e 3e14 or 1e107 after 600 months at floors of -0.5 and -0.9), with a kink at it.
- C. Keep ADR 0622 and score a member at the pole as failed: drops members by a draw of the
  prior, which the owner's coordinator asked not to do, and leaves the model without a rate
  for a reachable state.
- D. The premium on the log return: `ln((1 + i_c) m_c / e_c) - ln(1 + i*) = Gamma_c Q_c`, so
  `e_c = m_c (1 + i_c) / (1 + i*) exp(-Gamma_c Q_c)`. Positive at every position, no parameter,
  equal to ADR 0622 to first order in Gamma_c Q_c where i* = 0 and e_c(t-1) = e_c(0) (difference
  half its square: 1.105 against 1.111 at -0.1; erratum, #1404 review: elsewhere ADR 0622's
  premium is smaller by the factor e_c(t-1) / (1 + i*)), exact parity at Gamma = 0, and the same rule read from either currency. It is
  the mean-variance form (Itskhoki and Mukhin 2021, Lemma 1; Gabaix and Maggiori's equation 11).

Recommendation: D, because it is the only option with a positive rate at every position and no
new parameter, and at zero rates and base parity it changes nothing at first order.

Decision: D, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0748

### D2. The valuation of the position

Options:

- A. At e_c(t-1), as now: a held short position diverges under every form (ADR 0622 negative at
  month 3 for a position of 0.4 Y_c; D1's form overflows at month 9).
- B. At m_c(t-1): the same loop, slower (month 14 and month 30).
- C. At base parity, Q_c = q_c e_c(0) with e_c(0) = 1: the financier's balance of c in the
  units of Y_c(0). This is the position of Gabaix and Maggiori's constraint ("a portion
  1 - Gamma |q0/e0|", the yen amount). The rate does not read its own last value; a held
  position has a fixed premium and a rate moving at (1 - 2^(-1/h)) (exp(-Gamma_c Q_c) - 1) a
  month (1.5% at the Mac's position). A deficit currency's premium no longer shrinks as its
  rate falls: under the x10 border shock on the fixture its rate is 0.085 against 0.243 at
  tick 600.
- D. In own units over current nominal output: also removes the effect of the currency's own
  inflation on Gamma_c Q_c, but needs a new state and changes P184's scaling by Y_c(0), set
  before ADR 0407's gate run.

Recommendation: C, because it is the published model's position and the only valuation here
that stops the rate from feeding its own premium without a new state. D's gain is recorded as a
known limit in the money SPEC, for the P5b demand system that replaces the rule.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0749

### D3. Stability accounting for the rate rule

Options:

- A. Add e_c and q_c as states of the block map when `section.fx` is on, so P03d's margin
  covers the loop from rate to trade to position.
- B. A separate limit on Gamma_c at margin P03d.
- C. Neither now. Under D1 and D2 the rule has no state that diverges in finite time, and the
  loop through trade is stable for Gamma_c phi_c below 2, phi_c the monthly response of the
  currency's net sales to its log rate; at P184 = 1 the study's estimate is about 0.4. The
  Mac's rerun of seeds 5 and 27 is the measurement; a member that still fails there opens A
  with its numbers.

Recommendation: C, because no measured instability is left to bound, and a block-map change
without a number breaks the spike rule.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0750

### D4. The RFC 0451 gate run

Options:

- A. The full-pack gate run waits for this rule. Its criteria (ADRs 0619 to 0621), the member
  prior and the 32 members are unchanged; no response was scored before the change, since
  `policy_shock::measure` stopped at member 5.
- B. Run it on ADR 0622's rule with the failing members dropped or the prior narrowed: both
  change the pre-registered ensemble.

Recommendation: A, because the run did not fail on the model's response to the shock.

Decision: A, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-14.
Row: ADR 0751

## Pass criteria

- The Mac's state (m 1.587, e 5.976 last tick, i* 0.1218 a month, a position ADR 0622 valued at
  Gamma_c Q_c = -1.396) gives a positive rate, m / (1 + i*) exp(0.2336)
  (`the_full_packs_position_past_the_old_pole_has_a_positive_rate`).
- Positions short and long of 1 to 600 Y_c give exp(-Gamma_c Q_c)
  (`a_surplus_position_past_the_old_pole_has_a_positive_rate`).
- A position held at 0.4 Y_c for 1,500 months keeps e_c / m_c at exp(0.4) and a finite rate
  (`a_held_surplus_position_has_a_fixed_premium_and_a_finite_rate`).
- The rate is the same whatever e_c(t-1) was (`the_rate_does_not_read_its_own_last_value`).
- At |Gamma_c Q_c| of 0.005 and 0.02 the rate is within 0.55 of its square of ADR 0622's
  (`near_a_zero_position_the_rule_is_adr_0622s_to_first_order`).
- With Gamma = 0 the parity and policy-rate tests of RFC 0452 pass unchanged, bit for bit.
- Not shown here: that member seeds 5 and 27 run to tick 61 on the full pack. The stop's message
  puts the numeraire's policy rate at 146% a year at tick 58, so the member was far from base
  before the rule failed. Mac step in #1188.

## Spec changes

- specs/money/SPEC.md, P5a exchange rates: the rule, its valuation, what it guarantees, the stop
  that remains and the known limit (D1, D2).
- spec/09 9.2: the premium on the log return at base parity (D1, D2).
- spec/17 P184: unchanged; Gamma_c = P184 / Y_c(0).
