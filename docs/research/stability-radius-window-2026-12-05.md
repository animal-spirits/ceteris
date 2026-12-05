# The stability radius over 120 ticks: what it can resolve (#1012, #1013)

Status: measured 2026-12-05 on main 0e20a48 (the CI pack calibrated as `scripts/pack-ci.sh`
does, `benchmark::world`, frictionless) and on main 9c60b1b with RFC 0431's change applied.
Tool: `crates/ceteris-calibrate/src/radius.rs` (`stability_radius_of_the_switch_set`), and for
the first table the same `grow` stepped 600 ticks from an ignored probe test (not committed).

## Question

#1012 read the E3 radius on the regenerated CI pack at 1.0022 per tick, above RFC 0426's 0.998.
The bisect put the change on the pack (#1002), not the code: five commits on the new fixture
give 1.0022, the old fixture 0.9984. Every LVA local cell sits inside its caps (a_o 0.05 against
anchor caps 0.20 to 0.51, no block limit of ADR 0267 binds), and the pack has no currency layer,
so the money anchor sees LVA at 1.8e-4 of the world index. Is the mode growing?

## Over 600 ticks

The same seeded 1e-9 perturbation under E3, geometric mean growth per tick in 40-tick windows:

| Ticks | E3 | off |
|---|---|---|
| 0-40 | 0.9924 | 0.9851 |
| 40-80 | 1.0039 | 1.0045 |
| 80-120 | 0.9981 | 0.9946 |
| 120-160 | 0.9966 | 1.0010 |
| 160-200 | 1.0047 | 0.9946 |
| 200-240 | 1.0005 | 1.0030 |
| 240-280 | 0.9967 | 1.0058 |
| 280-320 | 1.0002 | 0.9925 |
| 320-360 | 0.9983 | 1.0056 |
| 360-400 | 1.0003 | 1.0006 |
| 400-440 | 1.0004 | 0.9918 |
| 440-480 | 1.0021 | 1.0032 |
| 480-520 | 0.9991 | 0.9935 |
| 520-560 | 1.0003 | 1.0040 |
| 560-600 | 1.0021 | 1.0004 |

- **E3:** 1.0004 per tick over ticks 300 to 600, and the difference ends at 0.84 of its start.
- **Off:** 0.9996 over the same half; RFC 0393 read 0.9921 at 120 ticks.
- **Window spread:** the sd of the 40-tick mean log growth over the 15 windows is 3.1e-3 (E3) and 6.2e-3 (off).

The mode is the one RFC 0393 found under the off rule: local services, construction and
electricity of LVA, SVN and MLT (E3: local 0.84, LVA 0.72, SVN 0.23). A uniform rise of a small
province's local prices moves its households' nominal income with them, so its excess demand
hardly changes and nothing but trade and a world-wide anchor pulls the level back. The leading
eigenvalue sits at 1 within a few parts in 10^4, with a slow oscillation around it.

## What a window can resolve

With the window means' sd s and k windows in the second half, the radius's standard error is
s / sqrt(k) in log growth. At 120 ticks the half is 1.5 windows: 2.5e-3 under E3 and 5.1e-3 off,
more than the block tool's tolerance P157 (2e-3), so 0.998 and 1.002 are the same reading. At 600
ticks the half is 7.5 windows: 1.1e-3 under E3 and 2.3e-3 off by the 15-window sd; the tool,
which takes s from the second half's own seven windows, reports 8e-4 and 9e-4. Under E3 that is
inside P157; off it is at it, because the off mode's slow oscillation puts more spread between
windows. The estimate treats the windows as independent, so it is a lower bound where they are
not; it is reported beside the radius so that a reading near 1 is not taken as a verdict.

## Cost

On the CI pack the whole diagnostic, with the ablations and the tick-length check kept at 120
ticks, takes 262 s under E3 and 250 s off, against 222 s at 120 ticks.

## Outcome

RFC 0431: the radius is measured over 600 ticks and reported with its resolution; the ablations and
the tick-length check stay at 120 ticks. #1012 closed with ADRs 0562 and 0563 unchanged.
