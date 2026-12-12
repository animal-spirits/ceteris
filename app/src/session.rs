//! W1 session: the scenario's branch tree, a cursor on one branch, and the verbs fork, seek
//! and run-to over the run crate's workbench (specs/p3/PLAN.md Branch W). Views are read off
//! `Workbench::at`, so the app sees the hashes a headless run of the same scenario gives.

use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_run::branch::Thinning;
use ceteris_run::{Branch, RunError, Scenario, Workbench};

use crate::branches::{self, Node, Row};
use crate::commands::BranchCommand;
use crate::effects::Pairing;

type Make = Box<dyn Fn(Scenario) -> Workbench<EconWorld>>;

pub struct Session {
    scenario: Scenario,
    /// None for a scenario made with another build: it shows its tree and log, and never runs
    /// (ADR 0440).
    run: Option<(Make, Workbench<EconWorld>)>,
    /// Why the scenario does not run here: the build mismatch, naming both builds.
    read_only: Option<String>,
    branch: String,
    cursor: u32,
    last_tick: u32,
}

impl Session {
    /// Starts on the first branch at tick 0. `make` builds a workbench for a scenario; it is
    /// called again whenever a fork changes the tree.
    pub fn new(
        scenario: Scenario,
        make: impl Fn(Scenario) -> Workbench<EconWorld> + 'static,
    ) -> Self {
        let bench = make(scenario.clone());
        Self::build(scenario, Some((Box::new(make), bench)), None)
    }

    /// A scenario from another build (ADR 0440): `reason` names both builds.
    pub fn read_only(scenario: Scenario, reason: String) -> Self {
        Self::build(scenario, None, Some(reason))
    }

    fn build(
        scenario: Scenario,
        run: Option<(Make, Workbench<EconWorld>)>,
        read_only: Option<String>,
    ) -> Self {
        // The callers refuse a scenario with no branch; were one to get here, every branch
        // lookup names the empty id as unknown instead of the session panicking.
        let mut s = Self {
            branch: scenario
                .branches
                .first()
                .map(|b| b.id.clone())
                .unwrap_or_default(),
            scenario,
            run,
            read_only,
            cursor: 0,
            last_tick: 0,
        };
        s.follow();
        s
    }

    /// Tells the workbench which branch is on show: a thinning never widens it.
    fn follow(&mut self) {
        if let Some((_, bench)) = &mut self.run {
            bench.set_live(&self.branch);
        }
    }

    pub fn scenario(&self) -> &Scenario {
        &self.scenario
    }

    pub fn read_only_reason(&self) -> Option<&str> {
        self.read_only.as_deref()
    }

    /// Puts the cursor back where an autosave left it: the view runs the branch there.
    pub fn restore(&mut self, branch: &str, cursor: u32) -> Result<(), String> {
        let b = self.scenario.branch(branch).map_err(|e| e.to_string())?;
        self.cursor = cursor.max(b.fork_tick.unwrap_or(0));
        self.branch = branch.into();
        self.last_tick = self.cursor;
        self.follow();
        Ok(())
    }

    fn bench(&mut self) -> Result<&mut Workbench<EconWorld>, String> {
        match (&mut self.run, &self.read_only) {
            (Some((_, bench)), _) => Ok(bench),
            (None, reason) => Err(reason.clone().unwrap_or_default()),
        }
    }

    fn rebuild(&mut self) {
        if let Some((make, bench)) = &mut self.run {
            let mut next = make(self.scenario.clone());
            bench.hand_over(&mut next);
            *bench = next;
        }
    }

    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub fn cursor(&self) -> u32 {
        self.cursor
    }

    pub fn rows(&self) -> Vec<Row> {
        let nodes: Vec<Node> = self
            .scenario
            .branches
            .iter()
            .map(|b| Node {
                id: b.id.clone(),
                parent: b.parent.clone(),
                fork_tick: b.fork_tick,
                edits: b.edits.len(),
            })
            .collect();
        branches::tree_rows(&nodes)
    }

    /// The current branch's edit log, ancestors' edits before the fork included.
    pub fn log(&self) -> Vec<String> {
        self.scenario
            .edits_of(&self.branch)
            .unwrap_or_default()
            .iter()
            .map(|e| {
                let source = format!("{:?}", e.source).to_lowercase();
                branches::log_line(
                    e.tick,
                    &source,
                    e.god,
                    &e.target,
                    e.value,
                    e.query.as_deref(),
                )
            })
            .collect()
    }

    /// The current branch against its parent, for the effects job; `None` on a root branch or a
    /// scenario from another build, which never runs here (ADR 0456).
    pub fn pairing(&self) -> Option<Pairing> {
        if self.read_only.is_some() {
            return None;
        }
        let baseline = self.scenario.branch(&self.branch).ok()?.parent.clone()?;
        Some(Pairing {
            branch: self.branch.clone(),
            branch_log: self.scenario.edits_of(&self.branch).ok()?,
            baseline_log: self.scenario.edits_of(&baseline).ok()?,
            baseline,
            seeds: self.scenario.seeds.clone(),
        })
    }

    /// The sim of the current branch at the cursor.
    pub fn view(&mut self) -> Result<Sim<EconWorld>, String> {
        let (branch, cursor) = (self.branch.clone(), self.cursor);
        self.bench()?
            .at(&branch, cursor)
            .map_err(|e: RunError| e.to_string())
    }

