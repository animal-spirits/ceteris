//! Running branches: forks load the nearest earlier snapshot and replay (Section 14.3).
//!
//! A branch is its ancestors' edits before its fork tick plus its own. Edits at tick `t` apply
//! to the snapshot of tick `t` (taken before them), so a child forked at `t` does not inherit
//! the parent's edits at `t`. Snapshots go to the content-addressed store, so a child shares
//! the parent's chunks up to the fork.
//!
//! Snapshots follow the retention tiers (ADR 0212). Over the disk budget, the snapshot intervals
//! of the branches other than the live one widen first (`Workbench::thinning`), on the user's
//! yes (`Workbench::thin`), which also deletes the chunks no snapshot of the workbench uses. A
//! chunk another session deleted is a cache miss: the branch replays from an earlier snapshot.
//!
//! One request steps at most [`MAX_REPLAY_TICKS`]; past it, the snapshots taken on the way stay,
//! so asking again goes on from the last of them (ADR 0632).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ceteris_core::rng::Seed;
use ceteris_core::sim::{Sim, SimError, State};
use ceteris_core::snapshot::{Hash, canonical};

use crate::retention::Retention;
use crate::scenario::{Edit, Scenario, ScenarioError};
use crate::store::{ChunkStore, Manifest, StoreError};

#[derive(Debug)]
pub enum RunError {
    Scenario(ScenarioError),
    Store(StoreError),
    Sim(SimError),
    Edit(String),
    /// A request would step more than [`MAX_REPLAY_TICKS`]: `branch` reached `reached` of
    /// `asked`.
    ReplayBudget {
        /// The branch being stepped when the budget ran out, the one asked for or an ancestor.
        branch: String,
        /// The tick that branch had reached.
        reached: u32,
        /// The tick that branch was stepping to.
        asked: u32,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Scenario(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
            Self::Sim(e) => e.fmt(f),
            Self::Edit(e) => f.write_str(e),
            Self::ReplayBudget {
                branch,
                reached,
                asked,
            } => write!(
                f,
                "branch `{branch}` reached tick {reached} of {asked} after {MAX_REPLAY_TICKS} \
                 ticks; ask again to go on from there"
            ),
        }
    }
}

impl std::error::Error for RunError {}

impl From<ScenarioError> for RunError {
    fn from(e: ScenarioError) -> Self {
        Self::Scenario(e)
    }
}
impl From<StoreError> for RunError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}
impl From<SimError> for RunError {
    fn from(e: SimError) -> Self {
        Self::Sim(e)
    }
}

/// The edits due at `tick`, in (source, log sequence) order.
pub fn due(edits: &[Edit], tick: u32) -> Vec<&Edit> {
    let mut due: Vec<(usize, &Edit)> = edits
        .iter()
        .enumerate()
        .filter(|(_, e)| e.tick == tick)
        .collect();
    due.sort_by_key(|(seq, e)| (e.source, *seq));
    due.into_iter().map(|(_, e)| e).collect()
}

/// The most ticks one request steps, across the branch and the ancestors it replays through: a
/// run from 2000 to 2150. Above the widest snapshot interval (960 ticks), so asking again always
/// goes on (ADR 0632).
pub const MAX_REPLAY_TICKS: u32 = 1_800;

/// The widest snapshot intervals a thinning proposes: 16 times ADR 0212's, a snapshot every 16
/// years in the first 25 and every 80 after.
pub const WIDEST: u32 = 16;

/// ADR 0212's retention with both snapshot intervals times `factor`.
fn widen(factor: u32) -> Retention {
    let r = Retention::default();
    Retention {
        snapshot_early: r.snapshot_early * factor,
        snapshot_late: r.snapshot_late * factor,
        ..r
    }
}

