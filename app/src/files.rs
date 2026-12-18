//! Scenario files from the app (ADR 0211, #787): the scenario file is the save. New, Open,
//! Save and Save As read and write it whole; an autosave ring keeps the last unsaved versions,
//! and a session that did not end cleanly reopens the newest one.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use ceteris_run::Scenario;
use serde::{Deserialize, Serialize};

use crate::strings::tr;
use crate::workbench::Snapshot;

/// Autosave slots kept, oldest overwritten first.
pub const SLOTS: usize = 3;

/// Writes the file whole or not at all: a temporary file beside it, renamed over it. The
/// temporary file is created new under a name unique to this process and call; an entry already
/// at that name, a link included, is an error and is not written through.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .ok_or_else(|| tr("file-no-name", &[]))?
        .to_string_lossy();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.{}.{n}.tmp", std::process::id()));
    write_via(&tmp, path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_via(tmp: &Path, path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp)?;
    let written = file.write_all(text.as_bytes());
    drop(file);
    written
        .and_then(|()| std::fs::rename(tmp, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(tmp);
        })
}

pub fn read_scenario(path: &Path) -> Result<Scenario, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Scenario::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The open document as the window sees it: the session's scenario and where it was saved.
#[derive(Debug, Default)]
pub struct Document {
    pub path: Option<PathBuf>,
    pub scenario: Option<Scenario>,
    pub read_only: Option<String>,
    pub branch: String,
    pub cursor: u32,
    generation: u64,
    /// The scenario as last opened or saved; None for a restored autosave, unsaved from the start.
    saved: Option<Scenario>,
}

impl Document {
    /// Takes the document fields of a snapshot. A new generation is a newly opened document,
    /// whose scenario as opened (pinned to this build) is its saved state.
    pub fn update(&mut self, s: &Snapshot) {
        let Some(scenario) = &s.scenario else { return };
        if s.generation != self.generation {
            self.generation = s.generation;
            self.path = s.path.clone();
            self.saved = (!s.restored).then(|| scenario.clone());
        }
        self.scenario = Some(scenario.clone());
        self.read_only = s.read_only.clone();
        self.branch = s.branch.clone();
        self.cursor = s.cursor;
    }

    pub fn dirty(&self) -> bool {
        self.scenario.is_some() && self.scenario != self.saved
    }

    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        let scenario = self
            .scenario
            .as_ref()
            .ok_or_else(|| tr("file-none-open", &[]))?;
        write_atomic(path, &scenario.to_toml())?;
        self.path = Some(path.to_owned());
        self.saved = Some(scenario.clone());
        Ok(())
    }

    /// The file name, or "Untitled" before the first save.
    pub fn name(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || tr("document-untitled", &[]),
            |n| n.to_string_lossy().into_owned(),
        )
    }
}

/// One autosave: the slot file it is in, its order, and where the user was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub slot: usize,
    pub seq: u64,
    /// Seconds since the Unix epoch.
    pub written: u64,
    pub source: Option<PathBuf>,
    pub branch: String,
    pub cursor: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    /// The last session ended with nothing unsaved: saved, discarded or closed.
    clean: bool,
    entries: Vec<Entry>,
}

/// The autosave ring in one folder: `slot-N.toml` scenario files and `index.toml`.
pub struct Autosave {
    dir: PathBuf,
    index: Index,
    /// The newest slot's scenario, so an unchanged scenario is not written twice.
    last: Option<Scenario>,
}

