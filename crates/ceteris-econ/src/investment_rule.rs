//! The 7.4 order rule (ADRs 0688 to 0697, #214): at each calendar quarter a country total per
//! asset class moves with expected output and the user cost (a flexible accelerator, Chirinko,
//! Fazzari and Meyer 1999), and an anchored logit splits it over the country's pipelines of the
//! class by expected gross return less the user cost (Wurgler 2000). Every factor is a ratio to
//! its own stored reference, so at the reference state each order is its switch-on order O0 bit
//! for bit. On top come the orders that bring capital to what firms want within years (ADRs 1088, 1089). The user cost reaches
//! both a year late (ADR 1121). The price of capital goods over that of output has an elasticity and a pace of its own (RFC 0646). Off by default; the tick-0 edit `section.investment_rule` switches it on over capital.
//!
//! Marked P5a shortcuts (ADR 0696; #1328, #1329): funding stays enterprise cash; the risk-free
//! rate is the policy rate and the spreads are United States 2000 values for every country
//! (P212); the debt and equity weights are country-level; allocation stays within a country; no
//! entry or exit; P11 is 0 until its fit. beta_c is P11 times the country's elasticity over the mean one, 1 for every country of a pack
//! without them (ADR 0695).

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use rayon::prelude::*;

/// Tags the rule's part of the capital section, present only when the rule is on.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F48;

/// P211, the user-cost elasticity of the country total (Chirinko, Fazzari and Meyer 1999).
pub const SIGMA: f64 = 0.25;

/// P253, the part of the way to the capital they want for their output that firms go in a year (RFC 0619).
pub const CLOSING: f64 = 0.58;

/// P270, the quarters before a change of the user cost reaches orders. In the same study investment does not answer it in the
/// year it comes (0.02, standard error 0.06, Table 6), and answers with 0.145 in the next and 0.104 in the one after (Table 7;
/// RFC 0633).
pub const COST_LAG: usize = 4;

/// P271, the part of the way that firms then go in a year, so that a change spread over a year has 58% of its effect in the next
/// one, as 0.145 of 0.249 (RFC 0633).
pub const COST_CLOSING: f64 = 0.88;

/// P254, the elasticity of capital to output within those years, the same estimate's sum over sales growth. The rest of a
/// change in output reaches capital as it wears out (RFC 0619).
pub const SALES: f64 = 0.20;

/// P255, a year's investment over capital in the study's firms, which turns its changes in capital into investment (RFC 0619).
pub const INVESTMENT_RATE: f64 = 0.173;

/// What capital does when its goods get dearer than output, for structures and equipment: Bond and Xing (2015), Table 4.3, 11
/// manufacturing industries in 13 countries, 1982 to 2007 (RFC 0646).
#[derive(Clone, Copy, Debug)]
pub struct Dearness {
    /// P276, the elasticity of the capital firms want in the end.
    pub elasticity: f64,
    /// P277, the elasticity of capital within the year of the change.
    pub at_once: f64,
    /// P278, the part of the rest that they go in a year.
    pub closing: f64,
    /// P279, a year's wear over capital in the study, which turns its changes of capital into orders.
    pub wear: f64,
}

/// [`Dearness`] of structures and of equipment, the classes of `section.capital`.
pub const DEARNESS: [Dearness; 2] = [
    Dearness {
        elasticity: 1.536,
        at_once: 0.010,
        closing: 0.017,
        wear: 0.0361,
    },
    Dearness {
        elasticity: 1.474,
        at_once: 0.178,
        closing: 0.066,
        wear: 0.1225,
    },
];

/// P212, the credit spread over the policy rate: Moody's Baa less federal funds, 2000 means.
pub const SPREAD: f64 = 0.0212;

/// P212, the equity premium over the risk-free rate: Damodaran's implied premium, end of 1999.
pub const PREMIUM: f64 = 0.0205;

/// P212, the debt weight of the cost of capital (shortcut: no 2000 leverage figure verified).
pub const DEBT_WEIGHT: f64 = 0.5;

/// P11, the logit dispersion scale. Shortcut: 0 until its fit runs (ADRs 0695, 0696; #1328).
pub const P11: f64 = 0.0;

/// The mean elasticity of an industry's investment to its value added over Wurgler's (2000) 65 countries, Section 3.1 (ADR 0695).
pub const MEAN_ELASTICITY: f64 = 0.429;

/// P226, the weight that expected output and returns give a quarter's news: Coibion and
/// Gorodnichenko (2010), 13 variables of the US Survey of Professional Forecasters (RFC 0598).
pub const GAIN: f64 = 0.6;

/// Refreshes with z held at 1; x0 locks at the last of them (ADR 0693).
pub const WARM_UP: u32 = 4;

/// Months per refresh (ADR 0694).
const QUARTER: u32 = 3;

/// ADR 0231's P5a cost of capital, annual: `w_D (i + s) (1 - tau) + w_E (i + e)` at the policy
/// rate `i` and corporate tax rate `tau`; `premium` is what banks short of capital add to the credit
/// spread (RFC 0591), 0 with banks off.
pub fn cost_of_capital(i: f64, tau: f64, premium: f64) -> f64 {
    DEBT_WEIGHT * (i + SPREAD + premium) * (1.0 - tau) + (1.0 - DEBT_WEIGHT) * (i + PREMIUM)
}

