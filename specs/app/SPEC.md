# App SPEC

Status: draft
Phase: App shell (ADR 0207), then P3 onward
Design sections: 19.1 (App shell, Map UI), 19.2, 19.4, 20, 20.3, 22.1; ADRs 0008, 0010, 0011, 0088,
0137, 0188, 0207, 0208, 0221, 0232, 0240

## Purpose

The native desktop app: one Rust process with a winit window, Slint panels and a wgpu map drawn
into a texture that Slint shows (ADR 0088), and the core in-process on its own thread pool
(ADR 0208). It reads the pack from disk and core columns directly. It owns presentation only:
it never writes state except by appending edits to the core's edit log, so it enters no run
hash. It replaced the Tauri app (React, MapLibre, ECharts) at ADR 0011 stage 3 (owner sign-off
2026-10-30).

1.0 is a pure simulator (ADRs 0239, 0240). The app has no seats, scores, objectives,
narration, era themes or local-flavour chrome; it is a lab tool for reading, editing and
comparing runs.

## Scope of the shell (ADR 0207: 0088 stages 1 and 2, time-boxed)

| Area | In the shell | Later |
|---|---|---|
| Window | winit window, Slint 1.18 on the femtovg wgpu renderer (`unstable-wgpu-30`), one wgpu device shared with the map | Multiple windows (0196, 1.x) |
| Map | Province and county fills from `provinces.fill` and `counties.fill`, feature colour texture (0010), globe only (0250: pan rotates the sphere, north up, centre latitude clamped to 85.05 degrees; labels ranked by area on the sphere), pan and zoom, ID-buffer picking; borders from the id target and labels as Slint text (ADR 0244); disputed areas of 2000 from `disputed.fill`, picked in every mode, dashed edge and hatch in the political mode (ADR 0222) | Hillshade (0137), difference maps (P3), units and arcs |
| Map modes | P1: political, terrain, resources (by group), freight cost from an origin. P2: price by good, output by sector, net exports by good, wage, unemployment (econ SPEC, App) | Every later phase adds its own |
| Panels | Mode picker, legend, inspector (province, county, disputed area with holder and claimants), province panel (markets, enterprises, pops), error banner, About with `AboutSlint` | Outliner, edit log, branch manager (P3) |
| Time | Play, pause, step, speeds 1-5, date counting days between monthly ticks, sim-bound chip; two loops and the run-ahead ring of 0208 | Run to event (#2141) |
| Input | Commands through a registry; the standard keymap's Time and Map groups (0188) | Palette, vim mode, edits from the keyboard |
| Look | 0137 token set, light and high contrast (the dark set has no values yet), shared by Slint globals and the map shader; bundled OFL fonts; UI scale 85-200% and the ramp check (0221) | Music and sound (0137) |

## Architecture

- **Workspace.** Its own cargo workspace in `app/` (owner, 2026-10-29), so Slint and wgpu stay
  out of the core's lockfile, CI and `cargo deny`. It reaches the core by path dependencies.
- **Crate layout.** `ceteris-app` binary: `map` (wgpu pipelines, camera, picking, borders,
  selection marks), `labels` (anchors and placement), `modes` (colour per feature and legend),
  `ramps` (the 0221 check), `inspect` (inspector rows), `freight` (least-cost trees on a worker
  thread), `ui` (`.slint` files compiled in by `slint-build`, flat controls in `widgets.slint`),
  `sim` (sim thread, view publishing, ring), `commands` (registry and keymap). Arrow tables are
  read through `ceteris-geo` and `ceteris-econ`. The `.fill` reader is the app's own (`fill.rs`,
  a few lines against the format of `ceteris_pack::geo::fills`), so the app does not link the
  pack builder.
- **Freight cost.** A worker thread loads `ceteris_geo::pack::Pack` at start (about 10 ms on
  the 2000 pack), checks its provinces match `web/provinces.json`, and answers origins with
  `PathCache` trees (about 7 ms each); only the latest origin is computed. A failure shows in
  the error banner and leaves the other modes working.
