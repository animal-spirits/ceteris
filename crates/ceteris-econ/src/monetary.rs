//! Monetary regimes and policy rules of one central bank (P5 Branch B1, spec/09 9.2, ADR 0176,
//! `specs/money/SPEC.md`). Floating rule `i = max(lb, r* + pi + a_pi (pi - pi*) + a_y y)`, asset
//! purchases at the bound, hard-peg defence from reserves, union and dollarized members taking the
//! anchor's rate. Wired into the tick as system 230; the optional HLW neutral-rate filter (B3)
//! updates each floating bank's r* once a year.

use crate::hlw::{Estimate, NeutralRateFilter, Observation};
use crate::regime_hazard::{Covariates, RegimeClass, TransitionHazards};
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F2D;

/// P269, the part of last quarter's distance between a bank's rate and its rule's that the rate keeps: 0.79 and 0.83 in the
/// United States (Clarida, Gali and Gertler 2000; Coibion and Gorodnichenko 2012; RFC 0632).
pub const SMOOTHING: f64 = 0.81;
/// P342, the part of a pegged bank's rate that is its anchor's: the mean over the pegs of 134 countries, 1973 to 2011, of how much of a
/// change in the base country's rate they take over (Klein and Shambaugh 2013, table 3; RFC 0701).
pub const ANCHOR_SHARE: f64 = 0.47;
const HAZARD_TAG: u32 = 0x3A6E_6D02;
const SHOCK_TAG: u32 = 0x3A6E_6D03;
const OWN_RATES_TAG: u32 = 0x3A6E_6D04;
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
    /// Takes the anchor's rate and defends its parity from reserves while cover lasts, then the rule floats.
    HardPeg {
        anchor: usize,
        fallback: Rule,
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

/// Policy rates of all banks for one tick. A peg or
/// follower takes its anchor's rate, whatever the anchor's regime, so a chain of pegs and
/// followers reaches its floating root; a bank on a chain with no floating root (a cycle) gets 0.
pub fn policy_rates(banks: &[CentralBank], pi: &[f64], y_gap: &[f64]) -> Vec<f64> {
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
                Regime::HardPeg { anchor, .. } | Regime::Follower { anchor } => rate[anchor],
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

/// The trend of bank `i`'s price level, a year: the target of the rule that sets its rate, 0 where followers
/// only follow each other. The model's prices are measured against it (ADR 0243, RFC 0606), so prices at rest
/// are inflation at the target.
fn trend(banks: &[CentralBank], i: usize) -> f64 {
    match banks[root(banks, i)].regime {
        Regime::Float(rule) => rule.pi_star,
        _ => 0.0,
    }
}

/// Per-country policy state of system 230: one bank per country and the rate it set last month.
/// Inflation is the trend its prices are measured against plus the log change over a year of its currency
/// area's consumption-weighted buyer price level; the output gap is the log of real value added over potential, value added at
/// natural-rate employment (ADR 0686). A peg takes its anchor's rate and
/// is defended from reserves (`fx.rs`, ADR 1060).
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
    /// One HLW filter per country (B3), empty when off. Every 12th step it runs the last year's
    /// four quarters and writes the r* of the fourth into a floating bank's rule (ADR 0875).
    pub hlw: Vec<NeutralRateFilter>,
    /// Each country's quarterly aggregates for its filter, empty when the filters are off or
    /// before the first step.
    pub quarters: Vec<Quarters>,
    /// Each bank's price levels of the twelve months before `level`, as a ring: after a step,
    /// slot `(months - 1) % 12` holds the level a year before `level`. Before the run prices were
    /// on their trend (RFCs 0595, 0606), so at the first level. Empty before the first step.
    pub past: Vec<[f64; 12]>,
    /// Regime transition hazards (P5 B2), `None` when off.
    pub hazards: Option<RegimeHazards>,
    /// Step index of each bank's last peg break, `u32::MAX` if none; empty when hazards are off.
    pub peg_break_month: Vec<u32>,
    /// What each country's currency is worth in its anchor's while it pegs: 1 from the opening, the rate of the day for a peg that
    /// begins later. Empty when hazards are off.
    pub pegged_at: Vec<f64>,
    /// How far each country's rate, less a shock in force, stands above its bank's rule at the last step (RFC 0632).
    pub lag: Vec<f64>,
    /// A policy-rate shock in force (ADR 0619), `None` when none was edited in.
    pub shock: Option<RateShock>,
    /// Whether a pegged bank sets part of its rate itself ([`ANCHOR_SHARE`], `section.own_rates`).
    pub own_rates: bool,
}

/// One bank's quarterly aggregates of its monthly series (ADR 0876): the quarter in progress, the
/// last quarter's mean price level, the inflation of the three quarters before the one in
/// progress, the last one first, and this year's quarters closed so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quarters {
    output: f64,
    price: f64,
    rate: f64,
    last_price: f64,
    pi: [f64; 3],
    year: [Observation; 4],
}

impl Quarters {
    const ENCODED_LEN: usize = 19;

