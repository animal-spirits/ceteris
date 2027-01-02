//! Section switches from a run (RFC 0373; ADRs 0417, 0418): a tick-0 module-switch edit
//! `section.<name>` builds the section from the world's inputs and Section 17 defaults. Value 1
//! switches it on, 0 is a no-op; a section already on stays as it is. Targets whose builder has
//! not landed are unknown. `section.re_storage`, the rational-expectations storage switch, is
//! built with the world, whose block limits are calibrated under it (RFC 0419 D7): a world
//! from inputs calibrated under it has it on, and on any other world it is refused.
//! `section.iceberg_paths`, least-iceberg legs per good (ADR 0279), is the same kind: a world
//! from inputs calibrated on those legs (`calibrate --iceberg-paths`) has them, and on any other
//! world it is refused.
//!
//! `section.monetary` builds one central bank per country from the pack's `econ_monetary` and
//! `econ_currencies` tables ([`central_banks`]); without them it is refused by name.
//!
//! `section.currencies` opens the currency layer from the pack's `econ_currencies` table, the
//! currency each country holds on 2000-01-01 (ADRs 0525 to 0527); without the table it is
//! refused by name. `section.fx` switches on the exchange-rate rule with [`FX_GAMMA`] and
//! [`FX_HALF_LIFE`] and is refused unless `section.currencies` is on. With `section.monetary` on too, central banks start with
//! foreign reserves ([`crate::fx::RESERVES_START`], RFC 0647).
//!
//! `section.capital` switches capital on (#534, ADRs 0204, 0617, 0618) with two asset classes: structures,
//! built from the `Construction` good on [`STRUCTURES`], and equipment, built from every other
//! good on [`EQUIPMENT`]. It is refused by name on a world without a `Construction` good or
//! without investment demand. `section.investment_rule` switches on the 7.4 order rule over it
//! (RFC 0477) and is refused unless `section.capital` is on.
//!
//! `section.fiscal` opens the government accounts from the pack's fiscal tables
//! ([`crate::fiscal_start`]): tax rates that meet each country's 2000 revenue on the run's own
//! first bases, its spending shares, interest rate and debt. It goes on last, since the other
//! sections move those bases, and without the tables it is refused by name.
//!
//! `section.population` builds the cohorts and demography of system 220 from the pack's
//! population tables ([`population`], ADRs 0716 to 0721); without `econ_cohorts` it is refused
//! by name.
//!
//! `section.skills` and `section.sector_switching` split the labour market of E1 by skill and by
//! sector ([`crate::segments`], RFC 0584), the first from the pack's skill
//! tables, without which it is refused by name.
//!
//! `section.banks` opens each country's banks from the pack's `econ_banks` table
//! ([`crate::banks`], RFC 0589), without which it is refused by name; a country without a row has none.
//!
//! `section.entry_exit` switches on firm entry and exit ([`crate::entry_exit`], RFC 0590), which
//! reads the banks' bad loans where `section.banks` is on.
//!
//! `section.housing` switches on house prices and home building ([`crate::housing`], RFC 0611) over
//! `section.investment_rule`. It is refused by name on a world without a `Services` good, whose
//! enterprises own the homes.
//!
//! `section.export_prices` has exporters post prices in dollars or euros and seldom change them ([`crate::export_prices`], RFC 0625).
//!
//! `section.output_target` keeps enterprises from making more than they expect to sell ([`crate::output_target`], RFC 0621).
//!
//! `section.payouts` has enterprises change what they pay out slowly and repay their banks with the rest ([`crate::payout`],
//! RFC 0642), over `section.banks`.
//!
//! `section.dear_money` has households buy less while their bank's rate is above its neutral one ([`crate::dear_money`], RFC
//! 0653), over `section.consumption` and `section.monetary`.
//!
//! `section.lending_limits` has governments limit mortgages by themselves ([`crate::lending_limits`], RFC 0660), over
//! `section.banks` and `section.housing`.
//!
//! `section.state_cells` gives the state its part of the profits of oil, gas and power ([`crate::state_cells`], RFC 0677), from the
//! pack's `econ_state_share`. It goes on before `section.fiscal` or `section.energy_policy`, whose government gets them.
//!
//! `section.risk_appetite` switches on the premium that lenders everywhere ask ([`crate::risk`], RFC 0620) over
//! `section.investment_rule`.
//!
//! `section.markdowns` lets sellers with far more stock than they need cut its price until it clears
//! ([`ceteris_trade::market::MARKDOWN`], RFC 0592).
//!
//! `section.local_refill` has enterprises refill their stock of local goods over months, not in one
//! ([`crate::systems::LOCAL_REFILL`], RFC 0602).
//!
//! `section.full_cost` has sellers with more orders than goods ask at least their full cost ([`crate::full_cost`], RFC 0626).
//!
//! `section.contract_shares` shares a scarce local good by what each enterprise used at the opening ([`crate::contract_shares`], RFC 0667).
//! `section.chokepoints` has canals and straits of the pack's transport graph close by chance ([`crate::chokepoint`], RFC 0679).
//!
//! `section.growth` has what a worker can make, and money, grow everywhere at the same rate ([`crate::growth`], RFC 0681).
//!
//! `section.sector_growth` has productivity grow fastest on farms and slowest in services ([`crate::sector_growth`], RFC 0693).
//! `section.catch_up` has poorer countries gain on the United States ([`crate::catch_up`], RFC 0691). It needs the pack's `econ_catch_up`.
//!
//! `section.fuel_saving` has firms and households burn less fuel for the same work as their country grows ([`crate::fuel_saving`], RFC 0695).
//! `section.input_choice` has new machines built to use less of what has become dear ([`crate::input_choice`], RFC 0727).
//! `section.oil_market` has the whole world set the price of oil, and fields answer it slowly ([`crate::oil_market`], RFC 0712).
//!
//! `section.moving_parity` has each currency go back to the average of its own past real rates, not to that of the opening, and
//! `section.fading_transfers` has the transfers of 2000 fade (RFC 0694).
//!
//! `section.own_rates` has a pegged bank set part of its rate itself ([`crate::monetary::ANCHOR_SHARE`], RFC 0701).
//!
//! `section.slow_farms` has farms change their hiring no faster than land goes in and out of crops ([`crate::systems::FARM_SPEED`], RFC
//! 0702).
//!
//! `section.slow_layoffs` has no enterprise let more of its workers go in a month than left in the worst month of the record
//! ([`crate::systems::MOST_LEAVE`], RFC 0706).
//!
//! `section.stock_credit` has people pay for the goods that merchants couldn't sell when these spoil or lose value, and not when
//! they go into the stock ([`crate::stock_credit`], RFC 0724). It needs `section.consumption` (ADR 1330).
//!
//! `section.expected_wages` has people move for what their pay buys and the chance of a job, and not for the wage alone
//! ([`crate::systems::expected_wages`], RFC 0726). It needs `section.migration`.
//!
//! `section.small_families` has the births of a country below 1.77 children go on with a part of their own fall
//! ([`crate::births::small_falls`], RFC 0731). It needs `section.population`.
//!
//! `section.school_trend` has pupils go on in school ever more often, at the pace that their country's people of 2000 tell by their ages
//! ([`crate::schooling`], RFC 0735). It needs `section.population`.
//!
//! `section.stocked_prices` has a seller's price look at the stock of its market, at the pace at which such gaps close in the record
//! ([`crate::world::stocked_gains`], RFC 0716).
//!
//! `section.essentials` has basic food and energy go to people before enterprises get any in a shortage
//! ([`crate::world::FOOD_NEED`], RFC 0720).
//!
//! `section.anchored_expectations` has people expect their central bank's target in part, and not only the inflation of the past
//! ([`crate::world::PAST_INFLATION`], RFC 0707).
//!
//! `section.lent_deficits` has lenders abroad pay for what the reserves of a pegged currency's bank don't
//! ([`crate::lent_deficits`], RFC 0704).
//!
//! `section.peg_spells` has pegs end by chance, and begin again, as often as they did in the record
//! ([`crate::monetary::RegimeHazards::of_pegs`], RFC 0705).
//!
//! `section.pay_growth` has people ask for the gains on prices that they are used to and for part of what they make more
//! ([`crate::pay_growth`], RFC 0703).
//!
//! `section.epidemics` has new diseases break out by chance and spread over the world ([`crate::epidemic`], RFC 0669).
//!
//! `section.outside_option` moves the floor of the wage with what work pays in the country ([`crate::outside_option`], RFC 0661).
//!
//! `section.consumption` switches on the buffer-stock consumption rule of 8.6 at the literature
//! start of P37 (RFC 0480, [`crate::consumption::LITERATURE`]); off, each pop spends its whole
//! balance. Parameter edits `econ.consume.<a1|lambda|g|wstar>` set P37 under it.

