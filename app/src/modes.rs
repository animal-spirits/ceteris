//! Map modes (DESIGN 20.1): one RGBA colour per feature, uploaded to the feature colour texture
//! (ADR 0010), plus a legend. Ports `app/src/modes.ts`.

use crate::econ::View;
use crate::strings::tr;
use crate::web::{Provinces, RESOURCE_GROUPS, TERRAIN};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Political,
    Terrain,
    /// One group (an index into `RESOURCE_GROUPS`), or all with `None`.
    Resources(Option<usize>),
    /// Freight cost from the selected origin.
    Cost,
    /// P2 (econ SPEC, App), by good where they take one.
    Price(usize),
    Output(usize),
    NetExports(usize),
    Wage,
    Unemployment,
}

impl Mode {
    /// Modes that change every tick, so the map interpolates between views.
    pub fn moves(self) -> bool {
        matches!(
            self,
            Self::Price(_)
                | Self::Output(_)
                | Self::NetExports(_)
                | Self::Wage
                | Self::Unemployment
        )
    }
}

pub const NO_DATA: [u8; 3] = [0x9a, 0x9a, 0x96];
/// Neighbour-separating slots.
pub const COUNTRY: [[u8; 3]; 8] = [
    [0x2a, 0x78, 0xd6],
    [0xeb, 0x68, 0x34],
    [0x1b, 0xaf, 0x7a],
    [0xed, 0xa1, 0x00],
    [0xe8, 0x7b, 0xa4],
    [0x00, 0x83, 0x00],
    [0x62, 0x50, 0xd6],
    [0xe3, 0x49, 0x48],
];
pub const TERRAIN_RAMP: [[u8; 3]; 4] = [
    [0xe3, 0xd3, 0xb0],
    [0xc6, 0xa5, 0x71],
    [0x9a, 0x73, 0x42],
    [0x5e, 0x44, 0x24],
];
/// Net imports (blue) to net exports (brown), three magnitude classes a side.
pub const DIVERGING: [[u8; 3]; 6] = [
    [0x2c, 0x5f, 0x8a],
    [0x5b, 0x8d, 0xb8],
    [0xa9, 0xc8, 0xdf],
    [0xec, 0xc4, 0x93],
    [0xc9, 0x7a, 0x3a],
    [0x7f, 0x42, 0x14],
];
pub const SEQUENTIAL: [[u8; 3]; 7] = [
    [0xfd, 0xe0, 0xc5],
    [0xf9, 0xb9, 0x8a],
    [0xf2, 0x8f, 0x53],
    [0xe0, 0x66, 0x2b],
    [0xb8, 0x4a, 0x1b],
    [0x8a, 0x35, 0x12],
    [0x5c, 0x23, 0x0b],
];

pub struct LegendItem {
    pub colour: [u8; 3],
    pub label: String,
}

pub struct Painted {
    pub title: String,
    pub fill: Vec<[u8; 4]>,
    pub legend: Vec<LegendItem>,
    pub note: String,
}

pub(crate) fn rgba([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 255]
}

/// Class breaks at quantiles of the positive finite values, so each colour covers a similar
/// share of provinces. Ties (common with small counts) would leave classes empty, so they merge.
pub(crate) fn quantile_breaks(values: &[f64], classes: usize) -> Vec<f64> {
    let mut v: Vec<f64> = values
        .iter()
        .copied()
        .filter(|x| x.is_finite() && *x > 0.0)
        .collect();
    if v.is_empty() {
        return Vec::new();
    }
    v.sort_by(f64::total_cmp);
    let mut breaks: Vec<f64> = (1..classes)
        .map(|k| v[(k * v.len() / classes).min(v.len() - 1)])
        .filter(|&b| b > v[0])
        .collect();
    breaks.dedup();
    breaks
}

pub(crate) fn classify(x: f64, breaks: &[f64]) -> usize {
    breaks.iter().take_while(|&&b| x >= b).count()
}