impl Autosave {
    /// The platform's local data folder (`directories`): never synced, not a cache.
    pub fn default_dir() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "Ceteris")
            .map(|d| d.data_local_dir().join("autosave"))
    }

    pub fn open(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join("index.toml");
        let index = match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Index {
                clean: true,
                entries: vec![],
            },
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut ring = Self {
            dir: dir.to_owned(),
            index,
            last: None,
        };
        ring.last = ring
            .newest()
            .and_then(|e| read_scenario(&ring.slot(e.slot)).ok());
        Ok(ring)
    }

    fn slot(&self, n: usize) -> PathBuf {
        self.dir.join(format!("slot-{n}.toml"))
    }

    fn newest(&self) -> Option<&Entry> {
        self.index.entries.iter().max_by_key(|e| e.seq)
    }

    /// The entries, newest first.
    pub fn entries(&self) -> Vec<Entry> {
        let mut v = self.index.entries.clone();
        v.sort_by_key(|e| std::cmp::Reverse(e.seq));
        v
    }

    /// What a session that did not end cleanly left unsaved: the newest slot's scenario and
    /// where the user was in it.
    pub fn pending(&self) -> Result<Option<(Scenario, Entry)>, String> {
        if self.index.clean {
            return Ok(None);
        }
        let Some(e) = self.newest() else {
            return Ok(None);
        };
        Ok(Some((read_scenario(&self.slot(e.slot))?, e.clone())))
    }

    /// Keeps the document: a changed unsaved scenario takes the oldest slot, a move of the
    /// cursor or branch updates the newest entry, and a saved or discarded document marks the
    /// session clean.
    pub fn record(&mut self, doc: &Document) -> Result<(), String> {
        let Some(scenario) = doc.scenario.as_ref() else {
            return Ok(());
        };
        if !doc.dirty() {
            if self.index.clean {
                return Ok(());
            }
            self.index.clean = true;
            return self.write_index();
        }
        let written = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if self.last.as_ref() != Some(scenario) {
            let slot = if self.index.entries.len() < SLOTS {
                self.index.entries.len()
            } else {
                let oldest = self.index.entries.iter().min_by_key(|e| e.seq);
                oldest.map_or(0, |e| e.slot)
            };
            write_atomic(&self.slot(slot), &scenario.to_toml())?;
            let seq = self.newest().map_or(1, |e| e.seq + 1);
            self.index.entries.retain(|e| e.slot != slot);
            self.index.entries.push(Entry {
                slot,
                seq,
                written,
                source: doc.path.clone(),
                branch: doc.branch.clone(),
                cursor: doc.cursor,
            });
            self.last = Some(scenario.clone());
        } else {
            let seq = self.newest().map(|e| e.seq);
            let e = self.index.entries.iter_mut().find(|e| Some(e.seq) == seq);
            let Some(e) = e else { return Ok(()) };
            let same = (&e.source, &e.branch, e.cursor) == (&doc.path, &doc.branch, doc.cursor);
            if same && !self.index.clean {
                return Ok(());
            }
            (e.source, e.branch, e.cursor, e.written) =
                (doc.path.clone(), doc.branch.clone(), doc.cursor, written);
        }
        self.index.clean = false;
        self.write_index()
    }

    /// The session ends with nothing unsaved.
    pub fn close(&mut self) -> Result<(), String> {
        self.index.clean = true;
        self.write_index()
    }

    fn write_index(&self) -> Result<(), String> {
        let text = toml::to_string(&self.index).expect("index serializes");
        write_atomic(&self.dir.join("index.toml"), &text)
    }
}