    /// Runs one registry verb. Run-to and seek move the cursor within the branch's reach. A
    /// read-only session only switches branches.
    pub fn execute(&mut self, cmd: BranchCommand) -> Result<(), String> {
        if !matches!(cmd, BranchCommand::Switch(_)) {
            self.bench()?;
        }
        match cmd {
            BranchCommand::Fork(id) => {
                if self.scenario.branch(id).is_ok() {
                    return Err(format!("branch {id} exists"));
                }
                self.scenario.branches.push(Branch {
                    id: id.into(),
                    parent: Some(self.branch.clone()),
                    fork_tick: Some(self.cursor),
                    edits: vec![],
                });
                self.rebuild();
                self.branch = id.into();
            }
            BranchCommand::Switch(id) => {
                let b = self.scenario.branch(id).map_err(|e| e.to_string())?;
                self.cursor = branches::clamp_seek(self.cursor, b.fork_tick, u32::MAX);
                self.branch = id.into();
            }
            BranchCommand::Seek(t) => {
                let fork = self
                    .scenario
                    .branch(&self.branch)
                    .map_err(|e| e.to_string())?
                    .fork_tick;
                self.cursor = branches::clamp_seek(t, fork, self.last_tick.max(self.cursor));
            }
            BranchCommand::Edit(kind, target, value) => {
                let edit = ceteris_run::commands::user_edit(self.cursor, kind, target, value, None);
                self.scenario = ceteris_run::commands::add_edit(&self.scenario, &self.branch, edit)
                    .map_err(|e| e.to_string())?;
                self.rebuild();
                self.last_tick = self.last_tick.min(self.cursor);
            }
            BranchCommand::RunTo(t) => {
                let branch = self.branch.clone();
                self.bench()?.at(&branch, t).map_err(|e| e.to_string())?;
                self.cursor = t;
                self.last_tick = self.last_tick.max(t);
            }
        }
        self.follow();
        Ok(())
    }

    /// What thinning the other branches would free when the branch store is over `budget`
    /// bytes (ADR 0212); None within it, or for a scenario that does not run here.
    pub fn thinning(&self, budget: u64) -> Option<Thinning> {
        self.run.as_ref()?.1.thinning(budget)
    }

    /// Applies a thinning the user accepted and returns the bytes freed.
    pub fn thin(&mut self, plan: &Thinning) -> Result<u64, String> {
        self.bench()?.thin(plan).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ceteris_core::rng::Seed;
    use ceteris_econ::EconParams;
    use ceteris_econ::edit::apply_edit;
    use ceteris_econ::fixture::small_world;
    use ceteris_run::Edit;
    use ceteris_run::store::ChunkStore;
    use ceteris_trade::TradeParams;

    use super::*;

    fn apply(w: &mut EconWorld, e: &Edit) -> Result<(), String> {
        apply_edit(w, e).map_err(|e| e.to_string())
    }

    fn scenario() -> Scenario {
        Scenario {
            format: ceteris_run::scenario::FORMAT,
            pack_hash: "fixture".into(),
            engine: "test+1".into(),
            start_year: 2000,
            replay: Default::default(),
            seeds: vec![1],
            params: Default::default(),
            branches: vec![Branch {
                id: "main".into(),
                parent: None,
                fork_tick: None,
                edits: vec![],
            }],
        }
    }

    fn bench(s: Scenario) -> Workbench<EconWorld> {
        bench_in(&tempfile::tempdir().unwrap().keep(), s)
    }

    fn bench_in(dir: &std::path::Path, s: Scenario) -> Workbench<EconWorld> {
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
            apply,
            store,
        )
    }

    #[test]
    fn a_scenario_with_no_branch_opens_without_a_panic() {
        let mut empty = scenario();
        empty.branches.clear();
        let s = Session::read_only(empty, "another build".into());
        assert_eq!(s.branch(), "");
        assert!(s.rows().is_empty());
    }

    #[test]
    fn app_session_hash_equals_headless_run_and_fork_seek_clamp() {
        let mut headless = bench(scenario());
        let want = headless.at("main", 12).unwrap().state_hash();

        let mut s = Session::new(scenario(), bench);
        s.execute(BranchCommand::RunTo(12)).unwrap();
        assert_eq!(s.view().unwrap().state_hash(), want);

        s.execute(BranchCommand::Fork("null")).unwrap();
        assert_eq!(s.branch(), "null");
        assert_eq!(s.view().unwrap().state_hash(), want);
        assert!(s.execute(BranchCommand::Fork("null")).is_err());

        s.execute(BranchCommand::Seek(3)).unwrap();
        assert_eq!(s.cursor(), 12, "seek never goes before the fork tick");
        let rows = s.rows();
        assert_eq!(
            rows.iter()
                .map(|r| (r.id.as_str(), r.depth))
                .collect::<Vec<_>>(),
            [("main", 0), ("null", 1)]
        );
    }

    #[test]
    fn thinning_spares_the_branch_on_show() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let mut s = Session::new(scenario(), move |sc| bench_in(&root, sc));
        s.execute(BranchCommand::RunTo(30)).unwrap();
        s.execute(BranchCommand::Fork("alt")).unwrap();
        s.execute(BranchCommand::RunTo(50)).unwrap();
        assert_eq!(s.thinning(u64::MAX), None);
        assert_eq!(s.thinning(0).unwrap().branches, ["main"]);

        s.execute(BranchCommand::Switch("main")).unwrap();
        let plan = s.thinning(0).unwrap();
        assert_eq!(plan.branches, ["alt"]);
        assert!(plan.frees > 0);
        assert_eq!(s.thin(&plan).unwrap(), plan.frees);
    }
}
