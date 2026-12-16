# Currency-union entry at a cross rate: what converts, and how static references follow

Status: study, for decision. Date: 2026-12-13. Issue #1302 (P5b; Section 9.2, RFC 0472, ADRs
0673 to 0675). Feeds RFC 0482. Read from the code at main 73be20e; no run was made for this study.

Markers: [V] read on the source page or in the code for this study; [R] recalled and not checked.

## Question

RFC 0472 converts an entrant's balances at the model's cross rate r = e_X / e_U (ADR 0673) but the
build refuses an entry while e_X and e_U differ, because prices, wages and base values are held in
local units and converting balances alone would move real value (RFC 0472 build notes, a marked
shortcut). Before the refusal is lifted: which nominal state converts, how are static per-country
references scaled mid-run, and what test shows that nothing real moved?

## Findings

1. The legal precedent converts every nominal amount at the one rate. Council Regulation (EC)
   974/98, Article 3: "The euro shall be substituted for the currency of each participating
   Member State at the conversion rate" [V]; Article 14 reads references to national currency
   units in legal instruments "as references to the euro unit according to the respective
   conversion rates", under the rounding rules of Regulation 1103/97 [V]. Regulation 1103/97
   keeps contracts continuous (Article 3) and rounds converted amounts to the nearest cent
   (Articles 4 and 5) [R; the page served no article text]. Prices, wages, contracts and
   thresholds all convert; only the unit changes. The model's analogue is: every quantity held in
   the entrant's local unit converts at r, and nothing denominated in real units or in the
   numeraire moves.