use crate::currency::largest_in;
use crate::edit::EditError;
use crate::health::Health;
use crate::inputs::EconInputs;
use crate::investment::Schedule;
use crate::monetary::{CentralBank, Policy, Regime, RegimeHazards, Rule};
use crate::params::Technology;
use crate::pop::{Ageing, Brass, Cohorts, Demography, Drivers, Fertility, N_EDU, Progression};
use crate::world::EconWorld;

/// One bank per country from the pack's `econ_monetary` (RFC 0473, ADRs 0677 to 0682), `None`
/// without it or without `econ_currencies`. The largest country of each currency by base nominal
/// GDP sets its rate, as the currency layer's bank, and the currency's other countries follow it.
/// A pegged currency's bank defends its anchor currency's bank with its own rule as fallback;
/// any other bank, freely
/// falling included, floats on its rule. The annual HLW update stays off (ADR 0681, #1314).
pub fn central_banks(inputs: &EconInputs) -> Option<Policy> {
    let (map, starts) = (inputs.currencies.as_ref()?, inputs.monetary.as_ref()?);
    let gdp = inputs.base_gdp();
    let bank: Vec<usize> = (0..map.codes.len() as u32)
        .map(|c| largest_in(&map.of_country, &gdp, c).unwrap_or(usize::MAX))
        .collect();
    let banks = map
        .of_country
        .iter()
        .enumerate()
        .map(|(k, &c)| {
            let s = starts[c as usize];
            let rule = Rule {
                r_star: s.r_star,
                a_pi: s.a_pi,
                a_y: s.a_y,
                pi_star: s.pi_star,
                lower_bound: 0.0,
            };
            let regime = match s.anchor {
                _ if bank[c as usize] != k => Regime::Follower {
                    anchor: bank[c as usize],
                },
                Some(a) => Regime::HardPeg {
                    anchor: bank[a as usize],
                    fallback: rule,
                },
                None => Regime::Float(rule),
            };
            CentralBank {
                regime,
                short_term_external_debt: 1.0,
            }
        })
        .collect();
    Some(Policy::new(banks))
}

/// P164 (ADR 1338): how the chance of a next step in school answers spending per student over
/// income per person. 10% more brought pupils in the United States 0.31 years of schooling
/// (Jackson, Johnson and Persico 2016), and 20% more those of Brazilian towns 7% (Carvalho Filho
/// and Litschig 2022). Between the two.
const SCHOOL_SPENDING: f64 = 0.47;
/// P164 (ADR 1338): how it answers household income, from a median elasticity of schooling of 0.07
/// in 42 studies (Behrman and Knowles 1999).
const SCHOOL_INCOME: f64 = 0.05;

/// What `section.population` is refused without: `econ_cohorts`, or the life-table columns
/// RFC 0556 adds to `econ_mortality` (a pack built before them, the committed CI pack until it
/// is cut again).
pub const LIFE_COLUMNS: &str = "econ_mortality life-table columns (RFC 0556)";

/// The population section from the pack's tables (`specs/pop/SPEC.md`, Run switch), or the
/// table it lacks: `econ_cohorts`, else [`LIFE_COLUMNS`]. Each run province's `econ_cohorts`
/// counts in the kernel's 22 age groups, band 0 split between age 0 and ages 1 to 4 by each
/// country's 2000 births times `L_0` (ADR 0919, [`Cohorts::from_bands`]), its death carries spread (ADR 0956);
/// ageing at each country's exit rates (ADR 0918); mortality at each country's
/// `econ_mortality_standard` survivorship, `econ_mortality` row (slope, national level below
/// 15, level by education, e100) and rate factors (ADR 0917); fertility at its country's
/// `econ_fertility` TFR and mean age by education with tempo drift zero (P165 is not built);
/// education progression at each country's `econ_progression` rows, answering school budgets
/// and income by P164.
pub fn population(inputs: &EconInputs) -> Result<(Demography, Cohorts), &'static str> {
    let t = inputs.population.as_ref().ok_or("econ_cohorts")?;
    let life = t.life.as_ref().ok_or(LIFE_COLUMNS)?;
    let np = inputs.n_provinces();
    let country: Vec<usize> = (0..np).map(|p| inputs.country_of(p)).collect();
    let cohorts = Cohorts::from_bands(&t.cohorts, &country, &life.start);
    assert_eq!(cohorts.n_provinces(), np, "one cohort block per province");
    let fertility = Fertility {
        tfr: country.iter().map(|&c| t.tfr[c]).collect(),
        mu: country.iter().map(|&c| t.mu[c]).collect(),
        mu_rate: vec![[0.0; N_EDU]; np],
    };
    let table = Brass {
        std_l: t.std_l.clone(),
        country: t.mortality.clone(),
        factor: life.factor.clone(),
    };
    let mut people = vec![0.0; inputs.n_countries()];
    for (&c, n) in inputs
        .provinces
        .country
        .iter()
        .zip(&inputs.provinces.population)
    {
        people[c as usize] += n;
    }
    let income: Vec<f64> = (inputs.base_gdp().iter().zip(&people))
        .map(|(y, n)| 12.0 * y / n)
        .collect();
    let level = &inputs.countries.price_level;
    let health = Health::open(&table, &cohorts, &country, &income, level);
    let demography = Demography {
        ageing: Some(Ageing {
            exit: life.exit.clone(),
        }),
        mortality: Some(table),
        fertility: Some(fertility),
        education: Some(Progression {
            rate: t.progression.clone(),
            eps_spend: SCHOOL_SPENDING,
            eps_income: SCHOOL_INCOME,
            drivers: Drivers::default(),
            rise: Vec::new(),
        }),
        health: Some(health),
        own_falls: t.fertility_trend.as_deref().map(crate::births::own_falls),
        small_falls: None,
    };
    Ok((demography, cohorts))
}

