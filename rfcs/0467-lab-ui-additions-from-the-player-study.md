# RFC 0467. Lab-UI additions from the player study: nested tooltips, goods balance, first divergence, edit preview

Status: accepted
Date: 2026-12-12
Design sections: 20.2 (`specs/app/SPEC.md`, P3 workbench views); ADRs 0049, 0137, 0158, 0188, 0197, 0258, 0323, 0480
Release: 1.0, lab-UI track after the P3 gate (ADR 0323); #899, #900, #901, #902
Research: [What players and critics value in economic and grand-strategy sims](../docs/research/economic-sim-player-research-2026-12-01.md)

## Summary

The S3 player study (2026-12-01) found spec 20 already holds what players of economic and
grand-strategy sims ask for most, an explainer (ADR 0049) and a branch manager, and filed four
gaps, each needing spec text before code. This RFC writes that text for three of them and places
all of them in the lab-UI track after the P3 gate.

The fourth, #902, is already decided. Watch conditions are 0188's watchers (`:pauseon`,
`:forkon`, `:alert`, F9), which act on the UI only and so add no objective (ADRs 0241, 0242). The
default dashboard is 0258's headline set, a curated, swappable layout with output, labour,
prices, external, distribution and welfare groups side by side, never one featured line, and its
state and world dashboards and province card are the starter views; nothing in 1.0 is scored.
#902 adds no row and its code is the lab-UI track's (#208).

## Decisions

### D1. Phase of the S3 additions

Options:

- A. P3, before the gate: the gate needs none of them, and ADR 0323 ships only the views the gate
  needs before it.
- B. Lab-UI track after the P3 gate, in 1.0, with W5 and W6 (ADR 0323). The spec text lands now,
  so the track starts from decided behaviour.
- C. 1.x minors.

Recommendation: B, because the gate needs none of them (ADR 0323), and the study ties each to the
reception of comparable sims at launch (Victoria 3 at 72% with "opaque mechanics", Workers &
Resources at 55% in the first two hours), which is a 1.0 concern rather than a later minor.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0657

### D2. Nested tooltips (#899)

Options:

- A. One level: a tooltip's terms and channels open the Pedia panel or the Why panel.
- B. Nested to three levels: a value's tooltip names, as links, the Pedia terms in its text
  (0158) and, where the value has a Why decomposition (W4, 0049), its channels; a link opens a
  child tooltip beside its parent. A tooltip stays open while the pointer is over its trigger or
  over the tooltip itself, and Esc closes the deepest open one (WCAG 2.2 success criterion
  1.4.13, content on hover, which ADR 0480's AA target includes). A tooltip locks, staying open
  after the pointer leaves until Esc or a click outside, by the registry command
  `view.lock_tooltip` (0188, bound in both keymaps) or when one of its links opens a child. At
  most three levels are open; a link on the third opens its page in the Pedia or Why panel.
  From the keyboard, the lock command opens the focused control's or value's tooltip locked, Tab
  and Shift+Tab move among its links, Enter opens a child. Presentation only.
- C. Nested without a depth cap.

Recommendation: B, because nested, lockable tooltips are what the study's sources credit for
legible depth (Victoria 3 Dev Diary 29, CK3's "tooltips with tooltips", EU4's "idiot-proof
tooltips"), 1.4.13 makes hover content reachable without a pointer trick, and a cap of three
keeps the stack on screen at 200% scale; deeper reading belongs in the panels.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0658

### D3. Goods balance view (#900)

Options:

- A. Keep 20.2's market panel (supply, demand, inventory and price history per node and good).
- B. A goods balance view: for a good and a subject at any registry grain for quantities of a good
  (0258: province, state, currency area, region, world), the rows of the subject's children and a
  total, with columns production, consumption, net, imports, exports, inventory change, and
  output against capacity where the model holds capacity. Every column is a registry indicator
  with its unit (0137). Cells round for display only; the cell's tooltip and copy give the stored
  value. The table sorts by any column and groups by the subject hierarchy. A flow view draws the
  same rows as a Sankey diagram: production and imports on one side, uses and exports on the
  other. Exports of the table and series are W6's (0197).
- C. B without the flow view.

Recommendation: B, because the study's strongest signal on goods is players building this view
themselves when a game lacks it (more than 15 community planners for Satisfactory, Factorio's
Rate Calculator at 458K downloads, Factorio's own statistics rework in FFF 408), Anno 1800's
whole-ton rounding is its named complaint, and building the columns from 0258's registry keeps
one definition per number.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0659

### D4. First divergence in a comparison (#901)

Options:

- A. The first tick the two branches' state hashes differ: always the first edit's tick, so it
  says nothing about the series on show.
- B. For the series on show in W2 or W3, the first tick at or after the fork where the paired
  effect's bootstrap interval excludes zero, the same deterministic intervals as the effect
  tables; with one member, the first tick the two values differ. The comparison marks that tick
  and opens the W4 Why panel on the difference there.
- C. The first tick the difference passes a fixed relative threshold, such as 1%: ignores seed
  noise and is arbitrary per series.

Recommendation: B, because it reuses the workbench's own inference, needs no new tolerance, and
gives Democracy 4's before-and-after tracking, which the study credits, with a cause attached.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0660

### D5. Edit preview (#901)

Options:

- A. No preview: the user forks and runs.
- B. A preview is a labelled temporary fork: before an edit is committed, it runs from the edit's
  tick over a horizon (12 ticks by default, a view setting) on the branch's seed, in the
  background, and shows the series on show for the preview beside its parent. It is discarded
  unless the user keeps it, which makes it an ordinary branch. An ensemble preview is "run
  ensemble from here" (20.3). Never a formula.
- C. A formula or marginal estimate of the edit's effect.

Recommendation: B, because only the simulation can say what an edit does; the study notes
Victoria 3's previews are designer heuristics, and C would show a number the model does not
produce. The 12-tick horizon is a first estimate, one simulated year.

Decision: B, recommended, taken under Antonio's standing rule (ADR 0528), 2026-12-12.
Row: ADR 0661

## Spec changes

- 20.2: Explainer gains nested tooltips (ADR 0658); Ledgers gain the goods balance view (ADR
  0659); Branch manager gains the first divergence (ADR 0660) and the edit preview (ADR 0661);
  a closing line places them in the lab-UI track (ADR 0657).
- `specs/app/SPEC.md`, P3 workbench views: the lab-UI track line lists the S3 additions (ADR 0657).

## Tests (for the code, in the lab-UI track)

- Rendering, opening, locking or closing any tooltip changes no state hash; a fourth level never
  opens; Esc closes the deepest open tooltip; every link is reachable by Tab.
- A subject's extensive columns equal the sum over its children (0258).
- With one member, the first divergence of a branch with one edit at tick t is the first tick
  the series' values differ; with K members it is no earlier than that tick.
- A discarded preview leaves the scenario and every branch hash unchanged; a kept preview equals
  a fork with the same edit run to the same tick.