/// A proposal, made when the store is over its budget, to delete the chunks no snapshot of the
/// workbench uses and, when that is not enough, to widen the snapshot intervals of the branches
/// other than the live one by `factor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thinning {
    /// The branches it widens: every branch with snapshots but the live one; none when deleting
    /// the unused chunks is enough or there is no other branch.
    pub branches: Vec<String>,
    /// Both snapshot intervals times this, a power of two up to `WIDEST`; 1 when no branch
    /// widens.
    pub factor: u32,
    /// Bytes the store occupies before the thinning.
    pub used: u64,
    /// Bytes of the chunks no snapshot of the workbench uses: left by an earlier run, or by the
    /// workbench an edit or fork replaced. Counted in `frees`.
    pub unused: u64,
    /// Bytes the deleted chunks occupy.
    pub frees: u64,
    /// The store is within the budget afterwards; false when even `WIDEST` does not reach it,
    /// and the tiers themselves would have to change (an RFC, not a setting).
    pub fits: bool,
}

/// Applies the edits of a log due at a tick, as the CLI's runs do (`ceteris_econ::edit::apply_due`).
pub type ApplyDue<W> = fn(&mut W, &[Edit], u32) -> Result<(), String>;

pub struct Workbench<W> {
    scenario: Scenario,
    seed: Seed,
    build: Box<dyn Fn(Seed) -> Sim<W>>,
    apply: ApplyDue<W>,
    /// Replay's events, run on every branch at their ticks before the scenario's `params` and the
    /// branch's own edits of the tick (RFC 0517).
    replay: Vec<Edit>,
    store: ChunkStore,
    manifests: BTreeMap<(String, u32), Manifest>,
    live: Option<String>,
    /// Widening factor per branch; absent is 1.
    widened: BTreeMap<String, u32>,
}

impl<W: State> Workbench<W> {
    /// `build` makes the root branch's world at tick 0 from the run's seed; `apply` applies the
    /// edits of a log due at a tick to a world.
    pub fn new(
        scenario: Scenario,
        seed: Seed,
        build: impl Fn(Seed) -> Sim<W> + 'static,
        apply: ApplyDue<W>,
        store: ChunkStore,
    ) -> Self {
        Self {
            scenario,
            seed,
            build: Box::new(build),
            apply,
            replay: Vec::new(),
            store,
            manifests: BTreeMap::new(),
            live: None,
            widened: BTreeMap::new(),
        }
    }

    /// Runs `replay`, the events the scenario's replay choice emits, on every branch: the run
    /// of a branch is then the CLI's for the same scenario and seed (RFC 0517). Snapshots taken
    /// under the previous replay are dropped, so none is restored without the new events.
    pub fn with_replay(mut self, replay: Vec<Edit>) -> Self {
        self.replay = replay;
        self.manifests.clear();
        self
    }

    pub fn store(&self) -> &ChunkStore {
        &self.store
    }

    /// The branch the user is looking at; a thinning never widens it.
    pub fn set_live(&mut self, branch: &str) {
        self.live = Some(branch.to_string());
    }

    /// Carries the live branch and the widening of applied thinnings to `next`, a workbench
    /// rebuilt for the edited scenario, so its branches keep recording on the widened grid.
    pub fn hand_over(&self, next: &mut Self) {
        next.live.clone_from(&self.live);
        next.widened.clone_from(&self.widened);
    }

    /// The snapshot retention of `branch`: ADR 0212's, widened by any thinning applied to it.
    pub fn retention(&self, branch: &str) -> Retention {
        widen(self.factor(branch))
    }

    fn factor(&self, branch: &str) -> u32 {
        self.widened.get(branch).copied().unwrap_or(1)
    }

    /// The ticks of the snapshots `branch` holds.
    pub fn snapshot_ticks(&self, branch: &str) -> Vec<u32> {
        self.manifests
            .range((branch.to_string(), 0)..=(branch.to_string(), u32::MAX))
            .map(|((_, t), _)| *t)
            .collect()
    }

