# Critical inputs: which input shortages cut output

Date: 2026-12-05. Issue #1018 (C1 in `reports/modelling-research-2026-11-11.md`, open question 4).
Status: study for RFC 0433.

## Question

The production step caps output at the scarcest input stock, `Y = min(VA / a_VA, min_k M_k /
coef_k)`, over every input with a positive coefficient, traded and local (econ SPEC, Production).
One input running dry zeroes the cell, and the cell's own buyers then run dry: the cascade behind
#942, #1003 and #985. Which inputs should bind, how much, and how does a rule set at the ten goods
follow the evidence, which is at finer industries?

## Evidence

Short-run substitution between intermediate inputs is near zero (Atalay 2017, AEJ Macro 9(4);
Boehm, Flaaen and Pandalai-Nayar 2019, REStat 101(1), on Japanese affiliates after the 2011
earthquake). This is why ADR 0020 runs installed capacity Leontief, and nothing here changes it
for an input that is needed. The question is whether every input is needed in the short run.

Pichler, Pangallo, del Rio-Chanona, Lafond and Farmer (2022, JEDC 144, 104527; preprint
arXiv:2102.09608, read in its INET working-paper copy, sections 1 and 2) asked IHS Markit analysts,
for each pair of the 55 WIOD industries, "Can production continue in industry X if input Y is not
available for two months?", with answers 1 (critical), 0.5 (important), 0 (not critical) or NA.
The counts reported in the published paper are 477 critical, 365 important, 2,388 not critical and
11 NA: 14.8%, 11.3% and 73.9% of the 3,230 rated pairs. Electricity and gas are critical for about
60% of industries. The paper compares five production functions (section 2.2.2): Leontief over
every input; critical and important binding fully; important inputs binding by half (output at
`min_k over critical S_k / A_k` and `over important (S_k / A_k + x_cap) / 2`, so an important
input at half its need cuts output by 25%); critical only; and linear. Their text: input bottlenecks
are most likely under Leontief and least likely under linear, a trade-off between the size of the
shocks and the rigidity of the production function. They forecast UK Q2 2020 output at -21.5%
against -22.1% measured, with a size-weighted sector correlation of 0.75 and a sector mean absolute
error near 12 percentage points; the half-binding treatment of important inputs gave "somewhat
better empirical results". The comparison table for the five functions was not read here (the
preprint copy came back truncated and arXiv rate-limited the fetch); the RFC does not rest on it.

A non-critical input in their model is used up to its stock: the industry uses `A_k x` unless the
input is non-critical and its stock is below that, and then uses the stock, so production goes on
after the stock runs out (their Eq. 16 floors inventory at zero for this reason). Imports never
bind in their model, since the UK network has no foreign supply.

## Licence

The ratings are IHS Markit's, supplied to the authors on request. No licence for redistribution was
found in the parts read; the replication record (Zenodo 10.5281/zenodo.5881855) could not be read
from here (zenodo.org refused the proxy). The pack takes only sources with a licence on record
(ADRs 0005, 0050), so the ratings themselves cannot enter it. A cost-share rule on the ICIO table
the pack already reads (OECD, terms on record) is licence-clean.

## Aggregation

The survey is at 55 industries; Ceteris has ten goods, and each pair of goods holds many pairs of
industries (services alone holds transport, wholesale, telecoms and finance). The share of
critical pairs at ten goods is not the share at 55: at the CI pack's median coefficients, the top
14.8% of the 3,200 (country, input, good) pairs are those above 0.16, which are the self-inputs,
agriculture into food, chemicals into construction and services into every good, while
electricity (0.007 to 0.109) falls below. A threshold set at ten goods would make electricity
non-critical for nearly everyone, against the survey.

So the rating belongs at the industry grid the survey used, and the ten-good rule should be the
aggregate of the industry ratings. The ICIO small edition the pack reads has 50 industries, close
to WIOD's 55 (both ISIC Rev. 4). For an aggregate input k of good g, with the industry pairs (j,
i) of the country it holds, flows Z_ji and ratings r_ji in {1, 0.5, 0}, define the binding weight

```
phi_gk = sum_(j in k, i in g) r_ji Z_ji / sum_(j in k, i in g) Z_ji
```

and bind output by

```
Y <= cap - phi_gk max(cap - M_k / coef_k, 0)
```

At one industry pair this is Pichler et al.'s half-binding rule exactly: phi 1 is Leontief in k,
phi 0.5 is `(M_k / coef_k + cap) / 2`, phi 0 never binds. It is the cost-weighted mean of the
industry cut rates when the aggregate's shortfall falls on its industries in proportion, and it is
affine in the stock, so the same-tick local chain keeps its piecewise-affine solve (below). Two
other aggregates were considered. The largest rating over the industries (exact if the shortfall
falls in proportion and output is Leontief over industries) gives phi 1 wherever any small flow is
critical, which is nearly every pair, so it is Leontief again. Serving critical uses first inside
the aggregate gives a piecewise rule with two kinks per input and needs the industry split of each
stock as state; it is the firm's best response, but the ten-good stock has no such split to
allocate.

## The industry rule

Without the ratings, each industry pair is rated from its cost share `a_ji = Z_ji / x_i` (input
per unit of gross output, all origins), with two thresholds set so the shares of rated pairs with
positive flow match the survey's marginals over all countries of the 2000 table:

- critical where `a_ji >= s_c`, the 85.2nd percentile (14.8% of pairs);
- important where `s_m <= a_ji < s_c`, the 73.9th percentile (11.3% of pairs);
- not critical below `s_m`;
- electricity, gas and steam (ICIO D35) critical wherever it is used, since the survey rates it
  critical for 60% of industries, more often than any other input, while its cost share is small.

That cost share predicts the analysts' rating is an assumption: no published test of it was found.
It is the licence-clean rule that matches the survey's marginals; P9's hindcast is where it is
tested (a supply-shock episode with output by sector, such as 2008-09 trade or 2011 Japan).

## Where it binds today

On the CI pack (`tests/fixtures/pack-ci`, recalibrated at format 11): #985's x1.1 failure is a
firm at its credit line that buys no traded input, so its province's local chain stops; #989 found
importers' fuel orders rationed while fuel piles up abroad; #1003 is a stocked origin with no
output. A cell stopped by an input with phi below 1 keeps part of its output under this rule. A
cell stopped by fuel or electricity does not, by design. The reruns are part of the RFC's gates.

## Local goods

Local inputs bind through the same-tick chain with level `G_ek(F) = s_ek + (1 - s_ek) F`, where
`s_ek` is the share of the need at capacity the stock covers. The rule above at the chain's levels
is `1 - phi_ek (1 - G_ek(F)) = s'_ek + (1 - s'_ek) F` with `s'_ek = 1 - phi_ek (1 - s_ek)`, the
same form with a higher floor, so the chain's pieces, fixed points and work bounds are unchanged.
What changes is the draw: a user that phi lets run past its input runs on less of the input than
coef times its output, so the input it uses, and the chain's balance, count `min(coef_ek Y_e,
b_ek + F_k (coef_ek cap_e - b_ek))`.

## Nesting

When no input is short, `cap - phi max(cap - M / coef, 0) = cap` exactly in floating point (the
max is 0), so outputs, draws and every state hash are bit for bit those of the Leontief rule. The
steady state, the GE reference model and the stability radius at the steady state do not change.
