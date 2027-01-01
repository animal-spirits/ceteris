//! The fiscal system at the start of a run (`section.fiscal`; `specs/money/SPEC.md`, Fiscal start;
//! ADRs 0883 to 0894, 0904, 0905 and 0974 to 0976): each country's rates and collection
//! efficiency inverted from its 2000 revenue on the bases the run itself has at tick 0, its
//! spending shares and interest rate. The debt of 2000 opens against its holders' account (ADR 0869).

use std::sync::Arc;

use ceteris_core::sim::Sim;

use crate::edit::EditError;
use crate::energy_policy::{EnergyPolicy, EnergyWedges, N_ENERGY_GOODS};
use crate::fiscal::{
    BUYING, BudgetRule, CORPORATE, EXCISES, Fiscal, Government, Instrument, N_REVENUE, N_SPENDING,
    PAYROLL, PERSONAL_INCOME, Purchases, ROYALTIES, SEIGNIORAGE, TARIFFS, VAT,
};
use crate::named_goods;
use crate::systems::{largest_remainder, pay};
use crate::world::{EconWorld, MINOR_PER_UNIT, TAX, to_minor};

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

/// P366: what a tax takes of its base at the start of a run where the whole base would not bring in
/// the revenue of the table, as Norway's 28 and 50 percent on petroleum in 2000 (ADR 1320).
pub const P366: f64 = 0.78;

/// Why [`invert`] finds no rates.
#[derive(Clone, Debug, PartialEq)]
pub enum Unmet {
    /// Every country and instrument whose receipts are more than its base, and how many times as much.
    Receipts(Vec<(usize, usize, f64)>),
    /// A country and an instrument that need a collection efficiency where no country has one.
    Efficiency(usize, usize),
}

impl std::fmt::Display for Unmet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Receipts(all) => {
                let each = all
                    .iter()
                    .map(|&(c, i, need)| at(c, i, &format!("needs a rate of {need:.3}")));
                f.write_str(&each.collect::<Vec<_>>().join("; "))
            }
            Self::Efficiency(c, i) => f.write_str(&at(
                *c,
                *i,
                "no country has a collection efficiency to give",
            )),
        }
    }
}

/// The goods system 233's wedges act on. Among the ten, crude oil and refined fuels are one good.
const ENERGY: [&[&str]; N_ENERGY_GOODS] = [
    &named_goods::CRUDE,
    &named_goods::REFINED,
    &named_goods::POWER,
];
/// Index of refined fuels, which the pack's wedges are on, among them.
const FUELS: usize = 1;

/// Switches the fiscal system on in `w`, before its first tick, from the tables in its inputs, and
/// returns the notes the section leaves: each clamp, each tax held to what its base can bear, each
/// published rate left unused and each gap between the table's trade taxes and the run's (ADR 0884). With `energy`, the fuel taxes and
/// subsidies of the origin go on first, as system 233's wedges, and the excises meet what is left
/// of their receipts (ADR 1001).
///
/// # Errors
///
/// `target` refused by name: without the tables, with no extractive good among the goods, for a country
/// whose royalties are more than what it digs, and where no country has a collection efficiency.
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
    let extractive = extractive(w).map_err(refuse)?;
    let gdp = monthly_gdp(w);

    let mut energy_notes = Vec::new();
    let mut fuel_taxes = None;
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
        fuel_taxes = Some(
            due.iter()
                .zip(&gdp)
                .map(|(f, y)| f * y)
                .collect::<Vec<f64>>(),
        );
        for (s, due) in Arc::make_mut(&mut start).iter_mut().zip(&due) {
            s.revenue[EXCISES].revenue -= due;
        }
    }

    let (mut government, bases, mut held) =
        opening(w, &start, extractive, &gdp, fuel_taxes.as_deref()).map_err(refuse)?;
    let people = population(w);
    if let (Some(map), Some(banks)) = (&w.inputs().currencies, &w.inputs().monetary) {
        let left_out = |c: &u32| {
            let bank = banks[*c as usize];
            (bank.inflation + bank.g) / 12.0
        };
        government.trend = map.of_country.iter().map(left_out).collect();
    }
    let (rates, mut notes) =
        bear(&mut start, &gdp, &people, &bases).map_err(|e| refuse(e.to_string()))?;
    let levied = |s: &CountryStart| s.revenue.iter().map(|r| r.revenue).sum();
    government.rule = (start.iter().zip(&gdp).zip(&people))
        .map(|((s, y), n)| BudgetRule::new(levied(s), 12.0 * y / MINOR_PER_UNIT / n, *y))
        .collect();
    notes.append(&mut energy_notes);
    notes.append(&mut held);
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
    let debt: Vec<i64> = (start.iter().zip(&gdp))
        .map(|(s, y)| to_minor(s.debt * 12.0 * y / MINOR_PER_UNIT))
        .collect();
    w.open_fiscal(government);
    w.open_debt(&debt);
    w.scratch.fiscal.on_bases = true;
    Ok(notes)
}

