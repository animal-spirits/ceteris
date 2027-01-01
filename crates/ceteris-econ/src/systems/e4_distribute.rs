//! E4 distribute: profit pools and payouts, transfers, write-offs and minor-unit apportionment.

use std::ops::Range;

use super::*;
use crate::fiscal::{ROYALTIES, TARIFFS};
use crate::{payout, stock_credit};
use ceteris_trade::market::Markets;

/// E4 (national ownership, owner 2026-10-25; limited liability of enterprises, owner
/// 2026-10-26; loss write-off, ADR 0112): every enterprise pays its balance into its country's
/// profit pool when the balance is positive and otherwise keeps it, so a loss stays with the
/// enterprise as retained losses, which later cash flow repays before anything is paid out;
/// every province market pays its signed cash flow (ADR 0112, Markets). Each country pays its
/// pool and its rebate account (tariffs) to its pops by population share N_k / N_c, so both
/// end the tick at zero. Each pool is one i128 sum, split once per tick by [`split`]: the
/// cumulative population shares of the country's pops in ID order rounded half to even, so the
/// parts add up to the pool exactly. With foreign owners (ADR 0310) the foreign-owned share f
/// of each positive enterprise payout goes to the world dividend account instead ([`split`]
/// of the payout by 1 - f and f), which pays each host's total over its owners' pools by its
/// parent vector before the pools pay their pops; with capital on, f is of the profit before the month's
/// investment (RFC 0629), and what the owners at home forgo for investment is taken from each of their country's pops by its
/// income ([`invest_by_income`], RFC 0650). With the fiscal system on (ADR 0870), an
/// enterprise of an extractive good first pays its royalty on the tick's sales, the rebate
/// account's receipts go to the government, and the pool pays corporate tax before it pays out. With
/// banks on (RFC 0589), enterprises first pay their interest, and the banks' dividends and what they pay
/// depositors go through the pool, the first before its tax. Then the transfers of tick `tick`
/// ([`transfer`]), then [`write_off`]. Records each pop's income of the tick, and as each
/// enterprise's profit its balance before the payout (this tick's cash flow less any loss it
/// carries).
pub fn distribute<T: Real + Send + Sync>(w: &mut EconWorld<T>, tick: u32) {
    let (inputs, layout) = (Arc::clone(&w.inputs), Arc::clone(&w.layout));
    let (inp, lay) = (&*inputs, &*layout);
    let acc = &lay.accounts;
    // the pops' purchases have settled: what they receive from here to the next E3 is receipts
    if let Some(c) = &mut w.consumption {
        (c.after.par_iter_mut().zip(&acc.pop))
            .with_min_len(1024)
            .for_each(|(after, &pop)| *after = w.ledger.money(pop));
    }
    // room for a payment to each of the pool, the owners abroad and the state per enterprise,
    // the markets' payments, and what a pop receives and pays
    w.ledger
        .reserve(2 * w.profit.len() + inp.n_provinces() + 4 * acc.pop.len());
    let mut work = work_done(w);
    let external = external_work(w, &work);
    let mut months = banking::charge_interest(w);
    let mut parts_t = Vec::new();
    let n_abroad = if acc.foreign.is_some() {
        inp.n_countries()
    } else {
        0
    };
    // a country without pops has no base and no budget
    let has_budget = |c: usize| !lay.country_pops[c].is_empty();
    let (paid_out, posts) = pay_out(w, &work);
    // sales and royalties due by country, what each country's government takes out of its people's income before they
    // are paid, what goes abroad, and what the pools lack of each country's profits because enterprises invest it
    let mut royalties = vec![[0i128; 2]; inp.n_countries()];
    let mut state: Vec<i128> = vec![0; inp.n_countries()];
    let mut abroad: Vec<i128> = vec![0; n_abroad];
    let mut abroad_t = vec![T::cst(0.0); if T::TANGENTS { n_abroad } else { 0 }];
    let mut invested: Vec<i128> = vec![0; inp.n_countries()];
    for (i, x) in paid_out.iter().enumerate() {
        let c = inp.country_of(i);
        royalties[c] = [
            royalties[c][0] + x.royalties[0],
            royalties[c][1] + x.royalties[1],
        ];
        state[c] += x.state;
        invested[c] += x.invested;
        if n_abroad > 0 {
            abroad[c] += x.abroad;
        }
    }
    w.scratch.fiscal.dividends.clear();
    if w.state_cells.is_some() {
        assert!(
            w.fiscal.is_some(),
            "`section.state_cells` needs `section.fiscal` or `section.energy_policy` on after it"
        );
        w.scratch.fiscal.dividends.extend_from_slice(&state);
    }
    for p in posts {
        if let (Post::Money(from, to, x), true) = (&p, n_abroad > 0)
            && Some(*to) == acc.foreign
        {
            let e = (from.0 - acc.enterprise[0].0) as usize;
            abroad_t[inp.country_of(inp.enterprises.province[e] as usize)] += *x;
        }
        p.apply(w);
    }
    let bt = &mut w.balance_t;
    if let Some(account) = acc.foreign {
        let currencies = w.currencies.as_ref();
        let entries: Vec<Vec<Entry>> = (abroad.par_iter().enumerate())
            .map(|(h, &total)| {
                let (mut parts, mut entries) = (Vec::new(), Vec::new());
                if total > 0 {
                    split(total, inp.countries.owners[h].iter().copied(), &mut parts);
                }
                for (&part, &pool) in parts.iter().zip(&acc.dividend) {
                    let pay = |from, to, amount| {
                        if amount != 0 {
                            entries.push(Entry {
                                flow: FOREIGN_DIVIDEND,
                                from,
                                to,
                                amount,
                            });
                        }
                    };
                    entries_across(currencies, account, pool, part, pay);
                }
                entries
            })
            .collect();
        for block in entries {
            w.ledger.post_block(block);
        }
        for (h, _) in (abroad_t.iter().enumerate()).filter(|&(h, _)| abroad[h] > 0) {
            let weights: Vec<T> = (inp.countries.owners[h].iter())
                .map(|&o| T::cst(o))
                .collect();
            split_t(abroad_t[h], &weights, &mut parts_t);
            for (&pool, &part) in acc.dividend.iter().zip(&parts_t) {
                post_t(bt, account, pool, part);
            }
        }
    }
    banking::settle_banks(w, &mut months);
    if let Some(p) = &mut w.payouts {
        p.months += 1;
        // what an enterprise repays its banks with is earned as much as what it invests
        (work.par_iter_mut().zip(&p.kept))
            .with_min_len(1024)
            .for_each(|(cost, &kept)| *cost += to_numeraire(kept));
    }
    if let Some(government) = &mut w.fiscal {
        assert!(
            !T::TANGENTS,
            "fiscal policy carries no tangents (lift rejects it)"
        );
        for (c, (&pool, &gov)) in acc.dividend.iter().zip(&acc.government).enumerate() {
            if !has_budget(c) {
                government.corporate_tax(c, 0);
                continue;
            }
            // the taxes on trade go to the budget, so the rebate below pays nothing
            let duties = w.ledger.money_wide(acc.rebate[c]);
            pay(&mut w.ledger, TAX, acc.rebate[c], gov, narrow(duties));
            government.collect(c, TARIFFS, duties, duties);
            let [sales, due] = royalties[c];
            government.collect(c, ROYALTIES, sales, due);
            let base = w.ledger.money_wide(pool).max(0);
            let tax = government.corporate_tax(c, base);
            pay(&mut w.ledger, TAX, pool, gov, narrow(tax));
            state[c] += duties + due + tax;
        }
    }
    banking::pay_depositors(w, &months);
    pay_for_external(w, &external, &mut invested);
    pay_pools(w, lay, &invested);
    transfer(w, tick, &work, &state);
    w.income = incomes_paid(w);
    banking::pay_mortgages(w);
    write_off(w);
}