/// The sections that a world opens with (RFCs 0666 and 0673). The value 0 at the start of a run switches one off. With the money anchor
/// (`trade.anchor`), a price rule of its own, `full_cost` stays off.
pub const ON_BY_DEFAULT: [&str; 4] = ["local_refill", "full_cost", "contract_shares", "markdowns"];

pub fn switch(w: &mut EconWorld, target: &str, value: f64) -> Result<(), EditError> {
    let unknown = || EditError::UnknownTarget(target.to_string());
    let name = target.strip_prefix("section.").ok_or_else(unknown)?;
    let on = match value {
        0.0 => false,
        1.0 => true,
        _ => return Err(EditError::OutOfRange(target.to_string())),
    };
    if on && name != "fiscal" && w.scratch.fiscal.on_bases {
        return Err(EditError::AfterFiscal(target.to_string()));
    }
    match name {
        "fiscal" => {
            if on && w.fiscal.is_none() {
                w.scratch.notes = crate::fiscal_start::open(w, target, false)?;
            }
            Ok(())
        }
        // opens the fiscal system with it, whose excises are what the fuel taxes leave
        "energy_policy" => {
            if on && w.energy.is_none() {
                w.scratch.notes = crate::fiscal_start::open(w, target, true)?;
            }
            Ok(())
        }
        // the fiscal system that goes on after it takes its profits
        "state_cells" => {
            if on && w.state_cells.is_none() {
                w.state_cells = Some(crate::state_cells::open(w.inputs(), target)?);
            }
            Ok(())
        }
        "monetary" => {
            if on && w.monetary.is_none() {
                w.monetary = Some(central_banks(w.inputs()).ok_or_else(|| EditError::NoTable {
                    target: target.to_string(),
                    table: "econ_monetary".into(),
                })?);
                if w.currencies.as_ref().is_some_and(|c| c.fx.is_some()) {
                    crate::fx::fund_reserves(w);
                }
            }
            Ok(())
        }
        "currencies" => {
            if on && w.currencies.is_none() {
                let of_country = match &w.inputs().currencies {
                    Some(c) => c.of_country.clone(),
                    None => {
                        return Err(EditError::NoTable {
                            target: target.to_string(),
                            table: "econ_currencies".into(),
                        });
                    }
                };
                w.open_currencies(of_country);
            }
            Ok(())
        }
        "fx" => {
            if !on {
                return Ok(());
            }
            match &w.currencies {
                None => Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.currencies".into(),
                }),
                Some(c) if c.fx.is_some() => Ok(()),
                Some(_) => {
                    w.open_fx(FX_GAMMA, FX_HALF_LIFE).map_err(|c| {
                        let codes = w.inputs().currencies.as_ref().map(|m| &m.codes);
                        EditError::NoOutput {
                            target: target.to_string(),
                            currency: codes
                                .and_then(|m| m.get(c as usize).cloned())
                                .unwrap_or_else(|| c.to_string()),
                        }
                    })?;
                    if w.monetary.is_some() {
                        crate::fx::fund_reserves(w);
                    }
                    Ok(())
                }
            }
        }
        "capital" => {
            if !on || w.capital.is_some() {
                return Ok(());
            }
            let refuse = |missing: &str| EditError::NoInvestment {
                target: target.to_string(),
                missing: missing.into(),
            };
            let goods = &w.inputs().goods.name;
            let construction = goods
                .iter()
                .position(|g| g == "Construction")
                .ok_or_else(|| refuse("`Construction` good"))?;
            let rest = (0..goods.len()).filter(|&g| g != construction).collect();
            w.open_capital_classes(&[(vec![construction], STRUCTURES), (rest, EQUIPMENT)]);
            let ordered = w
                .capital
                .as_ref()
                .is_some_and(|c| c.order.iter().any(|&o| o > 0.0));
            if !ordered {
                w.capital = None;
                return Err(refuse("investment demand"));
            }
            Ok(())
        }
        "investment_rule" => {
            if !on {
                return Ok(());
            }
            match &w.capital {
                None => Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.capital".into(),
                }),
                Some(c) if c.rule.is_some() => Ok(()),
                Some(_) => {
                    w.open_investment_rule();
                    Ok(())
                }
            }
        }
        "population" => {
            if on && w.pop.is_none() {
                let pop = population(w.inputs()).map_err(|table| EditError::NoTable {
                    target: target.to_string(),
                    table: table.into(),
                })?;
                w.people.follow(&pop.1);
                w.pop = Some(pop);
            }
            Ok(())
        }
        "migration" => {
            if on && w.migration.is_none() {
                crate::migration_start::open(w, target)?;
            }
            Ok(())
        }
        "small_families" => {
            let needs = || EditError::NeedsSection {
                target: target.to_owned(),
                needs: "section.population".into(),
            };
            if !on {
                if let Some((d, _)) = &mut w.pop {
                    d.small_falls = None;
                }
                return Ok(());
            }
            let known = (w.inputs().population.as_ref()).and_then(|t| t.fertility_trend.clone());
            let (d, _) = w.pop.as_mut().ok_or_else(needs)?;
            let known = known.ok_or_else(|| EditError::NoTable {
                target: target.to_owned(),
                table: "econ_fertility_trend".into(),
            })?;
            if d.small_falls.is_none() {
                d.small_falls = Some(crate::births::small_falls(&known));
            }
            Ok(())
        }
        "school_trend" => {
            let inp = w.inputs.clone();
            let education = (w.pop.as_mut()).and_then(|(d, _)| d.education.as_mut());
            match (on, education, &inp.population) {
                (true, Some(p), Some(t)) => {
                    let country: Vec<usize> =
                        (0..inp.n_provinces()).map(|q| inp.country_of(q)).collect();
                    p.rise = crate::schooling::paces(&t.cohorts, &country, inp.n_countries());
                }
                (true, ..) => {
                    return Err(EditError::NeedsSection {
                        target: target.to_owned(),
                        needs: "section.population".into(),
                    });
                }
                (false, Some(p), _) => p.rise.clear(),
                (false, None, _) => {}
            }
            Ok(())
        }
        "expected_wages" => {
            let (wage, pay) = (
                crate::systems::province_wages(w),
                crate::systems::expected_wages(w),
            );
            match &mut w.migration {
                Some(m) if m.expected != on => {
                    m.expected = on;
                    if on {
                        m.go_by(&wage, &pay);
                    } else {
                        m.go_by(&pay, &wage);
                    }
                }
                None if on => {
                    return Err(EditError::NeedsSection {
                        target: target.to_owned(),
                        needs: "section.migration".into(),
                    });
                }
                _ => {}
            }
            Ok(())
        }
        "settlement" => {
            if on && w.settlement.is_none() {
                crate::settlement_start::open(w, target)?;
            }
            Ok(())
        }
        "skills" | "sector_switching" => {
            let (skills, sectors) = (name == "skills", name == "sector_switching");
            let done = w
                .segments
                .as_ref()
                .is_some_and(|s| if skills { s.by_skill() } else { s.by_sector() });
            if on && !done {
                crate::segments::open(w, target, skills, sectors)?;
            }
            Ok(())
        }
        "banks" => {
            if on && w.banks.is_none() {
                let start = w.inputs().banks.clone().ok_or_else(|| EditError::NoTable {
                    target: target.to_string(),
                    table: "econ_banks".into(),
                })?;
                w.open_banks(&start);
            }
            Ok(())
        }
        "entry_exit" => {
            if on && w.firms.is_none() {
                w.open_entry_exit();
            }
            Ok(())
        }
        "housing" => {
            if !on || w.housing.is_some() {
                return Ok(());
            }
            if !w.capital.as_ref().is_some_and(|c| c.rule.is_some()) {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.investment_rule".into(),
                });
            }
            let services = crate::named_goods::one(&w.inputs().goods, &crate::named_goods::HOMES)
                .ok_or_else(|| EditError::NoInvestment {
                target: target.to_string(),
                missing: "`Services` good".into(),
            })?;
            w.open_housing(services);
            Ok(())
        }
        "export_prices" => {
            // the shares abroad would follow a posted price and those at home a smoothed one
            if on && w.trade().rho.iter().any(|&r| r < 1.0) {
                return Err(EditError::Excludes {
                    target: target.to_string(),
                    other: "trade.rho".into(),
                });
            }
            if on && w.export_prices.is_none() && !w.open_export_prices() {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.currencies".into(),
                });
            }
            Ok(())
        }
        "output_target" => {
            if on && w.params().clearing_prices {
                return Err(EditError::Excludes {
                    target: target.to_string(),
                    other: "econ.price_formation".into(),
                });
            }
            if on && w.forecasts.is_none() {
                w.forecasts = Some(crate::output_target::Forecasts::default());
            }
            Ok(())
        }
        "payouts" => {
            if on && w.banks.is_none() {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.banks".into(),
                });
            }
            if on && w.payouts.is_none() {
                w.payouts = Some(crate::payout::Payouts::new(w.profit.len()));
            }
            Ok(())
        }
        "dear_money" => {
            for (needs, has) in [
                ("section.consumption", w.consumption.is_some()),
                ("section.monetary", w.monetary.is_some()),
            ] {
                if on && !has {
                    return Err(EditError::NeedsSection {
                        target: target.to_string(),
                        needs: needs.into(),
                    });
                }
            }
            if on && w.dear_money.is_none() {
                let n = w.inputs().n_countries();
                w.dear_money = Some(crate::dear_money::DearMoney::new(n));
            }
            Ok(())
        }
        "lending_limits" => {
            for (needs, has) in [
                ("section.banks", w.banks.is_some()),
                ("section.housing", w.housing.is_some()),
            ] {
                if on && !has {
                    return Err(EditError::NeedsSection {
                        target: target.to_string(),
                        needs: needs.into(),
                    });
                }
            }
            if on && w.lending_limits.is_none() {
                let books = w.banks.iter().flat_map(|b| &b.books);
                let held = books
                    .map(|b| b.as_ref().is_some_and(|b| b.home_limit > 0.0))
                    .collect();
                w.lending_limits = Some(crate::lending_limits::LendingLimits::new(held));
            }
            Ok(())
        }
        "risk_appetite" => {
            if !on || w.risk.is_some() {
                return Ok(());
            }
            if !w.capital.as_ref().is_some_and(|c| c.rule.is_some()) {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.investment_rule".into(),
                });
            }
            w.open_risk_appetite();
            Ok(())
        }
        "markdowns" => {
            w.markets.markdowns = on;
            Ok(())
        }
        "local_refill" => {
            w.gradual_refill = on;
            Ok(())
        }
        "full_cost" => {
            w.full_cost = on;
            Ok(())
        }
        "outside_option" => {
            w.outside_option |= on;
            Ok(())
        }
        "epidemics" => {
            if on && w.pop.is_none() {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.population".into(),
                });
            }
            if on && w.epidemics.is_none() {
                w.epidemics = Some(crate::epidemic::Epidemics::default());
            }
            Ok(())
        }
        "chokepoints" => {
            let Some(all) = &w.inputs().chokepoints else {
                return if on {
                    Err(EditError::NoTable {
                        target: target.to_string(),
                        table: "chokepoints".into(),
                    })
                } else {
                    Ok(())
                };
            };
            if on && w.chokepoints.is_none() {
                w.chokepoints = Some(crate::chokepoint::Closures {
                    closed: vec![false; all.names.len()],
                });
            }
            Ok(())
        }
        "growth" => {
            if on && w.growth.is_none() {
                w.open_growth(crate::growth::YEARLY);
            }
            Ok(())
        }
        "catch_up" => {
            if on && w.catch_up.is_none() {
                let Some(start) = w.inputs().catch_up.clone() else {
                    return Err(EditError::NoTable {
                        target: target.to_string(),
                        table: "econ_catch_up".into(),
                    });
                };
                w.open_catch_up(&start);
            }
            Ok(())
        }
        "sector_growth" => {
            if on && w.sector_growth.is_none() && !w.open_sector_growth() {
                return Err(EditError::NoTable {
                    target: target.to_string(),
                    table: format!("econ_goods with {}", crate::named_goods::FARMED[0]),
                });
            }
            Ok(())
        }
        "fuel_saving" => {
            if !on {
                w.close_fuel_saving();
            } else if w.fuel_saving.is_none() && !w.open_fuel_saving(crate::fuel_saving::SAVED) {
                return Err(EditError::NoTable {
                    target: target.to_string(),
                    table: "econ_goods with fuels".into(),
                });
            }
            Ok(())
        }
        "oil_market" => {
            // both would set the same price
            let taken = [
                (w.trade().anchor.is_some(), "trade.anchor"),
                (w.params().clearing_prices, "econ.price_formation"),
            ];
            if let Some((_, other)) = taken.iter().find(|(is, _)| on && *is) {
                return Err(EditError::Excludes {
                    target: target.to_string(),
                    other: (*other).into(),
                });
            }
            if !on {
                w.close_oil_market();
            } else if w.oil_market.is_none() && !w.open_oil_market() {
                return Err(EditError::NoTable {
                    target: target.to_string(),
                    table: "econ_goods with oil".into(),
                });
            }
            Ok(())
        }
        "input_choice" => {
            // the recipes of 2000 for good
            if on && w.params().technology == Technology::FixedLeontief {
                return Err(EditError::Excludes {
                    target: target.to_string(),
                    other: "econ.technology".into(),
                });
            }
            if !on {
                w.close_input_choice();
            } else if w.input_choice.is_none() {
                w.open_input_choice();
            }
            Ok(())
        }
        "lent_deficits" => {
            if on && w.currencies.as_ref().is_none_or(|c| c.fx.is_none()) {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.currencies".into(),
                });
            }
            w.lent_deficits = on.then(|| w.lent_deficits.take().unwrap_or_default());
            Ok(())
        }
        "moving_parity" => {
            if on && w.currencies.as_ref().is_none_or(|c| c.fx.is_none()) {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.currencies".into(),
                });
            }
            w.moving_parity = on;
            Ok(())
        }
        "peg_spells" => {
            let Some(policy) = &mut w.monetary else {
                return if on {
                    Err(EditError::NeedsSection {
                        target: target.to_string(),
                        needs: "section.monetary".into(),
                    })
                } else {
                    Ok(())
                };
            };
            if !on {
                policy.close_hazards();
            } else if let Some(h) = &mut policy.hazards {
                h.model.scale = 1.0;
            } else {
                let spells = RegimeHazards::of_pegs(policy);
                policy.open_hazards(spells);
            }
            Ok(())
        }
        "own_rates" => {
            let Some(policy) = &mut w.monetary else {
                return if on {
                    Err(EditError::NeedsSection {
                        target: target.to_string(),
                        needs: "section.monetary".into(),
                    })
                } else {
                    Ok(())
                };
            };
            policy.own_rates = on;
            Ok(())
        }
        "pay_growth" => {
            w.pay_growth = on.then(|| w.pay_growth.take().unwrap_or_default());
            Ok(())
        }
        "slow_farms" => {
            w.slow_farms = on;
            Ok(())
        }
        "anchored_expectations" => {
            if on && w.monetary.is_none() {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.monetary".into(),
                });
            }
            w.anchored_expectations = on;
            Ok(())
        }
        "slow_layoffs" => {
            w.slow_layoffs = on;
            Ok(())
        }
        "stock_credit" => {
            // merchants who pay when they sell hold goods that they don't own
            if on && w.trade().anchor.is_some_and(|a| a.e3) {
                return Err(EditError::Excludes {
                    target: target.to_string(),
                    other: "trade.anchor".into(),
                });
            }
            // where households borrow without end the prices of a shocked world run away with it (RFC 0724)
            if on && w.consumption.is_none() {
                return Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.consumption".into(),
                });
            }
            if on && w.stock_credit.is_none() {
                let n = w.inputs().n_provinces();
                w.stock_credit = Some(crate::stock_credit::StockCredit::new(n));
            }
            Ok(())
        }
        "essentials" => {
            w.set_essentials(on);
            Ok(())
        }
        "stocked_prices" => {
            w.set_stocked_prices(on);
            Ok(())
        }
        "fading_transfers" => {
            w.transfer_fade = on.then(|| w.transfer_fade.unwrap_or(1.0));
            Ok(())
        }
        "contract_shares" => {
            w.contract_shares = on;
            Ok(())
        }
        "consumption" => {
            if on && w.consumption.is_none() {
                let n_pops = w.inputs().n_pops();
                w.consumption = Some(crate::consumption::Consumption::new(
                    crate::consumption::LITERATURE,
                    n_pops,
                ));
            }
            Ok(())
        }
        RE_STORAGE => match (on, w.trade().re_storage.is_some()) {
            (true, false) => Err(EditError::NotCalibratedUnder(target.to_string())),
            _ => Ok(()),
        },
        ICEBERG_PATHS => match (on, w.inputs().network.good_legs.is_some()) {
            (true, false) => Err(EditError::NotCalibratedUnder(target.to_string())),
            _ => Ok(()),
        },
        _ => Err(unknown()),
    }
}

