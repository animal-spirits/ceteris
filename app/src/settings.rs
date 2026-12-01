//! The user's settings (#789): one TOML file in the platform's config folder, read at start and
//! written on each change. Never part of a scenario, a run or a hash. Keys this build does not
//! know are kept as they are, so a newer build's settings survive a session of an older one.

use std::path::{Path, PathBuf};

use crate::files::write_atomic;

/// The UI scale range of ADR 0221.
pub const UI_SCALE: std::ops::RangeInclusive<f64> = 0.85..=2.0;

pub struct Settings {
    path: PathBuf,
    table: toml::Table,
}

impl Settings {
    /// `settings.toml` in the platform's config folder (`directories`).
    pub fn default_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "Ceteris")
            .map(|d| d.config_dir().join("settings.toml"))
    }

    /// The file's settings; none yet if it does not exist.
    pub fn load(path: &Path) -> Result<Self, String> {
        let table = match std::fs::read_to_string(path) {
            Ok(text) => text
                .parse()
                .map_err(|e| format!("{}: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => toml::Table::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        Ok(Self {
            path: path.to_owned(),
            table,
        })
    }

    pub fn ui_scale(&self) -> Result<Option<f64>, String> {
        let Some(v) = self.table.get("ui_scale") else {
            return Ok(None);
        };
        v.as_float()
            .or_else(|| v.as_integer().map(|i| i as f64))
            .filter(|s| UI_SCALE.contains(s))
            .map(Some)
            .ok_or_else(|| {
                format!(
                    "{}: ui_scale is {v}, not a number from 0.85 to 2",
                    self.path.display()
                )
            })
    }

    pub fn set_ui_scale(&mut self, scale: f64) -> Result<(), String> {
        self.set("ui_scale", toml::Value::Float(scale))
    }

    /// The scenario file open when the last session saved, opened or closed.
    pub fn last_scenario(&self) -> Result<Option<PathBuf>, String> {
        match self.table.get("last_scenario") {
            None => Ok(None),
            Some(toml::Value::String(s)) => Ok(Some(PathBuf::from(s))),
            Some(v) => Err(format!(
                "{}: last_scenario is {v}, not a path",
                self.path.display()
            )),
        }
    }

    pub fn set_last_scenario(&mut self, path: &Path) -> Result<(), String> {
        let text = path
            .to_str()
            .ok_or_else(|| format!("{}: not a path a settings file can hold", path.display()))?;
        self.set("last_scenario", toml::Value::String(text.into()))
    }

    /// An on-off setting, such as the accessibility flags of RFC 0397; none if unset.
    pub fn flag(&self, key: &str) -> Result<Option<bool>, String> {
        match self.table.get(key) {
            None => Ok(None),
            Some(toml::Value::Boolean(on)) => Ok(Some(*on)),
            Some(v) => Err(format!(
                "{}: {key} is {v}, not true or false",
                self.path.display()
            )),
        }
    }

    pub fn set_flag(&mut self, key: &str, on: bool) -> Result<(), String> {
        self.set(key, toml::Value::Boolean(on))
    }

    /// Engines whose branch caches the user chose to keep (#796): not offered for deletion again.
    pub fn kept_caches(&self) -> Result<Vec<String>, String> {
        let bad = |v: &toml::Value| {
            format!(
                "{}: kept_caches is {v}, not a list of names",
                self.path.display()
            )
        };
        match self.table.get("kept_caches") {
            None => Ok(Vec::new()),
            Some(toml::Value::Array(a)) => a
                .iter()
                .map(|v| v.as_str().map(String::from).ok_or_else(|| bad(v)))
                .collect(),
            Some(v) => Err(bad(v)),
        }
    }

    pub fn keep_caches(&mut self, engines: &[String]) -> Result<(), String> {
        let mut kept = self.kept_caches().unwrap_or_default();
        for e in engines {
            if !kept.contains(e) {
                kept.push(e.clone());
            }
        }
        let list = kept.into_iter().map(toml::Value::String).collect();
        self.set("kept_caches", toml::Value::Array(list))
    }

    fn set(&mut self, key: &str, value: toml::Value) -> Result<(), String> {
        if self.table.get(key) == Some(&value) {
            return Ok(());
        }
        self.table.insert(key.into(), value);
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        write_atomic(&self.path, &self.table.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_keep_keys_this_build_does_not_know() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config/settings.toml");
        let mut s = Settings::load(&path).unwrap();
        assert_eq!(s.ui_scale(), Ok(None));
        assert_eq!(s.last_scenario(), Ok(None));
        assert_eq!(s.kept_caches(), Ok(vec![]));
        s.set_ui_scale(1.25).unwrap();
        s.set_last_scenario(Path::new("/tmp/tariff.toml")).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}reduced_motion = true\n")).unwrap();
        let mut s = Settings::load(&path).unwrap();
        assert_eq!(s.ui_scale(), Ok(Some(1.25)));
        assert_eq!(
            s.last_scenario(),
            Ok(Some(PathBuf::from("/tmp/tariff.toml")))
        );
        s.set_ui_scale(1.5).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("reduced_motion = true"), "{text}");
        assert!(text.contains("ui_scale = 1.5"), "{text}");
        s.keep_caches(&["0.1+a".into()]).unwrap();
        s.keep_caches(&["0.1+a".into(), "0.1+b".into()]).unwrap();
        let s = Settings::load(&path).unwrap();
        assert_eq!(s.kept_caches(), Ok(vec!["0.1+a".into(), "0.1+b".into()]));
    }

    #[test]
    fn a_bad_value_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "ui_scale = 7\nlast_scenario = 3\n").unwrap();
        let s = Settings::load(&path).unwrap();
        assert!(s.ui_scale().unwrap_err().contains("ui_scale is 7"));
        assert!(s.last_scenario().unwrap_err().contains("not a path"));
        std::fs::write(&path, "ui_scale = \n").unwrap();
        assert!(Settings::load(&path).is_err());
    }
}