- **Look.** Tokens are Slint globals and `tokens.rs` for the shader. Fonts are bundled from
  `ui/fonts/` (OFL): Source Serif 4 for map labels and headings, IBM Plex Sans Condensed for
  panels, IBM Plex Mono for numbers. Controls are flat token-built toggles, not the std
  widgets' accent style. The dark (slate) theme waits for its token values, which 0137 names
  but does not give.
- **Accessibility** (RFC 0397, ADRs 0480, 0481 and 0483). `Tokens` has a second, high-contrast palette
  (black on white, accents darkened, black rules) and `muted`, the one opacity of secondary
  text (0.8, 1 in high contrast); `src/tokens.rs` holds both palettes and tests every text
  pairing at 4.5:1 (7:1 in high contrast) against `tokens.slint`. High contrast, reduced motion
  and reduced transparency are read from the OS at start (macOS universal access, GNOME), are
  checkable in View, and a value the user sets is kept in the settings file. Reduced motion
  stops the map's ease between ticks; reduced transparency flattens `rule` and `hover` onto
  paper. Chart bands keep their alpha. A test (`src/ui_tests.rs`, on Slint's testing backend
  with the bundled fonts) opens every panel of the main window and the setup window at 100% and
  200% in their default sizes, and fails on any text the layout squeezes below its own minimum
  or pushes past the window outside a scroll area, and on any pointer target with no labelled
  accessible element at or above it (Slint's own menu bar, scroll bars and AboutSlint aside).
  Fixed-size panels scale with `Tokens.scale` and cap at the window.
- **UI scale.** `Tokens.scale` (85 to 200%, View menu) multiplies type, spacing and map
  labels; panels cap at half the window so the legend and inspector never overlap. It is
  saved in the settings file (Files below); following the macOS text size waits for #793.
- **Frame.** Slint's rendering notifier (`BeforeRendering`) runs the map pass into a texture
  the size of the map viewport and hands it to an `Image`. Picking renders feature ids into an
  R32Uint target and reads back one pixel on pointer move.
- **Culling.** At load, each fill's triangles are regrouped by a 2-degree Mercator grid cell
  (`chunks`), each chunk bounded by a cap on the unit sphere; the pack's `.fill` format is
  unchanged. A frame draws only chunks that face the viewer and overlap the viewport, adjacent
  ones merged into one draw. Counties are drawn only when their fill or borders are on, or the
  sphere radius is at least 1,600 px (about 4 km per pixel); below that the hover line names no
  county.
- **Start-up.** The fills' chunks and the label anchors are built on worker threads while the
  window and GPU device start; labels appear when the anchors arrive.
- **Labels.** Placed where the camera changes (pan, zoom, keys), before the frame renders, so
  labels and map show the same frame; the label model is updated row by row, so unchanged
  labels keep their Slint items.
- **Profiling.** The `profile` cargo feature adds Tracy zones (UI frame, present, paint, labels,
  map render; sim step and view on the sim thread), frame marks and plots of the fill and border
  passes' GPU time from timestamp queries. Off by default; without it the zones compile to
  nothing.
- **Build.** `app/` is its own workspace, so its `[profile.release]` repeats the root's fat LTO
  and single codegen unit; the sim it links is built with them.
- **Colour.** Each mode maps its column to classes on the CPU once per presented tick and
  uploads 4 bytes per feature (0010). Interpolation between two ticks mixes two textures in the
  shader (0208). Panels show tick values only.
- **Sim thread.** Owns the `EconWorld`. Each finished tick publishes an immutable view (mode
  columns per province, panel rows for the selection, the date) into the ring; the frame loop
  takes the next one without blocking (step 5). A channel, not a latest-value swap, because
  the clock interpolates between consecutive ticks and must see every one. No lock is held
  while drawing.
- **Time (step 5).** `sim::Runner` steps the `EconWorld` (calibrated steady state when the
  pack has its calibration tables) on its own thread and publishes a view per tick into a
  bounded channel of 4, the run-ahead ring; it blocks when the ring is full. The frame loop
  takes at most the next view per frame without blocking. `clock::Clock` holds the presented
  tick and fraction of its month: speeds 1 to 4 are 1, 7, 30.4 and 91.3 days per second, speed
  5 presents each view as it arrives. Without the next view the date holds at the month's last
  day and the sim-bound chip shows. Tick 0 is 1 January 2000 and dates count real month lengths.
  Thinking further ahead while paused, eased slow-down and edits that drop the ring are P3
  (0208's edit rule needs the edit log).
- **Commands (step 5).** `commands` names every action and binds the standard keymap's Time
  group (Space, 1-5, +/-, F5, Shift+F5, F10) and Map group (WASD pan, Ctrl+=/-/0 zoom);
  buttons call commands by name. Keys arrive through a Slint `FocusScope`, not yet the winit
  router of 0188. Step back, run to cursor, go to date, events and alerts need P3 state; the
  registry moves to the crate P3 shares with the CLI (P3 plan, C).
- **Economy (step 6).** `econ::View` copies one tick's columns on the sim thread (prices,
  stocks, supply, orders, sales, wages, employment, output, profit, pop employment and income),
  so the frame loop never reads the world. Modes per pack province, NaN where the economy has
  no province: price of a good (buyer price over the world price index), output of a sector
  (at its market price), net exports of a traded good (market sales less the province's
  buyers' spending at delivered prices, so it counts shipments to other provinces of the same
  country too; local goods show no data), wage, unemployment (share of the labour force not
  employed). Net exports use a six-class diverging ramp (0137) split at the terciles of |x|; it
  passes the 0221 check. Moving modes upload the next view's colours to a second texture and
  the shader mixes by the clock's fraction (0208). The province panel adds the presented tick's
  markets, enterprises and pops, named by tick and date.
- **Determinism.** The app reads; edits go through the core. A headless run and an app run
  of the same ticks give the same state hash (test below).

## P3 workbench views (ADR 0323)

P3 ships the views the gate needs; the rest of the lab UI is a track after the gate. Every action
goes through the command registry shared with the CLI (0188). Starts after the shell's exit
criteria pass and the effect tables of `specs/workbench/SPEC.md` exist.

| View | Content | Test |
|---|---|---|
| W1 Branch manager and edit log | Tree of branches, fork at the cursor, step back (seek), run to tick; the edit log with source and god flag; a scenario opens pinned to this engine and pack, and one from another build opens read-only, does not run, and the banner names both builds (ADR 0440); File menu and autosave below | a headless run and an app run of one scenario give the same run hash; save and reopen give the same run hash; a killed session restores its last autosave |
| W2 Difference map | Any map mode as branch minus baseline per province, diverging ramp passing the 0221 check, sign-robustness mask hatched; picking shows the paired interval | ramp check in CI |
| W3 Fan charts | Any series for a branch and its baseline as quantile bands across members, paired-effect panel beside it; 0137 chart tokens | panel tests at 200% |
| W4 Why panel (0049) | Channel shares with intervals for a variable, province and window, run as a background job | shares sum to the total |
| W7 State names (0143) | Countries and states labelled with the English short name of the 2000 state; no names by date until P6 | every state id has a non-empty short name |

W5 (lenses, 0155) and W6 (keyboard, query bar and exports, 0188, 0197) belong to the lab-UI track
after the gate, with the additions of the S3 player study (ADR 0657): nested tooltips (0658), the
goods balance view (0659), the first divergence in a comparison (0660) and the edit preview
(0661).

Files (RFC 0388; ADR 0211: the scenario file is the save):

- **File menu** (ADR 0452). New, Open, Save, Save As and Re-simulate on This Build, over the
  platform's file dialogs; Ctrl+N, Ctrl+O, Ctrl+S (0188). A save writes the canonical text
  whole, through a temporary file. `CETERIS_SCENARIO` opens a file at start.
- **Unsaved work** (ADR 0453). A document is unsaved when its scenario differs from the one it
  was opened (after pinning) or saved as. The title stars it; New, Open and closing the window
  ask Save, Don't Save or Cancel.
- **Autosave** (ADR 0454). Three slots in the platform's local data folder, `autosave/slot-N.toml`
  and `index.toml`: a changed unsaved scenario takes the oldest slot, a branch or cursor move
  updates the newest entry, a saved document writes nothing. No time or year trigger: the file
  determines the run.
- **Restore** (ADR 0455). A session that did not end clean reopens the newest slot at its branch
  and cursor, unsaved, with a banner; `CETERIS_SCENARIO` wins.
- **Another build** (ADR 0456). A scenario from another engine or pack shows its tree and log
  and switches branches; it does not run, fork or edit. Re-simulate writes a copy pinned to
  this build as a new file, never over the original, and opens it.
- **Settings** (RFC 0389, ADRs 0457 to 0459). `settings.toml` in the platform's config folder,
  read at start and written whole on each change; keys this build does not know are kept, and a
  bad value is named in the banner with its default used. Keys: `ui_scale`, `last_scenario`,
  `kept_caches` (engines whose branch caches the user kept, not offered for deletion again;
  `specs/workbench/SPEC.md`, #796), and `high_contrast`, `reduced_motion` and
  `reduced_transparency` (ADR 0481; absent follows the OS). At start the app opens `CETERIS_SCENARIO`, else unsaved work a crash left, else the
  last scenario, else a new one. Never in a hash.

## Pedia view (ADR 0158; `specs/release/SPEC.md`, Pedia; #229)

The app bundles the pages `tools/pedia` generates: `app/build.rs` builds them from `spec/`,
`spec/rows.toml` and `docs/pedia/terms.toml` with the commit, and the app build fails where the
pedia build does (a dangling term link). Module `pedia`.

- **Terms in tooltips.** A control with a `term` (the mode toggles, the branch verbs) shows the
  term's page title in a tooltip on hover; every `term` in `ui/` is a term of the terms file.
- **Pedia panel.** `view.pedia` (F1, View menu) opens the page of the hovered term, or the term
  index when nothing is hovered, and closes the panel when it is open. The panel shows the
  page's title, text, its links as buttons that open those pages, and `Source: <file> at
  <commit>`.
- Presentation only: it reads no state and enters no hash.

## Invariants

| Invariant | Statement | Checked where |
|---|---|---|
| Read-only view | Views through the ring carry the same state hash as a headless run at every tick | `tests/sim_hash.rs` (fixture world, 24 ticks) |
| Run-ahead neutrality | Ring sizes 1 and 4 give the same hash at every tick (0208) | `tests/sim_hash.rs` |
| Picking | The id under a pixel is the feature whose triangle covers it | `tests/offscreen.rs` |
| Culling | Every triangle with a vertex on screen is in a drawn chunk; chunks keep every triangle | `chunks.rs` unit tests |
| County level of detail | Counties pick only past the threshold, or with county fill or borders on | `tests/offscreen.rs` |
| Pedia | Every term in `ui/` and in the terms file has a bundled page; every bundled page names its source and the commit | `pedia.rs` unit tests |
| Ramps | Adjacent classes at least 5 CIEDE2000 apart under normal vision and simulated protanopia, deuteranopia and tritanopia (Machado et al. 2009, severity 1); sequential lightness monotonic (0221) | `ramps.rs`, `modes.rs` unit tests |

## Parameters

None in the model. Presentation settings (speed, theme, scale, keymap) live in the user
config and enter no hash.

## Equilibrium nesting

n/a: the app computes nothing the core does not.

## Test plan

- Offscreen wgpu tests (no window): fill pipeline renders the fixture's provinces; picking;
  projection round trips (screen to lon/lat to screen) on the globe; zoom keeps the point under
  the cursor; pan follows the pointer.
- Sim tests as in Invariants, on the econ fixture.
- Ramp check in CI (unit tests in the `app` job). The political palette is categorical and
  not yet gated: two of its eight slots come within 4.7 under protanopia. The flag-hue country
  colours (art direction, 0137) replace it.
- Slint panel tests with Slint's testing backend: the inspector shows the fields of a picked
  province; every panel renders at 200% without clipping.
- Benchmark (owner's Mac, `CETERIS_BENCH=1`): frame time over a scripted
  camera path, and county recolour to screen. Exit criteria (0088, 0011 stage 1): 120 fps on
  ProMotion; a county recolour on screen within one frame plus 2 ms; panels working over the
  map.

## Open questions

- Slint licence for runtime-loaded mod markup (0088): moot in 1.0 if mods change themes and
  data only; to confirm with Slint before mods reach panel markup.
