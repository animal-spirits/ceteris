//! W4 why panel (ADR 0049, specs/p3/PLAN.md Branch W): the channel shares of an effect with
//! their intervals, run as a background job over the members, ranked and formatted for the
//! panel.

use std::cell::OnceCell;
use std::sync::Arc;

use ceteris_core::rng::Seed;
use ceteris_econ::EconInputs;
use ceteris_econ::EconParams;
use ceteris_econ::channels::Channel as Shut;
use ceteris_econ::ensemble::channel_shares;
use ceteris_run::effects::{BOOTSTRAP_LEVEL, BOOTSTRAP_REPS, bootstrap_mean, mean};
use ceteris_run::ensemble::register_priors;

use crate::econ::{Layout, View};
use crate::effects::{Pairing, member_error};
use crate::formats::percent;
use crate::modes::{Mode, series};
use crate::strings::tr;

/// The variable (a map mode), the province and the window (tick 0 to `ticks`) to explain.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub pairing: Pairing,
    pub mode: Mode,
    pub ticks: u32,
    /// Pack provinces, and the one explained.
    pub provinces: usize,
    pub province: usize,
}

pub struct Why {
    pub request: Request,
    pub title: String,
    pub unit: String,
    /// Mean over members of the branch's effect at `ticks`.
    pub total: f64,
    /// The direct part and each channel's, as shares of `total`; empty when `total` is zero.
    pub channels: Vec<Channel>,
}

fn name(c: Shut) -> String {
    let id = match c {
        Shut::Prices => "why-prices",
        Shut::Wages => "why-wages",
        Shut::TradeShares => "why-trade-shares",
    };
    tr(id, &[])
}

/// Splits the effect of the request's branch over the channels for each member (C4 under CRN,
/// ADR 0049), then gives each part's mean share of the mean effect with its bootstrap
/// interval over members.
pub fn run(inputs: &Arc<EconInputs>, r: &Request) -> Result<Why, String> {
    let base = (EconParams::default(), inputs.trade_params());
    let p = &r.pairing;
    let (baseline_log, branch_log) = p.logs(inputs)?;
    let title = OnceCell::new();
    let value = |w: &ceteris_econ::EconWorld| {
        let view = View::of(w, r.ticks, &Arc::new(Layout::new(w)));
        let s = series(r.mode, r.provinces, &view);
        let v = s.as_ref().map_or(f64::NAN, |s| s.values[r.province]);
        if let Some(s) = s {
            title.get_or_init(|| (s.title, s.unit));
        }
        vec![v]
    };
    let members = p
        .seeds
        .iter()
        .map(|&k| {
            channel_shares(
                inputs,
                &base,
                &register_priors(),
                (&baseline_log, &branch_log),
                k,
                r.ticks,
                value,
            )
            .map(|mut m| m.remove(0))
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(member_error)?;
    let (title, unit) = title
        .into_inner()
        .ok_or_else(|| tr("effects-no-values", &[]))?;
    let totals: Vec<f64> = members.iter().map(|m| m.total).collect();
    if !totals.iter().all(|t| t.is_finite()) {
        return Err(tr("why-no-value", &[("title", &title)]));
    }
    let total = mean(&totals);
    let mut parts: Vec<(String, Vec<f64>)> = vec![(
        tr("why-direct", &[]),
        members.iter().map(|m| m.direct).collect(),
    )];
    for (i, (c, _)) in members[0].shares.iter().enumerate() {
        parts.push((name(*c), members.iter().map(|m| m.shares[i].1).collect()));
    }
    let channels = if total == 0.0 {
        Vec::new()
    } else {
        parts
            .into_iter()
            .map(|(name, xs)| {
                let i = bootstrap_mean(&xs, Seed(1), BOOTSTRAP_REPS, BOOTSTRAP_LEVEL);
                let (a, b) = (i.lo / total, i.hi / total);
                Channel {
                    name,
                    share: i.mean / total,
                    lo: a.min(b),
                    hi: a.max(b),
                }
            })
            .collect()
    };
    Ok(Why {
        request: r.clone(),
        title,
        unit,
        total,
        channels,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub name: String,
    /// Share of the total effect; negative when the channel works against it.
    pub share: f64,
    pub lo: f64,
    pub hi: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub name: String,
    pub text: String,
    /// Bar length as a fraction of the largest absolute share, signed.
    pub bar: f64,
    /// The interval spans zero, so the sign of the share is not established.
    pub uncertain: bool,
}

/// Channels ranked by absolute share (ties by name), non-finite rows dropped. The text reads
/// "name 35% (28% to 41%)"; `uncertain` flags intervals that cross zero.
pub fn lines(channels: &[Channel]) -> Vec<Line> {
    let mut rows: Vec<&Channel> = channels
        .iter()
        .filter(|c| c.share.is_finite() && c.lo.is_finite() && c.hi.is_finite())
        .collect();
    rows.sort_by(|a, b| {
        b.share
            .abs()
            .total_cmp(&a.share.abs())
            .then_with(|| a.name.cmp(&b.name))
    });
    let top = rows.first().map_or(0.0, |c| c.share.abs());
    rows.iter()
        .map(|c| Line {
            name: c.name.clone(),
            text: tr(
                "why-line",
                &[
                    ("channel", &c.name),
                    ("share", &percent(c.share)),
                    ("low", &percent(c.lo)),
                    ("high", &percent(c.hi)),
                ],
            ),
            bar: if top > 0.0 { c.share / top } else { 0.0 },
            uncertain: c.lo <= 0.0 && c.hi >= 0.0,
        })
        .collect()
}

/// What the shares leave unexplained: one minus their sum (interaction or residual).
pub fn unexplained(channels: &[Channel]) -> f64 {
    1.0 - channels
        .iter()
        .filter(|c| c.share.is_finite())
        .map(|c| c.share)
        .sum::<f64>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(name: &str, share: f64, lo: f64, hi: f64) -> Channel {
        Channel {
            name: name.into(),
            share,
            lo,
            hi,
        }
    }

    #[test]
    fn ranked_by_absolute_share_with_signed_bars() {
        let l = lines(&[
            ch("price", 0.2, 0.1, 0.3),
            ch("wage", -0.5, -0.6, -0.4),
            ch("trade", 0.25, 0.2, 0.3),
        ]);
        let names: Vec<_> = l.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["wage", "trade", "price"]);
        assert_eq!(l[0].bar, -1.0);
        assert_eq!(l[1].bar, 0.5);
        assert_eq!(l[0].text, "wage -50% (-60% to -40%)");
    }

    #[test]
    fn intervals_crossing_zero_are_flagged_and_bad_rows_dropped() {
        let l = lines(&[
            ch("a", 0.1, -0.05, 0.2),
            ch("b", f64::NAN, 0.0, 0.0),
            ch("c", 0.1, 0.0, 0.2),
        ]);
        assert_eq!(l.len(), 2);
        assert!(l.iter().all(|x| x.uncertain));
        assert_eq!(l[0].name, "a");
        assert!(lines(&[]).is_empty());
    }

    #[test]
    fn unexplained_is_one_minus_the_sum() {
        let u = unexplained(&[ch("a", 0.6, 0.5, 0.7), ch("b", 0.3, 0.2, 0.4)]);
        assert!((u - 0.1).abs() < 1e-12);
        assert_eq!(unexplained(&[]), 1.0);
    }
}
