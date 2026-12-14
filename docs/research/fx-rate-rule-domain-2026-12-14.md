# The domain of the exchange-rate rule: a rate that is positive at every financier position

Date: 2026-12-14. Issue #1188. Feeds RFC 0496.

## Question

System 231 sets `e_c = m_c (1 + i_c) / (1 + i* + Gamma_c Q_c)` with `Q_c = q_c e_c(t-1)` (ADR
0622). Member seed 5 of the full-pack policy-shock gate run stopped at the step to tick 58 with
currency 84 at Gamma_c Q_c = -1.396 against the pole at -(1 + i*) = -1.1218, and a rate of -5.79
(Mac, main 939ad4d, issue comment). Which rule keeps the rate positive at every position, and
what do the models the design cites do about it?

## What the sources say

Read through a fetch tool that returns extracts of the page text, so the quotes below are short
and were not checked against the printed pages. Not read: the published QJE version of Gabaix
and Maggiori (the NBER working paper, revision 1, was read, its last sixth not at all); the
online appendix A.4 of Itskhoki and Mukhin, which derives the arbitrageurs' position; Jeanne and
Rose (2002); Kouri (1976).

Gabaix and Maggiori (2015), NBER WP 19854 rev. 1,
https://www.nber.org/system/files/working_papers/w19854/revisions/w19854.rev1.pdf

- Convention, section 1.1: "The exchange rate et is defined as the quantity of dollars bought by
  1 yen, i.e. the strength of the Yen." This is the layer's convention with the dollar as
  numeraire: e_c is numeraire per unit of c.
- Balance sheet, section 1.2: "their balance sheet consists of q0 dollars and −q0/e0 yen". Value
  of the firm, equation (7): `V0 = E[beta (R − R* e1/e0)] q0`.
- Constraint, section 1.2 and equation (8): the financier "can divert a portion of the funds she
  intermediates"; lenders "recover a portion 1−Γ|q0/e0| of their credit position |q0/e0|";
  `V0/e0 >= Γ (q0/e0)^2`, labelled "Intermediary Value in yen". Footnote 13: "the financier's
  creditors can recover a Yen value equal to: max{1−Γ|q0/e0|,0}|q0/e0|." The same footnote calls
  the form "a convenient specification for tractability".
- Demand, Lemma 2, equation (10): `Q0 = (1/Γ) E[e0 − e1 R*/R]`.
- Footnote 17: "We make the very mild assumption that the model parameters always imply:
  Ω0 ≥ −1", that is "the expected excess returns from currency speculation never exceed 100% in
  absolute value".
- Equilibrium, Proposition 1, equation (16): `e0 = ((1+Γ) ι0 + E[ι1]) / (2+Γ)`, positive because
  the import terms are. Section 2.4 assumes the adjusted import and export terms positive:
  "Otherwise, various pathologies can happen, including the non-existence of an equilibrium (e.g.
  formally, a negative exchange rate)."
- Equation (11): `Γ = γ (var(e1))^α`: the capacity can fall with the variance of the rate.

Itskhoki and Mukhin (2021), manuscript, https://itskhoki.com/papers/disconnect.pdf

- Section 2.2: "a measure m of symmetric risk-averse arbitrageurs" who "maximize the CARA utility
  of the real return"; the position "is proportional to the expected log return on the carry
  trade". Lemma 1, equation (16): `i_t − i*_t − E_t Δe_{t+1} = χ1 ψ_t − χ2 b_{t+1}`, with the
  coefficients proportional to `ω σ_e^2 / m`.
- Footnote 10: positions are limited by exchange-rate risk, following Jeanne and Rose (2002),
  rather than by financial constraints "as in Gabaix and Maggiori (2015)".

## Reading

1. The published constraint measures the position in the foreign currency, not in the
   numeraire. With c the yen, the dollar the numeraire and q_c the financier's balance of c,
   `q0/e0 = −q_c`, and equation (10) with E[e1] = m_c is

       e_c (1 + Γ q_c) = m_c R_c / R*,   so   e_c = m_c (1 + i_c) / ((1 + i*) (1 + Γ q_c)).

   ADR 0622's rule values the position in the numeraire at the last rate, `Γ_c q_c e_c(t−1)`.
   That is a different object: the rate enters its own premium. Nothing in the paper supports
   it; RFC 0366 introduced it ("numeraire value, explicit in e").
2. The published form has the same pole, at Γ q_c = −1. It is the 100% bound of footnote 17: a
   short position earns at most 100%, when the currency goes to zero, so the required simple
   return Γ|q_c| cannot reach 1. In the paper the position never gets there because the rate
   and the position clear in the same instant: flows are `ι − ξ e0`, and e0 rises until the
   position fits. The layer converts a tick's payments at e_c(t−1) and sets e_c(t) from the
   stock afterwards, so a tick's flows can carry the stock past any bound before the rate moves.
3. The paper does not treat a position past the bound; section 2.4 names the negative rate as a
   pathology excluded by assumption.
4. Stated on the log return, the same premium has no bound to cross:
   `ln((1 + i_c) m_c / e_c) − ln(1 + i*) = Γ_c Q_c`. This is the form of the mean-variance models
   (Itskhoki and Mukhin's Lemma 1; equation (11) of Gabaix and Maggiori with α = 1 is the same
   risk premium). It equals the published form to first order in Γ q_c, and it is symmetric: the
   rule for 1/e_c from the other side of the position is the same rule.

