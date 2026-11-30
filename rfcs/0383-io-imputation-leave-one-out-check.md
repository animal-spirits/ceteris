# RFC 0383. IO imputation: a leave-one-out check on the ICIO economies

Status: accepted
Date: 2026-11-30
Design sections: 16; specs/econ/SPEC.md (Economies outside ICIO); ADRs 0014, 0050, 0098, 0286
Release: 1.0 (#784, completeness audit row M12)

## Summary

About 159 pack economies take an IO table imputed from an ICIO donor (ADR 0014): the donor's
input coefficients and final demand shares, value added from WDI, and the table balanced by RAS to
BACI trade (ADR 0286). The only check is aggregate, the imputed economies' value added against
ICIO's rest-of-world block (spec 16). ADR 0050 planned GLORIA to validate the imputation in the
research profile, but no GLORIA source or code exists. #784 decided (2026-11-30, under Antonio's
standing instruction of that day) a leave-country-out test on the ICIO economies, scoring
coefficients, openness and value-added shares by income group, and GLORIA as a validation-only
source after its licence check. This RFC fixes the design, the metrics and the pass rule before
any result exists, and the order of the two checks.

## Decisions

### D1. Which economies are held out, and how are they imputed?

Options:

- A. Leave one out: each pack country that is an ICIO economy with WDI GDP and population (the
  donor pool's own rule) is held out in turn and imputed by the production `impute`, with the
  pack's parts, territory and region rules and BACI trade, from the other ICIO economies. With
  about 76 economies every donor pool differs from production's by one economy, the smallest
  departure possible, and every economy is scored once.
- B. k-fold, k economies at a time: fewer runs, but each pool loses k donors, which biases the
  error upwards for economies whose nearest donors fall in the same fold, and the fold draw adds
  randomness the check does not need.
- C. Score the donor rule alone (copy the donor's coefficients, skip WDI value added and RAS):
  cheaper, but it does not test the procedure the pack runs.

Recommendation: A, because it tests the production procedure with the smallest change to its
donor pool and gives one error per economy.

Decision: A, recommended, under Antonio's standing instruction of 2026-11-30 (decide by evidence,
accepted now); Antonio may override.
Row: ADR 0437

### D2. What is scored?

Options:

- A. Four errors per economy, each against its own ICIO table:
  coefficients, the weighted absolute difference sum |a_hat - a| X / sum a X with X the true
  output (the share of intermediate flows misplaced; Lahr 2001);
  multipliers, the mean relative error of the output multipliers 1'(I - A)^-1 over goods with
  output, the quantity IO models use and the standard test of non-survey tables (Miller and Blair
  2009, chapter 8);
  value-added shares, half the L1 distance of the VA composition by good (the share of VA in the
  wrong good);
  openness, the absolute error of the import share M / (X + M - E) over all goods, BACI trade
  with the imputed output against the same trade with the true output, so that only the
  imputation's error enters and not BACI's departures from ICIO trade; undefined without BACI
  trade.
- B. Coefficients only: misses value added and openness, which the issue's decision names.
- C. Cell-by-cell relative errors: dominated by tiny coefficients that carry no flow.

Recommendation: A.

Decision: A, recommended, under the same standing instruction.
Row: ADR 0438

### D3. What passes?

Options:

- A. Against the expected error of a random donor: for each economy, the mean of the four errors
  over every other eligible ICIO economy the procedure accepts as its only donor (an economy
  without income in the ranking source is refused and left out of the mean). A metric passes when
  the production imputation beats that mean in more than half the economies where both are finite
  and unequal, at one-sided sign-test p < 0.05. Medians of both, overall and by income tercile
  (PWT GDP per person, else WDI, ranked among the held-out economies), are reported with the
  error by economy, which ADR 0050 publishes with the scorecard. A failure is a finding about the
  donor rule of ADR 0014, filed as an issue and changed only by RFC; it does not stop a pack
  build.
- B. Absolute bands (say multipliers within 10%): no published band applies to cross-country
  transfer of 10-good tables, so a band would be a number chosen without evidence.
- C. Against world mean coefficients: tests the value of any donor, not of the region and
  income rule.

Recommendation: A, because it is the paired comparison that tests the decision actually made
(nearest donor in region and income) against its natural null with a pre-registered level, and
it needs no band invented in advance.

Decision: A, recommended, under the same standing instruction. Recorded before any run on real
data; changed only by RFC.
Row: ADR 0439

### D4. GLORIA

Options:

- A. The leave-one-out check now, as it needs no new source; GLORIA as a validation-only source
  in the research profile once its licence is read from the provider (ADR 0050), scoring the
  imputed economies themselves, tracked in #817.
- B. Wait for GLORIA: leaves the imputation unchecked until a licence and a download that the
  cloud cannot fetch.

Recommendation: A.

Decision: A, recommended, under the same standing instruction.
Row: none (order of work)

## Spec changes

- Spec 16, after the RAS paragraph: the leave-one-out check, its metrics and pass rule (D1 to D3).
- specs/econ/SPEC.md, Economies outside ICIO: one sentence pointing to the check.

## Implementation

`ceteris_pack::econ::leave_out` (`leave_one_out`, `errors`, `verdicts`, `terciles`,
`from_cache`) and `ceteris pack impute-check [--pack DIR]`: a CSV row per economy on stdout, the
verdicts and the tercile medians on stderr, exit 1 when a metric fails. Tests on hand-made ICIO
economies in `crates/ceteris-pack/tests/leave_out.rs`. The run on the 2000 sources is owner-side
(the fetch cache holds ICIO, WDI and BACI); the CI pack carries no sources to impute from.

## References

- Lahr, M. L. (2001). Reconciling domestication techniques, the notion of re-exports and some
  comments on regional accounting. Economic Systems Research 13(2).
- Lenzen, M., Moran, D., Kanemoto, K. and Geschke, A. (2013). Building Eora: a global
  multi-region input-output database at high country and sector resolution. Economic Systems
  Research 25(1).
- Miller, R. E. and Blair, P. D. (2009). Input-Output Analysis: Foundations and Extensions, 2nd
  ed., chapter 8. Cambridge University Press.
