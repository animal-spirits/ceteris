//! The fiscal system at the start of a run (`section.fiscal`; `specs/money/SPEC.md`, Fiscal start;
//! ADRs 0883 to 0894, 0904, 0905 and 0974 to 0976): each country's rates and collection
//! efficiency inverted from its 2000 revenue on the bases the run itself has at tick 0, its
//! spending shares and interest rate. The opening debt waits for its holders' account (#1657).

use std::sync::Arc;

use ceteris_core::sim::Sim;

use crate::edit::EditError;
use crate::energy_policy::{EnergyPolicy, EnergyWedges, N_ENERGY_GOODS};
use crate::fiscal::{
    CORPORATE, EXCISES, Fiscal, Government, Instrument, N_REVENUE, N_SPENDING, ROYALTIES,
    SEIGNIORAGE, TARIFFS, VAT,
};
use crate::world::{EconWorld, MINOR_PER_UNIT};

/// One row of `econ_revenue`: a country's receipts of an instrument in 2000, over its GDP.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Revenue {
    /// Receipts over GDP.
    pub revenue: f64,
    /// The part of `revenue` that no published rate prices (ADR 0904).
    pub unrated: f64,
    /// The rate in law on 1 January 2000 (ADR 0883), zero where none is published.
    pub statutory_rate: f64,
    /// Whether `statutory_rate` is the country's own published rate.
    pub rate_published: bool,
    /// The share of the base that pays no tax (ADR 0902).
    pub informality: f64,
}

/// One country's rows of the three fiscal tables (ADR 0883), amounts over 2000 GDP.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CountryStart {
    /// Receipts by instrument, in `fiscal.rs`'s order.
    pub revenue: [Revenue; N_REVENUE],
    /// Revenue outside the eight instruments.
    pub other_revenue: f64,
    /// Primary spending by category.
    pub spending: [f64; N_SPENDING],
    /// Gross debt at the end of 1999.
    pub debt: f64,
    /// Annual rate on that debt.
    pub interest_rate: f64,
    /// World Bank region, where the donor of a country without a collection efficiency of its
    /// own is looked for first (ADR 0974); empty for a merged row.
    pub region: String,
}

/// The goods whose producers pay royalties, of the ten (ADR 0970).
const EXTRACTIVE: [&str; 2] = ["Crude oil, gas and refined fuels", "Coal and other mining"];

/// The goods system 233's wedges act on, of the ten: crude oil and refined fuels are one good.
const ENERGY: [&str; N_ENERGY_GOODS] = [EXTRACTIVE[0], EXTRACTIVE[0], "Electricity and utilities"];
/// Index of refined fuels, which the pack's wedges are on, among them.
const FUELS: usize = 1;

/// Switches the fiscal system on in `w`, before its first tick, from the tables in its inputs, and
/// returns the notes the section leaves: each clamp, each published rate left unused and each
/// gap between the table's trade taxes and the run's (ADR 0884). With `energy`, the fuel taxes and
/// subsidies of the origin go on first, as system 233's wedges, and the excises meet what is left
/// of their receipts (ADR 1001).
///
/// # Errors
///
/// `target` refused by name: without the tables, with no extractive good among the goods, and
/// for a country whose receipts no rate up to 1 can collect on the run's own base.
pub fn open(w: &mut EconWorld, target: &str, energy: bool) -> Result<Vec<String>, EditError> {
    let mut opened = w.clone();
    let notes = start(&mut opened, target, energy)?;
    *w = opened;
    Ok(notes)
}

