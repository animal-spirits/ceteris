//! W1 (specs/p3/PLAN.md Branch W): the app drives the branch tree only through registry lines,
//! and the hash it shows at a cursor is the hash a headless workbench gives for the same
//! scenario, branch and tick.

use std::sync::Arc;

use ceteris_app::econ::{Layout, View};
use ceteris_app::files::{self, Autosave, Document};
use ceteris_app::session::Session;
use ceteris_app::workbench::{Host, Open};
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::edit::apply_edit;
use ceteris_econ::fixture::small_world;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_run::commands::user_edit;
use ceteris_run::store::ChunkStore;
use ceteris_run::{Branch, EditKind, Scenario, Workbench};
use ceteris_trade::TradeParams;

fn scenario() -> Scenario {
    let mut s = ceteris_run::commands::new_scenario("fixture", "test+1", vec![1]);
    s.branches.push(Branch {
        id: "tariff".into(),
        parent: Some("main".into()),
        fork_tick: Some(12),
        edits: vec![
            user_edit(13, EditKind::Policy, "tariff.0.1.0", 0.2, None),
            user_edit(20, EditKind::State, "pop.0", 1.0, None),
        ],
    });
    s
}

fn bench(s: Scenario) -> Workbench<EconWorld> {
    let dir = tempfile::tempdir().unwrap().keep();
    let store = ChunkStore::open(dir.join("cache"), "test+1").unwrap();
    Workbench::new(
        s,
        Seed(1),
        |_| {
            EconWorld::sim(
                Arc::new(small_world()),
                EconParams::default(),
                TradeParams::default(),
            )
        },
        |w, e| apply_edit(w, e).map_err(|e| e.to_string()),
        store,
    )
}

fn view(sim: &Sim<EconWorld>) -> View {
    View::new(sim, &Arc::new(Layout::new(sim.world())))
}

