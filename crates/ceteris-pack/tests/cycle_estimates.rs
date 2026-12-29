//! The sizes of the two business-cycle processes of ADR 0463 (#848): productivity (PWT rtfpna) and real government
//! consumption (WDI NE.CON.GOVT.KD), each in logs less a linear trend over 2000 to 2010, an AR(1) a year.
//!
//! Eleven years with a fitted trend make the least-squares estimate of the persistence much too low and that of the
//! innovations too small (RFC 0687, ADR 1237). The persistence is a region's: the median of its economies' estimates, drawn
//! toward the world's, then the one at which half of the estimates of made-up series are lower (Andrews 1993). The size is
//! each economy's own, over the share of the variance that made-up series show at that persistence.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ceteris_pack::read::ByYear;
use ceteris_pack::read::people::read_pwt;
use ceteris_pack::read::wdi::{read_wdi, read_wdi_regions};

const FIRST: i64 = 2000;
const YEARS: usize = 11;
/// The most a year's deviation carries over: 0.979 a quarter, the persistence of productivity in King and Rebelo (1999).
const MOST: f64 = 0.92;
/// How many economies the world's median counts for beside a region's own.
const WORLD: f64 = 30.0;
const DRAWS: usize = 20_000;

/// Persistence and standard deviation of the innovations.
type Process = [f64; 2];

/// `x` less its linear trend.
fn detrended(x: &[f64; YEARS]) -> [f64; YEARS] {
    let mid = (YEARS - 1) as f64 / 2.0;
    let mean = x.iter().sum::<f64>() / YEARS as f64;
    let of = |i: usize| i as f64 - mid;
    let slope = (0..YEARS).map(|i| of(i) * x[i]).sum::<f64>()
        / (0..YEARS).map(|i| of(i) * of(i)).sum::<f64>();
    std::array::from_fn(|i| x[i] - mean - slope * of(i))
}

/// The least-squares AR(1) of the deviations of `x` from its trend.
fn least_squares(x: &[f64; YEARS]) -> Process {
    let e = detrended(x);
    let pairs = || e.iter().zip(&e[1..]);
    let rho = pairs().map(|(a, b)| a * b).sum::<f64>() / pairs().map(|(a, _)| a * a).sum::<f64>();
    let left = pairs()
        .map(|(a, b)| (b - rho * a) * (b - rho * a))
        .sum::<f64>();
    [rho, libm::sqrt(left / (YEARS - 1) as f64)]
}

/// Standard normal draws, the same on every machine (splitmix64, Box and Muller).
struct Normal(u64);

impl Normal {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn draw(&mut self) -> f64 {
        let (u, v) = (1.0 - self.uniform(), self.uniform());
        libm::sqrt(-2.0 * libm::log(u)) * libm::cos(std::f64::consts::TAU * v)
    }

    /// Eleven years of an AR(1), begun in its long-run spread.
    fn series(&mut self, [rho, sigma]: Process) -> [f64; YEARS] {
        let mut x = self.draw() * sigma / libm::sqrt(1.0 - rho * rho);
        std::array::from_fn(|i| {
            if i > 0 {
                x = rho * x + sigma * self.draw();
            }
            x
        })
    }
}

/// By persistence, the median of its least-squares estimates and the mean of their innovation variance over the true one.
struct Correction(Vec<[f64; 3]>);

impl Correction {
    fn new() -> Self {
        let steps = (MOST * 100.0).round() as usize;
        Self(
            (0..=steps)
                .map(|k| {
                    let (rho, mut normal) = (k as f64 / 100.0, Normal(1));
                    let mut found: Vec<Process> = (0..DRAWS)
                        .map(|_| least_squares(&normal.series([rho, 1.0])))
                        .collect();
                    let share = found.iter().map(|[_, s]| s * s).sum::<f64>() / DRAWS as f64;
                    found.sort_by(|a, b| a[0].total_cmp(&b[0]));
                    [rho, found[DRAWS / 2][0], share]
                })
                .collect(),
        )
    }

    /// The persistence whose estimates have the median `found`, and the share of the variance they show.
    fn of(&self, found: f64) -> [f64; 2] {
        let i = self.0.partition_point(|row| row[1] < found);
        match (i.checked_sub(1).map(|i| self.0[i]), self.0.get(i)) {
            (None, _) => [self.0[0][0], self.0[0][2]],
            (Some(last), None) => [last[0], last[2]],
            (Some(a), Some(b)) => {
                let t = (found - a[1]) / (b[1] - a[1]);
                [a[0] + t * (b[0] - a[0]), a[2] + t * (b[2] - a[2])]
            }
        }
    }

