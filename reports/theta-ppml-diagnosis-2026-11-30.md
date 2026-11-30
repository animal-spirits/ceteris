# Why direct PPML thetas do not reproduce the class spread (#241)

Date: 2026-11-30. Main at the branch point: see the PR. Plan item: P9 E1.

## Verdict

Cause found: the data. The pack's tariffs vary only by importer, two goods groups and agreement
membership, so the estimate is the agreement effect divided by the importer's MFN rate, nearly
the same in every class. The estimator and the class definition are not the cause.

## The miss

The 30 October audit (`reports/econ-numbers-vs-literature-2026-11-04.md`, section 1) estimated
theta per class on 2000 BACI with `gravity::theta_by_class` and got 10.9 to 14.1 for every class,
against the class values of ADRs 0023 and 0101 (2.91 to 16.91).

## Inputs

BACI does not reach the cloud: the egress proxy refuses cepii.fr (CONNECT 403, 2026-11-30). The
diagnosis below therefore works from the estimator and the pack builder's code, and checks the
mechanism with the real estimator on synthetic data. A rerun on the real data is owner-side.

## Cause: the tariff regressor carries no tariff variation of its own (data)

`econ_tariffs.arrow` (`ceteris-pack/src/econ/tariffs.rs`) has two tariff groups, primary and
manufactured. For importer d, exporter o and group G the rate is `own[d][G]`, the importer's WDI
weighted mean applied rate, outside a trade agreement, and 0 inside one. So

    ln(1 + t_odg) = c_dG (1 - A_od),    c_dG = ln(1 + own[d][G]).

`theta_by_class` puts importer-good fixed effects in the PPML. Within importer-good (d, g), c_dG
is a constant, so the regressor varies only through the agreement dummy A_od. The estimated
coefficient is the trade gap between agreement and non-agreement partners, divided by the
importer's log MFN rate. If agreement partners trade more for reasons other than the tariff (the
agreement's other provisions, and the proximity, language and history that make countries sign
one), that gap is read as a tariff elasticity. With log flows `-theta_g c_dg (1 - A) + beta A`,
where c_dg is good g's own log rate, the coefficient is about

    theta_hat_g = theta_g * c_dg / c_dG + beta / c_dG    (labelled: first-order, one importer).

The second term is common to every class. Real 2000 MFN rates are a few percent, so c_dG is small
and beta / c_dG is large; the first term is scaled by how good g's rate compares with its group's
mean, which tends to run against theta (crude oil and mining: high theta, low tariff; food and
agriculture: the reverse). Both pull every class towards one value. Adding an agreement dummy does
not help: within importer-good the regressor is then collinear with it.

Not the estimator: on data generated with the regressor the estimator sees,
`theta_by_class_recovers_known_thetas` recovers the class thetas within 5 percent. Not the class
definition: the bias is the same for any partition of the goods, since its common term does not
depend on the class.

## Checks, pass numbers fixed before the first run

Synthetic world of `tests/gravity.rs` (30 countries, `world(30, 11)`, own rates U[0.02, 0.3],
agreements on 30 percent of pairs). True theta per good from the class values (classes
[3, 5] 2.91, [6] 4.14, [0, 4] 7.68, [2] 9.27, [1] 16.91). Agreement effect beta = 0.5 log points on
every good (illustrative, of the order of the FTA effects in Baier and Bergstrand 2007). Per-good
MFN multipliers on the group rate m = [1.5, 0.2, 0.3, 2.0, 1.3, 0.7, 1.0] (illustrative).

1. `theta_by_class_reads_an_agreement_effect_as_a_tariff_elasticity`: every theta_g = 0, beta =
   0.5, regressor the pack's group rate times (1 - A). Pass: every class estimate above 1 and
   above 2 standard errors. A positive theta from data with no tariff effect at all shows the
   regressor cannot separate the two.
2. `theta_by_class_on_group_tariffs_compresses_the_class_spread`: true thetas as above, beta 0.5,
   DGP tariff the per-good rate, regressor the group rate. Pass: largest over smallest class
   estimate below 2.9, half the true 5.81.
3. `pair_effects_and_good_level_tariffs_recover_the_class_thetas`: same DGP; pooled PPML with
   pair, exporter-good and importer-good fixed effects and one slope per class on the per-good
   regressor `ln(1 + own_d m_g (1 - A_od))`. The pair effect absorbs beta; the slope is identified
   by how much more agreements raise trade in high-tariff goods. Pass: every class within 10
   percent of its theta.

## First run

All three pass.

1. Zero true theta: class estimates 3.36, 3.25, 3.29, 3.01, 2.82 (s.e. 0.06 to 0.14). Data with
   no tariff effect give a theta of about 3 in every class, the agreement effect over the mean
   log MFN rate.
2. Group tariffs: 6.65, 7.89, 14.62, 6.38, 6.59 for true 2.91, 4.14, 7.68, 9.27, 16.91 (classes in
   `CLASSES` order). Spread 2.29 against 5.81; the highest-theta class (crude oil, low MFN rate)
   comes out among the lowest.
3. Pair effects and good-level tariffs: 2.90, 4.15, 7.66, 9.18, 16.84, every class within 1
   percent.

The synthetic world's MFN rates (2 to 30 percent) are higher than 2000's, so the common term here
(about 3) is smaller than on the real data; the audit's 10.9 to 14.1 is in line with a common term
of that size at MFN rates of a few percent. That last step is an inference, not a rerun.

## Remedy

Theta per class needs tariffs that vary by good within a country pair, and pair fixed effects
(Caliendo and Parro 2015 difference across goods within a pair for the same reason). Two data
routes, neither in the pack: importer MFN rates by HS section or class (WITS/TRAINS), with the
agreement dummy as now; or bilateral applied preferential rates by product (MAcMap-HS6 2001).
Each needs a licence check under ADR 0005 and an owner-side fetch. Until then the class values of
ADRs 0023 and 0101 stay borrowed, as the audit already records. Follow-up: #806 (source, RFC for the
pack format, the pooled pair-effect estimator, rerun on 2000 BACI).
