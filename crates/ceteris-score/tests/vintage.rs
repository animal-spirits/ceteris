//! Real-time vintages, the sealed window and Monte Carlo error (#739, #785; ADRs 0052, 0107;
//! RFC 0390). The three spec-named tests of specs/inference/SPEC.md Branch C.

use std::fs;

use ceteris_score::metrics::{mc_se_batch_means, mc_se_probability};
use ceteris_score::sealed::{SEALED, SealedGate, admit};
use ceteris_score::vintage::{Date, Release, Vintages};

/// A GDP-growth series as an agency revises it: each period's first release in spring of the
/// next year, revisions later.
fn series() -> Vintages {
    let rows = [
        (2008, Date::new(2009, 4, 15), 0.4),
        (2008, Date::new(2009, 10, 1), -0.1),
        (2008, Date::new(2011, 7, 29), -0.3),
        (2009, Date::new(2010, 4, 14), -2.6),
        (2009, Date::new(2010, 7, 30), -2.4),
        (2010, Date::new(2011, 4, 13), 2.9),
        (2019, Date::new(2020, 4, 15), 2.3),
    ];
    let mut v = Vintages::default();
    for (p, released, value) in rows {
        v.insert(p, Release { released, value }).unwrap();
    }
    v
}

#[test]
fn a_2010_origin_forecast_reads_only_data_released_by_then() {
    let v = series();
    let seen = v.as_of(Date::origin(2010), None).unwrap();
    // 2008 as revised in October 2009, not the 2011 revision; 2009 and later not yet released.
    assert_eq!(seen.keys().copied().collect::<Vec<_>>(), [2008]);
    assert_eq!(seen[&2008].value, -0.1);
    assert!(seen.values().all(|r| r.released <= Date::origin(2010)));

    // A release on the origin day counts as published by then.
    let day = v.as_of(Date::new(2010, 4, 14), None).unwrap();
    assert_eq!(day[&2009].value, -2.6);

    // Outcomes: scored against the first release, the latest reported beside it.
    let o = v.outcome(2009, None).unwrap().unwrap();
    assert_eq!((o.first.value, o.latest.value), (-2.6, -2.4));
    assert_eq!(v.outcome(2011, None).unwrap(), None);
}

#[test]
fn vintages_read_from_csv_and_refuse_ambiguous_releases() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gdp.csv");
    fs::write(
        &path,
        "period,released,value\n2009,2010-04-14,-2.6\n2009,2010-07-30,-2.4\n",
    )
    .unwrap();
    let v = Vintages::read_csv(&path).unwrap();
    assert_eq!(v.outcome(2009, None).unwrap().unwrap().first.value, -2.6);

    fs::write(
        &path,
        "period,released,value\n2009,2010-04-14,-2.6\n2009,2010-04-14,-2.5\n",
    )
    .unwrap();
    assert!(
        Vintages::read_csv(&path)
            .unwrap_err()
            .contains("two releases")
    );
    fs::write(&path, "period,released,value\n2009,2010-4-14,-2.6\n").unwrap();
    assert!(Vintages::read_csv(&path).unwrap_err().contains("line 2"));
}

#[test]
fn scorer_refuses_2019_2024_targets_without_the_sealed_gate_flag_and_the_flag_writes_a_changelog_entry()
 {
    let v = series();
    for y in SEALED {
        assert!(admit(y, None).is_err(), "{y}");
    }
    assert!(admit(2018, None).is_ok() && admit(2025, None).is_ok());
    assert!(v.outcome(2019, None).is_err());
    // An origin after a sealed release would read it: refused too.
    assert!(v.as_of(Date::origin(2021), None).is_err());

    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("CHANGELOG.md");
    let before = "# Changelog\n\n## Unreleased\n\n### Earlier entry (#1)\n\n- text\n";
    fs::write(&log, before).unwrap();
    let gate = SealedGate::open(&log, "P9", Date::new(2027, 3, 1)).unwrap();
    assert_eq!(gate.gate(), "P9");
    let after = fs::read_to_string(&log).unwrap();
    assert_eq!(
        after,
        "# Changelog\n\n## Unreleased\n\n### Sealed gate: P9 (2027-03-01)\n\n- `ceteris-score` \
         opened the sealed window (2019-2024) for the P9 gate score (ADR 0107).\n\n\
         ### Earlier entry (#1)\n\n- text\n"
    );
    assert_eq!(
        v.outcome(2019, Some(&gate)).unwrap().unwrap().first.value,
        2.3
    );
    assert!(v.as_of(Date::origin(2021), Some(&gate)).is_ok());

    // No changelog, or no Unreleased section: no flag.
    fs::write(&log, "# Changelog\n").unwrap();
    assert!(SealedGate::open(&log, "P9", Date::new(2027, 3, 1)).is_err());
    assert!(SealedGate::open(&dir.path().join("none.md"), "P9", Date::new(2027, 3, 1)).is_err());
}