/// What each pop was paid this tick, with its tangents.
fn incomes_paid<T: Real + Send + Sync>(w: &EconWorld<T>) -> Vec<T> {
    (0..w.scratch.income_paid.len())
        .into_par_iter()
        .with_min_len(1024)
        .map(|k| w.income_paid(k))
        .collect()
}

/// Pays each country's profit pool to its pops by dividend share (by wealth, ADR 0104), less what they save of it for the
/// `invested` of its enterprises, and then its tariff rebate by population.
fn pay_pools<T: Real + Send + Sync>(w: &mut EconWorld<T>, lay: &Layout, invested: &[i128]) {
    let (inp, acc) = (&*w.inputs, &lay.accounts);
    let held: Vec<[i128; 2]> = (acc.dividend.iter().zip(&acc.rebate))
        .map(|(&pool, &rebate)| [w.ledger.money_wide(pool), w.ledger.money_wide(rebate)])
        .collect();
    let (paid, people, bt) = (&w.scratch.income_paid, &w.people.population, &w.balance_t);
    let shares = if inp.pops.dividend.is_empty() {
        &inp.pops.population
    } else {
        &inp.pops.dividend
    };
    let done = in_countries(&mut w.ledger, lay, held, |c, [pool, rebate], ledger| {
        let pops = &lay.country_pops[c];
        let of = |x: &'_ [f64]| -> Vec<f64> { pops.iter().map(|&k| x[k as usize]).collect() };
        let (shares, people) = (of(shares), of(people));
        let [mut dividends, mut rebates] = [Vec::new(), Vec::new()];
        if invested[c] > 0 {
            let before = pops.iter().map(|&k| paid[k as usize]);
            let weights = shares.iter().copied();
            invest_by_income(pool, invested[c], weights, before, &mut dividends);
        } else {
            split(pool, shares.iter().copied(), &mut dividends);
        }
        split(rebate, people.iter().copied(), &mut rebates);
        for (flow, payer, parts) in [
            (DIVIDEND, acc.dividend[c], &dividends),
            (REBATE, acc.rebate[c], &rebates),
        ] {
            for (&k, &part) in pops.iter().zip(parts) {
                ledger.settle(flow, payer, acc.pop[k as usize], part);
            }
        }
        let mut tangents = [Vec::new(), Vec::new()];
        if T::TANGENTS {
            let lift = |x: Vec<f64>| -> Vec<T> { x.into_iter().map(T::cst).collect() };
            let of = [
                (acc.dividend[c], pool, lift(shares)),
                (acc.rebate[c], rebate, lift(people)),
            ];
            for ((payer, total, weights), parts) in of.into_iter().zip(&mut tangents) {
                split_t(held_t(bt, payer, total), &weights, parts);
            }
        }
        ([dividends, rebates], tangents)
    });
    let sc = &mut w.scratch;
    for (c, (parts, tangents)) in done.into_iter().enumerate() {
        let pops = &lay.country_pops[c];
        for (&k, &part) in parts.iter().flat_map(|parts| pops.iter().zip(parts)) {
            let paid = &mut sc.income_paid[k as usize];
            *paid = (paid.checked_add(part))
                .unwrap_or_else(|| overflow("ledger overflow: income paid beyond i64".into()));
        }
        for (payer, parts) in [acc.dividend[c], acc.rebate[c]].into_iter().zip(tangents) {
            for (&k, part) in pops.iter().zip(parts) {
                post_t(&mut w.balance_t, payer, acc.pop[k as usize], part);
                sc.income_t[k as usize] += part.tangent();
            }
        }
    }
}