/// The indices of the goods whose producers pay royalties: what is pumped and dug (ADR 0970).
fn extractive(w: &EconWorld) -> Result<Vec<usize>, String> {
    let goods = &w.inputs().goods;
    let [oil, coal, ores] = [named_goods::CRUDE, named_goods::COAL, named_goods::ORES]
        .map(|names| named_goods::of(goods, &names));
    if oil.is_empty() || coal.is_empty() {
        return Err("no good is oil and gas, or none is coal".into());
    }
    let mut found = [oil, coal, ores].concat();
    found.sort_unstable();
    Ok(found)
}

/// Each country's GDP of a month, minor units.
fn monthly_gdp(w: &EconWorld) -> Vec<f64> {
    (w.inputs().base_gdp().iter())
        .map(|y| y * MINOR_PER_UNIT)
        .collect()
}

/// Each country's population.
fn population(w: &EconWorld) -> Vec<f64> {
    let mut people = vec![0.0; w.inputs().n_countries()];
    let provinces = &w.inputs().provinces;
    for (&c, n) in provinces.country.iter().zip(&provinces.population) {
        people[c as usize] += n;
    }
    people
}

/// Governments with their purchases and royalties and no other tax, the bases of tick 0 under them
/// (ADR 0975) and the notes; `w` takes the purchases, and the wedges where `fuel_taxes` is given.
/// Each base is read once with every rate zero, and once with the royalties, which come out of the
/// profit pool before corporate tax reads it.
#[allow(clippy::type_complexity)]
fn opening(
    w: &mut EconWorld,
    start: &[CountryStart],
    extractive: Vec<usize>,
    gdp: &[f64],
    fuel_taxes: Option<&[f64]>,
) -> Result<(Government, Vec<[i128; N_REVENUE]>, Vec<String>), String> {
    let mut government = blank(start, extractive);
    let (purchases, notes) = take_over_purchases(w, &government, start, gdp)?;
    government.purchases = purchases;
    if let Some(due) = fuel_taxes {
        w.energy = Some(wedges(w, &government, due)?);
    }
    let bases = first_bases(w, &government)?;
    for (c, s) in start.iter().enumerate() {
        government.fiscal[c].instruments[ROYALTIES] =
            royalties(s, gdp[c], bases[c][ROYALTIES]).map_err(|e| at(c, ROYALTIES, &e))?;
    }
    let bases = first_bases(w, &government)?;
    Ok((government, bases, notes))
}

/// Gives `w`, whose pack has no fiscal tables, `budget` as every country's: what a tax brings in is held to what a rate of
/// `most` collects on the country's own base (#1941). To be called with every other section on, right before
/// `section.fiscal`, which then opens for every country, since the bases are read the way [`open`] reads them. `budget`
/// has no royalties.
///
/// # Errors
///
/// Where the first tick without taxes halts, or a few passes find no budget that opens.
pub fn make_up(w: &mut EconWorld, budget: &CountryStart, most: f64) -> Result<(), String> {
    let (gdp, people, extractive) = (monthly_gdp(w), population(w), extractive(w)?);
    let mut start = vec![budget.clone(); gdp.len()];
    let mut refused = String::new();
    // less revenue buys less, which moves the bases a little: each pass reads them again
    for _ in 0..MAKE_UP_PASSES {
        let (_, bases, _) = opening(&mut w.clone(), &start, extractive.clone(), &gdp, None)?;
        match invert(&start, &gdp, &people, &bases) {
            Ok(_) => {
                Arc::make_mut(&mut w.inputs).fiscal = Some(Arc::new(start));
                return Ok(());
            }
            Err(e) => refused = e.to_string(),
        }
        hold(&mut start, &bases, &gdp, most);
    }
    Err(refused)
}

/// Passes of [`make_up`].
const MAKE_UP_PASSES: usize = 5;