2. The entrant's local-unit run state [V, code inventory]. Levels that scale by r: posted prices of
   its provinces' cells and its destinations' buyer-price index; province wages and the wage grid;
   pop income, enterprise sales and profit; the anchor chain's last buyer prices; the monetary
   policy's price levels (`level`, `year_level`); the fiscal instrument bases (i128 minor units,
   four of eight persist between ticks); the energy wedges (i128 minor units per physical unit);
   the consumption rule's carried balance (i64) and expected income; the quarterly investment
   rule's profit, labour and capital cost sums; money tangents in gradient runs. One log level:
   the smoothed sourcing price `-(theta + 1) ln p~`, which shifts by `-(theta + 1) ln r`, and the
   derived `weight_price`, recomputed from it. The currency layer's indices and money anchor are
   already re-taken at entry (ADR 0675) and come out right once prices are converted first.
   Quantities, shares, rates, expectations of inflation and anything in the numeraire
   (short-term external debt, the rate rule's Gamma, settlement income in 2000 dollars) do not move.
3. Static per-country references read at run time are few [V]. The only nominal one is the
   enterprise loss cap `ent_loss_cap` (i64 minor units, in the layout). The wage floor is stored
   as `z w0 / P0` and multiplied by current local prices, so it is real and follows the
   conversion by itself. PIGL demand reads expenditure over B(P), homogeneous of degree zero.
   `w0`, `base_price`, `va0` and the country price level `p_c` are read at load, in calibration,
   by queries and exports, not by the tick's systems; `va0` is a real production scale at run
   time. The inputs are also the calibration record: their digest names the pack and the
   snapshot's static part, and the export writes them.
4. Two paths compare local units across currencies today, and both break neutrality at any rate
   apart from 1, entry or not [V]. The E3 buyer-price refresh sources over posted prices as posted,
   while T2 and the econ SPEC convert origin prices at e_o and destination prices at 1 / e_d
   (#1357, a code bug against the spec). Migration's utility `ln w_p` compares local nominal wages
   across countries (#1358); the pop SPEC does not say in which unit. An entry at a cross rate
   cannot leave real quantities unchanged until both read the numeraire.
5. Integer amounts cannot convert exactly in general. Balances already round to the nearest minor
   unit, ties to even, with the residual on U's mint (ADR 0674); the other integer amounts can do
   the same, with no mint counterpart since they are not money held. At a power-of-two r every
   f64 level converts exactly, and integer amounts exactly when r = 2.
6. A redenomination is the same operation as the entry's conversion without the change of
   currency. That gives a test with a reference run: a world whose entrant is redenominated by a
   factor at tick 0, with its rate set to the inverse, must follow the unconverted world, and an
   entry at the resulting cross rate must bring it back. Payments round to minor units each tick
   (1e-4 numeraire), so the two runs differ by rounding only: at most 5e-5 per payment, while
   the fixture's enterprises add 5e6 to 5.5e7 of value a month (`small_world`, population times
   `VA_PER_MILLION`) [V], a relative error near 1e-11 before any feedback. A quantity left
   unconverted is off by a factor of r, an error of order 1. A tolerance of 1e-4 relative sits
   far from both, leaving room for feedback to amplify the rounding.

## Options

Scope of the conversion:

- A. Every level in the entrant's local unit converts at r (finding 2), integer amounts to the
  nearest minor unit with ties to even, log levels shifted by ln r, derived state recomputed,
  before ADR 0675's re-take.
- B. Prices and wages only.
- C. Keep refusing entries while rates differ.

B leaves the carried balance, the investment sums and the policy price levels a factor r off, a
transfer nobody decided and an inflation print of ln r at the policy rule. C keeps every euro entry
after 2001 out of runs with the rate rule on.

Static references:

- A. A per-country unit factor `u_c` in the currency layer's state, 1 at the start and multiplied
  by r at each of the country's entries, applied where a static nominal reference is read at run
  time (today the loss cap) and carried in the snapshot.
- B. Rewrite the layout and inputs at the entry.
- C. Restate the static references in real terms.

B changes the calibration record mid-run: the input digest would no longer name the pack, and a
snapshot that rebuilds the layout from inputs would lose the rewrite. C is a larger change to
quantities that are nominal by construction (a loss cap is money). A keeps the inputs as loaded
and makes the conversion one number per country.

Cross-currency comparisons outside the trade kernel (migration):

- A. Value wages in the numeraire, `w_p e_c`, before the log.
- B. Use the real wage `ln(w_p / P_p)`.
- C. Leave as is.

A changes nothing at unit rates, so no default run moves. B is the Caliendo, Dvorkin and Parro
(2019, Econometrica) utility [R] and may be right, but it moves every run with migration on and is
a calibration question for the pop module, not part of an entry. C keeps finding 4's bias.

Test:

- A. Entry-tick exactness at r = 2 and 1/2 (every f64 level times r, bitwise; the smoothed
  sourcing log price shifted by `-(theta + 1) ln r`; integer amounts exact at 2 and within half a
  minor unit at 1/2; real quantities and amounts held in the numeraire unchanged), and the
  redenomination run of finding 6: 24 ticks before and 24 after an entry, every country's real
  quantities and numeraire values within 1e-4 relative of the unconverted run, fixed now.
- B. Entry-tick exactness only.

B cannot catch a field left out of the inventory if the field is read only in later ticks; the
trajectory test does, since a missed field is off by a factor of 2.

## Recommendation

A, A, A, A: convert every local level at the entry rate, carry static references through a unit
factor, value migration wages in the numeraire, and test exactness at the entry tick plus
redenomination neutrality over a run with the 1e-4 tolerance fixed now. #1357 and #1358 land first.

## Sources

- Council Regulation (EC) No 974/98 of 3 May 1998 on the introduction of the euro, Articles 3
  and 14. https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=CELEX:31998R0974
- Council Regulation (EC) No 1103/97 of 17 June 1997 on certain provisions relating to the
  introduction of the euro, Articles 3 to 5. https://eur-lex.europa.eu/eli/reg/1997/1103/2001-01-01/eng
- Caliendo, L., Dvorkin, M. and Parro, F. (2019). Trade and labor market dynamics. Econometrica
  87(3). [R]
- RFC 0472 and its research note; specs/money/SPEC.md (Exchange rates); specs/econ/SPEC.md
  (Currencies); the code inventory at main 73be20e.