/// What the enterprises and the market of one province paid out, in minor units, beside their entries.
#[derive(Clone, Copy, Default)]
struct PaidOut {
    /// The tick's sales of its extractive goods, and the royalties due on them.
    royalties: [i128; 2],
    /// What the state takes of the payouts of its enterprises.
    state: i128,
    /// What the world dividend account receives.
    abroad: i128,
    /// What the pool lacks because enterprises invest it.
    invested: i128,
}

/// Provinces per task of [`in_blocks`].
const BLOCK: usize = 64;

/// Consecutive blocks of the `np` provinces, and the enterprises of one.
pub(super) fn blocks(np: usize) -> impl Iterator<Item = Range<usize>> + Clone {
    (0..np)
        .step_by(BLOCK)
        .map(move |lo| lo..(lo + BLOCK).min(np))
}

pub(super) fn enterprises_in(lay: &Layout, provinces: &Range<usize>) -> Range<usize> {
    lay.enterprises(provinces.start).start..lay.enterprises(provinces.end - 1).end
}

/// Runs `task` on the [`blocks`] of provinces in parallel, each with its part of `columns` and the ledger's accounts of
/// its enterprises, markets and pops. What a block settles with other accounts adds up in integers, so the ledger and the
/// journal are those of one block after another. The results are in block order.
pub(super) fn in_blocks<C: Send, R: Send>(
    ledger: &mut Ledger,
    lay: &Layout,
    columns: impl Iterator<Item = C>,
    task: impl Fn(Range<usize>, C, &mut ProvinceLedger) -> R + Sync,
) -> Vec<R> {
    let acc = &lay.accounts;
    let blocks: Vec<Range<usize>> = blocks(acc.market.len()).collect();
    let runs: Vec<_> = (blocks.iter())
        .map(|r| {
            [
                account_run(&acc.enterprise, enterprises_in(lay, r)),
                account_run(&acc.market, r.clone()),
                account_run(&acc.pop, lay.pops(r.start).start..lay.pops(r.end - 1).end),
            ]
        })
        .collect();
    let tasks: Vec<_> = (blocks.into_iter().zip(columns))
        .zip(ledger.province_slices(&runs))
        .collect();
    let (results, totals) = tasks
        .into_par_iter()
        .map(|((provinces, columns), mut slice)| {
            let result = task(provinces, columns, &mut slice);
            (result, slice.finish())
        })
        .unzip();
    ledger.put_province_slices(totals);
    results
}

/// Runs `task` on every country with its entry of `columns`, the countries of a block one after another and the blocks in
/// parallel, with the ledger's accounts of their enterprises and pops, which settle with others as in [`in_blocks`]. The ledger
/// and the journal are those of one country after another, and the results are in their order.
pub(super) fn in_countries<C: Send, R: Send>(
    ledger: &mut Ledger,
    lay: &Layout,
    columns: impl IntoIterator<Item = C>,
    task: impl Fn(usize, C, &mut ProvinceLedger) -> R + Sync,
) -> Vec<R> {
    let (acc, blocks) = (&lay.accounts, &lay.country_blocks);
    let runs: Vec<_> = (blocks.iter())
        .map(|(_, r)| {
            if r.is_empty() {
                return [0..0, 0..0, 0..0];
            }
            let pops = lay.pops(r.start).start..lay.pops(r.end - 1).end;
            [
                account_run(&acc.enterprise, enterprises_in(lay, r)),
                account_run(&acc.pop, pops),
                0..0,
            ]
        })
        .collect();
    let mut columns = columns.into_iter();
    let tasks: Vec<_> = (blocks.iter().zip(ledger.province_slices(&runs)))
        .map(|((countries, _), slice)| {
            let own: Vec<C> = columns.by_ref().take(countries.len()).collect();
            (countries.clone().zip(own), slice)
        })
        .collect();
    let (results, totals): (Vec<Vec<R>>, Vec<_>) = (tasks.into_par_iter())
        .map(|(countries, mut slice)| {
            let done = countries.map(|(c, own)| task(c, own, &mut slice)).collect();
            (done, slice.finish())
        })
        .unzip();
    ledger.put_province_slices(totals);
    results.into_iter().flatten().collect()
}

/// What province `i`'s stock beyond the usual one, P02 months of its orders, is worth at the month's prices.
fn beyond_usual<T: Real>(m: &Markets<T>, coverage: &[f64], i: usize) -> f64 {
    let extra = |(o, cover): (usize, &f64)| m.inventory[o].value() - cover * m.demand[o].value();
    (i * coverage.len()..)
        .zip(coverage)
        .map(|cell| (extra(cell), m.price[cell.0].value()))
        .filter(|&(stock, _)| stock > 0.0)
        .map(|(stock, price)| stock * price)
        .sum()
}

