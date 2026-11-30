//! W3 fan chart geometry (specs/p3/PLAN.md Branch W): a branch and its baseline as quantile
//! bands across ensemble members, laid out in pixel space for the renderer. Pure arithmetic with
//! no GPU or ensemble code: inputs are per-tick quantiles from the `series` and `effects` tables.

/// Quantiles of one series across members at one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub tick: f64,
    pub lo: f64,
    pub mid: f64,
    pub hi: f64,
}

pub type Point = [f64; 2];

pub struct Chart {
    /// Closed polygon: the upper edge left to right, then the lower edge right to left.
    pub branch_band: Vec<Point>,
    pub branch_mid: Vec<Point>,
    pub baseline_band: Vec<Point>,
    pub baseline_mid: Vec<Point>,
    /// Value and pixel y of each horizontal grid line.
    pub y_ticks: Vec<(f64, f64)>,
    pub x_ticks: Vec<(f64, f64)>,
}

/// Ticks at 1, 2 or 5 times a power of ten covering `[min, max]`, about `target` of them.
pub fn nice_ticks(min: f64, max: f64, target: usize) -> Vec<f64> {
    if !(min.is_finite() && max.is_finite()) || max < min || target == 0 {
        return Vec::new();
    }
    let span = (max - min).max(f64::MIN_POSITIVE);
    let raw = span / target as f64;
    let mut mag = 1.0;
    while mag > raw {
        mag /= 10.0;
    }
    while mag * 10.0 <= raw {
        mag *= 10.0;
    }
    let step = [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * mag)
        .find(|&s| s >= raw)
        .unwrap_or(10.0 * mag);
    let first = (min / step).floor() as i64;
    let last = (max / step).ceil() as i64;
    (first..=last).map(|k| k as f64 * step).collect()
}

/// Lays both series out in a `width` by `height` box, y down. The y range covers both bands;
/// a flat range is widened so the lines stay inside the box. Empty input gives `None`.
pub fn layout(branch: &[Band], baseline: &[Band], width: f64, height: f64) -> Option<Chart> {
    let all = || branch.iter().chain(baseline);
    let (mut t0, mut t1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY);
    for b in all() {
        t0 = t0.min(b.tick);
        t1 = t1.max(b.tick);
        v0 = v0.min(b.lo.min(b.mid).min(b.hi));
        v1 = v1.max(b.lo.max(b.mid).max(b.hi));
    }
    if !(t0.is_finite() && v0.is_finite()) {
        return None;
    }
    if v1 <= v0 {
        v0 -= 0.5;
        v1 += 0.5;
    }
    let x_ticks = nice_ticks(t0, t1, 6);
    let y_ticks = nice_ticks(v0, v1, 5);
    // Round the value range out to the grid so the top and bottom lines are drawn.
    let ylo = y_ticks.first().copied().unwrap_or(v0).min(v0);
    let yhi = y_ticks.last().copied().unwrap_or(v1).max(v1);
    let tspan = if t1 > t0 { t1 - t0 } else { 1.0 };
    let px = |t: f64| (t - t0) / tspan * width;
    let py = |v: f64| height - (v - ylo) / (yhi - ylo) * height;
    let side = |s: &[Band]| {
        let mut poly: Vec<Point> = s.iter().map(|b| [px(b.tick), py(b.hi)]).collect();
        poly.extend(s.iter().rev().map(|b| [px(b.tick), py(b.lo)]));
        let mid = s.iter().map(|b| [px(b.tick), py(b.mid)]).collect();
        (poly, mid)
    };
    let (branch_band, branch_mid) = side(branch);
    let (baseline_band, baseline_mid) = side(baseline);
    Some(Chart {
        branch_band,
        branch_mid,
        baseline_band,
        baseline_mid,
        y_ticks: y_ticks.iter().map(|&v| (v, py(v))).collect(),
        x_ticks: x_ticks
            .iter()
            .filter(|&&t| t >= t0 && t <= t1)
            .map(|&t| (t, px(t)))
            .collect(),
    })
}

/// The size of a figure's plot in its own units; the UI scales it to the panel.
pub const WIDTH: f64 = 300.0;
pub const HEIGHT: f64 = 110.0;

