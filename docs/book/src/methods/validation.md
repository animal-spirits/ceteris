# Validation and pre-registration

What counts as a pass is fixed before the model is scored.

- [`specs/inference/PREREGISTRATION.md`](https://github.com/animal-spirits/ceteris/blob/main/specs/inference/PREREGISTRATION.md) registers the
  periods (calibration 2000 to 2010, selection 2011 to 2018, a sealed window 2019 to 2024 read
  only by the scorer), the rules for every score, the out-of-sample scorecard, the
  leave-one-region-out protocol, the natural experiments and the held-out stylized facts. No
  metric, tolerance or target in it changes after the first score it governs, except by an RFC
  that records the old value, the new value and why.
- Spec section 15.3 lists the stylized facts, each one a calibration target, a held-out test or
  not computable in 1.0; a fact the model is fitted to is never also a test.
- The calibration and inference tools (emulators, history matching, sensitivity indices,
  ABC-SMC, simulation-based calibration, stacking) are specified in
  [`specs/inference/SPEC.md`](https://github.com/animal-spirits/ceteris/blob/main/specs/inference/SPEC.md).

One page per scorecard target and natural experiment, with data, method and result, is generated
from the scorer's output (ADR 0219) and joins this part once the scorer runs on the full pack.
