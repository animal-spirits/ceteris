# The scale of the exchange-rate premium: the position over current nominal output

Date: 2026-12-14. Issue #1403. Feeds RFC 0498.

## Question

RFC 0496 values the financier's position of currency c at base parity, Q_c = q_c e_c(0), and
P184 scales Gamma_c = Gamma / Y_c(0) by annual base nominal GDP. q_c is in c's own units, so
Gamma_c Q_c = Gamma q_c / Y_c(0) grows with c's price level and with its real growth for the
same real position. Which scale makes Gamma_c Q_c a function of the real imbalance, which
existing state supplies it without a new noisy feedback, and what happens at a union entry, at
a missing observation, within a tick, in the loop through the price level and in the checkpoint?

## What the sources say

Read through a fetch tool that returns extracts of the page text, so the quotes are short and
were not checked against the printed pages. Not read: the last sixth of the Gabaix and Maggiori
working paper (its appendix on the nominal model and section 5.2 on the price index); the
published QJE version; Itskhoki and Mukhin (2021) for this question (RFC 0496's study read its
section 2.2); any paper that estimates a financier's capacity against output. No source read
here scales Gamma by output; that scale is ADR 0403's.

Gabaix and Maggiori (2015), NBER WP 19854 rev. 1,
https://www.nber.org/system/files/working_papers/w19854/revisions/w19854.rev1.pdf

- Section 1 is a real model: footnote 5, "In the absence of a nominal side to the model, in this
  section we intentionally abuse the word" exchange rate "to mean the real exchange rate". The
  constraint of section 1.2 measures the position in yen with Gamma a number, with no price
  level to move it.
- Section 2.1 is the nominal version: "We have thus far considered a real model; we now
  investigate a nominal version of the Gamma model"; "Money is the numéraire in each economy";
  money demand "is proportional to total nominal consumption expenditures".
- There the financiers' demand is equation (22), `Q0 = (m*0 / Gamma) E[e0 - e1 R*/R]`, with
  m*0 the yen money supply at the date of the position. Footnote 41: "Intuitively, scaling by
  m∗0 makes sure that the real demand is invariant to the level of the money supply."
- Proposition 6 (section 2.4) solves the nominal model as the real one with "pseudo"
  parameters, among them `Gamma_e ≡ Gamma / m*0`.