/// One chart as the UI draws it (ADR 0137: the title states the finding, the subtitle gives
/// units, the source names branch and member count; series are labelled directly). Paths are
/// SVG path data in `WIDTH` by `HEIGHT` units; label heights are fractions of `HEIGHT`.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub title: String,
    pub subtitle: String,
    pub source: String,
    /// The emphasised series (the branch, or the paired difference).
    pub band_a: String,
    pub mid_a: String,
    pub label_a: String,
    pub label_a_y: f64,
    /// The reference series (the baseline, or zero).
    pub band_b: String,
    pub mid_b: String,
    pub label_b: String,
    pub label_b_y: f64,
    pub grid: String,
    /// Value label and height of each grid line.
    pub y_labels: Vec<(String, f64)>,
    pub start: String,
    pub end: String,
}

/// SVG path data through `points`, closed when `close`.
pub fn path(points: &[Point], close: bool) -> String {
    let mut out = String::new();
    for (i, [x, y]) in points.iter().enumerate() {
        let op = if i == 0 { 'M' } else { 'L' };
        out.push_str(&format!("{op} {x:.2} {y:.2} "));
    }
    if close && !points.is_empty() {
        out.push('Z');
    }
    out.trim_end().to_owned()
}

/// The names, units and dates a pair of figures needs.
pub struct Words<'a> {
    pub place: &'a str,
    pub series: &'a str,
    pub unit: &'a str,
    pub branch: &'a str,
    pub baseline: &'a str,
    pub members: usize,
    pub date: &'a dyn Fn(u32) -> String,
    pub number: &'a dyn Fn(f64) -> String,
}

fn figure(
    chart: &Chart,
    words: (&str, &str, &str),
    labels: (String, String),
    number: &dyn Fn(f64) -> String,
    span: (String, String),
) -> Figure {
    let y = |p: &[Point]| p.last().map_or(0.5, |p| p[1] / HEIGHT);
    let mut lines = String::new();
    for &(_, py) in &chart.y_ticks {
        lines.push_str(&format!("M 0 {py:.2} L {WIDTH} {py:.2} "));
    }
    Figure {
        title: words.0.to_owned(),
        subtitle: words.1.to_owned(),
        source: words.2.to_owned(),
        band_a: path(&chart.branch_band, true),
        mid_a: path(&chart.branch_mid, false),
        label_a: labels.0,
        label_a_y: y(&chart.branch_mid),
        band_b: path(&chart.baseline_band, true),
        mid_b: path(&chart.baseline_mid, false),
        label_b: labels.1,
        label_b_y: y(&chart.baseline_mid),
        grid: lines.trim_end().to_owned(),
        y_labels: chart
            .y_ticks
            .iter()
            .map(|&(v, py)| (number(v), py / HEIGHT))
            .collect(),
        start: span.0,
        end: span.1,
    }
}

