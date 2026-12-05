# The stock term's stability region under the anchored rule and in coupled blocks

Date: 2026-12-05. Issue: #908 (items 1 and 2), for #1003. Pack: CI pack calibrated at main 0e20a48,
run at main d415033 with scratch code (not merged).

## Question

#1003 found that the money-anchored rule (E3) with the stock term on at a uniform kappa2 has an
alternating mode in Slovenian fuel at kappa2 0.005, and that capping each cell at the share P03d
of its per-market kappa2 limit (ADR 0506) evaluated at the anchored origin gain a_o still drifts
at border x1 from tick 150. #908 asks (1) what the anchored rule's stock-term region is and (2)
whether the per-market cap bounds the coupled block of ADR 0267, whose map is built at kappa2 0.

## The single market

The two rules' stock terms are the same expression, kappa2 (S - s D) / max(s D, floor), read at
T4 after clearing against this tick's target. The anchored rule's flow term a_o (l_o - lbar_g) +
kappa_b (lbar_g - lbar), with l_o = 2 (D - Q) / (D + Q), is to first order (D - Q) / Q times the
cell's own gain, a_o (1 - w_o) + kappa_b w_o (1 - W_g), w_o its weight in lbar_g and W_g the good's
weight in lbar. For a cell with a small weight that is a_o. So the single-market map of the
anchored rule is the stock-flow one of the trade SPEC (Stability region) with kappa1 replaced by
the cell's own gain, and its region is the same set of Jury conditions at that gain.

## Measurements

Linear stability radius of the tick map (ADR 0471 as amended by ADR 0572: 600 ticks, resolution
the standard error of the 40-tick window means). kappa2 per cell is min(K, 0.5 L2_cell), L2_cell
the cell's per-market limit at its own price gain (kappa1_cell for the stock-flow rule, a_o for
E3); the uniform row reads K in every cell.

| Rule | K | Radius | Mode |
|---|---|---|---|
| stock-flow | 0 | 0.9996 x/ 1.0009 | local services, SVN and LVA |
| stock-flow | 0.05 | 1.0003 x/ 1.0007 | local services, LVA; stock term 0.03 of the step |
| stock-flow | 0.1 | 1.160 | CHN fuel, same sign; stock term 0.96 of the step |
| stock-flow | 0.2 | 1.384 | CHN fuel, same sign |
| stock-flow | 0.5 | 1.267 | traded mining, fuel and chemicals of several countries |
| E3 | 0 | 1.0004 x/ 1.0008 | local services, LVA and SVN |
| E3, uniform | 0.005 | 1.031, alternating | SVN fuel |
| E3, uniform | 0.01 | 2.96, alternating | SVN fuel |
| E3 | 0.02 | 0.9993 x/ 1.0006 | local services, LVA and SVN |
| E3 | 0.05 | 1.0146 x/ 1.0116 | CHN fuel, same sign; good-level term 0.60 of the step |
| E3, limit at a_o (1 - w) + kappa_b w (1 - W) | 0.05 | 1.0151 x/ 1.0094 | CHN fuel |
| E3 | 0.5 | 1.267 | as stock-flow at 0.5 |

## Findings

1. The uniform gain is the anchored rule's single-market problem: at the per-market cap the SVN
   fuel mode is gone (1.031 at a uniform 0.005, inside at a capped 0.02). The anchored rule should
   read kappa2_cell at its own gain, as the stock-flow rule does.
2. The per-market cap does not bound the world in either rule. The first failing mode is one
   country's fuel market, same sign, with the stock term most of the step. Its own-price loop is
   inside its per-market region; what closes it is the country's input orders, wages and incomes,
   the ADR 0267 block, whose map has no stock state for a non-stored cell and is built at
   kappa2 0.
3. Under E3 the CHN fuel mode starts at a lower K (between 0.02 and 0.05) than under the
   stock-flow rule (between 0.05 and 0.1), and correcting a_o for the cell's weight in lbar_g does
   not move it. CHN is a large share of world fuel, so the good-level term acts on CHN fuel almost
   as its own gain and couples it to the country's other goods through lbar. A block map at the
   stock-flow gains does not see this.

## Implication

The stock term needs a block limit, measured in the block map with the stock state added, and
under the anchored rule the block map must run the anchored rule's own terms. With kappa2 0 by
default (ADR 0508) nothing moves until the stock term is turned on.

## Addendum, as built (#908, 2026-12-05)

Built at main 518f34a with calibration format 11. The block stock limit is read as the first exit
from the stable set, since the single-market set in K is not an interval (RFC 0432, As built). On
the CI pack the radius at kappa2 0.05 and 0.1 is 1.0005 and 0.9994 (stock-flow) and 1.0001 and
0.9990 (E3), each within its resolution of 1; the Chinese fuel mode is gone, and what remains is
a slow local mode in Latvia and Slovenia that the map has with the stock term off.