/// One tick's readings for the rule, from system 234 after the pipelines moved.
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    /// Per enterprise, this tick's profit (`EconWorld::profit`), numeraire.
    pub profit: Vec<f64>,
    /// Per pipeline, the cost of one unit of its capital at this tick's buyer prices.
    pub unit_price: Vec<f64>,
    /// Per country, real value added.
    pub output: Vec<f64>,
    /// Per country, the price of what its enterprises make over the data state's.
    pub output_price: Vec<f64>,
    /// Per country, the cost of capital r, annual ([`cost_of_capital`]).
    pub cost: Vec<f64>,
    /// Per country, the part of r that lenders ask for risk on top of the policy rate, 0 in calm years.
    pub premium: Vec<f64>,
}

/// The rule's state: references, expectations and the quarter's sums.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderRule {
    /// The stand-in order O0 of each pipeline, set at switch-on.
    pub reference: Vec<f64>,
    /// Country of each enterprise.
    pub country: Vec<u32>,
    /// Logit dispersion beta_c per country.
    pub beta: Vec<f64>,
    /// Annual depreciation rate per asset class.
    pub delta: Vec<f64>,
    /// Quarterly expectation gain.
    pub gain: f64,
    /// User-cost elasticity sigma.
    pub sigma: f64,
    /// Months since switch-on and refreshes since switch-on.
    pub months: u32,
    pub refreshes: u32,
    /// The quarter's sums: per enterprise profit, work put in place and capital at this tick's
    /// prices; per country output and cost of capital.
    profit: Vec<f64>,
    work: Vec<f64>,
    capital: Vec<f64>,
    output: Vec<f64>,
    cost: Vec<f64>,
    /// Expected gross return per enterprise and expected output per country.
    expected_return: Vec<f64>,
    expected_output: Vec<f64>,
    /// References: output per country and user cost per (country, class) at the first refresh,
    /// x per pipeline at the last warm-up refresh (empty before).
    base_output: Vec<f64>,
    base_cost: Vec<f64>,
    base_x: Vec<f64>,
    /// Per country: the quarter's sum of the premium in the cost of capital.
    premium: Vec<f64>,
    /// Per country, the real cost of capital that long loans carry, without the premium: it closes P231 of its gap to the
    /// current one each quarter (RFC 0619); empty before the first refresh, as the next two are.
    long: Vec<f64>,
    /// Per country, that cost with the premium at the first refresh.
    base_long: Vec<f64>,
    /// Per country, the log change of the capital wanted for its output that orders have made so far.
    made: Vec<f64>,
    /// The same of the capital wanted at its user cost.
    made_cost: Vec<f64>,
    /// The user costs of the last [`COST_LAG`] quarters, oldest first, each over the first refresh's: one per country and class, then
    /// one per country at the long real cost (RFC 0633).
    past: Vec<f64>,
    /// Per enterprise: the quarter's investment that left it overdrawn, where no bank keeps count (RFC 0644).
    uncovered: Vec<f64>,
    /// Per country and class: the quarter's sum of the price of the capital in O0 over that of output, the first refresh's, the log
    /// of their ratio at the last refresh, and the log change of capital that orders have made for it so far (RFC 0646).
    dearness: Vec<f64>,
    base_dearness: Vec<f64>,
    dearer: Vec<f64>,
    made_dearness: Vec<f64>,
}

/// The logit's dispersion of each country at the scale `p11`: a negative elasticity counts as 0 (ADR 0695).
pub fn dispersions(p11: f64, elasticity: &[f64]) -> Vec<f64> {
    (elasticity.iter())
        .map(|eta| p11 * eta.max(0.0) / MEAN_ELASTICITY)
        .collect()
}

impl OrderRule {
    /// The rule over pipelines ordering `reference` (O0), `classes` per enterprise in
    /// `country`, with monthly depreciation `delta` per class.
    pub fn new(reference: Vec<f64>, country: Vec<u32>, n_countries: usize, delta: &[f64]) -> Self {
        assert_eq!(reference.len(), country.len() * delta.len());
        let ne = country.len();
        Self {
            reference,
            country,
            beta: vec![P11; n_countries],
            delta: delta
                .iter()
                .map(|&d| 1.0 - libm::pow(1.0 - d, 12.0))
                .collect(),
            gain: GAIN,
            sigma: SIGMA,
            months: 0,
            refreshes: 0,
            profit: vec![0.0; ne],
            work: vec![0.0; ne],
            capital: vec![0.0; ne],
            output: vec![0.0; n_countries],
            cost: vec![0.0; n_countries],
            expected_return: Vec::new(),
            expected_output: Vec::new(),
            base_output: Vec::new(),
            base_cost: Vec::new(),
            base_x: Vec::new(),
            premium: vec![0.0; n_countries],
            long: Vec::new(),
            base_long: Vec::new(),
            made: Vec::new(),
            made_cost: Vec::new(),
            past: Vec::new(),
            uncovered: vec![0.0; ne],
            dearness: vec![0.0; n_countries * delta.len()],
            base_dearness: Vec::new(),
            dearer: Vec::new(),
            made_dearness: Vec::new(),
        }
    }