    /// Each economy's process from its region, empty where it has none, and its least-squares estimates.
    fn processes(&self, found: &[(&str, Process)]) -> Vec<Process> {
        let of = |r: Option<&str>| {
            let own = found.iter().filter(|(of, _)| r.is_none_or(|r| r == *of));
            own.map(|(_, p)| p[0]).collect::<Vec<f64>>()
        };
        let world = median(of(None));
        let mut by_region: BTreeMap<&str, [f64; 2]> = BTreeMap::new();
        for &(r, _) in found {
            by_region.entry(r).or_insert_with(|| {
                let own = of(Some(r));
                let n = if r.is_empty() { 0.0 } else { own.len() as f64 };
                self.of((n * median(own) + WORLD * world) / (n + WORLD))
            });
        }
        (found.iter())
            .map(|(r, [_, sigma])| {
                let [rho, share] = by_region[r];
                [rho, sigma / libm::sqrt(share)]
            })
            .collect()
    }
}

/// The logs of 2000 to 2010, for a series that has them all.
fn logs(x: &ByYear) -> Option<[f64; YEARS]> {
    let mut out = [0.0; YEARS];
    for (i, out) in out.iter_mut().enumerate() {
        *out = libm::log(x.get(&(FIRST + i as i64)).copied().filter(|x| *x > 0.0)?);
    }
    Some(out)
}

fn median(mut x: Vec<f64>) -> f64 {
    x.sort_by(f64::total_cmp);
    match x.len() {
        0 => f64::NAN,
        n => (x[(n - 1) / 2] + x[n / 2]) / 2.0,
    }
}

/// The yearly process at the month: the same long-run spread and the same tie between two years' ends (ADR 0463).
fn monthly([rho, sigma]: Process) -> Process {
    let m = libm::pow(rho, 1.0 / 12.0);
    [m, sigma * libm::sqrt((1.0 - m * m) / (1.0 - rho * rho))]
}

#[test]
#[ignore = "owner-side: reads PWT 11 and the WDI"]
fn the_cycles_of_2000_to_2010() {
    let path = |name: &str| std::env::var(name).ok().map(PathBuf::from);
    let (Some(pwt), Some(wdi)) = (path("CETERIS_PWT"), path("CETERIS_WDI_GOV")) else {
        eprintln!("skipped: CETERIS_PWT and CETERIS_WDI_GOV name the two files");
        return;
    };
    let (region, _) = read_wdi_regions(&wdi).unwrap();
    let tfp = read_pwt(&pwt, FIRST)
        .unwrap()
        .drift
        .remove("rtfpna")
        .unwrap();
    let government: BTreeMap<String, ByYear> = (read_wdi(&wdi).unwrap().into_iter())
        .filter(|(code, _)| region.contains_key(code))
        .collect();
    let correction = Correction::new();
    println!(
        "series, economy, region, least squares rho and sigma, rho and sigma, a month's rho and sigma"
    );
    for (name, series) in [("productivity", tfp), ("government", government)] {
        let (codes, found): (Vec<&String>, Vec<_>) = (series.iter())
            .filter_map(|(code, x)| {
                let r = region.get(code).map_or("", String::as_str);
                Some((code, (r, least_squares(&logs(x)?))))
            })
            .unzip();
        for ((code, (r, raw)), own) in codes.iter().zip(&found).zip(correction.processes(&found)) {
            let [m, s] = monthly(own);
            println!(
                "{name},{code},{r},{:.3},{:.4},{:.3},{:.4},{m:.4},{s:.5}",
                raw[0], raw[1], own[0], own[1]
            );
        }
    }
}

#[test]
fn the_estimates_find_the_process_that_made_the_series() {
    let correction = Correction::new();
    let made = [("a", [0.4, 0.02]), ("b", [0.8, 0.05])];
    let mut normal = Normal(7);
    let mut found: Vec<(&str, Process)> = Vec::new();
    for (r, p) in made {
        found.extend((0..5000).map(|_| (r, least_squares(&normal.series(p)))));
    }
    let own = correction.processes(&found);
    for (k, (r, [rho, sigma])) in made.into_iter().enumerate() {
        let (raw, own) = (&found[k * 5000..][..5000], &own[k * 5000..][..5000]);
        assert!((own[0][0] - rho).abs() < 0.05, "{r}: {}", own[0][0]);
        let raw = median(raw.iter().map(|(_, p)| p[0]).collect());
        assert!(raw < rho - 0.3, "{r}: {raw}");
        let variance = own.iter().map(|p| p[1] * p[1]).sum::<f64>() / own.len() as f64;
        assert!(
            (libm::sqrt(variance) / sigma - 1.0).abs() < 0.03,
            "{r}: {variance}"
        );
    }
}

#[test]
fn a_month_keeps_the_spread_and_the_tie_of_a_year() {
    let [m, s] = monthly([0.6, 0.02]);
    assert!((libm::pow(m, 12.0) - 0.6).abs() < 1e-12);
    let spread = |[rho, sigma]: Process| sigma / libm::sqrt(1.0 - rho * rho);
    assert!((spread([m, s]) / spread([0.6, 0.02]) - 1.0).abs() < 1e-12);
}
