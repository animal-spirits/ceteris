//! Policy systems: monetary, fiscal, investment and energy policy, and what they observe.

use std::borrow::Cow;

use super::*;
use crate::world::GOV_DEBT;

/// Each country's consumer price level: the consumption-weighted mean of its provinces' buyer
/// price indices, over the cells with a finite price. The level the P5a gate scores (ADR
/// 0620); monetary policy reads its currency area's ([`observe_areas`]).
pub fn price_levels(w: &EconWorld) -> Vec<f64> {
    w.price_levels(&w.layout.country_provinces)
}

/// `value` of each enterprise summed by country, in the enterprises' order.
fn by_country<const N: usize>(
    w: &EconWorld,
    value: impl Fn(usize) -> [f64; N] + Sync,
) -> Vec<[f64; N]> {
    (w.layout.country_provinces.par_iter())
        .map(|own| {
            let mut sum = [0.0; N];
            for e in own.iter().flat_map(|&i| w.layout.enterprises(i as usize)) {
                (sum.iter_mut().zip(value(e))).for_each(|(s, x)| *s += x);
            }
            sum
        })
        .collect()
}

/// Each country's real value added at this tick's employment and its potential, value added
/// at every enterprise's natural-rate employment L0 (ADR 0686), both under this tick's
/// productivity and capital. At L = L0 the production function gives A VA0 exactly. With
/// population on, L0 moves with the province's labour supply (ADR 1006).
pub fn output_and_potential(w: &EconWorld) -> (Vec<f64>, Vec<f64>) {
    let made = made(w);
    (by_country(w, |e| made[e]).into_iter())
        .map(|[y, natural]| (y, natural))
        .unzip()
}

/// Each province's real value added, as [`output_and_potential`].
pub(super) fn output_by_province(w: &EconWorld) -> Vec<f64> {
    let made = made(w);
    (0..w.inputs.n_provinces())
        .into_par_iter()
        .map(|i| (w.layout.enterprises(i)).fold(0.0, |sum, e| sum + made[e][0]))
        .collect()
}

/// `Scratch::made`, or what it would hold.
fn made(w: &EconWorld) -> Cow<'_, [[f64; 2]]> {
    match &w.scratch.made {
        Some(made) => {
            debug_assert!(
                *made == made_by_enterprise(w),
                "output moved since it was read"
            );
            Cow::Borrowed(made)
        }
        None => Cow::Owned(made_by_enterprise(w)),
    }
}

/// Each enterprise's real value added at this tick's employment and at its natural-rate employment
/// ([`output_and_potential`]). The systems from [`monetary`] to housing read the same, which `Scratch::made` keeps for them.
pub(super) fn made_by_enterprise(w: &EconWorld) -> Vec<[f64; 2]> {
    let inp = &*w.inputs;
    let r = rho(w.seeds.param::<f64>("econ.sigma_fl", w.params.sigma_fl));
    let fuller = fuller(w);
    (w.employment.par_iter().enumerate())
        .map(|(e, &l)| {
            let i = inp.enterprises.province[e] as usize;
            let (a, l0) = tech_at_work(w, e);
            let va0 = inp.enterprises.va0[e] * worth(w, e);
            let at = |l: f64| value_added(a, va0, l0, inp.ent_s_l(e), r, l);
            let (now, base) = (w.labour_supply(i), w.layout.labour_supply[i]);
            let natural = if let Some(by) = &fuller {
                at(l * by[inp.country_of(i)])
            } else if now == base {
                a * va0
            } else {
                at(l0 * (now / base))
            };
            [at(l), natural]
        })
        .collect()
}

/// While sectors grow apart, how much of its people's basket a unit of enterprise `e`'s value added buys over what it did at the opening
/// (ADR 1301).
fn worth(w: &EconWorld, e: usize) -> f64 {
    let ent = &w.inputs.enterprises;
    w.sector_growth.as_ref().map_or(1.0, |x| {
        let c = w.inputs.country_of(ent.province[e] as usize);
        x.worth(c, usize::from(ent.good[e])) * libm::exp(-x.dearer[c])
    })
}

/// How many times its workers each country has at its natural rate, where its sectors grow apart (RFC 0693): the jobs are then no
/// longer where they were at the opening, so potential is counted with them where they are.
fn fuller(w: &EconWorld) -> Option<Vec<f64>> {
    w.sector_growth.as_ref()?;
    let sums = by_country(w, |e| {
        let i = w.inputs.enterprises.province[e] as usize;
        let natural = tech_at_work(w, e).1 * (w.labour_supply(i) / w.layout.labour_supply[i]);
        [natural, w.employment[e]]
    });
    let by = |[natural, now]: [f64; 2]| if now > 0.0 { natural / now } else { 1.0 };
    Some(sums.into_iter().map(by).collect())
}

/// What people expect of their pay from next month on (RFC 0703).
pub(crate) fn pay_growth(w: &mut EconWorld) {
    let Some(mut x) = w.pay_growth.take() else {
        return;
    };
    let (makes, pay) = (makes(w), w.pay_judged());
    if x.used_to.is_empty() {
        x = crate::pay_growth::PayGrowth::open(&w.paces(), makes, pay);
    } else {
        let expected: Vec<f64> = (w.layout.country_provinces.iter())
            .map(|own| match own.first() {
                Some(&i) if w.anchored_expectations => w.expected_inflation_at(i as usize),
                _ => 0.0,
            })
            .collect();
        x.step(makes, pay, &expected);
    }
    w.pay_growth = Some(x);
}