/// The payouts of [`distribute`]: every enterprise's into its country's pool, and abroad with foreign owners, and every
/// market's cash flow, [`in_blocks`]. Returns what each province paid, and the tangent postings in turn.
fn pay_out<T: Real + Send + Sync>(
    w: &mut EconWorld<T>,
    work: &[f64],
) -> (Vec<PaidOut>, Vec<Post<T>>) {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let (step, learning) = (w.payouts.as_ref()).map_or((0.0, false), |p| (p.step(), p.learning()));
    let (usual, kept) = match &mut w.payouts {
        Some(p) => (&mut p.usual[..], &mut p.kept[..]),
        None => (&mut [][..], &mut [][..]),
    };
    let slow = !usual.is_empty();
    let sizes = || blocks(inp.n_provinces()).map(|r| enterprises_in(lay, &r).len());
    let slow_sizes = || sizes().map(|n| if slow { n } else { 0 });
    // what each province's merchants owe for unsold goods, empty with `section.stock_credit` off
    let (worth, debts) = match &mut w.stock_credit {
        Some(x) => {
            assert!(
                !T::TANGENTS,
                "stock credit carries no tangents (lift rejects it)"
            );
            (&mut x.worth[..], &mut x.owed[..])
        }
        None => (&mut [][..], &mut [][..]),
    };
    let credit = !worth.is_empty();
    let on_credit = || blocks(inp.n_provinces()).map(|r| if credit { r.len() } else { 0 });
    let columns = (split_runs(&mut w.profit, sizes()).into_iter())
        .zip(split_runs(usual, slow_sizes()))
        .zip(split_runs(kept, slow_sizes()))
        .zip(
            split_runs(worth, on_credit())
                .into_iter()
                .zip(split_runs(debts, on_credit())),
        );
    let (bt, sales) = (&w.balance_t, &w.sales);
    let (fiscal, banks, cells, currencies) = (&w.fiscal, &w.banks, &w.state_cells, &w.currencies);
    let foreign = &inp.countries.foreign;
    let (markets, coverage) = (&w.markets, &w.trade.coverage[..]);
    let done = in_blocks(&mut w.ledger, lay, columns, |provinces, columns, ledger| {
        let (((profit, usual), kept), (worth, debts)) = columns;
        let from = provinces.start;
        let first = lay.enterprises(provinces.start).start;
        let mut out = Vec::with_capacity(provinces.len());
        let (mut posts, mut parts_t) = (Vec::new(), Vec::new());
        let mut post_t = |from, to, x| {
            if T::TANGENTS {
                posts.push(Post::Money(from, to, x));
            }
        };
        for i in provinces {
            let c = inp.country_of(i);
            let (pool, government) = (acc.dividend[c], acc.government[c]);
            let mut sums = PaidOut::default();
            // each good's foreign-owned share here, 0 without any ([`EconInputs::ent_foreign`])
            let owned: &[f64] = if foreign.is_empty() { &[] } else { &foreign[c] };
            for e in lay.enterprises(i) {
                let (ent, at) = (acc.enterprise[e], e - first);
                // a country without pops has no base and no budget
                if let Some(g) = fiscal
                    && !lay.country_pops[c].is_empty()
                    && g.extractive.contains(&usize::from(inp.enterprises.good[e]))
                {
                    // rent on the tick's sales (ADR 0870), a cost of the enterprise
                    let sales = i128::from(to_minor(sales[e].value()));
                    let due = g.fiscal[c].levy(ROYALTIES, sales);
                    ledger.settle(TAX, ent, government, narrow(due));
                    sums.royalties[0] += sales;
                    sums.royalties[1] += due;
                }
                let cash = narrow(ledger.money_wide(ent));
                let cash_t = held_t(bt, ent, i128::from(cash));
                profit[at] = cash_t;
                let mut paid = cash.max(0);
                if slow {
                    assert!(
                        !T::TANGENTS,
                        "slow payouts carry no tangents (lift rejects them)"
                    );
                    let owed = banks.as_ref().map_or(0, |b| b.repayable(c, e));
                    let wants = payout::pay(&mut usual[at], learning, to_numeraire(cash), step);
                    let left = paid - to_minor(wants).min(paid);
                    kept[at] = left.min(owed);
                    paid -= kept[at];
                }
                let paid_t = if cash > 0 { cash_t } else { T::cst(0.0) };
                if let Some(cells) = cells {
                    assert!(
                        !T::TANGENTS,
                        "state cells carry no tangents (lift rejects them)"
                    );
                    let part = cells.state_part(e, paid);
                    ledger.settle(DIVIDEND, ent, government, part);
                    sums.state += i128::from(part);
                    paid -= part;
                }
                let f = owned
                    .get(usize::from(inp.enterprises.good[e]))
                    .map_or(0.0, |&f| f);
                if let Some(&cost) = work.get(e) {
                    // the home owners' part of a payout, before what foreign owners get of the investment
                    let home = |x: i64| {
                        let state = cells.as_ref().map_or(0, |s| s.state_part(e, x));
                        split_two(x - state, [1.0 - f, f])[0]
                    };
                    let with = home(cash.max(0));
                    let with = with - to_minor(f * cost).min(with);
                    let without = home(cash.saturating_add(to_minor(cost)).max(0));
                    sums.invested += i128::from(without - with);
                }
                match acc.foreign {
                    Some(account) if paid > 0 && f > 0.0 => {
                        let [mut home, mut away] = split_two(paid, [1.0 - f, f]);
                        if let Some(&cost) = work.get(e) {
                            let more = to_minor(f * cost).min(home);
                            home -= more;
                            away += more;
                        }
                        ledger.settle(DIVIDEND, ent, pool, home);
                        let mut pay = |from, to, x| ledger.settle(FOREIGN_DIVIDEND, from, to, x);
                        let received = match currencies {
                            Some(cur) => cur.cross_by(ent, account, away, pay),
                            None => {
                                pay(ent, account, away);
                                away
                            }
                        };
                        sums.abroad += i128::from(received);
                        if T::TANGENTS {
                            split_t(paid_t, &[T::cst(1.0 - f), T::cst(f)], &mut parts_t);
                            post_t(ent, pool, parts_t[0]);
                            post_t(ent, account, parts_t[1]);
                        }
                    }
                    _ => {
                        ledger.settle(DIVIDEND, ent, pool, paid);
                        post_t(ent, pool, paid_t);
                    }
                }
            }
            let market = acc.market[i];
            let wide = ledger.money_wide(market);
            let cash = i64::try_from(wide).unwrap_or_else(|_| {
                overflow("ledger overflow: a market's cash beyond one payment".into())
            });
            if let (Some(worth), Some(owed)) = (worth.get_mut(i - from), debts.get_mut(i - from)) {
                let now = beyond_usual(markets, coverage, i);
                let debt = stock_credit::carry(worth, owed, now, -to_numeraire(cash));
                ledger.settle(DIVIDEND, market, pool, cash + to_minor(debt));
            } else {
                ledger.settle(DIVIDEND, market, pool, cash);
                post_t(market, pool, held_t(bt, market, wide));
            }
            out.push(sums);
        }
        (out, posts)
    });
    let (paid, posts): (Vec<_>, Vec<_>) = done.into_iter().unzip();
    (paid.concat(), posts.into_iter().flatten().collect())
}

