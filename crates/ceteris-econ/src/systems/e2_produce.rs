//! E2 produce: capped output, one task per province, and the E3 package's sales payments.

use super::*;

/// E2: Leontief output from employment, traded input stocks and the same-tick chain of local
/// goods ([`local::chain`], per province). Output is sold to the province's market (the origin
/// market of a traded good) at its current price and becomes the market's supply Q; traded
/// inputs used are destroyed from stock; each local input is drawn from this tick's output at
/// the province market, paid at its price, and the rest of its use from the enterprise's
/// stock. Wages are paid to the pops of the province by effective employed labour.
pub fn produce<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    {
        let _span = timing::span("e2.cap", NONE);
        cap_output(w);
    }
    let (inp, lay) = (
        std::sync::Arc::clone(&w.inputs),
        std::sync::Arc::clone(&w.layout),
    );
    let (inp, lay) = (&*inp, &*lay);
    let acc = &lay.accounts;
    let edu_eff = w.params.edu_eff;
    let zero = T::cst(0.0);

    w.markets.supply.fill(zero);
    w.scratch.drawn.fill(zero);
    {
        let _span = timing::span("e2.local_chain", NONE);
        local::chain_all(w);
    }
    let _span = timing::span("e2.provinces", NONE);
    let np = inp.n_provinces();
    let hours: Vec<f64> = (0..np).map(|i| w.hours(i)).collect();
    let ranges: Vec<[std::ops::Range<usize>; 3]> = (0..np)
        .map(|i| {
            [
                account_run(&acc.pop, lay.pops(i)),
                account_run(&acc.enterprise, lay.enterprises(i)),
                account_run(&acc.market, i..i + 1),
            ]
        })
        .collect();
    // every province's tables are contiguous runs, so each task owns its own slices
    let on_sale = paid_on_sale(w);
    let sc = &mut w.scratch;
    let from_output = &sc.from_output;
    let produced = &sc.produced;
    let setup = timing::span("e2.setup", NONE);
    let mut tasks: Vec<ProduceTask<'_, T>> = {
        let ents = (0..np).map(|i| lay.enterprises(i));
        let pops = (0..np).map(|i| lay.pops(i));
        let mut ledgers = w.ledger.province_slices(&ranges).into_iter();
        let mut before =
            split_runs(&mut sc.input_before, ents.clone().map(|r| r.len() * ng)).into_iter();
        let mut used =
            split_runs(&mut sc.input_used, ents.clone().map(|r| r.len() * ng)).into_iter();
        let mut output = split_runs(&mut w.output, ents.clone().map(|r| r.len())).into_iter();
        let mut sales = split_runs(&mut w.sales, ents.clone().map(|r| r.len())).into_iter();
        let mut paid = split_runs(&mut sc.income_paid, pops.clone().map(|r| r.len())).into_iter();
        let mut drawn = split_runs(&mut sc.drawn, (0..np).map(|_| ng)).into_iter();
        let mut supply = split_runs(&mut w.markets.supply, (0..np).map(|_| ng)).into_iter();
        (0..np)
            .map(|i| ProduceTask {
                i,
                pops: lay.pops(i),
                ents: lay.enterprises(i),
                ledger: ledgers.next().expect("one ledger per province"),
                input_before: before.next().expect("one slice per province"),
                input_used: used.next().expect("one slice per province"),
                output: output.next().expect("one slice per province"),
                sales: sales.next().expect("one slice per province"),
                income_paid: paid.next().expect("one slice per province"),
                drawn: drawn.next().expect("one slice per province"),
                supply: supply.next().expect("one slice per province"),
                energy_drawn: Vec::new(),
                posts: Vec::new(),
            })
            .collect()
    };
    let (price, wage, employment, employed) =
        (&w.markets.price, &w.wage, &w.employment, &w.employed);
    let segments = w.segments.as_ref();
    let n_skills = segments.map_or(1, |s| s.n_skills());
    let goods_t = w.goods_t.as_ref();
    let energy = w.energy.as_ref().map(|p| p.goods);
    drop(setup);
    let run = timing::span("e2.run", NONE);
    tasks.par_iter_mut().for_each(|t| {
        let i = t.i;
        let market = acc.market[i];
        // each skill's pay goes to its own pops; without skill segments there is one group
        let effective: Vec<Vec<T>> = (0..n_skills)
            .map(|skill| {
                t.pops
                    .clone()
                    .map(|k| {
                        let edu = inp.pops.edu[k];
                        if segments.is_some_and(|s| s.skill_of(edu) != skill) {
                            zero
                        } else {
                            T::cst(edu_eff[usize::from(edu)]) * employed[k]
                        }
                    })
                    .collect()
            })
            .collect();
        // the market's local goods tangents as this province's postings move them
        let mut at_market: Vec<T> = if T::TANGENTS {
            (nt..ng)
                .map(|k| GoodsTangents::held(goods_t, market, k, 0.0))
                .collect()
        } else {
            Vec::new()
        };
        let mut parts = Vec::new();
        for e in t.ents.clone() {
            let (g, y) = (usize::from(inp.enterprises.good[e]), produced[e]);
            let (account, cell) = (acc.enterprise[e], i * ng + g);
            let (le, lk) = (e - t.ents.start, t.pops.start);
            for k in 0..nt {
                let a = lay.coef[e][k];
                let held = t.ledger.goods(account, k);
                let before = GoodsTangents::held(goods_t, account, k, held);
                let qty = (T::cst(a) * y).min(before);
                if a > 0.0 {
                    t.ledger.destroy(account, k, qty.value());
                    t.post(Post::Destroy(account, k, qty));
                }
                t.input_before[le * ng + k] = before;
                let used = held - t.ledger.goods(account, k);
                t.input_used[le * ng + k] = if a > 0.0 {
                    qty.with_value(used)
                } else {
                    T::cst(used)
                };
            }
            t.output[le] = y;
            if y.value() > 0.0 {
                t.ledger.create(account, g, y.value());
                t.ledger.ship(account, market, g, y.value());
                t.post(Post::Create(account, g, y));
                t.post(Post::Ship(account, market, g, y));
                if T::TANGENTS && g >= nt {
                    at_market[g - nt] += y.tangent();
                }
            }
            if g < on_sale {
                let sale = price[cell] * y;
                t.sales[le] = sale;
                pay_in(&mut t.ledger, SALE, market, account, to_minor(sale.value()));
                t.post(Post::Money(market, account, sale));
            }
            t.supply[g] += y;

            for (skill, effective) in effective.iter().enumerate() {
                let bill = match segments {
                    None => wage[i] * employment[e] * T::cst(hours[i]),
                    Some(s) => T::cst(s.pay(inp, e, skill, wage[i].value() * hours[i])),
                };
                split(
                    to_minor(bill.value()),
                    effective.iter().map(|x| x.value()),
                    &mut parts,
                );
                let effective_sum: T = if T::TANGENTS {
                    effective.iter().copied().sum()
                } else {
                    zero
                };
                for (j, (k, &part)) in t.pops.clone().zip(parts.iter()).enumerate() {
                    pay_in(&mut t.ledger, WAGE, account, acc.pop[k], part);
                    t.income_paid[k - lk] = (t.income_paid[k - lk].checked_add(part))
                        .unwrap_or_else(|| {
                            overflow("ledger overflow: income paid beyond i64".into())
                        });
                    if T::TANGENTS && effective_sum.value() > 0.0 {
                        let share = bill * effective[j] / effective_sum;
                        t.post(Post::Money(account, acc.pop[k], share));
                        t.post(Post::Income(k, share));
                    }
                }
            }
        }
        // local inputs: this tick's output at the market first, the stock second
        for e in t.ents.clone() {
            let account = acc.enterprise[e];
            let le = e - t.ents.start;
            for k in nt..ng {
                let (at, cell) = (e * ng + k, i * ng + k);
                let need = T::cst(lay.coef[e][k]) * produced[e];
                let stock = GoodsTangents::held(goods_t, account, k, t.ledger.goods(account, k));
                let mut there = T::cst(t.ledger.goods(market, k));
                if T::TANGENTS {
                    there += at_market[k - nt];
                }
                let take = from_output[at].min(there);
                if take.value() > 0.0 {
                    t.ledger.ship(market, account, k, take.value());
                    let value = price[cell] * take;
                    pay_in(
                        &mut t.ledger,
                        PURCHASE,
                        account,
                        market,
                        to_minor(value.value()),
                    );
                    t.drawn[k] += take;
                    if energy.is_some_and(|e| e.contains(&k)) {
                        t.energy_drawn.push((account, k, take.value()));
                    }
                    t.post(Post::Ship(market, account, k, take));
                    t.post(Post::Money(account, market, value));
                    if T::TANGENTS {
                        at_market[k - nt] = at_market[k - nt] - take.tangent();
                    }
                }
                // (need - take) clamped to [0, stock], the bound held at its primal outcome
                let rest = need - take;
                let rest = if rest.value() < 0.0 {
                    zero
                } else if rest.value() > stock.value() {
                    stock
                } else {
                    rest
                };
                let used = take + rest;
                if used.value() > 0.0 {
                    t.ledger.destroy(account, k, used.value());
                    t.post(Post::Destroy(account, k, used));
                }
                t.input_before[le * ng + k] = stock + take;
                t.input_used[le * ng + k] = used;
            }
        }
    });
    drop(run);
    let _put = timing::span("e2.put", NONE);
    let mut posts = Vec::new();
    let mut energy_drawn = Vec::new();
    let mut energy_drawn_ends = Vec::with_capacity(np);
    let done = tasks
        .into_iter()
        .map(|t| {
            posts.extend(t.posts);
            energy_drawn.extend(t.energy_drawn);
            energy_drawn_ends.push(energy_drawn.len() as u32);
            t.ledger.finish()
        })
        .collect();
    w.scratch.energy_drawn = energy_drawn;
    w.scratch.energy_drawn_ends = energy_drawn_ends;
    w.ledger.put_province_slices(done);
    for p in posts {
        p.apply(w);
    }
    let good = &w.inputs.enterprises.good;
    for ((c, &y), &g) in w.consigned.iter_mut().zip(&w.output).zip(good) {
        if usize::from(g) >= on_sale {
            *c += y;
        }
    }
}