/// Log of what a worker can make in each country at its natural rate of employment and full hours.
fn makes(w: &EconWorld) -> Vec<f64> {
    let inp = &*w.inputs;
    let r = rho(w.seeds.param::<f64>("econ.sigma_fl", w.params.sigma_fl));
    let fuller = fuller(w);
    let sums = by_country(w, |e| {
        let i = inp.enterprises.province[e] as usize;
        let (a, l0) = tech(inp, &w.scratch.drift, &w.scratch.cap, e);
        let natural = match &fuller {
            Some(by) => w.employment[e] * by[inp.country_of(i)],
            None => l0 * (w.labour_supply(i) / w.layout.labour_supply[i]),
        };
        [value_added(
            a,
            inp.enterprises.va0[e] * worth(w, e),
            l0,
            inp.ent_s_l(e),
            r,
            natural,
        )]
    });
    (w.layout.country_provinces.iter().zip(sums))
        .map(|(own, [made])| {
            let people: f64 = own.iter().map(|&i| w.labour_supply(i as usize)).sum();
            libm::log(made / people)
        })
        .collect()
}

/// What monetary policy observes, per country: the aggregates of its currency area, so a shared
/// currency's bank reads the whole area.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AreaObservation {
    /// The area's consumption-weighted buyer price level.
    pub level: Vec<f64>,
    /// The area's real value added.
    pub output: Vec<f64>,
    /// Its potential ([`output_and_potential`]).
    pub potential: Vec<f64>,
}

/// [`AreaObservation`] now. An area is a currency's countries, by the currency layer or, while
/// it is off, by the pack's map; without either each country is its own.
pub(crate) fn observe_areas(w: &EconWorld) -> AreaObservation {
    let area: Vec<u32> = match (&w.currencies, &w.inputs.currencies) {
        (Some(cur), _) => cur.of_country.clone(),
        (None, Some(map)) => map.of_country.clone(),
        (None, None) => (0..w.inputs.n_countries() as u32).collect(),
    };
    let spread = |by_area: &[f64]| area.iter().map(|&a| by_area[a as usize]).collect();
    let sum = |x: &[f64]| {
        let mut total = vec![0.0; area.iter().max().map_or(0, |&a| a as usize + 1)];
        for (&a, x) in area.iter().zip(x) {
            total[a as usize] += x;
        }
        spread(&total)
    };
    let (output, potential) = output_and_potential(w);
    let n = area.iter().max().map_or(0, |&a| a as usize + 1);
    AreaObservation {
        level: spread(&w.price_levels(&w.provinces_by(&area, n))),
        output: sum(&output),
        potential: sum(&potential),
    }
}

/// System 230 (`specs/money/SPEC.md`, P5 B1): monthly policy rate of each country's bank from
/// its currency area's price level and output gap ([`observe_areas`]). Reads the world, changes only the policy state and, with the
/// regime hazards on, appends each regime switch to the event log in country order (RFC 0509).
/// A no-op when monetary policy is off.
pub fn monetary(w: &mut EconWorld, ctx: &Ctx) {
    let Some(policy) = &w.monetary else {
        return;
    };
    let nc = policy.banks.len();
    let seen = observe_areas(w);
    let reserves: Vec<f64> = (0..nc)
        .map(|c| {
            w.currencies
                .as_ref()
                .map_or(0.0, |cur| cur.reserves(&w.ledger, c))
        })
        .collect();
    if let Some(policy) = &mut w.monetary {
        policy.step(&seen.level, &seen.output, &seen.potential);
        if policy.hazards.is_some() {
            let u: Vec<f64> = (0..nc)
                .map(|c| {
                    ctx.stream(crate::regime_hazard::KIND, EntityId(c as u32))
                        .uniform()
                })
                .collect();
            let e: Vec<f64> = (0..nc)
                .map(|c| {
                    w.currencies
                        .as_ref()
                        .map_or(1.0, |cur| cur.e[cur.of_country[c] as usize])
                })
                .collect();
            for (c, class) in policy.switch_regimes(&u, &reserves, &e) {
                w.events.push(Event {
                    tick: ctx.tick,
                    system: ctx.system,
                    kind: crate::events::REGIME_SWITCH,
                    subject: EntityId(c as u32),
                    value: class.index() as f64,
                });
            }
        }
    }
}