/// SplitMix64 (Steele, Lea and Flood 2014), enough for a toy.
struct SplitMix(u64);

impl SplitMix {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn bernoulli_toy_at_k_32_reports_a_standard_error_within_10_percent() {
    // Event probability 0.3, K = 32 members, 20 000 replications. The mean reported standard
    // error of the estimated probability must be within 10% of the replications' empirical sd,
    // for the closed form and for batch means. Both pass numbers fixed before the first run.
    const K: usize = 32;
    const R: usize = 20_000;
    let p = 0.3;
    let mut rng = SplitMix(0xCE7E_2150);
    let (mut est, mut se, mut se_batch) = (Vec::new(), 0.0, 0.0);
    for _ in 0..R {
        let members: Vec<f64> = (0..K)
            .map(|_| f64::from(u8::from(rng.uniform() < p)))
            .collect();
        let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len() as f64;
        let phat = mean(&members);
        est.push(phat);
        se += mc_se_probability(phat, K);
        se_batch += mc_se_batch_means(&members, mean);
    }
    let m = est.iter().sum::<f64>() / R as f64;
    let sd = (est.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (R - 1) as f64).sqrt();
    for (name, reported) in [
        ("closed form", se / R as f64),
        ("batch means", se_batch / R as f64),
    ] {
        let rel = (reported - sd).abs() / sd;
        assert!(
            rel < 0.10,
            "{name}: reported {reported}, empirical {sd}, off {rel}"
        );
    }
}

/// Releases listed latest first read as releases listed in date order; a repeated date names
/// the line that repeats it.
#[test]
fn csv_releases_in_any_order_read_in_release_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gdp.csv");
    let mut text = String::from("period,released,value\n");
    for day in (1..=28).rev() {
        text.push_str(&format!("2009,2010-02-{day:02},{day}\n"));
    }
    fs::write(&path, &text).unwrap();
    let v = Vintages::read_csv(&path).unwrap();
    let mut want = Vintages::default();
    for day in 1..=28 {
        let released = Date::new(2010, 2, day);
        want.insert(
            2009,
            Release {
                released,
                value: f64::from(day),
            },
        )
        .unwrap();
    }
    assert_eq!(v, want);
    text.push_str("2009,2010-02-14,0\n");
    fs::write(&path, &text).unwrap();
    let err = Vintages::read_csv(&path).unwrap_err();
    assert!(
        err.ends_with("line 30: period 2009: two releases on 2010-02-14"),
        "{err}"
    );
}

/// Releases listed latest first are read in time linear in the lines: they are collected by
/// date and built once, not inserted at the front of a sorted vector line by line (#1174). The
/// inserts moved 1.3e12 bytes for these 400,000 lines: 25.7 s for 300,000 of them on the
/// development host (2026-12-11), against 0.15 s read as now.
#[test]
fn many_releases_latest_first_are_read_without_a_shift_per_line() {
    const N: usize = 400_000;
    let date = |k: usize| {
        let (year, month, day) = (k / 336, k / 28 % 12, k % 28);
        Date::new(1100 + year as i32, month as u8 + 1, day as u8 + 1)
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gdp.csv");
    let mut text = String::from("period,released,value\n");
    for k in (0..N).rev() {
        text.push_str(&format!("2009,{},{k}\n", date(k)));
    }
    fs::write(&path, &text).unwrap();
    let started = std::time::Instant::now();
    let v = Vintages::read_csv(&path).unwrap();
    let took = started.elapsed();
    assert!(took.as_secs() < 5, "reading took {took:?}");
    let first = v.as_of(date(0), None).unwrap();
    assert_eq!(first[&2009].value, 0.0);
    let latest = v.as_of(date(N - 1), None).unwrap();
    assert_eq!(latest[&2009].value, (N - 1) as f64);
}

#[test]
fn dates_parse_only_when_the_day_exists_in_that_month() {
    assert_eq!(Date::parse("2024-02-29").unwrap(), Date::new(2024, 2, 29));
    assert_eq!(Date::parse("2000-02-29").unwrap(), Date::new(2000, 2, 29));
    for bad in [
        "2023-02-29",
        "1900-02-29",
        "2024-04-31",
        "2024-13-01",
        "2024-00-10",
        "2024-1-01",
    ] {
        assert!(Date::parse(bad).is_err(), "{bad}");
    }
}