/// The first good, in good order, whose enterprises are paid for what their market sells and not for what they make: every
/// good under the E3 package (RFC 0342), and with `section.output_target` on the local ones, which keep no stock (RFC 0649).
/// Local goods follow the traded ones; the number of goods where there are none.
fn paid_on_sale<T: Real>(w: &EconWorld<T>) -> usize {
    let goods = &w.inputs.goods;
    if w.trade.anchor.is_some_and(|a| a.e3) {
        0
    } else if w.forecasts.is_some() {
        goods.traded
    } else {
        goods.n()
    }
}

/// The goods paid on sale ([`paid_on_sale`]): after clearing, each market pays its producers p for the units it sold,
/// this tick's output first (pro rata), then the unpaid backlog (pro rata); unsold traded units
/// stay owed up to the market's stock, unsold local units perish.
pub fn pay_sales<T: Real>(w: &mut EconWorld<T>) {
    let on_sale = paid_on_sale(w);
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let ng = inp.n_goods();
    let m = &w.markets;
    let zero = T::cst(0.0);
    for i in 0..inp.n_provinces() {
        for g in on_sale..ng {
            let cell = i * ng + g;
            let ents: Vec<usize> = lay
                .enterprises(i)
                .filter(|&e| usize::from(inp.enterprises.good[e]) == g)
                .collect();
            if ents.is_empty() {
                continue;
            }
            let fresh: T = ents.iter().map(|&e| w.output[e]).sum();
            let back: T = ents.iter().map(|&e| w.consigned[e] - w.output[e]).sum();
            let sold = m.sales[cell];
            let f = sold.min(fresh);
            let b = (sold - f).min(back).max(zero);
            for &e in &ents {
                let prior = w.consigned[e] - w.output[e];
                let units = if fresh.value() > 0.0 {
                    w.output[e] / fresh * f
                } else {
                    zero
                } + if back.value() > 0.0 {
                    prior / back * b
                } else {
                    zero
                };
                w.consigned[e] = (w.consigned[e] - units).max(zero);
                let sale = m.price[cell] * units;
                w.sales[e] = sale;
                let (market, ent) = (acc.market[i], acc.enterprise[e]);
                pay(&mut w.ledger, SALE, market, ent, to_minor(sale.value()));
                if let Some(t) = w.balance_t.as_mut() {
                    t.transfer(market, ent, sale);
                }
            }
            let owed: T = ents.iter().map(|&e| w.consigned[e]).sum();
            let cap = if m.is_traded(cell) {
                m.inventory[cell]
            } else {
                zero
            };
            if owed.value() > cap.value() {
                let r = if owed.value() > 0.0 { cap / owed } else { zero };
                for &e in &ents {
                    w.consigned[e] = w.consigned[e] * r;
                }
            }
        }
    }
}