/// System 232 (`specs/money/SPEC.md`, P5 C1; ADRs 0359 to 0363): monthly collection and
/// spending through each country's government account. The income and payroll base is the pops'
/// wage income (their province's wage bill by effective labour, as the E-step splits it), the
/// VAT and excise base their spending; corporate tax, taxes on trade and royalties were
/// collected at E4 ([`distribute`], ADR 0870). Each tax taken here comes from the pops of its
/// base by [`largest_remainder`] over their minor-unit amounts. Spending is paid to pops by
/// population, but for what the government sets aside to buy goods itself (RFC 0587), and interest, on the debt at the start of the tick (ADR 0871) at a rate that follows the policy rate (RFC 0609), by dividend share
/// ([`split`], as the E4 payouts). The deficit leaves the account negative. A country without
/// pops has no base and no budget. Then each country's education spending of the tick goes to
/// the education drivers ([`super::population::education_spending`], #1647). A no-op when the
/// fiscal system is off.
pub fn fiscal(w: &mut EconWorld, ctx: &Ctx) {
    use crate::fiscal::{EXCISES, N_REVENUE, PAYROLL, PERSONAL_INCOME, VAT};
    let gap = match &w.fiscal {
        Some(g) if !g.rule.is_empty() => {
            let (output, potential) = output_and_potential(w);
            let gap = output.iter().zip(&potential);
            gap.map(|(y, p)| libm::log(y / p)).collect()
        }
        _ => vec![0.0; w.inputs.n_countries()],
    };
    let hours: Vec<f64> = (0..w.inputs.n_provinces()).map(|i| w.hours(i)).collect();
    let Some(government) = &mut w.fiscal else {
        return;
    };
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let (ng, n_pops) = (inp.n_goods(), inp.n_pops());
    // a bill for each skill of a province, one without skill segments
    let segments = w.segments.as_ref();
    let ns = segments.map_or(1, |s| s.n_skills());
    let skill = |k: usize| segments.map_or(0, |s| s.skill_of(inp.pops.edu[k]));
    let payroll = |k: usize| inp.pops.province[k] as usize * ns + skill(k);
    let mut province_bill = vec![0.0; inp.n_provinces() * ns];
    (province_bill.par_chunks_mut(ns).enumerate()).for_each(|(p, bill)| {
        let wage = w.wage[p] * hours[p];
        for e in lay.enterprises(p) {
            for (skill, bill) in bill.iter_mut().enumerate() {
                *bill += match segments {
                    None => wage * w.employment[e],
                    Some(s) => s.pay(inp, e, skill, wage),
                };
            }
        }
    });
    let effective: Vec<f64> = (0..n_pops)
        .into_par_iter()
        .with_min_len(1024)
        .map(|k| w.params.edu_eff[usize::from(inp.pops.edu[k])] * w.employed[k])
        .collect();
    let mut province_effective = vec![0.0; inp.n_provinces() * ns];
    (province_effective.par_chunks_mut(ns).enumerate()).for_each(|(p, sum)| {
        for k in lay.pops(p) {
            sum[skill(k)] += effective[k];
        }
    });
    let wage_income: Vec<i64> = (0..n_pops)
        .into_par_iter()
        .map(|k| {
            let i = payroll(k);
            if province_effective[i] > 0.0 {
                to_minor(province_bill[i] * effective[k] / province_effective[i])
            } else {
                0
            }
        })
        .collect();
    let spending: Vec<i64> = w
        .scratch
        .pop_spend
        .par_chunks(ng)
        .map(|x| to_minor(x.iter().sum::<f64>()))
        .collect();
    let base = |amounts: &[i64], pops: &[u32]| -> i128 {
        pops.iter().map(|&k| i128::from(amounts[k as usize])).sum()
    };
    let bases: Vec<[Option<i128>; N_REVENUE]> = lay
        .country_pops
        .par_iter()
        .map(|pops| {
            if pops.is_empty() {
                return [Some(0); N_REVENUE];
            }
            let mut b = [None; N_REVENUE];
            b[PERSONAL_INCOME] = Some(base(&wage_income, pops));
            b[PAYROLL] = b[PERSONAL_INCOME];
            b[VAT] = Some(base(&spending, pops));
            b[EXCISES] = b[VAT];
            b
        })
        .collect();
    assert_eq!(
        w.scratch.fiscal.opening.len(),
        bases.len(),
        "the tick was not opened"
    );
    let mut debt = government.debt(&w.scratch.fiscal.opening);
    let paid = if government.purchases.is_some() {
        paid_for_goods(&w.ledger, &lay.accounts.government)
    } else {
        Vec::new()
    };
    government.keep_unspent(&paid);
    let mut forgiven = vec![0; debt.len()];
    if let Some(policy) = &w.monetary {
        let own = own_bank(government, w.currencies.as_ref());
        let mood = |c| w.risk.as_ref().map_or(0.0, |r| r.premium(c));
        for (c, rule) in government.rule.iter_mut().enumerate() {
            let u = (ctx.stream(crate::fiscal::DEFAULT_KIND, EntityId(c as u32))).uniform();
            let holders = government.debt_holders[c];
            let lost = (debt[c] as f64 * crate::fiscal::HAIRCUT) as i128;
            let lost = lost.min(w.ledger.money_wide(holders));
            let owes = lost > 0;
            let hazard = f64::from(u8::from(owes)) * rule.default_hazard(own[c], mood(c));
            if !rule.meet_lenders(u, hazard) {
                continue;
            }
            // banks first, for their part of the bonds (RFC 0656)
            let mut on_banks = 0;
            if let Some((banks, book)) =
                (w.banks.as_mut()).and_then(|b| Some((b.account[c], b.books[c].as_mut()?)))
            {
                let held = crate::banks::OWN_BONDS[usize::from(rule.rich)];
                on_banks = book.lose_bonds(held, crate::fiscal::HAIRCUT, lost);
                forgive(&mut w.ledger, banks, lay.accounts.government[c], on_banks);
            }
            forgive(
                &mut w.ledger,
                holders,
                lay.accounts.government[c],
                lost - on_banks,
            );
            w.events.push(Event {
                tick: ctx.tick,
                system: ctx.system,
                kind: crate::events::SOVEREIGN_DEFAULT,
                subject: EntityId(c as u32),
                value: lost as f64 / debt[c] as f64,
            });
            if let Some(cur) = &w.currencies {
                let gdp = debt[c] as f64 / rule.owed;
                let k = cur.of_country[c] as usize;
                let size = (crate::fund::SIZE * gdp * cur.e[k]).round() as i128;
                let loans = &mut government.fund;
                loans.resize(debt.len(), crate::fund::Loan::default());
                if loans[c].left == 0 {
                    loans[c] = crate::fund::Loan::new(size);
                }
            }
            debt[c] -= lost;
            forgiven[c] = lost;
        }
        let premium: Vec<f64> = (government.rule.iter().zip(&own).enumerate())
            .map(|(c, (r, own))| r.premium(*own, mood(c)))
            .collect();
        government.renew_debt(&policy.rates, &premium);
    }
    // the growth of the workforce and of the world is the run's own (ADRs 1011 and 1229)
    let left_out: Vec<f64> = (0..bases.len())
        .map(|c| match government.trend.get(c) {
            Some(x) => {
                x - w
                    .scratch
                    .output_growth
                    .get(c)
                    .map_or(0.0, |g| libm::log(*g))
            }
            None => 0.0,
        })
        .collect();
    w.scratch.fiscal.owed.clone_from(&debt);
    let fund = borrow_from_the_fund(
        &mut government.fund,
        w.monetary.as_ref(),
        w.currencies.as_ref(),
        &mut w.ledger,
        &lay.accounts.government,
    );
    let mut budgets = government.step(
        &bases,
        &w.scratch.fiscal.dividends,
        &debt,
        &gap,
        &left_out,
        &fund,
    );
    for (b, lost) in budgets.iter_mut().zip(forgiven) {
        b.forgiven = lost;
    }
    let education: Vec<i128> = budgets.iter().map(|b| b.education).collect();

    let acc = &lay.accounts;
    // per country, what each of its pops pays of the four taxes, and gets of the transfers and the interest
    let shares: Vec<[Vec<i64>; 6]> = (budgets.par_iter())
        .zip(&lay.country_pops)
        .map(|(b, pops)| {
            let taxes = [
                (b.revenue[PERSONAL_INCOME], &wage_income),
                (b.revenue[PAYROLL], &wage_income),
                (b.revenue[VAT], &spending),
                (b.revenue[EXCISES], &spending),
            ];
            let [income, payroll, vat, excises] = taxes.map(|(tax, amounts)| {
                let weights: Vec<i64> = pops.iter().map(|&k| amounts[k as usize]).collect();
                let mut parts = Vec::with_capacity(pops.len());
                largest_remainder(tax, &weights, &mut parts);
                parts
            });
            let population = pops.iter().map(|&k| w.people.population[k as usize]);
            let wealth = pops.iter().map(|&k| {
                let k = k as usize;
                if inp.pops.dividend.is_empty() {
                    inp.pops.population[k]
                } else {
                    inp.pops.dividend[k]
                }
            });
            let (mut transfers, mut interest) = (Vec::new(), Vec::new());
            split(b.transfers(), population, &mut transfers);
            split(b.interest.abs(), wealth, &mut interest);
            [income, payroll, vat, excises, transfers, interest]
        })
        .collect();
    in_countries(&mut w.ledger, lay, &shares, |c, shares, ledger| {
        let (gov, pops) = (acc.government[c], &lay.country_pops[c]);
        let [taxes @ .., transfers, interest] = shares;
        for (&k, &part) in taxes.iter().flat_map(|parts| pops.iter().zip(parts)) {
            ledger.settle(TAX, acc.pop[k as usize], gov, part);
        }
        for (&k, &part) in pops.iter().zip(transfers) {
            ledger.settle(GOV_TRANSFER, gov, acc.pop[k as usize], part);
        }
        for (&k, &part) in pops.iter().zip(interest) {
            let pop = acc.pop[k as usize];
            if budgets[c].interest >= 0 {
                ledger.settle(GOV_INTEREST, gov, pop, part);
            } else {
                ledger.settle(GOV_INTEREST, pop, gov, part);
            }
        }
    });
    w.scratch.fiscal.budgets = budgets;
    super::population::education_spending(w, &education);
}

