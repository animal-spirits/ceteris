//! Population systems: ageing, demography, migration, moves between sectors and settlement.

use super::*;

/// System 223 (`specs/pop/SPEC.md`, RFC 0510): on the education tick (`Cadence::Annual { month:
/// 0 }`), right before system 220, the year's measure of the education drivers
/// ([`crate::pop::Drivers::measure`], #1647), then the year's rise of schooling (RFC 0736) and education progression at each province's
/// country's response. Persons only change levels within their cell's group and province;
/// ageing is system 220's, every month (ADR 0918). A no-op when population is off.
pub fn education(w: &mut EconWorld) {
    let inp = &*w.inputs;
    if let Some((d, cohorts)) = &mut w.pop {
        if let Some(p) = &mut d.education {
            p.drivers.measure();
            if !p.drivers.income_ratio.is_empty() {
                crate::schooling::year(&mut p.rate, &p.rise);
            }
        }
        let country: Vec<usize> = (0..inp.n_provinces()).map(|p| inp.country_of(p)).collect();
        if let (Some(health), Some(table), Some(p)) =
            (&mut d.health, &mut d.mortality, &d.education)
            && !p.drivers.income_ratio.is_empty()
        {
            health.year(table, cohorts, &country, |c| p.drivers.income_ratio(c));
            if let Some(f) = &mut d.fertility {
                let own = d.own_falls.as_deref_mut().unwrap_or_default();
                let small = d.small_falls.as_deref_mut().unwrap_or_default();
                crate::births::year(&mut f.tfr, cohorts, &country, own, small);
            }
        }
        d.year_in(cohorts, &country);
    }
}

/// Whether population is on with education progression, whose drivers systems 220 and 232
/// add to.
fn education_on(w: &EconWorld) -> bool {
    w.pop.as_ref().is_some_and(|(d, _)| d.education.is_some())
}

/// The education drivers' month of household income (#1647): per country, its pops' income of
/// this tick (E4) over its consumer price level ([`price_levels`]), and their persons. A
/// country whose level is not observed (no finite buyer price) adds nothing this month.
fn education_income(w: &mut EconWorld) {
    if !education_on(w) {
        return;
    }
    let level = price_levels(w);
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let (mut income, mut persons) = (vec![0.0; inp.n_countries()], vec![0.0; inp.n_countries()]);
    for (c, pops) in lay.country_pops.iter().enumerate() {
        if !(level[c] > 0.0 && level[c].is_finite()) {
            continue;
        }
        let paid: Vec<f64> = pops.iter().map(|&k| w.income[k as usize]).collect();
        let heads: Vec<f64> = pops
            .iter()
            .map(|&k| w.people.population[k as usize])
            .collect();
        income[c] = fixed_sum(&paid) / level[c];
        persons[c] = fixed_sum(&heads);
    }
    if let Some((d, _)) = &mut w.pop
        && let Some(p) = &mut d.education
    {
        p.drivers.add_income(&income, &persons);
    }
}

/// The education drivers' month of education spending (#1647), called by system 232 with each
/// country's `education` of the tick's budget, minor units: over the country's consumer price
/// level, and the persons in [`crate::pop::STUDENT_BANDS`] of its provinces. A country whose
/// level is not observed adds nothing this month. A no-op without education progression.
pub(super) fn education_spending(w: &mut EconWorld, education: &[i128]) {
    if !education_on(w) {
        return;
    }
    let level = price_levels(w);
    let inp = &*w.inputs;
    let nc = inp.n_countries();
    assert_eq!(education.len(), nc, "one education budget per country");
    let Some((d, cohorts)) = &mut w.pop else {
        return;
    };
    let mut students = vec![0u64; nc];
    for p in 0..inp.n_provinces() {
        students[inp.country_of(p)] += cohorts.in_bands(p, crate::pop::STUDENT_BANDS);
    }
    let (mut spend, mut heads) = (vec![0.0; nc], vec![0.0; nc]);
    for c in 0..nc {
        if level[c] > 0.0 && level[c].is_finite() {
            spend[c] = education[c] as f64 / level[c];
            heads[c] = students[c] as f64;
        }
    }
    if let Some(p) = &mut d.education {
        p.drivers.add_spending(&spend, &heads);
    }
}

/// System 220 (`specs/pop/SPEC.md`): the education drivers' month of household income
/// (#1647), then on the month-start stock each cell's deaths, at its country's Brass table and
/// rate factors with disease's excess hazard, and its exits to the next age group, 10-14's
/// split on entry to 15-19 (ADRs 0917, 0918, 0731); then fertility and the disease step, every
/// tick; system 223 progresses education before it on the education tick. Checks each
/// province's change against its births less deaths. A no-op when population is off.
pub fn demography(w: &mut EconWorld) {
    education_income(w);
    let inp = &*w.inputs;
    let Some((d, cohorts)) = &mut w.pop else {
        return;
    };
    let before = cohorts.province_totals();
    let country: Vec<usize> = (0..inp.n_provinces()).map(|p| inp.country_of(p)).collect();
    let mut extra = w.disease.as_ref().map(|(dis, cov)| dis.excess_q(cov));
    let epidemic = std::mem::take(&mut w.scratch.epidemic_deaths);
    if !epidemic.is_empty() {
        let all = extra.get_or_insert_with(|| vec![0.0; epidemic.len()]);
        for (q, more) in all.iter_mut().zip(&epidemic) {
            *q += more;
        }
    }
    let flows = d.month_with(cohorts, &country, extra.as_deref());
    if let Some((dis, cov)) = &mut w.disease {
        dis.step(cov);
    }
    let at = |v: &[u64], p: usize| i128::from(v.get(p).copied().unwrap_or(0));
    w.pop_drift = breach(&before, &cohorts.province_totals(), |p| {
        at(&flows.births, p) - at(&flows.deaths, p)
    });
}

