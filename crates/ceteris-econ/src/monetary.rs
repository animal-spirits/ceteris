//! Monetary regimes and policy rules of one central bank (P5 Branch B1, spec/09 9.2, ADR 0176,
//! `specs/money/SPEC.md`). Floating rule `i = max(lb, r* + pi + a_pi (pi - pi*) + a_y y)`, asset
//! purchases at the bound, hard-peg defence from reserves, union and dollarized members taking the
//! anchor's rate. Wired into the tick as system 230; the optional HLW neutral-rate filter (B3)
//! updates each floating bank's r* once a year.

use crate::hlw::{HlwParams, NeutralRateFilter, Observation};
use crate::regime_hazard::{Covariates, RegimeClass, TransitionHazards};
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

pub const SNAPSHOT_TAG: u32 = 0x3A6E_6D11;
const HAZARD_TAG: u32 = 0x3A6E_6D02;
const SHOCK_TAG: u32 = 0x3A6E_6D03;
/// P210: half-life in months of a policy-rate shock (ADR 0619).
pub const SHOCK_HALF_LIFE: f64 = 3.0;
const NO_BREAK: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// Neutral real rate; the 2000 value is P35's intercept, later the HLW filter state.
    pub r_star: f64,
    pub a_pi: f64,
    pub a_y: f64,
    pub pi_star: f64,
    /// Effective lower bound on the policy rate.
    pub lower_bound: f64,
}

impl Rule {
    pub fn unconstrained(&self, pi: f64, y_gap: f64) -> f64 {
        self.r_star + pi + self.a_pi * (pi - self.pi_star) + self.a_y * y_gap
    }

    pub fn rate(&self, pi: f64, y_gap: f64) -> f64 {
        self.unconstrained(pi, y_gap).max(self.lower_bound)
    }