/// Each country's households save part of what its government borrowed this month, a pop by its share of dividends, as interest
/// is paid (RFC 0623); of a surplus they spend that part instead. Nothing without the fiscal system and the consumption rule.
pub(super) fn save_for_debt(w: &mut EconWorld) {
    let (Some(government), Some(rule)) = (&w.fiscal, &mut w.consumption) else {
        return;
    };
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let balances: Vec<i128> = (lay.accounts.government.iter())
        .map(|&a| w.ledger.money_wide(a))
        .collect();
    let debt = government.debt(&balances);
    for ((owes, owed), pops) in debt
        .iter()
        .zip(&w.scratch.fiscal.owed)
        .zip(&lay.country_pops)
    {
        let wealth = |k: &u32| {
            let k = *k as usize;
            *inp.pops.dividend.get(k).unwrap_or(&inp.pops.population[k])
        };
        let total: f64 = pops.iter().map(wealth).sum();
        if total <= 0.0 {
            continue;
        }
        let borrowed = to_numeraire_wide(owes - owed);
        for k in pops {
            rule.save_for_debt(*k as usize, borrowed * wealth(k) / total);
        }
    }
}

/// What each account of `government` paid for goods this tick.
fn paid_for_goods(ledger: &Ledger, government: &[AccountId]) -> Vec<i128> {
    let (country, none) = (
        crate::world::place_in(government),
        vec![0; government.len()],
    );
    let parts: Vec<&[Entry]> = ledger.journal().parts(1 << 14).collect();
    let by_part = parts.par_iter().map(|part| {
        let mut paid = none.clone();
        for x in part.iter().filter(|x| x.flow == FINAL_DEMAND) {
            if let Some(paid) = paid.get_mut(country(x.from)) {
                *paid += i128::from(x.amount);
            }
        }
        paid
    });
    let mut paid = none.clone();
    for part in by_part.collect::<Vec<_>>() {
        paid.iter_mut().zip(part).for_each(|(a, b)| *a += b);
    }
    paid
}

