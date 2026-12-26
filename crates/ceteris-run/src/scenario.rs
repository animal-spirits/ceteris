use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

pub type Hash = [u8; 32];

/// The scenario format this build writes and the newest it reads (RFC 0383). Every change to
/// the format, additive or not, raises it; a build reads every format from 1 to this one.
pub const FORMAT: u32 = 1;

/// The engine or pack hash of a template scenario that names no build: opening it pins it to
/// the build that opens it.
pub const UNPINNED: &str = "UNPINNED";

/// The pack hash of a scenario run on the built-in fixture, which has no manifest: the engine
/// id already fixes the fixture's content.
pub const FIXTURE_PACK: &str = "fixture";

/// The origin year of the built-in fixture, which has no manifest to record one.
pub const FIXTURE_YEAR: u32 = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScenarioError {
    Parse(String),
    MissingFormat,
    BadFormat(String),
    NewerFormat(i64),
    UnknownEditKind(String),
    DuplicateBranch(String),
    UnknownParent {
        branch: String,
        parent: String,
    },
    ParentCycle(String),
    RootWithForkTick(String),
    ChildWithoutForkTick(String),
    /// A child's edit before its fork tick: the child starts from its parent's state at the
    /// fork, so such an edit never acts (#1521).
    EditBeforeFork {
        /// The child branch.
        branch: String,
        /// The edit's tick.
        tick: u32,
        /// The child's fork tick.
        fork_tick: u32,
    },
    UnknownBranch(String),
    /// A `params` entry names a parameter with no scalar edit target ([`PARAM_TARGETS`]).
    UnknownParam(String),
    /// The branch tree is empty: a scenario has at least one branch.
    NoBranch,
    TooManyBranches,
    TooManyEdits(String),
}

/// The parameters `params` may set, by register id (Section 17), with the `param` edit target
/// each becomes: the scalar targets of the edit vocabulary that have an id of their own.
pub const PARAM_TARGETS: [(&str, &str); 11] = [
    ("P03a", "trade.kappa1"),
    ("P03b", "trade.kappa2"),
    ("P03d", "trade.gain_share"),
    ("P06", "econ.sigma_demand"),
    ("P08", "econ.sigma_fl"),
    ("P39", "econ.kappa_w"),
    ("P40", "econ.delta_w"),
    ("P41", "econ.eta"),
    ("P148", "econ.write_off_months"),
    ("P150", "trade.theta_scale"),
    ("P153", "econ.drift_half_life"),
];

fn param_target(id: &str) -> Option<&'static str> {
    PARAM_TARGETS
        .iter()
        .find(|(p, _)| *p == id)
        .map(|(_, t)| *t)
}

/// Bounds of the workbench SPEC, Bounds at 2150 (ADR 0236): a cap that errors, never truncates.
pub const MAX_BRANCHES: usize = 1_024;
pub const MAX_EDITS_PER_BRANCH: usize = 100_000;

impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Parse(e) => write!(f, "scenario: {e}"),
            Self::MissingFormat => write!(
                f,
                "scenario: no `format`; a file of this build starts `format = {FORMAT}`"
            ),
            Self::BadFormat(v) => write!(f, "scenario: `format = {v}` is not a format number"),
            Self::NewerFormat(n) => write!(
                f,
                "scenario: format {n} was written by a later Ceteris; this build reads formats \
                 1 to {FORMAT}"
            ),
            Self::UnknownEditKind(k) => write!(f, "scenario: unknown edit kind `{k}`"),
            Self::DuplicateBranch(b) => write!(f, "scenario: branch `{b}` appears twice"),
            Self::UnknownParent { branch, parent } => {
                write!(
                    f,
                    "scenario: branch `{branch}` has unknown parent `{parent}`"
                )
            }
            Self::ParentCycle(b) => write!(f, "scenario: branch `{b}` is its own ancestor"),
            Self::RootWithForkTick(b) => {
                write!(f, "scenario: root branch `{b}` must not set fork_tick")
            }
            Self::ChildWithoutForkTick(b) => {
                write!(f, "scenario: branch `{b}` has a parent but no fork_tick")
            }
            Self::EditBeforeFork {
                branch,
                tick,
                fork_tick,
            } => write!(
                f,
                "scenario: branch `{branch}` has an edit at tick {tick}, before its fork tick \
                 {fork_tick}"
            ),
            Self::UnknownBranch(b) => write!(f, "scenario: no branch `{b}`"),
            Self::UnknownParam(id) => write!(
                f,
                "scenario: `params` sets `{id}`, which has no scalar edit target; set it with a \
                 tick-0 `param` edit on a branch"
            ),
            Self::NoBranch => write!(f, "scenario: no branch; a scenario has at least one"),
            Self::TooManyBranches => {
                write!(f, "scenario: more than {MAX_BRANCHES} branches")
            }
            Self::TooManyEdits(b) => {
                write!(
                    f,
                    "scenario: branch `{b}` has more than {MAX_EDITS_PER_BRANCH} edits"
                )
            }
        }
    }
}