fn start(w: &mut EconWorld, target: &str, energy: bool) -> Result<Vec<String>, EditError> {
    let mut start = w
        .inputs()
        .fiscal
        .clone()
        .ok_or_else(|| EditError::NoTable {
            target: target.to_string(),
            table: "econ_fiscal".into(),
        })?;
    let refuse = |detail: String| EditError::NoStart {
        target: target.to_string(),
        detail,
    };
    let names = &w.inputs().goods.name;
    let extractive: Vec<usize> = (0..names.len())
        .filter(|&g| EXTRACTIVE.contains(&names[g].as_str()))
        .collect();
    if extractive.len() != EXTRACTIVE.len() {
        return Err(refuse("the goods are not the ten of ADR 0970".into()));
    }
    let gdp: Vec<f64> = (w.inputs().base_gdp().iter())
        .map(|y| y * MINOR_PER_UNIT)
        .collect();

    let mut energy_notes = Vec::new();
    if energy {
        let fuels = w
            .inputs()
            .energy
            .clone()
            .ok_or_else(|| EditError::NoTable {
                target: target.to_string(),
                table: "econ_energy_wedges".into(),
            })?;
        // what fuel took in 2000 comes out of the excises, never more than all of them
        let due: Vec<f64> = (fuels.iter().zip(&*start))
            .map(|(f, s)| f.clamp(0.0, s.revenue[EXCISES].revenue))
            .collect();
        for (c, (f, due)) in fuels.iter().zip(&due).enumerate() {
            let what = if *f < 0.0 {
                format!(
                    "fuel sold {:.2}% of GDP below its untaxed price",
                    -100.0 * f
                )
            } else if f > due {
                format!(
                    "fuel taxes of {:.2}% of GDP held to the {:.2}% of all excises",
                    100.0 * f,
                    100.0 * due
                )
            } else {
                continue;
            };
            energy_notes.push(at(c, EXCISES, &what));
        }
        let paid: Vec<f64> = due.iter().zip(&gdp).map(|(f, y)| f * y).collect();
        let government = blank(&start, extractive.clone());
        w.energy = Some(wedges(w, &government, &paid).map_err(refuse)?);
        for (s, due) in Arc::make_mut(&mut start).iter_mut().zip(&due) {
            s.revenue[EXCISES].revenue -= due;
        }
    }

    // the bases of tick 0 (ADR 0975): once with every rate zero, and once with the royalties,
    // which come out of the profit pool before corporate tax reads it
    let mut government = blank(&start, extractive);
    let bases = first_bases(w, &government).map_err(refuse)?;
    for (c, s) in start.iter().enumerate() {
        government.fiscal[c].instruments[ROYALTIES] =
            royalties(s, gdp[c], bases[c][ROYALTIES]).map_err(|e| refuse(at(c, ROYALTIES, &e)))?;
    }
    let bases = first_bases(w, &government).map_err(refuse)?;
    let mut people = vec![0.0; start.len()];
    let provinces = &w.inputs().provinces;
    for (&c, n) in provinces.country.iter().zip(&provinces.population) {
        people[c as usize] += n;
    }
    let (rates, mut notes) = invert(&start, &gdp, &people, &bases).map_err(refuse)?;
    notes.append(&mut energy_notes);
    for ((f, rates), s) in government.fiscal.iter_mut().zip(rates).zip(start.iter()) {
        for (i, (rate, capacity)) in rates.into_iter().enumerate() {
            if i != ROYALTIES {
                f.instruments[i] = Instrument {
                    rate,
                    base: 0,
                    informality: s.revenue[i].informality,
                    capacity,
                };
            }
        }
    }
    for (c, s) in start.iter().enumerate() {
        let (table, run) = (
            s.revenue[TARIFFS].revenue * gdp[c],
            bases[c][TARIFFS] as f64,
        );
        if (table - run).abs() > 0.5 {
            notes.push(format!(
                "country {c}: trade taxes of {:.3}% of GDP in the run, {:.3}% in the table",
                100.0 * run / gdp[c],
                100.0 * table / gdp[c]
            ));
        }
    }
    // the accounts that hold a government's opening debt move every world golden, so they land
    // apart (marked shortcut, #1657); a government starts at zero and borrows from there
    if start.iter().any(|s| s.debt > 0.0) {
        notes.push("the debt of 2000 is left out until its holders have an account (#1657)".into());
    }
    w.open_fiscal(government);
    w.scratch.fiscal.on_bases = true;
    Ok(notes)
}

