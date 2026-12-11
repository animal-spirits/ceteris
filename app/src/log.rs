//! The app's log (ADR 0214): `tracing` to `ceteris.log` in the log folder, rotated to
//! `ceteris.log.1` past a size cap, `info` by default and `debug` with `CETERIS_LOG=debug`. Halts
//! and panics are logged; run contents are not. The tail goes into every repro bundle.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FILE: &str = "ceteris.log";
const PREVIOUS: &str = "ceteris.log.1";
const MAX_BYTES: u64 = 4 << 20;

/// The platform's log folder for the app.
pub fn root() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    match (cfg!(target_os = "macos"), home, state) {
        (true, Some(h), _) => h.join("Library/Logs/Ceteris"),
        (_, _, Some(s)) => s.join("ceteris"),
        (_, Some(h), _) => h.join(".local/state/ceteris"),
        _ => ceteris_run::cache::private_temp("ceteris-logs"),
    }
}

/// Appends to `dir/ceteris.log`; a write that would pass `max` bytes first moves the file to
/// `ceteris.log.1`, replacing the one there.
pub struct Rotating {
    dir: PathBuf,
    max: u64,
    file: File,
    len: u64,
}

impl Rotating {
    /// Refuses a folder another user could change, where the log could be redirected.
    pub fn open(dir: &Path, max: u64) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        ceteris_run::cache::check_private(dir).map_err(io::Error::other)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(FILE))?;
        let len = file.metadata()?.len();
        Ok(Self {
            dir: dir.to_owned(),
            max,
            file,
            len,
        })
    }

    fn rotate(&mut self) -> io::Result<()> {
        std::fs::rename(self.dir.join(FILE), self.dir.join(PREVIOUS))?;
        *self = Self::open(&self.dir, self.max)?;
        Ok(())
    }
}

impl Write for Rotating {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.len > 0 && self.len + buf.len() as u64 > self.max {
            self.rotate()?;
        }
        let n = self.file.write(buf)?;
        self.len += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Sends `tracing` events, and the `log` records of the libraries, to the rotating file in `dir`.
pub fn init(dir: &Path) -> Result<(), String> {
    let writer = Rotating::open(dir, MAX_BYTES).map_err(|e| format!("{}: {e}", dir.display()))?;
    let debug = std::env::var("CETERIS_LOG").is_ok_and(|v| v == "debug");
    tracing_subscriber::fmt()
        .with_writer(Mutex::new(writer))
        .with_max_level(if debug {
            tracing::Level::DEBUG
        } else {
            tracing::Level::INFO
        })
        .with_thread_names(true)
        .try_init()
        .map_err(|e| e.to_string())
}

/// The last `lines` lines of the log in `dir`, reaching into the rotated file when the current
/// one is shorter.
pub fn tail(dir: &Path, lines: usize) -> String {
    let read = |name| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    let text = read(PREVIOUS) + &read(FILE);
    let all: Vec<&str> = text.lines().collect();
    let mut out = all[all.len().saturating_sub(lines)..].join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_past_the_cap_and_the_tail_spans_both_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut w = Rotating::open(dir.path(), 16).unwrap();
        for line in ["one 12345\n", "two 12345\n", "three 123\n"] {
            w.write_all(line.as_bytes()).unwrap();
        }
        let read = |name| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(read(PREVIOUS), "two 12345\n");
        assert_eq!(read(FILE), "three 123\n");
        assert_eq!(tail(dir.path(), 2), "two 12345\nthree 123\n");
        assert_eq!(tail(dir.path(), 9), "two 12345\nthree 123\n");
    }

    #[cfg(unix)]
    #[test]
    fn a_log_folder_others_can_change_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join("logs");
        std::fs::create_dir(&logs).unwrap();
        std::fs::set_permissions(&logs, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(Rotating::open(&logs, 16).is_err());
        assert!(!logs.join(FILE).exists());
    }

    #[test]
    fn a_missing_log_has_an_empty_tail() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(tail(dir.path(), 5), "");
    }
}