    /// The thinning that brings the store within `budget` bytes: the unused chunks, then the
    /// smallest widening of the branches other than the live one, or the widest when none does;
    /// None when the store is within it.
    pub fn thinning(&self, budget: u64) -> Option<Thinning> {
        let used = self.store.disk_bytes();
        if used <= budget {
            return None;
        }
        let unused: u64 = self
            .unused()
            .iter()
            .map(|h| self.store.chunk_bytes(h))
            .sum();
        let mut branches: Vec<String> = self
            .manifests
            .keys()
            .map(|(b, _)| b.clone())
            .filter(|b| self.live.as_ref() != Some(b))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let fits = used.saturating_sub(unused) <= budget;
        if fits {
            branches.clear();
        }
        let mut plan = Thinning {
            branches,
            factor: 1,
            used,
            unused,
            frees: unused,
            fits,
        };
        if fits || plan.branches.is_empty() {
            return Some(plan);
        }
        let mut factor = 2;
        while factor <= WIDEST {
            plan.factor = factor;
            plan.frees = unused
                + self
                    .freed(&self.dropped(&plan))
                    .iter()
                    .map(|h| self.store.chunk_bytes(h))
                    .sum::<u64>();
            if used.saturating_sub(plan.frees) <= budget {
                plan.fits = true;
                break;
            }
            factor *= 2;
        }
        Some(plan)
    }

    /// Applies a thinning the user accepted and returns the bytes freed. Later snapshots of its
    /// branches follow the widened intervals.
    pub fn thin(&mut self, plan: &Thinning) -> Result<u64, RunError> {
        for key in self.dropped(plan) {
            self.manifests.remove(&key);
        }
        for b in &plan.branches {
            let f = self.widened.entry(b.clone()).or_insert(1);
            *f = (*f).max(plan.factor);
        }
        Ok(self.store.remove(self.unused())?)
    }

    /// The chunks in the store no snapshot of the workbench references.
    fn unused(&self) -> Vec<Hash> {
        let used: BTreeSet<&Hash> = self.manifests.values().flat_map(|m| &m.chunks).collect();
        self.store
            .hashes()
            .into_iter()
            .filter(|h| !used.contains(h))
            .collect()
    }

