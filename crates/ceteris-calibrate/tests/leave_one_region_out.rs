//! Leave-one-region-out runner (spec 15.7, PREREGISTRATION.md section 5, RFC 0381) on planted
//! fits whose outcome is known, and its region assignment on the CI pack when `CETERIS_PACK` is
//! set. The block calibrations and the full pack it is meant for are owner-side.

use std::path::PathBuf;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::inference::Bounds;
use ceteris_calibrate::inference::loro::{self, Fit, REGIONS, Score, Verdict};

const PER_REGION: usize = 3;

/// Seven regions of three countries each, `R1` to `R7`.
fn world() -> (Vec<String>, Vec<String>) {
    let regions: Vec<String> = (0..REGIONS * PER_REGION)
        .map(|i| format!("R{}", i / PER_REGION + 1))
        .collect();
    let codes = (0..regions.len()).map(|i| format!("C{i:02}")).collect();
    (codes, regions)
}

/// One parameter `a`, estimated as the mean of the kept countries' targets; a region scores
/// moment `level` as passing when `a` is within half its mean target, with CRPS the distance
/// plus 0.1.
struct Mean {
    targets: Vec<f64>,
}

impl Mean {
    fn new(regions: &[String], far: &[(&str, f64)]) -> Self {
        let targets = regions
            .iter()
            .map(|r| far.iter().find(|(k, _)| k == r).map_or(1.0, |(_, v)| *v))
            .collect();
        Mean { targets }
    }

    fn fit(&self, kept: &[bool]) -> Result<Fit, String> {
        let x: Vec<f64> = (0..kept.len())
            .filter(|&i| kept[i])
            .map(|i| self.targets[i])
            .collect();
        Ok(Fit {
            estimates: vec![x.iter().sum::<f64>() / x.len() as f64],
            held: vec![false],
        })
    }

    fn score(&self, p: &[f64], members: &[usize]) -> Result<Score, String> {
        let m = members.iter().map(|&i| self.targets[i]).sum::<f64>() / members.len() as f64;
        let gap = (p[0] - m).abs();
        Ok(Score {
            moments: vec![("level".into(), gap <= 0.5 * m)],
            crps: gap + 0.1,
        })
    }
}

fn names(n: &[&str]) -> Vec<String> {
    n.iter().map(|s| (*s).to_owned()).collect()
}

fn bounds(n: usize) -> Bounds {
    Bounds::new(vec![1e-6; n], vec![1e6; n]).unwrap()
}

fn run_mean(regions: &[String], codes: &[String], m: &Mean) -> loro::Report {
    loro::run(
        codes,
        regions,
        &names(&["a"]),
        &bounds(1),
        &mut |k| m.fit(k),
        &mut |p, r| m.score(p, r),
    )
    .unwrap()
}

/// A parameter driven by one region's targets moves past the factor 1.5 when that region is left
/// out: unstable there, stable in the other six, so the count passes and the parameter is flagged.
#[test]
fn a_parameter_fitted_on_one_region_is_flagged_and_the_count_still_passes() {
    let (codes, regions) = world();
    let m = Mean::new(&regions, &[("R1", 20.0)]);
    let report = run_mean(&regions, &codes, &m);
    assert_eq!(report.rows.len(), REGIONS);
    assert_eq!(report.stable_in(0), REGIONS - 1);
    assert!(!report.rows[0].stable[0], "{}", report.report());
    assert_eq!(report.flagged_parameters(), ["a"]);
    assert_eq!(report.verdict(), Verdict::Pass, "{}", report.report());
    assert!(report.report().contains("UNSTABLE"));
}

/// Two such regions leave the parameter stable in five of seven: the stability rule fails.
#[test]
fn a_parameter_unstable_in_two_regions_fails() {
    let (codes, regions) = world();
    let m = Mean::new(&regions, &[("R1", 1000.0), ("R2", 1000.0)]);
    let report = run_mean(&regions, &codes, &m);
    assert!(
        report.stable_in(0) < loro::MIN_REGIONS,
        "{}",
        report.report()
    );
    assert_eq!(report.verdict(), Verdict::Fail);
}

/// A leave-out estimate within the factor but outside its register range is unstable.
#[test]
fn an_estimate_outside_its_register_range_is_unstable() {
    let (codes, regions) = world();
    let m = Mean::new(&regions, &[("R1", 20.0)]);
    let report = loro::run(
        &codes,
        &regions,
        &names(&["a"]),
        &Bounds::new(vec![0.5], vec![4.1]).unwrap(),
        &mut |k| m.fit(k),
        &mut |p, r| m.score(p, r),
    )
    .unwrap();
    // leaving R2 out gives 4.17, within 1.5 of the full 3.71 but above 4.1
    assert!((report.full[0] - 78.0 / 21.0).abs() < 1e-12);
    assert!(!report.rows[1].stable[0]);
    assert_eq!(report.stable_in(0), 0);
}