/// What the work on each enterprise's pipelines costs this month: what is due of it (`Scratch::work_due`), as far as the enterprise's
/// stocks reach for it. System 234 does the same part of the work, and draws the goods. Empty with capital off.
pub(super) fn work_done<T: Real>(w: &mut EconWorld<T>) -> Vec<f64> {
    let mut work = std::mem::take(&mut w.scratch.work_due);
    let Some(capital) = &w.capital else {
        return work;
    };
    let (ng, ledger, acc) = (w.inputs.n_goods(), &w.ledger, &w.layout.accounts);
    (work.par_iter_mut().enumerate())
        .filter(|(_, cost)| **cost > 0.0)
        .for_each_init(
            || vec![0.0; ng],
            |need, (e, cost)| {
                capital.need(e, need);
                *cost *= crate::investment::fill(need, |g| ledger.goods(acc.enterprise[e], g));
            },
        );
    work
}

/// The enterprises whose investment the surplus of the base did not cover, with what their owners pay them for `work`, minor
/// units ([`crate::investment::Capital::external`], RFC 0650).
fn external_work<T: Real>(w: &EconWorld<T>, work: &[f64]) -> Vec<(usize, i64)> {
    let capital = w.capital.as_ref();
    let part = |e| capital.map_or(0.0, |c| c.external(e));
    (work.par_iter().enumerate())
        .map(|(e, &cost)| (e, to_minor(part(e) * cost)))
        .filter(|&(_, due)| due > 0)
        .collect()
}

/// Each country's owners pay its enterprises `external`, in their order, out of its pool, as far as that goes; added to `invested`.
fn pay_for_external<T: Real>(
    w: &mut EconWorld<T>,
    external: &[(usize, i64)],
    invested: &mut [i128],
) {
    if external.is_empty() {
        return;
    }
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let country = |e: usize| inp.country_of(inp.enterprises.province[e] as usize);
    let mut pools: Vec<i128> = (acc.dividend.iter())
        .map(|&a| w.ledger.money_wide(a).max(0))
        .collect();
    let parts: Vec<i64> = (external.iter())
        .map(|&(e, due)| {
            let pool = &mut pools[country(e)];
            let part = (*pool).min(i128::from(due));
            *pool -= part;
            invested[country(e)] += part;
            narrow(part)
        })
        .collect();
    let none = blocks(inp.n_provinces()).map(|_| ());
    in_blocks(&mut w.ledger, lay, none, |provinces, (), ledger| {
        let own = enterprises_in(lay, &provinces);
        let at = |e: usize| external.partition_point(|x| x.0 < e);
        let run = at(own.start)..at(own.end);
        for (&(e, _), &part) in external[run.clone()].iter().zip(&parts[run]) {
            ledger.settle(DIVIDEND, acc.dividend[country(e)], acc.enterprise[e], part);
        }
    });
}

/// The parts of a pool of `total` that a country's pops get when its enterprises keep `invested` of their profits: each its
/// part by `weights` of what the pool would be without the investment, less a part of the investment by its income of the
/// month, that part and what it was `paid` before. So every pop saves the same share of its income for the investment,
/// as the data state has it (RFC 0650). A part is negative where a pop saves more than the pool owes it.
fn invest_by_income(
    total: i128,
    invested: i128,
    weights: impl ExactSizeIterator<Item = f64> + Clone,
    paid: impl Iterator<Item = i64>,
    parts: &mut Vec<i64>,
) {
    split(total + invested, weights.clone(), parts);
    let income: Vec<f64> = (parts.iter().zip(paid))
        .map(|(&a, b)| (a as f64 + b as f64).max(0.0))
        .collect();
    if income.iter().sum::<f64>() <= invested as f64 {
        split(total, weights, parts);
        return;
    }
    let mut saved = Vec::new();
    split(invested, income.iter().copied(), &mut saved);
    for (part, s) in parts.iter_mut().zip(saved) {
        *part -= s;
    }
}

/// A tax of one payment, `x` minor units.
fn narrow(x: i128) -> i64 {
    i64::try_from(x)
        .unwrap_or_else(|_| overflow("ledger overflow: a tax beyond one payment".into()))
}

/// The balance of `a`, `minor` units in the ledger, with its tangents from `shadow`.
fn held_t<T: Real>(shadow: &Option<BalanceTangents<T>>, a: AccountId, minor: i128) -> T {
    BalanceTangents::held(shadow.as_ref(), a, to_numeraire_wide(minor))
}

/// Posts the tangents of a payment of `x` to `shadow`, if any.
fn post_t<T: Real>(shadow: &mut Option<BalanceTangents<T>>, from: AccountId, to: AccountId, x: T) {
    if let Some(m) = shadow {
        m.transfer(from, to, x);
    }
}

/// The tangents of [`split`] and [`largest_remainder`]: `total` in parts `total * w / sum`,
/// the rounding held; the last part takes everything without a positive sum, as in [`split`].
fn split_t<T: Real>(total: T, weights: &[T], out: &mut Vec<T>) {
    out.clear();
    let sum: T = weights.iter().copied().sum();
    let n = weights.len();
    out.extend(weights.iter().enumerate().map(|(j, &w)| {
        if sum.value() > 0.0 {
            total * w / sum
        } else if j + 1 == n {
            total
        } else {
            T::cst(0.0)
        }
    }));
}

/// P334, months of the half-life with which transfers fade, those of 2000 under `section.fading_transfers` and the observed path
/// after 2024: what is left of the current accounts of 32 areas after five and after ten years, 2000 to 2024 (RFC 0694).
pub const TRANSFER_HALF_LIFE: f64 = 60.0;

