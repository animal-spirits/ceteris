//! Crises in a run, counted as Laeven and Valencia count them in the data (RFC 0614, spec 9.13): banking crises, currency
//! crises and house price busts by country, one start at a time.

use ceteris_econ::EconWorld;
use ceteris_econ::banks::HOME_LOSSES;
use ceteris_econ::systems::price_levels;
use ceteris_econ::world::{RESCUE, WRITE_OFF, to_numeraire};

/// The loans of insolvent borrowers and a year's losses, over all loans, at which banks' losses are severe (Laeven and Valencia
/// 2018: nonperforming loans above 20%).
pub const BAD_LOANS: f64 = 0.20;
/// What the government pays its banks in a year, over GDP, at which losses are severe (the same).
pub const RESTRUCTURING: f64 = 0.05;
/// The fall of a currency against the dollar in a year that is a crisis, a depreciation of 30% ...
pub const DEPRECIATION: f64 = 0.30;
/// ... where it is also this much above that of the year before (the same).
pub const FASTER: f64 = 0.10;
/// The fall of real house prices from their peak of the last four years that is a bust (Helbling and Terrones 2003).
pub const BUST: f64 = 0.14;
/// Months without the marks of a crisis before a new one can start: a crisis in the data ends within five years.
pub const APART: usize = 60;

/// Systemic banking crises by the year they started, 2000 to 2025, of the 165 countries of the database (Laeven and Valencia
/// 2026, Table A1, with the borderline cases).
pub const BANKING: [(&str, u16); 47] = [
    ("NIC", 2000),
    ("TUR", 2000),
    ("ARG", 2001),
    ("URY", 2002),
    ("DOM", 2003),
    ("GBR", 2007),
    ("USA", 2007),
    ("AUT", 2008),
    ("BEL", 2008),
    ("DNK", 2008),
    ("FRA", 2008),
    ("DEU", 2008),
    ("GRC", 2008),
    ("HUN", 2008),
    ("ISL", 2008),
    ("IRL", 2008),
    ("ITA", 2008),
    ("KAZ", 2008),
    ("LVA", 2008),
    ("LUX", 2008),
    ("MNG", 2008),
    ("NLD", 2008),
    ("PRT", 2008),
    ("RUS", 2008),
    ("SVN", 2008),
    ("ESP", 2008),
    ("SWE", 2008),
    ("CHE", 2008),
    ("UKR", 2008),
    ("NGA", 2009),
    ("CYP", 2011),
    ("GNB", 2014),
    ("KAZ", 2014),
    ("MDA", 2014),
    ("UKR", 2014),
    ("AZE", 2015),
    ("TCD", 2015),
    ("GNQ", 2015),
    ("AGO", 2016),
    ("STP", 2016),
    ("TJK", 2016),
    ("GHA", 2017),
    ("COG", 2017),
    ("NIC", 2018),
    ("LBN", 2019),
    ("VNM", 2022),
    ("LKA", 2023),
];

/// Currency crises, 2000 to 2017, of the same countries (Laeven and Valencia 2018, Table 1). Euro countries have none of their own.
pub const CURRENCY: [(&str, u16); 39] = [
    ("GHA", 2000),
    ("TUR", 2001),
    ("ARG", 2002),
    ("GAB", 2002),
    ("PRY", 2002),
    ("URY", 2002),
    ("VEN", 2002),
    ("DOM", 2003),
    ("HTI", 2003),
    ("ZWE", 2003),
    ("DMA", 2004),
    ("MDG", 2004),
    ("GRD", 2005),
    ("GIN", 2005),
    ("BLZ", 2007),
    ("ISL", 2008),
    ("SYC", 2008),
    ("BLR", 2009),
    ("COD", 2009),
    ("GHA", 2009),
    ("UKR", 2009),
    ("ZMB", 2009),
    ("VEN", 2010),
    ("ARG", 2013),
    ("BLZ", 2013),
    ("GHA", 2014),
    ("RUS", 2014),
    ("UKR", 2014),
    ("BLR", 2015),
    ("BRA", 2015),
    ("GRD", 2015),
    ("KAZ", 2015),
    ("MOZ", 2015),
    ("SWZ", 2015),
    ("ZMB", 2015),
    ("COD", 2016),
    ("EGY", 2016),
    ("NGA", 2016),
    ("BLZ", 2017),
];

/// Countries in the database.
pub const COUNTRIES: usize = 165;