    /// Enterprise `e`'s quarter sums of profit, work and capital at `r` times (ADR 0712).
    pub(crate) fn restate(&mut self, e: usize, r: f64) {
        for s in [
            &mut self.profit,
            &mut self.work,
            &mut self.capital,
            &mut self.uncovered,
        ] {
            if let Some(x) = s.get_mut(e) {
                *x *= r;
            }
        }
    }

    /// Per enterprise, the share of its orders it can go on placing out of its own money: it gives up the part of the quarter's
    /// investment that the month's `profit` left unpaid. Clears the quarter.
    pub(crate) fn covered(&mut self) -> Vec<f64> {
        (self.uncovered.iter_mut().zip(&self.work))
            .map(|(u, &s)| {
                let short = std::mem::take(u);
                if s > 0.0 {
                    (1.0 - short / s).max(0.0)
                } else {
                    1.0
                }
            })
            .collect()
    }

    /// Per enterprise, the value of the work put in place in the quarter so far.
    pub(crate) fn work(&self) -> &[f64] {
        &self.work
    }

    /// Enterprise `e`'s quarter sums of profit, work and capital.
    #[cfg(test)]
    pub(crate) fn sums(&self, e: usize) -> [f64; 3] {
        [self.profit[e], self.work[e], self.capital[e]]
    }

    fn classes(&self) -> usize {
        self.delta.len()
    }

    /// One tick of system 234: adds the observation, `work` put in place and `capital` per
    /// pipeline to the quarter's sums and counts the month. The refresh at the quarter's end is
    /// system 243's ([`OrderRule::refresh`]).
    pub fn step(&mut self, obs: &Observation, work: &[f64], capital: &[f64]) {
        let n = self.classes();
        let (price, country) = (&obs.unit_price, &self.country);
        let sums = (
            &mut self.profit,
            &mut self.uncovered,
            &mut self.work,
            &mut self.capital,
        );
        // each enterprise's own sums beside those by country
        let own = || {
            sums.into_par_iter()
                .enumerate()
                .with_min_len(crate::investment::BLOCK)
                .for_each(|(e, (profit, uncovered, spent_so_far, value))| {
                    let p = obs.profit[e];
                    *profit += p;
                    let own = e * n..(e + 1) * n;
                    let spent: f64 = own.clone().map(|j| price[j] * work[j]).sum();
                    *uncovered += (-p).clamp(0.0, spent);
                    for j in own {
                        *spent_so_far += price[j] * work[j];
                        *value += price[j] * capital[j];
                    }
                });
        };
        let (dearness, reference) = (&mut self.dearness, &self.reference);
        let by_country = || {
            for (e, &c) in country.iter().enumerate() {
                let c = c as usize;
                for j in e * n..(e + 1) * n {
                    dearness[c * n + j % n] += reference[j] * price[j] / obs.output_price[c];
                }
            }
        };
        rayon::join(own, by_country);
        for (c, (&v, &r)) in obs.output.iter().zip(&obs.cost).enumerate() {
            self.output[c] += v;
            self.cost[c] += r;
            self.premium[c] += obs.premium[c];
        }
        self.months += 1;
    }