/// Country `c`'s transfer ratio rho_c, minus its current account over its GDP, at tick `tick`
/// under `mode` (ADRs 0100, 0315, S22): the 2000 ratio (`FixedShares`), the ratio of the tick's
/// year 2000 + tick / 12 (`ObservedPath`), which after the last year fades as rho_c(2024)
/// 2^-((tick - 299) / P334), or 0 (`Off`, or inputs without ratios).
pub fn transfer_share(inp: &EconInputs, mode: Transfers, c: usize, tick: u32) -> f64 {
    let countries = &inp.countries;
    match mode {
        Transfers::Off => 0.0,
        Transfers::FixedShares => countries.transfer.get(c).copied().unwrap_or(0.0),
        Transfers::ObservedPath => {
            if countries.transfer_path.is_empty() {
                return 0.0;
            }
            let path = &countries.transfer_path[c];
            let year = tick as usize / 12;
            if year < TRANSFER_YEARS {
                path[year]
            } else {
                let last = (TRANSFER_YEARS * 12 - 1) as f64;
                path[TRANSFER_YEARS - 1]
                    * libm::exp2(-(f64::from(tick) - last) / TRANSFER_HALF_LIFE)
            }
        }
    }
}

/// Fails if the step to tick `tick` reads a pack table keyed by calendar date (ADR 0241): a
/// default run reads dates at t0 only. The one such read is the observed transfer path, by
/// year, under S22 `ObservedPath` (a lab setting, [`transfer_share`]), and only in a world
/// whose transfers are on ([`transfer`] returns first otherwise).
pub fn check_calendar_blind(
    inp: &EconInputs,
    params: &EconParams,
    tick: u32,
) -> Result<(), ReplayError> {
    let observed = params.transfers == Transfers::ObservedPath
        && crate::world::transfers_on(inp, params)
        && !inp.countries.transfer_path.is_empty();
    check_table_read("transfer_path", observed, tick)
}