    /// Asset-purchase intensity at the bound: how far the rule wants to go below it.
    pub fn purchases(&self, pi: f64, y_gap: f64) -> f64 {
        (self.lower_bound - self.unconstrained(pi, y_gap)).max(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Regime {
    Float(Rule),
    /// Rate defends the anchor's parity from reserves while cover lasts, then the rule floats.
    HardPeg {
        anchor: usize,
        fallback: Rule,
        defence_premium: f64,
    },
    /// Members of a union or dollarized economy take the anchor's rate.
    Follower {
        anchor: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentralBank {
    pub regime: Regime,
    pub short_term_external_debt: f64,
}

impl CentralBank {
    /// Reserve cover `R / short-term external debt`, with `reserves` read from the bank's
    /// reserve account (RFC 0454).
    pub fn cover(&self, reserves: f64) -> f64 {
        reserves / self.short_term_external_debt
    }

    /// Whether `reserves` cover `pressure` of currency outflow, both in numeraire value. A peg
    /// that is not covered floats on its fallback rule; selling what is left is the caller's,
    /// on the ledger. A bank that does not peg always holds.
    pub fn defend(&mut self, pressure: f64, reserves: f64) -> bool {
        let Regime::HardPeg { fallback, .. } = self.regime else {
            return true;
        };
        if reserves >= pressure {
            true
        } else {
            self.regime = Regime::Float(fallback);
            false
        }
    }
}

/// Policy rates of all banks for one tick. `pressure[i]` is bank i's currency outflow as a share of
/// its short-term external debt, which raises a defended peg's rate above the anchor's. A peg or
/// follower takes its anchor's rate, whatever the anchor's regime, so a chain of pegs and
/// followers reaches its floating root; a bank on a chain with no floating root (a cycle) gets 0.
pub fn policy_rates(
    banks: &[CentralBank],
    pi: &[f64],
    y_gap: &[f64],
    pressure: &[f64],
) -> Vec<f64> {
    let mut rate: Vec<Option<f64>> = (0..banks.len())
        .map(|i| match banks[i].regime {
            Regime::Float(rule) => Some(rule.rate(pi[i], y_gap[i])),
            _ => None,
        })
        .collect();
    for _ in 0..banks.len() {
        let mut resolved = false;
        for i in 0..banks.len() {
            if rate[i].is_some() {
                continue;
            }
            rate[i] = match banks[i].regime {
                Regime::HardPeg {
                    anchor,
                    defence_premium,
                    ..
                } => rate[anchor].map(|r| r + defence_premium * pressure[i]),
                Regime::Follower { anchor } => rate[anchor],
                Regime::Float(_) => unreachable!("floats are set"),
            };
            resolved |= rate[i].is_some();
        }
        if !resolved {
            break;
        }
    }
    rate.into_iter().map(|r| r.unwrap_or(0.0)).collect()
}

/// The floating bank at the root of bank `i`'s chain of pegs and followers, `i` itself when it
/// floats or the chain has no floating root.
fn root(banks: &[CentralBank], i: usize) -> usize {
    let mut r = i;
    for _ in 0..banks.len() {
        match banks[r].regime {
            Regime::Float(_) => return r,
            Regime::HardPeg { anchor, .. } | Regime::Follower { anchor } => r = anchor,
        }
    }
    i
}

/// Per-country policy state of system 230: one bank per country and the rate it set last month.
/// Inflation is the annualised log change of its currency area's consumption-weighted buyer price
/// level; the output gap is the log of real value added over potential, value added at
/// natural-rate employment (ADR 0686). The rate carries no premium for FX pressure on a peg
/// (#543); pegs are defended from reserves (`fx.rs`).
#[derive(Clone, Debug, PartialEq)]
pub struct Policy {
    pub banks: Vec<CentralBank>,
    /// Policy rate per country, annual, as of the last step.
    pub rates: Vec<f64>,
    /// Asset-purchase intensity per country at the last step.
    pub purchases: Vec<f64>,
    /// Price level at the previous step and real value added at the first; empty before the
    /// first step.
    pub level: Vec<f64>,
    pub base_output: Vec<f64>,
    /// Steps taken after the baseline step.
    pub months: u32,
    /// One HLW filter per country (B3), empty when off. Every 12th step it re-estimates r* from
    /// the year's log real value added against the first step, inflation and real policy rate, and
    /// writes it into a floating bank's rule.
    pub hlw: Vec<NeutralRateFilter>,
    /// Price level a year ago, for annual inflation; empty before the first step.
    pub year_level: Vec<f64>,
    /// Regime transition hazards (P5 B2), `None` when off.
    pub hazards: Option<RegimeHazards>,
    /// Step index of each bank's last peg break, `u32::MAX` if none; empty when hazards are off.
    pub peg_break_month: Vec<u32>,
    /// A policy-rate shock in force (ADR 0619), `None` when none was edited in.
    pub shock: Option<RateShock>,
}

/// A policy-rate shock (ADR 0619): `size` added to `country`'s rate at the first step after
/// `start`, decaying with half-life [`SHOCK_HALF_LIFE`] months; every bank that takes that
/// country's rate (pegs and followers anchored on it) takes the shocked rate. The rule's own
/// feedback stays in the path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RateShock {
    /// The shocked country.
    pub country: usize,
    /// Annual rate, 0.01 for 100 bp (P209).
    pub size: f64,
    /// `Policy::months` when the shock was edited in.
    pub start: u32,
}

impl RateShock {
    /// The term added at step `months` (before its increment): `size` at the first step after the
    /// edit, halving every [`SHOCK_HALF_LIFE`] steps.
    pub fn term(&self, months: u32) -> f64 {
        self.size * libm::exp2(-f64::from(months - self.start) / SHOCK_HALF_LIFE)
    }
}

/// Monthly regime switching between a hard peg and a free float (ADR 0242 D4). Banks sit in the
/// classes `HardPeg` and `FreeFloat`; the hazards towards the other classes are ignored because
/// the bank has no such regime yet, and followers never switch. A new peg pegs to `anchor`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegimeHazards {
    pub model: TransitionHazards,
    pub anchor: usize,
    pub defence_premium: f64,
}

impl Policy {
    pub fn floating(n_countries: usize, rule: Rule) -> Self {
        let bank = CentralBank {
            regime: Regime::Float(rule),
            short_term_external_debt: 1.0,
        };
        Self::new(vec![bank; n_countries])
    }

    /// Policy with one bank per country; each float starts at its rule's rate at its target
    /// with a zero gap, and pegs and followers at their anchor's, until the first step sets them.
    pub fn new(banks: Vec<CentralBank>) -> Self {
        let n_countries = banks.len();
        let pi: Vec<f64> = banks
            .iter()
            .map(|b| match b.regime {
                Regime::Float(rule) => rule.pi_star,
                _ => 0.0,
            })
            .collect();
        let rates = policy_rates(
            &banks,
            &pi,
            &vec![0.0; n_countries],
            &vec![0.0; n_countries],
        );
        Self {
            banks,
            rates,
            purchases: vec![0.0; n_countries],
            level: Vec::new(),
            base_output: Vec::new(),
            months: 0,
            hlw: Vec::new(),
            year_level: Vec::new(),
            hazards: None,
            peg_break_month: Vec::new(),
            shock: None,
        }
    }

    /// Adds a policy-rate shock of `size` to `country`'s rate from the next step on, replacing
    /// any shock in force.
    pub fn shock(&mut self, country: usize, size: f64) {
        self.shock = Some(RateShock {
            country,
            size,
            start: self.months,
        });
    }

    /// Switches the monthly regime hazards on.
    pub fn with_hazards(mut self, hazards: RegimeHazards) -> Self {
        self.peg_break_month = vec![NO_BREAK; self.banks.len()];
        self.hazards = Some(hazards);
        self
    }

    /// One month of regime hazards after [`Policy::step`], with `u[c]` the uniform draw of country
    /// c. Covariates are inflation over the last year (not 24 months), reserve cover and a peg
    /// break within 24 months; log income and the anchor trade share enter as zero until the pack
    /// supplies them. `reserves[c]` is country c's bank's reserves in numeraire value. Returns
    /// the switches applied, `(country, class switched to)` in country order: a drawn class the
    /// bank has no regime for, or a peg to an anchor that does not float, changes nothing and is
    /// not returned. Does nothing before the baseline step.
    pub fn switch_regimes(&mut self, u: &[f64], reserves: &[f64]) -> Vec<(usize, RegimeClass)> {
        let mut switched = Vec::new();
        let Some(h) = self.hazards else {
            return switched;
        };
        if self.level.is_empty() || self.year_level.is_empty() {
            return switched;
        }
        assert_eq!(u.len(), reserves.len());
        for (c, &u) in u.iter().enumerate() {
            let bank = self.banks[c];
            let from = match bank.regime {
                Regime::HardPeg { .. } => RegimeClass::HardPeg,
                Regime::Float(_) => RegimeClass::FreeFloat,
                Regime::Follower { .. } => continue,
            };
            let broke = self.peg_break_month[c];
            let cov = Covariates {
                inflation_24m: libm::log(self.level[c] / self.year_level[c]),
                reserve_cover: bank.cover(reserves[c]),
                recent_peg_break: f64::from(broke != NO_BREAK && self.months - broke < 24),
                log_income: 0.0,
                anchor_trade_share: 0.0,
            };
            match (from, h.model.step(from, &cov, u)) {
                (RegimeClass::HardPeg, RegimeClass::FreeFloat) => {
                    if let Regime::HardPeg { fallback, .. } = bank.regime {
                        self.banks[c].regime = Regime::Float(fallback);
                        self.peg_break_month[c] = self.months;
                        switched.push((c, RegimeClass::FreeFloat));
                    }
                }
                (RegimeClass::FreeFloat, RegimeClass::HardPeg)
                    if c != h.anchor && matches!(self.banks[h.anchor].regime, Regime::Float(_)) =>
                {
                    if let Regime::Float(rule) = bank.regime {
                        self.banks[c].regime = Regime::HardPeg {
                            anchor: h.anchor,
                            fallback: rule,
                            defence_premium: h.defence_premium,
                        };
                        if let Some(f) = self.hlw.get_mut(c) {
                            *f = f.clone().freeze();
                        }
                        switched.push((c, RegimeClass::HardPeg));
                    }
                }
                _ => {}
            }
        }
        switched
    }

    /// Switches the annual HLW neutral-rate update on for floating banks; others keep a frozen
    /// filter, a peg's at its fallback rule so that it restarts there if the peg breaks. `g0` is
    /// the starting trend growth.
    pub fn with_hlw(mut self, params: HlwParams, g0: f64) -> Self {
        let start = |rule: Rule| {
            let flat = Observation {
                y: 0.0,
                pi: rule.pi_star,
                r: rule.r_star,
            };
            NeutralRateFilter::new(params, rule.r_star, g0, flat, flat)
        };
        self.hlw = self
            .banks
            .iter()
            .map(|b| match b.regime {
                Regime::Float(rule) => start(rule),
                Regime::HardPeg { fallback, .. } => start(fallback).freeze(),
                Regime::Follower { .. } => NeutralRateFilter::frozen(params, 0.0),
            })
            .collect();
        self
    }

    /// Whether country `c`'s bank sets the rate it applies: a peg or a follower takes its
    /// anchor's.
    pub fn sets_its_rate(&self, c: usize) -> bool {
        matches!(self.banks[c].regime, Regime::Float(_))
    }

    /// Restates country `c`'s remembered levels when its currency area changes membership: those
    /// of `prior` times how its observed price `level` and real `output` moved with the change, so
    /// the next step reads no inflation or growth from it.
    pub(crate) fn retake(&mut self, c: usize, prior: &Self, level: f64, output: f64) {
        for (now, was, by) in [
            (&mut self.level, &prior.level, level),
            (&mut self.year_level, &prior.year_level, level),
            (&mut self.base_output, &prior.base_output, output),
        ] {
            if let (Some(now), Some(was)) = (now.get_mut(c), was.get(c)) {
                *now = was * by;
            }
        }
    }

    /// One month: sets every bank's rate from `price_level`, real value added `output` and its
    /// `potential`, each per country as its bank observes it (its currency area's).
    pub fn step(&mut self, price_level: &[f64], output: &[f64], potential: &[f64]) {
        let n = self.banks.len();
        if self.level.is_empty() {
            self.level = price_level.to_vec();
            self.base_output = output.to_vec();
            self.year_level = price_level.to_vec();
            return;
        }
        let pi: Vec<f64> = (0..n)
            .map(|c| 12.0 * libm::log(price_level[c] / self.level[c]))
            .collect();
        let y_gap: Vec<f64> = (0..n)
            .map(|c| libm::log(output[c] / potential[c]))
            .collect();
        self.rates = policy_rates(&self.banks, &pi, &y_gap, &vec![0.0; n]);
        if let Some(shock) = self.shock {
            let term = shock.term(self.months);
            // the shock moves the source's rule, so it stays at or above that rule's lower bound
            let floor = match self.banks[shock.country].regime {
                Regime::Float(rule) => rule.lower_bound,
                _ => f64::NEG_INFINITY,
            };
            for (c, rate) in self.rates.iter_mut().enumerate() {
                if root(&self.banks, c) == shock.country {
                    *rate = (*rate + term).max(floor);
                }
            }
        }
        self.purchases = (0..n)
            .map(|c| match self.banks[c].regime {
                Regime::Float(rule) => rule.purchases(pi[c], y_gap[c]),
                _ => 0.0,
            })
            .collect();
        self.level = price_level.to_vec();
        self.months += 1;
        if !self.hlw.is_empty() && self.months.is_multiple_of(12) {
            for c in 0..n {
                let pi = libm::log(price_level[c] / self.year_level[c]);
                let obs = Observation {
                    y: libm::log(output[c] / self.base_output[c]),
                    pi,
                    r: self.rates[c] - pi,
                };
                let filter = &mut self.hlw[c];
                match &mut self.banks[c].regime {
                    Regime::Float(rule) if filter.is_frozen() => filter.restart(rule.r_star, obs),
                    Regime::Float(rule) => rule.r_star = filter.update(obs),
                    _ => {
                        filter.update(obs);
                    }
                }
            }
            self.year_level = price_level.to_vec();
        }
    }

    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        let rule = |r: &Rule| [r.r_star, r.a_pi, r.a_y, r.pi_star, r.lower_bound];
        let mut bank = Vec::new();
        for b in &self.banks {
            let (kind, anchor, premium, active, fallback) = match b.regime {
                Regime::Float(r) => (0.0, 0, 0.0, rule(&r), [0.0; 5]),
                Regime::HardPeg {
                    anchor,
                    fallback,
                    defence_premium,
                } => (1.0, anchor, defence_premium, [0.0; 5], rule(&fallback)),
                Regime::Follower { anchor } => (2.0, anchor, 0.0, [0.0; 5], [0.0; 5]),
            };
            bank.extend([kind, anchor as f64, premium]);
            bank.extend(active);
            bank.extend(fallback);
            bank.push(b.short_term_external_debt);
        }
        e.f64s(&bank);
        e.f64s(&self.rates);
        e.f64s(&self.purchases);
        e.f64s(&self.level);
        e.f64s(&self.base_output);
        e.u32(self.months);
        e.f64s(&self.year_level);
        e.f64s(&self.hlw.iter().flat_map(|f| f.encode()).collect::<Vec<_>>());
        if let Some(h) = &self.hazards {
            e.u32(HAZARD_TAG);
            let mut v = vec![h.model.scale, h.anchor as f64, h.defence_premium];
            v.extend(h.model.beta.iter().flatten());
            e.f64s(&v);
            e.u32s(&self.peg_break_month);
        }
        if let Some(k) = &self.shock {
            e.u32(SHOCK_TAG);
            e.f64s(&[k.country as f64, k.size]);
            e.u32(k.start);
        }
    }

    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("monetary section tag".into()));
        }
        let bank = d.f64s()?;
        let rule = |s: &[f64]| Rule {
            r_star: s[0],
            a_pi: s[1],
            a_y: s[2],
            pi_star: s[3],
            lower_bound: s[4],
        };
        let banks = bank
            .as_chunks::<14>()
            .0
            .iter()
            .map(|b| CentralBank {
                regime: match b[0] as u8 {
                    0 => Regime::Float(rule(&b[3..8])),
                    1 => Regime::HardPeg {
                        anchor: b[1] as usize,
                        fallback: rule(&b[8..13]),
                        defence_premium: b[2],
                    },
                    _ => Regime::Follower {
                        anchor: b[1] as usize,
                    },
                },
                short_term_external_debt: b[13],
            })
            .collect();
        let rates = d.f64s()?;
        let purchases = d.f64s()?;
        let level = d.f64s()?;
        let base_output = d.f64s()?;
        let months = d.u32()?;
        let year_level = d.f64s()?;
        let hlw = d
            .f64s()?
            .as_chunks::<{ NeutralRateFilter::ENCODED_LEN }>()
            .0
            .iter()
            .map(|c| NeutralRateFilter::decode(c))
            .collect();
        let (hazards, peg_break_month) = if d.peek_count() != Ok(HAZARD_TAG as usize) {
            (None, Vec::new())
        } else {
            if d.u32()? != HAZARD_TAG {
                return Err(DecodeError("monetary hazard tag".into()));
            }
            let v = d.f64s()?;
            let mut beta = [[0.0; 6]; 4];
            for (row, c) in beta.iter_mut().zip(v[3..].chunks(6)) {
                row.copy_from_slice(c);
            }
            let h = RegimeHazards {
                model: TransitionHazards { scale: v[0], beta },
                anchor: v[1] as usize,
                defence_premium: v[2],
            };
            (Some(h), d.u32s()?)
        };
        let shock = if d.peek_count() != Ok(SHOCK_TAG as usize) {
            None
        } else {
            if d.u32()? != SHOCK_TAG {
                return Err(DecodeError("monetary shock tag".into()));
            }
            let v = d.f64s()?;
            Some(RateShock {
                country: v[0] as usize,
                size: v[1],
                start: d.u32()?,
            })
        };
        Ok(Self {
            banks,
            rates,
            purchases,
            level,
            base_output,
            months,
            hlw,
            year_level,
            hazards,
            peg_break_month,
            shock,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule() -> Rule {
        Rule {
            r_star: 0.02,
            a_pi: 0.5,
            a_y: 0.5,
            pi_star: 0.02,
            lower_bound: 0.0,
        }
    }

    // Illustrative values, as in `hlw`'s tests.
    fn hlw_params() -> HlwParams {
        HlwParams {
            a1: 1.0,
            a2: -0.2,
            a_r: -0.3,
            b_pi: 0.7,
            b_y: 0.1,
            c: 1.0,
            sigma_y_gap: 0.005,
            sigma_pi: 0.005,
            sigma_y_star: 0.004,
            sigma_g: 0.0005,
            sigma_z: 0.0015,
        }
    }

    #[test]
    fn rule_at_target_sets_neutral_nominal_rate() {
        assert!((rule().rate(0.02, 0.0) - 0.04).abs() < 1e-15);
    }

    #[test]
    fn rate_rises_more_than_one_for_one_with_inflation() {
        let r = rule();
        assert!(r.rate(0.06, 0.0) - r.rate(0.02, 0.0) > 0.04);
    }

    #[test]
    fn asset_purchases_start_at_the_lower_bound() {
        let r = rule();
        assert_eq!(r.purchases(0.02, 0.0), 0.0);
        assert!(r.purchases(-0.02, -0.06) > 0.0);
        assert_eq!(r.rate(-0.02, -0.06), r.lower_bound);
    }

    #[test]
    fn peg_defends_while_reserves_cover_the_pressure() {
        let mut peg = CentralBank {
            regime: Regime::HardPeg {
                anchor: 0,
                fallback: rule(),
                defence_premium: 0.5,
            },
            short_term_external_debt: 80.0,
        };
        assert_eq!(peg.cover(20.0), 0.25);
        assert!(peg.defend(20.0, 20.0));
        assert!(peg.defend(-5.0, 0.0), "an inflow is always met");
        assert!(matches!(peg.regime, Regime::HardPeg { .. }));
        assert!(!peg.defend(30.0, 20.0));
        assert_eq!(peg.regime, Regime::Float(rule()));
    }

    #[test]
    fn defended_peg_pays_a_premium_over_the_anchor() {
        let anchor = CentralBank {
            regime: Regime::Float(rule()),
            short_term_external_debt: 1.0,
        };
        let peg = CentralBank {
            regime: Regime::HardPeg {
                anchor: 0,
                fallback: rule(),
                defence_premium: 0.5,
            },
            short_term_external_debt: 5.0,
        };
        let i = policy_rates(&[anchor, peg], &[0.02, 0.0], &[0.0, 0.0], &[0.0, 0.1]);
        assert!((i[1] - i[0] - 0.05).abs() < 1e-15);
    }

    #[test]
    fn union_members_share_one_rate() {
        let ecb = CentralBank {
            regime: Regime::Float(rule()),
            short_term_external_debt: 1.0,
        };
        let member = CentralBank {
            regime: Regime::Follower { anchor: 0 },
            short_term_external_debt: 1.0,
        };
        let i = policy_rates(
            &[ecb, member, member],
            &[0.03, -0.05, 0.10],
            &[0.01, -0.04, 0.05],
            &[0.0; 3],
        );
        assert_eq!(i[0], i[1]);
        assert_eq!(i[0], i[2]);
    }

    /// A follower of a peg takes the peg's rate and a follower of a follower the root's; a
    /// chain with no floating root gets 0 (#1305).
    #[test]
    fn chains_of_pegs_and_followers_reach_their_floating_root() {
        let bank = |regime| CentralBank {
            regime,
            short_term_external_debt: 1.0,
        };
        let banks = [
            bank(Regime::Float(rule())),
            bank(Regime::HardPeg {
                anchor: 0,
                fallback: rule(),
                defence_premium: 0.5,
            }),
            bank(Regime::Follower { anchor: 1 }),
            bank(Regime::Follower { anchor: 2 }),
            bank(Regime::Follower { anchor: 5 }),
            bank(Regime::Follower { anchor: 4 }),
        ];
        let i = policy_rates(
            &banks,
            &[0.03; 6],
            &[0.01; 6],
            &[0.0, 0.1, 0.0, 0.0, 0.0, 0.0],
        );
        assert!(i[0] > 0.0);
        assert_eq!(i[1], i[0] + 0.05);
        assert_eq!(i[2], i[1]);
        assert_eq!(i[3], i[1]);
        assert_eq!((i[4], i[5]), (0.0, 0.0));
    }

    /// A shock to a floating bank reaches every bank on its chains, not only its direct
    /// followers (#1305).
    #[test]
    fn a_rate_shock_reaches_followers_of_followers() {
        let mut p = Policy::floating(3, rule());
        p.banks[1].regime = Regime::Follower { anchor: 0 };
        p.banks[2].regime = Regime::Follower { anchor: 1 };
        let (level, jobs) = (vec![1.0; 3], vec![1.0; 3]);
        p.step(&level, &jobs, &jobs);
        p.shock(0, 0.01);
        p.step(&level, &jobs, &jobs);
        assert!(p.rates[0] > rule().rate(0.0, 0.0));
        assert_eq!(p.rates[1], p.rates[0]);
        assert_eq!(p.rates[2], p.rates[0]);
    }

    /// Countries 0 and 2 float, 1 follows 0. A shock to 0 adds P209 at the first step after the
    /// edit and halves every P210 months, reaches the follower and leaves country 2 alone.
    #[test]
    fn a_rate_shock_decays_with_its_half_life_and_reaches_followers() {
        let run = |shocked: bool| {
            let mut p = Policy::floating(3, rule());
            p.banks[1].regime = Regime::Follower { anchor: 0 };
            let (level, jobs) = (vec![1.0; 3], vec![1.0; 3]);
            p.step(&level, &jobs, &jobs);
            if shocked {
                p.shock(0, 0.01);
            }
            (0..7)
                .map(|_| {
                    p.step(&level, &jobs, &jobs);
                    p.rates.clone()
                })
                .collect::<Vec<_>>()
        };
        let (base, hit) = (run(false), run(true));
        for (h, (b, s)) in base.iter().zip(&hit).enumerate() {
            let want = 0.01 * libm::exp2(-(h as f64) / SHOCK_HALF_LIFE);
            assert!((s[0] - b[0] - want).abs() < 1e-15, "h {h}");
            assert_eq!(s[1], s[0]);
            assert_eq!(s[2], b[2]);
        }
        assert!((hit[3][0] - base[3][0] - 0.005).abs() < 1e-15);
    }

    #[test]
    fn a_cut_shock_stops_at_the_rule_lower_bound() {
        let mut p = Policy::floating(2, rule());
        p.step(&[1.0; 2], &[1.0; 2], &[1.0; 2]);
        let base = p.rates[0];
        p.shock(0, -(base + 1.0));
        p.step(&[1.0; 2], &[1.0; 2], &[1.0; 2]);
        assert_eq!(p.rates[0], rule().lower_bound);
    }

    /// Bank 1 pegs to 0 when the filter starts and breaks in the first year. Its fallback rule
    /// keeps its r* across the next annual update, where the filter restarts there, and then
    /// learns from the observations (#1308).
    #[test]
    fn a_broken_peg_restarts_its_filter_at_the_fallback_r_star() {
        let mut p = Policy::floating(2, rule());
        p.banks[1].regime = Regime::HardPeg {
            anchor: 0,
            fallback: rule(),
            defence_premium: 0.0,
        };
        let mut p = p.with_hlw(hlw_params(), 0.02);
        let r_star = |p: &Policy| match p.banks[1].regime {
            Regime::Float(r) => r.r_star,
            _ => unreachable!(),
        };
        let jobs = [1.0, 0.97];
        let mut level = vec![1.0; 2];
        p.step(&level, &jobs, &jobs);
        p.banks[1].regime = Regime::Float(rule());
        let mut year = || {
            for _ in 0..12 {
                level[1] *= 1.004;
                p.step(&level, &jobs, &jobs);
            }
            (r_star(&p), p.hlw[1].is_frozen())
        };
        assert_eq!(year(), (rule().r_star, false));
        assert_ne!(year().0, rule().r_star);
    }

    /// A float that pegs freezes its filter, so a later break restarts it (#1308).
    #[test]
    fn a_new_peg_freezes_its_filter() {
        use crate::regime_hazard::TransitionHazards;
        let mut beta = [[-20.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 4];
        beta[0][0] = 5.0;
        let mut p = Policy::floating(2, rule())
            .with_hlw(hlw_params(), 0.02)
            .with_hazards(RegimeHazards {
                model: TransitionHazards { scale: 1.0, beta },
                anchor: 0,
                defence_premium: 0.0,
            });
        p.step(&[1.0; 2], &[1.0; 2], &[1.0; 2]);
        assert_eq!(
            p.switch_regimes(&[0.0; 2], &[1.0; 2]),
            [(1, RegimeClass::HardPeg)]
        );
        assert!(matches!(
            p.banks[1].regime,
            Regime::HardPeg { anchor: 0, .. }
        ));
        assert_eq!((p.hlw[0].is_frozen(), p.hlw[1].is_frozen()), (false, true));
    }

    #[test]
    fn a_rate_shock_survives_a_snapshot() {
        let mut p = Policy::floating(2, rule());
        p.step(&[1.0; 2], &[1.0; 2], &[1.0; 2]);
        let mut e = Encoder::default();
        p.encode(&mut e);
        let plain = e.into_bytes();
        p.shock(1, 0.01);
        let mut e = Encoder::default();
        p.encode(&mut e);
        let bytes = e.into_bytes();
        let back = Policy::decode(&mut Decoder::new(&bytes)).unwrap();
        assert_eq!(back, p);
        assert_eq!(&bytes[..plain.len()], &plain[..]);
    }
}