- No calibration of Gamma and no statement of its units ("For notational simplicity, we set
  most parameters at 1", section 4.1).

Lane and Milesi-Ferretti (2006), The External Wealth of Nations Mark II, IIIS Discussion Paper
126, https://www.tcd.ie/triss/assets/PDFs/iiis/iiisdp126.pdf

- External positions are reported over GDP of the same year: Figure 8 "plots the ratio of net
  foreign assets to GDP against (log) GDP per capita"; Table 7a, "CA and DNFA are expressed as
  ratios to GDP". The paper gives no argument for the denominator, and Tables 8a and 8b use a
  fixed one ("All variables are scaled by 2004 GDP") for cumulative figures.

## Reading

1. The published model does what the issue asks for. In its nominal version the capacity is
   Gamma over the current nominal scale of the currency the position is measured in (the yen,
   currency c in the layer's convention), so that the same real position has the same premium
   at every money supply. With money demand proportional to nominal expenditure, m*0 is nominal
   expenditure up to a constant. Base parity over base output is the real model applied to a
   nominal balance.
2. The test of a nominal scale is a redenomination: every price and balance of c times k is
   the same economy, so Gamma_c Q_c must not move. At base parity it is k times larger.
3. The measurement literature divides a position by the GDP of its own date. That is a
   convention of reporting, not evidence on a financier's capacity; it supports reading ADR
   0403's Y_c at the current date and nothing more.

## Candidates for current nominal output

| Candidate | State | Found |
| --- | --- | --- |
| Real output of `systems::output_and_potential` times a price index | none new for the quantity | Output reads employment. On the fixture it is 0.92 to 0.98 of potential at rest and falls to 0 within 6 ticks of ADR 0407's shock, so 1 / Y_c has no bound |
| Enterprise sales | none | A flow of last tick: 0.001 of its base two ticks into the same shock |
| Area consumer index `Currencies::price_level` | a base value per currency, re-linked when membership changes | Buyer prices: includes imports at the border and the border wedges. It is 3.25 at tick 1 of the ntb x10 shock with posted prices at 0.97, a real shock read as inflation. The rate passes into it in the tick import prices are refreshed |
| Country consumer level `systems::price_levels` | a base value and a last observed value per country | Same index per country; NaN for a country with no reachable cell, so it needs the kept value |
| Potential value added at posted prices | none | VA0 is valued at the data state's output price p_o (`EconInputs::base_output_price`: 1 for traded goods, the country's level for local ones, ADR 0098). Y_c(t) = 12 sum over the area's enterprises of VA0 times the drift and capital factors of A times p(t) / p_o, p the posted price of the enterprise's cell. Posted prices are always finite, are restated at a union entry (ADR 0712) and are set at T4, before system 231 |
| Unit factors `Currencies::unit` (ADR 0713) | none | Not needed: p(t) / p_o already carries every restatement |
| Money anchor's `base_index`, `chain_level` | none | Present only with the E3 anchor on, and a chained consumer index, so the same objections |

The last candidate but two is the output-side deflator, which is what nominal GDP is, and the
only one with no base value to store, no missing observation and no re-linking at an entry.

## Settled

- Base normalisation: none is stored. The data state is the base: VA0 and p_o are inputs. A
  world settled to another equilibrium starts at that equilibrium's output. On the gate fixture
  (`small_world`, frictionless, reference equilibrium) Y_c is 0.973, 0.972, 0.978 and 0.641 of
  Y_c(0) before the first tick; sales of the fourth country are 0.655 of the others' relative
  to Y_c(0), so the lower scale is that economy's output, not an artefact.
- Union entry: Y_c is summed over the currency's countries of this tick. At an entry at cross
  rate r the entrant's posted prices are restated at r, so the host's scale becomes its own
  plus the entrant's at r with no code at the entry. Gamma_c fixed when the rule opened left
  the host with its own base output alone.
- No observation: posted prices are finite in every cell, with or without a market. A retired
  currency has no country and is skipped. An area with no positive output stops the run by
  name.
- Timing: system 231 runs after T4 of the same tick. The prices it reads were posted from last
  tick's rate, and the scale does not read e_c(t-1) itself, so RFC 0496's test that the rate
  does not read its own last value passes unchanged.
- Checkpoint: the rule keeps P184 itself in place of a Gamma_c per currency; the currencies
  section takes a new version and the earlier one is refused.

## Numbers

Constant real position of 0.1 of output, Gamma_c Q_c at base parity (arithmetic):

| Inflation a year | 5 years | 20 years | 50 years |
| --- | --- | --- | --- |
| 2% | 0.110 | 0.149 | 0.269 |
| 10% | 0.161 | 0.673 | 11.7 |
| 50% | 0.759 | 333 | 6.4e7 |
| 146% (the numeraire's policy rate in member seed 5, #1188) | 9.0 | 6.6e6 | 3.5e18 |

Over current nominal output every cell is 0.1.

Loop through the price level, pure f64 recursion: a held position x0 = Gamma q / Y(0), no
trade, anchoring expectation h = 12, zero policy rates, log P following -kappa log e at speed
s a month, x = x0 / P of last tick
(`/tmp/claude-0/-home-user/63607bf4-cfa8-5551-ad88-03b094abdae6/scratchpad/loop1403.py`):

| x0 | kappa 0 (RFC 0496) | kappa 0.1, s 0.1 | kappa 0.3, s 0.1 | kappa 1, s 0.1 | kappa 1, s 1 |
| --- | --- | --- | --- | --- | --- |
| short 0.1 | e 37.5 at month 600 | 98.8 | out of f64 at month 495 | month 145 | month 106 |
| short 0.4 | 1.8e7 | out at month 276 | month 95 | month 31 | month 9 |
| long 0.1 | 0.037 | 0.057 | 0.100 | 0.231 | 0.234 |
| long 0.4 | 9.3e-6 | 3.5e-4 | 5.5e-3 | 0.072 | 0.074 |

- The loop has the sign of the position. A deficit currency depreciates, its prices rise, its
  position shrinks against output: stabilising. A surplus currency appreciates, its prices
  fall, the same balance is a larger share: amplifying, with gain |Gamma_c Q_c| kappa a step.
- kappa = 1 at s = 1 is RFC 0496's rejected valuation at the last rate (out of range at month
  9 there too). The scale reintroduces that loop only as far as the rate passes into the
  area's output prices. A consumer index has kappa of at least the import share within the
  tick; posted output prices move only as sellers reprice.
- A held position with no trade is the diagnostic of RFC 0496, not a state the model holds:
  the fixture runs below close a short position of 0.4 by tick 120.

Fixture runs, `small_world`, frictionless, E3 package, one currency per country, P184 = 1,
h = 12, 600 ticks, system schedule, rule of RFC 0496 against the scale chosen here
(scratch test, not committed; ticks 1 to 24 and every twelfth sampled; currency 3 is the
fourth country):

| Run | Economy | Largest relative change of any e_c | Note |
| --- | --- | --- | --- |
| unshocked | at rest | 0 | no position, no premium |
| pops' money of country 3 doubled | alive (output 0.92) | 2.4% | e_3 0.8313 against 0.8323 at tick 600; output prices 1.048, consumer level 1.103 |
| pops' money of country 3 halved | alive (0.88) | 0.4% | e_3 1.00495 against 1.00500 |
| financier of 3 short 0.4 Y_3(0) | alive (0.79) | 25%, at tick 1 | first rate exp(0.4 / 0.641); position closed by tick 120 under both; e_3 0.999 against 1.019 at tick 600 |
| ntb x10 on every pair (ADR 0407's shock) | output 0 by tick 6 | 100% | e_3 9e-6 against 0.085 at tick 600 |
| financier of 3 long 0.4 | output 0 by tick 24 | 100% | e_3 below 1e-6 against 5e-6 |
| financier of 1 short 0.4 | output 0 by tick 60 | 100% | e_1 5.97 against 1447 |
| financier of 3 short 1.5 | output 0 by tick 120 | 100% | e_3 4.9e15 against 1.1e38 |

- Where the economy stays alive the two rules differ by the starting scale and a few percent,
  and output prices and the consumer level move together (1.048 and 1.103; 0.956 and 0.960).
- The last four runs end with no output under both rules. They are the recorded no-go of ADR
  0407, not evidence on the scale. In them posted prices of dead markets fall (0.33 in the ntb
  run) while the consumer level rises without bound (5.4e4), so the two deflators part in
  opposite directions and a dead economy's premium grows under the scale chosen here.
- No run stopped under either rule.

## The alternatives the issue names

- Leave it until the 9.9 demand system replaces the rule in P5b. The gate run of RFC 0451 is
  P5a and its members reach high inflation within 58 ticks (#1188); the table above is what
  the premium does there. The union-entry scale is wrong today whatever P5b does.
- Deflate by the price level only, Y_c(0) P_c(t) / P_c(0). Removes inflation, keeps real
  growth: a country whose potential doubles pays twice the premium on the same share of its
  output. It needs a base-normalised index per currency, re-linked at each entry, where the
  chosen form needs no state.

## Limits

- Own-price deflation: value added is valued at the enterprise's output price, with no netting
  of input prices. A relative-price shock to an area's main good moves Y_c.
- The amplifying side of the loop is not bounded. Stable for |Gamma_c Q_c| kappa below 1;
  kappa was not estimated (in the live runs output prices moved within 8% while the rate moved
  by up to 87%).
- A consumer-index scale and an actual-output scale were not run in the model; they are judged
  from the indices of the runs above.
- No full pack and no CI pack on this host. ADR 0407's gate (ignored test) was not rerun.
