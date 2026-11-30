# RFC 0403. Installed layout, macOS app bundle and flat source-archive names

Status: accepted
Date: 2026-11-30
Design sections: 16, 19; `specs/release/SPEC.md`; ADRs 0215, 0379
Release: 1.0, R (#802, from the #408 code PR)
Research: none (the platform rules are cited where they are used)

## Summary

The first-run path of RFC 0333 (ADR 0379) runs from a checkout but not from a download. The app
and `ceteris setup` read the pack configuration and the cache from the repository the binary was
built in (`CARGO_MANIFEST_DIR`), which a user's machine does not have; `scripts/package_app.sh`
stages a flat directory on macOS, where an app ships as a bundle; and the source archive of ADR
0215 keeps the cache's subdirectories while Zenodo stores files by name only, so two files with
the same base name would collide and a `mirror` URL could not be written from a cache name. This
RFC fixes where an installed build keeps its files, how the macOS build is packaged, and how
archive files are named.

## Decisions

### D1. Where does a downloaded build keep its configuration, cache and built packs?

Options:

- A. The configuration ships read-only with the app (`config/` beside the executables, or in the
  bundle's `Contents/Resources`). Cache and built packs live in the per-user local data folder of
  the platform (`directories`: `~/Library/Application Support/Ceteris` on macOS,
  `$XDG_DATA_HOME/ceteris` on Linux), the folder the autosave already uses (ADR 0454). That folder
  takes the repository's layout, and the shipped configuration is copied into it whenever the
  copy differs, so every pack function keeps its one root and a checkout and an install share one
  code path. Order of the root: a current directory holding the configuration, then an install,
  then the checkout. The app opens `CETERIS_PACK`, else a pack of this build's format under the
  root (the fuller pack once built), else the shipped prebuilt pack.
- B. Embed the configuration in the binaries and pass text to every reader. No copy on disk, but
  every reader of `crates/ceteris-pack/config` changes signature, and `pack fetch --record` has
  nowhere to write.
- C. Split the root into a configuration root and a data root through every pack function. The
  cleanest model, at the cost of changing about forty call sites and their tests for no change in
  behaviour.

Recommendation: A, because it gives a download the same behaviour as a checkout with one function
changed (`workspace_root`), keeps user data where the platform's conventions put
application data (Apple's File System Programming Guide: Application Support for files the app
creates and manages; XDG Base Directory specification: `$XDG_DATA_HOME`), and replaces the
configuration with each release so a stale copy cannot outlive an update. The copy is 0.4 MB.

Decision: A, taken under Antonio's standing rule of 2026-11-30 (decide on evidence, accept the
recommended option, do not wait); Antonio may override.
Row: ADR 0497

### D2. How is the macOS build packaged?

Options:

- A. An application bundle, `Ceteris.app`: `ceteris-app` and the `ceteris` CLI in
  `Contents/MacOS`; `config/`, `pack/`, the icon (`ceteris.icns`, built by `iconutil` from the
  identity icons) and the licence and notice files in `Contents/Resources`; an `Info.plist` from
  `release/macos/Info.plist` with bundle identifier `io.github.animal-spirits.ceteris`, minimum
  macOS 11.0 and the app's Cargo version. The Steam depot maps the staged tree recursively.
- B. Keep the flat directory: the executable runs, but Finder shows no app, it has no icon or
  identifier, and it cannot be signed or notarized as an app (#228).

Recommendation: A, because Apple's Bundle Programming Guide requires this structure for an
application, and code signing and notarization (#228, plan Branch D) work on a bundle. The
identifier follows the reverse-DNS form for a project hosted on GitHub without its own domain
(the convention Flathub uses), with the hyphen Apple allows in a bundle identifier. macOS 11 is
the first release on Apple silicon, the only macOS platform of RFC 0334.

Decision: A, taken under the same standing rule; Antonio may override.
Row: ADR 0498

### D3. How are files named in the source archive?

Options:

- A. Flat: `ceteris pack archive-stage` writes each cached file under its cache path with `/`
  replaced by `__`, refuses to stage two files whose names collide, and a `mirror` URL in
  `fetch.toml` ends with that name; `scripts/publish_pack_zenodo.sh` refuses a directory with
  subdirectories.
- B. One tarball per source: unique names and fewer files (Zenodo allows 100 per record), but the
  fetcher would have to unpack before it verifies a file's hash, and the per-file pins of ADR 0215
  would no longer match the mirrored object.
- C. Keep subdirectories and rely on base names being unique: true today by chance, broken by the
  first collision, which the upload would turn into a silent overwrite.

Recommendation: A, because Zenodo stores a record's files under their names alone, the per-file
SHA-256 pins stay valid for the mirrored object, and a collision is caught when staging rather
than on upload. The 100-file limit is the existing open point of `docs/pack-distribution.md`.

Decision: A, taken under the same standing rule; Antonio may override.
Row: ADR 0499

## Spec changes

- `specs/release/SPEC.md`: new section Packaging and installed layout (ADRs 0497, 0498, 0499).
- 19: the installed layout (ADR 0497) and the macOS bundle (ADR 0498).
- 16: archive names in the source archive (ADR 0499).

## Tests

- `install::tests::shipped_files_are_found_beside_the_executable_or_in_the_bundle`,
  `install::tests::sync_copies_changed_configuration_and_keeps_the_cache` (ceteris-pack).
- `archive_stages_only_verified_mirror_ok_files` (flat names),
  `mirror_urls_end_with_the_files_archive_name` (ceteris-pack `tests/setup.rs`).
- `macos_bundle_runs_the_app_binary_with_its_icon`, `both_layouts_ship_the_pack_configuration`,
  `depots_include_subdirectories` (app `tests/linux_package.rs`).

## Open points

- Owner-side, unchanged (#802 item 4): build the prebuilt pack, measure it, publish the archive
  and fill the `mirror` URLs, the scripted clean-Mac run, and the licence audit (#231).
- The bundle is unsigned until #228 brings the Developer ID; the first launch on a clean Mac goes
  through Gatekeeper's open-anyway step until then.
- Running `package_app.sh` on macOS and opening the bundle is owner-side: the cloud has no Mac.
