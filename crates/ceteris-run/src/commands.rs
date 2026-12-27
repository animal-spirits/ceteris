//! The command registry of the workbench (ADR 0188): every verb once, with its arguments and
//! one line of help, for the CLI, `serve` and the app's palette to share. The scenario-file
//! verbs are functions here; the CLI builds the verbs that run worlds.

use std::collections::BTreeSet;

use crate::scenario::{
    Branch, Edit, EditKind, EditOp, EditSource, MAX_EDITS_PER_BRANCH, Scenario, ScenarioError,
};
use crate::vcs::{self, Skipped};

pub struct Command {
    pub name: &'static str,
    pub usage: &'static str,
    pub summary: &'static str,
    /// Whether the verb exists yet.
    pub built: bool,
}

const fn cmd(
    name: &'static str,
    usage: &'static str,
    summary: &'static str,
    built: bool,
) -> Command {
    Command {
        name,
        usage,
        summary,
        built,
    }
}

pub const REGISTRY: &[Command] = &[
    cmd(
        "new",
        "new FILE --pack-hash H --engine E [--start-year Y] [--seeds 1,2]",
        "write a scenario with a root branch `main` (start year 2000, seeds 1 to 32 unless given)",
        true,
    ),
    cmd(
        "fork",
        "fork FILE --from BRANCH --at TICK --id ID",
        "add a branch forked from another at a tick",
        true,
    ),
    cmd(
        "edit",
        "edit FILE --branch B --at TICK --kind K --target T --value V [--query Q]",
        "append an edit to a branch",
        true,
    ),
    cmd(
        "diff",
        "diff FILE A B",
        "list the edits of two branches that differ",
        true,
    ),
    cmd(
        "run",
        "run FILE --branch B --seed S --ticks N --fixture|--pack DIR [--inject-halt TICK] --out DIR",
        "run one member of a branch and write its outcomes",
        true,
    ),
    cmd(
        "ensemble",
        "ensemble FILE --branch B [--baseline A] --ticks N --fixture|--pack DIR --out DIR",
        "run a branch over its seeds with drawn parameters",
        true,
    ),
    cmd(
        "effects",
        "effects FILE --branch B [--baseline A] --ticks N --fixture|--pack DIR --out DIR",
        "paired effects of a branch against its baseline",
        true,
    ),
    cmd(
        "explain",
        "explain FILE --branch B [--baseline A] --ticks N --fixture|--pack DIR --out DIR [--reference]",
        "Shapley split of a branch's effect over the price, wage and trade-share channels",
        true,
    ),
    cmd(
        "blame",
        "blame FILE --branch B [--baseline A] --ticks N --fixture|--pack DIR",
        "rank a branch's edits beyond its baseline by leave-one-out effect",
        true,
    ),
    cmd(
        "bisect",
        "bisect FILE --good A --bad B --ticks N --fixture|--pack DIR [--seed S] [--tol T]",
        "find the first edit of a branch that changes an outcome",
        true,
    ),
    cmd(
        "rebase",
        "rebase FILE --branch B --onto O --at TICK",
        "move a branch to another parent",
        true,
    ),
    cmd(
        "cherry-pick",
        "cherry-pick FILE --from B --onto O --edits 0,1",
        "copy edits between branches",
        true,
    ),
    cmd(
        "share",
        "share FILE --branch B --seed S",
        "print the run hash",
        true,
    ),
    cmd(
        "resimulate",
        "resimulate FILE --fixture|--pack DIR --out NEW",
        "write the scenario pinned to this engine and the pack in DIR as a new file",
        true,
    ),
    cmd(
        "serve",
        "serve --scenario FILE --tables DIR --token-file F [--port P]",
        "serve the tables read-only on a loopback socket (JSON-RPC, Arrow IPC)",
        true,
    ),
    cmd("api", "api schema", "print the tables of the API", true),
    cmd(
        "fetch",
        "fetch HASH --scenario FILE --ticks N --fixture|--pack DIR",
        "recompute a shared run from its scenario file and print its state hash",
        true,
    ),
];

/// Members of a default ensemble (spec 14.1: an ensemble is a branch times K seeds, default
/// K = 32).
pub const DEFAULT_K: u64 = 32;

/// The seeds a new scenario gets when none are given: 1 to [`DEFAULT_K`].
pub fn default_seeds() -> Vec<u64> {
    (1..=DEFAULT_K).collect()
}

/// A scenario with one root branch on the pack `pack_hash`, starting at that pack's origin
/// `start_year` (ADR 0813).
pub fn new_scenario(pack_hash: &str, start_year: u32, engine: &str, seeds: Vec<u64>) -> Scenario {
    Scenario {
        format: crate::scenario::FORMAT,
        pack_hash: pack_hash.to_string(),
        engine: engine.to_string(),
        start_year,
        replay: Default::default(),
        seeds,
        params: Default::default(),
        branches: vec![Branch {
            id: "main".to_string(),
            parent: None,
            fork_tick: None,
            edits: vec![],
        }],
    }
}