impl std::error::Error for ScenarioError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditSource {
    User,
    Cli,
    Api,
    Replay,
    Commitment,
    /// An ensemble member's tick-0 parameter draw (ADR 0322).
    Draw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditKind {
    Param,
    State,
    Policy,
    Event,
    Override,
    Replay,
    Switch,
}

impl EditKind {
    const ALL: [Self; 7] = [
        Self::Param,
        Self::State,
        Self::Policy,
        Self::Event,
        Self::Override,
        Self::Replay,
        Self::Switch,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Param => "param",
            Self::State => "state",
            Self::Policy => "policy",
            Self::Event => "event",
            Self::Override => "override",
            Self::Replay => "replay",
            Self::Switch => "switch",
        }
    }
}

/// Which replay tape families feed edits (switch S07).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReplaySel {
    #[default]
    Off,
    Shocks,
    Policy,
    All,
}

/// How an edit's `value` combines with the target (RFC 0358): `Set` replaces it, `Mul` is a
/// factor on the value at the edit's tick, so a scenario need not name a pack's fitted value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditOp {
    #[default]
    Set,
    Mul,
}

impl EditOp {
    fn is_set(&self) -> bool {
        *self == Self::Set
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub tick: u32,
    pub source: EditSource,
    #[serde(default)]
    pub god: bool,
    pub kind: EditKind,
    pub target: String,
    pub value: f64,
    #[serde(default, skip_serializing_if = "EditOp::is_set")]
    pub op: EditOp,
    /// Selects the rows of `target`'s table by a stored predicate, re-evaluated at the edit's
    /// tick (edit by query, ADR 0155); `target` then names a column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork_tick: Option<u32>,
    #[serde(default, rename = "edit", skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<Edit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// The format the file is written in ([`FORMAT`]); not in the run hash, which the engine
    /// and the content determine.
    pub format: u32,
    pub pack_hash: String,
    pub engine: String,
    /// Calendar year of tick 0: a label of the scenario and of output only (calendar-blind
    /// rule, ADR 0241). It is not in the run hash; replay tapes are dated against it when
    /// loaded, and the edits they yield are.
    #[serde(default = "default_start_year")]
    pub start_year: u32,
    #[serde(default)]
    pub replay: ReplaySel,
    pub seeds: Vec<u64>,
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
    #[serde(default, rename = "branch")]
    pub branches: Vec<Branch>,
}

fn default_start_year() -> u32 {
    2000
}

impl Scenario {
    pub fn parse(text: &str) -> Result<Self, ScenarioError> {
        let value: toml::Value =
            toml::from_str(text).map_err(|e| ScenarioError::Parse(e.to_string()))?;
        // Before the fields: a later format's new fields are reported as its format.
        check_format(&value)?;
        reject_unknown_kinds(&value)?;
        let scenario: Self = value
            .try_into()
            .map_err(|e: toml::de::Error| ScenarioError::Parse(e.to_string()))?;
        scenario.validate()?;
        Ok(scenario)
    }