#[cfg(test)]
mod tests {
    use ceteris_run::EditKind;
    use ceteris_run::commands::{add_edit, new_scenario, user_edit};

    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_link_at_the_temporary_name_is_not_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        std::fs::write(&victim, "keep").unwrap();
        let tmp = dir.path().join(".save.toml.tmp");
        std::os::unix::fs::symlink(&victim, &tmp).unwrap();
        let path = dir.path().join("save.toml");
        assert!(write_via(&tmp, &path, "new").is_err());
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
        assert!(!path.exists());
        write_atomic(&path, "saved").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "saved");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
    }

    fn snap(scenario: &Scenario, generation: u64, restored: bool, cursor: u32) -> Snapshot {
        Snapshot {
            branch: "main".into(),
            cursor,
            rows: vec![],
            log: vec![],
            hash: String::new(),
            view: None,
            error: None,
            pairing: None,
            scenario: Some(scenario.clone()),
            generation,
            path: None,
            restored,
            read_only: None,
            thinning: None,
            thinned: None,
        }
    }

    fn edited(s: &Scenario, tick: u32) -> Scenario {
        let e = user_edit(tick, EditKind::Policy, "tariff.0.1.0", 0.2, None);
        add_edit(s, "main", e).unwrap()
    }

    #[test]
    fn a_document_is_dirty_after_an_edit_and_clean_after_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let s0 = new_scenario("p", 2000, "e", vec![1]);
        let mut doc = Document::default();
        doc.update(&snap(&s0, 1, false, 0));
        assert!(!doc.dirty(), "a newly opened scenario is its saved state");
        assert_eq!(doc.name(), "Untitled");
        doc.update(&snap(&edited(&s0, 3), 1, false, 3));
        assert!(doc.dirty());
        let path = dir.path().join("a.toml");
        doc.save(&path).unwrap();
        assert!(!doc.dirty());
        assert_eq!(doc.name(), "a.toml");
        assert_eq!(read_scenario(&path).unwrap(), edited(&s0, 3));
        doc.update(&snap(&s0, 2, true, 0));
        assert!(doc.dirty(), "a restored autosave is unsaved");
        assert_eq!(doc.path, None, "a new generation takes its own path");
    }

    #[test]
    fn the_ring_keeps_three_versions_and_overwrites_the_oldest() {
        let dir = tempfile::tempdir().unwrap();
        let mut ring = Autosave::open(dir.path()).unwrap();
        let s0 = new_scenario("p", 2000, "e", vec![1]);
        let mut doc = Document::default();
        doc.update(&snap(&s0, 1, false, 0));
        ring.record(&doc).unwrap();
        assert!(
            ring.entries().is_empty(),
            "nothing unsaved, nothing written"
        );
        for t in 1..=4 {
            doc.update(&snap(&edited(&s0, t), 1, false, t));
            ring.record(&doc).unwrap();
            ring.record(&doc).unwrap();
        }
        let e = ring.entries();
        assert_eq!(e.iter().map(|e| e.seq).collect::<Vec<_>>(), [4, 3, 2]);
        assert_eq!(e[0].slot, 0, "the fourth version took the first slot");
        doc.update(&snap(&edited(&s0, 4), 1, false, 9));
        ring.record(&doc).unwrap();
        assert_eq!(
            ring.entries()[0].cursor,
            9,
            "a move updates the newest entry"
        );
        assert_eq!(ring.entries().len(), SLOTS);
    }

    #[test]
    fn a_killed_session_leaves_its_newest_unsaved_version_and_a_closed_one_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let s0 = new_scenario("p", 2000, "e", vec![1]);
        let mut doc = Document::default();
        doc.update(&snap(&s0, 1, false, 0));
        let mut ring = Autosave::open(dir.path()).unwrap();
        doc.update(&snap(&edited(&s0, 5), 1, false, 7));
        ring.record(&doc).unwrap();
        drop(ring);

        let ring = Autosave::open(dir.path()).unwrap();
        let (s, e) = ring.pending().unwrap().expect("the kill left an autosave");
        assert_eq!(s, edited(&s0, 5));
        assert_eq!((e.branch.as_str(), e.cursor), ("main", 7));

        let mut ring = ring;
        ring.close().unwrap();
        assert!(
            Autosave::open(dir.path())
                .unwrap()
                .pending()
                .unwrap()
                .is_none()
        );

        let mut ring = Autosave::open(dir.path()).unwrap();
        doc.update(&snap(&edited(&s0, 6), 1, false, 7));
        ring.record(&doc).unwrap();
        doc.save(&dir.path().join("b.toml")).unwrap();
        ring.record(&doc).unwrap();
        assert!(
            Autosave::open(dir.path())
                .unwrap()
                .pending()
                .unwrap()
                .is_none(),
            "a saved document leaves nothing to restore"
        );
    }
}
