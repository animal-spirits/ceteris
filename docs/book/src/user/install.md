# Install and first run

The app needs a data pack: the world in 2000, built from public sources. Where it comes from:

1. If `CETERIS_PACK` names a directory, the app reads the pack there.
2. Otherwise it reads the prebuilt pack shipped beside the app, in `pack/` next to the
   executable. The download carries a pack built only from sources whose licence allows
   redistribution (RFC 0333).
3. When running from a source checkout, it reads `data/packs/2000` in the repository.

## The setup screen

When no pack is found, or the pack on disk was built for another pack format, the app opens the
setup screen ("Setting up Ceteris Paribus") instead of the map. It shows:

- the free disk space and the space the build needs;
- one row per data source, with its state: cached, partly downloaded (the next fetch resumes),
  or failing its pinned hash (fetched again);
- for sources a provider only offers by hand, the provider's page ("Open page") and the exact
  file expected. Download it, then type or paste its path into the field and press Enter; it is
  accepted only if it matches the pinned hash.

"Build the pack" starts once the disk space fits and every required source is verified. A pack
of an older format is rebuilt from the cached files without downloading them again.

On the command line, `ceteris setup` lists the sources, checks the disk, downloads what is
missing and resumes interrupted downloads; `ceteris setup --from DIR` also accepts matching
manual files found in `DIR`. It succeeds once every required file is cached and verified. Then
`ceteris pack build` builds the pack (see [Building the data pack](../developer/pack.md)).

The sources, their licences and their pins are listed in
[`sources.toml`](https://github.com/animal-spirits/ceteris/blob/main/crates/ceteris-pack/config/sources.toml) (ADRs 0005, 0050). Downloads go
to the original publishers; the app sends nothing else (see the
[privacy statement](https://github.com/animal-spirits/ceteris/blob/main/docs/privacy.md)).

## Settings

The app keeps its UI scale and the last scenario you opened in `settings.toml` in the
platform's config folder. View, UI scale sets the scale from 85% to 200%.

## When something goes wrong

If a run halts, the app shows "Report a problem" and "Open bundle folder". The halt bundle is
written locally in the format of `ceteris run`'s bundles, so `ceteris replay BUNDLE` reproduces
the halt (ADR 0214). Nothing is uploaded: you attach the bundle to an issue yourself.
