//! Applies the edit log (Section 14.2) to an [`EconWorld`] at a tick boundary.
//!
//! Targets at P2: scalar economic and trade parameters, border icebergs per good, household
//! within-category weights per country and good, tariffs, non-tariff barriers, wages per
//! province, merchant stocks per traded market, currency-union entries (RFC 0472), export taxes,
//! money-stock scales and government purchases (RFC 0553), tax rates, spending shares and monthly
//! transfers (RFC 0575), bank capital buffers (RFC 0610), admission caps and the ease of moving (RFC 0725), the frictionless switch, the S09 and
//! S11 alternatives, fixed prices and the section switches ([`crate::sections`]). Event injection, decision override and replay entries have no targets
//! until later phases and are rejected by name.

use std::fmt;

use ceteris_run::{Edit, EditKind, EditOp, Query, QueryError};

use ceteris_trade::{Rationing, TradeParams, Wedges};

use crate::inputs::EconInputs;
use crate::params::{EconParams, Technology};
use crate::world::{BlockError, EconWorld};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    NoTarget(EditKind),
    UnknownTarget(String),
    OutOfRange(String),
    SwitchAfterStart {
        tick: u32,
    },
    WrongTick {
        edit: u32,
        tick: u32,
    },
    Query(QueryError),
    QueryNeedsState,
    /// `op = mul` is accepted for parameters and non-tariff barriers only (RFC 0358).
    MulNotSupported(String),
    /// `op = set` on a target that is only multiplied.
    OnlyMul(String),
    /// Two countries between which nobody moves in the run, so that no cost can be changed.
    NoMoves(String),
    /// A section whose calibration is computed under it (RFC 0419 D7) on inputs calibrated
    /// without it.
    NotCalibratedUnder(String),
    /// A section built from a pack table the inputs do not have (RFC 0373, ADR 0418).
    NoTable {
        /// The edit's target.
        target: String,
        /// The missing table's name.
        table: String,
    },
    /// A section switched on before the section it needs (ADR 0527).
    NeedsSection {
        /// The edit's target.
        target: String,
        /// The target of the section it needs.
        needs: String,
    },
    /// `section.fx` with a currency whose countries have no value added, which has no Y_c.
    NoOutput {
        /// The edit's target.
        target: String,
        /// The currency's ISO 4217 code.
        currency: String,
    },
    /// `section.capital` on a world whose goods have no `Construction` good to build structures
    /// from, or whose countries have no investment demand to order capital with (ADR 0204).
    NoInvestment {
        /// The edit's target.
        target: String,
        /// What is missing.
        missing: String,
    },
    /// `section.fiscal` on tables that no tax rate can meet on the run's own bases (ADR 0884).
    NoStart {
        /// The edit's target.
        target: String,
        /// Where and why.
        detail: String,
    },
    /// A section switched on after `section.fiscal`, whose tax rates are set on the bases of the
    /// sections already on (ADR 0976).
    AfterFiscal(String),
    /// A rate shock on a country whose bank follows another's rate, which would move nothing.
    FollowsRate(String),
    /// Two settings that cannot run together, the edit's and one already on (ADR 0911: fixed
    /// prices with the money anchor, frictionless settings or the rational-expectations
    /// storage switch, whichever comes first).
    Excludes {
        /// The edit's target.
        target: String,
        /// The setting already on.
        other: String,
    },
    /// A parameter edit or the frictionless switch under which a block has no stable gain
    /// scale (RFC 0448): the edit is not applied.
    Limits {
        /// The edit's target.
        target: String,
        /// The block that failed.
        error: BlockError,
    },
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoTarget(k) => write!(f, "edit: `{k:?}` edits have no targets yet"),
            Self::UnknownTarget(t) => write!(f, "edit: unknown target `{t}`"),
            Self::OutOfRange(t) => write!(f, "edit: target `{t}` is out of range"),
            Self::SwitchAfterStart { tick } => {
                write!(f, "edit: module switches are ex ante, got tick {tick}")
            }
            Self::WrongTick { edit, tick } => {
                write!(f, "edit: edit for tick {edit} applied at tick {tick}")
            }
            Self::Query(e) => e.fmt(f),
            Self::QueryNeedsState => write!(f, "edit: only state edits select by query"),
            Self::MulNotSupported(t) => write!(f, "edit: `{t}` does not take a multiply edit"),
            Self::OnlyMul(t) => write!(f, "edit: `{t}` takes a multiply edit only"),
            Self::NoMoves(t) => write!(f, "edit: `{t}`: nobody moves between the two"),
            Self::NotCalibratedUnder(t) => {
                write!(f, "edit: `{t}` needs inputs calibrated under it")
            }
            Self::NoTable { target, table } => {
                write!(f, "edit: `{target}` needs the pack table `{table}`")
            }
            Self::NeedsSection { target, needs } => {
                write!(f, "edit: `{target}` needs `{needs}` on first")
            }
            Self::NoStart { target, detail } => write!(f, "edit: `{target}`: {detail}"),
            Self::AfterFiscal(t) => {
                write!(f, "edit: switch `{t}` on before `section.fiscal`")
            }
            Self::FollowsRate(t) => {
                write!(f, "edit: `{t}`: that country's bank follows another's rate")
            }
            Self::NoOutput { target, currency } => {
                write!(
                    f,
                    "edit: `{target}`: currency {currency} has no value added"
                )
            }
            Self::NoInvestment { target, missing } => {
                write!(f, "edit: `{target}`: the world has no {missing}")
            }
            Self::Excludes { target, other } => {
                write!(f, "edit: `{target}` cannot run with `{other}` on")
            }
            Self::Limits { target, error } => write!(f, "edit: `{target}`: {error}"),
        }
    }
}

impl std::error::Error for EditError {}

/// Applies the edits due at `tick` in (source, sequence) order, sequence being the position
/// in `edits`; edits for other ticks are skipped. Returns the number applied.
pub fn apply_due(w: &mut EconWorld, edits: &[Edit], tick: u32) -> Result<usize, EditError> {
    let due = ceteris_run::due(edits, tick);
    let mut rest = &due[..];
    while let Some(e) = rest.first() {
        let run = rest.iter().take_while(|e| sets_tariff(e)).count();
        if run > 1 {
            tariffs_at_once(w, &rest[..run])?;
            rest = &rest[run..];
        } else {
            apply_edit(w, e)?;
            rest = &rest[1..];
        }
    }
    Ok(due.len())
}

/// [`apply_due`] as a workbench takes it (`ceteris_run::branch::ApplyDue`): the branches of the
/// app apply their edits as the CLI's runs do (RFC 0517).
pub fn workbench_apply(w: &mut EconWorld, log: &[Edit], tick: u32) -> Result<(), String> {
    apply_due(w, log, tick).map(drop).map_err(|e| e.to_string())
}

/// Whether [`apply_edit`] sends `e` to [`set_tariff`] or [`set_export_tax`].
fn sets_tariff(e: &Edit) -> bool {
    e.kind == EditKind::Policy
        && e.query.is_none()
        && e.op != EditOp::Mul
        && !e.target.starts_with("ntb.")
        && !e.target.starts_with("rate_shock.")
        && !e.target.starts_with("currency_union.")
        && !e.target.starts_with("one_off.")
        && !e.target.starts_with("final_demand.")
        && !e.target.starts_with("tax_rate.")
        && !e.target.starts_with("spending.")
        && !e.target.starts_with("transfer.")
        && !e.target.starts_with("energy_tax.")
        && !e.target.starts_with("capital_buffer.")
        && !e.target.starts_with("mortgage_limit.")
        && !e.target.starts_with("admission_cap.")
        && !e.target.starts_with("migration_ease.")
}

/// The tariff or export-tax edit `e` on `wedges`.
fn set_wedge_in(wedges: &mut Wedges, e: &Edit) -> Result<(), EditError> {
    if e.target.starts_with("export_tax.") {
        set_export_tax_in(wedges, &e.target, e.value)
    } else {
        set_tariff_in(wedges, &e.target, e.value)
    }
}

/// Consecutive tariff and export-tax edits with one kernel rebuild (ADR 0908). Each rebuild of
/// [`set_tariff`] keeps the lagged crossings and takes its target from the wedges alone, so the
/// world ends as if they were applied one by one, also when one fails partway.
fn tariffs_at_once(w: &mut EconWorld, edits: &[&Edit]) -> Result<(), EditError> {
    let mut wedges = w.inputs().wedges.clone();
    let mut applied = 0;
    let mut failed = Ok(());
    for e in edits {
        failed = set_wedge_in(&mut wedges, e);
        if failed.is_err() {
            break;
        }
        applied += 1;
    }
    if applied > 0 {
        w.set_wedges(wedges);
    }
    failed
}

