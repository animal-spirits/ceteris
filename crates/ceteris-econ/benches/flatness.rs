//! The flatness benchmark (ADR 0234, task G1): the median tick time of the last five years of a
//! run against the first five, row counts per state table per decade, and peak resident
//! memory. The gate compares process CPU time per year with one rayon thread, since wall time
//! on a shared host follows its load (#202); wall-time medians and the load range are reported
//! beside it. Release build, default scenario, the calibrated pack (`CETERIS_PACK`, default
//! `data/packs/2000`) or the fixture. `FLATNESS_YEARS` sets the length (default 100; CI sets
//! 10 and reads the row counts only), `FLATNESS_SECTIONS` the sections switched on, separated by
//! commas (banks and budgets are made up where the pack has none), and `FLATNESS_THREADS` the threads (default 1). Writes `tests/perf/flatness.md`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use ceteris_core::awake::awake;
use ceteris_core::flatness::{self, Decade};
use ceteris_core::sim::SNAPSHOT_EVERY;
use ceteris_core::timing;
use ceteris_econ::fiscal_start::make_up;
use ceteris_econ::fixture::{made_up_government, small_world, united_states_banks};
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::CalibrationFiles;
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

/// The allocator of the `ceteris` binary (ADR 0297).
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const TICKS_PER_YEAR: usize = 12;

fn inputs() -> (EconInputs, &'static str) {
    let dir = std::env::var_os("CETERIS_PACK").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/packs/2000"),
        PathBuf::from,
    );
    if EconInputs::has_calibration(&dir) {
        let pack = Pack::load(&dir, &TransportParams::default()).expect("pack loads");
        return (
            EconInputs::from_pack(&pack, &dir).expect("pack inputs load"),
            "pack",
        );
    }
    eprintln!(
        "notice: no calibrated pack at {}; running the fixture",
        dir.display()
    );
    (small_world(), "fixture")
}

fn peak_rss_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    line.split_whitespace().nth(1)?.parse().ok()
}

/// Process CPU time (user plus system) in ms, from `ps`; the bench forbids the unsafe a
/// `getrusage` call needs.
fn cpu_ms() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "time=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps runs");
    let t = String::from_utf8_lossy(&out.stdout);
    t.trim().split(':').fold(0.0, |acc, part| {
        acc * 60.0 + part.parse::<f64>().unwrap_or(0.0)
    }) * 1e3
}

/// The one-minute load average.
fn load1() -> f64 {
    let out = std::process::Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .expect("sysctl runs");
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(f64::NAN)
}

fn tables(sim: &ceteris_core::sim::Sim<EconWorld>) -> Vec<(String, usize)> {
    let w = sim.world();
    vec![
        ("ledger_accounts".into(), w.ledger.n_accounts()),
        ("snapshots".into(), sim.snapshot_hashes().len()),
    ]
}

/// The count that the variable `name` gives, `default` without one.
fn count(name: &str, default: usize) -> usize {
    std::env::var(name).map_or(default, |v| v.parse().expect(name))
}

fn main() {
    let threads = count("FLATNESS_THREADS", 1);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .expect("thread pool");
    // on the pool with its threads awake, as `ceteris run` does
    awake(|| bench(threads));
}