    /// Before the first month, whose price level is `level`: 1999's prices on their `trend` (ADR 0882).
    fn new(level: f64, trend: f64) -> Self {
        Self {
            last_price: level,
            pi: [trend; 3],
            ..Self::default()
        }
    }

    /// Its price levels times `r`, in a new unit.
    pub(crate) fn restate(&mut self, r: f64) {
        self.price *= r;
        self.last_price *= r;
    }

    /// Adds month `month` of the year (0 to 11); the third of a quarter closes it, its output
    /// against `base` and its inflation on top of `trend`.
    fn record(&mut self, month: usize, [output, price, rate]: [f64; 3], base: f64, trend: f64) {
        self.output += output;
        self.price += price;
        self.rate += rate;
        if month % 3 != 2 {
            return;
        }
        let price = self.price / 3.0;
        let pi = trend + 4.0 * libm::log(price / self.last_price);
        let expected = (pi + self.pi.iter().sum::<f64>()) / 4.0;
        self.year[month / 3] = Observation {
            y: libm::log(self.output / 3.0 / base),
            pi,
            r: self.rate / 3.0 - expected,
        };
        self.pi = [pi, self.pi[0], self.pi[1]];
        self.last_price = price;
        (self.output, self.price, self.rate) = (0.0, 0.0, 0.0);
    }

    fn encode(&self) -> [f64; Self::ENCODED_LEN] {
        let mut v = [0.0; Self::ENCODED_LEN];
        v[..4].copy_from_slice(&[self.output, self.price, self.rate, self.last_price]);
        v[4..7].copy_from_slice(&self.pi);
        for (v, o) in v[7..].as_chunks_mut::<3>().0.iter_mut().zip(&self.year) {
            *v = [o.y, o.pi, o.r];
        }
        v
    }

    fn decode(v: &[f64; Self::ENCODED_LEN]) -> Self {
        Self {
            output: v[0],
            price: v[1],
            rate: v[2],
            last_price: v[3],
            pi: [v[4], v[5], v[6]],
            year: std::array::from_fn(|q| Observation {
                y: v[7 + 3 * q],
                pi: v[8 + 3 * q],
                r: v[9 + 3 * q],
            }),
        }
    }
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
/// the bank has no such regime yet, and followers never switch.
#[derive(Clone, Debug, PartialEq)]
pub struct RegimeHazards {
    pub model: TransitionHazards,
    /// The country whose bank each country's pegs to when it pegs, [`NO_ANCHOR`] where it never does.
    pub anchors: Vec<usize>,
}

/// The anchor of a bank that never pegs.
pub const NO_ANCHOR: usize = u32::MAX as usize;

/// P348, how many years a peg lasts on average: pegs of all countries, 1975 to 2001, by the classes that the pack has (Husain, Mody
/// and Rogoff 2005, table 1; RFC 0705).
pub const PEG_YEARS: f64 = 23.2;

/// P349, how many years a bank that left its peg floats on average: P348 times the chance that a peg ends in a year over that of a
/// float to become one, 18.43 and 16.76% (Klein and Shambaugh 2008, table 4; RFC 0705).
pub const FLOAT_YEARS: f64 = 25.5;

impl RegimeHazards {
    /// Pegs that last [`PEG_YEARS`] and floats that last [`FLOAT_YEARS`] on average, for the banks of `policy` that peg now.
    pub fn of_pegs(policy: &Policy) -> Self {
        let never = [f64::NEG_INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut beta = [never; 4];
        beta[RegimeClass::HardPeg.index()][0] = -libm::log(12.0 * FLOAT_YEARS);
        beta[RegimeClass::FreeFloat.index()][0] = -libm::log(12.0 * PEG_YEARS);
        let anchors = (policy.banks.iter())
            .map(|b| match b.regime {
                Regime::HardPeg { anchor, .. } => anchor,
                _ => NO_ANCHOR,
            })
            .collect();
        Self {
            model: TransitionHazards { scale: 1.0, beta },
            anchors,
        }
    }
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
        let rates = policy_rates(&banks, &pi, &vec![0.0; n_countries]);
        Self {
            banks,
            rates,
            purchases: vec![0.0; n_countries],
            level: Vec::new(),
            base_output: Vec::new(),
            months: 0,
            hlw: Vec::new(),
            quarters: Vec::new(),
            past: Vec::new(),
            hazards: None,
            pegged_at: Vec::new(),
            peg_break_month: Vec::new(),
            lag: vec![0.0; n_countries],
            shock: None,
            own_rates: false,
        }
    }

    /// The part of `country`'s last rate that is a shock to the rule that sets it, 0 without one.
    pub fn surprise(&self, country: usize) -> f64 {
        self.shock
            .filter(|s| s.country == root(&self.banks, country) && self.months > s.start)
            .map_or(0.0, |s| {
                let share = match self.banks[self.setter(country)].regime {
                    Regime::HardPeg { .. } => ANCHOR_SHARE,
                    _ => 1.0,
                };
                share * s.term(self.months - 1)
            })
    }