/// Applies one edit at its own tick boundary.
pub fn apply_edit(w: &mut EconWorld, e: &Edit) -> Result<(), EditError> {
    let target = e.target.as_str();
    let takes_mul = match e.kind {
        EditKind::Param => true,
        EditKind::Policy => {
            (["ntb.", "energy_tax.", "migration_ease."].iter()).any(|t| target.starts_with(t))
        }
        _ => false,
    };
    if e.op == EditOp::Mul && (e.query.is_some() || !takes_mul) {
        return Err(EditError::MulNotSupported(e.target.clone()));
    }
    if let Some(query) = &e.query {
        return match e.kind {
            // a money-stock scale names its country, never a query (ADR 0909)
            EditKind::State if target.starts_with("money_scale.") => {
                Err(EditError::QueryNeedsState)
            }
            EditKind::State => set_by_query(w, query, target, e.value),
            _ => Err(EditError::QueryNeedsState),
        };
    }
    match e.kind {
        EditKind::Param if target.starts_with("econ.alpha.") => set_alpha(w, target, e.op, e.value),
        EditKind::Param if target.starts_with("econ.consume.") => {
            set_consume(w, target, e.op, e.value)
        }
        EditKind::Param if target.starts_with("migration.") => {
            set_admission_param(w, target, e.op, e.value)
        }
        EditKind::Param => set_param(w, target, e.op, e.value),
        EditKind::Policy if target.starts_with("ntb.") => set_ntb(w, target, e.op, e.value),
        EditKind::Policy if target.starts_with("rate_shock.") => set_rate_shock(w, target, e.value),
        EditKind::Policy if target.starts_with("currency_union.") => {
            enter_union(w, target, e.value)
        }
        EditKind::Policy if target.starts_with("one_off.") => one_off(w, target, e.value),
        EditKind::Policy if target.starts_with("export_tax.") => set_export_tax(w, target, e.value),
        EditKind::Policy if target.starts_with("final_demand.") => {
            set_final_demand(w, target, e.value)
        }
        EditKind::Policy if target.starts_with("tax_rate.") => set_tax_rate(w, target, e.value),
        EditKind::Policy if target.starts_with("spending.") => set_spending(w, target, e.value),
        EditKind::Policy if target.starts_with("transfer.") => set_transfer(w, target, e.value),
        EditKind::Policy if target.starts_with("energy_tax.") => {
            set_energy_tax(w, target, e.op, e.value)
        }
        EditKind::Policy if target.starts_with("capital_buffer.") => {
            set_capital_buffer(w, target, e.value)
        }
        EditKind::Policy if target.starts_with("mortgage_limit.") => {
            set_mortgage_limit(w, target, e.value)
        }
        EditKind::Policy if target.starts_with("admission_cap.") => {
            set_admission_cap(w, target, e.value, e.tick)
        }
        EditKind::Policy if target.starts_with("migration_ease.") => {
            if e.op != EditOp::Mul {
                return Err(EditError::OnlyMul(target.into()));
            }
            ease_migration(w, target, e.value)
        }
        EditKind::Policy => set_tariff(w, target, e.value),
        EditKind::State if target.starts_with("inventory.") => set_inventory(w, target, e.value),
        EditKind::State if target.starts_with("money_scale.") => money_scale(w, target, e.value),
        EditKind::State => set_state(w, target, e.value),
        EditKind::Switch if e.tick > 0 => Err(EditError::SwitchAfterStart { tick: e.tick }),
        EditKind::Switch => match target {
            "frictionless" => {
                let mut p = w.params().clone();
                p.frictionless = e.value != 0.0;
                if p.frictionless && p.fixed_prices {
                    return Err(EditError::Excludes {
                        target: e.target.clone(),
                        other: "econ.fixed_prices".into(),
                    });
                }
                let sectors = w.segments.as_ref().is_some_and(|s| s.by_sector());
                if p.frictionless && sectors {
                    return Err(EditError::Excludes {
                        target: e.target.clone(),
                        other: "section.sector_switching".into(),
                    });
                }
                w.try_set_params(p).map_err(|error| EditError::Limits {
                    target: e.target.clone(),
                    error,
                })
            }
            "econ.technology" | "econ.rationing" => set_mode(w, target, e.value),
            "econ.fixed_prices" => set_fixed_prices(w, target, e.value),
            "econ.price_formation" => set_price_formation(w, target, e.value),
            t if t.starts_with("section.") => crate::sections::switch(w, t, e.value),
            _ => Err(EditError::UnknownTarget(e.target.clone())),
        },
        kind @ (EditKind::Event | EditKind::Override | EditKind::Replay) => {
            Err(EditError::NoTarget(kind))
        }
    }
}

/// A Section 17.2 alternative picked at tick 0 (ADR 0821): S09 `econ.technology` (0
/// putty-clay, 1 fixed Leontief) or S11 `econ.rationing` (0 priority, 1 proportional, 2 mixed),
/// the value being the variant's position in its 17.2 row.
fn set_mode(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let bad = || EditError::OutOfRange(target.to_string());
    let code = [0.0, 1.0, 2.0]
        .iter()
        .position(|&c| c == v)
        .ok_or_else(bad)?;
    let mut p = w.params().clone();
    match (target, code) {
        ("econ.technology", 0) => p.technology = Technology::PuttyClay,
        ("econ.technology", 1) => p.technology = Technology::FixedLeontief,
        ("econ.rationing", 0) => p.rationing = Rationing::Priority,
        ("econ.rationing", 1) => p.rationing = Rationing::Proportional,
        ("econ.rationing", 2) => p.rationing = Rationing::Mixed,
        _ => return Err(bad()),
    }
    w.try_set_params(p).map_err(|error| EditError::Limits {
        target: target.to_string(),
        error,
    })
}

/// `econ.fixed_prices` (ADR 0911), 0 or 1 at tick 0: no market reprices, no wage moves, pi^e
/// held at 0, and output demand-led ([`crate::systems::labour`]). Refused, before anything
/// changes, with the money anchor, frictionless settings or the rational-expectations storage
/// switch or clearing prices on, each of which moves prices or wages.
fn set_fixed_prices(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let on = match v {
        0.0 => false,
        1.0 => true,
        _ => return Err(EditError::OutOfRange(target.to_string())),
    };
    let other = if !on {
        None
    } else if w.trade().anchor.is_some() {
        Some("trade.anchor")
    } else if w.params().frictionless {
        Some("frictionless")
    } else if w.trade().re_storage.is_some() {
        Some("section.re_storage")
    } else if w.params().clearing_prices {
        Some("econ.price_formation")
    } else {
        None
    };
    if let Some(other) = other {
        return Err(EditError::Excludes {
            target: target.to_string(),
            other: other.into(),
        });
    }
    let mut p = w.params().clone();
    p.fixed_prices = on;
    w.try_set_params(p).map_err(|error| EditError::Limits {
        target: target.to_string(),
        error,
    })?;
    if on {
        w.hold_expected_inflation();
    }
    Ok(())
}

/// `econ.price_formation` (S01), 0 the stock-flow rule or 1 clearing prices ([`crate::clearing`]) at tick 0. Clearing prices are
/// refused with what sets prices or output another way: the money anchor, fixed prices, the rational-expectations storage switch
/// and the output target.
fn set_price_formation(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let on = match v {
        0.0 => false,
        1.0 => true,
        _ => return Err(EditError::OutOfRange(target.to_string())),
    };
    let taken = [
        (w.trade().anchor.is_some(), "trade.anchor"),
        (w.params().fixed_prices, "econ.fixed_prices"),
        (w.trade().re_storage.is_some(), "section.re_storage"),
        (w.forecasts.is_some(), "section.output_target"),
        (w.oil_market.is_some(), "section.oil_market"),
    ];
    if let Some((_, other)) = taken.iter().find(|(is, _)| on && *is) {
        return Err(EditError::Excludes {
            target: target.to_string(),
            other: (*other).into(),
        });
    }
    w.params.clearing_prices = on;
    Ok(())
}

/// The value an edit leaves: `v`, or the current value times `v`.
fn combine(op: EditOp, current: f64, v: f64) -> f64 {
    match op {
        EditOp::Set => v,
        EditOp::Mul => current * v,
    }
}

fn set_param(w: &mut EconWorld, target: &str, op: EditOp, v: f64) -> Result<(), EditError> {
    let mut p = w.params().clone();
    let mut t = w.trade().clone();
    set_param_in(&mut p, &mut t, target, op, v)?;
    w.try_set_all_params(p, t)
        .map_err(|error| EditError::Limits {
            target: target.to_owned(),
            error,
        })
}

fn set_param_in(
    p: &mut EconParams,
    t: &mut TradeParams,
    target: &str,
    op: EditOp,
    v: f64,
) -> Result<(), EditError> {
    let unknown = || EditError::UnknownTarget(target.to_string());
    match target.split_once('.').ok_or_else(unknown)? {
        ("econ", name) => {
            let slot = match name {
                "sigma_demand" => &mut p.sigma_demand,
                "sigma_fl" => &mut p.sigma_fl,
                "kappa_w" => &mut p.kappa_w,
                "delta_w" => &mut p.delta_w,
                "eta" => &mut p.eta,
                "write_off_months" => &mut p.write_off_months,
                "drift_half_life" => &mut p.drift_half_life,
                _ => return Err(unknown()),
            };
            *slot = in_domain(name, combine(op, *slot, v))
                .ok_or_else(|| EditError::OutOfRange(target.to_string()))?;
        }
        ("trade", name) if name.starts_with("border_nu.") => {
            let [g] = indices::<1>(name, "border_nu")?;
            let nu = t.border_nu.get_mut(g).ok_or_else(unknown)?;
            let new = combine(op, *nu, v);
            if !(new.is_finite() && new >= 0.0) {
                return Err(EditError::OutOfRange(target.to_string()));
            }
            *nu = new;
        }
        ("trade", "theta_scale") => {
            // it divides epsilon in the dark distance cost (RFC 0272), so 0 gives a NaN loss
            let new = combine(op, t.theta_scale, v);
            if !(new.is_finite() && new > 0.0) {
                return Err(EditError::OutOfRange(target.to_string()));
            }
            t.theta_scale = new;
        }
        ("trade", name) => {
            let slot = match name {
                "kappa1" => &mut t.kappa1,
                "kappa2" => &mut t.kappa2,
                "gain_share" => &mut t.gain_share,
                _ => return Err(unknown()),
            };
            *slot = in_domain(name, combine(op, *slot, v))
                .ok_or_else(|| EditError::OutOfRange(target.to_string()))?;
        }
        _ => return Err(unknown()),
    }
    Ok(())
}

fn in_domain(name: &str, v: f64) -> Option<f64> {
    crate::params::in_domain(name, v).then_some(v)
}

