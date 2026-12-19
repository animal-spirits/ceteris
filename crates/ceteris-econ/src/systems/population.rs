//! Population systems: ageing, demography, migration, the wage grid and settlement.

use super::*;

/// System 223 (`specs/pop/SPEC.md`, RFC 0510): ageing, then education progression, on the
/// ageing tick (`Cadence::Annual { month: 0 }`), right before system 220. Persons only change
/// cells within their province. A no-op when population is off.
pub fn ageing(w: &mut EconWorld) {
    if let Some((d, cohorts)) = &mut w.pop {
        d.year(cohorts);
    }
}

/// System 220 (`specs/pop/SPEC.md`): mortality with disease's excess hazard, fertility and the
/// disease step, every tick; system 223 ages the cohorts before it on the ageing tick. Checks
/// each province's change against its births less deaths. A no-op when population is off.
pub fn demography(w: &mut EconWorld) {
    let Some((d, cohorts)) = &mut w.pop else {
        return;
    };
    let before = cohorts.province_totals();
    let extra = w.disease.as_ref().map(|(dis, cov)| dis.excess_q(cov));
    let flows = d.month_with(cohorts, extra.as_deref());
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

/// System 227 (`specs/pop/SPEC.md`): internal migration and capped international admissions on
/// the cohort cells. A no-op when population or migration is off. Moves persons between
/// provinces only, so each province's change must equal its arrivals less departures. Wages
/// are compared in the numeraire, at each province's currency rate (ADR 0714).
pub fn migration(w: &mut EconWorld, tick: u32) {
    let rate = province_rates(&w.currencies, &w.inputs);
    let (Some((_, cohorts)), Some(m)) = (&mut w.pop, &mut w.migration) else {
        return;
    };
    let country: Vec<usize> = (0..w.inputs.n_provinces())
        .map(|i| w.inputs.country_of(i))
        .collect();
    let wage: Vec<f64> = if rate.is_empty() {
        w.wage.clone()
    } else {
        w.wage.iter().zip(&rate).map(|(&x, &e)| x * e).collect()
    };
    let before = cohorts.province_totals();
    let net = m.step(cohorts, &wage, &country, tick);
    let moved = breach(&before, &cohorts.province_totals(), |p| i128::from(net[p]));
    w.pop_drift = w.pop_drift.or(moved);
}

/// System 225 (`specs/pop/SPEC.md`, P4 C1 and C2): monthly split of the province wages over
/// sectors and skills and sector switching on them. A no-op when the wage grid is off.
pub fn wage_grid(w: &mut EconWorld) {
    if let Some(g) = &mut w.wage_grid {
        g.step(&w.wage);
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