/// Each country's spending shares and interest rate, with every tax at zero.
fn blank(start: &[CountryStart], extractive: Vec<usize>) -> Government {
    let none = Instrument {
        rate: 0.0,
        base: 0,
        informality: 0.0,
        capacity: 1.0,
    };
    // P22 at zero and compliance 1 (ADR 0890)
    let fiscal = Fiscal {
        instruments: [none; N_REVENUE],
        compliance: 1.0,
        depreciation: 0.0,
        build_rate: 0.0,
    };
    let mut g = Government::uniform(
        start.len(),
        fiscal,
        [0.0; N_SPENDING],
        [0.0; N_REVENUE],
        0.0,
    );
    for (c, s) in start.iter().enumerate() {
        let total = s.revenue.iter().map(|r| r.revenue).sum::<f64>() + s.other_revenue;
        if total > 0.0 {
            g.spending_share[c] = s.spending.map(|x| x / total);
        }
        g.interest_rate[c] = libm::pow(1.0 + s.interest_rate, 1.0 / 12.0) - 1.0;
    }
    g.extractive = extractive;
    g
}

/// The wedge per unit on refined fuels at which each country's buyers pay `due` in the first tick
/// (minor units), over the units they buy in it, which their base prices already hold (ADR 1001);
/// none where nothing is due, as where fuel sold below its untaxed price: no account paid that
/// gap (ADR 1000).
fn wedges(w: &EconWorld, government: &Government, due: &[f64]) -> Result<EnergyPolicy, String> {
    let names = &w.inputs().goods.name;
    let good = |n: &str| {
        let found = names.iter().position(|g| g == n);
        found.ok_or_else(|| format!("no good named {n}"))
    };
    let mut policy = EnergyPolicy {
        goods: [good(ENERGY[0])?, good(ENERGY[1])?, good(ENERGY[2])?],
        countries: vec![EnergyWedges::default(); due.len()],
    };
    for (e, &due) in policy.countries.iter_mut().zip(due) {
        let start = if due > 0.0 { MINOR_PER_UNIT as i128 } else { 0 };
        (e.wedge[FUELS], e.base[FUELS]) = (start, start);
    }
    // the first tick's prices are not the base's everywhere, so the units bought move a little
    // with the wedge, and each pass takes the wedge from the units of the last
    for _ in 0..WEDGE_PASSES {
        let mut probe = w.clone();
        probe.energy = Some(policy.clone());
        let sim = first_tick(probe, government)?;
        let paid = &sim.world().scratch.fiscal.wedges;
        for (c, (e, &due)) in policy.countries.iter_mut().zip(due).enumerate() {
            let wedge = &mut e.wedge[FUELS];
            if *wedge == 0 {
                continue;
            }
            if paid[c][0] <= 0 {
                return Err(format!("country {c}: fuel taxes where no fuel is bought"));
            }
            *wedge = (*wedge as f64 * due / paid[c][0] as f64).round_ties_even() as i128;
            e.base[FUELS] = *wedge;
        }
    }
    Ok(policy)
}

/// Passes that set the fuel wedges: on the CI pack the fourth finds every fuel tax within the
/// rounding of its wedge, below 0.1%.
const WEDGE_PASSES: usize = 4;

/// The first tick of `w` under `government`.
fn first_tick(mut w: EconWorld, government: &Government) -> Result<Sim<EconWorld>, String> {
    w.open_fiscal(government.clone());
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.run_until(1)
        .map_err(|v| format!("the first tick without taxes halts: {v}"))?;
    Ok(sim)
}

/// The bases each instrument has in the first tick of `w` under `government`, which spends as
/// it will: nothing the fiscal system pays or takes reaches a base within the tick.
fn first_bases(w: &EconWorld, government: &Government) -> Result<Vec<[i128; N_REVENUE]>, String> {
    let sim = first_tick(w.clone(), government)?;
    let g = sim.world().fiscal.as_ref().expect("opened");
    Ok((g.fiscal.iter())
        .map(|f| f.instruments.map(|x| x.base))
        .collect())
}

fn at(c: usize, i: usize, what: &str) -> String {
    format!("country {c}, instrument {i}: {what}")
}

/// Royalties: capacity 1, informality 0, the rate that meets the revenue on the sales.
fn royalties(s: &CountryStart, gdp: f64, sales: i128) -> Result<Instrument, String> {
    let due = s.revenue[ROYALTIES].revenue * gdp;
    let rate = effective(due, sales as f64)?;
    Ok(Instrument {
        rate,
        base: 0,
        informality: 0.0,
        capacity: 1.0,
    })
}