fn bench(threads: usize) {
    let years = count("FLATNESS_YEARS", 100);
    let sections = std::env::var("FLATNESS_SECTIONS").unwrap_or_default();
    let (mut inputs, source) = inputs();
    // tables that no pack has yet: every country takes the United States' banks and a made-up budget
    let n = inputs.n_countries();
    if sections.contains("section.banks") && inputs.banks.is_none() {
        inputs.banks = Some(Arc::new(vec![Some(united_states_banks()); n]));
    }
    let trade = inputs.trade_params();
    // FLATNESS_GOODS=<n>: the synthetic n-goods world (ADR 0235) instead of the pack's goods
    let (inputs, trade) = match std::env::var("FLATNESS_GOODS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        Some(n) => ceteris_econ::synthetic::with_goods(&inputs, &trade, n),
        None => (inputs, trade),
    };
    // FLATNESS_SPANS=<path>: per-year wall time per span name, as CSV (year,name,ms), with the longest of a tick's spans
    // of a name beside their sum (`name.max`), the least that a tick waits for them on any number of cores. The clock on every system costs a
    // millisecond or two a tick, so it runs in the even years and the odd ones give the tick's own time
    let spans_out = std::env::var_os("FLATNESS_SPANS").map(PathBuf::from);
    let clocked = |year: usize| spans_out.is_some() && year.is_multiple_of(2);
    let mut span_ms = BTreeMap::<(usize, String), f64>::new();
    let mut sim = EconWorld::sim(Arc::new(inputs), EconParams::default(), trade);
    for s in sections.split(',').filter(|s| !s.is_empty()) {
        if s == "section.fiscal" && sim.world().inputs().fiscal.is_none() {
            make_up(sim.world_mut(), &made_up_government(), 0.5).expect("a budget that opens");
        }
        switch(sim.world_mut(), s, 1.0).expect("a section of this pack");
    }
    let mut secs = Vec::with_capacity(years * TICKS_PER_YEAR);
    let mut decades = vec![Decade {
        year: 0,
        rows: tables(&sim),
    }];
    let mut cpu_year = Vec::with_capacity(years);
    let mut loads = Vec::with_capacity(years);
    let mut cpu0 = cpu_ms();
    for year in 1..=years {
        if clocked(year) {
            timing::enable();
        } else {
            timing::disable();
        }
        let wall0 = Instant::now();
        for _ in 0..TICKS_PER_YEAR {
            let t = Instant::now();
            sim.step().expect("invariants hold");
            secs.push(t.elapsed().as_secs_f64());
            let mut spans = BTreeMap::<&str, Vec<f64>>::new();
            for sp in timing::take() {
                spans
                    .entry(sp.name)
                    .or_default()
                    .push((sp.end - sp.start) as f64 / 1e6);
            }
            for (name, ms) in spans {
                *span_ms.entry((year, name.into())).or_default() += ms.iter().sum::<f64>();
                if ms.len() > 1 {
                    let max = ms.iter().copied().fold(0.0, f64::max);
                    *span_ms.entry((year, format!("{name}.max"))).or_default() += max;
                }
            }
        }
        let cpu1 = cpu_ms();
        cpu_year.push(cpu1 - cpu0);
        loads.push(load1());
        cpu0 = cpu1;
        if spans_out.is_some() {
            span_ms.insert((year, "_wall".into()), wall0.elapsed().as_secs_f64() * 1e3);
            span_ms.insert((year, "_cpu".into()), cpu_year[year - 1]);
            span_ms.insert((year, "_load".into()), loads[year - 1]);
        }
        if year % 10 == 0 {
            decades.push(Decade {
                year: year as u32,
                rows: tables(&sim),
            });
        }
    }

    if let Some(path) = &spans_out {
        let mut csv = String::from("year,name,ms\n");
        for ((y, n), ms) in &span_ms {
            writeln!(csv, "{y},{n},{ms:.3}").unwrap();
        }
        std::fs::write(path, csv).expect("spans written");
    }

    let ratio = if years >= 10 {
        flatness::ratio(&cpu_year, 1)
    } else {
        f64::NAN
    };
    // one snapshot per SNAPSHOT_EVERY ticks, kept until the history tiers cap them (0236)
    let snapshot_bound = years * TICKS_PER_YEAR / SNAPSHOT_EVERY as usize + 1;
    let failures = flatness::check(ratio, &decades, &[("snapshots", snapshot_bound)]);

    let mut out = String::new();
    writeln!(out, "# Flatness report ({source}, {years} years)\n").unwrap();
    if threads != 1 || !sections.is_empty() {
        writeln!(out, "Threads: {threads}. Sections: {sections}.\n").unwrap();
    }
    if years >= 10 {
        let tpy = TICKS_PER_YEAR as f64;
        writeln!(
            out,
            "Median CPU per tick years 1 to 5: {:.2} ms; last five years: {:.2} ms; ratio {ratio:.3} (gate).\n",
            flatness::median(&cpu_year[..5]) / tpy,
            flatness::median(&cpu_year[years - 5..]) / tpy
        )
        .unwrap();
        let median = |years: std::ops::RangeInclusive<usize>| {
            let own = years.filter(|&y| !clocked(y));
            let ticks = own.flat_map(|y| &secs[(y - 1) * TICKS_PER_YEAR..y * TICKS_PER_YEAR]);
            flatness::median(&ticks.copied().collect::<Vec<f64>>())
        };
        let (first, last) = (median(1..=5), median(years - 4..=years));
        writeln!(
            out,
            "Median wall tick years 1 to 5: {:.2} ms; last five years: {:.2} ms; ratio {:.3}.\n",
            first * 1e3,
            last * 1e3,
            last / first
        )
        .unwrap();
        let (lo, hi) = loads.iter().fold((f64::INFINITY, 0.0_f64), |(lo, hi), &l| {
            (lo.min(l), hi.max(l))
        });
        writeln!(
            out,
            "Host load average during the run: {lo:.1} to {hi:.1}.\n"
        )
        .unwrap();
    }
    match peak_rss_kib() {
        Some(k) => writeln!(out, "Peak resident memory: {:.1} MiB.\n", k as f64 / 1024.0).unwrap(),
        None => writeln!(
            out,
            "Peak resident memory: not available on this platform.\n"
        )
        .unwrap(),
    }
    writeln!(
        out,
        "| Year | {} |",
        decades[0]
            .rows
            .iter()
            .map(|r| r.0.as_str())
            .collect::<Vec<_>>()
            .join(" | ")
    )
    .unwrap();
    writeln!(out, "|---|{}", "---|".repeat(decades[0].rows.len())).unwrap();
    for d in &decades {
        writeln!(
            out,
            "| {} | {} |",
            d.year,
            d.rows
                .iter()
                .map(|r| r.1.to_string())
                .collect::<Vec<_>>()
                .join(" | ")
        )
        .unwrap();
    }
    writeln!(
        out,
        "\nFailures: {}",
        if failures.is_empty() {
            "none".into()
        } else {
            format!("{failures:?}")
        }
    )
    .unwrap();
    print!("{out}");
    let report = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/perf/flatness.md");
    std::fs::create_dir_all(report.parent().unwrap()).unwrap();
    std::fs::write(report, &out).expect("report written");
    assert!(failures.is_empty(), "flatness gate failed");
}
