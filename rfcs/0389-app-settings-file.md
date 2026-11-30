# RFC 0389. The app's settings file

Status: accepted
Date: 2026-11-30
Design sections: app SPEC; ADRs 0220, 0221, 0454, 0455
Release: 1.0 (#789)

## Summary

The app keeps no settings: the UI scale resets at every launch, and the app SPEC promises a user
config that was never built (completeness audit of 2026-11-30, row G3, #789). #789 recorded the
direction on 2026-11-30 under Antonio's standing instruction: one TOML file in the platform's
config folder, read at start and written on change, holding the UI scale, reduced motion, high
contrast, language and the last scenario, never part of a hash. The decisions below fix the
details and which keys land now.

## Decisions

### D1. Where is the file, and how does a build read one it did not write?

Options:

- A. `settings.toml` in the platform's config folder (`directories`, the same project folder as
  the autosave of ADR 0454), read at start and written whole through a temporary file on each
  change. Keys the build does not know are kept as they are, so a newer build's settings survive
  a session of an older one. A known key with a bad value is named in the banner and its
  default used; a file that is not TOML is named and settings are not saved that session.
- B. As A, but unknown keys refused, as scenario files do (ADR 0438): a settings file holds no
  run, and refusing it after a downgrade would lose every setting for nothing.
- C. Unknown keys dropped on the next write: a downgrade erases what a newer build saved.

Recommendation: A, because settings change no result, so the file should outlive any build
that reads it, and a bad value should be visible, not silently replaced.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0457

### D2. Which keys land now?

Options:

- A. The keys of what the app has: `ui_scale` (ADR 0221's 85 to 200 percent) and
  `last_scenario`. Reduced motion and high contrast land with their features in #793, each with
  its key; a language key waits for a second shipped locale, since 1.0 ships `en` (ADR 0220).
- B. All five keys now: three would be read by nothing, a setting the user can write that
  changes nothing.

Recommendation: A, because a key without the feature that reads it fails silently, and the
file format admits new keys without a change (D1).

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0458

### D3. What does the app open at start?

Options:

- A. In order: the file named by `CETERIS_SCENARIO`; unsaved work a crash left (ADR 0455); the
  last scenario, the file of the document last opened or saved; a new scenario. A last scenario
  that no longer opens is named in the banner and a new scenario opens.
- B. Always a new scenario: the user finds their file again by hand at every launch.

Recommendation: A, because it returns the user to their work, and a crash restore still comes
first since it holds changes the file does not.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0459

## Spec changes

- app SPEC, Shell (UI scale) and Files: the settings file, its keys and the start order (D1 to
  D3).

## Build

`app/src/settings.rs`: `Settings` (`default_path`, `load`, `ui_scale`, `set_ui_scale`,
`last_scenario`, `set_last_scenario`) over a TOML table written through `files::write_atomic`.
`main.rs` applies the saved scale at start, writes it on change, keeps the last scenario on open
and save, and opens it at start after a crash restore.

Tests: in `settings.rs`, the settings round-trip and keep a key this build does not know; a bad
value is named.

Not in this RFC: following the macOS text size by default (ADR 0221), reduced motion and high
contrast (#793).