    /// The bank whose rate country `c` has: with `own_rates` that of the pegged bank whose currency it shares, else the floating
    /// one that its chain ends at.
    fn setter(&self, c: usize) -> usize {
        let mut bank = c;
        for _ in 0..self.banks.len() {
            match self.banks[bank].regime {
                Regime::HardPeg { .. } if self.own_rates => return bank,
                Regime::Float(_) => return bank,
                Regime::HardPeg { anchor, .. } | Regime::Follower { anchor } => bank = anchor,
            }
        }
        c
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

    /// What country `c`'s currency is worth in its anchor's while it pegs.
    pub fn parity(&self, c: usize) -> f64 {
        self.pegged_at.get(c).copied().unwrap_or(1.0)
    }

    /// Whether country `c`'s bank gave up its peg by chance since the last step.
    pub fn just_left_peg(&self, c: usize) -> bool {
        self.peg_break_month.get(c) == Some(&self.months)
    }

    /// Hands what `country` keeps on pegs to `heir`, whose currency is worth `1 / r` of its own, when it enters a currency union: the
    /// banks that peg to it, or would, turn to the heir.
    pub(crate) fn hand_on_pegs(&mut self, country: usize, heir: usize, r: f64) {
        let Some(h) = &mut self.hazards else {
            return;
        };
        let turned = |a: usize| if a == country { heir } else { a };
        for (k, a) in h.anchors.iter_mut().enumerate() {
            if *a == country && k != heir {
                self.pegged_at[k] *= r;
            }
            *a = turned(*a);
        }
        if h.anchors[heir] == heir {
            h.anchors[heir] = h.anchors[country];
            self.pegged_at[heir] = self.pegged_at[country] / r;
        }
        if h.anchors[heir] == heir {
            h.anchors[heir] = NO_ANCHOR;
        }
        h.anchors[country] = NO_ANCHOR;
    }

    /// Restates what pegs are worth where the currency of the countries that `dropped` names is replaced by one worth `old` of its units.
    pub(crate) fn restate_pegs(&mut self, dropped: impl Fn(usize) -> bool, old: f64) {
        let Some(h) = &self.hazards else {
            return;
        };
        for (k, &a) in h.anchors.iter().enumerate() {
            if dropped(k) {
                self.pegged_at[k] *= old;
            }
            if a != NO_ANCHOR && dropped(a) {
                self.pegged_at[k] /= old;
            }
        }
    }

    /// Switches the monthly regime hazards on.
    pub fn with_hazards(mut self, hazards: RegimeHazards) -> Self {
        self.open_hazards(hazards);
        self
    }

    /// As [`Policy::with_hazards`], on a policy that runs.
    pub fn open_hazards(&mut self, hazards: RegimeHazards) {
        assert_eq!(hazards.anchors.len(), self.banks.len());
        self.peg_break_month = vec![NO_BREAK; self.banks.len()];
        self.pegged_at = vec![1.0; self.banks.len()];
        self.hazards = Some(hazards);
    }

    /// Switches the regime hazards off: every bank keeps the regime that it has, and a peg what it is worth.
    pub fn close_hazards(&mut self) {
        if self.pegged_at.iter().all(|&x| x == 1.0) {
            self.hazards = None;
            self.pegged_at.clear();
            self.peg_break_month.clear();
        } else if let Some(h) = &mut self.hazards {
            h.model.scale = 0.0;
        }
    }

    /// One month of regime hazards after [`Policy::step`], with `u[c]` the uniform draw of country
    /// c. Covariates are inflation over the last year (not 24 months), reserve cover and a peg
    /// break within 24 months; log income and the anchor trade share enter as zero until the pack
    /// supplies them. `reserves[c]` is country c's bank's reserves in numeraire value. Returns
    /// the switches applied, `(country, class switched to)` in country order: a drawn class the
    /// bank has no regime for, or a peg to an anchor that does not float, changes nothing and is
    /// not returned. Does nothing before the baseline step.
    pub fn switch_regimes(
        &mut self,
        u: &[f64],
        reserves: &[f64],
        e: &[f64],
    ) -> Vec<(usize, RegimeClass)> {
        let mut switched = Vec::new();
        let Some(h) = self.hazards.clone() else {
            return switched;
        };
        if self.level.is_empty() {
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
            let year_ago = self.past[c][(self.months as usize + 11) % 12];
            let cov = Covariates {
                inflation_24m: self.trend(c) + libm::log(self.level[c] / year_ago),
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
                    if h.anchors[c] != NO_ANCHOR
                        && matches!(self.banks[h.anchors[c]].regime, Regime::Float(_)) =>
                {
                    if let Regime::Float(rule) = bank.regime {
                        self.banks[c].regime = Regime::HardPeg {
                            anchor: h.anchors[c],
                            fallback: rule,
                        };
                        self.pegged_at[c] = e[c] / e[h.anchors[c]];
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

    /// Switches the annual HLW neutral-rate update on for floating banks, before the first step,
    /// each country's bank from its own `estimates` (ADR 0877); others keep a frozen filter, a
    /// peg's at its fallback rule so that it restarts there if the peg breaks. The quarters
    /// before the first read inflation at the target, the real rate at r* (ADR 0882) and output
    /// back from the first month at the trend growth `g0`, 1999Q4's middle two months before it
    /// (ADR 0969).
    pub fn with_hlw(mut self, estimates: &[Estimate]) -> Self {
        assert_eq!(
            estimates.len(),
            self.banks.len(),
            "one estimate per country"
        );
        assert!(self.level.is_empty(), "the filters start with the run");
        let start = |estimate: &Estimate, rule: Rule| {
            let past = std::array::from_fn(|k| Observation {
                y: -estimate.g0 * (2 + 3 * k) as f64 / 12.0,
                pi: rule.pi_star,
                r: rule.r_star,
            });
            NeutralRateFilter::new(estimate, rule.r_star, &past)
        };
        self.hlw = self
            .banks
            .iter()
            .zip(estimates)
            .map(|(b, e)| match b.regime {
                Regime::Float(rule) => start(e, rule),
                Regime::HardPeg { fallback, .. } => start(e, fallback).freeze(),
                Regime::Follower { .. } => NeutralRateFilter::frozen(e, 0.0),
            })
            .collect();
        self
    }

    /// The yearly trend that country `c`'s prices are measured against ([`trend`]).
    pub fn trend(&self, c: usize) -> f64 {
        trend(&self.banks, c)
    }

    /// Inflation in country `c`'s currency area over the twelve months to the last step, as its bank reads it: the trend its
    /// prices are measured against plus the change of its price level. The trend before the first step.
    pub fn inflation(&self, c: usize) -> f64 {
        let past = self.months.checked_sub(1).map(|m| m as usize % 12);
        let change = past.map_or(0.0, |m| libm::log(self.level[c] / self.past[c][m]));
        self.trend(c) + change
    }

    /// The most that [`Policy::inflation`] rose in one of its twelve months, a log; at least 0.
    pub fn largest_rise(&self, c: usize) -> f64 {
        let Some(first) = self.months.checked_sub(1).map(|m| m as usize % 12) else {
            return 0.0;
        };
        let level = |k: usize| match k {
            12 => self.level[c],
            k => self.past[c][(first + k) % 12],
        };
        (0..12)
            .map(|k| libm::log(level(k + 1) / level(k)))
            .fold(0.0, f64::max)
    }

    /// How far the policy rate that country `c`'s bank is heading for ([`Policy::lag`]), less inflation, stands from its neutral
    /// rate, a year (RFCs 0624 and 0632); 0 where followers only follow each other.
    pub fn stance(&self, c: usize) -> f64 {
        let rule = match self.banks[self.setter(c)].regime {
            Regime::Float(rule) => rule,
            Regime::HardPeg { fallback, .. } if self.own_rates => fallback,
            _ => return 0.0,
        };
        self.rates[c] - self.lag[c] - self.inflation(c) - rule.r_star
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
        if let (Some(now), Some(was)) = (self.past.get_mut(c), prior.past.get(c)) {
            *now = was.map(|x| x * level);
        }
        for (now, was, by) in [
            (&mut self.level, &prior.level, level),
            (&mut self.base_output, &prior.base_output, output),
        ] {
            if let (Some(now), Some(was)) = (now.get_mut(c), was.get(c)) {
                *now = was * by;
            }
        }
        if let (Some(now), Some(was)) = (self.quarters.get_mut(c), prior.quarters.get(c)) {
            now.output = was.output * output;
            now.price = was.price * level;
            now.last_price = was.last_price * level;
        }
    }

    /// One month: moves every bank's rate toward its rule's ([`SMOOTHING`]), read from `price_level`, real value added `output` and its
    /// `potential`, each per country as its bank observes it (its currency area's).
    pub fn step(&mut self, price_level: &[f64], output: &[f64], potential: &[f64]) {
        let n = self.banks.len();
        if self.level.is_empty() {
            self.level = price_level.to_vec();
            self.base_output = output.to_vec();
            self.past = price_level.iter().map(|&p| [p; 12]).collect();
            if !self.hlw.is_empty() {
                self.quarters = (0..n)
                    .map(|c| Quarters::new(price_level[c], trend(&self.banks, c)))
                    .collect();
                self.record_month(price_level, output);
            }
            return;
        }
        let month = self.months as usize;
        if month > 0 {
            for (past, &level) in self.past.iter_mut().zip(&self.level) {
                past[(month - 1) % 12] = level;
            }
        }
        // inflation over the last twelve months, as the estimated rules read it (RFC 0595)
        let pi: Vec<f64> = (0..n)
            .map(|c| trend(&self.banks, c) + libm::log(price_level[c] / self.past[c][month % 12]))
            .collect();
        let y_gap: Vec<f64> = (0..n)
            .map(|c| libm::log(output[c] / potential[c]))
            .collect();
        let rule = policy_rates(&self.banks, &pi, &y_gap);
        let keep = libm::cbrt(SMOOTHING);
        // from the rate of the bank it follows, so a follower's is its anchor's
        self.lag = (0..n)
            .map(|c| {
                let source = root(&self.banks, c);
                keep * (self.rates[source] - self.surprise(source) - rule[c])
            })
            .collect();
        let was = std::mem::take(&mut self.rates);
        self.rates = rule.iter().zip(&self.lag).map(|(r, l)| r + l).collect();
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
        if self.own_rates {
            self.set_own_rates(&was, &pi, &y_gap, keep);
        }
        self.purchases = (0..n)
            .map(|c| match self.banks[c].regime {
                Regime::Float(rule) => rule.purchases(pi[c], y_gap[c]),
                _ => 0.0,
            })
            .collect();
        self.level = price_level.to_vec();
        self.months += 1;
        let new_year = self.months.is_multiple_of(12);
        if !self.hlw.is_empty() {
            if new_year {
                self.update_neutral_rates();
            }
            self.record_month(price_level, output);
        }
    }

    /// Sets the pegs' rates (RFC 0701): [`ANCHOR_SHARE`] of the anchor's, and of the rest the part `keep` as it `was` and the other
    /// part by the rule that the bank would float on. Those who share a pegged bank's currency take its rate.
    fn set_own_rates(&mut self, was: &[f64], pi: &[f64], y_gap: &[f64], keep: f64) {
        for c in 0..self.banks.len() {
            let Regime::HardPeg { fallback, .. } = self.banks[c].regime else {
                continue;
            };
            let anchor = root(&self.banks, c);
            let rule = fallback.rate(pi[c], y_gap[c]);
            let own = (was[c] - ANCHOR_SHARE * was[anchor]) / (1.0 - ANCHOR_SHARE);
            let own = rule + keep * (own - rule);
            let of = |anchors: f64, own: f64| {
                (ANCHOR_SHARE * anchors + (1.0 - ANCHOR_SHARE) * own).max(fallback.lower_bound)
            };
            self.rates[c] = of(self.rates[anchor], own);
            self.lag[c] = self.rates[c] - of(self.rates[anchor] - self.lag[anchor], rule);
        }
        for c in 0..self.banks.len() {
            let bank = self.setter(c);
            (self.rates[c], self.lag[c]) = (self.rates[bank], self.lag[bank]);
        }
    }

    /// The annual update (ADR 0875), in the first month of a year after its rates are set: each
    /// floating bank's filter runs the last year's four quarters and its rule takes the r* of the
    /// fourth. A bank that broke its peg since the last update keeps its fallback rule's r* and
    /// starts its filter there after those quarters (ADR 0881).
    fn update_neutral_rates(&mut self) {
        for ((bank, filter), q) in (self.banks.iter_mut())
            .zip(&mut self.hlw)
            .zip(&self.quarters)
        {
            let Regime::Float(rule) = &mut bank.regime else {
                continue;
            };
            if filter.is_frozen() {
                let [q1, q2, q3, q4] = q.year;
                filter.restart(rule.r_star, &[q4, q3, q2, q1]);
            } else {
                for &quarter in &q.year {
                    rule.r_star = filter.update(quarter);
                }
            }
        }
    }

    /// Adds the month just stepped to every bank's quarter.
    fn record_month(&mut self, price_level: &[f64], output: &[f64]) {
        let month = self.months as usize % 12;
        for (c, q) in self.quarters.iter_mut().enumerate() {
            let now = [output[c], price_level[c], self.rates[c]];
            q.record(month, now, self.base_output[c], trend(&self.banks, c));
        }
    }

    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        let rule = |r: &Rule| [r.r_star, r.a_pi, r.a_y, r.pi_star, r.lower_bound];
        let mut bank = Vec::new();
        for b in &self.banks {
            let (kind, anchor, active, fallback) = match b.regime {
                Regime::Float(r) => (0.0, 0, rule(&r), [0.0; 5]),
                Regime::HardPeg { anchor, fallback } => (1.0, anchor, [0.0; 5], rule(&fallback)),
                Regime::Follower { anchor } => (2.0, anchor, [0.0; 5], [0.0; 5]),
            };
            bank.extend([kind, anchor as f64]);
            bank.extend(active);
            bank.extend(fallback);
            bank.push(b.short_term_external_debt);
        }
        e.f64s(&bank);
        e.f64s(&self.rates);
        e.f64s(&self.purchases);
        e.f64s(&self.lag);
        e.f64s(&self.level);
        e.f64s(&self.base_output);
        e.u32(self.months);
        e.f64s(self.past.as_flattened());
        e.f64s(&self.hlw.iter().flat_map(|f| f.encode()).collect::<Vec<_>>());
        if !self.hlw.is_empty() {
            e.f64s(
                &(self.quarters.iter())
                    .flat_map(Quarters::encode)
                    .collect::<Vec<_>>(),
            );
        }
        if let Some(h) = &self.hazards {
            e.u32(HAZARD_TAG);
            let mut v = vec![h.model.scale];
            v.extend(h.model.beta.iter().flatten());
            e.f64s(&v);
            e.u32s(&h.anchors.iter().map(|&a| a as u32).collect::<Vec<_>>());
            e.u32s(&self.peg_break_month);
            e.f64s(&self.pegged_at);
        }
        if let Some(k) = &self.shock {
            e.u32(SHOCK_TAG);
            e.f64s(&[k.country as f64, k.size]);
            e.u32(k.start);
        }
        if self.own_rates {
            e.u32(OWN_RATES_TAG);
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
            .as_chunks::<13>()
            .0
            .iter()
            .map(|b| CentralBank {
                regime: match b[0] as u8 {
                    0 => Regime::Float(rule(&b[2..7])),
                    1 => Regime::HardPeg {
                        anchor: b[1] as usize,
                        fallback: rule(&b[7..12]),
                    },
                    _ => Regime::Follower {
                        anchor: b[1] as usize,
                    },
                },
                short_term_external_debt: b[12],
            })
            .collect();
        let rates = d.f64s()?;
        let purchases = d.f64s()?;
        let lag = d.f64s()?;
        let level = d.f64s()?;
        let base_output = d.f64s()?;
        let months = d.u32()?;
        let v = d.f64s()?;
        let (past, rest) = v.as_chunks();
        if !rest.is_empty() || past.len() != level.len() {
            return Err(DecodeError("a year of price levels of another form".into()));
        }
        let past = past.to_vec();
        let v = d.f64s()?;
        let (filters, rest) = v.as_chunks();
        if !rest.is_empty() {
            return Err(DecodeError("neutral-rate filters of another form".into()));
        }
        let hlw: Vec<_> = filters.iter().map(NeutralRateFilter::decode).collect();
        let quarters = if hlw.is_empty() {
            Vec::new()
        } else {
            let v = d.f64s()?;
            let (quarters, rest) = v.as_chunks();
            if !rest.is_empty() {
                return Err(DecodeError("quarters of another form".into()));
            }
            quarters.iter().map(Quarters::decode).collect()
        };
        let (hazards, peg_break_month, pegged_at) = if d.peek_count() != Ok(HAZARD_TAG as usize) {
            (None, Vec::new(), Vec::new())
        } else {
            if d.u32()? != HAZARD_TAG {
                return Err(DecodeError("monetary hazard tag".into()));
            }
            let v = d.f64s()?;
            let mut beta = [[0.0; 6]; 4];
            for (row, c) in beta.iter_mut().zip(v[1..].chunks(6)) {
                row.copy_from_slice(c);
            }
            let h = RegimeHazards {
                model: TransitionHazards { scale: v[0], beta },
                anchors: d.u32s()?.into_iter().map(|a| a as usize).collect(),
            };
            (Some(h), d.u32s()?, d.f64s()?)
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
        let own_rates = d.peek_count() == Ok(OWN_RATES_TAG as usize);
        if own_rates {
            d.u32()?;
        }
        Ok(Self {
            banks,
            rates,
            purchases,
            level,
            base_output,
            months,
            hlw,
            quarters,
            past,
            hazards,
            pegged_at,
            peg_break_month,
            lag,
            shock,
            own_rates,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hlw::tests::estimate;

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
            }),
            bank(Regime::Follower { anchor: 1 }),
            bank(Regime::Follower { anchor: 2 }),
            bank(Regime::Follower { anchor: 5 }),
            bank(Regime::Follower { anchor: 4 }),
        ];
        let i = policy_rates(&banks, &[0.03; 6], &[0.01; 6]);
        assert!(i[0] > 0.0);
        assert_eq!(i[1..4], [i[0]; 3]);
        assert_eq!((i[4], i[5]), (0.0, 0.0));
    }

    /// RFC 0701: where its own rule asks for less than the anchor's, a pegged bank ends at P342 of the one and the rest of the other, and
    /// takes over P342 of a shock to the anchor. Those who share its currency have its rate.
    #[test]
    fn a_pegged_bank_sets_part_of_its_rate_itself() {
        let own = Rule {
            r_star: 0.0,
            ..rule()
        };
        let mut p = Policy::floating(4, rule());
        p.banks[1].regime = Regime::HardPeg {
            anchor: 0,
            fallback: own,
        };
        p.banks[2].regime = Regime::Follower { anchor: 1 };
        p.banks[3].regime = Regime::Follower { anchor: 2 };
        p.own_rates = true;
        let (level, jobs) = (vec![1.0; 4], vec![1.0; 4]);
        for _ in 0..240 {
            p.step(&level, &jobs, &jobs);
        }
        let mixed = |p: &Policy| {
            let own = own.rate(p.inflation(1), 0.0);
            ANCHOR_SHARE * p.rates[0] + (1.0 - ANCHOR_SHARE) * own
        };
        assert!((p.rates[1] - mixed(&p)).abs() < 1e-6 && p.rates[1] < p.rates[0]);
        assert_eq!(p.rates[2..], [p.rates[1]; 2]);
        // its stance is measured from its own neutral rate
        let stance = mixed(&p) - p.inflation(1) - own.r_star;
        assert!((p.stance(1) - stance).abs() < 1e-6 && p.stance(3) == p.stance(1));
        let before = p.rates[1];
        p.shock(0, 0.01);
        p.step(&level, &jobs, &jobs);
        assert!((p.rates[1] - before - 0.01 * ANCHOR_SHARE).abs() < 1e-6);
        assert!((p.surprise(3) / p.surprise(0) - ANCHOR_SHARE).abs() < 1e-12);
        let mut e = Encoder::default();
        p.encode(&mut e);
        let bytes = e.into_bytes();
        assert_eq!(Policy::decode(&mut Decoder::new(&bytes)).unwrap(), p);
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
        };
        let mut p = p.with_hlw(&[estimate(0.02); 2]);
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

    /// Prices at rest, so at the target's pace (RFC 0606), output at the trend the filter starts from and the rate at
    /// r* + pi*: every quarter, the first included, reads pi*, r* and trend output (to the 0.0004
    /// points between the mean of three months and the middle one), so nothing is learnt
    /// (ADRs 0876, 0882 and 0969).
    #[test]
    fn a_steady_path_reads_the_target_from_the_first_quarter() {
        let g = 0.04;
        let mut p = Policy::floating(1, rule()).with_hlw(&[estimate(g)]);
        for t in 0..=240 {
            let years = f64::from(t) / 12.0;
            let output = libm::exp(g * years);
            p.step(&[1.0], &[output], &[output]);
            if t == 11 {
                for (q, o) in p.quarters[0].year.iter().enumerate() {
                    assert!((o.pi - rule().pi_star).abs() < 5e-6, "{o:?}");
                    assert!((o.r - rule().r_star).abs() < 5e-6, "{o:?}");
                    let trend = g * (3 * q + 1) as f64 / 12.0;
                    assert!((o.y - trend).abs() < 5e-6, "{o:?}");
                }
            }
            let r_star = p.hlw[0].r_star();
            assert!((r_star - rule().r_star).abs() < 5e-6, "month {t}: {r_star}");
        }
    }

    /// The quarter's data against their definition (ADR 0876), on an uneven path.
    #[test]
    fn quarters_are_means_of_their_months() {
        let mut p = Policy::floating(1, rule()).with_hlw(&[estimate(0.0)]);
        let level = |t: usize| 1.0 + 0.01 * (t as f64) + 0.02 * libm::sin(t as f64);
        let output = |t: usize| 5.0 + 0.3 * libm::cos(t as f64);
        let mut rates = Vec::new();
        for t in 0..12 {
            p.step(&[level(t)], &[output(t)], &[5.0]);
            rates.push(p.rates[0]);
        }
        let mean =
            |f: &dyn Fn(usize) -> f64, q: usize| (0..3).map(|m| f(3 * q + m)).sum::<f64>() / 3.0;
        let mut pi = vec![rule().pi_star; 3];
        let mut last = level(0);
        for (q, got) in p.quarters[0].year.iter().enumerate() {
            let price = mean(&level, q);
            pi.push(rule().pi_star + 4.0 * libm::log(price / last));
            last = price;
            let expected = pi[pi.len() - 4..].iter().sum::<f64>() / 4.0;
            assert!((got.pi - pi[q + 3]).abs() < 1e-12);
            assert!((got.y - libm::log(mean(&output, q) / output(0))).abs() < 1e-12);
            assert!((got.r - (mean(&|t| rates[t], q) - expected)).abs() < 1e-12);
        }
    }

    /// ADR 0880's cadence test: the intercept moves at the first month of each year and at no
    /// other step, and the update a year brings is the filter's four quarters.
    #[test]
    fn hlw_intercept_moves_only_at_the_annual_update() {
        let mut p = Policy::floating(1, rule()).with_hlw(&[estimate(0.02)]);
        let r_star = |p: &Policy| match p.banks[0].regime {
            Regime::Float(r) => r.r_star,
            _ => unreachable!(),
        };
        let mut before = r_star(&p);
        for t in 0..=48 {
            let level = libm::exp(0.04 * f64::from(t) / 12.0);
            let mut filter = p.hlw[0].clone();
            let year = p.quarters.first().map(|q| q.year);
            p.step(&[level], &[1.0 + 0.004 * f64::from(t)], &[1.0]);
            if t > 0 && t % 12 == 0 {
                let want = year.unwrap().map(|o| filter.update(o))[3];
                assert_eq!(r_star(&p), want);
                assert_ne!(want, before, "month {t}");
            } else {
                assert_eq!(r_star(&p), before, "month {t}");
            }
            before = r_star(&p);
        }
    }

    #[test]
    fn a_quarter_in_progress_survives_a_snapshot() {
        let run = |p: &mut Policy, from: u32, to: u32| {
            for t in from..to {
                let x = 1.0 + 0.003 * f64::from(t);
                p.step(&[x, 1.0], &[x, 2.0], &[1.0, 2.0]);
            }
        };
        let mut p = Policy::floating(2, rule()).with_hlw(&[estimate(0.02); 2]);
        run(&mut p, 0, 17);
        let mut e = Encoder::default();
        p.encode(&mut e);
        let mut back = Policy::decode(&mut Decoder::new(&e.into_bytes())).unwrap();
        assert_eq!(back, p);
        run(&mut p, 17, 40);
        run(&mut back, 17, 40);
        assert_eq!(back, p);
    }

    /// RFC 0595: the rule reads twelve months of inflation. Prices at rest, on their trend (RFC 0606), keep the
    /// neutral rate from the first step, and one month's jump raises the rate by the rule's
    /// response to that jump, not to twelve of them, until a year has passed.
    #[test]
    fn the_rule_reads_twelve_months_of_inflation() {
        let mut p = Policy::floating(1, rule());
        let neutral = rule().rate(rule().pi_star, 0.0);
        let mut level = 1.0;
        for t in 0..40 {
            if t == 20 {
                level *= libm::exp(0.01);
            }
            p.step(&[level], &[1.0], &[1.0]);
            let up = if (20..32).contains(&t) {
                0.01 * (1.0 + rule().a_pi)
            } else {
                0.0
            };
            assert!(
                (p.rates[0] - p.lag[0] - neutral - up).abs() < 1e-12,
                "{t}: {} less {}",
                p.rates[0],
                p.lag[0]
            );
        }
    }

    /// RFC 0632: after inflation settles a point higher the rate closes a fifth of the way to the rule's in a quarter, a peg's with
    /// its anchor's, and a shock comes on top at once and leaves nothing behind.
    #[test]
    fn a_bank_moves_a_fifth_of_the_way_in_a_quarter() {
        let mut p = Policy::floating(2, rule());
        p.banks[1].regime = Regime::HardPeg {
            anchor: 0,
            fallback: rule(),
        };
        let month = |p: &mut Policy, gap: f64| p.step(&[1.0; 2], &[libm::exp(gap), 1.0], &[1.0; 2]);
        month(&mut p, 0.0);
        let start = p.rates[0];
        let mut hit = p.clone();
        hit.shock(0, 0.01);
        for m in 1..=6 {
            month(&mut p, 0.02);
            month(&mut hit, 0.02);
            let want = 0.02 * rule().a_y * (1.0 - libm::pow(SMOOTHING, f64::from(m) / 3.0));
            assert!(
                (p.rates[0] - start - want).abs() < 1e-12,
                "{m}: {}",
                p.rates[0]
            );
            assert_eq!(p.rates[0], p.rates[1]);
            let extra = hit.rates[0] - p.rates[0];
            assert!((extra - hit.surprise(0)).abs() < 1e-12, "{m}: {extra}");
        }
        let mut e = Encoder::default();
        p.encode(&mut e);
        let back = Policy::decode(&mut Decoder::new(&e.into_bytes())).unwrap();
        assert_eq!(back, p);
    }

    /// RFC 0624: a bank's stance is what its rule adds for inflation off target and for the gap, whatever the target and the neutral
    /// rate are, and the inflation read after a step is the one that the step read. A peg has its anchor's rule.
    #[test]
    fn the_stance_is_what_the_rule_adds_to_inflation_and_the_neutral_rate() {
        let peg = Regime::HardPeg {
            anchor: 0,
            fallback: rule(),
        };
        let mut p = Policy::floating(2, rule());
        p.banks[1].regime = peg;
        assert_eq!(p.inflation(0), 0.02);
        for month in 0..30 {
            let level = libm::exp(0.005 * f64::from(month));
            p.step(&[level, 1.0], &[1.01, 1.0], &[1.0, 1.0]);
        }
        let pi = 0.02 + 12.0 * 0.005;
        assert!((p.inflation(0) - pi).abs() < 1e-12, "{}", p.inflation(0));
        let want = 0.5 * (pi - 0.02) + 0.5 * libm::log(1.01);
        assert!((p.stance(0) - want).abs() < 1e-12, "{}", p.stance(0));
        assert!((p.stance(1) - (p.rates[0] - p.lag[0] - 0.02 - 0.02)).abs() < 1e-12);
    }

    /// A float that pegs freezes its filter, so a later break restarts it (#1308).
    #[test]
    fn a_new_peg_freezes_its_filter() {
        use crate::regime_hazard::TransitionHazards;
        let mut beta = [[-20.0, 0.0, 0.0, 0.0, 0.0, 0.0]; 4];
        beta[0][0] = 5.0;
        let mut p = Policy::floating(2, rule())
            .with_hlw(&[estimate(0.02); 2])
            .with_hazards(RegimeHazards {
                model: TransitionHazards { scale: 1.0, beta },
                anchors: vec![NO_ANCHOR, 0],
            });
        p.step(&[1.0; 2], &[1.0; 2], &[1.0; 2]);
        assert_eq!(
            p.switch_regimes(&[0.0; 2], &[1.0; 2], &[2.0, 0.5]),
            [(1, RegimeClass::HardPeg)]
        );
        assert_eq!(p.parity(1), 0.25);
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