    /// Canonical text: fixed key order, no comments.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("scenario serializes")
    }

    pub fn validate(&self) -> Result<(), ScenarioError> {
        // every run, view and fork starts from a branch: a tree with none has nothing to run
        if self.branches.is_empty() {
            return Err(ScenarioError::NoBranch);
        }
        if self.branches.len() > MAX_BRANCHES {
            return Err(ScenarioError::TooManyBranches);
        }
        if let Some(id) = self.params.keys().find(|id| param_target(id).is_none()) {
            return Err(ScenarioError::UnknownParam(id.clone()));
        }
        let mut index = BTreeMap::new();
        for (i, b) in self.branches.iter().enumerate() {
            if b.edits.len() > MAX_EDITS_PER_BRANCH {
                return Err(ScenarioError::TooManyEdits(b.id.clone()));
            }
            if index.insert(b.id.as_str(), i).is_some() {
                return Err(ScenarioError::DuplicateBranch(b.id.clone()));
            }
        }
        // Each branch's walk to its root stops at a branch an earlier walk already reached the
        // root from, so the whole tree is walked once; the errors are those `lineage` names.
        let mut rooted = vec![false; self.branches.len()];
        let mut on_walk = vec![usize::MAX; self.branches.len()];
        for (i, b) in self.branches.iter().enumerate() {
            match (&b.parent, b.fork_tick) {
                (None, Some(_)) => return Err(ScenarioError::RootWithForkTick(b.id.clone())),
                (Some(_), None) => return Err(ScenarioError::ChildWithoutForkTick(b.id.clone())),
                (Some(p), Some(_)) if !index.contains_key(p.as_str()) => {
                    return Err(ScenarioError::UnknownParent {
                        branch: b.id.clone(),
                        parent: p.clone(),
                    });
                }
                _ => {}
            }
            if let Some(fork_tick) = b.fork_tick
                && let Some(e) = b.edits.iter().find(|e| e.tick < fork_tick)
            {
                return Err(ScenarioError::EditBeforeFork {
                    branch: b.id.clone(),
                    tick: e.tick,
                    fork_tick,
                });
            }
            let mut path = Vec::new();
            let mut at = i;
            while !rooted[at] {
                if on_walk[at] == i {
                    return Err(ScenarioError::ParentCycle(b.id.clone()));
                }
                on_walk[at] = i;
                path.push(at);
                match &self.branches[at].parent {
                    None => break,
                    Some(p) => {
                        at = *index
                            .get(p.as_str())
                            .ok_or_else(|| ScenarioError::UnknownBranch(p.clone()))?;
                    }
                }
            }
            for k in path {
                rooted[k] = true;
            }
        }
        Ok(())
    }

    /// Pins an [`UNPINNED`] engine or pack hash to the running build, and names the build the
    /// scenario was made with when it differs from the running one (ADR 0211): its results are
    /// then read-only, and only a re-simulated copy runs on this build.
    pub fn pin(&mut self, engine: &str, pack_hash: &str) -> Result<(), BuildMismatch> {
        let differs = |file: &str, running: &str| {
            (file != UNPINNED && file != running).then(|| (file.to_owned(), running.to_owned()))
        };
        let mismatch = BuildMismatch {
            engine: differs(&self.engine, engine),
            pack: differs(&self.pack_hash, pack_hash),
        };
        if mismatch.engine.is_some() || mismatch.pack.is_some() {
            return Err(mismatch);
        }
        self.engine = engine.to_owned();
        self.pack_hash = pack_hash.to_owned();
        Ok(())
    }

    /// Refuses a scenario whose `start_year` is not its pack's origin year (ADR 0813): the replay
    /// tape and the scorer key dates by `start_year`, so a mismatch would replay the wrong years.
    pub fn check_year(&self, pack_year: u32) -> Result<(), YearMismatch> {
        if self.start_year == pack_year {
            Ok(())
        } else {
            Err(YearMismatch {
                start_year: self.start_year,
                pack_year,
            })
        }
    }