/// One province's slices of E2's tables and its accounts.
struct ProduceTask<'a, T: Real> {
    i: usize,
    pops: std::ops::Range<usize>,
    ents: std::ops::Range<usize>,
    ledger: ceteris_core::ledger::ProvinceLedger<'a>,
    input_before: &'a mut [T],
    input_used: &'a mut [T],
    output: &'a mut [T],
    sales: &'a mut [T],
    income_paid: &'a mut [i64],
    drawn: &'a mut [T],
    supply: &'a mut [T],
    /// Under system 233, each enterprise's units of a local energy good drawn here, as
    /// (account, good, units) in enterprise order.
    energy_drawn: Vec<(AccountId, usize, f64)>,
    /// The task's tangent postings in a gradient run, in order; empty in release.
    posts: Vec<Post<T>>,
}

impl<T: Real> ProduceTask<'_, T> {
    fn post(&mut self, p: Post<T>) {
        if T::TANGENTS {
            self.posts.push(p);
        }
    }
}

fn pay_in(
    ledger: &mut ceteris_core::ledger::ProvinceLedger<'_>,
    flow: Flow,
    from: AccountId,
    to: AccountId,
    amount: i64,
) {
    if amount != 0 {
        ledger.transfer(flow, from, to, amount);
    }
}