fn headless(branch: &str, tick: u32) -> String {
    let hash = bench(scenario()).at(branch, tick).unwrap().state_hash();
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

fn spawn() -> Host {
    let first = Open {
        scenario: Some(scenario()),
        ..Open::default()
    };
    Host::spawn(
        first,
        |s| Ok(Session::new(s.unwrap_or_else(scenario), bench)),
        view,
        || {},
    )
}

#[test]
fn registry_lines_give_the_headless_hashes_and_the_edit_log() {
    let host = spawn();
    let next = |line: Option<&str>| {
        line.inspect(|l| host.send(l));
        host.wait().expect("host alive")
    };

    let s = next(None);
    assert_eq!((s.branch.as_str(), s.cursor), ("main", 0));
    assert_eq!(s.hash, headless("main", 0));
    assert_eq!(
        s.rows
            .iter()
            .map(|r| (r.id.as_str(), r.depth))
            .collect::<Vec<_>>(),
        [("main", 0), ("tariff", 1)]
    );

    let s = next(Some("time.run-to 12"));
    assert_eq!(s.hash, headless("main", 12));
    assert_eq!(
        s.view.as_ref().map(|v| v.tick),
        Some(12),
        "the map view follows the cursor"
    );

    let s = next(Some("branch.switch tariff"));
    assert_eq!((s.branch.as_str(), s.cursor), ("tariff", 12));
    assert_eq!(
        s.hash,
        headless("main", 12),
        "the fork starts as its parent"
    );

    let s = next(Some("time.run-to 18"));
    assert_eq!(s.hash, headless("tariff", 18));
    assert_ne!(s.hash, headless("main", 18));
    assert_eq!(s.log.len(), 2);
    assert!(s.log[0].starts_with("t13 [cli] tariff.0.1.0 = 0.2"));
    assert!(s.log[1].contains("GOD"), "state edits carry the god flag");
    assert!(!s.log[0].contains("GOD"));

    let s = next(Some("time.seek 3"));
    assert_eq!(s.cursor, 12, "seek never goes before the fork tick");

    let s = next(Some("branch.fork again"));
    assert_eq!((s.branch.as_str(), s.cursor), ("again", 12));
    assert_eq!(s.rows.len(), 3);

    let s = next(Some("branch.fork again"));
    assert!(s.error.is_some(), "a duplicate id is refused");
    let s = next(Some("branch.explode"));
    assert!(s.error.is_some_and(|e| e.contains("not a branch command")));
}

#[test]
fn a_session_that_cannot_build_reports_it() {
    let host = Host::spawn(
        Open::default(),
        |_| Err("the economy did not load".into()),
        view,
        || {},
    );
    let s = host.wait().unwrap();
    assert_eq!(s.error.as_deref(), Some("the economy did not load"));
    assert!(s.rows.is_empty());
}

#[test]
fn edit_lines_write_the_branch_log_and_match_a_headless_edit() {
    let host = spawn();
    host.wait().unwrap();
    let send = |line: &str| {
        host.send(line);
        host.wait().unwrap()
    };

    send("time.run-to 6");
    let s = send("branch.edit policy tariff.0.1.0 0.2");
    assert!(s.error.is_none(), "{:?}", s.error);
    assert_eq!(s.log.len(), 1);
    assert!(s.log[0].starts_with("t6 [cli] tariff.0.1.0 = 0.2"));

    let mut want = scenario();
    want.branches[0]
        .edits
        .push(user_edit(6, EditKind::Policy, "tariff.0.1.0", 0.2, None));
    let headless = bench(want).at("main", 12).unwrap().state_hash();
    let s = send("time.run-to 12");
    let hex: String = headless.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(s.hash, hex, "UI edit gives the headless hash");

    let s = send("branch.edit state pop.0 1.0");
    assert!(s.error.is_none(), "{:?}", s.error);
    assert!(s.log[1].contains("GOD"), "state edits carry the god flag");
    let s = send("branch.edit bogus x 1");
    assert!(s.error.is_some_and(|e| e.contains("not a branch command")));
}

/// What the window does with a snapshot: the document follows it and the ring keeps it.
fn follow(host: &Host, doc: &mut Document, ring: &mut Autosave, line: &str) -> String {
    host.send(line);
    let s = host.wait().unwrap();
    assert!(s.error.is_none(), "{line}: {:?}", s.error);
    doc.update(&s);
    ring.record(doc).unwrap();
    s.hash
}

/// #787: a saved scenario, opened again, gives the same run hash and the same state hash at
/// the cursor.
#[test]
fn save_and_reopen_reproduces_the_run_hash() {
    let dir = tempfile::tempdir().unwrap();
    let mut ring = Autosave::open(&dir.path().join("autosave")).unwrap();
    let mut doc = Document::default();
    let host = spawn();
    doc.update(&host.wait().unwrap());
    follow(&host, &mut doc, &mut ring, "time.run-to 6");
    follow(
        &host,
        &mut doc,
        &mut ring,
        "branch.edit policy tariff.0.1.0 0.3",
    );
    let want = follow(&host, &mut doc, &mut ring, "time.run-to 12");
    let path = dir.path().join("saved.toml");
    doc.save(&path).unwrap();
    drop(host);

    let saved = files::read_scenario(&path).unwrap();
    assert_eq!(
        saved.run_hash("main", 1).unwrap(),
        doc.scenario.as_ref().unwrap().run_hash("main", 1).unwrap()
    );
    let host = Host::spawn(
        Open {
            scenario: Some(saved),
            path: Some(path.clone()),
            ..Open::default()
        },
        |s| Ok(Session::new(s.unwrap(), bench)),
        view,
        || {},
    );
    let mut reopened = Document::default();
    reopened.update(&host.wait().unwrap());
    assert!(!reopened.dirty());
    assert_eq!(reopened.path.as_deref(), Some(path.as_path()));
    host.send("time.run-to 12");
    assert_eq!(host.wait().unwrap().hash, want);
}

/// #787: a session killed with unsaved changes leaves them in the ring; the next start opens
/// the newest version at the branch and cursor it was left at, unsaved.
#[test]
fn a_killed_session_restores_the_last_autosave() {
    let dir = tempfile::tempdir().unwrap();
    let ring_dir = dir.path().join("autosave");
    let mut ring = Autosave::open(&ring_dir).unwrap();
    let mut doc = Document::default();
    let host = spawn();
    doc.update(&host.wait().unwrap());
    follow(&host, &mut doc, &mut ring, "time.run-to 14");
    follow(&host, &mut doc, &mut ring, "branch.fork late");
    follow(
        &host,
        &mut doc,
        &mut ring,
        "branch.edit policy tariff.0.1.0 0.4",
    );
    let want = follow(&host, &mut doc, &mut ring, "time.run-to 20");
    let kept = doc.scenario.clone().unwrap();
    // Killed: no close, no save.
    drop((host, ring));

    let ring = Autosave::open(&ring_dir).unwrap();
    let (scenario, entry) = ring.pending().unwrap().expect("an unsaved version");
    assert_eq!(scenario, kept);
    let host = Host::spawn(
        Open {
            scenario: Some(scenario),
            path: entry.source,
            restored: true,
            at: Some((entry.branch, entry.cursor)),
        },
        |s| Ok(Session::new(s.unwrap(), bench)),
        view,
        || {},
    );
    let s = host.wait().unwrap();
    assert_eq!((s.branch.as_str(), s.cursor), ("late", 20));
    assert_eq!(s.hash, want);
    let mut restored = Document::default();
    restored.update(&s);
    assert!(restored.dirty(), "restored work stays unsaved until saved");
}

/// ADR 0440: a scenario from another build opens with its tree and log, never runs, and says
/// which builds differ; switching branches still works.
#[test]
fn a_scenario_from_another_build_opens_read_only() {
    let mut old = scenario();
    old.engine = "0.0.9+abc".into();
    let host = Host::spawn(
        Open {
            scenario: Some(old),
            ..Open::default()
        },
        |s| {
            let mut s = s.unwrap();
            Ok(match s.pin("test+1", "fixture") {
                Ok(()) => Session::new(s, bench),
                Err(m) => Session::read_only(s, m.to_string()),
            })
        },
        view,
        || {},
    );
    let s = host.wait().unwrap();
    let reason = s.read_only.clone().expect("read-only");
    assert!(
        reason.contains("0.0.9+abc") && reason.contains("test+1"),
        "{reason}"
    );
    assert_eq!(s.rows.len(), 2);
    assert!(s.hash.is_empty() && s.view.is_none());
    assert_eq!(s.error.as_deref(), Some(reason.as_str()));
    for line in [
        "time.run-to 12",
        "branch.fork x",
        "branch.edit state pop.0 1.0",
    ] {
        host.send(line);
        assert_eq!(host.wait().unwrap().error.as_deref(), Some(reason.as_str()));
    }
    host.send("branch.switch tariff");
    let s = host.wait().unwrap();
    assert_eq!(s.branch, "tariff");
    assert_eq!(s.log.len(), 2, "the edit log shows");
}