/// Six regions cannot be counted against a rule over seven.
#[test]
fn fewer_than_seven_regions_is_incomplete_and_unassigned_countries_are_never_left_out() {
    let (codes, mut regions) = world();
    for r in regions.iter_mut().filter(|r| *r == "R7") {
        r.clear();
    }
    let m = Mean::new(&regions, &[]);
    let report = run_mean(&regions, &codes, &m);
    assert_eq!(report.rows.len(), REGIONS - 1);
    assert_eq!(report.unassigned, codes[18..]);
    assert_eq!(report.verdict(), Verdict::Incomplete);
    assert!(report.report().contains("never left out: C18, C19, C20"));
}

/// A parameter whose moment is observed only in the left-out region is held at its full-sample
/// estimate: stable by construction, and the report says so.
#[test]
fn a_parameter_held_at_its_full_sample_estimate_is_reported() {
    let (codes, regions) = world();
    let only_r7: Vec<bool> = regions.iter().map(|r| r == "R7").collect();
    let report = loro::run(
        &codes,
        &regions,
        &names(&["a", "b"]),
        &bounds(2),
        &mut |kept| {
            let held = !(0..kept.len()).any(|i| kept[i] && only_r7[i]);
            Ok(Fit {
                estimates: vec![1.0, 2.0],
                held: vec![false, held],
            })
        },
        &mut |_, _| {
            Ok(Score {
                moments: vec![("m".into(), true)],
                crps: 1.0,
            })
        },
    )
    .unwrap();
    let r7 = report.rows.iter().find(|r| r.region == "R7").unwrap();
    assert_eq!(r7.fit.held, [false, true]);
    assert!(r7.stable[1]);
    assert!(report.report().contains("held at full sample: b"));
    assert_eq!(report.verdict(), Verdict::Pass);
}

/// A moment that passes under the full-sample parameters and fails under the leave-out ones is
/// lost; a CRPS more than 1.2 times the full-sample one loses skill. Both flag the region.
#[test]
fn transfer_and_skill_are_judged_per_region() {
    let (codes, regions) = world();
    let report = loro::run(
        &codes,
        &regions,
        &names(&["a"]),
        &bounds(1),
        &mut |kept| {
            let all = kept.iter().all(|k| *k);
            Ok(Fit {
                estimates: vec![if all { 1.0 } else { 1.1 }],
                held: vec![false],
            })
        },
        &mut |p, members| {
            let r1 = members[0] < PER_REGION;
            let full = p[0] == 1.0;
            Ok(Score {
                moments: vec![("m".into(), full || !r1)],
                crps: if full || members[0] != PER_REGION {
                    1.0
                } else {
                    1.3
                },
            })
        },
    )
    .unwrap();
    assert_eq!(report.rows[0].lost, ["m"]);
    assert!(!report.rows[1].skill);
    assert_eq!(report.flagged_regions(), ["R1", "R2"]);
    assert_eq!(report.transfer_in(), REGIONS - 1);
    assert_eq!(report.skill_in(), REGIONS - 1);
    assert_eq!(report.verdict(), Verdict::Pass);
}

#[test]
fn inconsistent_inputs_are_refused() {
    let (codes, regions) = world();
    let m = Mean::new(&regions, &[]);
    let short = loro::run(
        &codes[1..],
        &regions,
        &names(&["a"]),
        &bounds(1),
        &mut |k| m.fit(k),
        &mut |p, r| m.score(p, r),
    );
    assert!(short.is_err());
    let zero = loro::run(
        &codes,
        &regions,
        &names(&["a"]),
        &bounds(1),
        &mut |_| {
            Ok(Fit {
                estimates: vec![0.0],
                held: vec![false],
            })
        },
        &mut |p, r| m.score(p, r),
    );
    assert!(zero.unwrap_err().contains("factor band undefined"));
    let far = Mean::new(&regions, &[("R1", 5.0)]);
    let full = far.fit(&vec![true; codes.len()]).unwrap().estimates[0];
    let missing = loro::run(
        &codes,
        &regions,
        &names(&["a"]),
        &bounds(1),
        &mut |k| far.fit(k),
        &mut |p, _| {
            Ok(Score {
                moments: if p[0] == full {
                    vec![("m".into(), true)]
                } else {
                    vec![]
                },
                crps: 1.0,
            })
        },
    );
    assert!(missing.unwrap_err().contains("not scored"));
}

/// The CI pack's regions (`econ_countries.region`, RFC 0381): every country is in exactly one
/// region row or never left out, and the run is incomplete until the pack has the seven. A pack
/// built before RFC 0381 has no regions for its ICIO economies, so every country is unassigned.
#[test]
fn the_runner_covers_every_ci_pack_country_once() {
    let Some(pack) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset (the calibrated CI pack)");
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    let regions = benchmark::regions(&pack).unwrap();
    let m = Mean {
        targets: vec![1.0; codes.len()],
    };
    let report = run_mean(&regions, &codes, &m);
    eprintln!("{}", report.report());
    let covered: usize = report.rows.iter().map(|r| r.countries).sum();
    assert_eq!(covered + report.unassigned.len(), codes.len());
    assert!(report.rows.len() <= REGIONS);
    if report.rows.len() < REGIONS {
        assert_eq!(report.verdict(), Verdict::Incomplete);
    }
}