/// The account ids of `accounts[range]` as one run of the ledger's account space.
pub(super) fn account_run(
    accounts: &[AccountId],
    range: std::ops::Range<usize>,
) -> std::ops::Range<usize> {
    let ids = &accounts[range];
    let Some(first) = ids.first() else {
        return 0..0;
    };
    let start = first.0 as usize;
    assert!(
        ids.iter()
            .enumerate()
            .all(|(j, a)| a.0 as usize == start + j),
        "province accounts are not one run"
    );
    start..start + ids.len()
}

/// `slice` cut into consecutive pieces of the given lengths.
pub(super) fn split_runs<T>(
    mut slice: &mut [T],
    lens: impl Iterator<Item = usize>,
) -> Vec<&mut [T]> {
    lens.map(|n| {
        let (head, rest) = std::mem::take(&mut slice).split_at_mut(n);
        slice = rest;
        head
    })
    .collect()
}

/// E2's first step: each enterprise's output capped by capacity and its traded input stocks
/// ([`traded_output`]), into `Scratch::produced`, the start of the same-tick chain.
pub fn cap_output<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let world = &*w;
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let acc = &lay.accounts;
    let r = rho(w.seeds.param::<T>("econ.sigma_fl", w.params.sigma_fl));
    let (ledger, employment, goods_t) = (&w.ledger, &w.employment, w.goods_t.as_ref());
    let capped: Vec<T> = (0..inp.n_enterprises())
        .into_par_iter()
        .map(|e| {
            let ent = &inp.enterprises;
            let (s_l, (a, l0)) = (inp.ent_s_l(e), tech_at_work(world, e));
            let c = |x| T::cst(x);
            let va = value_added(c(a), c(ent.va0[e]), c(l0), c(s_l), r, employment[e]);
            let account = acc.enterprise[e];
            let held = |k| GoodsTangents::held(goods_t, account, k, ledger.goods(account, k));
            traded_output(world, e, va / c(lay.a_va[e]), held)
        })
        .collect();
    w.scratch.produced.copy_from_slice(&capped);
}