/// The fan chart of a branch and its baseline and, beside it, the paired difference against
/// zero. `None` when there is nothing to draw.
pub fn figures(
    branch: &[Band],
    baseline: &[Band],
    difference: &[Band],
    w: &Words,
) -> Option<[Figure; 2]> {
    let fan = layout(branch, baseline, WIDTH, HEIGHT)?;
    let zero: Vec<Band> = difference
        .iter()
        .map(|b| Band {
            tick: b.tick,
            lo: 0.0,
            mid: 0.0,
            hi: 0.0,
        })
        .collect();
    let paired = layout(difference, &zero, WIDTH, HEIGHT)?;
    let last = difference.last()?;
    let (t0, t1) = (branch.first()?.tick as u32, last.tick as u32);
    let span = || ((w.date)(t0), (w.date)(t1));
    let gap = (w.number)(last.mid.abs());
    let finding = if last.mid > 0.0 {
        format!(
            "{}: {} above {} by {gap} {}",
            w.place, w.branch, w.baseline, w.unit
        )
    } else if last.mid < 0.0 {
        format!(
            "{}: {} below {} by {gap} {}",
            w.place, w.branch, w.baseline, w.unit
        )
    } else {
        format!("{}: {} level with {}", w.place, w.branch, w.baseline)
    };
    let source = format!(
        "{} and {}, {} members each, to {}",
        w.branch,
        w.baseline,
        w.members,
        (w.date)(t1)
    );
    let clear = last.lo > 0.0 || last.hi < 0.0;
    Some([
        figure(
            &fan,
            (
                &finding,
                &format!(
                    "{}, {}; lines median, bands 5th to 95th percentile",
                    w.series, w.unit
                ),
                &source,
            ),
            (w.branch.to_owned(), w.baseline.to_owned()),
            w.number,
            span(),
        ),
        figure(
            &paired,
            (
                &format!(
                    "{} minus {}: {}",
                    w.branch,
                    w.baseline,
                    if clear {
                        "the band ends clear of zero"
                    } else {
                        "the band ends across zero"
                    }
                ),
                &format!(
                    "{}, {}; line mean, band 5th to 95th percentile of paired members",
                    w.series, w.unit
                ),
                &source,
            ),
            ("difference".to_owned(), "zero".to_owned()),
            w.number,
            span(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band(tick: f64, lo: f64, mid: f64, hi: f64) -> Band {
        Band { tick, lo, mid, hi }
    }

    #[test]
    fn figures_state_the_finding_and_draw_the_difference_against_zero() {
        let b = [band(0.0, 1.0, 1.0, 1.0), band(12.0, 2.0, 3.0, 4.0)];
        let a = [band(0.0, 1.0, 1.0, 1.0), band(12.0, 0.5, 1.0, 1.5)];
        let d = [band(0.0, 0.0, 0.0, 0.0), band(12.0, 1.0, 2.0, 3.0)];
        let date = |t: u32| format!("tick {t}");
        let number = |x: f64| format!("{x:.1}");
        let w = Words {
            place: "Alba",
            series: "Wage",
            unit: "per labour unit",
            branch: "tariff",
            baseline: "main",
            members: 4,
            date: &date,
            number: &number,
        };
        let [fan, paired] = figures(&b, &a, &d, &w).unwrap();
        assert_eq!(fan.title, "Alba: tariff above main by 2.0 per labour unit");
        assert_eq!(fan.source, "tariff and main, 4 members each, to tick 12");
        assert_eq!(
            (fan.start.as_str(), fan.end.as_str()),
            ("tick 0", "tick 12")
        );
        assert!(fan.band_a.starts_with("M 0.00 ") && fan.band_a.ends_with('Z'));
        assert!(fan.label_a_y < fan.label_b_y, "the branch ends higher");
        assert_eq!(
            paired.title,
            "tariff minus main: the band ends clear of zero"
        );
        assert!(paired.y_labels.iter().any(|(v, _)| v == "0.0"));
        assert_eq!(path(&[], true), "");
        assert!(figures(&[], &[], &[], &w).is_none());
    }

    #[test]
    fn ticks_are_one_two_five_steps_covering_the_range() {
        assert_eq!(nice_ticks(0.0, 10.0, 5), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(
            nice_ticks(3.0, 97.0, 5),
            [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]
        );
        let t = nice_ticks(0.012, 0.047, 4);
        assert!(t[0] <= 0.012 && *t.last().unwrap() >= 0.047);
        assert!(nice_ticks(f64::NAN, 1.0, 5).is_empty());
    }

    #[test]
    fn higher_values_sit_higher_on_screen_and_bands_close() {
        let b = [band(0.0, 1.0, 2.0, 3.0), band(10.0, 2.0, 4.0, 6.0)];
        let base = [band(0.0, 1.0, 1.5, 2.0), band(10.0, 1.0, 1.5, 2.0)];
        let c = layout(&b, &base, 100.0, 50.0).unwrap();
        assert_eq!(c.branch_band.len(), 4);
        assert!(c.branch_mid[1][1] < c.baseline_mid[1][1]);
        assert_eq!(c.branch_mid[0][0], 0.0);
        assert_eq!(c.branch_mid[1][0], 100.0);
        // The upper edge is above the lower edge at every tick.
        assert!(c.branch_band[0][1] < c.branch_band[3][1]);
        assert!(c.branch_band[1][1] < c.branch_band[2][1]);
        for p in c.branch_band.iter().chain(&c.baseline_band) {
            assert!(
                (0.0..=50.0).contains(&p[1]) && (0.0..=100.0).contains(&p[0]),
                "{p:?}"
            );
        }
    }

    #[test]
    fn a_flat_series_stays_inside_the_box_and_empty_input_is_none() {
        let flat = [band(0.0, 5.0, 5.0, 5.0), band(1.0, 5.0, 5.0, 5.0)];
        let c = layout(&flat, &flat, 10.0, 10.0).unwrap();
        assert!(c.branch_mid.iter().all(|p| (0.0..=10.0).contains(&p[1])));
        assert!(layout(&[], &[], 10.0, 10.0).is_none());
        let one = [band(3.0, 1.0, 2.0, 3.0)];
        assert!(layout(&one, &[], 10.0, 10.0).is_some());
    }
}
