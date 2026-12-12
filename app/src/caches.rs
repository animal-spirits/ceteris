//! The start-up offer to delete branch caches left by other builds (ADRs 0211, 0212; #796).
//! Never done without the user's press: results are recomputable from their scenarios, but a
//! user may keep an old build's cache to open its results read-only.

use std::path::Path;

use ceteris_run::branch::Thinning;
use ceteris_run::cache::{self, Cache};
use ceteris_run::retention::Retention;

use crate::formats::size;
use crate::strings::tr;

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub caches: Vec<Cache>,
    pub text: String,
}

/// The caches of other engines under `root` that the user has not chosen to keep, and the line
/// that offers them; None when there are none.
pub fn offer(root: &Path, engine: &str, kept: &[String]) -> Result<Option<Offer>, String> {
    let caches: Vec<Cache> = cache::others(root, engine)
        .map_err(|e| format!("{}: {e}", root.display()))?
        .into_iter()
        .filter(|c| !kept.contains(&c.engine))
        .collect();
    if caches.is_empty() {
        return Ok(None);
    }
    let bytes = caches.iter().map(|c| c.bytes).sum();
    let text = tr(
        "caches-offer",
        &[
            ("one", if caches.len() == 1 { "yes" } else { "no" }),
            ("count", &caches.len().to_string()),
            ("size", &size(bytes)),
        ],
    );
    Ok(Some(Offer { caches, text }))
}

/// Deletes every cache of `offer`; returns the bytes freed and the first failure, if any.
pub fn delete(offer: &Offer, engine: &str) -> (u64, Option<String>) {
    let mut freed = 0;
    let mut failure = None;
    for c in &offer.caches {
        match cache::remove(c, engine) {
            Ok(b) => freed += b,
            Err(e) => {
                failure.get_or_insert(e);
            }
        }
    }
    (freed, failure)
}

/// The line that asks before thinning the branch store over `budget` (ADR 0212, #838): the
/// branches it widens, the snapshot intervals they get, and the bytes it frees. A plan that frees
/// nothing (only the branch on show has snapshots) gets the over-budget notice instead.
pub fn thinning_text(plan: &Thinning, budget: u64) -> (String, bool) {
    let (used, budget) = (size(plan.used), size(budget));
    if plan.frees == 0 {
        let text = tr("thin-nothing", &[("size", &used), ("budget", &budget)]);
        return (text, false);
    }
    let mut text = if plan.branches.is_empty() {
        tr(
            "thin-unused",
            &[
                ("size", &used),
                ("budget", &budget),
                ("frees", &size(plan.frees)),
            ],
        )
    } else {
        let r = Retention::default();
        let offer = tr(
            "thin-offer",
            &[
                ("size", &used),
                ("budget", &budget),
                ("branches", &plan.branches.join(", ")),
                ("early", &(r.snapshot_early * plan.factor).to_string()),
                ("late", &(r.snapshot_late * plan.factor).to_string()),
                ("frees", &size(plan.frees)),
            ],
        );
        if plan.unused == 0 {
            offer
        } else {
            let unused = tr("thin-unused-too", &[("unused", &size(plan.unused))]);
            format!("{offer} {unused}")
        }
    };
    if !plan.fits {
        text = format!("{text} {}", tr("thin-short", &[]));
    }
    (text, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_run::store::ChunkStore;

    #[test]
    fn offers_other_builds_not_kept_and_deletes_only_them() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for e in ["old", "older", "now"] {
            ChunkStore::open(cache::store_dir(root, e), e).unwrap();
        }
        assert_eq!(offer(&dir.path().join("none"), "now", &[]).unwrap(), None);
        let o = offer(root, "now", &["older".into()]).unwrap().unwrap();
        assert_eq!(o.caches.len(), 1);
        assert!(
            o.text
                .starts_with("Branch caches from another build use 3 B.")
        );
        let (freed, failure) = delete(&o, "now");
        assert_eq!((freed, failure), (3, None));
        let left: Vec<String> = cache::list(root)
            .unwrap()
            .into_iter()
            .map(|c| c.engine)
            .collect();
        assert_eq!(left, ["now", "older"]);
        assert_eq!(offer(root, "now", &["older".into()]).unwrap(), None);
    }

    #[test]
    fn the_thinning_line_names_branches_intervals_and_bytes() {
        let plan = Thinning {
            branches: vec!["alt".into(), "tariff".into()],
            factor: 2,
            used: 30,
            unused: 0,
            frees: 12,
            fits: true,
        };
        let (text, ask) = thinning_text(&plan, 20);
        assert!(ask);
        assert_eq!(
            text,
            "The branch store holds 30 B, over its 20 B budget. Snapshots of alt, tariff every \
             24 months for their first 25 years and every 120 after would free 12 B."
        );
        let short = Thinning {
            fits: false,
            ..plan.clone()
        };
        assert!(
            thinning_text(&short, 20)
                .0
                .ends_with("still be over its budget.")
        );
        let also = Thinning {
            unused: 5,
            ..plan.clone()
        };
        assert!(thinning_text(&also, 20).0.ends_with(
            "would free 12 B. That includes 5 B of snapshots left by earlier runs, which no \
             branch uses now."
        ));
        let alone = Thinning {
            branches: Vec::new(),
            factor: 1,
            unused: 12,
            ..plan.clone()
        };
        let (text, ask) = thinning_text(&alone, 20);
        assert!(ask);
        assert_eq!(
            text,
            "The branch store holds 30 B, over its 20 B budget. Deleting snapshots left by \
             earlier runs, which no branch uses now, would free 12 B."
        );
        let none = Thinning { frees: 0, ..plan };
        let (text, ask) = thinning_text(&none, 20);
        assert!(!ask);
        assert!(text.contains("only the branch on show"));
    }
}