    /// System 243, at a calendar quarter's end (`Cadence::Quarterly`, after system 234 of the
    /// same tick): writes the next quarter's per-tick orders into `order` from the quarter's
    /// sums and each country's area expected inflation over a year, `inflation`, and clears the
    /// sums. The rule is switched on at tick 0, so its month count, which the snapshot keeps,
    /// is then a whole number of quarters past the last refresh; any other count panics.
    pub fn refresh(&mut self, inflation: &[f64], order: &mut [f64]) {
        assert!(
            self.months.is_multiple_of(QUARTER) && self.months / QUARTER == self.refreshes + 1,
            "order refresh after {} months and {} refreshes: the rule is switched on at tick 0",
            self.months,
            self.refreshes
        );
        let (n, q) = (self.classes(), f64::from(QUARTER));
        let output: Vec<f64> = self.output.iter().map(|s| s / q).collect();
        let returns: Vec<f64> = (0..self.country.len())
            .into_par_iter()
            .with_min_len(1024)
            .map(|e| {
                if self.capital[e] > 0.0 {
                    12.0 * (self.profit[e] + self.work[e]) / self.capital[e]
                } else {
                    0.0
                }
            })
            .collect();
        let user_cost: Vec<f64> = (0..output.len() * n)
            .map(|ca| {
                let (c, a) = (ca / n, ca % n);
                (self.cost[c] / q - inflation[c]).max(0.0) + self.delta[a]
            })
            .collect();
        let current: Vec<f64> = (0..output.len())
            .map(|c| (((self.cost[c] - self.premium[c]) / q) - inflation[c]).max(0.0))
            .collect();
        if self.refreshes == 0 {
            self.base_long = (current.iter().zip(&self.premium))
                .map(|(r, p)| r + p / q)
                .collect();
            self.long = current;
            self.made = vec![0.0; output.len()];
            self.made_cost = self.made.clone();
            self.past = vec![1.0; COST_LAG * (user_cost.len() + output.len())];
            self.expected_output = output;
            self.expected_return = returns;
            self.base_output = self.expected_output.clone();
            self.base_cost = user_cost.clone();
            self.base_dearness = self.dearness.clone();
            self.dearer = vec![0.0; user_cost.len()];
            self.made_dearness = self.dearer.clone();
        } else {
            adapt(&mut self.long, &current, crate::entry_exit::PASS_THROUGH);
            adapt(&mut self.expected_output, &output, self.gain);
            adapt(&mut self.expected_return, &returns, self.gain);
        }
        self.refreshes += 1;
        let x: Vec<f64> = (0..self.reference.len())
            .into_par_iter()
            .with_min_len(1024)
            .map(|j| {
                let (e, a) = (j / n, j % n);
                self.expected_return[e] - user_cost[self.country[e] as usize * n + a]
            })
            .collect();
        if self.refreshes == WARM_UP {
            self.base_x = x.clone();
        }
        let z: Vec<f64> = (0..x.len())
            .into_par_iter()
            .map(|j| {
                if self.base_x.is_empty() {
                    1.0
                } else {
                    let c = self.country[j / n] as usize;
                    libm::exp(self.beta[c] * (x[j] - self.base_x[j]))
                }
            })
            .collect();
        let cells = user_cost.len();
        let (mut num, mut den) = (vec![0.0; cells], vec![0.0; cells]);
        for (j, (&o, &zj)) in self.reference.iter().zip(&z).enumerate() {
            let ca = self.country[j / n] as usize * n + j % n;
            num[ca] += o * zj;
            den[ca] += o;
        }
        let output_change: Vec<f64> = (self.expected_output.iter().zip(&self.base_output))
            .map(|(v, v0)| v / v0)
            .collect();
        let orders_of = |c: usize| den[c * n..][..n].iter().sum::<f64>();
        let long = (0..output_change.len()).map(|c| {
            let o0 = orders_of(c);
            if o0 <= 0.0 {
                return 1.0;
            }
            let worn = (0..n).map(|a| den[c * n + a] * self.delta[a]).sum::<f64>() / o0;
            (self.long[c] + self.premium[c] / q + worn) / (self.base_long[c] + worn)
        });
        let now: Vec<f64> = (user_cost.iter().zip(&self.base_cost))
            .map(|(k, k0)| k / k0)
            .chain(long)
            .collect();
        // the user costs that orders read, of a year ago, make room for this quarter's
        self.past.extend(now);
        let cost: Vec<f64> = self.past.drain(..cells + output_change.len()).collect();
        // what the change in wanted capital adds to the orders that keep capital, over them (RFC 0665)
        let quarterly = |yearly: f64| 1.0 - libm::pow(1.0 - yearly, q / 12.0);
        let (closing, cost_closing) = (quarterly(CLOSING), quarterly(COST_CLOSING));
        let change: Vec<f64> = (0..output_change.len())
            .map(|c| {
                if orders_of(c) <= 0.0 || output_change[c] <= 0.0 {
                    return 0.0;
                }
                let sales = closing * (SALES * libm::log(output_change[c]) - self.made[c]);
                let wanted = -self.sigma * libm::log(cost[cells + c]);
                let dearer = cost_closing * (wanted - self.made_cost[c]);
                self.made[c] += sales;
                self.made_cost[c] += dearer;
                12.0 / q * (sales + dearer) / INVESTMENT_RATE
            })
            .collect();
        // the same of dearer capital goods, for each class at its own pace
        let mut dearness = vec![0.0; cells];
        for (ca, change) in dearness.iter_mut().enumerate() {
            if self.base_dearness[ca] <= 0.0 || self.dearness[ca] <= 0.0 {
                continue;
            }
            let d = &DEARNESS[ca % n];
            let now = libm::log(self.dearness[ca] / self.base_dearness[ca]);
            let slow = -d.elasticity * self.dearer[ca] - self.made_dearness[ca];
            let step = quarterly(d.closing) * slow - d.at_once * (now - self.dearer[ca]);
            self.dearer[ca] = now;
            self.made_dearness[ca] += step;
            *change = 12.0 / q * step / d.wear;
        }
        let level: Vec<f64> = (0..cells)
            .map(|ca| {
                output_change[ca / n]
                    * libm::pow(cost[ca], -self.sigma)
                    * libm::exp(self.made_dearness[ca])
            })
            .collect();
        (order.par_iter_mut().zip(&self.reference).enumerate())
            .with_min_len(1024)
            .for_each(|(j, (out, &o))| {
                let c = self.country[j / n] as usize;
                let ca = c * n + j % n;
                if den[ca] > 0.0 {
                    *out = o * level[ca] * (1.0 + change[c] + dearness[ca]).max(0.0) * z[j]
                        / (num[ca] / den[ca]);
                }
            });
        self.profit.fill(0.0);
        self.work.fill(0.0);
        self.capital.fill(0.0);
        self.output.fill(0.0);
        self.cost.fill(0.0);
        self.premium.fill(0.0);
        self.dearness.fill(0.0);
    }

    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.f64s(&self.reference);
        e.u32s(&self.country);
        e.f64s(&self.beta);
        e.f64s(&self.delta);
        e.f64(self.gain);
        e.f64(self.sigma);
        e.u32(self.months);
        e.u32(self.refreshes);
        for v in [
            &self.profit,
            &self.work,
            &self.capital,
            &self.output,
            &self.cost,
            &self.expected_return,
            &self.expected_output,
            &self.base_output,
            &self.base_cost,
            &self.base_x,
            &self.premium,
            &self.long,
            &self.base_long,
            &self.made,
            &self.made_cost,
            &self.past,
            &self.uncovered,
            &self.dearness,
            &self.base_dearness,
            &self.dearer,
            &self.made_dearness,
        ] {
            e.f64s(v);
        }
    }

    /// Whether the rule's part comes next in the capital section.
    pub fn next(d: &Decoder) -> bool {
        d.peek_count() == Ok(SNAPSHOT_TAG as usize)
    }

    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("investment rule tag".into()));
        }
        let reference = d.f64s()?;
        let country = d.u32s()?;
        let beta = d.f64s()?;
        let delta = d.f64s()?;
        let (gain, sigma) = (d.f64()?, d.f64()?);
        let (months, refreshes) = (d.u32()?, d.u32()?);
        let mut v = (0..21).map(|_| d.f64s()).collect::<Result<Vec<_>, _>>()?;
        let (ne, nc, n) = (country.len(), beta.len(), delta.len());
        let (seen, warm) = (refreshes > 0, refreshes >= WARM_UP);
        let lens = [
            ne,
            ne,
            ne,
            nc,
            nc,
            if seen { ne } else { 0 },
            if seen { nc } else { 0 },
            if seen { nc } else { 0 },
            if seen { nc * n } else { 0 },
            if warm { ne * n } else { 0 },
            nc,
            if seen { nc } else { 0 },
            if seen { nc } else { 0 },
            if seen { nc } else { 0 },
            if seen { nc } else { 0 },
            if seen { COST_LAG * nc * (n + 1) } else { 0 },
            ne,
            nc * n,
            if seen { nc * n } else { 0 },
            if seen { nc * n } else { 0 },
            if seen { nc * n } else { 0 },
        ];
        if n == 0
            || reference.len() != ne * n
            || refreshes != months / QUARTER
            || v.iter().zip(lens).any(|(x, l)| x.len() != l)
            || country.iter().any(|&c| c as usize >= nc)
        {
            return Err(DecodeError("investment rule lengths".into()));
        }
        let mut take = || v.remove(0);
        Ok(Self {
            reference,
            country,
            beta,
            delta,
            gain,
            sigma,
            months,
            refreshes,
            profit: take(),
            work: take(),
            capital: take(),
            output: take(),
            cost: take(),
            expected_return: take(),
            expected_output: take(),
            base_output: take(),
            base_cost: take(),
            base_x: take(),
            premium: take(),
            long: take(),
            base_long: take(),
            made: take(),
            made_cost: take(),
            past: take(),
            uncovered: take(),
            dearness: take(),
            base_dearness: take(),
            dearer: take(),
            made_dearness: take(),
        })
    }
}