/// `due / base`, zero where nothing is due.
fn effective(due: f64, base: f64) -> Result<f64, String> {
    if due <= 0.0 {
        return Ok(0.0);
    }
    if base <= 0.0 {
        return Err("receipts on a zero formal base".into());
    }
    let rate = due / base;
    if rate > 1.0 {
        return Err(format!("needs a rate of {rate:.3}"));
    }
    Ok(rate)
}

/// Per country, the (rate, capacity) of each instrument that meets the 2000 revenue on `bases`
/// (ADRs 0884, 0894 and 0905), `gdp` a month's in minor units and `people` its population, with the notes; or why a country
/// has none. Trade taxes and seigniorage have rate 0; royalties are the caller's.
#[allow(clippy::type_complexity)]
pub fn invert(
    start: &[CountryStart],
    gdp: &[f64],
    people: &[f64],
    bases: &[[i128; N_REVENUE]],
) -> Result<(Vec<[(f64, f64); N_REVENUE]>, Vec<String>), String> {
    let mut notes = Vec::new();
    // VAT and corporate tax at a published rate: (rate, capacity)
    let mut rated = vec![[None; N_REVENUE]; start.len()];
    for (c, s) in start.iter().enumerate() {
        for i in [VAT, CORPORATE] {
            let r = &s.revenue[i];
            if !r.rate_published {
                continue;
            }
            let (due, unrated) = (r.revenue * gdp[c], r.unrated * gdp[c]);
            if due <= 0.0 || due <= unrated || r.statutory_rate <= 0.0 {
                notes.push(at(c, i, "its published rate is not used"));
                continue;
            }
            let formal = (1.0 - r.informality) * bases[c][i] as f64;
            if formal <= 0.0 {
                return Err(at(c, i, "receipts on a zero formal base"));
            }
            let kappa = (due - unrated) / (r.statutory_rate * formal);
            if kappa > 1.0 {
                notes.push(at(
                    c,
                    i,
                    &format!("a collection efficiency of {kappa:.3} held to 1"),
                ));
            }
            let kappa = kappa.min(1.0);
            let rate = if unrated == 0.0 && kappa < 1.0 {
                r.statutory_rate
            } else {
                effective(due, kappa * formal).map_err(|e| at(c, i, &e))?
            };
            rated[c][i] = Some((rate, kappa));
        }
    }
    let own: Vec<Option<f64>> = (rated.iter())
        .map(|r| r[VAT].or(r[CORPORATE]).map(|(_, kappa)| kappa))
        .collect();
    let income: Vec<f64> = (gdp.iter().zip(people))
        .map(|(y, n)| libm::log(y / n))
        .collect();
    let mut out = Vec::with_capacity(start.len());
    for (c, s) in start.iter().enumerate() {
        let adm = own[c].or_else(|| donor(c, start, &income, &own));
        let mut row = [(0.0, 1.0); N_REVENUE];
        for (i, slot) in row.iter_mut().enumerate() {
            if [TARIFFS, ROYALTIES, SEIGNIORAGE].contains(&i) {
                continue;
            }
            if let Some(x) = rated[c][i] {
                *slot = x;
                continue;
            }
            let r = &s.revenue[i];
            let due = r.revenue * gdp[c];
            let kappa = match adm {
                Some(k) => k,
                None if due <= 0.0 => 1.0,
                None => return Err(at(c, i, "no country has a collection efficiency to give")),
            };
            let formal = (1.0 - r.informality) * bases[c][i] as f64;
            *slot = (
                effective(due, kappa * formal).map_err(|e| at(c, i, &e))?,
                kappa,
            );
        }
        out.push(row);
    }
    Ok((out, notes))
}

/// The collection efficiency of `c`'s donor: of the countries with their own, those of its region
/// if any, the one with the closest log GDP per person, the first on a tie.
fn donor(c: usize, start: &[CountryStart], income: &[f64], own: &[Option<f64>]) -> Option<f64> {
    let region = &start[c].region;
    let pool = |near: bool| {
        (0..start.len())
            .filter(|&k| k != c && (!near || start[k].region == *region))
            .filter_map(|k| Some(((income[k] - income[c]).abs(), own[k]?)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let near = if region.is_empty() { None } else { pool(true) };
    near.or_else(|| pool(false)).map(|(_, kappa)| kappa)
}
