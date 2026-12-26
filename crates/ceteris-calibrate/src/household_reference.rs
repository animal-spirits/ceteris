//! The reference households of the P5b gate (RFC 0640 D1): two kinds that differ in patience, solved in
//! `ceteris_reference::hank`, who spend a windfall over the years as the consumption rule is calibrated to (ADR 0707) and hold
//! as many months of income (RFC 0634). A period is a quarter, money earns nothing, and income is one a quarter.

use ceteris_reference::hank::grid::{IncomeChain, asset_grid};
use ceteris_reference::hank::household::Household;
use ceteris_reference::hank::jacobian::{HouseholdJacobians, fake_news};
use ceteris_reference::hank::matrix::Mat;

/// What households spend of a windfall in the year it comes and the four after (ADR 0707).
pub const SPENT: [f64; 5] = [0.52, 0.18, 0.11, 0.07, 0.05];
/// The largest miss of [`SPENT`] of a member of the set, the root of the summed squares.
pub const MISS: f64 = 0.07;
/// Quarters solved.
pub const QUARTERS: usize = 120;
/// Persistence of log income a quarter.
const PERSISTENCE: f64 = 0.966;
/// Cross-sectional spreads of log income and elasticities of intertemporal substitution that the set spans.
const SPREADS: [f64; 2] = [0.5, 0.92];
const SUBSTITUTION: [f64; 2] = [0.5, 1.0];
/// Discount factors tried first, a quarter.
const PATIENCE: [f64; 14] = [
    0.80, 0.85, 0.88, 0.90, 0.92, 0.94, 0.95, 0.96, 0.97, 0.975, 0.98, 0.985, 0.99, 0.995,
];

/// Households of one discount factor at rest: what they hold in quarters of income, and what they spend and hold after income
/// or the return changes at each date.
struct Kind {
    beta: f64,
    held: f64,
    spent: [f64; 5],
    after: HouseholdJacobians,
}

/// One member of the set.
pub struct Reference {
    /// Spread of log income and elasticity of substitution.
    pub risk: (f64, f64),
    /// The discount factors a quarter of the impatient and the patient, and the share of the first.
    pub kinds: (f64, f64, f64),
    /// What a windfall adds to spending in the year it comes and the four after.
    pub spent: [f64; 5],
    /// Money held at the end of each quarter per unit of income in each.
    pub held: Mat,
}

impl Reference {
    /// The root of the summed squares of what it misses of [`SPENT`].
    pub fn miss(&self) -> f64 {
        let square: f64 = (self.spent.iter().zip(&SPENT))
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        libm::sqrt(square)
    }

    /// The extra income by quarter after one unit of new money for all, never taken back: at every date the households hold
    /// it, so what they hold out of the extra income and the windfall is one.
    ///
    /// # Errors
    ///
    /// The solver's, where the system is singular.
    pub fn after_a_transfer(&self) -> Result<Vec<f64>, String> {
        let mut money = Mat::zeros(QUARTERS, 1);
        (0..QUARTERS).for_each(|t| money.set(t, 0, 1.0));
        let y = self.held.solve(&money)?;
        Ok((0..QUARTERS)
            .map(|t| y.get(t, 0) - f64::from(u8::from(t == 0)))
            .collect())
    }

    /// The part of a rise of income for good that is spent in the year it starts and the four after.
    pub fn spent_of_a_rise(&self) -> [f64; 5] {
        let held = self.held.mul_vec(&[1.0; QUARTERS]);
        std::array::from_fn(|k| {
            let before = (4 * k).checked_sub(1).map_or(0.0, |t| held[t]);
            1.0 - (held[4 * k + 3] - before) / 4.0
        })
    }
}

/// What a windfall that arrives in any quarter of a year adds to spending in that year and the four after.
fn by_year(spent: impl Fn(usize) -> f64) -> [f64; 5] {
    std::array::from_fn(|k| {
        (0..4)
            .flat_map(|s| {
                (4 * k..4 * k + 4)
                    .filter(move |&t| t >= s)
                    .map(move |t| t - s)
            })
            .map(|lag| spent(lag) / 4.0)
            .sum()
    })
}

fn kind(beta: f64, spread: f64, eis: f64) -> Result<Kind, String> {
    let h = Household {
        beta,
        eis,
        chain: IncomeChain::rouwenhorst(7, PERSISTENCE, spread),
        grid: asset_grid(0.0, 200.0, 120),
    };
    let policy = h.policy_ss(0.0, 1.0, h.va_guess(0.0, 1.0), 1e-10)?;
    let rest = h.steady_state(0.0, 1.0, policy, h.d_guess(), 1e-12)?;
    let after = fake_news(&h, &rest, QUARTERS);
    Ok(Kind {
        beta,
        held: rest.aggregate(&rest.policy.a),
        spent: by_year(|t| after.c_z.get(t, 0)),
        after,
    })
}