/// Pays the one-off transfers due ([`crate::fiscal::Government::one_off`], RFC 0481) from each
/// government account to its pops, split by population as the fiscal transfers are, and returns
/// each pop's part, which expected income leaves out (ADR 0711); `None` when none is due.
pub(super) fn pay_one_offs<T: Real>(w: &mut EconWorld<T>) -> Option<Vec<i64>> {
    let g = w.fiscal.as_mut()?;
    if g.one_off.iter().all(|&x| x == 0) {
        return None;
    }
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let (mut got, mut parts) = (vec![0; inp.n_pops()], Vec::new());
    for (c, pops) in lay.country_pops.iter().enumerate() {
        let total = std::mem::take(&mut g.one_off[c]);
        let population = pops.iter().map(|&k| w.people.population[k as usize]);
        split(total, population, &mut parts);
        for (&k, &part) in pops.iter().zip(&parts) {
            pay(
                &mut w.ledger,
                ONE_OFF,
                acc.government[c],
                acc.pop[k as usize],
                part,
            );
            got[k as usize] = part;
        }
    }
    Some(got)
}

/// System 234 (P5 D1, ADR 0204, #534): each enterprise places its order and its pipeline
/// draws the goods it needs this tick from the enterprise's stocks, bought with its input
/// orders at E3 ([`demand`]); the work moves on by the covered share ([`crate::investment::fill`]) and
/// the goods drawn are destroyed as capital put in place. With the 7.4 order rule on, the rule
/// then adds the tick ([`investment_observation`]) to the quarter's sums (RFC 0477); system 243
/// ([`investment_order`]) refreshes the orders at the quarter's end. With banks on, their lending for the
/// investment comes last (RFC 0597). A no-op when capital is off.
pub fn investment(w: &mut EconWorld) {
    let Some(c) = &w.capital else {
        return;
    };
    let obs = c.rule.is_some().then(|| investment_observation(w));
    let c = w.capital.as_mut().expect("checked");
    let ng = w.inputs.n_goods();
    let (ledger, acc) = (&mut w.ledger, &w.layout.accounts);
    let (work, drawn) = c.invest(ng, |e, g| ledger.goods(acc.enterprise[e], g));
    ledger.destroy_blocks(&drawn, |e| acc.enterprise[e]);
    // the prices of the month's observation serve the banks too
    let mut price = None;
    if let Some(obs) = obs {
        let capital: Vec<f64> = c.pipelines.par_iter().map(|p| p.capital()).collect();
        let rule = c.rule.as_mut().expect("checked");
        rule.step(&obs, &work, &capital);
        price = Some(obs.unit_price);
    }
    if w.banks.is_none() {
        return;
    }
    let price = price.unwrap_or_else(|| capital_prices(w));
    let c = w.capital.as_ref().expect("checked");
    let (pipelines, n) = (c.pipelines.par_chunks(c.classes), c.classes);
    let (worth, spent): (Vec<f64>, Vec<f64>) = pipelines
        .zip(price.par_chunks(n).zip(work.par_chunks(n)))
        .map(|(pipelines, (price, work))| {
            let (mut worth, mut spent) = (0.0, 0.0);
            for (p, (price, x)) in pipelines.iter().zip(price.iter().zip(work)) {
                worth += price * p.capital();
                spent += price * x;
            }
            (worth, spent)
        })
        .unzip();
    banking::lend_for_investment(w, &worth, &spent);
}

