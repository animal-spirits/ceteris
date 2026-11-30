//! Accessibility flags (RFC 0395; ADR 0262 A1): high contrast, reduced motion and reduced
//! transparency, read from the OS at start where it publishes them, and overridden by the
//! user's settings, which the View menu writes.

use std::process::Command;

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub reduced_transparency: bool,
}

/// The settings keys, in the order of `Flags`' fields.
pub const KEYS: [&str; 3] = ["high_contrast", "reduced_motion", "reduced_transparency"];

impl Flags {
    fn set(&mut self, key: &str, on: bool) {
        match key {
            "high_contrast" => self.high_contrast = on,
            "reduced_motion" => self.reduced_motion = on,
            "reduced_transparency" => self.reduced_transparency = on,
            _ => unreachable!("not an accessibility key: {key}"),
        }
    }

    /// `os` with each flag the settings hold put over it; the errors name bad values.
    pub fn resolve(os: Flags, settings: Option<&Settings>) -> (Flags, Vec<String>) {
        let mut flags = os;
        let mut errors = Vec::new();
        if let Some(s) = settings {
            for key in KEYS {
                match s.flag(key) {
                    Ok(Some(on)) => flags.set(key, on),
                    Ok(None) => {}
                    Err(e) => errors.push(e),
                }
            }
        }
        (flags, errors)
    }
}

/// The OS's own settings: macOS's Accessibility > Display, GNOME's high contrast and
/// animations. Elsewhere, and where the OS cannot be asked, all off.
pub fn from_os() -> Flags {
    if cfg!(target_os = "macos") {
        let read = |key: &str| {
            output("defaults", &["read", "com.apple.universalaccess", key])
                .is_some_and(|s| truthy(&s))
        };
        Flags {
            high_contrast: read("increaseContrast"),
            reduced_motion: read("reduceMotion"),
            reduced_transparency: read("reduceTransparency"),
        }
    } else if cfg!(target_os = "linux") {
        let read = |schema: &str, key: &str| output("gsettings", &["get", schema, key]);
        Flags {
            high_contrast: read("org.gnome.desktop.a11y.interface", "high-contrast")
                .is_some_and(|s| truthy(&s)),
            reduced_motion: read("org.gnome.desktop.interface", "enable-animations")
                .is_some_and(|s| !truthy(&s)),
            reduced_transparency: false,
        }
    } else {
        Flags::default()
    }
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `defaults` prints `1`, `gsettings` prints `true`.
fn truthy(s: &str) -> bool {
    matches!(s.trim(), "1" | "true")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_answers_parse() {
        assert!(truthy("1\n") && truthy("true\n"));
        assert!(!truthy("0\n") && !truthy("false\n") && !truthy(""));
    }

    #[test]
    fn settings_override_the_os_flag_by_flag() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "reduced_motion = false\nhigh_contrast = 3\n").unwrap();
        let s = Settings::load(&path).unwrap();
        let os = Flags {
            high_contrast: true,
            reduced_motion: true,
            reduced_transparency: true,
        };
        let (flags, errors) = Flags::resolve(os, Some(&s));
        assert_eq!(
            flags,
            Flags {
                high_contrast: true,
                reduced_motion: false,
                reduced_transparency: true,
            }
        );
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("high_contrast is 3"), "{errors:?}");
        assert_eq!(Flags::resolve(os, None), (os, vec![]));
    }
}