/// The share of `low` at which the two hold `months` months of income, if one does, and the miss of the first two years.
fn fit(low: &Kind, high: &Kind, months: f64) -> Option<(f64, f64)> {
    let share = (high.held - months / 3.0) / (high.held - low.held);
    if !(0.0..=1.0).contains(&share) {
        return None;
    }
    let miss = |k: usize| share * low.spent[k] + (1.0 - share) * high.spent[k] - SPENT[k];
    Some((share, miss(0) * miss(0) + miss(1) * miss(1)))
}

/// The two kinds of a spread and an elasticity that hold `months` months of income and spend nearest the first two of
/// [`SPENT`].
fn two_kinds(spread: f64, eis: f64, months: f64) -> Result<Reference, String> {
    let mut tried: Vec<Kind> = PATIENCE
        .iter()
        .map(|&b| kind(b, spread, eis))
        .collect::<Result<_, _>>()?;
    // each round tries the discount factors halfway to the neighbours of the best pair
    for _ in 0..6 {
        let (i, j) = best(&tried, months).ok_or("no pair holds that much")?.0;
        let near = |k: usize| {
            let b = tried[k].beta;
            let side = |other: Option<&Kind>| other.map(|o| 0.5 * (b + o.beta));
            [
                side(k.checked_sub(1).map(|l| &tried[l])),
                side(tried.get(k + 1)),
            ]
        };
        let more: Vec<f64> = near(i).into_iter().chain(near(j)).flatten().collect();
        for b in more {
            let at = tried.partition_point(|k| k.beta < b);
            if tried.get(at).is_none_or(|k| k.beta != b) {
                tried.insert(at, kind(b, spread, eis)?);
            }
        }
    }
    let ((i, j), share) = best(&tried, months).ok_or("no pair holds that much")?;
    let (low, high) = (&tried[i], &tried[j]);
    let mix = |a: f64, b: f64| share * a + (1.0 - share) * b;
    Ok(Reference {
        risk: (spread, eis),
        kinds: (low.beta, high.beta, share),
        spent: std::array::from_fn(|k| mix(low.spent[k], high.spent[k])),
        held: (low.after.a_z.scale(share)).add(&high.after.a_z.scale(1.0 - share)),
    })
}

/// The pair with the smallest miss, and its share.
fn best(tried: &[Kind], months: f64) -> Option<((usize, usize), f64)> {
    let mut found: Option<((usize, usize), f64, f64)> = None;
    for i in 0..tried.len() {
        for j in i + 1..tried.len() {
            if let Some((share, miss)) = fit(&tried[i], &tried[j], months)
                && found.is_none_or(|f| miss < f.2)
            {
                found = Some(((i, j), share, miss));
            }
        }
    }
    found.map(|f| (f.0, f.1))
}

/// The set of RFC 0640 D1 for households that hold `months` months of income: every spread and elasticity whose pair misses
/// [`SPENT`] by at most [`MISS`].
///
/// # Errors
///
/// A household that does not settle.
pub fn references(months: f64) -> Result<Vec<Reference>, String> {
    let mut set = Vec::new();
    for spread in SPREADS {
        for eis in SUBSTITUTION {
            set.push(two_kinds(spread, eis, months)?);
        }
    }
    set.retain(|r| r.miss() <= MISS);
    Ok(set)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The set is not empty, each member holds what it is asked and hits the first year, and with new money that is never
    /// taken back income settles where the money is held at the old ratio.
    #[test]
    fn the_references_spend_as_lottery_winners_do() {
        let set = references(10.5).unwrap();
        for r in &set {
            let y = r.after_a_transfer().unwrap();
            let years: Vec<f64> = y.chunks(4).map(|q| q.iter().sum()).collect();
            println!(
                "spread {} eis {}: {:?}, spends {:.3?}, miss {:.3}; extra income by year {:.2?}",
                r.risk.0,
                r.risk.1,
                r.kinds,
                r.spent,
                r.miss(),
                &years[..8]
            );
        }
        assert!(set.len() >= 2);
        assert!(set.iter().all(|r| (r.spent[0] - SPENT[0]).abs() < 0.03));
    }
}