/// `econ.consume.<a1|lambda|g|wstar>`, P37 of the consumption rule (RFC 0480); refused unless
/// `section.consumption` is on, and out of range where the rule would be.
fn set_consume(w: &mut EconWorld, target: &str, op: EditOp, v: f64) -> Result<(), EditError> {
    let unknown = || EditError::UnknownTarget(target.to_string());
    let name = target.strip_prefix("econ.consume.").ok_or_else(unknown)?;
    let c = w
        .consumption
        .as_mut()
        .ok_or_else(|| EditError::NeedsSection {
            target: target.to_string(),
            needs: "section.consumption".into(),
        })?;
    let mut rule = c.rule;
    let slot = match name {
        "a1" => &mut rule.a1,
        "lambda" => &mut rule.lambda,
        "g" => &mut rule.g,
        "wstar" => &mut rule.wstar,
        _ => return Err(unknown()),
    };
    *slot = combine(op, *slot, v);
    if !rule.is_valid() {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    c.rule = rule;
    Ok(())
}

/// `econ.alpha.<country>.<good>`, the household within-category CES weight of one good; the
/// other goods of its category are rescaled by one factor so the category still sums to 1
/// (ADR 0422). A good alone in its category, or a weight outside (0, 1), is refused.
fn set_alpha(w: &mut EconWorld, target: &str, op: EditOp, v: f64) -> Result<(), EditError> {
    let out = || EditError::OutOfRange(target.to_string());
    let [c, g] = indices::<2>(target.strip_prefix("econ.").unwrap_or(target), "alpha")
        .map_err(|_| EditError::UnknownTarget(target.to_string()))?;
    let mut weights = w.layout().pigl.clone();
    for (pw, wants) in weights.iter_mut().zip(w.household_wants()) {
        pw.within = wants;
    }
    let pw = weights.get_mut(c).ok_or_else(out)?;
    if g >= pw.within.len() {
        return Err(out());
    }
    let cat = pw.category[g];
    let others: Vec<usize> = (0..pw.within.len())
        .filter(|&k| k != g && pw.category[k] == cat)
        .collect();
    let rest: f64 = others.iter().map(|&k| pw.within[k]).sum();
    let new = combine(op, pw.within[g], v);
    if !(new > 0.0 && new < 1.0 && rest > 0.0) {
        return Err(out());
    }
    let factor = (1.0 - new) / rest;
    for k in others {
        pw.within[k] *= factor;
    }
    pw.within[g] = new;
    w.set_household_weights(weights);
    Ok(())
}

/// The parameters of one ensemble member: `base` with the tick-0 `Param` edits applied. Other
/// edit kinds are not parameters of the member and are rejected.
pub fn member_params(
    base: &(EconParams, TradeParams),
    edits: &[Edit],
) -> Result<(EconParams, TradeParams), EditError> {
    let (mut p, mut t) = base.clone();
    for e in edits {
        match e.kind {
            EditKind::Param => set_param_in(&mut p, &mut t, &e.target, e.op, e.value)?,
            kind => return Err(EditError::NoTarget(kind)),
        }
    }
    Ok((p, t))
}

/// `tariff.<importer>.<exporter>.<group>`, country indices and the tariff group.
fn set_tariff(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let mut wedges = w.inputs().wedges.clone();
    set_tariff_in(&mut wedges, target, v)?;
    w.set_wedges(wedges);
    Ok(())
}

/// `export_tax.<exporter>.<importer>.<group>` (ADR 0908): the exporter's ad valorem tax on the
/// origin price of its sales to the importer, a negative value a subsidy; in force from this
/// tick, the kernel rebuilt as at a tariff edit.
fn set_export_tax(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let mut wedges = w.inputs().wedges.clone();
    set_export_tax_in(&mut wedges, target, v)?;
    w.set_wedges(wedges);
    Ok(())
}

/// `v` as an ad valorem rate of the wedge tables, which hold `f32`: finite and above -1, before
/// and after narrowing, so that the price factor `1 + v` stays positive.
fn ad_valorem(v: f64) -> Option<f32> {
    let rate = v as f32;
    (v.is_finite() && v > -1.0 && rate.is_finite() && rate > -1.0).then_some(rate)
}

/// Refused before anything changes: a country or group out of range, an exporter that is its
/// own importer (no crossing carries it), and a value that is no rate ([`ad_valorem`]).
fn set_export_tax_in(wedges: &mut Wedges, target: &str, v: f64) -> Result<(), EditError> {
    let [exporter, importer, group] = indices::<3>(target, "export_tax")?;
    let n = wedges.n_countries();
    if exporter >= n || importer >= n || group >= 2 || exporter == importer {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    let rate = ad_valorem(v).ok_or_else(|| EditError::OutOfRange(target.to_string()))?;
    if wedges.export_tax.is_empty() {
        wedges.export_tax = vec![0.0; wedges.tariff.len()];
    }
    wedges.export_tax[(importer * n + exporter) * 2 + group] = rate;
    Ok(())
}

/// `rate_shock.<country>`: `v` (annual, 0.01 for 100 bp) added to the country's policy rate from
/// the next month on, decaying with half-life P210 (ADR 0619). Needs `section.monetary`; refused
/// where the country's bank takes its rate from another's.
fn set_rate_shock(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c] = indices::<1>(target, "rate_shock")?;
    let n = w.inputs().n_countries();
    let Some(policy) = &mut w.monetary else {
        return Err(EditError::NeedsSection {
            target: target.to_string(),
            needs: "section.monetary".into(),
        });
    };
    if c >= n || !v.is_finite() {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    if !policy.sets_its_rate(c) {
        return Err(EditError::FollowsRate(target.to_string()));
    }
    policy.shock(c, v);
    Ok(())
}

/// `currency_union.<country>.<host>` with value 1 (RFC 0472, ADR 0672): `country` enters the
/// currency `host` uses at this tick ([`EconWorld::enter_union`]). Needs `section.currencies`;
/// refused where the two already share a currency, where the numeraire would be left with no
/// country, at any value but 1, and where a rate is not finite and positive or a converted
/// amount would leave its range ([`EconWorld::union_entry_fits`]), before anything changes. At a
/// cross rate other than 1 the entrant's local-unit state converts with its balances (RFC 0482).
fn enter_union(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c, h] = indices::<2>(target, "currency_union")?;
    let n = w.inputs().n_countries();
    let Some(cur) = &w.currencies else {
        return Err(EditError::NeedsSection {
            target: target.to_string(),
            needs: "section.currencies".into(),
        });
    };
    let out = || EditError::OutOfRange(target.to_string());
    if c >= n || h >= n || v != 1.0 {
        return Err(out());
    }
    let (x, u) = (cur.of_country[c], cur.of_country[h]);
    let last = cur.of_country.iter().filter(|&&k| k == x).count() == 1;
    if x == u || (last && x == cur.numeraire) || !w.union_entry_fits(c, h) {
        return Err(out());
    }
    w.enter_union(c, h);
    Ok(())
}

/// `one_off.<country>` (RFC 0481, ADR 0710): `v` model money per person, paid to the country's
/// pops from its government account at this tick's E3 ([`crate::systems::demand`]) under
/// [`crate::world::ONE_OFF`]. Needs the fiscal system; refused for a country out of range, a
/// value that is not finite and positive, and a total due beyond the ledger.
fn one_off(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c] = indices::<1>(target, "one_off")?;
    let amount = per_person(w, c, v);
    let g = fiscal_of(w, target)?;
    let out = || EditError::OutOfRange(target.to_string());
    let minor = amount.filter(|_| v > 0.0).ok_or_else(out)?;
    g.one_off[c] = g.one_off[c].checked_add(minor).ok_or_else(out)?;
    Ok(())
}

/// `v` model money for each person of country `c` in minor units, rounded half to even; `None`
/// for a country out of range and a value not finite, below 0 or beyond the ledger's range.
fn per_person(w: &EconWorld, c: usize, v: f64) -> Option<i64> {
    let population = &w.people.population;
    let pops = w.layout().country_pops.get(c)?;
    let people: f64 = pops.iter().map(|&k| population[k as usize]).sum();
    let minor = (v * people * crate::world::MINOR_PER_UNIT).round_ties_even();
    (v.is_finite() && v >= 0.0 && minor < i64::MAX as f64).then_some(minor as i64)
}

/// The fiscal system `target` needs.
fn fiscal_of<'a>(
    w: &'a mut EconWorld,
    target: &str,
) -> Result<&'a mut crate::fiscal::Government, EditError> {
    w.fiscal.as_mut().ok_or_else(|| EditError::NeedsSection {
        target: target.to_string(),
        needs: "fiscal policy".into(),
    })
}

/// `tax_rate.<country>.<instrument>` (ADR 0971): the instrument's rate from this tick until set
/// again. Spending keeps reading the revenue at the rate the run started with (ADR 0972), so
/// the account takes the difference. Refused for a trade tax or seigniorage and a rate outside
/// 0 to 1.
fn set_tax_rate(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    use crate::fiscal::{N_REVENUE, SEIGNIORAGE, TARIFFS};
    let [c, i] = indices::<2>(target, "tax_rate")?;
    let g = fiscal_of(w, target)?;
    if c >= g.fiscal.len()
        || i >= N_REVENUE
        || [TARIFFS, SEIGNIORAGE].contains(&i)
        || !(0.0..=1.0).contains(&v)
    {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    g.fiscal[c].instruments[i].rate = v;
    Ok(())
}

/// `spending.<country>.<category>` (ADR 0971): the category's share of the revenue at the
/// reference rates, from this tick until set again. Refused for energy subsidies, which system
/// 233 pays, and a share not finite or below 0.
fn set_spending(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    use crate::fiscal::{ENERGY_SUBSIDIES, INFRASTRUCTURE, N_SPENDING};
    let [c, k] = indices::<2>(target, "spending")?;
    let g = fiscal_of(w, target)?;
    if c >= g.fiscal.len()
        || k >= N_SPENDING
        || k == ENERGY_SUBSIDIES
        || !(v.is_finite() && v >= 0.0)
        // public capital is measured against the share at the start (ADR 0977)
        || (k == INFRASTRUCTURE && g.public_capital[c].reference_share == 0.0)
    {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    g.spending_share[c][k] = v;
    Ok(())
}

/// `capital_buffer.<country>` (ADR 1067): `v` added to the capital ratio that the country's banks aim for, from this tick until
/// set again; 0 releases it. Refused with banks off, for a country without them and for a value below 0 or one that takes a
/// target to 1.
fn set_capital_buffer(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c] = indices::<1>(target, "capital_buffer")?;
    let banks = w.banks.as_mut().ok_or_else(|| EditError::NeedsSection {
        target: target.into(),
        needs: "section.banks".into(),
    })?;
    let book = banks.books.get_mut(c).and_then(Option::as_mut);
    match book {
        Some(b) if v >= 0.0 && b.terms.iter().all(|t| t.capital + v < 1.0) => {
            b.buffer = v;
            Ok(())
        }
        _ => Err(EditError::OutOfRange(target.to_string())),
    }
}

/// `mortgage_limit.<country>` (ADR 1077): the part `v` of a home's value taken off what the country's banks may lend on it,
/// from this tick until set again; 0 lifts it. The government's own rule leaves it there (RFC 0660). Refused with banks or housing off, for a country without banks and
/// outside 0 to [`crate::banks::MOST_HOME_LIMIT`].
fn set_mortgage_limit(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c] = indices::<1>(target, "mortgage_limit")?;
    let needs = |needs: &str| EditError::NeedsSection {
        target: target.into(),
        needs: needs.into(),
    };
    if w.housing.is_none() {
        return Err(needs("section.housing"));
    }
    let banks = w.banks.as_mut().ok_or_else(|| needs("section.banks"))?;
    match banks.books.get_mut(c).and_then(Option::as_mut) {
        Some(b) if (0.0..=crate::banks::MOST_HOME_LIMIT).contains(&v) => {
            b.home_limit = v;
            if let Some(l) = &mut w.lending_limits {
                l.held[c] = true;
            }
            Ok(())
        }
        _ => Err(EditError::OutOfRange(target.to_string())),
    }
}

/// The run's migration, or what the edit needs.
fn migration_of<'a>(
    w: &'a mut EconWorld,
    target: &str,
) -> Result<&'a mut crate::migration::Migration, EditError> {
    w.migration.as_mut().ok_or_else(|| EditError::NeedsSection {
        target: target.into(),
        needs: "section.migration".into(),
    })
}