    /// The same scenario on another build: what "Re-simulate" writes, as a new file beside the
    /// original, which stays untouched (RFC 0383).
    pub fn resimulated(&self, engine: &str, pack_hash: &str) -> Scenario {
        Scenario {
            format: FORMAT,
            engine: engine.to_owned(),
            pack_hash: pack_hash.to_owned(),
            ..self.clone()
        }
    }

    pub fn branch(&self, id: &str) -> Result<&Branch, ScenarioError> {
        self.branches
            .iter()
            .find(|b| b.id == id)
            .ok_or_else(|| ScenarioError::UnknownBranch(id.to_string()))
    }

    /// The branch and its ancestors, root first.
    pub fn lineage(&self, id: &str) -> Result<Vec<&Branch>, ScenarioError> {
        let mut chain = vec![self.branch(id)?];
        while let Some(parent) = &chain.last().expect("non-empty").parent {
            if chain.len() > self.branches.len() {
                return Err(ScenarioError::ParentCycle(id.to_string()));
            }
            chain.push(self.branch(parent)?);
        }
        chain.reverse();
        Ok(chain)
    }

    /// `params` as the root's first edits: tick-0 user edits in id order, so a branch's own edit
    /// of the same target, later in the log, overrides it (#1516).
    pub fn param_edits(&self) -> impl Iterator<Item = Edit> + '_ {
        self.params.iter().map(|(id, &value)| Edit {
            tick: 0,
            source: EditSource::User,
            god: false,
            kind: EditKind::Param,
            target: param_target(id)
                .expect("validated: every id has a target")
                .to_owned(),
            value,
            op: EditOp::Set,
            query: None,
        })
    }

    /// The edit log a run of `branch` applies: the scenario's `params`
    /// ([`Scenario::param_edits`]), then each ancestor's edits before the earliest fork tick
    /// below it, then the branch's own, in lineage order. A child forks from its parent's state
    /// at its fork tick, so a grandchild that forks earlier than its parent did inherits none of
    /// the root's edits between the two forks (#1518).
    pub fn edits_of(&self, branch: &str) -> Result<Vec<Edit>, ScenarioError> {
        let lineage = self.lineage(branch)?;
        let mut until = vec![u32::MAX; lineage.len()];
        for i in (0..lineage.len().saturating_sub(1)).rev() {
            until[i] = until[i + 1].min(lineage[i + 1].fork_tick.unwrap_or(0));
        }
        Ok(self
            .param_edits()
            .chain(
                lineage
                    .iter()
                    .zip(until)
                    .flat_map(|(b, t)| b.edits.iter().filter(move |e| e.tick < t).cloned()),
            )
            .collect())
    }

    /// Hash of everything that determines the run: pack, engine, parameters, replay choice,
    /// the seed, and the edits of the branch and its ancestors with their fork ticks. Comments,
    /// key order and unrelated branches do not enter it.
    pub fn run_hash(&self, branch: &str, seed: u64) -> Result<Hash, ScenarioError> {
        Ok(self.hash_run(&self.lineage(branch)?, seed))
    }

    /// Find the last matching branch and seed in a validated scenario.
    pub fn find_run(&self, hash: &str) -> Result<Option<(&str, u64)>, ScenarioError> {
        let Ok(expected) = blake3::Hash::from_hex(hash) else {
            return Ok(None);
        };
        if hash.bytes().any(|b| b.is_ascii_uppercase()) {
            return Ok(None);
        }

        let mut seen = BTreeSet::new();
        let seeds: Vec<_> = self
            .seeds
            .iter()
            .rev()
            .copied()
            .filter(|s| seen.insert(*s))
            .collect();
        if seeds.is_empty() {
            return Ok(None);
        }
        // Branch IDs are not in the hash: identical branches can match the same hash.
        // Reverse order lets us stop at the match the original full scan would have kept.
        for branch in self.branches.iter().rev() {
            let lineage = self.lineage(&branch.id)?;
            for &seed in &seeds {
                if self.hash_run(&lineage, seed) == *expected.as_bytes() {
                    return Ok(Some((&branch.id, seed)));
                }
            }
        }
        Ok(None)
    }

    fn hash_run(&self, lineage: &[&Branch], seed: u64) -> Hash {
        let mut h = Hasher::default();
        h.str(&self.pack_hash);
        h.str(&self.engine);
        h.str(match self.replay {
            ReplaySel::Off => "off",
            ReplaySel::Shocks => "shocks",
            ReplaySel::Policy => "policy",
            ReplaySel::All => "all",
        });
        h.u64(seed);
        h.u64(self.params.len() as u64);
        for (k, v) in &self.params {
            h.str(k);
            h.f64(*v);
        }
        h.u64(lineage.len() as u64);
        for b in lineage {
            h.u64(u64::from(b.fork_tick.unwrap_or(0)));
            h.u64(b.edits.len() as u64);
            for e in &b.edits {
                h.u64(u64::from(e.tick));
                h.str(match e.source {
                    EditSource::User => "user",
                    EditSource::Cli => "cli",
                    EditSource::Api => "api",
                    EditSource::Replay => "replay",
                    EditSource::Commitment => "commitment",
                    EditSource::Draw => "draw",
                });
                h.u64(u64::from(e.god));
                h.str(e.kind.name());
                h.str(&e.target);
                h.f64(e.value);
                if e.op == EditOp::Mul {
                    h.str("mul");
                }
                if let Some(q) = &e.query {
                    h.str("query");
                    h.str(q);
                }
            }
        }
        h.finish()
    }
}

