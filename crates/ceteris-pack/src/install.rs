//! The installed layout (RFC 0404 D1): a download ships the pack configuration read-only beside
//! the executable (`config/`, or `Contents/Resources/config` in the macOS bundle), and keeps its
//! cache and the packs it builds in a per-user data folder. That folder has the repository's
//! layout, with the shipped configuration copied in, so one root serves a checkout and an install.

use std::fs;
use std::path::{Path, PathBuf};

use crate::sources::CONFIG_DIR;

/// `name` shipped with the executable in `exe_dir`: beside it, or in the bundle's `Resources`.
pub fn shipped_in(exe_dir: &Path, name: &str) -> Option<PathBuf> {
    [exe_dir.join(name), exe_dir.join("../Resources").join(name)]
        .into_iter()
        .find(|p| p.exists())
}

/// `name` shipped with the running executable.
pub fn shipped(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    shipped_in(exe.parent()?, name)
}

/// The per-user data folder (`directories`), shared with the app's autosave.
pub fn user_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Ceteris").map(|d| d.data_local_dir().to_owned())
}

/// Makes `root` an install root: every file of the shipped `config` is copied into
/// `root/crates/ceteris-pack/config` when the copy there differs, so a new release replaces it.
/// Nothing else under `root` is touched.
pub fn sync(config: &Path, root: &Path) -> Result<PathBuf, String> {
    let to = root.join(CONFIG_DIR);
    fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    let entries = fs::read_dir(config).map_err(|e| format!("{}: {e}", config.display()))?;
    for entry in entries {
        let from = entry.map_err(|e| e.to_string())?.path();
        if !from.is_file() {
            continue;
        }
        let dest = to.join(from.file_name().ok_or("unnamed file")?);
        let shipped = fs::read(&from).map_err(|e| format!("{}: {e}", from.display()))?;
        if fs::read(&dest).ok().as_ref() != Some(&shipped) {
            fs::write(&dest, shipped).map_err(|e| format!("{}: {e}", dest.display()))?;
        }
    }
    Ok(root.to_owned())
}

/// The install root of a downloaded build, None when the executable ships no configuration.
pub fn root() -> Option<PathBuf> {
    let config = shipped("config").filter(|c| c.join("sources.toml").is_file())?;
    let Some(root) = user_dir() else {
        eprintln!("ceteris: no per-user data folder; using the shipped configuration's folder");
        return config.parent().map(Path::to_owned);
    };
    if let Err(e) = sync(&config, &root) {
        eprintln!("ceteris: {e}");
    }
    Some(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_files_are_found_beside_the_executable_or_in_the_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let flat = dir.path().join("dist");
        fs::create_dir_all(flat.join("pack")).unwrap();
        assert_eq!(shipped_in(&flat, "pack"), Some(flat.join("pack")));
        assert_eq!(shipped_in(&flat, "config"), None);

        let contents = dir.path().join("Ceteris.app/Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        fs::create_dir_all(contents.join("Resources/config")).unwrap();
        let found = shipped_in(&contents.join("MacOS"), "config").unwrap();
        assert!(found.ends_with("Resources/config"));
    }

    #[test]
    fn sync_copies_changed_configuration_and_keeps_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let (config, root) = (dir.path().join("config"), dir.path().join("user"));
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("sources.toml"), "a").unwrap();
        fs::create_dir_all(root.join("data/cache")).unwrap();
        fs::write(root.join("data/cache/file.bin"), "kept").unwrap();

        assert_eq!(sync(&config, &root).unwrap(), root);
        let copy = root.join(CONFIG_DIR).join("sources.toml");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "a");
        fs::write(config.join("sources.toml"), "b").unwrap();
        sync(&config, &root).unwrap();
        assert_eq!(fs::read_to_string(&copy).unwrap(), "b");
        assert_eq!(
            fs::read_to_string(root.join("data/cache/file.bin")).unwrap(),
            "kept"
        );
    }
}