/// The cost of a unit of capital of each pipeline at its province's buyer prices through its mix, goods
/// without a finite price left out.
fn capital_prices(w: &EconWorld) -> Vec<f64> {
    let (inp, ng) = (&*w.inputs, w.inputs.n_goods());
    let c = w.capital.as_ref().expect("capital on");
    (c.mix.par_iter().enumerate())
        .map(|(j, mix)| {
            let i = inp.enterprises.province[j / c.classes] as usize;
            let price = &w.price_index[i * ng..(i + 1) * ng];
            (mix.iter().zip(price))
                .filter(|(_, p)| p.is_finite())
                .map(|(m, p)| m * p)
                .sum()
        })
        .collect()
}

/// System 243 (`specs/money/SPEC.md`, RFC 0510): at a calendar quarter's end, after system 234,
/// the 7.4 order rule writes the next quarter's per-tick orders from the quarter's sums and each
/// country's area expected inflation over a year ([`OrderRule::refresh`], RFC 0477), less what an
/// enterprise could not pay for, with its loans where there are banks and out of its own money where not (RFCs 0597, 0644). A no-op when the rule is off.
///
/// [`OrderRule::refresh`]: crate::investment_rule::OrderRule::refresh
pub fn investment_order(w: &mut EconWorld) {
    if !w.capital.as_ref().is_some_and(|c| c.rule.is_some()) {
        return;
    }
    let inflation = expected_inflation(w);
    let c = w.capital.as_ref().expect("checked");
    let spent = c.rule.as_ref().expect("checked").work().to_vec();
    let warm = c.rule.as_ref().expect("checked").refreshes >= crate::investment_rule::WARM_UP;
    let own = w
        .capital
        .as_mut()
        .expect("checked")
        .rule
        .as_mut()
        .expect("checked")
        .covered();
    // banks count what they leave uncovered themselves
    let mut funded = if w.banks.is_some() {
        banking::funded(w, &spent)
    } else {
        own
    };
    if !warm {
        funded.fill(1.0);
    }
    let grown = growth_factors(w);
    let c = w.capital.as_mut().expect("checked");
    let rule = c.rule.as_mut().expect("checked");
    rule.refresh(&inflation, &mut c.order);
    // homes follow what people earn through their price, so they take no growth of their own
    if !grown.is_empty() {
        for (orders, &i) in (c.order.chunks_mut(c.classes)).zip(&w.inputs.enterprises.province) {
            let by = grown[w.inputs.country_of(i as usize)];
            orders.iter_mut().for_each(|x| *x *= by);
        }
    }
    if let Some(h) = &w.housing {
        for (e, &i) in w.inputs.enterprises.province.iter().enumerate() {
            if usize::from(w.inputs.enterprises.good[e]) == h.services {
                let (i, j) = (i as usize, e * c.classes);
                let homes = rule.reference[j] * h.starts(i);
                c.order[j] += h.share[i] * (homes - c.order[j]);
            }
        }
    }
    for (orders, share) in c.order.chunks_mut(c.classes).zip(&funded) {
        orders.iter_mut().for_each(|x| *x *= share);
    }
}

/// What the 7.4 order rule reads at system 234 (RFC 0477): each enterprise's profit in
/// numeraire, each pipeline's cost of a unit of capital at its province's buyer prices through
/// its mix (goods without a finite price left out), each country's real value added
/// ([`output_and_potential`]), over the growth (RFCs 0681 and 0691) that orders follow by themselves, and its cost of
/// capital ([`cost_of_capital`]).
pub fn investment_observation(w: &EconWorld) -> crate::investment_rule::Observation {
    let cost = cost_of_capital(w, loan_premium);
    let premium = (cost.iter().zip(cost_of_capital(w, |_, _| 0.0)))
        .map(|(r, calm)| r - calm)
        .collect();
    // each adds up by country on one thread
    let (unit_price, (mut output, output_price)) = rayon::join(
        || capital_prices(w),
        || rayon::join(|| output_and_potential(w).0, || output_prices(w)),
    );
    for (y, grown) in output.iter_mut().zip(growth_factors(w)) {
        *y /= grown;
    }
    crate::investment_rule::Observation {
        profit: w.profit.clone(),
        unit_price,
        output,
        output_price,
        cost,
        premium,
    }
}

/// What a worker makes in each country over what they made at the opening, by the world's growth, the country's catching up and the sectors it works in;
/// empty while neither is on.
fn growth_factors(w: &EconWorld) -> Vec<f64> {
    if !w.grows() {
        return Vec::new();
    }
    (0..w.inputs.n_countries())
        .map(|c| libm::exp(w.grown(c)))
        .collect()
}

/// Each country's price of what its enterprises make over the data state's, each by its value added there; 1 where it has none.
fn output_prices(w: &EconWorld) -> Vec<f64> {
    let inp = &*w.inputs;
    let sums = by_country(w, |e| {
        let (i, va0) = (inp.enterprises.province[e] as usize, inp.enterprises.va0[e]);
        let price = w.markets.price[i * inp.n_goods() + usize::from(inp.enterprises.good[e])];
        [va0 * price / inp.base_output_price(e), va0]
    });
    (sums.iter())
        .map(|[now, then]| if *then > 0.0 { now / then } else { 1.0 })
        .collect()
}

