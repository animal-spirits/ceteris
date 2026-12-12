//! W1 host: the branch session on its own thread, so a run-to over a real world never blocks
//! the frame loop. Registry lines go in; a snapshot of the tree, the edit log and the state
//! hash at the cursor comes out after each one.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_run::Scenario;
use ceteris_run::branch::Thinning;
use ceteris_run::cache::RUN_BUDGET;

use crate::branches::Row;
use crate::commands::BranchCommand;
use crate::econ::View;
use crate::effects::Pairing;
use crate::session::Session;

pub struct Snapshot {
    pub branch: String,
    pub cursor: u32,
    pub rows: Vec<Row>,
    pub log: Vec<String>,
    /// Lower-case hex of the state hash at the cursor; empty if the view did not build.
    pub hash: String,
    /// The world at the cursor, for the map to follow it.
    pub view: Option<View>,
    /// Why the last command failed, or the session could not start.
    pub error: Option<String>,
    /// The branch against its parent, for the difference map.
    pub pairing: Option<Pairing>,
    /// The scenario as it stands, for saving and autosave; None if no session started.
    pub scenario: Option<Scenario>,
    /// Counts opens: a new value is a newly opened document.
    pub generation: u64,
    /// The file the document was opened from, as the open named it.
    pub path: Option<PathBuf>,
    /// The document came from an autosave and is unsaved from the start.
    pub restored: bool,
    /// Why the scenario does not run on this build (ADR 0440).
    pub read_only: Option<String>,
    /// The thinning to offer when a command left the branch store over the run budget
    /// (ADR 0212, #838).
    pub thinning: Option<Thinning>,
    /// Bytes an accepted thinning freed.
    pub thinned: Option<u64>,
}

/// What the session opens: a scenario (None for a new one), the file it came from, and for an
/// autosave the branch and cursor it was left at.
#[derive(Clone, Debug, Default)]
pub struct Open {
    pub scenario: Option<Scenario>,
    pub path: Option<PathBuf>,
    pub restored: bool,
    pub at: Option<(String, u32)>,
}

enum Msg {
    Line(String),
    Open(Open),
    Thin(Thinning),
}

pub struct Host {
    lines: Sender<Msg>,
    snapshots: Receiver<Snapshot>,
}

/// Where the chunk store of branch runs lives: the platform's cache folder, one per engine
/// build, because a store refuses to open under another engine.
pub fn cache_root(engine: &str) -> PathBuf {
    ceteris_run::cache::store_dir(&ceteris_run::cache::default_root(), engine)
}

fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

struct Doc {
    session: Session,
    generation: u64,
    path: Option<PathBuf>,
    restored: bool,
}

fn snapshot(
    doc: &mut Doc,
    viewer: &dyn Fn(&Sim<EconWorld>) -> View,
    error: Option<String>,
    budget: Option<u64>,
) -> Snapshot {
    let session = &mut doc.session;
    let (hash, view, view_error) = match session.view() {
        Ok(sim) => (hex(sim.state_hash()), Some(viewer(&sim)), None),
        Err(e) => (String::new(), None, Some(e)),
    };
    Snapshot {
        branch: session.branch().to_owned(),
        cursor: session.cursor(),
        rows: session.rows(),
        log: session.log(),
        hash,
        view,
        error: error.or(view_error),
        pairing: session.pairing(),
        scenario: Some(session.scenario().clone()),
        generation: doc.generation,
        path: doc.path.clone(),
        restored: doc.restored,
        read_only: session.read_only_reason().map(str::to_owned),
        thinning: budget.and_then(|b| session.thinning(b)),
        thinned: None,
    }
}

fn failed(error: String) -> Snapshot {
    Snapshot {
        branch: String::new(),
        cursor: 0,
        rows: vec![],
        log: vec![],
        hash: String::new(),
        view: None,
        error: Some(error),
        pairing: None,
        scenario: None,
        generation: 0,
        path: None,
        restored: false,
        read_only: None,
        thinning: None,
        thinned: None,
    }
}

/// Opens a document: `build` makes the session for the scenario (None for a new one).
fn open(
    build: &dyn Fn(Option<Scenario>) -> Result<Session, String>,
    o: Open,
    generation: u64,
) -> Result<Doc, String> {
    let mut session = build(o.scenario)?;
    if let Some((branch, cursor)) = &o.at {
        session.restore(branch, *cursor)?;
    }
    Ok(Doc {
        session,
        generation,
        path: o.path,
        restored: o.restored,
    })
}

impl Host {
    /// Opens `first` on the new thread and publishes its first snapshot; `wake` runs after
    /// each publish. A later open that fails keeps the session it would have replaced. The
    /// thread ends when the host is dropped.
    pub fn spawn(
        first: Open,
        build: impl Fn(Option<Scenario>) -> Result<Session, String> + Send + 'static,
        viewer: impl Fn(&Sim<EconWorld>) -> View + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (lines, input) = channel::<Msg>();
        let (output, snapshots) = channel();
        std::thread::spawn(move || {
            let mut doc = match open(&build, first, 1) {
                Ok(d) => d,
                Err(e) => {
                    let _ = output.send(failed(e));
                    wake();
                    return;
                }
            };
            if output
                .send(snapshot(&mut doc, &viewer, None, None))
                .is_err()
            {
                return;
            }
            wake();
            while let Ok(msg) = input.recv() {
                let mut budget = None;
                let mut thinned = None;
                let error = match msg {
                    Msg::Line(line) => match BranchCommand::parse(&line) {
                        Some(cmd) => {
                            // A switch records nothing, so only other commands check the store.
                            if !matches!(cmd, BranchCommand::Switch(_)) {
                                budget = Some(RUN_BUDGET);
                            }
                            doc.session.execute(cmd).err()
                        }
                        None => Some(format!("not a branch command: {line}")),
                    },
                    Msg::Open(o) => match open(&build, o, doc.generation + 1) {
                        Ok(d) => {
                            doc = d;
                            None
                        }
                        Err(e) => Some(e),
                    },
                    Msg::Thin(plan) => match doc.session.thin(&plan) {
                        Ok(freed) => {
                            thinned = Some(freed);
                            None
                        }
                        Err(e) => Some(e),
                    },
                };
                let mut snap = snapshot(&mut doc, &viewer, error, budget);
                snap.thinned = thinned;
                if output.send(snap).is_err() {
                    return;
                }
                wake();
            }
        });
        Self { lines, snapshots }
    }

    /// Replaces the session's scenario; the next snapshot carries a new generation, or the
    /// error and the old session.
    pub fn open(&self, o: Open) {
        let _ = self.lines.send(Msg::Open(o));
    }

    /// Sends one registry line, such as `branch.fork tariff` or `time.run-to 24`.
    pub fn send(&self, line: &str) {
        let _ = self.lines.send(Msg::Line(line.to_owned()));
    }

    /// Applies a thinning the user accepted; the next snapshot carries the bytes it freed.
    pub fn thin(&self, plan: Thinning) {
        let _ = self.lines.send(Msg::Thin(plan));
    }

    /// The newest snapshot published since the last call. Never blocks.
    pub fn latest(&self) -> Option<Snapshot> {
        self.snapshots.try_iter().last()
    }

    /// Blocks for the next snapshot; for tests.
    pub fn wait(&self) -> Option<Snapshot> {
        self.snapshots.recv().ok()
    }
}