/// P184, the exchange rate's response to a currency's net external position, in units of its
/// base annual output (Section 17; `specs/money/SPEC.md`).
pub const FX_GAMMA: f64 = 1.0;

/// P185, the half-life in months of the anchoring expectation m_c (Section 17).
pub const FX_HALF_LIFE: f64 = 12.0;

/// Structures (ADR 0618): P204 = 3 stages over P205 = 24 months (Koeva 2000: new plants take about
/// two years; Del Boca et al. 2008: two to three years with planning), no permit lag (P208; the
/// lead time counts from the announcement), P10's 2% a year depreciation (Inklaar, Woltjer and
/// Gallardo Albarran 2019, PWT's rate for structures), `1 - 0.98^(1/12)` a month.
pub const STRUCTURES: Schedule = Schedule {
    stages: 3,
    mean_time: 24.0,
    delta: 0.001_682_142_552_739_6,
    permit_lag: 0,
};

/// Equipment (ADR 0618): P206 = 1 stage of mean P207 = 6 months (Del Boca et al. 2008: no time to
/// build beyond a year), no permit lag, P10's 15% a year depreciation (Inklaar, Woltjer and Gallardo
/// Albarran 2019, PWT's rate for machinery and equipment), `1 - 0.85^(1/12)` a month.
pub const EQUIPMENT: Schedule = Schedule {
    stages: 1,
    mean_time: 6.0,
    delta: 0.013_451_947_011_868_9,
    permit_lag: 0,
};