pub fn share(s: &Scenario, branch: &str, seed: u64) -> Result<String, ScenarioError> {
    let hash = s.run_hash(branch, seed)?;
    Ok(hash.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn fork(s: &Scenario, from: &str, at: u32, id: &str) -> Result<Scenario, ScenarioError> {
    s.branch(from)?;
    let mut out = s.clone();
    out.branches.push(Branch {
        id: id.to_string(),
        parent: Some(from.to_string()),
        fork_tick: Some(at),
        edits: vec![],
    });
    out.validate()?;
    Ok(out)
}

pub fn add_edit(s: &Scenario, branch: &str, edit: Edit) -> Result<Scenario, ScenarioError> {
    s.branch(branch)?;
    let mut out = s.clone();
    let b = out
        .branches
        .iter_mut()
        .find(|b| b.id == branch)
        .expect("checked above");
    if b.edits.len() >= MAX_EDITS_PER_BRANCH {
        return Err(ScenarioError::TooManyEdits(branch.to_string()));
    }
    b.edits.push(edit);
    out.validate()?;
    Ok(out)
}

pub fn user_edit(
    tick: u32,
    kind: EditKind,
    target: &str,
    value: f64,
    query: Option<String>,
) -> Edit {
    Edit {
        tick,
        source: EditSource::Cli,
        god: kind == EditKind::State,
        kind,
        target: target.to_string(),
        value,
        op: EditOp::Set,
        query,
    }
}

fn edit_line(e: &Edit) -> String {
    let q = e
        .query
        .as_deref()
        .map_or(String::new(), |q| format!(" where {q}"));
    format!("{} {:?} {} = {}{}", e.tick, e.kind, e.target, e.value, q)
}

fn skipped_lines(skipped: &[Skipped]) -> Vec<String> {
    skipped
        .iter()
        .map(|s| format!("skipped {:?}: {}", s.reason, edit_line(&s.edit)))
        .collect()
}

/// Without a world only the fork-tick rule can be checked; absent targets surface at run time.
pub fn rebase(
    s: &Scenario,
    branch: &str,
    onto: &str,
    at: u32,
) -> Result<(Scenario, Vec<String>), ScenarioError> {
    let (out, skipped) = vcs::rebase(s, branch, onto, at, |_| true)?;
    Ok((out, skipped_lines(&skipped)))
}

pub fn cherry_pick(
    s: &Scenario,
    from: &str,
    onto: &str,
    picks: &[usize],
) -> Result<(Scenario, Vec<String>), ScenarioError> {
    let (out, skipped) = vcs::cherry_pick(s, from, picks, onto, |_| true)?;
    Ok((out, skipped_lines(&skipped)))
}

/// Edits only in `a` (`-`) or only in `b` (`+`), over the whole lineage with fork ticks.
pub fn diff(s: &Scenario, a: &str, b: &str) -> Result<Vec<String>, ScenarioError> {
    let flat = |id: &str| -> Result<Vec<String>, ScenarioError> {
        let mut out = Vec::new();
        for br in s.lineage(id)? {
            for e in &br.edits {
                out.push(edit_line(e));
            }
        }
        Ok(out)
    };
    let (fa, fb) = (flat(a)?, flat(b)?);
    let (in_a, in_b): (BTreeSet<&String>, BTreeSet<&String>) =
        (fa.iter().collect(), fb.iter().collect());
    let mut lines: Vec<String> = fa
        .iter()
        .filter(|x| !in_b.contains(x))
        .map(|x| format!("- {x}"))
        .collect();
    lines.extend(
        fb.iter()
            .filter(|x| !in_a.contains(x))
            .map(|x| format!("+ {x}")),
    );
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::MAX_BRANCHES;

    #[test]
    fn registry_names_are_unique_and_cover_the_verbs() {
        let mut names: Vec<_> = REGISTRY.iter().map(|c| c.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 17);
        assert!(REGISTRY.iter().all(|c| c.usage.starts_with(c.name)));
    }

    #[test]
    fn edit_refuses_past_the_cap_instead_of_truncating() {
        let mut s = new_scenario("p", 2000, "e", vec![1]);
        let edit = user_edit(0, EditKind::Param, "p.0", 1.0, None);
        s.branches[0].edits = vec![edit.clone(); MAX_EDITS_PER_BRANCH];
        assert_eq!(
            add_edit(&s, "main", edit),
            Err(ScenarioError::TooManyEdits("main".to_string()))
        );
        assert_eq!(s.branches[0].edits.len(), MAX_EDITS_PER_BRANCH);
    }

    #[test]
    fn edit_refuses_a_tick_before_the_fork() {
        let s = fork(&new_scenario("p", 2000, "e", vec![1]), "main", 12, "tariff").unwrap();
        let edit = user_edit(11, EditKind::Policy, "tariff.0.1.0", 0.25, None);
        assert_eq!(
            add_edit(&s, "tariff", edit),
            Err(ScenarioError::EditBeforeFork {
                branch: "tariff".to_string(),
                tick: 11,
                fork_tick: 12,
            })
        );
    }

    #[test]
    fn fork_refuses_past_the_cap() {
        let mut s = new_scenario("p", 2000, "e", vec![1]);
        for i in 1..MAX_BRANCHES {
            s = fork(&s, "main", 1, &format!("b{i}")).unwrap();
        }
        assert_eq!(
            fork(&s, "main", 1, "one-too-many"),
            Err(ScenarioError::TooManyBranches)
        );
    }

    #[test]
    fn new_fork_edit_diff_compose() {
        let s = new_scenario("p", 2000, "e", vec![1]);
        let s = fork(&s, "main", 12, "tariff").unwrap();
        let hash = s.run_hash("tariff", 1).unwrap();
        let s = add_edit(
            &s,
            "tariff",
            user_edit(13, EditKind::Policy, "tariff.0.1.0", 0.25, None),
        )
        .unwrap();
        assert_ne!(s.run_hash("tariff", 1).unwrap(), hash);
        assert_eq!(
            diff(&s, "main", "tariff").unwrap(),
            ["+ 13 Policy tariff.0.1.0 = 0.25"]
        );
        assert_eq!(Scenario::parse(&s.to_toml()).unwrap(), s);
        assert!(fork(&s, "nope", 1, "x").is_err());
    }
}