/// Holds each tax of `start` to what a rate of `most` collects on `bases`.
fn hold(start: &mut [CountryStart], bases: &[[i128; N_REVENUE]], gdp: &[f64], most: f64) {
    let formal = |s: &CountryStart, c: usize, i: usize| {
        (1.0 - s.revenue[i].informality) * (bases[c][i] as f64).max(0.0)
    };
    // the VAT first: the other taxes are collected as well as it is, and where a country has none, at worst as
    // badly as the worst country's ([`invert`])
    let own: Vec<Option<f64>> = (start.iter_mut().enumerate())
        .map(|(c, s)| {
            let formal = formal(s, c, VAT);
            let r = &mut s.revenue[VAT];
            r.revenue = r.revenue.min(most * formal / gdp[c]);
            (r.revenue > 0.0 && r.rate_published)
                .then(|| (r.revenue * gdp[c] / (r.statutory_rate * formal)).min(1.0))
        })
        .collect();
    let worst = own.iter().flatten().copied().fold(1.0, f64::min);
    for (c, s) in start.iter_mut().enumerate() {
        for i in [PERSONAL_INCOME, PAYROLL, CORPORATE, EXCISES] {
            let can = most * own[c].unwrap_or(worst) * formal(s, c, i) / gdp[c];
            s.revenue[i].revenue = s.revenue[i].revenue.min(can);
        }
    }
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

/// Hands each government the purchases its pops made for it (RFCs 0587, 0588): of the final demand of
/// the first tick, the government share and as much of the investment share as it pays for, each at most
/// its own spending on the categories of [`BUYING`] a month. The money for the first month's moves
/// from their accounts to the government's, so the first tick buys what it would have. With
/// capital on, enterprises hand over the same part of their capital and orders. Returns the
/// purchases, `None` where final demand has no government share, and a note for each country
/// whose spending held its consumption.
#[allow(clippy::type_complexity)]
fn take_over_purchases(
    w: &mut EconWorld,
    government: &Government,
    start: &[CountryStart],
    gdp: &[f64],
) -> Result<(Option<Purchases>, Vec<String>), String> {
    let (inp, lay) = (Arc::clone(&w.inputs), Arc::clone(&w.layout));
    if lay.pigl.iter().all(|p| p.gov.is_empty()) {
        return Ok((None, Vec::new()));
    }
    let (n, ng, acc) = (start.len(), inp.n_goods(), &lay.accounts);
    let sim = first_tick(w.clone(), government)?;
    let first = sim.world();
    let mut dividends = vec![0.0; n];
    for (x, &paid) in dividends.iter_mut().zip(&first.scratch.fiscal.dividends) {
        *x = paid as f64;
    }
    // the final demand each pop pays for in the first tick, minor units; with enterprises buying
    // the investment goods, the share it keeps for them too
    let demand: Vec<i64> = (first.scratch.pop_demand.chunks(ng).enumerate())
        .map(|(k, units)| {
            let i = inp.pops.province[k] as usize;
            let price = &first.price_index[i * ng..(i + 1) * ng];
            let bought = units.iter().zip(price).filter(|(q, _)| **q > 0.0);
            let spent: f64 = bought.map(|(q, p)| q * p).sum();
            let firms_invest = w.capital.is_some();
            to_minor(lay.spend_in_full(&inp, k, spent, firms_invest, [0.0; 2]))
        })
        .collect();
    let mut p = Purchases {
        share: vec![[0.0; 2]; n],
        taken: vec![[0.0; 2]; n],
        per_head: vec![0.0; inp.n_provinces()],
        reserve: vec![[0; 2]; n],
    };
    let (mut notes, mut parts) = (Vec::new(), Vec::new());
    for (c, pops) in lay.country_pops.iter().enumerate() {
        let weights: Vec<i64> = pops.iter().map(|&k| demand[k as usize]).collect();
        let all: f64 = weights.iter().map(|&x| x as f64).sum();
        let revenue: f64 = start[c].revenue.iter().map(|r| r.revenue).sum();
        if dividends[c] > start[c].other_revenue * gdp[c] {
            notes.push(format!(
                "country {c}: state-owned energy pays {:.2}% of GDP, more than the {:.2}% of all revenue outside the taxes",
                100.0 * dividends[c] / gdp[c],
                100.0 * start[c].other_revenue
            ));
        }
        for (b, (shares, categories)) in lay.pigl[c].bundles().iter().zip(BUYING).enumerate() {
            let bought = shares.iter().sum::<f64>() * all;
            let share = categories.iter().map(|&k| government.spending_share[c][k]);
            let spent = share.sum::<f64>() * (revenue * gdp[c] + dividends[c]);
            if b == 0 && spent < bought {
                notes.push(format!(
                    "country {c}: government consumption of {:.1}% of GDP held to its spending of {:.1}%",
                    100.0 * bought / gdp[c],
                    100.0 * spent / gdp[c]
                ));
            }
            if bought <= 0.0 || spent <= 0.0 {
                continue;
            }
            p.taken[c][b] = (spent / bought).min(1.0);
            p.share[c][b] = (bought / spent).min(1.0);
            p.reserve[c][b] = (p.taken[c][b] * bought).round() as i128;
        }
        let total: i128 = p.reserve[c].iter().sum();
        if total == 0 {
            continue;
        }
        largest_remainder(total, &weights, &mut parts);
        for (&k, &part) in pops.iter().zip(&parts) {
            pay(
                &mut w.ledger,
                TAX,
                acc.pop[k as usize],
                acc.government[c],
                part,
            );
        }
        for i in (0..inp.n_provinces()).filter(|&i| inp.country_of(i) == c) {
            let money: f64 = lay.pops(i).map(|k| demand[k] as f64).sum();
            let people: f64 = lay.pops(i).map(|k| w.people.population[k]).sum();
            if people > 0.0 {
                p.per_head[i] = money / people;
            }
            if let Some(capital) = &mut w.capital {
                for e in lay.enterprises(i) {
                    capital.hand_over(e, p.taken[c][1]);
                }
            }
        }
    }
    Ok((Some(p), notes))
}

/// The wedge per unit on refined fuels at which each country's buyers pay `due` in the first tick
/// (minor units), over the units they buy in it, which their base prices already hold (ADR 1001);
/// none where nothing is due, as where fuel sold below its untaxed price: no account paid that
/// gap (ADR 1000).
fn wedges(w: &EconWorld, government: &Government, due: &[f64]) -> Result<EnergyPolicy, String> {
    let good = |names: &[&str]| {
        let found = named_goods::one(&w.inputs().goods, names);
        found.ok_or_else(|| format!("no good named {}", names[0]))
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
    let rate = needed(due, sales as f64);
    if rate > 1.0 {
        return Err(format!("needs a rate of {rate:.3}"));
    }
    Ok(Instrument {
        rate,
        base: 0,
        informality: 0.0,
        capacity: 1.0,
    })
}

/// `due / base`, zero where nothing is due and infinite on no base.
fn needed(due: f64, base: f64) -> f64 {
    if due <= 0.0 { 0.0 } else { due / base.max(0.0) }
}

/// [`invert`] with every tax that its whole base would not pay held to [`P366`] of it: the rest counts
/// as revenue outside the instruments, and a note says so.
#[allow(clippy::type_complexity)]
fn bear(
    start: &mut Arc<Vec<CountryStart>>,
    gdp: &[f64],
    people: &[f64],
    bases: &[[i128; N_REVENUE]],
) -> Result<(Vec<[(f64, f64); N_REVENUE]>, Vec<String>), Unmet> {
    let mut held = Vec::new();
    for _ in 0..BEAR_PASSES {
        let over = match invert(start, gdp, people, bases) {
            Ok((rates, mut notes)) => {
                notes.append(&mut held);
                return Ok((rates, notes));
            }
            Err(Unmet::Receipts(over)) => over,
            Err(e) => return Err(e),
        };
        for (c, i, need) in over {
            let s = &mut Arc::make_mut(start)[c];
            let r = &mut s.revenue[i];
            let kept = r.revenue * P366 / need;
            held.push(at(
                c,
                i,
                &format!(
                    "{:.2}% of GDP where its whole base would pay {:.2}%: held to {:.2}%",
                    100.0 * r.revenue,
                    100.0 * r.revenue / need,
                    100.0 * kept
                ),
            ));
            s.other_revenue += r.revenue - kept;
            (r.revenue, r.unrated) = (kept, r.unrated.min(kept));
        }
    }
    invert(start, gdp, people, bases).map(|(rates, mut notes)| {
        notes.append(&mut held);
        (rates, notes)
    })
}

/// Passes of [`bear`]: a VAT held in one moves the efficiency that other taxes take from it in the next.
const BEAR_PASSES: usize = 4;

/// Per country, the (rate, capacity) of each instrument that meets the 2000 revenue on `bases`
/// (ADRs 0884, 0894, 0905 and 1318), `gdp` a month's in minor units and `people` its population, with the notes; or why a country
/// has none. Trade taxes and seigniorage have rate 0; royalties are the caller's.
#[allow(clippy::type_complexity)]
pub fn invert(
    start: &[CountryStart],
    gdp: &[f64],
    people: &[f64],
    bases: &[[i128; N_REVENUE]],
) -> Result<(Vec<[(f64, f64); N_REVENUE]>, Vec<String>), Unmet> {
    let (mut notes, mut over) = (Vec::new(), Vec::new());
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
                // found below, where no efficiency brings anything in
                continue;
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
                needed(due, kappa * formal)
            };
            if rate > 1.0 {
                over.push((c, i, rate));
            }
            rated[c][i] = Some((rate, kappa));
        }
    }
    // the VAT's alone: the corporate tax's says how much of the run's profits is taxed (ADR 1318)
    let own: Vec<Option<f64>> = (rated.iter())
        .map(|r| r[VAT].map(|(_, kappa)| kappa))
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
                None => return Err(Unmet::Efficiency(c, i)),
            };
            let formal = (1.0 - r.informality) * bases[c][i] as f64;
            let rate = needed(due, kappa * formal);
            if rate > 1.0 {
                over.push((c, i, rate));
            }
            *slot = (rate, kappa);
        }
        out.push(row);
    }
    if over.is_empty() {
        Ok((out, notes))
    } else {
        Err(Unmet::Receipts(over))
    }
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