/// Whole numbers with thousands separators from 100 up, three significant digits below.
pub fn fmt(x: f64) -> String {
    if x.abs() >= 100.0 || x.fract() == 0.0 {
        let digits = format!("{}", x.abs().round() as u64);
        let mut out = String::new();
        for (k, ch) in digits.chars().enumerate() {
            if k > 0 && (digits.len() - k) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        if x < 0.0 { format!("-{out}") } else { out }
    } else {
        let decimals = (2 - libm::log10(x.abs()).floor() as i32).max(0) as usize;
        format!("{x:.decimals$}")
    }
}

/// A count of mineral sites, singular for exactly one.
fn sites(range: &str, one: bool) -> String {
    tr(
        "legend-sites",
        &[("range", range), ("one", if one { "yes" } else { "no" })],
    )
}

/// A legend label from a class range ("4 to 6", "13+") and whether the range is exactly one.
type Label<'a> = &'a dyn Fn(&str, bool) -> String;

/// A label of `range` followed by `unit`, the unit's text in the current locale.
fn with_unit(unit: &str) -> impl Fn(&str, bool) -> String + '_ {
    move |range, _| tr("legend-range", &[("range", range), ("unit", unit)])
}

/// Classes are [lower, next lower); counts label their integer ranges, e.g. "4 to 6".
fn sequential(values: &[f64], label: Label, zero: Option<&str>) -> (Vec<[u8; 4]>, Vec<LegendItem>) {
    let breaks = quantile_breaks(values, SEQUENTIAL.len());
    let counts = values.iter().all(|x| x.fract() == 0.0);
    let fill = values
        .iter()
        .map(|&x| {
            if !x.is_finite() || (x <= 0.0 && zero.is_some()) {
                rgba(NO_DATA)
            } else {
                rgba(SEQUENTIAL[classify(x, &breaks)])
            }
        })
        .collect();
    let lowest = if zero.is_some() {
        values
            .iter()
            .copied()
            .filter(|&x| x > 0.0)
            .fold(f64::INFINITY, f64::min)
    } else {
        0.0
    };
    let mut legend: Vec<LegendItem> = zero
        .map(|label| LegendItem {
            colour: NO_DATA,
            label: label.to_owned(),
        })
        .into_iter()
        .collect();
    if lowest.is_finite() {
        legend.extend(
            std::iter::once(lowest)
                .chain(breaks.iter().copied())
                .enumerate()
                .map(|(k, lo)| {
                    let hi = breaks.get(k).map(|&b| if counts { b - 1.0 } else { b });
                    let range = match hi {
                        None => tr("range-plus", &[("low", &fmt(lo))]),
                        Some(hi) if hi == lo => fmt(lo),
                        Some(hi) => tr("range-to", &[("low", &fmt(lo)), ("high", &fmt(hi))]),
                    };
                    LegendItem {
                        colour: SEQUENTIAL[k],
                        label: label(&range, counts && hi == Some(1.0) && lo == 1.0),
                    }
                }),
        );
    }
    (fill, legend)
}

/// Signed values in three magnitude classes a side, split at the terciles of |x|.
fn diverging(
    values: &[f64],
    unit: &str,
    negative: &str,
    positive: &str,
) -> (Vec<[u8; 4]>, Vec<LegendItem>) {
    let mut mag: Vec<f64> = values
        .iter()
        .filter(|x| x.is_finite() && **x != 0.0)
        .map(|x| x.abs())
        .collect();
    mag.sort_by(f64::total_cmp);
    let at = |k: usize| mag.get(k * mag.len() / 3).copied();
    let (Some(t1), Some(t2)) = (at(1), at(2)) else {
        return (vec![rgba(NO_DATA); values.len()], Vec::new());
    };
    let class = |x: f64| {
        let k = usize::from(x.abs() >= t1) + usize::from(x.abs() >= t2);
        if x < 0.0 { 2 - k } else { 3 + k }
    };
    let fill = values
        .iter()
        .map(|&x| {
            if x.is_finite() {
                rgba(DIVERGING[class(x)])
            } else {
                rgba(NO_DATA)
            }
        })
        .collect();
    let range = |side: &str, lo: f64, hi: Option<f64>| {
        let range = match hi {
            Some(hi) => tr("range-to", &[("low", &fmt(lo)), ("high", &fmt(hi))]),
            None => tr("range-plus", &[("low", &fmt(lo))]),
        };
        tr(
            "legend-side",
            &[("side", side), ("range", &range), ("unit", unit)],
        )
    };
    let under = |side: &str| {
        tr(
            "legend-under",
            &[("side", side), ("value", &fmt(t1)), ("unit", unit)],
        )
    };
    let legend = [
        (0, range(negative, t2, None)),
        (1, range(negative, t1, Some(t2))),
        (2, under(negative)),
        (3, under(positive)),
        (4, range(positive, t1, Some(t2))),
        (5, range(positive, t2, None)),
    ]
    .into_iter()
    .map(|(k, label)| LegendItem {
        colour: DIVERGING[k],
        label,
    })
    .collect();
    (fill, legend)
}