/// `admission_cap.<country>` (ADR 1321): at most `v` persons from abroad a year are let in, a twelfth of them each month, from
/// this tick until set again. Any number above those who apply is no cap. Refused below 0.
fn set_admission_cap(w: &mut EconWorld, target: &str, v: f64, tick: u32) -> Result<(), EditError> {
    /// More persons than any world holds.
    const ALL: f64 = 1e15;
    let [c] = indices::<1>(target, "admission_cap")?;
    let m = migration_of(w, target)?;
    if c >= m.accounts.len() || !(v.is_finite() && v >= 0.0) {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    m.cap(c, v.min(ALL).round() as u64, tick);
    Ok(())
}

/// `migration_ease.<origin>.<destination>` (ADR 1322), a multiply edit: the odds of moving from a province of the one country to
/// one of the other, against staying, times `v`, from this tick on. With the same country twice the moves inside it.
fn ease_migration(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [from, to] = indices::<2>(target, "migration_ease")?;
    let nc = w.inputs().n_countries();
    if from >= nc || to >= nc || !(v.is_finite() && v > 0.0) {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    let inputs = w.inputs.clone();
    let of = |p: usize| inputs.country_of(p);
    let eased = migration_of(w, target)?.ease(v, |o, d| of(o) == from && of(d) == to);
    if eased == 0 {
        return Err(EditError::NoMoves(target.into()));
    }
    Ok(())
}

/// `migration.diaspora_weight` (P17) and `migration.irregular_share` (P170), each in [0, 1]. They act under a cap alone and start
/// with the first one, so they are refused before it.
fn set_admission_param(
    w: &mut EconWorld,
    target: &str,
    op: EditOp,
    v: f64,
) -> Result<(), EditError> {
    let m = migration_of(w, target)?;
    let capped = m.capped();
    let slot = match target {
        "migration.diaspora_weight" => &mut m.chi,
        "migration.irregular_share" => &mut m.z,
        _ => return Err(EditError::UnknownTarget(target.into())),
    };
    if !capped {
        return Err(EditError::NeedsSection {
            target: target.into(),
            needs: "admission_cap.<country>".into(),
        });
    }
    let new = combine(op, *slot, v);
    if !crate::migration::is_share(new) {
        return Err(EditError::OutOfRange(target.into()));
    }
    *slot = new;
    Ok(())
}

/// `transfer.<country>` (ADR 0973): `v` model money per person a month from the country's
/// government to its pops, with the tick's spending, from this tick until set again; 0 ends it.
/// Refused for a country out of range, a value not finite or below 0 and a total beyond the
/// ledger's range.
fn set_transfer(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c] = indices::<1>(target, "transfer")?;
    let amount = per_person(w, c, v);
    let g = fiscal_of(w, target)?;
    g.transfer[c] = amount.ok_or_else(|| EditError::OutOfRange(target.to_string()))?;
    Ok(())
}

/// `energy_tax.<country>.<energy good>` (ADR 1013): the tax on each unit bought, as a share of
/// what the good cost at the base in the country ([`base_cost`]), from this tick until set
/// again; below 0 a subsidy of at most that cost. A `mul` multiplies the tax in force, the one of
/// 2000 at the start. The amount per unit then stays, whatever the price does. Needs the energy
/// policy.
fn set_energy_tax(w: &mut EconWorld, target: &str, op: EditOp, v: f64) -> Result<(), EditError> {
    use crate::energy_policy::N_ENERGY_GOODS;
    let [c, k] = indices::<2>(target, "energy_tax")?;
    let out = || EditError::OutOfRange(target.to_string());
    let Some(policy) = &w.energy else {
        return Err(EditError::NeedsSection {
            target: target.to_string(),
            needs: "energy policy".into(),
        });
    };
    if c >= policy.countries.len() || k >= N_ENERGY_GOODS || !v.is_finite() {
        return Err(out());
    }
    let tax = if op == EditOp::Mul {
        (v >= 0.0).then_some(policy.countries[c].wedge[k] as f64 * v)
    } else {
        let unit = w.currencies.as_ref().map_or(1.0, |cur| cur.unit[c]);
        let cost = base_cost(w, c, policy.goods[k]).filter(|_| v > -1.0);
        cost.map(|p| v * p * unit * crate::world::MINOR_PER_UNIT)
    };
    let tax = tax.ok_or_else(out)?.round_ties_even();
    if tax.abs() >= i64::MAX as f64 {
        return Err(out());
    }
    let policy = w.energy.as_mut().expect("checked above");
    policy.countries[c].wedge[k] = tax as i128;
    Ok(())
}

/// What a unit of good `g` cost at the base in country `c`: the mean of its provinces' base prices
/// weighted by their base income, over those where the good was on sale; `None` where it was
/// nowhere.
fn base_cost(w: &EconWorld, c: usize, g: usize) -> Option<f64> {
    let inp = w.inputs();
    let (mut value, mut weight) = (0.0, 0.0);
    for (i, y) in crate::world::base_income(inp, w.params())
        .into_iter()
        .enumerate()
    {
        let p = inp.provinces.base_price[i][g];
        if inp.country_of(i) == c && p.is_finite() {
            value += y * p;
            weight += y;
        }
    }
    (weight > 0.0).then(|| value / weight)
}

/// `final_demand.<country>.<good>` (ADR 0910): `v` model money a month in the country's unit,
/// `round_half_even(v x MINOR_PER_UNIT)` minor units, that the country's government spends on
/// the good at each tick's E3 from this tick until set again ([`crate::systems::demand`]); 0
/// ends it. Needs the fiscal system; refused for a country or good out of range and a value
/// not finite, below 0 or beyond the ledger's minor-unit range.
fn set_final_demand(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c, g] = indices::<2>(target, "final_demand")?;
    if w.fiscal.is_none() {
        return Err(EditError::NeedsSection {
            target: target.to_string(),
            needs: "fiscal policy".into(),
        });
    }
    let minor = (v * crate::world::MINOR_PER_UNIT).round_ties_even();
    let inp = w.inputs();
    if c >= inp.n_countries()
        || g >= inp.n_goods()
        || !(v.is_finite() && v >= 0.0 && minor < i64::MAX as f64)
    {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    w.set_final_demand(c, g, minor as i64);
    Ok(())
}

/// `ntb.<importer>.<exporter>.<group>`, an iceberg factor of at least 1 (ADR 0337).
fn set_ntb(w: &mut EconWorld, target: &str, op: EditOp, v: f64) -> Result<(), EditError> {
    let mut wedges = w.inputs().wedges.clone();
    set_ntb_in(&mut wedges, target, op, v)?;
    w.set_wedges(wedges);
    Ok(())
}

/// Refused before anything changes: a country or group out of range, and a factor below 1 or
/// beyond the table's `f32`.
fn set_ntb_in(wedges: &mut Wedges, target: &str, op: EditOp, v: f64) -> Result<(), EditError> {
    let idx = indices::<3>(target, "ntb")?;
    let n = wedges.n_countries();
    if idx[0] >= n || idx[1] >= n || idx[2] >= 2 {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    let slot = (idx[0] * n + idx[1]) * 2 + idx[2];
    let old = wedges.ntb.get(slot).map_or(1.0, |&f| f64::from(f));
    let new = combine(op, old, v);
    if !(new >= 1.0 && (new as f32).is_finite()) {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    if wedges.ntb.is_empty() {
        wedges.ntb = vec![1.0; wedges.tariff.len()];
    }
    wedges.ntb[slot] = new as f32;
    Ok(())
}

/// Refused before anything changes: a country or group out of range, and a value that is no rate
/// ([`ad_valorem`]).
fn set_tariff_in(wedges: &mut Wedges, target: &str, v: f64) -> Result<(), EditError> {
    let idx = indices::<3>(target, "tariff")?;
    let n = wedges.n_countries();
    if idx[0] >= n || idx[1] >= n || idx[2] >= 2 {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    let rate = ad_valorem(v).ok_or_else(|| EditError::OutOfRange(target.to_string()))?;
    wedges.tariff[(idx[0] * n + idx[1]) * 2 + idx[2]] = rate;
    Ok(())
}

/// The inputs with every tariff, NTB and export-tax edit of `log` in force from the start,
/// whatever its tick (ADR 0908): the network the long-run counterfactual equilibrium is solved
/// on (14.7). Other edits are not inputs and are left out.
pub fn tariff_inputs(inputs: &EconInputs, log: &[Edit]) -> Result<EconInputs, EditError> {
    let mut out = inputs.clone();
    for e in log.iter().filter(|e| e.kind == EditKind::Policy) {
        if e.target.starts_with("tariff.") {
            if e.op == EditOp::Mul {
                return Err(EditError::MulNotSupported(e.target.clone()));
            }
            set_tariff_in(&mut out.wedges, &e.target, e.value)?;
        } else if e.target.starts_with("ntb.") {
            set_ntb_in(&mut out.wedges, &e.target, e.op, e.value)?;
        } else if e.target.starts_with("export_tax.") {
            if e.op == EditOp::Mul {
                return Err(EditError::MulNotSupported(e.target.clone()));
            }
            set_export_tax_in(&mut out.wedges, &e.target, e.value)?;
        }
    }
    Ok(out)
}

/// The province columns a query can name: the world's own tables at the edit's tick.
const PROVINCE_COLUMNS: [&str; 4] = ["country", "population", "w0", "wage"];

/// Sets the `wage` column of every province the query matches, evaluated now. Edit by query
/// (ADR 0155): the stored text is re-evaluated on replay at the edit's tick, so the edit list
/// stays the only causal record.
fn set_by_query(w: &mut EconWorld, query: &str, column: &str, v: f64) -> Result<(), EditError> {
    if column != "wage" {
        return Err(EditError::UnknownTarget(column.to_string()));
    }
    let q = Query::parse(query, &PROVINCE_COLUMNS).map_err(EditError::Query)?;
    let hits: Vec<usize> = {
        let provinces = &w.inputs().provinces;
        (0..w.wage.len())
            .filter(|&p| {
                q.matches(&|c| match c {
                    0 => f64::from(provinces.country[p]),
                    1 => provinces.population[p],
                    2 => provinces.w0[p],
                    _ => w.wage[p],
                })
            })
            .collect()
    };
    for p in hits {
        w.wage[p] = v;
    }
    Ok(())
}

/// `wage.<province>`, god mode.
fn set_state(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [p] = indices::<1>(target, "wage")?;
    *w.wage
        .get_mut(p)
        .ok_or_else(|| EditError::OutOfRange(target.to_string()))? = v;
    Ok(())
}

/// `money_scale.<country>`, god mode (ADR 0909): every money balance of the currency the
/// country uses times `v` ([`EconWorld::scale_money`]). Refused before anything changes: a
/// country out of range, `v` not finite or not above 0, and a scaled amount beyond its type.
fn money_scale(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [c] = indices::<1>(target, "money_scale")?;
    let out = || EditError::OutOfRange(target.to_string());
    if c >= w.inputs().n_countries() || !(v.is_finite() && v > 0.0) {
        return Err(out());
    }
    if w.scale_money(c, v) {
        Ok(())
    } else {
        Err(out())
    }
}

/// `inventory.<province>.<good>`, god mode: the merchant stock of a traded market (ADR 0423).
fn set_inventory(w: &mut EconWorld, target: &str, v: f64) -> Result<(), EditError> {
    let [p, g] = indices::<2>(target, "inventory")?;
    let inp = w.inputs();
    if p >= inp.n_provinces() || g >= inp.n_goods() || !inp.goods.is_traded(g) {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    if !(v.is_finite() && v >= 0.0) {
        return Err(EditError::OutOfRange(target.to_string()));
    }
    w.set_stock(p, g, v);
    Ok(())
}

fn indices<const N: usize>(target: &str, head: &str) -> Result<[usize; N], EditError> {
    let unknown = || EditError::UnknownTarget(target.to_string());
    let mut parts = target.split('.');
    if parts.next() != Some(head) {
        return Err(unknown());
    }
    let mut out = [0; N];
    for slot in &mut out {
        *slot = parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(unknown)?;
    }
    if parts.next().is_some() {
        return Err(unknown());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ceteris_core::rng::Seed;
    use ceteris_run::store::ChunkStore;
    use ceteris_run::{Branch, EditSource, ReplaySel, Scenario, Workbench};
    use ceteris_trade::TradeParams;

    use super::*;
    use crate::fixture::small_world;
    use crate::params::EconParams;

    fn world() -> EconWorld {
        EconWorld::new(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        )
    }

    /// [`world`] with a central bank per country, for `section.monetary`.
    fn banked() -> EconWorld {
        EconWorld::new(
            Arc::new(crate::fixture::with_banks(
                small_world(),
                crate::fixture::TAYLOR_1993,
            )),
            EconParams::default(),
            TradeParams::default(),
        )
    }

    fn edit(tick: u32, source: EditSource, kind: EditKind, target: &str, value: f64) -> Edit {
        Edit {
            tick,
            source,
            god: kind == EditKind::State,
            kind,
            target: target.to_string(),
            value,
            op: EditOp::Set,
            query: None,
        }
    }

    #[test]
    fn edit_applies_at_its_tick() {
        let mut w = world();
        let edits = [
            edit(3, EditSource::User, EditKind::Param, "econ.kappa_w", 0.2),
            edit(3, EditSource::User, EditKind::Param, "trade.kappa1", 0.5),
            edit(3, EditSource::User, EditKind::Policy, "tariff.0.1.0", 0.25),
            edit(3, EditSource::User, EditKind::State, "wage.0", 7.0),
        ];
        assert_eq!(apply_due(&mut w, &edits, 2), Ok(0));
        assert_ne!(w.params().kappa_w, 0.2);
        let before = w.digest();
        assert_eq!(apply_due(&mut w, &edits, 3), Ok(4));
        assert_eq!(w.params().kappa_w, 0.2);
        assert_eq!(w.trade().kappa1, 0.5);
        assert_eq!(w.inputs().wedges.rate(0, 1, 0), 0.25);
        assert_eq!(w.wage[0], 7.0);
        assert_ne!(w.digest(), before);
    }

    #[test]
    fn edits_at_one_tick_apply_in_source_then_sequence_order() {
        let log = [
            edit(1, EditSource::Cli, EditKind::Param, "econ.eta", 0.1),
            edit(1, EditSource::User, EditKind::Param, "econ.eta", 0.2),
            edit(1, EditSource::Cli, EditKind::Param, "econ.eta", 0.3),
        ];
        let mut w = world();
        apply_due(&mut w, &log, 1).unwrap();
        // User first, then Cli in log order: the last Cli edit wins.
        assert_eq!(w.params().eta, 0.3);
        let mut reversed = log.clone();
        reversed.reverse();
        let mut w2 = world();
        apply_due(&mut w2, &reversed, 1).unwrap();
        assert_eq!(w2.params().eta, 0.1);
    }

    #[test]
    fn switch_edit_after_t0_is_rejected() {
        let mut w = world();
        let late = edit(1, EditSource::User, EditKind::Switch, "frictionless", 1.0);
        assert_eq!(
            apply_edit(&mut w, &late),
            Err(EditError::SwitchAfterStart { tick: 1 })
        );
        let early = edit(0, EditSource::User, EditKind::Switch, "frictionless", 1.0);
        apply_edit(&mut w, &early).unwrap();
        assert!(w.params().frictionless);
    }

    /// ADR 0821: the S09 and S11 alternatives are tick-0 switch edits whose value is the
    /// variant's position in its 17.2 row; another value or a later tick is refused.
    #[test]
    fn model_alternatives_are_tick_zero_switches() {
        let mut inputs = small_world();
        inputs.enterprises.coef[0][0] *= 1.5;
        let mut w = EconWorld::new(
            Arc::new(inputs),
            EconParams::default(),
            TradeParams::default(),
        );
        let before = w.digest();
        let switch = |target: &str, v| edit(0, EditSource::User, EditKind::Switch, target, v);
        apply_edit(&mut w, &switch("econ.technology", 1.0)).unwrap();
        assert_eq!(w.params().technology, Technology::FixedLeontief);
        assert_eq!(&w.layout().coef[0], w.inputs().base_column(0));
        assert_ne!(w.digest(), before);
        for (v, mode) in [
            (1.0, Rationing::Proportional),
            (2.0, Rationing::Mixed),
            (0.0, Rationing::Priority),
        ] {
            apply_edit(&mut w, &switch("econ.rationing", v)).unwrap();
            assert_eq!(w.params().rationing, mode);
        }
        apply_edit(&mut w, &switch("econ.technology", 0.0)).unwrap();
        assert_eq!(w.digest(), before);
        for (target, v) in [
            ("econ.technology", 2.0),
            ("econ.rationing", 3.0),
            ("econ.rationing", 0.5),
        ] {
            assert_eq!(
                apply_edit(&mut w, &switch(target, v)),
                Err(EditError::OutOfRange(target.into()))
            );
        }
        let late = edit(1, EditSource::User, EditKind::Switch, "econ.rationing", 1.0);
        assert_eq!(
            apply_edit(&mut w, &late),
            Err(EditError::SwitchAfterStart { tick: 1 })
        );
        assert_eq!(w.digest(), before);
    }

    #[test]
    fn event_and_override_have_no_targets_yet() {
        let mut w = world();
        for kind in [EditKind::Event, EditKind::Override, EditKind::Replay] {
            let e = edit(0, EditSource::User, kind, "x", 0.0);
            assert_eq!(apply_edit(&mut w, &e), Err(EditError::NoTarget(kind)));
        }
    }

    #[test]
    fn unknown_and_out_of_range_targets_are_named() {
        let mut w = world();
        let bad = edit(0, EditSource::User, EditKind::Param, "econ.nope", 1.0);
        assert!(matches!(
            apply_edit(&mut w, &bad),
            Err(EditError::UnknownTarget(_))
        ));
        let far = edit(0, EditSource::User, EditKind::Policy, "tariff.99.0.0", 1.0);
        assert!(matches!(
            apply_edit(&mut w, &far),
            Err(EditError::OutOfRange(_))
        ));
    }

    /// A good with demand in country 0 that shares its category with another good with demand.
    fn shared_good(w: &EconWorld) -> usize {
        let pw = &w.layout().pigl[0];
        (0..pw.within.len())
            .find(|&g| {
                pw.within[g] > 0.0
                    && (0..pw.within.len())
                        .any(|k| k != g && pw.category[k] == pw.category[g] && pw.within[k] > 0.0)
            })
            .unwrap()
    }

    #[test]
    fn demand_shift_moves_one_weight_and_keeps_its_category_summing_to_one() {
        let mut w = world();
        let g = shared_good(&w);
        let before = w.layout().pigl[0].clone();
        let cat = before.category[g];
        let shift = Edit {
            op: EditOp::Mul,
            ..edit(
                0,
                EditSource::User,
                EditKind::Param,
                &format!("econ.alpha.0.{g}"),
                1.01,
            )
        };
        apply_edit(&mut w, &shift).unwrap();
        let after = &w.layout().pigl[0];
        assert_eq!(after.within[g], before.within[g] * 1.01);
        let sum = |pw: &crate::demand::PiglWeights| -> f64 {
            (0..pw.within.len())
                .filter(|&k| pw.category[k] == cat)
                .map(|k| pw.within[k])
                .sum()
        };
        assert!((sum(after) - sum(&before)).abs() < 1e-12);
        for k in (0..after.within.len()).filter(|&k| after.category[k] != cat) {
            assert_eq!(after.within[k], before.within[k]);
        }
        assert_eq!(w.layout().pigl[1], before_country(1));
        // a later parameter edit rebuilds the layout from the inputs and keeps the shift
        let shifted = after.within.clone();
        apply_edit(
            &mut w,
            &edit(0, EditSource::User, EditKind::Param, "econ.kappa_w", 0.2),
        )
        .unwrap();
        assert_eq!(w.layout().pigl[0].within, shifted);
    }

    fn before_country(c: usize) -> crate::demand::PiglWeights {
        world().layout().pigl[c].clone()
    }

    #[test]
    fn demand_shift_refuses_a_lone_good_a_weight_outside_zero_one_and_other_countries() {
        let mut w = world();
        let g = shared_good(&w);
        let pw = w.layout().pigl[0].clone();
        let lone = (0..pw.within.len())
            .find(|&k| (0..pw.within.len()).all(|j| j == k || pw.category[j] != pw.category[k]));
        let mut bad = vec![
            edit(
                0,
                EditSource::User,
                EditKind::Param,
                &format!("econ.alpha.0.{g}"),
                1.0,
            ),
            edit(
                0,
                EditSource::User,
                EditKind::Param,
                &format!("econ.alpha.0.{g}"),
                0.0,
            ),
            edit(
                0,
                EditSource::User,
                EditKind::Param,
                &format!("econ.alpha.99.{g}"),
                0.5,
            ),
            edit(0, EditSource::User, EditKind::Param, "econ.alpha.0.99", 0.5),
        ];
        if let Some(k) = lone {
            bad.push(edit(
                0,
                EditSource::User,
                EditKind::Param,
                &format!("econ.alpha.0.{k}"),
                0.5,
            ));
        }
        for e in &bad {
            assert_eq!(
                apply_edit(&mut w, e),
                Err(EditError::OutOfRange(e.target.clone())),
                "{}",
                e.target
            );
        }
        assert_eq!(w.layout().pigl[0], pw);
        let malformed = edit(0, EditSource::User, EditKind::Param, "econ.alpha.0", 0.5);
        assert!(matches!(
            apply_edit(&mut w, &malformed),
            Err(EditError::UnknownTarget(_))
        ));
    }

    #[test]
    fn inventory_edit_sets_a_traded_stock_and_the_goods_identity_closes() {
        let mut w = world();
        let g = (0..w.inputs().n_goods())
            .find(|&g| w.inputs().goods.is_traded(g))
            .unwrap();
        let ng = w.inputs().n_goods();
        let held = w.markets.inventory[g];
        let want = 1.1 * held + 1.0;
        ceteris_core::sim::State::begin_tick(&mut w);
        apply_edit(
            &mut w,
            &edit(
                0,
                EditSource::User,
                EditKind::State,
                &format!("inventory.0.{g}"),
                want,
            ),
        )
        .unwrap();
        assert_eq!(w.markets.inventory[g], want);
        let account = w.layout().accounts.market[0];
        assert!((w.ledger.goods(account, g) - want).abs() < 1e-9 * want);
        w.ledger.check(0).unwrap();
        let local = (0..ng).find(|&g| !w.inputs().goods.is_traded(g)).unwrap();
        for (target, v) in [
            (format!("inventory.0.{local}"), 1.0),
            (format!("inventory.0.{g}"), -1.0),
            (format!("inventory.0.{g}"), f64::NAN),
            (format!("inventory.999.{g}"), 1.0),
        ] {
            let e = edit(0, EditSource::User, EditKind::State, &target, v);
            assert_eq!(apply_edit(&mut w, &e), Err(EditError::OutOfRange(target)));
        }
        let scaled = Edit {
            op: EditOp::Mul,
            ..edit(
                0,
                EditSource::User,
                EditKind::State,
                &format!("inventory.0.{g}"),
                1.1,
            )
        };
        assert!(matches!(
            apply_edit(&mut w, &scaled),
            Err(EditError::MulNotSupported(_))
        ));
    }

    #[test]
    fn demand_and_inventory_branches_replay_through_snapshots() {
        let g = shared_good(&world());
        let branch = |id: &str, parent: Option<(&str, u32)>, edits| Branch {
            id: id.to_string(),
            parent: parent.map(|(p, _)| p.to_string()),
            fork_tick: parent.map(|(_, t)| t),
            edits,
        };
        let shift = Edit {
            op: EditOp::Mul,
            ..edit(
                13,
                EditSource::User,
                EditKind::Param,
                &format!("econ.alpha.0.{g}"),
                1.01,
            )
        };
        let stock = edit(13, EditSource::User, EditKind::State, "inventory.0.0", 10.0);
        let scenario = Scenario {
            format: ceteris_run::scenario::FORMAT,
            pack_hash: "fixture".into(),
            engine: "test+1".into(),
            start_year: 2000,
            replay: ReplaySel::Off,
            seeds: vec![1],
            params: Default::default(),
            branches: vec![
                branch("base", None, vec![]),
                branch("demand", Some(("base", 12)), vec![shift]),
                branch("stock", Some(("base", 12)), vec![stock]),
            ],
        };
        let workbench = || {
            let dir = tempfile::tempdir().unwrap();
            let store = ChunkStore::open(dir.path().join("cache"), "test+1").unwrap();
            let wb = Workbench::new(
                scenario.clone(),
                Seed(1),
                |_| {
                    EconWorld::sim(
                        Arc::new(small_world()),
                        EconParams::default(),
                        TradeParams::default(),
                    )
                },
                workbench_apply,
                store,
            );
            (dir, wb)
        };
        let base = workbench().1.at("base", 40).unwrap().state_hash();
        for id in ["demand", "stock"] {
            let (_dir, mut wb) = workbench();
            let straight = wb.at(id, 40).unwrap().state_hash();
            assert_ne!(straight, base, "{id}");
            // from the snapshot at tick 36, taken after the edit
            assert_eq!(wb.at(id, 40).unwrap().state_hash(), straight, "{id}");
            // and back to the base through a world that holds the edit
            assert_eq!(
                wb.at(id, 12).unwrap().state_hash(),
                workbench().1.at("base", 12).unwrap().state_hash()
            );
        }
    }

    #[test]
    fn null_intervention_reproduces_parent_on_the_p2_fixture() {
        let branch = |id: &str, parent: Option<(&str, u32)>, edits| Branch {
            id: id.to_string(),
            parent: parent.map(|(p, _)| p.to_string()),
            fork_tick: parent.map(|(_, t)| t),
            edits,
        };
        let scenario = Scenario {
            format: ceteris_run::scenario::FORMAT,
            pack_hash: "fixture".into(),
            engine: "test+1".into(),
            start_year: 2000,
            replay: ReplaySel::Off,
            seeds: vec![1],
            params: Default::default(),
            branches: vec![
                branch(
                    "base",
                    None,
                    vec![edit(
                        4,
                        EditSource::User,
                        EditKind::Policy,
                        "tariff.0.1.0",
                        0.2,
                    )],
                ),
                branch("null", Some(("base", 12)), vec![]),
                branch(
                    "slow_wages",
                    Some(("base", 12)),
                    vec![edit(
                        13,
                        EditSource::User,
                        EditKind::Param,
                        "econ.kappa_w",
                        0.01,
                    )],
                ),
            ],
        };
        let dir = tempfile::tempdir().unwrap();
        let store = ChunkStore::open(dir.path().join("cache"), "test+1").unwrap();
        let mut wb = Workbench::new(
            scenario,
            Seed(1),
            |_| {
                EconWorld::sim(
                    Arc::new(small_world()),
                    EconParams::default(),
                    TradeParams::default(),
                )
            },
            workbench_apply,
            store,
        );
        let parent = wb.at("base", 18).unwrap().state_hash();
        assert_eq!(wb.at("null", 18).unwrap().state_hash(), parent);
        assert_ne!(wb.at("slow_wages", 18).unwrap().state_hash(), parent);
    }

    const TAPE: &str = "date,family,target,value\n\
        2000-03,policy,tariff.0.1.0,0.1\n\
        2000-07,policy,tariff.0.1.0,0.3\n";

    fn replayed(start_year: u32, sel: ReplaySel) -> Scenario {
        let mut scenario = Scenario {
            format: ceteris_run::scenario::FORMAT,
            pack_hash: "fixture".into(),
            engine: "test+1".into(),
            start_year,
            replay: sel,
            seeds: vec![1],
            params: Default::default(),
            branches: vec![Branch {
                id: "base".into(),
                parent: None,
                fork_tick: None,
                edits: vec![],
            }],
        };
        let edits = ceteris_run::replay_edits(sel, 2000, || Ok(TAPE.to_string())).unwrap();
        scenario.add_replay(&edits);
        scenario
    }

    /// The state hash and the base tariff 0 to 1 of the base branch at `tick`.
    fn state_hash_at(scenario: Scenario, tick: u32) -> (ceteris_core::snapshot::Hash, f32) {
        let dir = tempfile::tempdir().unwrap();
        let store = ChunkStore::open(dir.path().join("cache"), "test+1").unwrap();
        let mut wb = Workbench::new(
            scenario,
            Seed(1),
            |_| {
                EconWorld::sim(
                    Arc::new(small_world()),
                    EconParams::default(),
                    TradeParams::default(),
                )
            },
            workbench_apply,
            store,
        );
        let mut sim = wb.at("base", tick).unwrap();
        let rate = sim.world_mut().inputs().wedges.rate(0, 1, 0);
        (sim.state_hash(), rate)
    }

    #[test]
    fn replay_all_reproduces_tape_lever_paths() {
        let rate = |tick| state_hash_at(replayed(2000, ReplaySel::All), tick).1;
        assert_eq!([rate(2), rate(3), rate(6), rate(7)], [0.04, 0.1, 0.1, 0.3]);
    }

    #[test]
    fn replay_edits_are_logged_like_user_edits() {
        let on = replayed(2000, ReplaySel::Policy);
        let log = &on.branch("base").unwrap().edits;
        assert_eq!(log.len(), 2);
        assert!(
            log.iter()
                .all(|e| e.source == EditSource::Replay && e.kind == EditKind::Policy)
        );
        let off = replayed(2000, ReplaySel::Off);
        assert_ne!(
            on.run_hash("base", 1).unwrap(),
            off.run_hash("base", 1).unwrap()
        );
        assert_ne!(state_hash_at(on, 12).0, state_hash_at(off, 12).0);
    }

    #[test]
    fn year_relabel_2000_to_2100_keeps_golden_hash() {
        let (a, b) = (
            replayed(2000, ReplaySel::Off),
            replayed(2100, ReplaySel::Off),
        );
        assert_eq!(
            a.run_hash("base", 1).unwrap(),
            b.run_hash("base", 1).unwrap()
        );
        assert_eq!(state_hash_at(a, 24).0, state_hash_at(b, 24).0);
    }

    /// Tariff edits due at one tick share one kernel rebuild, and leave the world as applying
    /// them one by one does, lagged crossings included, also when one fails partway.
    #[test]
    fn tariff_edits_at_one_tick_equal_one_by_one() {
        use ceteris_core::snapshot::canonical;

        let trade = TradeParams {
            rho: vec![0.2; ceteris_trade::N_CLASSES],
            ..TradeParams::default()
        };
        let fresh = || {
            EconWorld::new(
                Arc::new(small_world()),
                EconParams::default(),
                trade.clone(),
            )
        };
        let policy =
            |target: &str, value| edit(3, EditSource::User, EditKind::Policy, target, value);
        let same = |log: &[Edit]| {
            let mut batched = fresh();
            let got = apply_due(&mut batched, log, 3);
            let mut single = fresh();
            let want = log.iter().try_for_each(|e| apply_edit(&mut single, e));
            assert_eq!(got.is_ok(), want.is_ok());
            assert_eq!(canonical(3, &batched), canonical(3, &single));
            assert_eq!(batched.kernel().crossing_k(), single.kernel().crossing_k());
            assert_eq!(batched.digest(), single.digest());
            batched
        };
        let w = same(&[
            policy("tariff.0.1.0", 0.25),
            policy("tariff.1.0.1", 0.1),
            policy("ntb.0.1.0", 1.2),
            policy("tariff.0.1.1", 0.05),
            policy("tariff.1.0.0", 0.3),
        ]);
        assert_eq!(w.inputs().wedges.rate(1, 0, 0), 0.3);
        same(&[
            policy("tariff.0.1.0", 0.25),
            policy("tariff.99.0.0", 0.1),
            policy("tariff.1.0.0", 0.3),
        ]);
        same(&[policy("tariff.99.0.0", 0.1), policy("tariff.1.0.0", 0.3)]);
    }

    #[test]
    fn tariff_edit_survives_snapshot_restore() {
        use ceteris_core::snapshot::{canonical, decode_canonical_with};

        let mut edited = world();
        let before = canonical(0, &edited);
        let e = edit(0, EditSource::User, EditKind::Policy, "tariff.0.1.0", 0.25);
        apply_edit(&mut edited, &e).unwrap();
        let bytes = canonical(0, &edited);
        assert_ne!(bytes, before, "the state hash sees tariffs");
        let fresh = world();
        let (_, restored) =
            decode_canonical_with(&bytes, |d| ceteris_core::sim::State::restore(&fresh, d))
                .unwrap();
        assert_eq!(restored.inputs().wedges.rate(0, 1, 0), 0.25);
        assert_eq!(restored.digest(), edited.digest());
    }

    fn mul(kind: EditKind, target: &str, factor: f64) -> Edit {
        Edit {
            op: EditOp::Mul,
            ..edit(0, EditSource::User, kind, target, factor)
        }
    }

    /// RFC 0358: a multiply edit leaves the product the set edit of that product leaves.
    #[test]
    fn mul_edit_equals_the_set_edit_of_the_product() {
        let nu = world().trade().border_nu[2];
        let mut by_mul = world();
        apply_edit(
            &mut by_mul,
            &mul(EditKind::Param, "trade.border_nu.2", 10.0),
        )
        .unwrap();
        let mut by_set = world();
        let set = edit(
            0,
            EditSource::User,
            EditKind::Param,
            "trade.border_nu.2",
            nu * 10.0,
        );
        apply_edit(&mut by_set, &set).unwrap();
        assert_eq!(by_mul.trade().border_nu[2], nu * 10.0);
        assert_eq!(by_mul.digest(), by_set.digest());

        let mut w = world();
        let kappa = w.params().kappa_w;
        apply_edit(&mut w, &mul(EditKind::Param, "econ.kappa_w", 0.5)).unwrap();
        assert_eq!(w.params().kappa_w, kappa * 0.5);

        let mut w = world();
        apply_edit(&mut w, &mul(EditKind::Policy, "ntb.0.1.1", 1.25)).unwrap();
        apply_edit(&mut w, &mul(EditKind::Policy, "ntb.0.1.1", 1.2)).unwrap();
        assert_eq!(
            w.inputs().wedges.ntb_factor(0, 1, 1),
            (1.25f64 * 1.2) as f32
        );
    }

    #[test]
    fn mul_edit_is_rejected_off_its_targets_and_out_of_range() {
        let rejected = [
            mul(EditKind::Policy, "tariff.0.1.0", 2.0),
            mul(EditKind::State, "wage.0", 2.0),
            mul(EditKind::Switch, "frictionless", 1.0),
        ];
        for e in rejected {
            let r = apply_edit(&mut world(), &e);
            assert!(matches!(r, Err(EditError::MulNotSupported(_))), "{e:?}");
        }
        let q = Edit {
            query: Some("country = 0".into()),
            ..mul(EditKind::State, "wage", 2.0)
        };
        assert!(matches!(
            apply_edit(&mut world(), &q),
            Err(EditError::MulNotSupported(_))
        ));
        let below_one = mul(EditKind::Policy, "ntb.0.1.1", 0.5);
        assert!(matches!(
            apply_edit(&mut world(), &below_one),
            Err(EditError::OutOfRange(_))
        ));
        let negative = mul(EditKind::Param, "trade.border_nu.2", -1.0);
        assert!(matches!(
            apply_edit(&mut world(), &negative),
            Err(EditError::OutOfRange(_))
        ));
        for factor in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            let scale = mul(EditKind::Param, "trade.theta_scale", factor);
            assert!(matches!(
                apply_edit(&mut world(), &scale),
                Err(EditError::OutOfRange(_))
            ));
        }
        let log = [mul(EditKind::Policy, "tariff.0.1.0", 2.0)];
        assert!(matches!(
            tariff_inputs(world().inputs(), &log),
            Err(EditError::MulNotSupported(_))
        ));
    }

    #[test]
    fn a_parameter_edit_outside_its_rule_s_domain_is_refused() {
        let param = |target: &str, v: f64| edit(0, EditSource::User, EditKind::Param, target, v);
        let bad = [
            (
                "econ.sigma_demand",
                vec![f64::NAN, -0.5, 0.0, 1.0, f64::INFINITY],
            ),
            ("econ.sigma_fl", vec![f64::NAN, -0.5, 0.0, f64::INFINITY]),
            ("econ.kappa_w", vec![f64::NAN, -0.1, f64::INFINITY]),
            ("econ.delta_w", vec![f64::NAN, -0.1, 1.5]),
            ("econ.eta", vec![f64::NAN, -0.1, f64::INFINITY]),
            ("econ.write_off_months", vec![f64::NAN, -1.0]),
            ("econ.drift_half_life", vec![f64::NAN, -1.0, 0.0]),
            ("trade.kappa1", vec![f64::NAN, -0.01, f64::INFINITY]),
            ("trade.kappa2", vec![f64::NAN, -0.01, f64::INFINITY]),
            ("trade.gain_share", vec![f64::NAN, 0.0, -0.5, 1.5]),
        ];
        for (target, values) in bad {
            for v in values {
                let r = apply_edit(&mut world(), &param(target, v));
                assert_eq!(
                    r,
                    Err(EditError::OutOfRange(target.into())),
                    "{target} = {v}"
                );
            }
        }
        let good = [
            ("econ.sigma_demand", 0.7),
            ("econ.delta_w", 1.0),
            ("econ.write_off_months", f64::INFINITY),
            ("trade.gain_share", 1.0),
        ];
        for (target, v) in good {
            apply_edit(&mut world(), &param(target, v)).unwrap();
        }
    }

    #[test]
    fn ntb_edit_sets_the_wedge_survives_snapshot_and_rejects_bad_values() {
        use ceteris_core::snapshot::{canonical, decode_canonical_with};

        let ntb = |target: &str, v: f64| edit(0, EditSource::User, EditKind::Policy, target, v);
        let mut edited = world();
        assert!(edited.inputs().wedges.ntb.is_empty());
        let before = canonical(0, &edited);
        apply_edit(&mut edited, &ntb("ntb.0.1.1", 1.25)).unwrap();
        assert_eq!(edited.inputs().wedges.ntb_factor(0, 1, 1), 1.25);
        assert_eq!(edited.inputs().wedges.ntb_factor(1, 0, 1), 1.0);
        let bytes = canonical(0, &edited);
        assert_ne!(bytes, before, "the state hash sees the NTB");
        let fresh = world();
        let (_, restored) =
            decode_canonical_with(&bytes, |d| ceteris_core::sim::State::restore(&fresh, d))
                .unwrap();
        assert_eq!(restored.inputs().wedges.ntb_factor(0, 1, 1), 1.25);
        assert_eq!(restored.digest(), edited.digest());
        for bad in [("ntb.0.1.1", 0.9), ("ntb.0.1.2", 1.1), ("ntb.99.0.0", 1.1)] {
            let r = apply_edit(&mut world(), &ntb(bad.0, bad.1));
            assert!(matches!(r, Err(EditError::OutOfRange(_))), "{bad:?}");
        }
        let log = [ntb("ntb.0.1.0", 1.5)];
        let inputs = tariff_inputs(world().inputs(), &log).unwrap();
        assert_eq!(inputs.wedges.ntb_factor(0, 1, 0), 1.5);
    }

    /// `rate_shock.<c>` needs monetary policy, sets the shock on country c and is refused for a
    /// country out of range or a value that is not finite (ADR 0619).
    #[test]
    fn rate_shock_edit_needs_monetary_policy_and_sets_the_shock() {
        let shock = |target: &str, v: f64| edit(12, EditSource::User, EditKind::Policy, target, v);
        let mut w = banked();
        assert_eq!(
            apply_edit(&mut w, &shock("rate_shock.0", 0.01)),
            Err(EditError::NeedsSection {
                target: "rate_shock.0".into(),
                needs: "section.monetary".into(),
            })
        );
        crate::sections::switch(&mut w, "section.monetary", 1.0).unwrap();
        apply_edit(&mut w, &shock("rate_shock.2", 0.01)).unwrap();
        let k = w.monetary.as_ref().unwrap().shock.unwrap();
        assert_eq!((k.country, k.size), (2, 0.01));
        for bad in [("rate_shock.99", 0.01), ("rate_shock.0", f64::NAN)] {
            let r = apply_edit(&mut w, &shock(bad.0, bad.1));
            assert!(matches!(r, Err(EditError::OutOfRange(_))), "{bad:?}");
        }
    }

    /// `currency_union.<c>.<h>` needs the currency layer, refuses a country out of range, a
    /// value other than 1, two countries already sharing a currency, the numeraire left with
    /// no country and differing rates, and otherwise moves `c` into `h`'s currency (ADR 0672).
    #[test]
    fn currency_union_edit_needs_the_layer_and_refuses_bad_entries() {
        let union = |target: &str, v: f64| edit(2, EditSource::Replay, EditKind::Policy, target, v);
        let mut w = world();
        assert_eq!(
            apply_edit(&mut w, &union("currency_union.1.0", 1.0)),
            Err(EditError::NeedsSection {
                target: "currency_union.1.0".into(),
                needs: "section.currencies".into(),
            })
        );
        let mut w = world().with_currencies(vec![0, 1, 1, 2]);
        let numeraire = w.currencies.as_ref().unwrap().numeraire;
        let alone = [0, 3]
            .into_iter()
            .find(|&c| w.currencies.as_ref().unwrap().of_country[c] == numeraire);
        let mut bad = vec![
            ("currency_union.9.0", 1.0),
            ("currency_union.1.0", 0.5),
            ("currency_union.1.2", 1.0),
        ];
        let numeraire_target = alone.map(|c| format!("currency_union.{c}.1"));
        if let Some(t) = &numeraire_target {
            bad.push((t.as_str(), 1.0));
        }
        for (target, v) in bad {
            assert_eq!(
                apply_edit(&mut w, &union(target, v)),
                Err(EditError::OutOfRange(target.into())),
                "{target}"
            );
        }
        w.currencies.as_mut().unwrap().e[2] = 1.25;
        apply_edit(&mut w, &union("currency_union.3.0", 1.0)).unwrap();
        let cur = w.currencies.as_ref().unwrap();
        assert_eq!(cur.of_country, vec![0, 1, 1, 0]);
        assert_eq!(cur.unit, vec![1.0, 1.0, 1.0, 1.25]);
    }

    /// [`small_world`] whose country 1 enters country 0's currency in March 2000.
    fn union_world() -> EconInputs {
        use ceteris_run::CurrencyPeriod;
        let period = |currency: &str, from: &str, to: &str| CurrencyPeriod {
            currency: currency.into(),
            from: from.into(),
            to: to.into(),
        };
        let mut inputs = small_world();
        inputs.currencies = Some(crate::inputs::CurrencyMap {
            codes: ["C0", "C1", "C2", "C3"].map(String::from).to_vec(),
            of_country: vec![0, 1, 2, 3],
            periods: vec![
                vec![period("C0", "", "")],
                vec![
                    period("C1", "", "2000-03-01"),
                    period("C0", "2000-03-01", ""),
                ],
                vec![period("C2", "", "")],
                vec![period("C3", "", "")],
            ],
        });
        inputs
    }

    /// A workbench branch runs as the CLI's member of its seed (RFC 0517): built by
    /// `member_sim`, with replay's events on every branch and edits applied as `apply_due` does,
    /// a forked branch reaches the state the CLI's member reaches on the scenario's log, at each
    /// seed, and two seeds reach two states.
    #[test]
    fn a_workbench_branch_is_the_cli_member_of_its_seed() {
        use crate::ensemble::{member_sim, run_member};
        use ceteris_run::ensemble::register_priors;
        let inputs = Arc::new(union_world());
        let base = (EconParams::default(), TradeParams::default());
        let priors = register_priors();
        let branch = |id: &str, parent: Option<(&str, u32)>, edits| Branch {
            id: id.to_string(),
            parent: parent.map(|(p, _)| p.to_string()),
            fork_tick: parent.map(|(_, t)| t),
            edits,
        };
        let on = edit(
            0,
            EditSource::User,
            EditKind::Switch,
            "section.currencies",
            1.0,
        );
        let tariffs = vec![
            edit(3, EditSource::User, EditKind::Policy, "tariff.0.1.0", 0.25),
            edit(3, EditSource::User, EditKind::Policy, "tariff.1.0.1", 0.1),
        ];
        let scenario = Scenario {
            format: ceteris_run::scenario::FORMAT,
            pack_hash: "fixture".into(),
            engine: "test+1".into(),
            start_year: 2000,
            replay: ReplaySel::Policy,
            seeds: vec![3, 4],
            params: Default::default(),
            branches: vec![
                branch("base", None, vec![on]),
                branch("tariff", Some(("base", 1)), tariffs),
            ],
        };
        let log = inputs.scenario_log(&scenario, "tariff").unwrap();
        assert!(log.iter().any(|e| e.source == EditSource::Replay));
        let ticks = 6;
        let state = |seed: u64| {
            let cli = run_member(&inputs, &base, &priors, &log, seed, ticks, |_| ())
                .unwrap()
                .state_hash;
            let dir = tempfile::tempdir().unwrap();
            let store = ChunkStore::open(dir.path().join("cache"), "test+1").unwrap();
            let (i, b, p) = (Arc::clone(&inputs), base.clone(), priors.clone());
            let mut wb = Workbench::new(
                scenario.clone(),
                Seed(seed),
                move |s| member_sim(&i, &b, &p, s.0).unwrap(),
                workbench_apply,
                store,
            )
            .with_replay(inputs.union_entry_edits(scenario.replay).unwrap());
            let bench = wb.at("tariff", ticks).unwrap().state_hash();
            assert_eq!(bench, cli, "seed {seed}");
            bench
        };
        assert_ne!(state(3), state(4));
    }

    /// A scenario's `params` run as tick-0 edits (#1516): the CLI's member and the workbench
    /// branch reach the state a root-branch tick-0 edit of the same targets gives, and not the
    /// state of the scenario without them.
    #[test]
    fn scenario_params_run_as_tick_0_edits_in_the_cli_and_the_workbench() {
        use crate::ensemble::{member_sim, run_member};
        use ceteris_run::ensemble::register_priors;
        let inputs = Arc::new(union_world());
        let base = (EconParams::default(), TradeParams::default());
        let priors = register_priors();
        let scenario = |params: &[(&str, f64)], edits| Scenario {
            format: ceteris_run::scenario::FORMAT,
            pack_hash: "fixture".into(),
            engine: "test+1".into(),
            start_year: 2000,
            replay: ReplaySel::Off,
            seeds: vec![3],
            params: params.iter().map(|&(k, v)| (k.to_string(), v)).collect(),
            branches: vec![Branch {
                id: "main".into(),
                parent: None,
                fork_tick: None,
                edits,
            }],
        };
        let ticks = 6;
        let cli = |s: &Scenario| {
            let log = inputs.scenario_log(s, "main").unwrap();
            run_member(&inputs, &base, &priors, &log, 3, ticks, |_| ())
                .unwrap()
                .state_hash
        };
        let with = scenario(&[("P40", 0.2), ("P08", 2.0)], vec![]);
        let explicit = scenario(
            &[],
            vec![
                edit(0, EditSource::User, EditKind::Param, "econ.sigma_fl", 2.0),
                edit(0, EditSource::User, EditKind::Param, "econ.delta_w", 0.2),
            ],
        );
        let state = cli(&with);
        assert_eq!(state, cli(&explicit));
        assert_ne!(state, cli(&scenario(&[], vec![])));
        let bench = |s: &Scenario| {
            let dir = tempfile::tempdir().unwrap();
            let store = ChunkStore::open(dir.path().join("cache"), "test+1").unwrap();
            let (i, b, p) = (Arc::clone(&inputs), base.clone(), priors.clone());
            let mut wb = Workbench::new(
                s.clone(),
                Seed(3),
                move |s| member_sim(&i, &b, &p, s.0).unwrap(),
                workbench_apply,
                store,
            );
            wb.at("main", ticks).unwrap().state_hash()
        };
        assert_eq!(bench(&with), state);
    }

    /// Replay emits a table's union entry only with its policy family on (ADR 0670): off, the
    /// run holds the 2000 map; on, the entry lands at its month counted from the map's date.
    #[test]
    fn replay_off_applies_no_union_entry() {
        let inputs = union_world();
        for sel in [ReplaySel::Off, ReplaySel::Shocks] {
            assert_eq!(inputs.union_entry_edits(sel).unwrap(), vec![]);
        }
        let on = inputs.union_entry_edits(ReplaySel::Policy).unwrap();
        assert_eq!(
            on,
            vec![edit(
                2,
                EditSource::Replay,
                EditKind::Policy,
                "currency_union.1.0",
                1.0
            )]
        );
        assert_eq!(inputs.union_entry_edits(ReplaySel::All).unwrap(), on);
        let run = |log: &[Edit]| {
            let mut sw = vec![edit(
                0,
                EditSource::User,
                EditKind::Switch,
                "section.currencies",
                1.0,
            )];
            sw.extend_from_slice(log);
            crate::ensemble::run_member(
                &Arc::new(inputs.clone()),
                &(EconParams::default(), TradeParams::default()),
                &[],
                &sw,
                1,
                6,
                |w| w.currencies.as_ref().unwrap().of_country.clone(),
            )
            .unwrap()
            .outcome
        };
        assert_eq!(run(&[]), vec![0, 1, 2, 3]);
        assert_eq!(run(&on), vec![0, 0, 2, 3]);
    }

    #[test]
    fn a_rate_shock_beside_tariffs_at_one_tick_is_applied_one_by_one() {
        let policy = |target: &str, v: f64| edit(3, EditSource::User, EditKind::Policy, target, v);
        let fresh = || {
            let mut w = banked();
            crate::sections::switch(&mut w, "section.monetary", 1.0).unwrap();
            w
        };
        for log in [
            [
                policy("tariff.0.1.0", 0.25),
                policy("rate_shock.0", 0.01),
                policy("tariff.1.0.1", 0.1),
            ],
            [
                policy("rate_shock.0", 0.01),
                policy("tariff.0.1.0", 0.25),
                policy("tariff.1.0.1", 0.1),
            ],
        ] {
            let mut batched = fresh();
            assert_eq!(apply_due(&mut batched, &log, 3), Ok(3));
            let mut single = fresh();
            log.iter()
                .try_for_each(|e| apply_edit(&mut single, e))
                .unwrap();
            assert_eq!(batched.digest(), single.digest());
            assert_eq!(batched.monetary.as_ref().unwrap().shock.unwrap().country, 0);
        }
    }

    #[test]
    fn border_nu_edit_sets_one_good() {
        let mut w = world();
        let nu0 = w.trade().border_nu.clone();
        let e = edit(
            0,
            EditSource::User,
            EditKind::Param,
            "trade.border_nu.2",
            3.0,
        );
        apply_edit(&mut w, &e).unwrap();
        assert_eq!(w.trade().border_nu[2], 3.0);
        for g in (0..nu0.len()).filter(|&g| g != 2) {
            assert_eq!(w.trade().border_nu[g], nu0[g]);
        }
        for bad in [("trade.border_nu.99", 1.0), ("trade.border_nu.2", -1.0)] {
            let e = edit(0, EditSource::User, EditKind::Param, bad.0, bad.1);
            assert!(apply_edit(&mut world(), &e).is_err(), "{bad:?}");
        }
    }

    fn query_edit(tick: u32, query: &str, value: f64) -> Edit {
        Edit {
            op: EditOp::Set,
            query: Some(query.to_string()),
            ..edit(tick, EditSource::User, EditKind::State, "wage", value)
        }
    }

    #[test]
    fn edit_by_query_sets_the_matching_provinces_only() {
        let mut w = world();
        let before = w.wage.clone();
        let cut = w.inputs().provinces.population[0];
        let q = format!("population <= {cut} and country == 0");
        apply_edit(&mut w, &query_edit(0, &q, 9.0)).unwrap();
        let p = &w.inputs().provinces;
        for (i, (&now, &was)) in w.wage.iter().zip(&before).enumerate() {
            let hit = p.population[i] <= cut && p.country[i] == 0;
            assert_eq!(now, if hit { 9.0 } else { was }, "province {i}");
        }
        assert!(w.wage[0] == 9.0);
    }

    #[test]
    fn query_names_unknown_column_error() {
        let mut w = world();
        assert!(matches!(
            apply_edit(&mut w, &query_edit(0, "famine > 0", 1.0)),
            Err(EditError::Query(QueryError::UnknownColumn(_)))
        ));
        let mut policy = query_edit(0, "wage > 0", 1.0);
        policy.kind = EditKind::Policy;
        assert_eq!(apply_edit(&mut w, &policy), Err(EditError::QueryNeedsState));
    }

    #[test]
    fn edit_by_query_replays_to_same_cells_on_replay() {
        // The query reads the live wage column, which the run moves before the edit's tick, so
        // a fork's replay from a snapshot must select the same provinces as a continuous run.
        let branch = |id: &str, parent: Option<(&str, u32)>, edits| Branch {
            id: id.to_string(),
            parent: parent.map(|(p, _)| p.to_string()),
            fork_tick: parent.map(|(_, t)| t),
            edits,
        };
        let q = {
            let w = world();
            let mut wages = w.wage.clone();
            wages.sort_by(f64::total_cmp);
            format!("wage > {}", wages[wages.len() / 2])
        };
        let scenario = Scenario {
            format: ceteris_run::scenario::FORMAT,
            pack_hash: "fixture".into(),
            engine: "test+1".into(),
            start_year: 2000,
            replay: ReplaySel::Off,
            seeds: vec![1],
            params: Default::default(),
            branches: vec![
                branch("base", None, vec![query_edit(14, &q, 0.5)]),
                branch("flat", None, vec![query_edit(14, &q, 0.5)]),
                branch("fork", Some(("base", 12)), vec![query_edit(14, &q, 0.5)]),
            ],
        };
        let dir = tempfile::tempdir().unwrap();
        let store = ChunkStore::open(dir.path().join("cache"), "test+1").unwrap();
        let mut wb = Workbench::new(
            scenario,
            Seed(1),
            |_| {
                EconWorld::sim(
                    Arc::new(small_world()),
                    EconParams::default(),
                    TradeParams::default(),
                )
            },
            workbench_apply,
            store,
        );
        wb.at("base", 18).unwrap();
        let fork = wb.at("fork", 18).unwrap();
        assert_eq!(fork.state_hash(), wb.at("flat", 18).unwrap().state_hash());
    }
}