/// The name of the storage switch's section (RFC 0419).
pub const RE_STORAGE: &str = "re_storage";

/// The name of the least-iceberg legs' section (ADR 0279).
pub const ICEBERG_PATHS: &str = "iceberg_paths";

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ceteris_core::sim::Sim;
    use ceteris_trade::TradeParams;

    use super::*;
    use crate::fixture::{TAYLOR_1993, small_world, with_banks};
    use crate::inputs::BankStart;
    use crate::params::EconParams;
    use crate::systems::{SEED, schedule};

    fn world() -> EconWorld {
        EconWorld::new(
            Arc::new(small_world()),
            EconParams::default(),
            TradeParams::default(),
        )
    }

    #[test]
    fn zero_is_a_no_op_and_other_values_and_names_are_refused() {
        let mut w = world();
        let before = w.digest();
        assert_eq!(switch(&mut w, "section.monetary", 0.0), Ok(()));
        assert_eq!(w.digest(), before);
        assert_eq!(
            switch(&mut w, "section.monetary", 0.5),
            Err(EditError::OutOfRange("section.monetary".into()))
        );
        assert_eq!(
            switch(&mut w, "section.nope", 1.0),
            Err(EditError::UnknownTarget("section.nope".into()))
        );
    }

    fn banked(inputs: EconInputs) -> EconWorld {
        EconWorld::new(
            Arc::new(inputs),
            EconParams::default(),
            TradeParams::default(),
        )
    }

    /// Switched on with the fixture's Taylor banks, every country floats on its rule: rates
    /// start at r* + pi*, move with inflation and the employment gap, and a second switch leaves
    /// the section as it is.
    #[test]
    fn monetary_switches_on_from_the_table() {
        let mut w = banked(with_banks(small_world(), TAYLOR_1993));
        switch(&mut w, "section.monetary", 1.0).unwrap();
        let m = w.monetary.as_ref().unwrap();
        assert_eq!(m.banks.len(), w.inputs().n_countries());
        assert!(m.rates.iter().all(|&r| r == 0.04));
        let mut sim = Sim::new(w, schedule(), SEED);
        sim.run_until(14).unwrap_or_else(|v| panic!("{v}"));
        let after = sim.world().monetary.clone().unwrap();
        assert!(after.rates.iter().any(|&r| r != 0.04));
        assert!(after.rates.iter().all(|&r| r.is_finite() && r >= 0.0));
        let mut w = sim.world().clone();
        switch(&mut w, "section.monetary", 1.0).unwrap();
        assert_eq!(w.monetary.as_ref(), Some(&after));
    }

    /// Without `econ_monetary` the switch is refused by name and builds nothing.
    #[test]
    fn monetary_needs_the_table() {
        let mut w = world();
        assert_eq!(
            switch(&mut w, "section.monetary", 1.0),
            Err(EditError::NoTable {
                target: "section.monetary".into(),
                table: "econ_monetary".into(),
            })
        );
        assert!(w.monetary.is_none());
    }

    /// A union's first country sets its rate and the rest follow it; a pegged currency's bank
    /// defends its anchor currency's bank with its own rule as fallback; each bank takes its
    /// row's r*, target and slopes (ADRs 0677 to 0680).
    #[test]
    fn banks_take_their_rows() {
        let mut inputs = small_world();
        inputs.currencies = Some(crate::inputs::CurrencyMap {
            codes: ["C0", "C1", "C2"].map(String::from).to_vec(),
            of_country: vec![0, 1, 1, 2],
            periods: Vec::new(),
        });
        let own = BankStart {
            r_star: 0.03,
            pi_star: 0.015,
            a_pi: 0.93,
            a_y: 0.28,
            ..TAYLOR_1993
        };
        let peg = BankStart {
            anchor: Some(1),
            irr_class: 1,
            ..TAYLOR_1993
        };
        inputs.monetary = Some(vec![own, TAYLOR_1993, peg]);
        let p = central_banks(&inputs).unwrap();
        let rule = |b: &BankStart| Rule {
            r_star: b.r_star,
            a_pi: b.a_pi,
            a_y: b.a_y,
            pi_star: b.pi_star,
            lower_bound: 0.0,
        };
        assert_eq!(
            p.banks.iter().map(|b| b.regime).collect::<Vec<_>>(),
            vec![
                Regime::Float(rule(&own)),
                Regime::Follower { anchor: 2 },
                Regime::Float(rule(&TAYLOR_1993)),
                Regime::HardPeg {
                    anchor: 2,
                    fallback: rule(&peg),
                },
            ]
        );
        assert_eq!(p.rates[0], 0.03 + 0.015);
        assert_eq!(p.rates[1..], [0.04; 3]);
    }

    fn with_table(of_country: Vec<u32>) -> EconWorld {
        let mut inputs = small_world();
        let n = 1 + of_country.iter().copied().max().unwrap_or(0);
        inputs.currencies = Some(crate::inputs::CurrencyMap {
            codes: (0..n).map(|c| format!("C{c}")).collect(),
            of_country,
            periods: Vec::new(),
        });
        EconWorld::new(
            Arc::new(inputs),
            EconParams::default(),
            TradeParams::default(),
        )
    }

    /// Without the pack table the layer is refused by name, and `fx` is refused before it.
    #[test]
    fn currencies_need_the_table_and_fx_needs_currencies() {
        let mut w = world();
        assert_eq!(
            switch(&mut w, "section.currencies", 1.0),
            Err(EditError::NoTable {
                target: "section.currencies".into(),
                table: "econ_currencies".into(),
            })
        );
        let mut w = with_table(vec![0, 0, 1, 2]);
        assert_eq!(
            switch(&mut w, "section.fx", 1.0),
            Err(EditError::NeedsSection {
                target: "section.fx".into(),
                needs: "section.currencies".into(),
            })
        );
        assert!(w.currencies.is_none());
    }

    /// The switch builds the same layer as the builder from the table's map, and `fx` the same
    /// rule as the builder with P184 and P185; switching either again changes nothing.
    #[test]
    fn the_switches_build_what_the_builders_build() {
        let map = vec![0, 0, 1, 2];
        let mut w = with_table(map.clone());
        switch(&mut w, "section.currencies", 1.0).unwrap();
        switch(&mut w, "section.fx", 1.0).unwrap();
        let built = with_table(map)
            .with_currencies(vec![0, 0, 1, 2])
            .with_fx(FX_GAMMA, FX_HALF_LIFE);
        assert_eq!(w.currencies, built.currencies);
        assert_eq!(w.digest(), built.digest());
        let before = w.digest();
        switch(&mut w, "section.currencies", 1.0).unwrap();
        switch(&mut w, "section.fx", 1.0).unwrap();
        assert_eq!(w.digest(), before);
    }

    /// `section.capital` builds two classes per enterprise: structures from `Construction`
    /// alone on P204 and P205 and equipment from the rest on P206 and P207, the split costing the
    /// whole order; it is refused on a world without investment demand, and a second switch
    /// changes nothing.
    #[test]
    fn capital_switches_on_with_structures_and_equipment() {
        let mut w = world();
        assert_eq!(
            switch(&mut w, "section.capital", 1.0),
            Err(EditError::NoInvestment {
                target: "section.capital".into(),
                missing: "investment demand".into(),
            })
        );
        assert!(w.capital.is_none());
        let mut w = EconWorld::new(
            Arc::new(crate::fixture::invest_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        let (order, _) = w.clone().capital_orders();
        switch(&mut w, "section.capital", 1.0).unwrap();
        let c = w.capital.as_ref().unwrap();
        let construction = w
            .inputs()
            .goods
            .name
            .iter()
            .position(|g| g == "Construction")
            .unwrap();
        assert_eq!(c.classes, 2);
        for (e, &o) in order.iter().enumerate() {
            let (s, q) = (2 * e, 2 * e + 1);
            assert!(
                (c.order[s] + c.order[q] - o).abs() <= 1e-9 * o.max(1.0),
                "{e}"
            );
            assert!(
                c.mix[s]
                    .iter()
                    .enumerate()
                    .all(|(g, &m)| (g == construction) == (m > 0.0))
            );
            assert_eq!(c.mix[q][construction], 0.0);
        }
        let before = w.digest();
        switch(&mut w, "section.capital", 1.0).unwrap();
        assert_eq!(w.digest(), before);
        let mut sim = Sim::new(w, schedule(), SEED);
        sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
    }

    /// `section.investment_rule` needs capital; switched on it takes the orders as its
    /// references, a second switch changes nothing, and over 30 ticks with monetary policy on the
    /// orders stay finite and positive and a snapshot taken mid-quarter resumes bit for bit
    /// (RFC 0477 test 8).
    #[test]
    fn investment_rule_switches_on_over_capital_and_resumes_mid_quarter() {
        let world = || {
            EconWorld::new(
                Arc::new(crate::fixture::with_banks(
                    crate::fixture::invest_world(),
                    crate::fixture::TAYLOR_1993,
                )),
                EconParams::default(),
                TradeParams::default(),
            )
        };
        let mut w = world();
        assert_eq!(
            switch(&mut w, "section.investment_rule", 1.0),
            Err(EditError::NeedsSection {
                target: "section.investment_rule".into(),
                needs: "section.capital".into(),
            })
        );
        for s in [
            "section.monetary",
            "section.capital",
            "section.investment_rule",
        ] {
            switch(&mut w, s, 1.0).unwrap();
        }
        let c = w.capital.as_ref().unwrap();
        assert_eq!(c.rule.as_ref().unwrap().reference, c.order);
        let before = w.digest();
        switch(&mut w, "section.investment_rule", 1.0).unwrap();
        assert_eq!(w.digest(), before);
        let mut sim = Sim::new(w.clone(), schedule(), SEED);
        sim.run_until(13).unwrap_or_else(|v| panic!("{v}"));
        let bytes = ceteris_core::snapshot::canonical(sim.tick(), sim.world());
        sim.run_until(30).unwrap_or_else(|v| panic!("{v}"));
        let c = sim.world().capital.as_ref().unwrap();
        let rule = c.rule.as_ref().unwrap();
        assert_eq!(rule.refreshes, 10);
        for (&o, &o0) in c.order.iter().zip(&rule.reference) {
            assert!(o.is_finite() && (o > 0.0) == (o0 > 0.0), "{o} from {o0}");
        }
        assert_ne!(c.order, rule.reference, "the rule moved no order");
        let profit = &sim.world().profit;
        assert!(profit.iter().any(|p| p.fract() != 0.0), "{profit:?}");
        let seen = crate::systems::investment_observation(sim.world()).profit;
        assert!(
            seen.iter()
                .zip(profit)
                .all(|(a, b)| a.to_bits() == b.to_bits())
        );
        let mut resumed = Sim::new(w, schedule(), SEED);
        resumed.load(&bytes).unwrap();
        resumed.run_until(30).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(resumed.state_hash(), sim.state_hash());
    }

    /// The schedules' monthly depreciation compounds to PWT's annual rates.
    #[test]
    fn depreciation_compounds_to_the_annual_rates() {
        for (s, annual) in [(STRUCTURES, 0.02), (EQUIPMENT, 0.15)] {
            let year = 1.0 - libm::pow(1.0 - s.delta, 12.0);
            assert!((year - annual).abs() < 1e-14, "{year}");
        }
    }

    /// RFC 0480 tests 1 and 6: switched on at the spend-all point, the rule spends what the run
    /// without it spends, bit for bit; at the literature start it moves spending, its state
    /// resumes from a snapshot bit for bit, and hashes do not depend on the thread count.
    #[test]
    fn consumption_switches_on_and_spends_the_balance_at_the_spend_all_point() {
        use crate::consumption::{LITERATURE, SPEND_ALL};
        let balances = |w: &EconWorld| -> Vec<i64> {
            let acc = &w.layout().accounts;
            (0..w.inputs().n_pops())
                .map(|k| w.ledger.money(acc.pop[k]))
                .collect()
        };
        let run = |rule: Option<crate::consumption::Rule>, threads: usize, ticks: u32| {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            pool.install(|| {
                let mut w = world();
                if let Some(rule) = rule {
                    switch(&mut w, "section.consumption", 1.0).unwrap();
                    w.consumption.as_mut().unwrap().rule = rule;
                }
                let mut sim = Sim::new(w, schedule(), SEED);
                sim.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
                sim
            })
        };
        let off = run(None, 2, 13);
        let all = run(Some(SPEND_ALL), 2, 13);
        assert_eq!(balances(off.world()), balances(all.world()));
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(
            bits(&off.world().price_index),
            bits(&all.world().price_index)
        );
        assert_eq!(off.world().ledger, all.world().ledger);

        let lit = run(Some(LITERATURE), 2, 13);
        assert_ne!(
            balances(off.world()),
            balances(lit.world()),
            "the rule moved nothing"
        );
        let c = lit.world().consumption.as_ref().unwrap();
        assert!(c.started && c.expected.iter().all(|y| y.is_finite()));
        assert_eq!(lit.state_hash(), run(Some(LITERATURE), 1, 13).state_hash());
        assert_eq!(lit.state_hash(), run(Some(LITERATURE), 4, 13).state_hash());

        let mut w = world();
        switch(&mut w, "section.consumption", 1.0).unwrap();
        let mut sim = Sim::new(w.clone(), schedule(), SEED);
        sim.run_until(7).unwrap_or_else(|v| panic!("{v}"));
        let bytes = ceteris_core::snapshot::canonical(sim.tick(), sim.world());
        sim.run_until(13).unwrap_or_else(|v| panic!("{v}"));
        let mut resumed = Sim::new(w, schedule(), SEED);
        resumed.load(&bytes).unwrap();
        resumed.run_until(13).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(resumed.state_hash(), sim.state_hash());
        assert_eq!(sim.state_hash(), lit.state_hash());
    }

    /// With capital on the pop keeps its investment share of what it is given, so the rule's
    /// spending is grossed up by that share and the pop spends all of `C` (RFC 0480 D4); a run
    /// with both sections on is the same for 1 and 4 threads.
    #[test]
    fn consumption_spends_all_of_c_with_capital_on() {
        use crate::consumption::LITERATURE;
        let mut w = EconWorld::new(
            Arc::new(crate::fixture::invest_world()),
            EconParams::default(),
            TradeParams::default(),
        );
        {
            let (inp, lay) = (w.inputs(), w.layout());
            let ng = inp.goods.name.len();
            let price: Vec<f64> = (0..ng).map(|g| 1.0 + 0.25 * g as f64).collect();
            let mut out = vec![0.0; ng];
            let c = 1000.0;
            for k in 0..inp.n_pops() {
                let i = inp.pops.province[k] as usize;
                let at = lay.pigl_at(inp, &w.params, i, &price);
                let money = lay.spend_in_full(inp, k, c, true, [0.0; 2]);
                assert!(money > c, "{k}: no investment share kept");
                lay.pop_demand_at(
                    inp,
                    k,
                    &at,
                    &price,
                    money,
                    true,
                    [0.0; 2],
                    inp.pops.population[k],
                    &mut out,
                );
                let spent: f64 = out.iter().zip(&price).map(|(q, p)| q * p).sum();
                assert!((spent - c).abs() <= 1e-9 * c, "{k}: spent {spent}");
            }
        }
        switch(&mut w, "section.capital", 1.0).unwrap();
        switch(&mut w, "section.consumption", 1.0).unwrap();
        assert_eq!(w.consumption.as_ref().unwrap().rule, LITERATURE);
        let run = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            pool.install(|| {
                let mut sim = Sim::new(w.clone(), schedule(), SEED);
                sim.run_until(24).unwrap_or_else(|v| panic!("{v}"));
                sim.state_hash()
            })
        };
        assert_eq!(run(1), run(4));
    }

    #[test]
    fn consumption_edits_need_the_section_and_stay_in_range() {
        use crate::edit::apply_edit;
        use ceteris_run::{Edit, EditKind, EditOp, EditSource};
        let edit = |target: &str, value: f64| Edit {
            tick: 0,
            source: EditSource::User,
            god: false,
            kind: EditKind::Param,
            target: target.into(),
            value,
            op: EditOp::Set,
            query: None,
        };
        let mut w = world();
        assert_eq!(
            apply_edit(&mut w, &edit("econ.consume.a1", 0.3)),
            Err(EditError::NeedsSection {
                target: "econ.consume.a1".into(),
                needs: "section.consumption".into(),
            })
        );
        switch(&mut w, "section.consumption", 1.0).unwrap();
        apply_edit(&mut w, &edit("econ.consume.a1", 0.3)).unwrap();
        apply_edit(&mut w, &edit("econ.consume.wstar", 6.0)).unwrap();
        let rule = w.consumption.as_ref().unwrap().rule;
        assert_eq!((rule.a1, rule.wstar), (0.3, 6.0));
        assert_eq!(
            apply_edit(&mut w, &edit("econ.consume.lambda", 1.5)),
            Err(EditError::OutOfRange("econ.consume.lambda".into()))
        );
        assert_eq!(
            apply_edit(&mut w, &edit("econ.consume.nope", 0.5)),
            Err(EditError::UnknownTarget("econ.consume.nope".into()))
        );
    }

    /// The fixture with [`with_population`]'s tables.
    fn with_population_tables() -> EconWorld {
        banked(crate::fixture::with_population(small_world()))
    }

    /// Without `econ_cohorts`, or without `econ_mortality`'s life-table columns (a pack built
    /// before RFC 0556), the switch is refused by name and builds nothing: no ageing at a
    /// fixed share, no deaths at the old band risk.
    #[test]
    fn population_needs_the_table() {
        let mut w = world();
        assert_eq!(
            switch(&mut w, "section.population", 1.0),
            Err(EditError::NoTable {
                target: "section.population".into(),
                table: "econ_cohorts".into(),
            })
        );
        assert!(w.pop.is_none());
        let w = with_population_tables();
        let mut inputs = (*w.inputs()).clone();
        let mut t = (**inputs.population.as_ref().unwrap()).clone();
        t.life = None;
        inputs.population = Some(Arc::new(t));
        let mut w = banked(inputs);
        assert_eq!(
            switch(&mut w, "section.population", 1.0),
            Err(EditError::NoTable {
                target: "section.population".into(),
                table: LIFE_COLUMNS.into(),
            })
        );
        assert!(w.pop.is_none());
    }

    /// `section.population` builds what `with_population` builds from the tables: the pack
    /// counts in 22 age groups, band 0 split by each country's births (ADR 0919), every carry
    /// zero, ageing, mortality and progression at every country's rows (#1653, RFC 0556), and
    /// each province's fertility at its country's row. Births add persons and deaths remove
    /// them, conserved per province (the run's own check), and a second switch changes nothing.
    #[test]
    fn population_switches_on_from_the_tables() {
        let mut w = with_population_tables();
        switch(&mut w, "section.population", 0.0).unwrap();
        assert!(w.pop.is_none());
        switch(&mut w, "section.population", 1.0).unwrap();
        let t = w.inputs().population.clone().unwrap();
        let (d, c) = w.pop.clone().unwrap();
        let life = t.life.as_ref().unwrap();
        let country: Vec<usize> = (0..w.inputs().n_provinces())
            .map(|p| w.inputs().country_of(p))
            .collect();
        assert_eq!(c, Cohorts::from_bands(&t.cohorts, &country, &life.start));
        assert_eq!(c.total(), t.cohorts.iter().sum::<u64>());
        let b = d.mortality.as_ref().unwrap();
        assert_eq!(
            (&b.std_l, &b.country, &b.factor),
            (&t.std_l, &t.mortality, &life.factor)
        );
        assert_eq!(d.ageing.as_ref().unwrap().exit, life.exit);
        let e = d.education.as_ref().unwrap();
        assert_eq!(e.rate, t.progression);
        assert_eq!(
            (e.eps_spend, e.eps_income),
            (SCHOOL_SPENDING, SCHOOL_INCOME)
        );
        let f = d.fertility.as_ref().unwrap();
        for p in 0..w.inputs().n_provinces() {
            let k = w.inputs().country_of(p);
            assert_eq!(
                (f.tfr[p], f.mu[p], f.mu_rate[p]),
                (t.tfr[k], t.mu[k], [0.0; N_EDU])
            );
        }
        let built = with_population_tables().with_population(d, c.clone());
        assert_eq!(w.pop, built.pop);
        let mut sim = Sim::new(w, schedule(), SEED);
        sim.run_until(3).unwrap_or_else(|v| panic!("{v}"));
        let (_, after) = sim.world().pop.as_ref().unwrap();
        assert_ne!(
            after.counts(),
            c.counts(),
            "births and deaths move the cohorts"
        );
        let mut w = sim.world().clone();
        let again = w.pop.clone();
        switch(&mut w, "section.population", 1.0).unwrap();
        assert_eq!(w.pop, again);
    }
}
