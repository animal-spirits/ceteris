# Least-iceberg legs from a run

Date: 2026-12-18. Issue #1483. Fed RFC 0530 (ADR 0839).

## Question

ADR 0279 gives each traded good its least-iceberg legs (`PathChoice::Iceberg`). ADR 0779 records
that no run reaches them: `Pack::load` takes `TransportParams::default()`, whose choice is
`Freight`, and nothing sets it. The legs set the taus the steady state is calibrated on, and the
static digest (ADR 0089, `encode_network_tail`) covers them. How should a run choose them, and
what does that cost?

## Precedent in the design

Two structural settings already change the calibrated steady state and so cannot be switched on
after a calibration:

- Storage (ADR 0356): `calibrate --storage` and `export --storage` build the data state with
  storage; `EconInputs::calibrate` accepts the digest of each variant.
- Raw-material storage (ADR 0541): `section.re_storage` is a section switch that pairs with a
  calibration made under `--re-storage`, refused both ways when they disagree.

A path choice is the same kind of fact. A free switch that rebuilt the legs on a freight
calibration would start the run off its steady state, which the digest check exists to refuse; a
pack configuration file would state again what the digest already fixes.

## Measurements

CI pack (`tests/fixtures/pack-ci`, 7 traded goods), release build at the branch head, `ceteris
calibrate --pack DIR --no-epsilon-fit`, one host, run one after the other:

| | Freight legs | Least-iceberg legs |
| --- | --- | --- |
| Calibrate, wall time | 589 s | 662 s |
| Goods whose legs differ from the freight lists | | 7 of 7 |
| Border friction nu, groups [3,5], [6], [0,4] | 1.7086, 0.5399, 0.3153 | 1.7154, 0.5724, 0.3219 |
| Groups [2], [1] | clamped at 0 | clamped at 0 |
| Shares at nu 0, groups [3,5], [6], [0,4] | 0.5611, 0.5981, 0.2978 | 0.5623, 0.6131, 0.3013 |
| Fitted cross-border shares, clamped groups | 0.1316, 0.2366 | 0.1316, 0.2366 |

The least-iceberg legs minimise each good's iceberg cost by construction, so at nu 0 more trade crosses a
border, and the border fit needs a slightly higher nu (by 0.4 to 6 percent) to reach the same
ICIO shares. The two clamped groups sit below their targets under both settings. The difference
is small on the CI pack; the ablation (ADR 0279's step 2) measures it on the 10-goods pack.

`ceteris run --ticks 3` on the two calibrated packs:

| Pack | Switch | Outcome |
| --- | --- | --- |
| freight | `--switch iceberg_paths` | refused: needs a pack calibrated on least-iceberg legs |
| iceberg | none | refused: calibrated on least-iceberg legs, run with the switch |
| iceberg | `--switch iceberg_paths` | exit 0, 28 s |
| freight | none | exit 0, 6 s |

Most of the 22 s difference should be the load (not timed separately): the iceberg pack first builds the data state on the graph's
freight choice, whose digest fails, then builds it on least-iceberg legs (RFC 0530,
Consequences). It is paid once per run.

## Options and recommendation

RFC 0530 D1: A, calibration-carried with a paired switch (as ADRs 0356 and 0541); B, a pack
configuration file; C, a free tick-0 switch. Recommended A: one representation of the choice (the
digest), refusal both ways, no new key, file format or hash domain.

## Limits

- The epsilon fit loads the pack on freight legs, so `calibrate --iceberg-paths` refuses
  `--fit-epsilon` until the fit takes the choice.
- The figures are from the CI pack only; the full-pack and 10-goods comparison is the ablation.
