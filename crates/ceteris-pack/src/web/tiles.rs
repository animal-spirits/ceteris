//! The map's vector tiles: one PMTiles archive with a layer per geometry set, made by
//! tippecanoe (ADR 0009), which must be on PATH.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use geo::Geometry;
use sha2::{Digest, Sha256};

use super::{MAX_ZOOM, geojson};
use crate::table::hex;

/// One layer of the archive: its name, geometries and the zoom from which they are drawn.
pub struct Layer<'a> {
    pub name: &'a str,
    pub geoms: &'a [Geometry],
    pub minzoom: u32,
}

/// tippecanoe's arguments for an archive at `path` of the GeoJSON files `layers` (name, path),
/// in order.
pub fn argv(path: &Path, layers: &[(&str, &Path)]) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["-q", "-f", "-o"].map(OsString::from).into();
    args.push(path.into());
    args.extend(
        [
            "-Z0".to_owned(),
            format!("-z{MAX_ZOOM}"),
            "--no-feature-limit".to_owned(),
            "--no-tile-size-limit".to_owned(),
            "--detect-shared-borders".to_owned(),
        ]
        .map(OsString::from),
    );
    for (name, src) in layers {
        let mut layer = OsString::from(format!("{name}:"));
        layer.push(src);
        args.extend([OsString::from("-L"), layer]);
    }
    args
}

/// Writes the archive and returns `web/map.pmtiles:<layer>` -> SHA-256 of the layer's GeoJSON.
/// tippecanoe writes the same tiles in a varying order, so the inputs stand for the archive.
pub fn write(path: &Path, layers: &[Layer]) -> Result<BTreeMap<String, String>, String> {
    for layer in layers {
        super::check_name(layer.name)?;
    }
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut digests = BTreeMap::new();
    let mut sources = Vec::with_capacity(layers.len());
    for (i, layer) in layers.iter().enumerate() {
        // the layer's name goes to tippecanoe with `-L`; the file is named by position
        let src = tmp.path().join(format!("{i}.geojson"));
        let text = geojson::text(layer.geoms, layer.minzoom)
            .map_err(|e| format!("layer {}: {e}", layer.name))?;
        std::fs::write(&src, &text).map_err(|e| format!("{}: {e}", src.display()))?;
        digests.insert(
            format!("web/map.pmtiles:{}", layer.name),
            hex(Sha256::digest(text)),
        );
        sources.push((layer.name, src));
    }
    let named: Vec<(&str, &Path)> = sources.iter().map(|(n, p)| (*n, p.as_path())).collect();
    let status = Command::new("tippecanoe")
        .args(argv(path, &named))
        .status()
        .map_err(|e| format!("tippecanoe: {e}"))?;
    if !status.success() {
        return Err(format!("tippecanoe: {status}"));
    }
    Ok(digests)
}

/// The first line `tippecanoe --version` prints (on stderr, by its custom), for the manifest's
/// `tools` (ADR 0861).
pub fn version() -> Result<String, String> {
    let out = Command::new("tippecanoe")
        .arg("--version")
        .output()
        .map_err(|e| format!("tippecanoe: {e}"))?;
    let text = [&out.stdout, &out.stderr]
        .into_iter()
        .map(|b| String::from_utf8_lossy(b).into_owned())
        .find_map(|t| {
            t.lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_owned)
        });
    match text {
        Some(line) if out.status.success() => Ok(line),
        _ => Err(format!("tippecanoe --version: {}", out.status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argv_is_build_py_s() {
        let args = argv(
            Path::new("/p/web/map.pmtiles"),
            &[
                ("provinces", Path::new("/t/provinces.geojson")),
                ("counties", Path::new("/t/counties.geojson")),
            ],
        );
        let want = [
            "-q",
            "-f",
            "-o",
            "/p/web/map.pmtiles",
            "-Z0",
            "-z9",
            "--no-feature-limit",
            "--no-tile-size-limit",
            "--detect-shared-borders",
            "-L",
            "provinces:/t/provinces.geojson",
            "-L",
            "counties:/t/counties.geojson",
        ];
        assert_eq!(args, want.map(OsString::from));
    }

    #[test]
    fn layer_names_that_are_not_plain_are_refused_before_anything_is_written() {
        let dir = tempfile::tempdir().unwrap();
        for bad in ["../x", "/tmp/x", "a:b", ""] {
            let err = write(
                &dir.path().join("map.pmtiles"),
                &[Layer {
                    name: bad,
                    geoms: &[],
                    minzoom: 0,
                }],
            )
            .unwrap_err();
            assert!(err.contains("map layer name"), "{bad}: {err}");
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