/// The inflation each country expects over a year: its area's expected inflation on top of the trend its prices
/// are measured against ([`crate::monetary::Policy::trend`]); 0 without a central bank, whose missing rate answers no
/// inflation, so that the real cost of capital stays put.
fn expected_inflation(w: &EconWorld) -> Vec<f64> {
    // a country's provinces expect the same
    (w.layout.country_provinces.iter().enumerate())
        .map(|(c, own)| match (&w.monetary, own.last()) {
            (Some(m), Some(&i)) => m.trend(c) + 12.0 * w.expected_inflation_at(i as usize),
            _ => 0.0,
        })
        .collect()
}

/// The part of [`expected_inflation`] that makes loans cheap: at most [`crate::banks::DEAR_INFLATION`], or the trend where that is higher
/// (RFC 0684). What a lower real rate does to credit was measured on changes of a few points; at minus hundreds of percent the same
/// figures have everyone borrow all there is.
fn inflation_off_loans(w: &EconWorld) -> Vec<f64> {
    (expected_inflation(w).into_iter().enumerate())
        .map(|(c, pi)| {
            let trend = w.monetary.as_ref().map_or(0.0, |m| m.trend(c));
            pi.min(trend.max(crate::banks::DEAR_INFLATION))
        })
        .collect()
}

/// Each country's policy rate less the inflation that its borrowers count ([`inflation_off_loans`]), annual; 0 without monetary policy.
pub(crate) fn real_policy_rate(w: &EconWorld) -> Vec<f64> {
    (inflation_off_loans(w).iter().enumerate())
        .map(|(c, pi)| w.monetary.as_ref().map_or(0.0, |m| m.rates[c]) - pi)
        .collect()
}

/// Each country's mortgage rate less the inflation that its borrowers count, annual: the policy rate with its banks' premium.
pub(crate) fn real_mortgage_rate(w: &EconWorld) -> Vec<f64> {
    (inflation_off_loans(w).iter().enumerate())
        .map(|(k, pi)| {
            let i = w.monetary.as_ref().map_or(0.0, |m| m.rates[k]);
            i + loan_premium(w, k) - pi
        })
        .collect()
}

/// Takes `amount` of what `government` owes from the account of a holder that it does not pay back.
fn forgive(ledger: &mut Ledger, holder: AccountId, government: AccountId, amount: i128) {
    let amount = i64::try_from(amount).unwrap_or_else(|_| overflow("a haircut".into()));
    pay(ledger, GOV_DEBT, holder, government, amount);
}

/// A month of the IMF's `loans` (RFC 0659), at the policy rate of the numeraire's bank: per country, in its money, what it lends less
/// what it is paid, and what it is then owed.
fn borrow_from_the_fund(
    loans: &mut [crate::fund::Loan],
    policy: Option<&crate::monetary::Policy>,
    currencies: Option<&Currencies>,
    ledger: &mut Ledger,
    government: &[AccountId],
) -> Vec<[i128; 2]> {
    let (Some(policy), Some(cur)) = (policy, currencies) else {
        return Vec::new();
    };
    let rate = policy.rates[cur.bank_country()[cur.numeraire as usize]];
    (loans.iter_mut().enumerate())
        .map(|(c, loan)| {
            let month = loan.month(rate);
            let k = cur.of_country[c] as usize;
            let lent = crate::fund::post(cur, ledger, k, government[c], month);
            [lent, (loan.owed as f64 / cur.e[k]).round() as i128]
        })
        .collect()
}

/// Whether each country's bank is its own (RFC 0654): it makes more than half of the GDP of those that share its currency.
fn own_bank(g: &Government, currencies: Option<&Currencies>) -> Vec<bool> {
    let Some(map) = currencies else {
        return vec![true; g.rule.len()];
    };
    let mut area = vec![0.0; map.e.len()];
    for (r, &k) in g.rule.iter().zip(&map.of_country) {
        area[k as usize] += r.gdp;
    }
    (g.rule.iter().zip(&map.of_country))
        .map(|(r, &k)| 2.0 * r.gdp > area[k as usize])
        .collect()
}

/// The premium that country `k`'s banks add to their loan rates, 0 without a book.
pub(super) fn bank_premium(w: &EconWorld, k: usize) -> f64 {
    let book = w.banks.as_ref().and_then(|b| b.books[k].as_ref());
    book.map_or(0.0, |b| b.loan_premium())
}

/// The premium on a new loan in country `k`: its banks' and what risk appetite adds (RFC 0620).
fn loan_premium(w: &EconWorld, k: usize) -> f64 {
    bank_premium(w, k) + w.risk.as_ref().map_or(0.0, |r| r.premium(k))
}

/// Each country's cost of capital less the inflation it expects, annual, at least 0.
pub fn real_cost_of_capital(w: &EconWorld) -> Vec<f64> {
    (cost_of_capital(w, loan_premium).iter())
        .zip(expected_inflation(w))
        .map(|(r, pi)| (r - pi).max(0.0))
        .collect()
}