    /// The snapshots of `plan`'s branches off their widened grid; a fork snapshot stays.
    fn dropped(&self, plan: &Thinning) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        for b in &plan.branches {
            let r = widen(self.factor(b).max(plan.factor));
            let fork = self.scenario.branch(b).ok().and_then(|b| b.fork_tick);
            for t in self.snapshot_ticks(b) {
                if Some(t) != fork && !r.keeps_snapshot(t) {
                    out.push((b.clone(), t));
                }
            }
        }
        out
    }

    /// The chunks only the `dropped` snapshots reference.
    fn freed(&self, dropped: &[(String, u32)]) -> BTreeSet<Hash> {
        let dropped: BTreeSet<_> = dropped.iter().collect();
        let kept: BTreeSet<&Hash> = self
            .manifests
            .iter()
            .filter(|(k, _)| !dropped.contains(k))
            .flat_map(|(_, m)| &m.chunks)
            .collect();
        dropped
            .iter()
            .flat_map(|k| &self.manifests[*k].chunks)
            .filter(|h| !kept.contains(h))
            .copied()
            .collect()
    }

    /// The sim of `branch` at `tick`, before that tick's edits.
    pub fn at(&mut self, branch: &str, tick: u32) -> Result<Sim<W>, RunError> {
        self.at_depth(branch, tick, 0, &mut 0)
    }

    /// `at`, `depth` ancestors below the branch first asked for. The scenario may not have been
    /// validated, so a walk longer than the branch tree is a parent cycle.
    /// `stepped` counts the ticks this request has stepped so far.
    fn at_depth(
        &mut self,
        branch: &str,
        tick: u32,
        depth: usize,
        stepped: &mut u32,
    ) -> Result<Sim<W>, RunError> {
        if depth > self.scenario.branches.len() {
            return Err(ScenarioError::ParentCycle(branch.to_string()).into());
        }
        let b = self.scenario.branch(branch)?.clone();
        let from = b.fork_tick.unwrap_or(0);
        if let Some(parent) = &b.parent
            && tick < from
        {
            return self.at_depth(parent, tick, depth + 1, stepped);
        }
        let mut sim = match self.start_from_snapshot(branch, from, tick)? {
            Some(s) => s,
            None => match &b.parent {
                Some(parent) => {
                    let s = self.at_depth(parent, from, depth + 1, stepped)?;
                    self.record(branch, from, &s)?;
                    s
                }
                None => (self.build)(self.seed),
            },
        };
        let retention = self.retention(branch);
        // A root runs the scenario's `params` before its own edits, as `Scenario::edits_of` does.
        let params = b.parent.is_none().then(|| self.scenario.param_edits());
        let log: Vec<Edit> = self
            .replay
            .iter()
            .cloned()
            .chain(params.into_iter().flatten())
            .chain(b.edits.iter().cloned())
            .collect();
        while sim.tick() < tick {
            let t = sim.tick();
            if retention.keeps_snapshot(t) {
                self.record(branch, t, &sim)?;
            }
            if *stepped == MAX_REPLAY_TICKS {
                return Err(RunError::ReplayBudget {
                    branch: branch.to_string(),
                    reached: t,
                    asked: tick,
                });
            }
            *stepped += 1;
            (self.apply)(sim.world_mut(), &log, t).map_err(RunError::Edit)?;
            sim.step().map_err(|v| RunError::Sim(v.into()))?;
        }
        Ok(sim)
    }

    fn record(&mut self, branch: &str, tick: u32, sim: &Sim<W>) -> Result<(), RunError> {
        let key = (branch.to_string(), tick);
        if !self.manifests.contains_key(&key) {
            let m = self.store.put(&canonical(tick, sim.world()))?;
            self.manifests.insert(key, m);
        }
        Ok(())
    }

    /// The branch's own latest snapshot in `from..=tick`, loaded into a fresh sim. A snapshot
    /// whose chunk is gone is forgotten and the next earlier one tried.
    fn start_from_snapshot(
        &mut self,
        branch: &str,
        from: u32,
        tick: u32,
    ) -> Result<Option<Sim<W>>, RunError> {
        loop {
            let Some((key, m)) = self
                .manifests
                .range((branch.to_string(), from)..=(branch.to_string(), tick))
                .next_back()
            else {
                return Ok(None);
            };
            let bytes = match self.store.get(m) {
                Ok(b) => b,
                Err(StoreError::MissingChunk(_)) => {
                    let key = key.clone();
                    self.manifests.remove(&key);
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            let mut sim = (self.build)(self.seed);
            sim.load(&bytes).map_err(|e| RunError::Sim(e.into()))?;
            return Ok(Some(sim));
        }
    }
}

#[cfg(test)]
mod tests {
    use ceteris_core::toy::Toy;

    use super::*;
    use crate::retention::Retention;
    use crate::scenario::EditOp;
    use crate::scenario::{Branch, EditKind, EditSource, ReplaySel};

    fn edit(tick: u32, province: usize, value: f64) -> Edit {
        Edit {
            tick,
            source: EditSource::User,
            god: true,
            kind: EditKind::State,
            target: format!("price.{province}"),
            value,
            op: EditOp::Set,
            query: None,
        }
    }

    fn apply(w: &mut Toy, log: &[Edit], tick: u32) -> Result<(), String> {
        for e in due(log, tick) {
            let p: usize = e.target.trim_start_matches("price.").parse().unwrap();
            w.price[p] = e.value;
        }
        Ok(())
    }

    fn branch(id: &str, parent: Option<(&str, u32)>, edits: Vec<Edit>) -> Branch {
        Branch {
            id: id.to_string(),
            parent: parent.map(|(p, _)| p.to_string()),
            fork_tick: parent.map(|(_, t)| t),
            edits,
        }
    }

    fn bench(dir: &tempfile::TempDir, branches: Vec<Branch>) -> Workbench<Toy> {
        let scenario = Scenario {
            format: crate::scenario::FORMAT,
            pack_hash: "p".into(),
            engine: "test+1".into(),
            start_year: 2000,
            replay: ReplaySel::Off,
            seeds: vec![3],
            params: Default::default(),
            branches,
        };
        let store = ChunkStore::open(dir.path().join("cache"), "test+1").unwrap();
        Workbench::new(scenario, Seed(3), |s| Toy::sim(6, s), apply, store)
    }

    fn hash(wb: &mut Workbench<Toy>, branch: &str, tick: u32) -> [u8; 32] {
        wb.at(branch, tick).unwrap().state_hash()
    }

    #[test]
    fn a_parent_cycle_in_an_unvalidated_scenario_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(
            &dir,
            vec![
                branch("a", Some(("b", 1)), vec![]),
                branch("b", Some(("a", 1)), vec![]),
                branch("self", Some(("self", 1)), vec![]),
            ],
        );
        for id in ["a", "self"] {
            assert!(matches!(
                wb.at(id, 5),
                Err(RunError::Scenario(ScenarioError::ParentCycle(_)))
            ));
        }
    }

    #[test]
    fn null_intervention_reproduces_parent() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(
            &dir,
            vec![
                branch("base", None, vec![edit(5, 0, 2.0)]),
                branch("null", Some(("base", 12)), vec![]),
            ],
        );
        let parent = hash(&mut wb, "base", 40);
        let chunks = wb.store().chunk_count();
        assert_eq!(hash(&mut wb, "null", 40), parent);
        assert_eq!(
            wb.store().chunk_count(),
            chunks,
            "child shares the parent's chunks"
        );
    }

    #[test]
    fn fork_at_any_tick_equals_continuous_run() {
        for fork in 1..=26 {
            // The parent's edit at tick 3 reaches the child only when it precedes the fork.
            let mut flat = vec![edit(fork + 2, 1, 0.5)];
            if 3 < fork {
                flat.insert(0, edit(3, 0, 2.0));
            }
            let dir = tempfile::tempdir().unwrap();
            let mut wb = bench(
                &dir,
                vec![
                    branch("base", None, vec![edit(3, 0, 2.0)]),
                    branch("child", Some(("base", fork)), vec![edit(fork + 2, 1, 0.5)]),
                    branch("flat", None, flat.clone()),
                ],
            );
            // Parent first, so the fork loads one of its snapshots.
            hash(&mut wb, "base", 30);
            assert_eq!(
                hash(&mut wb, "child", 30),
                hash(&mut wb, "flat", 30),
                "fork {fork}"
            );
        }
    }

    #[test]
    fn child_of_child_replays_from_root() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(
            &dir,
            vec![
                branch("a", None, vec![edit(2, 0, 2.0)]),
                branch("b", Some(("a", 10)), vec![edit(11, 1, 0.5)]),
                branch("c", Some(("b", 20)), vec![edit(21, 2, 3.0)]),
                branch(
                    "flat",
                    None,
                    vec![edit(2, 0, 2.0), edit(11, 1, 0.5), edit(21, 2, 3.0)],
                ),
            ],
        );
        assert_eq!(hash(&mut wb, "c", 36), hash(&mut wb, "flat", 36));
    }

    #[test]
    fn a_grandchild_forked_before_its_parent_is_the_cli_log() {
        // `b` forks at 20 and `c` at 6 off `b`: `c` starts from `b` at 6, which has none of the
        // root's edits from 6 on, so the CLI's log and the Workbench agree (#1518).
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(
            &dir,
            vec![
                branch("a", None, vec![edit(2, 0, 2.0), edit(10, 1, 0.5)]),
                branch("b", Some(("a", 20)), vec![edit(21, 2, 3.0)]),
                branch("c", Some(("b", 6)), vec![edit(8, 3, 4.0)]),
            ],
        );
        let log = wb.scenario.edits_of("c").unwrap();
        assert_eq!(log, vec![edit(2, 0, 2.0), edit(8, 3, 4.0)]);
        let dir2 = tempfile::tempdir().unwrap();
        let mut flat = bench(&dir2, vec![branch("flat", None, log)]);
        assert_eq!(hash(&mut wb, "c", 30), hash(&mut flat, "flat", 30));
    }

    #[test]
    fn a_new_replay_drops_the_snapshots_taken_without_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(&dir, vec![branch("base", None, vec![])]);
        hash(&mut wb, "base", 30);
        let mut wb = wb.with_replay(vec![edit(2, 0, 2.0)]);
        let dir2 = tempfile::tempdir().unwrap();
        let mut fresh =
            bench(&dir2, vec![branch("base", None, vec![])]).with_replay(vec![edit(2, 0, 2.0)]);
        assert_eq!(hash(&mut wb, "base", 12), hash(&mut fresh, "base", 12));
    }

    #[test]
    fn parent_edit_at_the_fork_tick_is_not_inherited() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(
            &dir,
            vec![
                branch("base", None, vec![edit(8, 0, 2.0)]),
                branch("child", Some(("base", 8)), vec![]),
                branch("none", None, vec![]),
            ],
        );
        assert_eq!(hash(&mut wb, "child", 20), hash(&mut wb, "none", 20));
        assert_ne!(hash(&mut wb, "base", 20), hash(&mut wb, "none", 20));
    }

    #[test]
    fn a_far_request_stops_at_the_budget_and_asking_again_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(&dir, vec![branch("base", None, vec![])]);
        let far = 2 * MAX_REPLAY_TICKS + 100;
        for reached in [MAX_REPLAY_TICKS, 2 * MAX_REPLAY_TICKS] {
            match wb.at("base", far) {
                Err(RunError::ReplayBudget { reached: r, .. }) => assert_eq!(r, reached),
                other => panic!("expected the budget, got {:?}", other.map(|s| s.tick())),
            }
        }
        let mut continuous = Toy::sim(6, Seed(3));
        for _ in 0..far {
            continuous.step().unwrap();
        }
        assert_eq!(hash(&mut wb, "base", far), continuous.state_hash());
    }

    #[test]
    fn a_fork_past_the_budget_counts_its_parents_steps() {
        let dir = tempfile::tempdir().unwrap();
        let fork = MAX_REPLAY_TICKS + 10;
        let mut wb = bench(
            &dir,
            vec![
                branch("base", None, vec![]),
                branch("child", Some(("base", fork)), vec![edit(fork, 0, 7.0)]),
            ],
        );
        match wb.at("child", fork + 5) {
            Err(RunError::ReplayBudget { branch, asked, .. }) => {
                assert_eq!((branch.as_str(), asked), ("base", fork));
            }
            other => panic!("expected the budget, got {:?}", other.map(|s| s.tick())),
        }
        assert_eq!(wb.at("child", fork + 5).unwrap().tick(), fork + 5);
    }

    #[test]
    fn snapshots_follow_the_retention_tiers() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(&dir, vec![branch("base", None, vec![])]);
        wb.at("base", 400).unwrap();
        let r = Retention::default();
        let want: Vec<u32> = (0..400).filter(|&t| r.keeps_snapshot(t)).collect();
        assert_eq!(wb.snapshot_ticks("base"), want);
        assert_eq!(want.last(), Some(&360));
    }

    #[test]
    fn thinning_widens_the_other_branches_and_keeps_their_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(
            &dir,
            vec![
                branch("base", None, vec![edit(3, 0, 2.0)]),
                branch("alt", Some(("base", 12)), vec![edit(14, 1, 0.5)]),
            ],
        );
        wb.set_live("base");
        let live = hash(&mut wb, "base", 200);
        let other = hash(&mut wb, "alt", 200);
        let base_ticks = wb.snapshot_ticks("base");
        let used = wb.store().disk_bytes();
        assert_eq!(wb.thinning(used), None);

        let plan = wb.thinning(used - 1).unwrap();
        assert_eq!(plan.branches, ["alt"]);
        assert_eq!(plan.factor, 2);
        assert!(plan.fits && plan.frees > 0);
        assert_eq!(wb.thin(&plan).unwrap(), plan.frees);
        assert_eq!(wb.store().disk_bytes(), used - plan.frees);

        assert_eq!(wb.snapshot_ticks("base"), base_ticks);
        assert!(
            wb.snapshot_ticks("alt")
                .iter()
                .all(|&t| t == 12 || t % 24 == 0)
        );
        assert_eq!(wb.retention("alt").snapshot_early, 24);
        assert_eq!(hash(&mut wb, "alt", 200), other);
        assert_eq!(hash(&mut wb, "base", 200), live);

        let widest = wb.thinning(0).unwrap();
        assert_eq!((widest.factor, widest.fits), (WIDEST, false));
        assert_eq!(widest.branches, ["alt"]);
    }

    #[test]
    fn a_rebuilt_workbench_keeps_the_live_branch_and_the_widening() {
        let dir = tempfile::tempdir().unwrap();
        let tree = || {
            vec![
                branch("base", None, vec![]),
                branch("alt", Some(("base", 12)), vec![edit(14, 1, 0.5)]),
            ]
        };
        let mut wb = bench(&dir, tree());
        wb.set_live("base");
        hash(&mut wb, "alt", 200);
        let plan = wb.thinning(wb.store().disk_bytes() - 1).unwrap();
        wb.thin(&plan).unwrap();

        let mut next = bench(&dir, tree());
        wb.hand_over(&mut next);
        assert_eq!(next.retention("alt"), wb.retention("alt"));
        assert_eq!(next.retention("base"), Retention::default());
        hash(&mut next, "base", 200);
        hash(&mut next, "alt", 200);
        let again = next.thinning(0).unwrap();
        assert_eq!(again.branches, ["alt"]);
        assert!(
            next.snapshot_ticks("alt")
                .iter()
                .all(|&t| t == 12 || t % 24 == 0)
        );
    }

    #[test]
    fn chunks_no_snapshot_uses_go_first_and_alone_when_that_is_enough() {
        let dir = tempfile::tempdir().unwrap();
        let tree = || {
            vec![
                branch("base", None, vec![]),
                branch("alt", Some(("base", 12)), vec![edit(14, 1, 0.5)]),
            ]
        };
        let mut earlier = bench(&dir, tree());
        hash(&mut earlier, "alt", 200);
        drop(earlier);
        let left = bench(&dir, tree()).store().disk_bytes();

        let mut wb = bench(&dir, vec![branch("base", None, vec![edit(3, 0, 2.0)])]);
        wb.set_live("base");
        let want = hash(&mut wb, "base", 200);
        let used = wb.store().disk_bytes();
        let plan = wb.thinning(used - 1).unwrap();
        assert!(plan.branches.is_empty());
        assert_eq!(plan.factor, 1);
        assert!(plan.fits && plan.unused > 0 && plan.unused <= left);
        assert_eq!(plan.frees, plan.unused);
        assert_eq!(wb.thin(&plan).unwrap(), plan.frees);
        assert_eq!(wb.store().disk_bytes(), used - plan.frees);
        assert_eq!(wb.thinning(wb.store().disk_bytes()), None);
        assert_eq!(hash(&mut wb, "base", 200), want);

        let mut wb = bench(&dir, tree());
        wb.set_live("base");
        hash(&mut wb, "alt", 200);
        let widest = wb.thinning(0).unwrap();
        assert_eq!(widest.branches, ["alt"]);
        assert_eq!((widest.factor, widest.fits), (WIDEST, false));
        assert!(widest.unused > 0 && widest.frees > widest.unused);
    }

    #[test]
    fn a_deleted_chunk_replays_from_an_earlier_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let mut wb = bench(&dir, vec![branch("base", None, vec![edit(5, 0, 2.0)])]);
        let want = hash(&mut wb, "base", 100);
        std::fs::remove_dir_all(wb.store().dir().join("chunks")).unwrap();
        assert_eq!(hash(&mut wb, "base", 100), want);
        assert_eq!(hash(&mut wb, "base", 100), want);
    }
}