/// E4 transfers (ADR 0100 as amended by ADRs 0299, 0300, 0315 and 0318 to 0321): each country's D_c =
/// (rho_c - rho_bar) Y_c, Y_c its pops' income of the previous tick (`EconWorld::income`; the
/// tick's own where the world has none, at the first tick of a data-state start), or with capital on its pops'
/// income of this tick and what its enterprises keep of it for their investment, `work` (RFC 0629), and with a government
/// also what that took before the pops were paid, `state` (RFC 0639), and rho_bar =
/// sum_c rho_c Y_c / Y, Y = sum_c Y_c, so the transfers net to zero. With s_c = D_c / Y, each
/// paying country (s_c < 0) puts round_half_even(|s_c| Y) minor units into the world transfer
/// account, its pops in proportion to the income credited to them this tick; the account pays
/// their total out over the receiving countries in proportion to s_c, and each over its pops the
/// same way ([`split`]), so it ends at zero. Nothing without the account
/// (`world::transfers_on`).
fn transfer<T: Real + Send + Sync>(w: &mut EconWorld<T>, tick: u32, work: &[f64], state: &[i128]) {
    let Some(account) = w.layout.accounts.transfer else {
        return;
    };
    if w.params.transfers == Transfers::Off {
        return;
    }
    let fade = w.transfer_fade.unwrap_or(1.0);
    let fades = libm::exp2(-1.0 / TRANSFER_HALF_LIFE);
    w.transfer_fade = w.transfer_fade.map(|f| f * fades);
    let income_k: Vec<T> = if work.is_empty()
        && w.fiscal.is_none()
        && w.state_cells.is_none()
        && fixed_sum(&w.income.iter().map(|x| x.value()).collect::<Vec<_>>()) > 0.0
    {
        w.income.clone()
    } else {
        incomes_paid(w)
    };
    // the tangents of the weights by income paid: a pop's income where positive
    let weight_t: Vec<T> = if T::TANGENTS {
        (0..w.scratch.income_paid.len())
            .map(|k| {
                if w.scratch.income_paid[k] > 0 {
                    w.income_paid(k)
                } else {
                    T::cst(0.0)
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let mode = w.params.transfers;
    let bt = &mut w.balance_t;
    let rate = |c: usize| {
        w.currencies
            .as_ref()
            .map_or(1.0, |cur| cur.e[cur.of_country[c] as usize])
    };
    let kept: Vec<f64> = (state.par_iter().zip(&lay.country_provinces))
        .map(|(&x, own)| {
            let own = own.iter().flat_map(|&i| lay.enterprises(i as usize));
            own.filter_map(|e| work.get(e))
                .fold(to_numeraire_wide(x), |sum, x| sum + x)
        })
        .collect();
    // in the numeraire: the incomes are in each country's currency; the tangents beside the
    // values, which a sum's order does not change
    let national: Vec<f64> = lay
        .country_pops
        .par_iter()
        .enumerate()
        .map(|(c, pops)| {
            rate(c)
                * (kept[c]
                    + fixed_sum(
                        &pops
                            .iter()
                            .map(|&k| income_k[k as usize].value())
                            .collect::<Vec<_>>(),
                    ))
        })
        .collect();
    let world = fixed_sum(&national);
    let rho: Vec<f64> = (0..inp.n_countries())
        .map(|c| fade * transfer_share(inp, mode, c, tick))
        .collect();
    let weighted: Vec<f64> = rho.iter().zip(&national).map(|(r, y)| r * y).collect();
    let rho_bar = if world > 0.0 {
        fixed_sum(&weighted) / world
    } else {
        0.0
    };
    let share: Vec<f64> = (0..inp.n_countries())
        .map(|c| {
            if world > 0.0 {
                (rho[c] - rho_bar) * national[c] / world
            } else {
                0.0
            }
        })
        .collect();
    let (share_t, world_t): (Vec<T>, T) = if T::TANGENTS {
        let national_t: Vec<T> = lay
            .country_pops
            .iter()
            .enumerate()
            .map(|(c, pops)| {
                let sum: T = pops.iter().map(|&k| income_k[k as usize]).sum();
                (sum * T::cst(rate(c))).with_value(national[c])
            })
            .collect();
        let world_t = national_t.iter().copied().sum::<T>().with_value(world);
        let rho_bar_t = if world > 0.0 {
            let weighted: T = rho
                .iter()
                .zip(&national_t)
                .map(|(&r, &y)| T::cst(r) * y)
                .sum();
            (weighted / world_t).with_value(rho_bar)
        } else {
            T::cst(0.0)
        };
        let share_t = (0..inp.n_countries())
            .map(|c| {
                if world > 0.0 {
                    ((T::cst(rho[c]) - rho_bar_t) * national_t[c] / world_t).with_value(share[c])
                } else {
                    T::cst(0.0)
                }
            })
            .collect();
        (share_t, world_t)
    } else {
        (Vec::new(), T::cst(world))
    };
    let income = |k: u32| w.scratch.income_paid[k as usize].max(0) as f64;
    let income_t =
        |pops: &[u32]| -> Vec<T> { pops.iter().map(|&k| weight_t[k as usize]).collect() };
    let currencies = w.currencies.as_ref();
    let givers = (0..inp.n_countries()).filter(|&c| share[c] < 0.0);
    let gives: Vec<i64> = (0..inp.n_countries())
        .map(|c| to_minor((-share[c] * world).max(0.0)))
        .collect();
    let paid = in_countries(&mut w.ledger, lay, gives, |c, amount, ledger| {
        let pops = &lay.country_pops[c];
        if share[c] >= 0.0 || pops.is_empty() {
            return 0;
        }
        let mut parts = Vec::new();
        split(amount, pops.iter().map(|&k| income(k)), &mut parts);
        let e_c = rate(c);
        let mut paid: i128 = 0;
        for (&k, &part) in pops.iter().zip(&parts) {
            // the parts are numeraire; the pop pays its own currency
            let local = if e_c == 1.0 {
                part
            } else {
                (part as f64 / e_c).round_ties_even() as i64
            };
            let pop = acc.pop[k as usize];
            let settle = |from, to, x| ledger.settle(TRANSFER, from, to, x);
            paid += i128::from(entries_across(currencies, pop, account, local, settle));
        }
        paid
    });
    let paid: i128 = paid.into_iter().sum();
    let receivers: Vec<usize> = (0..inp.n_countries())
        .filter(|&c| share[c] > 0.0 && !lay.country_pops[c].is_empty())
        .collect();
    let mut parts = Vec::new();
    split(paid, receivers.iter().map(|&c| share[c]), &mut parts);
    let mut amounts = vec![0; inp.n_countries()];
    (receivers.iter().zip(&parts)).for_each(|(&c, &part)| amounts[c] = part);
    in_countries(&mut w.ledger, lay, &amounts, |c, &amount, ledger| {
        if amount == 0 {
            return;
        }
        let (pops, mut parts) = (&lay.country_pops[c], Vec::new());
        split(amount, pops.iter().map(|&k| income(k)), &mut parts);
        for (&k, &part) in pops.iter().zip(&parts) {
            let pop = acc.pop[k as usize];
            let settle = |from, to, x| ledger.settle(TRANSFER, from, to, x);
            entries_across(currencies, account, pop, part, settle);
        }
    });
    if T::TANGENTS {
        let (mut parts_t, mut paid_t) = (Vec::new(), T::cst(0.0));
        for (c, pops) in givers.map(|c| (c, &lay.country_pops[c])) {
            split_t(-share_t[c] * world_t, &income_t(pops), &mut parts_t);
            for (&k, &part) in pops.iter().zip(&parts_t) {
                post_t(bt, acc.pop[k as usize], account, part);
                paid_t += part;
            }
        }
        let weights: Vec<T> = receivers.iter().map(|&c| share_t[c]).collect();
        let mut amounts_t = Vec::new();
        split_t(paid_t, &weights, &mut amounts_t);
        for (&c, &amount) in receivers.iter().zip(&amounts_t) {
            let pops = &lay.country_pops[c];
            split_t(amount, &income_t(pops), &mut parts_t);
            for (&k, &part) in pops.iter().zip(&parts_t) {
                post_t(bt, account, acc.pop[k as usize], part);
            }
        }
    }
    if w.transfer_fade.is_some() {
        let lost: Vec<f64> = (share.iter()).map(|s| s * world * (1.0 - fades)).collect();
        crate::fx::follow_transfers(w, &lost);
    }
}

/// An enterprise's loss cap read in its country's unit, `u` its unit factor (ADR 0713);
/// `i64::MAX`, write-offs off, stays off.
pub(super) fn loss_cap(cap: i64, u: f64) -> i64 {
    if u == 1.0 || cap == i64::MAX {
        cap
    } else {
        (cap as f64 * u).round_ties_even() as i64
    }
}

/// The loss write-off of E4 (ADR 0112): per country, the excess of every enterprise's retained
/// loss over its cap (`Layout::ent_loss_cap`, times the country's unit factor) is written off against the country's pops in
/// proportion to their positive money, never taking a pop below zero. Where the pops hold less than the excess, what they hold is
/// written off, shared over the holders by their excess, and the rest stays with them. Both
/// sides are exact [`largest_remainder`] splits of one total per country, moved through the
/// country's profit pool account, which ends at zero. The total is an aggregate, kept `i128`
/// (ADR 0106); each part is bounded by its own weight, so it fits `i64`. A country whose banks
/// have books is left out: they bear the loss ([`banking::settle_banks`]).
pub fn write_off<T: Real>(w: &mut EconWorld<T>) {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let bt = &mut w.balance_t;
    let unit = w.currencies.as_ref().map(|c| c.unit.as_slice());
    let mut holders: Vec<Vec<(AccountId, i64, T)>> = vec![Vec::new(); inp.n_countries()];
    let banks = w.banks.as_ref();
    for i in 0..inp.n_provinces() {
        let c = inp.country_of(i);
        if banks.is_some_and(|b| b.books[c].is_some()) {
            continue;
        }
        let u = unit.map_or(1.0, |u| u[c]);
        for e in lay.enterprises(i) {
            let ent = acc.enterprise[e];
            let cash = w.ledger.money(ent);
            // a cap is not negative, so only a loss can pass it
            if cash >= 0 {
                continue;
            }
            let cap = loss_cap(lay.ent_loss_cap[e], u);
            let excess = (-cash).saturating_sub(cap);
            if excess > 0 {
                let excess_t = if T::TANGENTS {
                    T::cst(-to_numeraire(cap)) - held_t(bt, ent, i128::from(cash))
                } else {
                    T::cst(0.0)
                };
                holders[c].push((ent, excess, excess_t));
            }
        }
    }
    let (mut weights, mut parts, mut parts_t) = (Vec::new(), Vec::new(), Vec::new());
    let mut weights_t: Vec<T> = Vec::new();
    for (c, holders) in holders.iter().enumerate().filter(|(_, h)| !h.is_empty()) {
        let pool = acc.dividend[c];
        let pops = &lay.country_pops[c];
        weights.clear();
        weights.extend(
            pops.iter()
                .map(|&k| w.ledger.money(acc.pop[k as usize]).max(0)),
        );
        let held: i128 = weights.iter().map(|&m| i128::from(m)).sum();
        let excess: i128 = holders.iter().map(|&(_, x, _)| i128::from(x)).sum();
        let total = held.min(excess);
        if total == 0 {
            continue;
        }
        let total_t = if T::TANGENTS {
            weights_t.clear();
            weights_t.extend(pops.iter().zip(&weights).map(|(&k, &m)| {
                if m > 0 {
                    held_t(bt, acc.pop[k as usize], i128::from(m))
                } else {
                    T::cst(0.0)
                }
            }));
            if held <= excess {
                weights_t.iter().copied().sum()
            } else {
                holders.iter().map(|&(_, _, x)| x).sum()
            }
        } else {
            T::cst(0.0)
        };
        largest_remainder(total, &weights, &mut parts);
        if T::TANGENTS {
            split_t(total_t, &weights_t, &mut parts_t);
        }
        for (j, (&k, &part)) in pops.iter().zip(parts.iter()).enumerate() {
            pay(&mut w.ledger, WRITE_OFF, acc.pop[k as usize], pool, part);
            if T::TANGENTS {
                post_t(bt, acc.pop[k as usize], pool, parts_t[j]);
            }
        }
        weights.clear();
        weights.extend(holders.iter().map(|&(_, x, _)| x));
        largest_remainder(total, &weights, &mut parts);
        if T::TANGENTS {
            weights_t.clear();
            weights_t.extend(holders.iter().map(|&(_, _, x)| x));
            split_t(total_t, &weights_t, &mut parts_t);
        }
        for (j, (&(account, _, _), &part)) in holders.iter().zip(parts.iter()).enumerate() {
            pay(&mut w.ledger, WRITE_OFF, pool, account, part);
            if T::TANGENTS {
                post_t(bt, pool, account, parts_t[j]);
            }
        }
    }
}

/// Splits `total` minor units over nonnegative `weights` (summing to at least `total`) by the
/// largest remainder: each part is the floor of its exact share, and the units left over go
/// one each to the largest remainders, ties to the first. The parts add up to `total`, and
/// none exceeds the ceiling of its share, so none exceeds its weight.
pub(crate) fn largest_remainder(total: i128, weights: &[i64], out: &mut Vec<i64>) {
    let sum: i128 = weights.iter().map(|&x| i128::from(x)).sum();
    assert!(
        (0..=sum).contains(&total),
        "largest remainder: total within the weights"
    );
    let (total_u, sum_u) = (total.unsigned_abs(), sum.unsigned_abs());
    out.clear();
    let mut remainders: Vec<(u128, usize)> = Vec::with_capacity(weights.len());
    for (j, &x) in weights.iter().enumerate() {
        let (q, r) = mul_div(
            u64::try_from(x).expect("nonnegative weight"),
            total_u,
            sum_u,
        );
        out.push(i64::try_from(q).expect("part within its weight"));
        remainders.push((r, j));
    }
    let left = total - out.iter().map(|&p| i128::from(p)).sum::<i128>();
    let left = usize::try_from(left).expect("nonnegative");
    if (1..remainders.len()).contains(&left) {
        remainders.select_nth_unstable_by(left - 1, |a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    }
    for &(_, j) in remainders.iter().take(left) {
        out[j] += 1;
    }
}

/// x t / s as (floor, remainder), exactly, for t <= s: by binary long division over the bits of
/// x, the remainder kept below s, where x t exceeds `u128`.
pub(super) fn mul_div(x: u64, t: u128, s: u128) -> (u64, u128) {
    if let Some(xt) = u128::from(x).checked_mul(t) {
        // at most x, since t <= s; no units at all are shared out over a zero sum
        return if t == 0 {
            (0, 0)
        } else {
            ((xt / s) as u64, xt % s)
        };
    }
    let (mut q, mut r) = (0u64, 0u128);
    for bit in (0..64).rev() {
        // r < s throughout, so each step subtracts s at most once and never overflows
        q <<= 1;
        if r >= s - r {
            r -= s - r;
            q |= 1;
        } else {
            r += r;
        }
        if (x >> bit) & 1 == 1 {
            if r >= s - t {
                r -= s - t;
                q += 1;
            } else {
                r += t;
            }
        }
    }
    (q, r)
}