#[derive(Default)]
struct Hasher(blake3::Hasher);

impl Hasher {
    fn u64(&mut self, v: u64) {
        self.0.update(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.u64(v.to_bits());
    }
    fn str(&mut self, s: &str) {
        self.u64(s.len() as u64);
        self.0.update(s.as_bytes());
    }
    fn finish(self) -> Hash {
        *self.0.finalize().as_bytes()
    }
}

/// The build a scenario was made with, beside the running build, where they differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildMismatch {
    /// (the scenario's engine, the running engine)
    pub engine: Option<(String, String)>,
    /// (the scenario's pack hash, the running pack's)
    pub pack: Option<(String, String)>,
}

impl fmt::Display for BuildMismatch {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut parts = Vec::new();
        if let Some((file, running)) = &self.engine {
            parts.push(format!("engine {file} (this is {running})"));
        }
        if let Some((file, running)) = &self.pack {
            parts.push(format!("pack {file} (this is {running})"));
        }
        write!(
            f,
            "Made with {}. Its results are read-only on this build; re-simulate it to run it \
             here.",
            parts.join(" and ")
        )
    }
}

impl std::error::Error for BuildMismatch {}

/// A scenario's `start_year` beside its pack's origin year, where they differ (ADR 0813).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearMismatch {
    /// The scenario's `start_year`.
    pub start_year: u32,
    /// The origin year the pack's manifest records.
    pub pack_year: u32,
}

impl fmt::Display for YearMismatch {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "start_year {} is not the pack's year {}; a scenario runs only from its pack's origin",
            self.start_year, self.pack_year
        )
    }
}

impl std::error::Error for YearMismatch {}

fn check_format(value: &toml::Value) -> Result<(), ScenarioError> {
    let format = value.get("format").ok_or(ScenarioError::MissingFormat)?;
    match format.as_integer() {
        Some(n) if (1..=i64::from(FORMAT)).contains(&n) => Ok(()),
        Some(n) if n > i64::from(FORMAT) => Err(ScenarioError::NewerFormat(n)),
        _ => Err(ScenarioError::BadFormat(format.to_string())),
    }
}