/// House price busts per country and year: 20 in 14 industrial countries from 1970 to 2002 (Helbling and Terrones 2003).
pub const BUSTS: f64 = 20.0 / (14.0 * 32.75);

/// Starts per country and year in `list` from `from` to `to`, over `codes`, or over the whole database where it is empty.
pub fn observed(list: &[(&str, u16)], codes: &[String], (from, to): (u16, u16)) -> f64 {
    let mine = |c: &str| codes.is_empty() || codes.iter().any(|x| x == c);
    let n = list.iter().filter(|(c, _)| mine(c)).count();
    let countries = if codes.is_empty() {
        COUNTRIES
    } else {
        codes.len()
    };
    n as f64 / countries as f64 / f64::from(to - from + 1)
}

/// The three kinds counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crisis {
    /// Depositors ran on the country's banks, or its bad loans or its government's support for them were severe.
    Banking,
    /// Its currency fell sharply against that of the numeraire.
    Currency,
    /// Its real house prices fell far below their peak.
    Housing,
}

/// The start of a crisis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    /// Months since the watch began.
    pub month: usize,
    /// Index of the country.
    pub country: usize,
    /// What kind.
    pub kind: Crisis,
}

/// Reads a run month by month.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    months: usize,
    /// Per country, each month: units of its currency per unit of the numeraire's.
    rate: Vec<Vec<f64>>,
    /// Per country, each month: real house price, a mean over its provinces by their base value added.
    homes: Vec<Vec<f64>>,
    /// Per country, each month: what its government paid its banks, over a year's GDP at the base.
    rescue: Vec<Vec<f64>>,
    /// Per country, each month: what its banks lost on loans, minor units.
    lost: Vec<Vec<f64>>,
    /// Per country and kind, the last month with its marks.
    last: Vec<[Option<usize>; 3]>,
    /// The starts so far.
    pub starts: Vec<Start>,
}

impl Watch {
    /// Reads the month that `w` has just finished.
    pub fn month(&mut self, w: &EconWorld) {
        let inp = w.inputs();
        let nc = inp.n_countries();
        if self.last.is_empty() {
            self.rate = vec![Vec::new(); nc];
            self.homes = vec![Vec::new(); nc];
            self.rescue = vec![Vec::new(); nc];
            self.lost = vec![Vec::new(); nc];
            self.last = vec![[None; 3]; nc];
        }
        let (gdp, level) = (inp.base_gdp(), price_levels(w));
        let mut paid = vec![0.0; nc];
        if let Some(banks) = &w.banks {
            for x in w.ledger.journal().iter().filter(|x| x.flow == RESCUE) {
                if let Some(c) = banks.account.iter().position(|&a| a == x.to) {
                    paid[c] += to_numeraire(x.amount);
                }
            }
        }
        let (price, loans) = (house_prices(w), loans(w));
        for c in 0..nc {
            let e = w
                .currencies
                .as_ref()
                .map_or(1.0, |cur| cur.e[cur.of_country[c] as usize]);
            self.rate[c].push(1.0 / e);
            self.homes[c].push(price[c]);
            self.rescue[c].push(paid[c] / (12.0 * gdp[c] * level[c]));
            let [all, stuck, lost] = loans[c];
            self.lost[c].push(lost);
            let year = &self.lost[c][self.months.saturating_sub(11)..];
            let bad = if all > 0.0 {
                (stuck + year.iter().sum::<f64>()) / all
            } else {
                0.0
            };
            let marks = [
                self.banks_fail(w, c, bad),
                currency_falls(&self.rate[c]),
                prices_bust(&self.homes[c]),
            ];
            let kinds = [Crisis::Banking, Crisis::Currency, Crisis::Housing];
            for (k, (&kind, marked)) in kinds.iter().zip(marks).enumerate() {
                if !marked {
                    continue;
                }
                let last = &mut self.last[c][k];
                if last.is_none_or(|t| self.months - t > APART) {
                    self.starts.push(Start {
                        month: self.months,
                        country: c,
                        kind,
                    });
                }
                *last = Some(self.months);
            }
        }
        self.months += 1;
    }

    /// Runs, or severe losses or support.
    fn banks_fail(&self, w: &EconWorld, c: usize, bad: f64) -> bool {
        let Some(book) = w.banks.as_ref().and_then(|b| b.books[c].as_ref()) else {
            return false;
        };
        let year = &self.rescue[c][self.months.saturating_sub(11)..];
        book.withdrawn.iter().any(|&x| x > 0)
            || bad > BAD_LOANS
            || year.iter().sum::<f64>() > RESTRUCTURING
    }