/// Each country's cost of capital, annual, at its policy rate, corporate tax rate and `premium` on loans
/// ([`crate::investment_rule::cost_of_capital`]; 0 for a system that is off).
fn cost_of_capital(w: &EconWorld, premium: impl Fn(&EconWorld, usize) -> f64) -> Vec<f64> {
    (0..w.inputs.n_countries())
        .map(|k| {
            let i = w.monetary.as_ref().map_or(0.0, |m| m.rates[k]);
            let tau = w.fiscal.as_ref().map_or(0.0, |g| {
                g.fiscal[k].instruments[crate::fiscal::CORPORATE].rate
            });
            crate::investment_rule::cost_of_capital(i, tau, premium(w, k))
        })
        .collect()
}

/// System 233 (`specs/money/SPEC.md`, P5 C3; ADRs 0278, 0640 to 0642): the energy wedges held at
/// their t0 rates, on one destination basis. Every buyer in a country, household or enterprise,
/// chose at the buyer price, market price plus the wedge ([`demand`], [`labour`]), and pays the
/// wedge on the units it bought this tick: of a local good the units an enterprise drew at E2
/// ([`produce`]) and the units each buyer took at clearing ([`clear`]), of a traded good the
/// delivered units of its order, home and pipeline ([`dispatch`]). So an import pays it and an
/// export does not. For each country and energy good the amount is the wedge times those units,
/// summed in province then buyer order and rounded half to even once, and [`split`] shares it over
/// the buyers by their units, the parts adding up to it exactly; an excise is paid to the country's
/// government account under TAX, a subsidy from it under GOV_TRANSFER (ADR 0360); the wedge on
/// what the government itself buys is booked and moves no money (RFC 0587). A pop's part
/// settles its purchases, so it moves the consumption rule's carried balance `A`, not its next
/// receipts (RFC 0480). A no-op when the energy policy is off.
pub fn energy_policy(w: &mut EconWorld) {
    let Some(policy) = &w.energy else {
        return;
    };
    let (inp, lay, sc) = (&*w.inputs, &*w.layout, &w.scratch);
    let (nt, acc) = (inp.goods.traded, &lay.accounts);
    let (mut buyers, mut parts) = (Vec::new(), Vec::new());
    let mut booked = vec![[0i128; 2]; policy.countries.len()];
    let mut own = booked.clone();
    for (c, wedges) in policy.countries.iter().enumerate() {
        let gov = acc.government[c];
        for (&g, &wedge) in policy.goods.iter().zip(&wedges.wedge) {
            if wedge == 0 {
                continue;
            }
            buyers.clear();
            for i in lay.country_provinces[c].iter().map(|&i| i as usize) {
                if g < nt {
                    let p = &sc.payments[g];
                    let lo = if i == 0 {
                        0
                    } else {
                        p.order_ends[i - 1] as usize
                    };
                    for o in &p.orders[lo..p.order_ends[i] as usize] {
                        buyers.push((o.account, o.home + o.slots.iter().sum::<f64>()));
                    }
                } else {
                    for (units, ends) in [
                        (&sc.energy_drawn, &sc.energy_drawn_ends),
                        (&sc.energy_bought, &sc.energy_bought_ends),
                    ] {
                        let lo = if i == 0 { 0 } else { ends[i - 1] as usize };
                        let mine = units[lo..ends[i] as usize].iter().filter(|x| x.1 == g);
                        buyers.extend(mine.map(|&(account, _, units)| (account, units)));
                    }
                }
            }
            let units: f64 = buyers.iter().map(|b| b.1).sum();
            if units <= 0.0 {
                continue;
            }
            let amount = wedge_amount(wedge, units);
            booked[c][usize::from(wedge < 0)] += amount;
            split(amount, buyers.iter().map(|b| b.1), &mut parts);
            for (&(account, _), &part) in buyers.iter().zip(&parts) {
                if account == gov {
                    own[c][usize::from(wedge < 0)] += i128::from(part);
                    continue;
                }
                let paid = if wedge > 0 {
                    pay(&mut w.ledger, TAX, account, gov, part);
                    -part
                } else {
                    pay(&mut w.ledger, GOV_TRANSFER, gov, account, part);
                    part
                };
                // the wedge settles a pop's purchases at the buyer price, so the consumption
                // rule's carried balance moves with it rather than next month's receipts
                if let Some(c) = &mut w.consumption
                    && let Some(k) = pop_of(acc, account)
                {
                    c.after[k] += paid;
                }
            }
        }
    }
    w.scratch.fiscal.wedges = booked;
    w.scratch.fiscal.own_wedges = own;
}

/// The pop whose account is `a`, if any.
fn pop_of(acc: &Accounts, a: AccountId) -> Option<usize> {
    let k = a.0.checked_sub(acc.pop.first()?.0)? as usize;
    (acc.pop.get(k) == Some(&a)).then_some(k)
}

/// `|wedge| units` in minor units, the product rounded half to even (IEEE 754
/// roundTiesToEven); `wedge` is minor units per physical unit.
pub(crate) fn wedge_amount(wedge: i128, units: f64) -> i128 {
    let amount = (wedge.unsigned_abs() as f64 * units).round_ties_even();
    assert!(
        amount < i128::MAX as f64,
        "energy wedge amount {amount} does not fit the ledger"
    );
    amount as i128
}