fn reject_unknown_kinds(value: &toml::Value) -> Result<(), ScenarioError> {
    let branches = value.get("branch").and_then(toml::Value::as_array);
    for edit in branches
        .into_iter()
        .flatten()
        .filter_map(|b| b.get("edit").and_then(toml::Value::as_array))
        .flatten()
    {
        if let Some(kind) = edit.get("kind").and_then(toml::Value::as_str)
            && !EditKind::ALL.iter().any(|k| k.name() == kind)
        {
            return Err(ScenarioError::UnknownEditKind(kind.to_string()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"
# a comment
format = 1
pack_hash = "abc"
engine = "0.0.1+x"
seeds = [1, 2]
replay = "policy"

[params]
P41 = 4.5
P39 = 0.25

[[branch]]
id = "base"

[[branch]]
id = "tariff"
parent = "base"
fork_tick = 24

[[branch.edit]]
tick = 24
source = "user"
kind = "policy"
target = "tariff.US.CN"
value = 0.25
"#;

    fn scenario() -> Scenario {
        Scenario::parse(TEXT).unwrap()
    }

    #[test]
    fn edits_of_stops_ancestors_at_the_fork_tick() {
        let mut s = scenario();
        s.params.clear();
        let mut early = s.branches[1].edits[0].clone();
        early.tick = 10;
        let mut late = early.clone();
        late.tick = 30;
        s.branches[0].edits = vec![early.clone(), late];
        let log = s.edits_of("tariff").unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0], early);
        assert_eq!(log[1].tick, 24);
        assert_eq!(s.edits_of("base").unwrap().len(), 2);
    }

    #[test]
    fn params_are_tick_0_user_edits_before_the_branch_edits() {
        let s = scenario();
        let log = s.edits_of("tariff").unwrap();
        let first: Vec<(&str, f64)> = log[..2]
            .iter()
            .map(|e| {
                assert_eq!(
                    (e.tick, e.source, e.kind),
                    (0, EditSource::User, EditKind::Param)
                );
                (e.target.as_str(), e.value)
            })
            .collect();
        // in id order: P39 before P41
        assert_eq!(first, [("econ.kappa_w", 0.25), ("econ.eta", 4.5)]);
        let mut bare = s.clone();
        bare.params.clear();
        assert_eq!(log[2..], bare.edits_of("tariff").unwrap()[..]);
    }

    #[test]
    fn a_param_without_an_edit_target_is_refused_by_name() {
        let text = TEXT.replace("P41 = 4.5", "P01 = 4.5");
        assert_eq!(
            Scenario::parse(&text).unwrap_err(),
            ScenarioError::UnknownParam("P01".into())
        );
    }

    fn hash(s: &Scenario) -> Hash {
        s.run_hash("tariff", 1).unwrap()
    }

    #[test]
    fn scenario_roundtrip_is_byte_stable() {
        let a = scenario();
        let text = a.to_toml();
        let b = Scenario::parse(&text).unwrap();
        assert_eq!(a, b);
        assert_eq!(text, b.to_toml());
    }

    #[test]
    fn run_hash_changes_with_any_field() {
        let base = hash(&scenario());
        let mutations: [fn(&mut Scenario); 11] = [
            |s| s.pack_hash.push('x'),
            |s| s.engine.push('x'),
            |s| s.replay = ReplaySel::All,
            |s| *s.params.get_mut("P41").unwrap() = 4.6,
            |s| {
                s.params.insert("P03a".into(), 1.0);
            },
            |s| s.branches[1].fork_tick = Some(25),
            |s| s.branches[1].edits[0].tick = 25,
            |s| s.branches[1].edits[0].source = EditSource::Cli,
            |s| s.branches[1].edits[0].god = true,
            |s| s.branches[1].edits[0].value = 0.3,
            |s| {
                let e = s.branches[1].edits[0].clone();
                s.branches[0].edits.push(e);
            },
        ];
        for (i, m) in mutations.iter().enumerate() {
            let mut s = scenario();
            m(&mut s);
            assert_ne!(hash(&s), base, "mutation {i}");
        }
        assert_ne!(scenario().run_hash("tariff", 2).unwrap(), base);
        assert_ne!(scenario().run_hash("base", 1).unwrap(), base);
    }

    #[test]
    fn run_hash_ignores_comments_key_order_and_other_branches() {
        let base = hash(&scenario());
        let reordered = r#"
seeds = [1, 2]
engine = "0.0.1+x"
format = 1
pack_hash = "abc"
replay = "policy"
[params]
P39 = 0.25
P41 = 4.5
[[branch]]
id = "base"
[[branch]]
id = "other"
parent = "base"
fork_tick = 3
[[branch]]
parent = "base"
id = "tariff"
fork_tick = 24
[[branch.edit]]
value = 0.25
target = "tariff.US.CN"
kind = "policy"
source = "user"
tick = 24
"#;
        assert_eq!(hash(&Scenario::parse(reordered).unwrap()), base);
    }

    #[test]
    fn unknown_edit_kind_is_named_error() {
        let text = TEXT.replace("kind = \"policy\"", "kind = \"teleport\"");
        assert_eq!(
            Scenario::parse(&text),
            Err(ScenarioError::UnknownEditKind("teleport".into()))
        );
    }

    #[test]
    fn an_edit_before_its_fork_tick_is_refused() {
        let early = TEXT.replace("\ntick = 24", "\ntick = 3");
        assert_eq!(
            Scenario::parse(&early),
            Err(ScenarioError::EditBeforeFork {
                branch: "tariff".into(),
                tick: 3,
                fork_tick: 24,
            })
        );
        // At the fork tick the edit is the child's own and acts.
        assert_eq!(scenario().branches[1].edits[0].tick, 24);
    }

    #[test]
    fn branch_tree_errors_are_named() {
        let dup = format!("{TEXT}\n[[branch]]\nid = \"base\"\n");
        assert_eq!(
            Scenario::parse(&dup),
            Err(ScenarioError::DuplicateBranch("base".into()))
        );
        let orphan = TEXT.replace("parent = \"base\"", "parent = \"nope\"");
        assert!(matches!(
            Scenario::parse(&orphan),
            Err(ScenarioError::UnknownParent { .. })
        ));
        let no_fork = TEXT.replace("fork_tick = 24\n", "");
        assert_eq!(
            Scenario::parse(&no_fork),
            Err(ScenarioError::ChildWithoutForkTick("tariff".into()))
        );
    }

    #[test]
    fn a_scenario_with_no_branch_is_refused() {
        let mut s = scenario();
        s.branches.clear();
        assert_eq!(s.validate(), Err(ScenarioError::NoBranch));
        assert_eq!(Scenario::parse(&s.to_toml()), Err(ScenarioError::NoBranch));
    }

    #[test]
    fn validation_walks_a_long_chain_and_names_a_cycle_by_its_first_branch() {
        let mut s = scenario();
        s.branches.truncate(1);
        let root = s.branches[0].id.clone();
        for k in 1..MAX_BRANCHES {
            let parent = if k == 1 {
                root.clone()
            } else {
                format!("b{}", k - 1)
            };
            s.branches.push(Branch {
                id: format!("b{k}"),
                parent: Some(parent),
                fork_tick: Some(1),
                edits: vec![],
            });
        }
        s.validate().unwrap();
        let last = &s.branches[MAX_BRANCHES - 1].id;
        assert_eq!(s.lineage(last).unwrap().len(), MAX_BRANCHES);
        // b2's parent becomes b5: b2 to b5 loop, and b2 is the first branch whose walk meets it.
        s.branches[2].parent = Some("b5".into());
        assert_eq!(s.validate(), Err(ScenarioError::ParentCycle("b2".into())));
        assert_eq!(
            s.lineage("b3"),
            Err(ScenarioError::ParentCycle("b3".into()))
        );
    }

    /// RFC 0358: `op` is absent from files that do not use it, so no existing file or run hash
    /// moves; `mul` round-trips and changes the hash.
    #[test]
    fn op_is_omitted_when_set_and_hashed_when_mul() {
        let a = scenario();
        assert!(!a.to_toml().contains("op ="));
        let with_set = TEXT.replace("value = 0.25", "value = 0.25\nop = \"set\"");
        let b = Scenario::parse(&with_set).unwrap();
        assert_eq!(a, b);
        assert_eq!(hash(&a), hash(&b));
        let with_mul = TEXT.replace("value = 0.25", "value = 0.25\nop = \"mul\"");
        let c = Scenario::parse(&with_mul).unwrap();
        assert_eq!(c.branches[1].edits[0].op, EditOp::Mul);
        assert!(c.to_toml().contains("op = \"mul\""));
        assert_eq!(Scenario::parse(&c.to_toml()).unwrap(), c);
        assert_ne!(hash(&a), hash(&c));
    }

    #[test]
    fn the_format_is_required_and_a_later_one_is_named() {
        assert_eq!(
            Scenario::parse(&TEXT.replace("format = 1\n", "")),
            Err(ScenarioError::MissingFormat)
        );
        let later = TEXT.replace(
            "format = 1",
            &format!("format = {}\nnew_field = 1", FORMAT + 1),
        );
        assert_eq!(
            Scenario::parse(&later),
            Err(ScenarioError::NewerFormat(i64::from(FORMAT) + 1))
        );
        for bad in ["0", "\"1\"", "1.0"] {
            let text = TEXT.replace("format = 1", &format!("format = {bad}"));
            assert!(
                matches!(Scenario::parse(&text), Err(ScenarioError::BadFormat(_))),
                "{bad}"
            );
        }
        assert!(
            scenario()
                .to_toml()
                .starts_with(&format!("format = {FORMAT}\n"))
        );
    }

    #[test]
    fn an_unknown_field_is_refused_by_name_at_every_level() {
        let top = TEXT.replace("seeds = [1, 2]", "seeds = [1, 2]\nsead = 3");
        let branch = TEXT.replace("fork_tick = 24", "fork_tick = 24\nforktick = 24");
        let edit = TEXT.replace("value = 0.25", "value = 0.25\nvalu = 0.5");
        for (text, field) in [(top, "sead"), (branch, "forktick"), (edit, "valu")] {
            let e = Scenario::parse(&text).unwrap_err().to_string();
            assert!(e.contains(&format!("unknown field `{field}`")), "{e}");
        }
    }

    #[test]
    fn pin_fills_an_unpinned_build_and_names_a_different_one() {
        let mut s = scenario();
        assert_eq!(s.pin("0.0.1+x", "abc"), Ok(()));
        let m = s.pin("0.0.2+y", "def").unwrap_err();
        assert_eq!(m.engine, Some(("0.0.1+x".into(), "0.0.2+y".into())));
        assert_eq!(m.pack, Some(("abc".into(), "def".into())));
        let banner = m.to_string();
        assert!(
            banner.contains("engine 0.0.1+x (this is 0.0.2+y)"),
            "{banner}"
        );
        assert!(banner.contains("read-only"), "{banner}");
        assert_eq!(
            s.pin("0.0.1+x", "def").unwrap_err().engine,
            None,
            "only the differing part is named"
        );
        s.engine = UNPINNED.into();
        s.pack_hash = UNPINNED.into();
        s.pin("0.0.2+y", "def").unwrap();
        assert_eq!(
            (s.engine.as_str(), s.pack_hash.as_str()),
            ("0.0.2+y", "def")
        );
    }

    #[test]
    fn a_start_year_other_than_the_packs_is_refused_naming_both() {
        let mut s = scenario();
        s.start_year = 2000;
        assert_eq!(s.check_year(2000), Ok(()));
        let m = s.check_year(2005).unwrap_err();
        assert_eq!((m.start_year, m.pack_year), (2000, 2005));
        let e = m.to_string();
        assert!(e.contains("2000") && e.contains("2005"), "{e}");
    }

    #[test]
    fn a_resimulated_copy_keeps_the_content_and_takes_the_new_build() {
        let a = scenario();
        let b = a.resimulated("0.0.2+y", "def");
        assert_eq!(
            (b.engine.as_str(), b.pack_hash.as_str()),
            ("0.0.2+y", "def")
        );
        assert_eq!(
            (&b.branches, &b.params, &b.seeds),
            (&a.branches, &a.params, &a.seeds)
        );
        assert_ne!(hash(&a), hash(&b));
        let mut b = b;
        assert_eq!(b.pin("0.0.2+y", "def"), Ok(()));
    }
}