## Options, numbers

Pure f64 recursion of each rule with the anchoring expectation (h = 12, decay 0.0561), policy
rates zero, a position held with no trade. x is Gamma times the position at base parity.

| Rule | short 0.1 Y | short 0.4 Y | Mac state (x −0.2336, m 1.587, e 5.976) | short 1.5 Y | long 0.4 Y, e at month 600 |
| --- | --- | --- | --- | --- | --- |
| ADR 0622, Q at e(t−1) | negative at month 81 | negative at month 3 | negative at once | negative at once | 0.077 |
| ADR 0622, Q at m(t−1) | negative at month 124 | month 14 | month 16 | at once | 0.072 |
| implicit, Q at e(t), root of Γq e² + e − m | no root at month 72 | no root at once | no root | no root | 0.077 |
| floor on ΓQ at −0.5, Q at e(t−1) | e 1.4e13 at month 600 | 3.2e14 | 5.1e14 | 3.2e14 | 0.077 |
| floor at −0.9 | 5.9e93 | 1.2e107 | 3.7e107 | 2.3e107 | 0.077 |
| published form, 1/(1 + Γq), own units | 46 | 6.0e9 | 5.4e4 | none (pole) | 4.5e−5 |
| log premium, own units (chosen) | 38 | 1.8e7 | 1.3e4 | 1.2e47 | 9.3e−6 |
| log premium, Q at e(t−1) | overflow at month 106 | month 9 | month 6 | month 3 | 0.074 |
| log premium, Q at m(t−1) | overflow at month 154 | month 30 | month 33 | month 6 | 0.070 |

- Every valuation at a moving rate (e or m) diverges for a held short position, whatever the
  form. The loop is the valuation, not the pole.
- The implicit solve has no real root once 4 Γ|q| m exceeds 1 (short 0.25 Y at parity).
- A floor keeps the sign but, with the revaluation left in, pins the position at the floor and
  the rate grows at the floor's rate; the floor is a new parameter that sets that rate.
- With the position in own units, a held position gives a constant premium e/m = exp(−x) and a
  rate moving at (1 − 2^(−1/12)) (exp(−x) − 1) a month: 0.59% a month at short 0.1 Y, 2.8% at
  0.4 Y, 1.5% at the Mac's position. No rule that charges a held position a premium has a fixed
  rate under ADR 0405 at equal policy rates: a fixed point needs e = m, and then the premium is
  zero. A purchasing-power anchor was tried and not adopted (ADR 0413).
- First step from parity, chosen rule against ADR 0622: 1.105171 against 1.111111 at x = −0.1,
  1.010050 against 1.010101 at −0.01; the difference is x²/2.

Fixture runs, system schedule, 600 ticks, P184 = 1, h = 12, old rule against new:

| Run | largest relative change of any e_c | note |
| --- | --- | --- |
| `small_world`, frictionless, E3, ntb 10 on every pair (ADR 0407's shock) | 3.3% to tick 12, 21% to tick 120, 65% at tick 600 | the deficit currency holds x of 0.12 falling to 0.06; e 0.085 against 0.243 at tick 600 |
| `small_world` with transfers and foreign owners (`p5_bop.rs` inputs) | 1.8% to tick 120, 2.5% at tick 600 | x within 0.12 |

The larger change in the first run is the long side: under ADR 0622 a deficit currency's premium
shrank as its rate fell, since the position was valued at that rate; at base parity it does not.
The earlier analysis on this fixture with the seed-5 draws found the old denominator at or above
0.9999, so the fixture does not reach the pole under either rule. No CI or full pack is on this
host; neither was run.

## The stop that remains

exp overflows near x = −709 and underflows to zero near 745, and a premium held for long enough
carries m out of f64 (at short 5 Y, in about 320 months). The step keeps #1399's check for a
rate that is not finite and positive, with that message.

## Stability of the loop through trade (estimate, not measured)

With the position in own units the rule has no state of its own that can diverge in finite time.
The loop left is rate to trade to position: `ln e = ln m − Γ_c q`, `q' = q + φ (ln e − ...)`, φ
the monthly response of the currency's net sales to its log rate. It is stable for Γ_c φ < 2.
At P184 = 1, Γ_c φ is the monthly response over annual base output, about the trade elasticity
times the trade share over 12: 0.4 for an elasticity of 5 and trade equal to output. This is an
order-of-magnitude estimate; the Mac rerun below is the measurement.

## What the Mac's numbers add

The stop's message gives −(1 + i*) = −1.1218 with rates monthly, so the numeraire's policy rate
was 146% a year at tick 58 of that member. The economy of member seed 5 was far from base before
the rate rule failed. The new rule removes the negative rate; it does not show that the member
runs to tick 61.

## Limits

- Q_c and Y_c(0) are both at base parity. A currency's own inflation since the base year raises
  Γ_c Q_c for the same real position. Scaling by current nominal output would remove it and
  needs a new state and a change to P184's row; the 9.9 demand system replaces the rule in P5b.
- ADR 0407's gate (a recorded no-go, ignored test) was not rerun.