    /// Crises of `kind` per country and year.
    pub fn frequency(&self, kind: Crisis) -> f64 {
        let n = self.starts.iter().filter(|s| s.kind == kind).count();
        n as f64 / (self.last.len() * self.months) as f64 * 12.0
    }
}

/// Per country, what its banks have in loans, minor units; those of enterprises still overdrawn beyond what their owners
/// answer for; and what the banks lost this month.
pub(crate) fn loans(w: &EconWorld) -> Vec<[f64; 3]> {
    let inp = w.inputs();
    let mut out = vec![[0.0; 3]; inp.n_countries()];
    let Some(banks) = &w.banks else { return out };
    let lay = w.layout();
    for (e, &a) in lay.accounts.enterprise.iter().enumerate() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        let overdraft = -w.ledger.money(a).min(0) as f64;
        let unit = w.currencies.as_ref().map_or(1.0, |cur| cur.unit[c]);
        let owed = overdraft + banks.loans[e] as f64;
        out[c][0] += owed;
        if overdraft > 1.001 * lay.ent_loss_cap[e] as f64 * unit {
            out[c][1] += owed;
        }
        out[c][2] += w.scratch.lost_loans.get(e).map_or(0.0, |&x| x as f64);
    }
    for (i, (&debt, &fall)) in (banks.homes.debt.iter().zip(&banks.homes.fall)).enumerate() {
        let c = inp.country_of(i);
        out[c][0] += debt as f64;
        out[c][2] += HOME_LOSSES / 12.0 * fall * debt as f64;
    }
    for x in w.ledger.journal().iter().filter(|x| x.flow == WRITE_OFF) {
        if let Some(c) = banks.account.iter().position(|&a| a == x.from) {
            out[c][2] += x.amount as f64;
        }
    }
    out
}

/// Real house prices by country, means over provinces by base value added; 1 with housing off.
pub(crate) fn house_prices(w: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let mut sums = vec![[0.0; 2]; inp.n_countries()];
    for (&i, &va) in inp.enterprises.province.iter().zip(&inp.enterprises.va0) {
        let q = w
            .housing
            .as_ref()
            .map_or(1.0, |h| libm::exp(h.price[i as usize]));
        let s = &mut sums[inp.country_of(i as usize)];
        *s = [s[0] + va * q, s[1] + va];
    }
    sums.iter()
        .map(|&[x, n]| if n > 0.0 { x / n } else { 1.0 })
        .collect()
}

/// Whether the last month of `rate`, units per unit of the numeraire's currency, is a crisis.
fn currency_falls(rate: &[f64]) -> bool {
    let Some(now) = rate.len().checked_sub(1).filter(|&t| t >= 12) else {
        return false;
    };
    let year = |t: usize| rate[t] / rate[t - 12] - 1.0;
    let before = if now >= 24 { year(now - 12) } else { 0.0 };
    year(now) >= DEPRECIATION && year(now) >= before + FASTER
}

/// Whether the last month of `price` is [`BUST`] below the peak of the four years before.
fn prices_bust(price: &[f64]) -> bool {
    let from = price.len().saturating_sub(49);
    let peak = price[from..].iter().fold(0.0, |a: f64, &b| a.max(b));
    price.last().is_some_and(|&p| p < (1.0 - BUST) * peak)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_fall_of_a_currency_is_a_crisis_once() {
        let steady: Vec<f64> = (0..60).map(|t| 1.02f64.powi(t)).collect();
        // 27% a year for years is no crisis, and neither is 40% after 35%
        assert!(!currency_falls(&steady));
        let mut fast: Vec<f64> = (0..25)
            .map(|t| libm::pow(1.35f64, f64::from(t) / 12.0))
            .collect();
        fast.extend((1..13).map(|t| 1.35f64.powi(2) * libm::pow(1.4f64, f64::from(t) / 12.0)));
        assert!(!currency_falls(&fast));
        let mut jump = vec![1.0; 30];
        assert!(!currency_falls(&jump));
        jump.push(1.31);
        assert!(currency_falls(&jump));
    }

    #[test]
    fn a_bust_is_measured_from_the_peak_of_four_years() {
        let mut p = vec![1.0; 10];
        p.push(1.3);
        p.push(1.13);
        assert!(!prices_bust(&p));
        p.push(1.11);
        assert!(prices_bust(&p));
        p.extend([1.11; 49]);
        assert!(!prices_bust(&p));
    }
}