/// `x <- x + g (y - x)`, elementwise.
fn adapt(x: &mut [f64], y: &[f64], g: f64) {
    for (x, &y) in x.iter_mut().zip(y) {
        *x += g * (y - *x);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two countries, three enterprises (two in country 0), two classes.
    const COUNTRY: [u32; 3] = [0, 0, 1];
    const DELTA: [f64; 2] = [0.001_682_142_552_739_6, 0.013_451_947_011_868_914];

    fn rule(beta: f64) -> OrderRule {
        let mut r = OrderRule::new(
            vec![3.0, 1.0, 2.0, 0.5, 4.0, 1.5],
            COUNTRY.to_vec(),
            2,
            &DELTA,
        );
        r.beta.fill(beta);
        r
    }

    fn obs(profit: [f64; 3], cost: [f64; 2]) -> Observation {
        Observation {
            profit: profit.to_vec(),
            unit_price: vec![1.0, 1.1, 0.9, 1.0, 1.2, 0.8],
            output: vec![100.0, 50.0],
            output_price: vec![1.0; 2],
            cost: cost.to_vec(),
            premium: vec![0.0; 2],
        }
    }

    /// Each country's area expected inflation over a year, as system 243 reads it.
    const INFLATION: [f64; 2] = [0.02, 0.03];

    const WORK: [f64; 6] = [0.1, 0.2, 0.05, 0.1, 0.3, 0.1];
    const CAPITAL: [f64; 6] = [40.0, 10.0, 30.0, 5.0, 60.0, 12.0];

    /// Steps `r` for `months` months on `obs(t)` as the schedule does, system 234 each month
    /// and system 243 at each quarter's end at `INFLATION`, returning the orders.
    fn run(r: &mut OrderRule, months: u32, obs: impl Fn(u32) -> Observation) -> Vec<f64> {
        run_at(r, months, obs, &INFLATION)
    }

    /// As [`run`] with each country's expected inflation `inflation`.
    fn run_at(
        r: &mut OrderRule,
        months: u32,
        obs: impl Fn(u32) -> Observation,
        inflation: &[f64],
    ) -> Vec<f64> {
        let mut order = r.reference.clone();
        for _ in 0..months {
            r.step(&obs(r.months), &WORK, &CAPITAL);
            if r.months.is_multiple_of(QUARTER) {
                r.refresh(inflation, &mut order);
            }
        }
        order
    }

    /// A refresh off the quarter, as a rule switched on after tick 0 would make, panics.
    #[test]
    #[should_panic(expected = "order refresh after 2 months")]
    fn refresh_off_the_quarter_panics() {
        let mut r = rule(1.0);
        let mut order = r.reference.clone();
        run(&mut r, 2, base);
        r.refresh(&INFLATION, &mut order);
    }

    fn base(t: u32) -> Observation {
        obs([1.0 + 0.1 * f64::from(t % 5), 0.5, 2.0], [0.07, 0.05])
    }

    /// Class total of country `c`, class `a`.
    fn total(order: &[f64], c: u32, a: usize) -> f64 {
        (0..3)
            .filter(|&e| COUNTRY[e] == c)
            .map(|e| order[e * 2 + a])
            .sum()
    }

    /// RFC 0477 test 2: through the warm-up, with the rate and output held, every order has the
    /// bits of O0 whatever the returns do.
    #[test]
    fn data_state_orders_equal_stand_in_bitwise() {
        let mut r = rule(5.0);
        for _ in 0..4 {
            let order = run(&mut r, 3, base);
            assert_eq!(order, r.reference, "refresh {}", r.refreshes);
        }
        assert_eq!(r.refreshes, WARM_UP);
    }

    /// ADR 0688: a country class with no stand-in orders keeps exact zeros through every refresh,
    /// and the rest stay finite.
    #[test]
    fn zero_order_class_stays_zero() {
        let mut r = rule(1.0);
        r.reference[4] = 0.0;
        for q in 0..6 {
            let order = run(&mut r, 3, |_| {
                obs([1.0 + f64::from(q), 0.5, 2.0], [0.07, 0.09])
            });
            assert_eq!(
                order[4].to_bits(),
                0.0_f64.to_bits(),
                "refresh {}",
                r.refreshes
            );
            assert!(order.iter().all(|o| o.is_finite()), "{order:?}");
        }
    }

    /// RFC 0477 test 3: a rate rise lowers each class total of its country at the next
    /// refresh, structures by a larger share, and leaves the other country as it was.
    #[test]
    fn policy_rate_rise_lowers_orders() {
        let mut r = rule(1.0);
        let held = run(&mut r, 12, base);
        let mut shocked = r.clone();
        let dearer = |t| {
            let mut o = base(t);
            o.cost[0] += 0.01;
            o
        };
        // nothing in the year it comes (RFC 0633)
        let still = run(&mut r, 12, base);
        let waits = run(&mut shocked, 12, dearer);
        for a in 0..2 {
            let ratio = total(&waits, 0, a) / total(&still, 0, a);
            assert!((ratio - 1.0).abs() < 1e-12, "{ratio}");
        }
        let after = run(&mut r, 3, base);
        let raised = run(&mut shocked, 3, dearer);
        let fall = |a| total(&raised, 0, a) / total(&after, 0, a);
        assert!(fall(0) < 1.0 && fall(1) < 1.0, "{} {}", fall(0), fall(1));
        assert!(
            fall(0) < fall(1),
            "structures {} equipment {}",
            fall(0),
            fall(1)
        );
        for a in 0..2 {
            assert_eq!(total(&raised, 1, a), total(&after, 1, a));
        }
        assert_eq!(held, r.reference);
    }

    /// RFC 0644: an enterprise gives up the part of the quarter's investment that its months left unpaid, and only for a quarter.
    #[test]
    fn unpaid_investment_is_given_up() {
        let mut r = rule(1.0);
        run(&mut r, 3, base);
        assert_eq!(r.covered(), [1.0; 3]);
        // the first is short of a third of a month's investment, the second of more than all of it
        let spent = 0.1 * 1.0 + 0.2 * 1.1;
        r.step(
            &obs([-spent / 3.0, -5.0, 2.0], [0.07, 0.05]),
            &WORK,
            &CAPITAL,
        );
        r.step(&base(4), &WORK, &CAPITAL);
        r.step(&base(5), &WORK, &CAPITAL);
        let covered = r.covered();
        for (x, want) in covered.iter().zip([8.0 / 9.0, 2.0 / 3.0, 1.0]) {
            assert!((x - want).abs() < 1e-12, "{covered:?}");
        }
        assert_eq!(r.covered(), [1.0; 3]);
    }

    /// RFC 0646: capital goods that get dearer than what a country makes move the capital its orders add up to as in the study, by
    /// `at_once` within the quarter and then by `closing` a year of what is left to the elasticity, for each class at its own pace.
    /// A rise of both prices alike does nothing, and the other country keeps its orders.
    #[test]
    fn dearer_capital_goods_lower_capital_as_in_the_study() {
        let mut r = rule(1.0);
        run(&mut r, 12, base);
        let priced = |capital: f64, output: f64| {
            move |t| {
                let mut o = base(t);
                o.unit_price[..4].iter_mut().for_each(|p| *p *= capital);
                o.output_price[0] = output;
                o
            }
        };
        let (rise, mut dear, mut both) = (libm::exp(0.01), r.clone(), r.clone());
        let held = run(&mut r, 3, base);
        let orders = run(&mut dear, 3, priced(rise, 1.0));
        for (a, d) in DEARNESS.iter().enumerate() {
            let made = -0.01 * d.at_once;
            let want = libm::exp(made) * (1.0 + 4.0 * made / d.wear);
            let got = total(&orders, 0, a) / total(&held, 0, a);
            assert!((got - want).abs() < 1e-9, "{a}: {got} {want}");
            assert_eq!(total(&orders, 1, a), total(&held, 1, a));
        }
        for year in 1..=40 {
            run(&mut dear, 12, priced(rise, 1.0));
            for (a, d) in DEARNESS.iter().enumerate() {
                let left = libm::pow(1.0 - d.closing, f64::from(year));
                let want = -0.01 * (d.elasticity - (d.elasticity - d.at_once) * left);
                assert!((dear.made_dearness[a] - want).abs() < 1e-9, "{year} {a}");
            }
        }
        let alike = run(&mut both, 3, priced(2.0, 2.0));
        for a in 0..2 {
            assert!((total(&alike, 0, a) / total(&held, 0, a) - 1.0).abs() < 1e-12);
        }
    }

    /// ADR 0695: a country at the mean elasticity has the scale itself, one with a negative estimate none.
    #[test]
    fn a_countrys_dispersion_follows_its_elasticity() {
        assert_eq!(
            dispersions(2.0, &[MEAN_ELASTICITY, 2.0 * MEAN_ELASTICITY, -0.202]),
            [2.0, 4.0, 0.0]
        );
    }

    /// RFC 0477 test 4: with a positive dispersion, after the warm-up a higher return raises the
    /// cell's share and lowers the others' in its country and class, the total unchanged; at the
    /// default P11 of 0 the orders do not move.
    #[test]
    fn higher_return_cell_gains_share() {
        let mut still = rule(P11);
        run(&mut still, 12, |_| obs([1.0, 0.5, 2.0], [0.07, 0.05]));
        let order = run(&mut still, 3, |_| obs([3.0, 0.5, 2.0], [0.07, 0.05]));
        assert_eq!(order, still.reference);

        let mut r = rule(1.0);
        let flat = |_| obs([1.0, 0.5, 2.0], [0.07, 0.05]);
        run(&mut r, 12, flat);
        let order = run(&mut r, 3, |_| obs([3.0, 0.5, 2.0], [0.07, 0.05]));
        for a in 0..2 {
            assert!(order[a] > r.reference[a]);
            assert!(order[2 + a] < r.reference[2 + a]);
            let (got, want) = (total(&order, 0, a), total(&r.reference, 0, a));
            assert!((got / want - 1.0).abs() < 1e-12, "{got} {want}");
            assert_eq!(order[4 + a], r.reference[4 + a]);
        }
    }

    /// RFC 0477 test 5: a common shift of the user cost in a country leaves the shares within
    /// each class unchanged.
    #[test]
    fn shares_invariant_to_common_cost_shift() {
        let mut r = rule(2.0);
        run(&mut r, 12, base);
        let mut shifted = r.clone();
        let a = run(&mut r, 3, |t| {
            obs([3.0, 0.2 + 0.1 * f64::from(t), 2.0], [0.07, 0.05])
        });
        let b = run(&mut shifted, 3, |t| {
            obs([3.0, 0.2 + 0.1 * f64::from(t), 2.0], [0.09, 0.05])
        });
        for k in 0..2 {
            let share = |o: &[f64]| o[k] / total(o, 0, k);
            assert!((share(&a) - share(&b)).abs() < 1e-12);
        }
    }

    /// A lasting rise of the cost of capital: the orders of its class settle at -sigma of the user cost's (RFC 0477 test 6), and
    /// on the way firms cut what the study finds: nothing in the first year, then most of it in the next (RFC 0633). A rise of the
    /// policy rate comes later than a premium, as long rates move slowly (RFC 0619).
    #[test]
    fn orders_close_on_the_user_cost_within_years() {
        let at = |cost: f64, premium: f64| {
            move |_| {
                let mut o = obs([1.0, 0.5, 2.0], [cost + premium, 0.05]);
                o.premium[0] = premium;
                o
            }
        };
        let mut held = rule(1.0);
        run(&mut held, 12, at(0.07, 0.0));
        let worn = (5.0 * held.delta[0] + 1.5 * held.delta[1]) / 6.5;
        let whole = -SIGMA * libm::log((0.06 + worn) / (0.05 + worn));
        let part = |cost, premium, years: u32| {
            let mut r = held.clone();
            let order = run(&mut r, 12 * years, at(cost, premium));
            (r.made_cost[0] / whole, order, r)
        };
        assert_eq!(part(0.07, 0.01, 1).0, 0.0);
        let second = part(0.07, 0.01, 2).0;
        assert!((second - COST_CLOSING).abs() < 1e-9, "{second}");
        assert!(part(0.08, 0.0, 2).0 < 0.5 * COST_CLOSING);
        let (end, order, r) = part(0.08, 0.0, 30);
        assert!((end - 1.0).abs() < 1e-3, "{end}");
        for a in 0..2 {
            let k = |c: f64| c - 0.02 + r.delta[a];
            let e = libm::log(total(&order, 0, a) / total(&r.reference, 0, a))
                / libm::log(k(0.08) / k(0.07));
            assert!((e + SIGMA).abs() < 1e-3, "class {a}: {e}");
        }
    }

    /// Expected output carries the country total one for one (constant returns), with the part of the way to more capital that a
    /// quarter makes on top (RFC 0619), and the floor keeps the user cost positive when expected inflation passes the cost of capital.
    #[test]
    fn output_scales_the_total_and_the_floor_holds() {
        let mut r = rule(0.0);
        run(&mut r, 3, |_| obs([1.0, 0.5, 2.0], [0.07, 0.05]));
        let more = |_| {
            let mut o = obs([1.0, 0.5, 2.0], [0.07, 0.05]);
            o.output[0] = 110.0;
            o
        };
        let inflation = [INFLATION[0], 0.5];
        let order = run_at(&mut r, 3, more, &inflation);
        let part = |yearly: f64| 4.0 * (1.0 - libm::pow(1.0 - yearly, 0.25)) / INVESTMENT_RATE;
        let closing = part(CLOSING);
        let m = 1.0 + r.gain * 0.1;
        let want = m * (1.0 + closing * SALES * libm::log(m));
        assert!((total(&order, 0, 0) / total(&r.reference, 0, 0) - want).abs() < 1e-12);
        // country 1's user cost reaches its orders a year later (RFC 0633)
        assert_eq!(total(&order, 1, 0), total(&r.reference, 1, 0));
        let order = run_at(&mut r, 12, more, &inflation);
        let k = |c: f64, pi: f64| (c - pi).max(0.0) + r.delta[0];
        let worn = (4.0 * r.delta[0] + 1.5 * r.delta[1]) / 5.5;
        let long = 0.02 * (1.0 - crate::entry_exit::PASS_THROUGH);
        let want = libm::pow(k(0.05, 0.5) / k(0.05, 0.03), -SIGMA)
            * (1.0 - part(COST_CLOSING) * SIGMA * libm::log((long + worn) / (0.02 + worn)));
        assert!((total(&order, 1, 0) / total(&r.reference, 1, 0) - want).abs() < 1e-12);
    }

    /// A lasting drop of output by a tenth takes more than a tenth off orders in its first year, while firms run down what they
    /// no longer want, and a tenth in the end (RFCs 0598 and 0619).
    #[test]
    fn orders_overshoot_a_drop_of_output_and_settle_on_it() {
        let at = |y: f64| {
            let mut o = obs([1.0, 0.5, 2.0], [0.07, 0.05]);
            o.output[0] = y;
            o
        };
        let mut r = rule(0.0);
        run(&mut r, 3, |_| at(100.0));
        let mut fall = |months: u32| {
            let order = run(&mut r, months, |_| at(90.0));
            1.0 - total(&order, 0, 0) / total(&r.reference, 0, 0)
        };
        let (first, last) = (fall(12), fall(120));
        assert!(first > 0.12 && (last - 0.1).abs() < 1e-3, "{first} {last}");
    }

    /// A drop of output by a hundredth takes the same share off the orders of a country at its opening size, at half and at twice
    /// it (RFC 0665).
    #[test]
    fn a_change_moves_the_same_share_of_orders_at_any_size() {
        let fall = |size: f64| {
            let at = |y: f64| {
                move |_: u32| {
                    let mut o = obs([1.0, 0.5, 2.0], [0.07, 0.05]);
                    o.output[0] = y;
                    o
                }
            };
            let mut r = rule(0.0);
            run(&mut r, 3, at(100.0));
            let before = total(&run(&mut r, 1200, at(100.0 * size)), 0, 0);
            1.0 - total(&run(&mut r, 3, at(99.0 * size)), 0, 0) / before
        };
        let opening = fall(1.0);
        assert!(opening > 0.006, "{opening}");
        for size in [0.5, 2.0] {
            assert!(
                (fall(size) / opening - 1.0).abs() < 1e-9,
                "{size}: {}",
                fall(size)
            );
        }
    }

    /// The rule's part of a snapshot reads back to the same state, mid-quarter.
    #[test]
    fn rule_round_trips_mid_quarter() {
        let mut r = rule(1.0);
        run(&mut r, 14, base);
        let mut e = Encoder::default();
        r.encode(&mut e);
        let bytes = e.into_bytes();
        let mut d = Decoder::new(&bytes);
        assert!(OrderRule::next(&d));
        assert_eq!(OrderRule::decode(&mut d).unwrap(), r);
    }

    /// A snapshot missing the expectations a refresh set, or the warm-up base, is refused.
    #[test]
    fn decode_refuses_state_missing_for_its_phase() {
        let decode = |r: &OrderRule| {
            let mut e = Encoder::default();
            r.encode(&mut e);
            let bytes = e.into_bytes();
            OrderRule::decode(&mut Decoder::new(&bytes))
        };
        let mut r = rule(1.0);
        run(&mut r, 3 * WARM_UP, base);
        assert_eq!(decode(&r).unwrap(), r);
        let mut bad = r.clone();
        bad.expected_return.clear();
        assert!(decode(&bad).is_err());
        let mut bad = r.clone();
        bad.base_x.clear();
        assert!(decode(&bad).is_err());
        let mut bad = r;
        bad.months += QUARTER;
        assert!(decode(&bad).is_err());
    }
}
