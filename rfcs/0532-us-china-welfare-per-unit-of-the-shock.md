# RFC 0532. US-China 2018 welfare: a band per unit of the shock, from both signs of the evidence

Status: accepted
Date: 2026-12-19
Design sections: 15.3, 15.7
Release: 1.0 (P4 and P5 gates; no kernel change)
Research: [us-china-welfare-band-2026-12-19.md](../docs/research/us-china-welfare-band-2026-12-19.md),
[comparable-model-benchmarks-2026-12-01.md](../docs/research/comparable-model-benchmarks-2026-12-01.md) (R1),
[us-china-welfare-sign-2026-11-30.md](../docs/research/us-china-welfare-sign-2026-11-30.md); issue #896

## Summary

This RFC is post-result. The model's value (USA +0.0044% of income, #684 fit; +0.0035% on the CI
pack) was seen first, and the case has been a wrong-sign miss of the RFC 0350 band [-0.1%,
-0.02%] of GDP since 2026-11-29 (RFC 0372, ADR 0416). It rests on the literature only. The band
compares the model's China-only shock at 2000 exposure with Fajgelbaum et al.'s all-partner 2018
tariffs at 2017 exposure, about nine times its Harberger scale H (imports covered over income
times the tariff change). Per unit of H the two like-for-like estimates with retaliation disagree
in sign: Fajgelbaum et al. -0.17, Ju et al.'s China-only wave 1 +0.30. So the case is scored per
unit of its own H, in the hull [-0.17, +0.30]. Two component tests keep a test the model can
fail: the buyer loss and the tariff revenue on imports from China, per unit of H, each within
0.5x to 2x of Fajgelbaum et al. The verdict on the full pack waits for the owner-side read of H.

## Decisions

### D1. In what unit is US welfare in the US-China case scored?

Options:

- A. Percent of GDP, as now (ADR 0364): the source shock is about nine times the case's H, so a
  model that matched Fajgelbaum et al. per unit of H would sit near a ninth of the band's centre,
  outside it.
- B. Percent of GDP after the all-partner shock of ADR 0416 D2 A: removes the partner mismatch,
  keeps the exposure one (2000 trade against 2017), and needs a second shock file transcribed from
  Fajgelbaum et al.'s Table I.
- C. Per unit of the case's own H = (US imports from China over US income at the base) x (the US
  tariff change, 0.061), measured from the pack in the run that scores the case; each source's
  figure divided by its own H.

Recommendation: C, because it is the only unit in which the case and every source are the same
size whatever the partners and the year, it needs no new shock file, and it is how the #896
comment of 2026-12-02 says the components must be stated.

Decision: C, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-19. Amends ADR
0364 for this band; supersedes ADR 0416 D2 (the all-partner shock is not needed for the band).
Row: ADR 0842

### D2. What band, per unit of H?

Options:

- A. Fajgelbaum et al. per H with RFC 0350's factor: -0.17 within 0.5x to 2x, [-0.34, -0.085].
  Excludes zero and gains, which the evidence does not (they cannot reject zero; Ju et al. find a
  gain).
- B. The hull of the like-for-like estimates with retaliation, per H: [-0.17, +0.30]: Fajgelbaum
  et al. -$7.2bn over $42.4bn; Ju et al.'s wave 1 without subsidy +0.018% over about 0.061% of
  GDP (the GDP base is an estimate). Ju et al.'s wave 5 and Caliendo and Parro (2023) give no
  coverage that was read, so they set no bound.
- C. S1's range in percent of GDP, [-0.14%, +0.02%] (#896 as filed): wide enough at the case's H
  (2.5e-4 of income on the CI pack) that almost any value passes, and it keeps D1 A's unit.

Recommendation: B, because it is the range of the evidence in the case's own unit, it admits the
sign the general-equilibrium estimate finds and the short-run estimate cannot reject, and it
still fails a gain or loss beyond either estimate. On the CI pack the model reads +0.14 per H,
inside it.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-19.
Row: ADR 0843

### D3. Is a component test added?

Options:

- A. No: the band alone is the test.
- B. The US buyer loss on goods from China (imports from China over income times the change in
  ln of their tariff-inclusive border price, `benchmark::border_pass_through`'s price, ADR 0518)
  and the change in US tariff revenue on imports from China over income, each per unit of H,
  within 0.5x to 2x of Fajgelbaum et al.'s $51bn and $34.4bn over $42.4bn: buyer loss in
  [0.60, 2.40], revenue in [0.41, 1.62]. The revenue is the balance of their stated loss, producer
  gain and net (their own $34.3bn is on a page not read).

Recommendation: B, because a band that admits both signs passes too easily alone, and these two
terms are what the literature measures directly; the revenue term tests how far imports from China
fall, which the aggregate cannot see.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-19.
Row: ADR 0844

## Remaining gap

The verdict is unchanged until it is measured: `us_china_2018_record_is_the_wrong_sign_miss`
keeps the #684 record until the scorer prints H, the ratio and the components and the full pack
is read owner-side (#1571). On the CI pack the welfare ratio is
+0.14 and the buyer loss about 0.91 per H at its 0.94 pass-through proxy (an estimate); the
revenue term is not measured.

## Spec changes

- Section 15.7, free-moment gates: the US-China welfare band is per unit of the case's H, in
  [-0.17, +0.30], with the two component bands. ADRs 0842, 0843, 0844.
- econ SPEC, US-China 2018 row of the benchmark table: points to this RFC.
