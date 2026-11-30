# RFC 0397. High contrast, reduced motion and reduced transparency

Status: accepted
Date: 2026-11-30
Design sections: 20; app SPEC (Look, Shell); ADRs 0137, 0140, 0221, 0262, 0458
Release: 1.0 (#793)

## Summary

The completeness audit of 2026-11-30 (row G8, #793) found the accessibility list of ADR 0221
half built: no high-contrast token set (the art inventory lists it as "not defined"), no reduced
motion or reduced transparency flags (ADR 0262 A1), and no test that every panel renders at
200%. ADR 0458 left the high contrast and reduced motion settings keys to this work. Separately,
the default theme's secondary text, drawn as ink at 0.45 to 0.8 opacity, falls below the AA
contrast ADR 0140 asks of chrome in places: 2.6:1 for the registry placeholder, 3.4:1
for a fan chart's source line. #793 recorded the direction on 2026-11-30 under
Antonio's standing instruction of that day: high-contrast tokens to WCAG 2.2 AA (4.5:1 text,
3:1 UI), the OS flags of ADR 0262, the 200% test and an accessible label on every control. The
decisions below fix the values and the behaviour.

## Decisions

### D1. What are the high-contrast tokens, and what is secondary text?

Options:

- A. A second chrome palette in `ui/tokens.slint`, chosen by a `high-contrast` flag: paper and
  sea white, ink black, rules black, the hover fill `#D6D6D6`, edit `#8C1A45`, fork `#45307F`.
  Text meets 7:1 (AAA) on every background the chrome draws it on, and control edges 3:1.
  Secondary text is one token, `muted`, an opacity of 0.8 by default and 1 in high contrast;
  the default replaces the scattered 0.45 to 0.8 so every pairing meets 4.5:1, paper on
  fork included. `src/tokens.rs`
  holds both palettes; a test computes every pairing's contrast and holds `tokens.slint` to
  them. The map's own colours (sea, land ramps, borders) are unchanged: ADR 0221's ramp check
  governs them, and the map is content, not chrome.
- B. As A, with the map also redrawn in a high-contrast set: a second set of ramps to pass the
  0221 check for one setting, when the map already reads by pattern and label (0221).
- C. Defer to the OS: Slint 1.18 exposes no high-contrast palette, so the app would show none.

Recommendation: A, because it meets the AA bar the issue set with margin, fixes the default
theme's drift below ADR 0140 in the same change, and keeps one source of each value under test.

Decision: A, recommended, under Antonio's standing go-ahead of 2026-11-30 (accepts every
recommended option); Antonio may override.
Row: ADR 0480

### D2. Where do the flags come from, and how are they kept?

Options:

- A. Read from the OS at start where it publishes them: on macOS `com.apple.universalaccess`
  (`increaseContrast`, `reduceMotion`, `reduceTransparency`), on GNOME the a11y high-contrast
  key and `enable-animations`. Elsewhere, or where the OS cannot be asked, off. Each is a
  checkable item in the View menu, and one the user sets is kept in the settings file as
  `high_contrast`, `reduced_motion` and `reduced_transparency` (booleans, ADR 0457's rules for
  bad values); a key the file holds wins over the OS, an absent one follows it.
- B. Settings only, off by default: a user who set reduced motion for every app sees motion
  until they find the menu.
- C. OS only: no way to turn high contrast on for this app alone, which ADR 0262 A1 asks for.

Recommendation: A, because it is ADR 0262 A1 as written, and the keys land with the features
that read them, as ADR 0458 requires.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0481

### D3. What do reduced motion and reduced transparency change?

Options:

- A. Reduced motion: the map recolours at each tick and does not ease between ticks (the 0137
  ease and the 0208 interpolation); nothing else in the chrome moves today, and later motion
  (0262) reads the same flag. Reduced transparency: the translucent rule and hover colours
  become their opaque blend on paper. Chart bands keep their alpha, since the overlap of a
  branch's band and its parent's is the comparison the fan chart shows, not glass.
- B. As A, with chart bands made opaque too: the parent's band would hide the branch's where
  they overlap.

Recommendation: A, because it removes every motion and every glass-like translucency the app
has without hiding data.

Decision: A, recommended, under the same go-ahead, 2026-11-30.
Row: ADR 0483

## Spec changes

- 20, introduction: the chrome's high-contrast set and the reduced motion and transparency flags
  (ADRs 0480, 0481 and 0483).
- app SPEC, Look: the two palettes, `muted`, the flags and their settings keys (D1 to D3).

## Build

`app/ui/tokens.slint`: the `high-contrast`, `reduced-motion` and `reduced-transparency` flags,
each colour chosen by them, `hover` split from `rule`, and `muted`. `app/ui/app.slint`: every
text opacity reads `Tokens.muted`, hover fills read `Tokens.hover`, and the View menu has three
checkable items bound to the flags. `app/src/tokens.rs`: `DEFAULT` and `HIGH_CONTRAST`.
`app/src/a11y.rs`: `from_os` and `Flags::resolve`. `app/src/settings.rs`: `flag`, `set_flag`.
`main.rs` sets the flags at start, writes a changed one, and stops the map's ease under reduced
motion.

Tests: both palettes meet 4.5:1 for every text pairing with and without transparency; high
contrast meets 7:1 and 3:1 for control edges; `tokens.slint` holds the palettes; settings
override the OS flag by flag and a bad value is named.

Second PR (#793): `app/src/ui_tests.rs`, on Slint's testing backend (a dev-dependency under the
Slint licence already admitted for `app/`), opens every panel of both windows at 100% and 200%
and fails on text squeezed below its minimum or past the window outside a scroll area, and on a
pointer target with no labelled accessible element at or above it. It found About clipping its
version line at 200%; About and Credits now scale and cap at the window, and the map is labelled.

Not in this RFC: following the macOS text size for the UI scale (ADR 0221) and a Windows reader
for the OS flags, both filed under #793.