pub fn political(p: &Provinces) -> Vec<[u8; 4]> {
    p.country
        .iter()
        .map(|&c| rgba(COUNTRY[p.countries.colour[c as usize] as usize % COUNTRY.len()]))
        .collect()
}

/// `cost`: USD per tonne from the origin to each province, once an origin is chosen; `econ`:
/// the presented tick's view, once the economy runs.
pub fn paint(mode: Mode, p: &Provinces, cost: Option<&[f64]>, econ: Option<&View>) -> Painted {
    let n = p.len();
    if mode.moves() {
        return match econ {
            Some(v) => economy(mode, n, v),
            None => Painted {
                title: tr("mode-loading", &[]),
                fill: vec![rgba(NO_DATA); n],
                legend: Vec::new(),
                note: String::new(),
            },
        };
    }
    match mode {
        Mode::Political => Painted {
            title: tr("mode-political", &[]),
            fill: political(p),
            legend: Vec::new(),
            note: tr("mode-political-note", &[]),
        },
        Mode::Terrain => Painted {
            title: tr("mode-terrain", &[]),
            fill: p
                .terrain
                .iter()
                .map(|&t| rgba(TERRAIN_RAMP[t as usize]))
                .collect(),
            legend: TERRAIN
                .iter()
                .zip(TERRAIN_RAMP)
                .map(|(label, colour)| LegendItem {
                    colour,
                    label: (*label).into(),
                })
                .collect(),
            note: tr("mode-terrain-note", &[]),
        },
        Mode::Resources(group) => {
            let values: Vec<f64> = (0..n).map(|i| f64::from(p.sites(group, i))).collect();
            let none = tr("mode-resources-none", &[]);
            let (fill, legend) = sequential(&values, &sites, Some(&none));
            let all = tr("mode-resources-all", &[]);
            Painted {
                title: tr(
                    "mode-resources",
                    &[("group", group.map_or(all.as_str(), |g| RESOURCE_GROUPS[g]))],
                ),
                fill,
                legend,
                note: tr("mode-resources-note", &[]),
            }
        }
        Mode::Cost => match cost {
            None => Painted {
                title: tr("mode-cost", &[]),
                fill: vec![rgba(NO_DATA); n],
                legend: Vec::new(),
                note: tr("mode-cost-origin", &[]),
            },
            Some(cost) => {
                let (fill, legend) = sequential(cost, &with_unit(&tr("unit-usd-t", &[])), None);
                Painted {
                    title: tr("mode-cost-from", &[]),
                    fill,
                    legend,
                    note: tr("mode-cost-note", &[]),
                }
            }
        },
        _ => unreachable!("moving modes return above"),
    }
}

/// What a moving mode maps: its title, unit and one value per pack province (NaN for none).
/// `None` for a mode that does not move and for net exports of a local good.
pub struct Series {
    pub title: String,
    /// The unit's text in the current locale.
    pub unit: String,
    pub values: Vec<f64>,
}

