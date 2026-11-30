# RFC 0388. Save, open and autosave in the app

Status: accepted
Date: 2026-11-30
Design sections: 14.1; ADRs 0188, 0211, 0437 to 0440; app SPEC
Release: 1.0 (before the public format; #787)

## Summary

ADR 0211 makes the scenario file the save, but the app never writes one: a scenario loads only
from `CETERIS_SCENARIO`, there is no File menu, forks and edits are lost on quit, and nothing
survives a crash (completeness audit of 2026-11-30, row G1, #787). RFC 0383 left the app's
read-only view and Re-simulate step for this change. #787 recorded the direction on 2026-11-30
under Antonio's standing instruction: a File menu with New, Open, Save and Save As, the scenario
file as the save, and an autosave ring of three slots restored after a crash. The decisions
below fix the details, and one of them replaces the issue's yearly autosave on evidence.

## Decisions

### D1. How does the app open and save scenario files?

Options:

- A. A File menu (New, Open, Save, Save As, Re-simulate) over the platform's own file dialogs
  (`rfd`: the open and save panels on macOS, the XDG desktop portal on Linux, the common item
  dialog on Windows). Save writes the scenario's canonical text whole (a temporary file renamed
  over the target), so a crash during a save never leaves half a file. Ctrl+N, Ctrl+O and
  Ctrl+S as ADR 0188's keymap lists them; Save As and Re-simulate are menu and palette
  commands, since 0188 gives Ctrl+Shift+S to fork. `CETERIS_SCENARIO` still opens a file at
  start, for scripts.
- B. A path field inside the window: no platform conventions, no recent folders, no
  accessibility the platform dialog already has.
- C. Save only to a fixed folder by name: the scenario file stops being a file the user keeps
  where they choose, against ADR 0211.

Recommendation: A, because the platform dialog is what users know and what assistive technology
reads, and an atomic write keeps the one file that holds the work whole.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0452

### D2. What is unsaved, and what protects it?

Options:

- A. A document is unsaved when its scenario differs from the one it was opened or last saved
  as; a scenario is compared after pinning, so a template opened and left alone is not unsaved
  (RFC 0383 D4). The title shows the file name with a star while unsaved. New, Open and closing
  the window ask Save, Don't Save or Cancel when there is unsaved work; a document with no file
  asks for one.
- B. No prompt; rely on the autosave: work is lost from the user's view on a deliberate quit.
- C. Compare file bytes on disk: a pinned template reads as changed though nothing was edited.

Recommendation: A, because it is the convention of every document app and asks only when work
would be lost.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0453

### D3. What does the autosave keep, and when does it write?

Options:

- A. A ring of three slots, each a scenario file, in the platform's local data folder
  (`directories`: never synced, not a cache), with an index of each slot's order, time, source
  file, branch and cursor. A slot is written whenever an unsaved scenario changes (a fork or an
  edit), into the oldest slot; a move of the branch or cursor updates the newest entry. Writes
  are atomic. Nothing is written for a saved document.
- B. As A, plus a slot every N simulated years, as #787 proposed from Paradox's autosave: a
  Paradox save holds game state that cannot be recomputed, but a Ceteris scenario file
  determines its run (ADR 0211; the run hash covers everything a run reads), and a run-to
  changes no field of it. Every yearly slot would hold the same text as the last, and three
  years of running would push the last three distinct versions out of the ring.
- C. One autosave file: a damaged or unwanted last version leaves nothing earlier.

Recommendation: A, because a slot per distinct version keeps the most work for the space, and
the run is recomputed from the file. Factorio keeps three autosave slots by default; three
covers a bad last edit and the one before.

Decision: A, recommended, under the same go-ahead, 2026-11-30. B is rejected on the evidence
above.
Row: ADR 0454

### D4. What is restored after a crash?

Options:

- A. The index records whether the last session ended clean (saved, discarded or closed with
  nothing unsaved). If it did not, the next start opens the newest slot at its branch and
  cursor, as unsaved work tied to its source file, and says so in the banner. A file named by
  `CETERIS_SCENARIO` wins over the restore.
- B. Ask at start whether to restore: one more dialog before the window, for work that the
  user nearly always wants back, and it stays in the ring if not.
- C. Restore always, even after a clean close: a discarded change comes back.

Recommendation: A, because the restore happens only when work was lost, and the restored copy
stays unsaved, so the file on disk changes only when the user saves.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0455

### D5. What does the app do with a scenario from another build?

Options:

- A. It opens read-only (ADR 0440): the branch tree and edit log show and branches switch, but
  nothing runs, forks or edits, and the banner names both builds. File, Re-simulate on This
  Build writes the scenario pinned to this engine and pack as a new file (by default the old
  name and this engine) and opens it; it refuses to write over the original.
- B. Refuse to open it: the user cannot see what the file holds without the old build.
- C. Re-simulate in place: the original, the only record of the old build's results, is lost.

Recommendation: A, because it shows what can be shown, runs nothing a build did not produce,
and never changes the original.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0456

## Spec changes

- app SPEC, W1 row and a new Files paragraph: the File menu, unsaved work, the autosave ring and
  restore, the read-only view and Re-simulate (D1 to D5).

## Build

`app/src/files.rs`: `write_atomic`, `read_scenario`, `Document` (path, saved state, unsaved),
`Autosave` (ring, index, `record`, `pending`, `close`). `Session::read_only` and
`Session::restore`; the host opens a new document on request and its snapshots carry the
scenario, the document's generation, path and read-only reason. The File menu, Ctrl+N, Ctrl+O
and Ctrl+S, the close prompt and the window title in `main.rs` and `app.slint`. Dependencies:
`rfd` 0.18 (MIT) and `directories` 6 (MIT or Apache-2.0) in the app's own workspace.

Tests: in `files.rs`, unsaved after an edit and saved after a save, the ring keeping three
versions, and a killed session leaving its newest unsaved version while a closed one leaves
none; in `tests/workbench.rs`, save and reopen giving the same run hash and state hash, a
killed session restored at its branch and cursor with the same state hash, and a scenario from
another build opening read-only.

Not in this RFC: the settings file with the last scenario and the UI scale (#789).