/// The first province whose head count changed by other than `expected`, with the excess.
pub(super) fn breach(
    before: &[u64],
    after: &[u64],
    expected: impl Fn(usize) -> i128,
) -> Option<(usize, i64)> {
    before
        .iter()
        .zip(after)
        .enumerate()
        .find_map(|(p, (&b, &a))| {
            let excess = i128::from(a) - i128::from(b) - expected(p);
            (excess != 0).then(|| (p, i64::try_from(excess).unwrap_or(i64::MAX)))
        })
}

/// Each province's wage in the numeraire, at its currency's rate (ADR 0714).
pub(crate) fn province_wages(w: &EconWorld) -> Vec<f64> {
    let rate = province_rates(&w.currencies, &w.inputs);
    if rate.is_empty() {
        w.wage.clone()
    } else {
        w.wage.iter().zip(&rate).map(|(&x, &e)| x * e).collect()
    }
}

/// What somebody who moves to each province can expect to buy with their pay (Harris and Todaro 1970; ADR 1324): the wage over the
/// province's price level, times those in work over those in work at the natural rate of employment.
pub(crate) fn expected_wages(w: &EconWorld) -> Vec<f64> {
    let inp = &*w.inputs;
    let one: Vec<Vec<u32>> = (0..inp.n_provinces()).map(|i| vec![i as u32]).collect();
    (w.price_levels(&one).iter().enumerate())
        .map(|(i, level)| {
            let (mut hired, mut natural) = (0.0, 0.0);
            for e in w.layout.enterprises(i) {
                hired += w.employment[e];
                natural += inp.enterprises.l0[e];
            }
            let natural = natural * w.labour_supply(i) / w.layout.labour_supply[i];
            // nowhere anyone works or anything is sold, the wage is all there is to go by
            let chance = if natural > 0.0 { hired / natural } else { 1.0 };
            let level = if level.is_finite() { *level } else { 1.0 };
            w.wage[i] / level * chance
        })
        .collect()
}

/// System 227 (`specs/pop/SPEC.md`): internal migration and capped international admissions on
/// the cohort cells. A no-op when population or migration is off. Moves persons between
/// provinces only, so each province's change must equal its arrivals less departures. Wages
/// are compared in the numeraire, at each province's currency rate (ADR 0714), or with `section.expected_wages` as
/// [`expected_wages`]. `draws(o)` is
/// origin `o`'s stream of the tick under [`crate::migration::KIND`] (ADR 0930).
pub fn migration(w: &mut EconWorld, tick: u32, draws: impl Fn(usize) -> Stream + Sync) {
    let Some(m) = &w.migration else {
        return;
    };
    let wage = if m.expected {
        expected_wages(w)
    } else {
        province_wages(w)
    };
    let (Some((_, cohorts)), Some(m)) = (&mut w.pop, &mut w.migration) else {
        return;
    };
    let country: Vec<usize> = (0..w.inputs.n_provinces())
        .map(|i| w.inputs.country_of(i))
        .collect();
    let before = cohorts.province_totals();
    let net = m.step(cohorts, &wage, &country, tick, draws).net;
    let moved = breach(&before, &cohorts.province_totals(), |p| i128::from(net[p]));
    w.pop_drift = w.pop_drift.or(moved);
}

/// System 225 (`specs/pop/SPEC.md`, P4 C2): a month of moves between the sectors of each province
/// on expected wages. A no-op without sector segments.
pub fn sector_switching(w: &mut EconWorld) {
    // under fixed prices no wage moves, so nobody does (ADR 0911)
    if w.params.fixed_prices {
        return;
    }
    if let Some(s) = &mut w.segments {
        let in_work = s.in_work(&w.inputs);
        s.switch(&in_work);
    }
}

/// System 229 (`specs/pop/SPEC.md`, P4 D3): monthly settlement class step after migration. Class
/// counts follow the cohort totals per province; classes only trade persons among themselves.
/// Each class reads the province wage times its premium P213 at the country's income, which
/// moves with the person-weighted real wage (ADRs 0698, 0700). A no-op when settlement is off.
pub fn settlement(w: &mut EconWorld) {
    let (Some((_, cohorts)), true) = (&w.pop, w.settlement.is_some()) else {
        return;
    };
    let totals: Vec<u64> = (0..cohorts.n_provinces())
        .map(|p| {
            cohorts.counts()[p * crate::pop::CELLS..(p + 1) * crate::pop::CELLS]
                .iter()
                .sum()
        })
        .collect();
    let level = price_levels(w);
    let inp = &*w.inputs;
    let (mut num, mut den) = (vec![0.0; inp.n_countries()], vec![0.0; inp.n_countries()]);
    for (p, (&x, &n)) in w.wage.iter().zip(&totals).enumerate() {
        let c = inp.country_of(p);
        num[c] += x * n as f64;
        den[c] += n as f64;
    }
    let real: Vec<f64> = num
        .iter()
        .zip(&den)
        .zip(&level)
        .map(|((n, d), l)| n / d / l)
        .collect();
    let s = w.settlement.as_mut().expect("checked above");
    s.sync_totals(&totals);
    let premia = s.premia(&real);
    let wage: Vec<f64> = w
        .wage
        .iter()
        .enumerate()
        .flat_map(|(p, &x)| {
            let x = x.max(crate::settlement::WAGE_FLOOR);
            premia[inp.country_of(p)].map(|r| x * libm::exp(r))
        })
        .collect();
    s.step(&wage);
}