pub fn series(mode: Mode, n: usize, v: &View) -> Option<Series> {
    let goods = &v.layout.goods;
    let name = |g: usize| goods.name[g].to_lowercase();
    let good = |id: &str, g: usize| tr(id, &[("good", &name(g))]);
    let (title, unit, values) = match mode {
        Mode::Price(g) => (good("mode-price", g), "unit-world-index", v.price_of(n, g)),
        Mode::Output(g) => (good("mode-output", g), "unit-per-month", v.output_of(n, g)),
        Mode::NetExports(g) if goods.is_traded(g) => (
            good("mode-net-exports", g),
            "unit-per-month",
            v.net_out_of(n, g),
        ),
        Mode::Wage => (tr("mode-wage", &[]), "unit-per-labour-unit", v.wages(n)),
        Mode::Unemployment => (
            tr("mode-unemployment", &[]),
            "unit-percent",
            v.unemployment(n).iter().map(|u| 100.0 * u).collect(),
        ),
        _ => return None,
    };
    Some(Series {
        title,
        unit: tr(unit, &[]),
        values,
    })
}

fn economy(mode: Mode, n: usize, v: &View) -> Painted {
    let at = tr("mode-at-tick", &[("tick", &v.tick.to_string())]);
    let Some(s) = series(mode, n, v) else {
        let Mode::NetExports(g) = mode else {
            unreachable!("every other moving mode has a series")
        };
        return Painted {
            title: tr(
                "mode-net-exports",
                &[("good", &v.layout.goods.name[g].to_lowercase())],
            ),
            fill: vec![rgba(NO_DATA); n],
            legend: Vec::new(),
            note: tr("mode-net-exports-local", &[]),
        };
    };
    let (fill, legend) = match mode {
        Mode::NetExports(_) => diverging(
            &s.values,
            &s.unit,
            &tr("legend-in", &[]),
            &tr("legend-out", &[]),
        ),
        _ => sequential(&s.values, &with_unit(&s.unit), None),
    };
    let note = match mode {
        Mode::Price(_) => "mode-price-note",
        Mode::Output(_) => "mode-output-note",
        Mode::NetExports(_) => "mode-net-exports-note",
        Mode::Wage => "mode-wage-note",
        _ => "mode-unemployment-note",
    };
    let note = tr(note, &[("at", &at)]);
    Painted {
        title: s.title,
        fill,
        legend,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ramps;

    #[test]
    fn ramps_pass_the_0221_check() {
        for (name, ramp) in [
            ("sequential", &SEQUENTIAL[..]),
            ("terrain", &TERRAIN_RAMP[..]),
        ] {
            let problems = ramps::check(ramp, true);
            assert!(problems.is_empty(), "{name}: {problems:?}");
        }
    }

    #[test]
    fn quantile_classes_and_count_labels() {
        let values: Vec<f64> = (0..=14).map(f64::from).collect();
        let (fill, legend) = sequential(&values, &sites, Some("none"));
        assert_eq!(fill[0], rgba(NO_DATA));
        assert_eq!(fill[1], rgba(SEQUENTIAL[0]));
        assert_eq!(fill[14], rgba(SEQUENTIAL[6]));
        assert_eq!(legend[0].label, "none");
        assert_eq!(legend[1].label, "1 to 2 sites");
        assert_eq!(legend.last().map(|l| l.label.as_str()), Some("13+ sites"));
        let (_, singles) = sequential(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], &sites, Some("none"));
        assert_eq!(singles[1].label, "1 site");
    }

    #[test]
    fn all_zero_values_leave_only_the_zero_class() {
        let (fill, legend) = sequential(&[0.0, 0.0], &sites, Some("none"));
        assert_eq!(fill, vec![rgba(NO_DATA); 2]);
        assert_eq!(legend.len(), 1);
    }

    #[test]
    fn diverging_classes_split_by_sign_and_magnitude() {
        let values = [-9.0, -5.0, -1.0, 1.0, 5.0, 9.0, f64::NAN];
        let (fill, legend) = diverging(&values, "u", "in", "out");
        let want: Vec<[u8; 4]> = DIVERGING.iter().map(|&c| rgba(c)).collect();
        assert_eq!(&fill[..6], &want[..]);
        assert_eq!(fill[6], rgba(NO_DATA));
        assert_eq!(legend.len(), 6);
    }

    #[test]
    fn number_format() {
        assert_eq!(fmt(1234567.4), "1,234,567");
        assert_eq!(fmt(150.6), "151");
        assert_eq!(fmt(12.34), "12.3");
        assert_eq!(fmt(0.0345), "0.0345");
        assert_eq!(fmt(7.0), "7");
    }
}
