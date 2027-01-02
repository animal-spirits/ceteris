//! T1 deliver and the trade glue: T2 source, T3 clear, T2b dispatch and their ledger legs.

use super::*;

/// T1: goods due this tick move from the transit accounts to their buyers: pops consume
/// them on arrival, enterprises add them to their input stocks.
pub fn deliver<T: Real + Send + Sync + 'static>(w: &mut EconWorld<T>) {
    w.post_export_prices();
    w.start_refresh();
    let lay = &*w.layout;
    let acc = &lay.accounts;
    let n_buyers = w.pipeline.n_buyers();
    let n_pops = acc.pop.len();
    w.scratch.due.copy_from_slice(w.pipeline.pop_due());
    let in_flight = w.pipeline.in_flight_all();
    let due = &w.scratch.due;
    let buyers = n_pops + acc.enterprise.len();
    let country = &w.inputs.provinces.country;
    // pops, enterprises, then the government buyer of each province (ADR 0910)
    let account = |b: usize| {
        if b < n_pops {
            acc.pop[b]
        } else if b < buyers {
            acc.enterprise[b - n_pops]
        } else {
            acc.government[usize::from(country[b - buyers])]
        }
    };
    // pops and governments consume what arrives; enterprises stock it
    let consumes = |b: usize| b < n_pops || b >= buyers;
    let n_traded = acc.transit.len();
    let goods_t = w.goods_t.as_ref();
    let zero = T::cst(0.0);
    // each traded good on its own ledger column, in parallel: its deliveries in buyer order,
    // then its largest, as one good after another; the tangent postings of each good are
    // applied after every good in good order (ADR 0479)
    {
        let _span = timing::span("deliver.take", NONE);
        w.ledger.take_columns(0..n_traded, &mut w.scratch.stock);
    }
    let posts: Vec<Vec<Post<T>>> = w
        .scratch
        .stock
        .par_iter_mut()
        .map(|stock| {
            let mut posts = Vec::new();
            let g = stock.good();
            let transit = acc.transit[g];
            let run = &due[g * n_buyers..(g + 1) * n_buyers];
            // the first largest delivery, as `largest` finds it
            let mut last: Option<(usize, f64)> = None;
            for (b, x) in run.iter().enumerate() {
                let x = x.value();
                if x > 0.0 && last.is_none_or(|(_, v)| x > v) {
                    last = Some((b, x));
                }
            }
            // the transit holding with its tangents as the deliveries draw it down
            let mut held = GoodsTangents::held(goods_t, transit, g, stock.goods(transit));
            let mut receive = |stock: &mut GoodColumn, b: usize, x: T| {
                stock.ship(transit, account(b), x.value());
                if consumes(b) {
                    stock.destroy(account(b), x.value());
                }
                if T::TANGENTS {
                    posts.push(Post::Ship(transit, account(b), g, x));
                    if consumes(b) {
                        posts.push(Post::Destroy(account(b), g, x));
                    }
                }
            };
            for (b, &x) in run.iter().enumerate() {
                if x.value() > 0.0 && last.is_some_and(|(l, _)| l != b) {
                    let x = x.min(held).with_value(x.value().min(stock.goods(transit)));
                    receive(stock, b, x);
                    held = (held - x).with_value(stock.goods(transit));
                }
            }
            // the largest delivery takes what the account holds beyond the goods still in flight
            if let Some((b, _)) = last {
                let x = (held - in_flight[g])
                    .max(zero)
                    .with_value((stock.goods(transit) - in_flight[g].value()).max(0.0));
                receive(stock, b, x);
            }
            posts
        })
        .collect();
    {
        let _span = timing::span("deliver.put", NONE);
        w.ledger.put_columns(&w.scratch.stock);
    }
    for p in posts.into_iter().flatten() {
        p.apply(w);
    }
}

/// T2: spreads each destination's spending on every traded good over the active origins at
/// posted prices (`ceteris_trade::source`) and places the orders at the origin markets.
pub fn source<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    source_inputs(w);
    source_kernel(w);
    source_commit(w);
}

/// The sourcing kernel of every traded good, one task per good.
pub(crate) fn source_kernel<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let basket = w.held_basket();
    let (lay, kernel, basket) = (&*w.layout, &*w.kernel, &*basket);
    let sc = &mut w.scratch;
    let weight_price = &w.weight_price;
    sc.sourced
        .par_iter_mut()
        .zip(&sc.columns)
        .enumerate()
        .for_each(|(g, (sourced, col))| {
            let sticky = (!weight_price.is_empty()).then_some(ceteris_trade::Sticky {
                weight_price: &col.weight_price[..],
                basket,
            });
            source_weighted(
                kernel,
                g,
                &col.price,
                sticky,
                &col.active,
                &lay.gamma[g],
                if col.spend_num.is_empty() {
                    &col.spend
                } else {
                    &col.spend_num
                },
                sourced,
            );
        });
}

/// Rate of each province's currency under the currency layer; empty without it, which leaves
/// the kernel's inputs as they are.
pub(crate) fn province_rates(
    cur: &Option<crate::currency::Currencies>,
    inp: &EconInputs,
) -> Vec<f64> {
    cur.as_ref().map_or_else(Vec::new, |c| {
        (0..inp.n_provinces())
            .map(|i| c.e[c.of_country[inp.country_of(i)] as usize])
            .collect()
    })
}

/// The per-good columns [`source`] reads: spending by class, posted prices, active origins and
/// the smoothed prices.
pub(crate) fn source_inputs<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let np = inp.n_provinces();
    let sc = &mut w.scratch;
    let (ent_spend, pop_spend, gov_spend) = (&sc.ent_spend, &sc.pop_spend, &sc.gov_spend);
    let (markets, weight_price) = (&w.markets, &w.weight_price);
    let rate = province_rates(&w.currencies, inp);
    let rate = &rate[..];
    sc.columns.par_iter_mut().enumerate().for_each(|(g, col)| {
        col.spend.clear();
        col.spend.extend((0..np).map(|d| {
            let mut s = [T::cst(0.0); 2];
            for e in lay.enterprises(d) {
                s[INTERMEDIATE] += ent_spend[e * ng + g];
            }
            for k in lay.pops(d) {
                s[HOUSEHOLD] += pop_spend[k * ng + g];
            }
            // the government buys with the household class, as its ADR 0099 share (ADR 0910)
            if let Some(&v) = gov_spend.get(d * ng + g) {
                s[HOUSEHOLD] += v;
            }
            s
        }));
        col.gather(&markets.price, &markets.active, g, ng);
        col.gather_weight(weight_price, g, ng);
        col.prices_to_numeraire(rate);
        col.spend_to_numeraire(rate);
    });
}

/// Writes the orders of the `sourced` columns into the markets' demand.
pub(crate) fn source_commit<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let np = w.inputs.n_provinces();
    let sc = &mut w.scratch;
    for (g, (sourced, col)) in sc.sourced.iter().zip(&sc.columns).enumerate() {
        for o in 0..np {
            let cell = o * ng + g;
            sc.class_spend[cell] = col.spend[o];
            w.markets.demand_int[cell] = sourced.orders[o][INTERMEDIATE];
            w.markets.demand_hh[cell] = sourced.orders[o][HOUSEHOLD];
        }
    }
}

/// T3: clears every active market. The origin markets of the storable goods first lose their
/// stock's spoilage, destroyed in the ledger, and place the merchants' storage orders
/// (`Markets::store`, ADR 0091). Origin markets of traded goods clear their orders
/// against output and merchant stock (S' = S + Q - sales), a shortfall shared between buyer
/// classes by `EconParams::rationing`; the fills are dispatched at T2b. Province markets of
/// local goods hand out what the same-tick chain left of their output (E2): enterprise input
/// orders (refilling stocks) and households share it by `EconParams::rationing`, pro rata
/// within each class; unsold output perishes. Buyers of local goods pay the posted price;
/// households consume what they receive, enterprises stock it.
pub fn clear<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let (ng, nt) = (w.inputs.n_goods(), w.inputs.goods.traded);
    let (inputs, layout) = (w.inputs.clone(), w.layout.clone());
    let (inp, lay) = (&*inputs, &*layout);
    let acc = &lay.accounts;
    w.markets.store(&w.trade, &mut w.scratch.spoiled);
    // only a stored good spoils
    let stores = (0..ng).any(|g| w.trade.stores(g));
    let spoiled = &w.scratch.spoiled[..if stores { w.scratch.spoiled.len() } else { 0 }];
    for (cell, &loss) in spoiled.iter().enumerate() {
        if loss.value() > 0.0 {
            let market = acc.market[cell / ng];
            w.ledger.destroy(market, cell % ng, loss.value());
            if let Some(s) = w.goods_t.as_mut() {
                s.destroy(market, cell % ng, loss);
            }
        }
    }
    let essential = w.essential_orders();
    w.markets
        .clear_first(w.params.rationing, &essential, &mut w.scratch.fill);
    w.markets.clear_local(&mut w.scratch.spoiled);
    w.note_essential_orders();
    w.leave_unserved();
    // blocks of provinces in parallel; within a province one local good after another, each buyer in turn. The tallies of
    // what is destroyed and the tangent postings run good by good, each in province order
    let sc = &mut w.scratch;
    let (m, rationing) = (&w.markets, w.params.rationing);
    let (spoiled, drawn) = (&sc.spoiled, &sc.drawn);
    let (pop_demand, ent_order, gov_spend) = (&sc.pop_demand, &sc.ent_order, &sc.gov_spend);
    let (needed, heads) = (w.essentials.as_deref(), &w.people.population);
    let goods_t = w.goods_t.as_ref();
    let zero = T::cst(0.0);
    let energy = w.energy.as_ref().map(|p| p.goods);
    let no_columns = std::iter::repeat(());
    let blocks = in_blocks(&mut w.ledger, lay, no_columns, |provinces, (), ledger| {
        let mut out = LocalClear::new(ng - nt, provinces.len());
        let mut buyers: Vec<(AccountId, T, bool)> = Vec::new();
        for (i, g) in provinces.flat_map(|i| (nt..ng).map(move |g| (i, g))) {
            let market = acc.market[i];
            let cell = i * ng + g;
            let (used, posts) = (&mut out.used[g - nt], &mut out.posts[g - nt]);
            if m.active[cell] {
                let keep = spoiled[cell];
                let price = m.price[cell];
                let rest = (m.supply[cell] - drawn[cell]).max(zero);
                // the market's holding with its tangents as this province's moves change it
                let mut held = GoodsTangents::held(goods_t, market, g, ledger.goods(market, g));
                buyers.clear();
                let (mut orders, mut households, mut essential) = (zero, zero, zero);
                for k in lay.pops(i) {
                    if let Some(needed) = needed {
                        essential += pop_demand[k * ng + g].min(T::cst(heads[k] * needed[cell]));
                    }
                    households += pop_demand[k * ng + g];
                    buyers.push((acc.pop[k], pop_demand[k * ng + g], true));
                }
                for e in lay.enterprises(i) {
                    orders += ent_order[e * ng + g];
                    buyers.push((acc.enterprise[e], ent_order[e * ng + g], false));
                }
                // the government's purchase, consumed as households consume (ADR 0910)
                let government = acc.government[inp.country_of(i)];
                if let Some(&v) = gov_spend.get(cell)
                    && v.value() > 0.0
                {
                    let units = super::e3_demand::government_units(v, price);
                    households += units;
                    buyers.push((government, units, true));
                }
                let [fill_orders, fill_households] =
                    rationing.fill_first(rest, orders, households, essential);
                for b in buyers.iter_mut() {
                    b.1 = b.1 * if b.2 { fill_households } else { fill_orders };
                }
                if let Some(last) = largest(buyers.iter().map(|b| b.1.value())) {
                    let n = buyers.len();
                    buyers.swap(last, n - 1);
                    for (j, &(buyer, allocation, consumes)) in buyers.iter().enumerate() {
                        let there = ledger.goods(market, g);
                        let q = if j + 1 == n {
                            // the largest buyer takes the market's balance beyond what stays
                            (held - keep)
                                .max(zero)
                                .with_value((there - keep.value()).max(0.0))
                        } else {
                            allocation
                                .min(held)
                                .with_value(allocation.value().min(there))
                        };
                        if q.value() > 0.0 {
                            // the units each buyer takes of an energy good, for system 233's destination basis
                            if energy.is_some_and(|e| e.contains(&g)) {
                                out.bought.push((buyer, g, q.value()));
                            }
                            if buyer == government {
                                // it holds no goods, and other blocks buy for it as well
                                ledger.use_up(market, g, q.value());
                            } else {
                                ledger.ship(market, buyer, g, q.value());
                                if consumes {
                                    ledger.use_up(buyer, g, q.value());
                                }
                            }
                            held = (held - q).with_value(ledger.goods(market, g));
                            if T::TANGENTS {
                                posts.push(Post::Ship(market, buyer, g, q));
                            }
                            if consumes {
                                used.push(q.value());
                                if T::TANGENTS {
                                    posts.push(Post::Destroy(buyer, g, q));
                                }
                            }
                        }
                        let value = price * q;
                        let amount = to_minor(value.value());
                        let flow = if buyer == government {
                            FINAL_DEMAND
                        } else {
                            PURCHASE
                        };
                        ledger.settle(flow, buyer, market, amount);
                        if T::TANGENTS && amount != 0 {
                            posts.push(Post::Money(buyer, market, value));
                        }
                    }
                }
                let rest = ledger.goods(market, g);
                if rest > 0.0 {
                    ledger.use_up(market, g, rest);
                    used.push(rest);
                    if T::TANGENTS {
                        posts.push(Post::Destroy(market, g, held.with_value(rest)));
                    }
                }
            }
            if g + 1 == ng {
                out.bought_ends.push(out.bought.len() as u32);
            }
        }
        out
    });
    for g in nt..ng {
        let used = blocks.iter().flat_map(|b| &b.used[g - nt]);
        w.ledger.tally_destroyed(g, used.copied());
    }
    sc.energy_bought.clear();
    sc.energy_bought_ends.clear();
    for b in &blocks {
        let before = sc.energy_bought.len() as u32;
        sc.energy_bought.extend_from_slice(&b.bought);
        let ends = b.bought_ends.iter().map(|end| before + end);
        sc.energy_bought_ends.extend(ends);
    }
    let mut posts: Vec<_> = blocks.into_iter().map(|b| b.posts).collect();
    for g in 0..ng - nt {
        for p in posts.iter_mut().flat_map(|p| std::mem::take(&mut p[g])) {
            p.apply(w);
        }
    }
}

/// Spending on traded goods per enterprise, per pop and per destination cell by class
/// (`Scratch::ent_spend`, `pop_spend`, `class_spend`).
#[derive(Clone, Copy)]
struct Spending<'a, T> {
    /// Goods per row of `class` and per block of `enterprise` and `pop`.
    goods: usize,
    /// `Scratch::ent_spend_t` and `pop_spend_t`, blocked good-major.
    enterprise: &'a [T],
    pop: &'a [T],
    /// `Scratch::gov_spend`, by destination cell; empty without government purchases.
    gov: &'a [T],
    /// The country of each province, whose government buys there.
    country: &'a [u16],
    class: &'a [[T; 2]],
}

/// Index of buyer `i`'s spending on good `g` in a blocked good-major array.
fn blocked(i: usize, g: usize, goods: usize) -> usize {
    (i / SPEND_BLOCK) * SPEND_BLOCK * goods + g * SPEND_BLOCK + i % SPEND_BLOCK
}

/// Regroups `rows` (`[buyer * goods + g]`) into `out` by blocks of `SPEND_BLOCK` buyers, good
/// major inside a block; each block is one task, reading its rows once.
fn transpose_spend<T: Real + Send + Sync>(rows: &[T], goods: usize, out: &mut [T]) {
    out.par_chunks_mut(SPEND_BLOCK * goods)
        .zip(rows.par_chunks(SPEND_BLOCK * goods))
        .for_each(|(block, rows)| {
            for (i, row) in rows.chunks_exact(goods).enumerate() {
                for (g, &x) in row.iter().enumerate() {
                    block[g * SPEND_BLOCK + i] = x;
                }
            }
        });
}

/// Buyers of good `g` in province `d` with positive spending, enterprises then pops, then the
/// government of its country (ADR 0910), buyer `n_pops + n_enterprises + d`.
fn buyers_of<T: Real>(
    lay: &Layout,
    spend: Spending<T>,
    d: usize,
    g: usize,
    out: &mut Vec<Buyer<T>>,
) {
    let acc = &lay.accounts;
    let n_pops = acc.pop.len();
    out.clear();
    for e in lay.enterprises(d) {
        let spend = spend.enterprise[blocked(e, g, spend.goods)];
        if spend.value() > 0.0 {
            out.push(Buyer {
                account: acc.enterprise[e],
                index: n_pops + e,
                class: INTERMEDIATE,
                spend,
            });
        }
    }
    for k in lay.pops(d) {
        let spend = spend.pop[blocked(k, g, spend.goods)];
        if spend.value() > 0.0 {
            out.push(Buyer {
                account: acc.pop[k],
                index: k,
                class: HOUSEHOLD,
                spend,
            });
        }
    }
    if let Some(&v) = spend.gov.get(d * spend.goods + g)
        && v.value() > 0.0
    {
        out.push(Buyer {
            account: acc.government[usize::from(spend.country[d])],
            index: n_pops + acc.enterprise.len() + d,
            class: HOUSEHOLD,
            spend: v,
        });
    }
}

/// Each buyer's share of good `g`'s dispatch `r` at its destination, in province and buyer
/// order: what it may take home now, what it gets in each pipeline slot, and its payment to
/// the destination market, a ledger entry (left out when zero, as `pay` leaves it).
fn buyer_orders<T: Real>(
    lay: &Layout,
    spend: Spending<T>,
    g: usize,
    r: &Sourced<T>,
    p: &mut Payments<T>,
    (detail, e): (bool, &[f64]),
) {
    let acc = &lay.accounts;
    p.orders.clear();
    p.order_ends.clear();
    p.entries.clear();
    p.posts.clear();
    p.buyer_amt.clear();
    let buyers = acc.pop.len() + acc.enterprise.len();
    if !detail {
        // the government buyers' slots too while any purchase stands (ADR 0910)
        let gov = if spend.gov.is_empty() {
            0
        } else {
            acc.market.len()
        };
        p.buyer_amt.resize(buyers + gov, 0);
    }
    for d in 0..acc.market.len() {
        let (cell, market) = (d * spend.goods + g, acc.market[d]);
        buyers_of(lay, spend, d, g, &mut p.buyers);
        for b in &p.buyers {
            let share = b.spend / spend.class[cell][b.class];
            let slots = std::array::from_fn(|s| r.arrive[s + 1][d][b.class] * share);
            p.orders.push(Order {
                account: b.account,
                buyer: b.index,
                household: b.class == HOUSEHOLD,
                home: r.arrive[0][d][b.class] * share,
                home_shipped: r.home[d][b.class] * share,
                slots,
            });
            let value = r.paid_by_class[d][b.class] * share / e.get(d).copied().unwrap_or(1.0);
            let amount = to_minor(value.value());
            if T::TANGENTS && amount != 0 {
                p.posts.push(Post::Money(b.account, market, value));
            }
            if detail {
                if amount != 0 {
                    p.entries.push(Entry {
                        flow: if b.index < buyers {
                            PURCHASE
                        } else {
                            FINAL_DEMAND
                        },
                        from: b.account,
                        to: market,
                        amount,
                    });
                }
            } else {
                p.buyer_amt[b.index] = amount;
            }
        }
        p.order_ends.push(p.orders.len() as u32);
    }
}

/// T2b: ships the filled orders of every traded good (`ceteris_trade::dispatch`). Home
/// purchases go straight from the market to their buyers (pops consume them), the shipped
/// units turned into delivered units by selection (ADR 0200: created or destroyed at the
/// buyer); shipments enter the transit account and each buyer's pipeline, due at t + slot, in
/// delivered units, so the transit account is brought to the pipeline: what the losses melt is
/// destroyed and what selection adds is created. Both are tallied per good for the selection
/// invariant (`Scratch::dispatch_made`). Each buyer pays its filled spending, origin price times
/// (1 + t) per shipped unit, to its destination market, rounded half to even per buyer and
/// good; the market passes it on: domestic legs to the origin market, international legs
/// through the gateways of both countries (rounded per leg, gateway splits cumulatively, so
/// each gateway nets to zero), the tariff to its country's rebate account. Unfilled spending
/// stays with the buyer. Records the country-pair flows.
pub fn dispatch<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    {
        let _span = timing::span("t2b.gather_all", NONE);
        dispatch_gather(w);
    }
    {
        let _span = timing::span("t2b.kernel_all", NONE);
        dispatch_kernel(w);
    }
    dispatch_finish(w);
}

/// The per-good columns of the dispatch kernel: posted prices and the fill ratios.
pub(crate) fn dispatch_gather<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let np = w.kernel.n_provinces();
    let sc = &mut w.scratch;
    transpose_spend(&sc.pop_spend, ng, &mut sc.pop_spend_t);
    transpose_spend(&sc.ent_spend, ng, &mut sc.ent_spend_t);
    let (fill, markets, weight_price) = (&sc.fill, &w.markets, &w.weight_price);
    let rate = province_rates(&w.currencies, &w.inputs);
    let rate = &rate[..];
    sc.columns.par_iter_mut().enumerate().for_each(|(g, col)| {
        col.gather(&markets.price, &markets.active, g, ng);
        col.gather_weight(weight_price, g, ng);
        col.prices_to_numeraire(rate);
        col.fill.clear();
        col.fill.extend((0..np).map(|o| fill[o * ng + g]));
    });
}

/// The dispatch kernel of every traded good, one task per good.
pub(crate) fn dispatch_kernel<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let basket = w.held_basket();
    let (lay, kernel, basket) = (&*w.layout, &*w.kernel, &*basket);
    let held = !w.weight_price.is_empty();
    let sc = &mut w.scratch;
    (sc.sourced.par_iter_mut())
        .zip(&sc.columns)
        .zip(sc.units_due.par_iter_mut())
        .enumerate()
        .for_each(|(g, ((r, col), due))| {
            let _span = timing::span("t2b.kernel", g as u32);
            dispatch_good(kernel, g, &col.price, &col.fill, r);
            *due = held.then(|| {
                let sticky = ceteris_trade::Sticky {
                    weight_price: &col.weight_price[..],
                    basket,
                };
                units_due(kernel, g, &col.price, sticky, &col.active, &lay.gamma[g], r)
            });
        });
}

pub(crate) fn dispatch_finish<T: Real + Send + Sync>(w: &mut EconWorld<T>) {
    let ng = w.inputs.n_goods();
    let inp = std::sync::Arc::clone(&w.inputs);
    let lay = std::sync::Arc::clone(&w.layout);
    let kernel = std::sync::Arc::clone(&w.kernel);
    let (inp, lay, kernel) = (&*inp, &*lay, &*kernel);
    let acc = &lay.accounts;
    let np = kernel.n_provinces();
    let detail = w.scratch.detail;
    let border_rates = w.currencies.as_ref().map(|c| Border::new(c, &inp.network));
    let border = border_rates.as_ref();
    let e_prov: &[f64] = border.map_or(&[], |b| &b.prov);
    let crossed = &crossing_legs(kernel, border)[..];
    let sc = &mut w.scratch;
    let (markets, net) = (&w.markets, &inp.network);
    let spending = Spending {
        goods: ng,
        enterprise: &sc.ent_spend_t,
        pop: &sc.pop_spend_t,
        gov: &sc.gov_spend,
        country: &inp.provinces.country,
        class: &sc.class_spend,
    };
    // each good's goods moves run in its own task, on its own ledger column: they read and
    // write only that good, in the same order as one good after another
    let nt = sc.payments.len();
    {
        let _span = timing::span("t2b.take", NONE);
        w.ledger.take_columns(0..nt, &mut sc.stock);
    }
    let (inventory, goods_t) = (&markets.inventory, w.goods_t.as_ref());
    let goods_span = timing::span("t2b.goods", NONE);
    let named = &mut sc.legs;
    let each_good = || {
        (
            &mut sc.sourced,
            &mut sc.columns,
            &mut sc.payments,
            sc.flows.current(),
            &mut sc.stock,
        )
            .into_par_iter()
            .enumerate()
            .for_each(|(g, (r, col, legs, flows, stock))| {
                let gi = g as u32;
                let _good = timing::span("t2b.good", gi);
                let r = &*r;
                let record = || {
                    let _span = timing::span("t2b.record", gi);
                    let (pc, gc) = (&net.province_country, &net.gateway_country);
                    flows.record(kernel, pc, gc, g, &col.price, r);
                };
                if detail {
                    // the buyers' entries come before the legs' in one list
                    rayon::join(record, || {
                        let _span = timing::span("t2b.legs", gi);
                        buyer_orders(lay, spending, g, r, legs, (detail, e_prov));
                        trade_legs(inp, acc, kernel, g, r, legs, (detail, border, crossed));
                    });
                } else {
                    // netted: the buyers' and the legs' amounts are separate vectors, so the legs
                    // run on their own `Payments` holding those vectors meanwhile
                    let mut apart = Payments {
                        edge_amt: std::mem::take(&mut legs.edge_amt),
                        at_gateway: std::mem::take(&mut legs.at_gateway),
                        from_gateway: std::mem::take(&mut legs.from_gateway),
                        parts: std::mem::take(&mut legs.parts),
                        ..Payments::default()
                    };
                    rayon::join(record, || {
                        rayon::join(
                            || {
                                let _span = timing::span("t2b.buyers", gi);
                                buyer_orders(lay, spending, g, r, legs, (detail, e_prov));
                            },
                            || {
                                let _span = timing::span("t2b.legs", gi);
                                trade_legs(
                                    inp,
                                    acc,
                                    kernel,
                                    g,
                                    r,
                                    &mut apart,
                                    (detail, border, crossed),
                                );
                            },
                        )
                    });
                    legs.edge_amt = apart.edge_amt;
                    legs.at_gateway = apart.at_gateway;
                    legs.from_gateway = apart.from_gateway;
                    legs.parts = apart.parts;
                    legs.posts.append(&mut apart.posts);
                }
                let _span = timing::span("t2b.moves", gi);
                goods_moves(acc, np, ng, inventory, goods_t, legs, stock);
            });
    };
    rayon::join(each_good, || {
        if !detail && nt > 0 {
            name_legs(inp, acc, kernel, border, named);
        }
    });
    drop(goods_span);
    // each good's sea zones are those of the legs its kernel was built on (ADR 0655)
    let on_bulk: Vec<bool> = (0..nt)
        .map(|g| {
            net.bulk
                .as_ref()
                .is_some_and(|b| b.classes[usize::from(w.trade.freight_class[g])])
        })
        .collect();
    let sourced = std::mem::take(&mut w.scratch.sourced);
    let columns = std::mem::take(&mut w.scratch.columns);
    let mut flows = std::mem::take(&mut w.scratch.flows);
    let mut payments = std::mem::take(&mut w.scratch.payments);
    // the record of the ships is read by no system, so it runs beside the postings
    rayon::join(
        || {
            if let Some(paths) = &net.sea_paths {
                let _span = timing::span("t2b.sea", NONE);
                let price: Vec<&[T]> = columns.iter().map(|c| &c.price[..]).collect();
                flows.record_sea(kernel, paths, &on_bulk, &inp.weight, &price, &sourced);
            }
        },
        || post_dispatch(w, lay, &sourced, &mut payments),
    );
    w.scratch.columns = columns;
    w.scratch.flows = flows;
    // the shadows after the ledger, every good's postings in good order
    for p in payments.iter_mut().flat_map(|p| p.posts.drain(..)) {
        p.apply(w);
    }
    let _transit = timing::span("t2b.transit", NONE);
    // each transit account is brought to the goods now in flight: the losses melt what it
    // holds beyond them, selection adds what they hold beyond it
    let in_flight = w.pipeline.in_flight_cached();
    for (g, &transit) in acc.transit.iter().enumerate() {
        let held = GoodsTangents::held(w.goods_t.as_ref(), transit, g, w.ledger.goods(transit, g));
        let change = in_flight[g] - held;
        adjust_stock(&mut w.ledger, transit, g, change.value());
        if let Some(s) = w.goods_t.as_mut() {
            s.create(transit, g, change);
        }
        w.scratch.dispatch_made[g] += change;
    }
    w.scratch.sourced = sourced;
    w.scratch.payments = payments;
}

/// Writes back each good's moves and posts the money of the dispatch `sourced`: every good's buyers' payments, then its legs.
fn post_dispatch<T: Real + Send + Sync>(
    w: &mut EconWorld<T>,
    lay: &Layout,
    sourced: &[Sourced<T>],
    payments: &mut [Payments<T>],
) {
    let (np, ng, detail) = (w.inputs.n_provinces(), w.inputs.n_goods(), w.scratch.detail);
    let moves_span = timing::span("t2b.apply", NONE);
    {
        let _span = timing::span("t2b.put", NONE);
        w.ledger.put_columns(&w.scratch.stock);
    }
    for (g, (r, legs)) in sourced.iter().zip(&*payments).enumerate() {
        for d in 0..np {
            w.scratch.dispatched[d * ng + g] = r.shipped[d];
        }
        w.scratch.dispatch_made[g] = legs.made;
        let due = r.selected - r.lost;
        // buyers whose shares lag are due what those sellers shipped, counted anew (ADR 1294)
        w.scratch.dispatch_due[g] = w.scratch.units_due[g].map_or(due, |units| {
            due.with_value(units - r.shipped.iter().map(|x| x.value()).sum::<f64>())
        });
        w.scratch.dispatch_scale[g] = r.shipped.iter().copied().sum::<T>()
            + r.arrive.iter().flatten().map(|a| a[0] + a[1]).sum::<T>();
    }
    let pushes: Vec<&[Push<T>]> = payments.iter().map(|p| &p.pushes[..]).collect();
    w.pipeline.push_all(&pushes);
    drop(moves_span);
    // every good's buyers' payments, then its legs; nothing above reads money
    {
        let _span = timing::span("t2b.post", NONE);
        if detail {
            let mut blocks: Vec<&mut Vec<Entry>> =
                payments.iter_mut().map(|p| &mut p.entries).collect();
            w.ledger.post_blocks(&mut blocks, &mut w.scratch.post);
        } else {
            let sc = &mut w.scratch;
            net_legs(
                lay,
                &w.inputs.provinces.country,
                payments,
                &mut sc.buyer_tot,
                &mut sc.edge_tot,
                &mut sc.netted,
                &sc.legs,
            );
            let mut blocks: Vec<&mut Vec<Entry>> = sc.netted.iter_mut().collect();
            w.ledger.post_blocks(&mut blocks, &mut sc.post);
        }
    }
}

/// Chunk of buyers or legs summed over goods in one task by [`net_legs`].
const NET_CHUNK: usize = 1 << 12;

/// `out[j] = sum over goods of column(good)[lo + j]` for the chunk starting at `lo`; the sum of
/// a leg's rounded amounts is asserted to fit `i64`.
fn sum_columns(out: &mut [i64], lo: usize, columns: &[&[i64]]) {
    out.fill(0);
    for col in columns {
        // the sign bit of `over` is set once a sum has left the range
        let mut over = 0;
        for (t, &x) in out.iter_mut().zip(&col[lo..]) {
            let sum = t.wrapping_add(x);
            over |= (*t ^ sum) & (x ^ sum);
            *t = sum;
        }
        assert!(over >= 0, "netted leg overflows i64");
    }
}

/// Provinces, and network legs, whose entries one task of [`net_legs`] writes.
const NET_PROVINCES: usize = 256;
const NET_LEGS: usize = 1 << 14;

/// Netted T2b journal (RFC 0316): the goods' rounded payments summed per buyer and per network
/// leg, as one entry each with a non-zero total, purchases in buyer order (province by province,
/// enterprises then pops) and then trade and tariff legs in the network's leg order, in the blocks
/// of `out` one after another. Sums of rounded amounts, so every balance equals the per-leg
/// posting's.
fn net_legs<T: Real + Sync>(
    lay: &Layout,
    country: &[u16],
    payments: &[Payments<T>],
    buyer_tot: &mut Vec<i64>,
    edge_tot: &mut Vec<i64>,
    out: &mut Vec<Vec<Entry>>,
    legs: &[crate::world::NetworkLeg],
) {
    out.iter_mut().for_each(Vec::clear);
    if payments.is_empty() {
        return;
    }
    let acc = &lay.accounts;
    let n_pops = acc.pop.len();
    let buyers: Vec<&[i64]> = payments.iter().map(|p| &p.buyer_amt[..]).collect();
    let edges: Vec<&[i64]> = payments.iter().map(|p| &p.edge_amt[..]).collect();
    assert!(
        edges.iter().all(|e| e.len() == legs.len()),
        "goods differ in network legs"
    );
    buyer_tot.resize(buyers[0].len(), 0);
    edge_tot.resize(legs.len(), 0);
    for (total, goods) in [(&mut *buyer_tot, &buyers), (&mut *edge_tot, &edges)] {
        (total.par_chunks_mut(NET_CHUNK).enumerate())
            .for_each(|(k, t)| sum_columns(t, k * NET_CHUNK, goods));
    }
    let (buyer_tot, edge_tot) = (&*buyer_tot, &*edge_tot);
    let of_province = |d: usize, out: &mut Vec<Entry>| {
        let market = acc.market[d];
        let ents = lay.enterprises(d).map(|e| (acc.enterprise[e], n_pops + e));
        let pops = lay.pops(d).map(|k| (acc.pop[k], k));
        for (account, i) in ents.chain(pops) {
            if buyer_tot[i] != 0 {
                out.push(Entry {
                    flow: PURCHASE,
                    from: account,
                    to: market,
                    amount: buyer_tot[i],
                });
            }
        }
        // the government's purchase in this province (ADR 0910)
        let i = n_pops + acc.enterprise.len() + d;
        if let Some(&amount) = buyer_tot.get(i)
            && amount != 0
        {
            out.push(Entry {
                flow: FINAL_DEMAND,
                from: acc.government[usize::from(country[d])],
                to: market,
                amount,
            });
        }
    };
    let n_buyers = country.len().div_ceil(NET_PROVINCES);
    let n = n_buyers + edge_tot.len().div_ceil(NET_LEGS);
    if out.len() < n {
        out.resize_with(n, Vec::new);
    }
    out[..n].par_iter_mut().enumerate().for_each(|(k, out)| {
        if k < n_buyers {
            let lo = k * NET_PROVINCES;
            (lo..country.len().min(lo + NET_PROVINCES)).for_each(|d| of_province(d, out));
            return;
        }
        let lo = (k - n_buyers) * NET_LEGS;
        let hi = edge_tot.len().min(lo + NET_LEGS);
        for (&(flow, from, to), &amount) in legs[lo..hi].iter().zip(&edge_tot[lo..hi]) {
            if amount != 0 {
                out.push(Entry {
                    flow,
                    from,
                    to,
                    amount,
                });
            }
        }
    });
}

/// T2b's goods moves of one traded good on its ledger column, buyer by buyer in destination
/// order: home purchases now (households consume what they hold), shipments queued for the
/// pipeline in `legs.pushes`, then what leaves each origin market beyond its home sales and
/// its carried stock into transit. Sets `legs.made`, the goods selection created.
#[allow(clippy::too_many_arguments)]
fn goods_moves<T: Real>(
    acc: &Accounts,
    np: usize,
    ng: usize,
    inventory: &[T],
    goods_t: Option<&GoodsTangents<T>>,
    legs: &mut Payments<T>,
    stock: &mut GoodColumn,
) {
    let g = stock.good();
    let transit = acc.transit[g];
    let zero = T::cst(0.0);
    let mut made = zero;
    let mut first = 0;
    legs.pushes.clear();
    for d in 0..np {
        let market = acc.market[d];
        // the market's holding with its tangents as this province's moves change it
        let mut held = GoodsTangents::held(goods_t, market, g, stock.goods(market));
        // buyers at d: home purchases now, shipments into the pipeline
        let end = legs.order_ends[d] as usize;
        for o in &legs.orders[first..end] {
            let shipped = o
                .home_shipped
                .min(held)
                .with_value(o.home_shipped.value().min(stock.goods(market)));
            if shipped.value() > 0.0 {
                stock.ship(market, o.account, shipped.value());
                held = (held - shipped).with_value(stock.goods(market));
                let home = if shipped.value() == o.home_shipped.value() {
                    o.home
                } else {
                    o.home * (shipped / o.home_shipped)
                };
                let change = home - shipped;
                if change.value() >= 0.0 {
                    stock.create(o.account, change.value());
                } else {
                    stock.destroy(o.account, -change.value());
                }
                made += change;
                if T::TANGENTS {
                    legs.posts.push(Post::Ship(market, o.account, g, shipped));
                    legs.posts.push(Post::Create(o.account, g, change));
                }
                if o.household {
                    // pops hold nothing between purchases, so they consume what they hold:
                    // `home` itself can differ from it by the rounding of the adjustment
                    let there = stock.goods(o.account);
                    stock.destroy(o.account, there);
                    if T::TANGENTS {
                        let before = GoodsTangents::held(goods_t, o.account, g, 0.0);
                        let all = (before + shipped + change).with_value(there);
                        legs.posts.push(Post::Destroy(o.account, g, all));
                    }
                }
            }
            for (slot, &units) in o.slots.iter().enumerate() {
                if units.value() > 0.0 {
                    legs.pushes.push((slot as u8 + 1, o.buyer as u32, units));
                }
            }
        }
        first = end;
        // what leaves the origin market beyond its home sales and its carried stock
        let carried = inventory[d * ng + g];
        let x = (held - carried)
            .max(zero)
            .with_value((stock.goods(market) - carried.value()).max(0.0));
        if x.value() > 0.0 {
            stock.ship(market, transit, x.value());
            if T::TANGENTS {
                legs.posts.push(Post::Ship(market, transit, g, x));
            }
        }
    }
    legs.made = made;
}

/// The exchange rates of the dispatch under the currency layer (RFC 0366): the kernel works in
/// the numeraire, so each leg's value is divided by the rate of the currency it is paid in.
struct Border<'a> {
    cur: &'a crate::currency::Currencies,
    /// Rate of each province's currency.
    prov: Vec<f64>,
    /// Currency of each gateway.
    gate_cur: Vec<u32>,
}

impl<'a> Border<'a> {
    fn new(cur: &'a crate::currency::Currencies, net: &ceteris_trade::Network) -> Self {
        let cur_of = |c: u16| cur.of_country[usize::from(c)];
        let gate_cur: Vec<u32> = net.gateway_country.iter().map(|&c| cur_of(c)).collect();
        Self {
            cur,
            prov: net
                .province_country
                .iter()
                .map(|&c| cur.e[cur_of(c) as usize])
                .collect(),
            gate_cur,
        }
    }
}

/// Where the money legs of a good's dispatch go ([`trade_legs`]).
struct Paid<'a, T> {
    posts: &'a mut Vec<Post<T>>,
    entries: &'a mut Vec<Entry>,
    /// The amounts still to be written, in the order of [`name_legs`]; none in detail mode.
    edge_amt: std::slice::IterMut<'a, i64>,
    detail: bool,
}

impl<'a, T: Real> Paid<'a, T> {
    /// The places of the next `n` amounts.
    fn next(&mut self, n: usize) -> &'a mut [i64] {
        let (own, others) = std::mem::take(&mut self.edge_amt)
            .into_slice()
            .split_at_mut(n);
        self.edge_amt = others.iter_mut();
        own
    }

    /// A leg's amount in minor units, its tangents (the rounding held) posted beside it.
    fn leg(&mut self, flow: Flow, from: AccountId, to: AccountId, amount: i64, value: T) {
        if T::TANGENTS {
            self.posts.push(Post::Money(from, to, value));
        }
        if self.detail {
            if amount != 0 {
                self.entries.push(Entry {
                    flow,
                    from,
                    to,
                    amount,
                });
            }
        } else {
            *self.edge_amt.next().expect("a leg beyond those named") = amount;
        }
    }
}

/// Destination gateways whose crossings one task of [`trade_legs`] pays.
const CROSSED: usize = 64;

/// What the crossings of a good's dispatch `r` pay: each destination gateway splits what it took in, `at` (with tangents
/// `at_t`), over the gateways that shipped to it.
struct Crossed<'a, T: Real> {
    acc: &'a Accounts,
    kernel: &'a Kernel,
    r: &'a Sourced<T>,
    border: Option<&'a Border<'a>>,
    at: &'a [i64],
    at_t: &'a [T],
}

impl<T: Real> Crossed<'_, T> {
    /// The legs into gateways `into`, each passed to `leg`; what each origin gateway gets is added to `from`, and in a
    /// gradient run its tangents to `from_t`.
    fn pay(
        &self,
        into: std::ops::Range<usize>,
        parts: &mut Vec<i64>,
        (from, from_t): (&mut [i64], &mut [T]),
        mut leg: impl FnMut(Flow, AccountId, AccountId, i64, T),
    ) {
        let (acc, r) = (self.acc, self.r);
        for b in into {
            let legs = self.kernel.crossings_by_target().column(b);
            let weights = legs
                .iter()
                .map(|&(_, j)| r.crossing_value[j as usize].value());
            split(self.at[b], weights, parts);
            let sum: T = if T::TANGENTS {
                legs.iter()
                    .map(|&(_, j)| r.crossing_value[j as usize])
                    .sum()
            } else {
                T::cst(0.0)
            };
            for (&(a, j), &part) in legs.iter().zip(parts.iter()) {
                let a = a as usize;
                let part_t = part_of(
                    self.at_t.get(b).copied().unwrap_or_default(),
                    r.crossing_value[j as usize],
                    sum,
                );
                match self.border {
                    Some(bd) if bd.gate_cur[b] != bd.gate_cur[a] => {
                        // the destination gateway pays its financier, the origin's pays the origin
                        // gateway the converted amount
                        let (paid, got_in) = (bd.gate_cur[b], bd.gate_cur[a]);
                        let got = bd.cur.convert(paid, got_in, part);
                        let got_t = part_t * (bd.cur.e[paid as usize] / bd.cur.e[got_in as usize]);
                        let financier = |c: u32| bd.cur.financier[c as usize];
                        leg(TRADE, acc.gateway[b], financier(paid), part, part_t);
                        leg(TRADE, financier(got_in), acc.gateway[a], got, got_t);
                        from[a] += got;
                        if T::TANGENTS {
                            from_t[a] += got_t;
                        }
                    }
                    _ => {
                        leg(TRADE, acc.gateway[b], acc.gateway[a], part, part_t);
                        from[a] += part;
                        if T::TANGENTS {
                            from_t[a] += part_t;
                        }
                    }
                }
            }
        }
    }
}

/// The tangents of a part of `total` split by weight, `w` of `sum`; 0 outside a gradient run.
fn part_of<T: Real>(total: T, w: T, sum: T) -> T {
    if T::TANGENTS && sum.value() > 0.0 {
        total * w / sum
    } else {
        T::cst(0.0)
    }
}

/// How many legs the crossings into each block of [`CROSSED`] gateways have, the same for every good.
fn crossing_legs(kernel: &Kernel, border: Option<&Border>) -> Vec<usize> {
    let blocks: Vec<_> = (0..kernel.n_gateways()).step_by(CROSSED).collect();
    let legs = |b: usize| {
        let from = kernel.crossings_by_target().column(b);
        let through_financiers = |bd: &Border| {
            let abroad = |&&(a, _): &&(u32, u32)| bd.gate_cur[a as usize] != bd.gate_cur[b];
            from.iter().filter(abroad).count()
        };
        from.len() + border.map_or(0, through_financiers)
    };
    (blocks.into_par_iter())
        .map(|lo| (lo..kernel.n_gateways().min(lo + CROSSED)).map(legs).sum())
        .collect()
}

/// The legs of the amounts that [`trade_legs`] nets, in their order. The network fixes it, so it is the same for every good.
fn name_legs(
    inp: &EconInputs,
    acc: &Accounts,
    kernel: &Kernel,
    border: Option<&Border>,
    legs: &mut Vec<crate::world::NetworkLeg>,
) {
    legs.clear();
    let gk = kernel.good(0);
    for (o, &market) in acc.market.iter().enumerate() {
        let from = |e: &ceteris_trade::kernel::Entry| acc.market[e.col as usize];
        legs.extend((gk.domestic.row(o).iter()).map(|e| (TRADE, from(e), market)));
    }
    for (d, &market) in acc.market.iter().enumerate() {
        let to = |e: &ceteris_trade::kernel::Entry| acc.gateway[e.col as usize];
        legs.extend((gk.access.row(d).iter()).map(|e| (TRADE, market, to(e))));
    }
    for (b, &to) in acc.gateway.iter().enumerate() {
        for &(a, _) in kernel.crossings_by_target().column(b) {
            let from = acc.gateway[a as usize];
            match border {
                Some(bd) if bd.gate_cur[b] != bd.gate_cur[a as usize] => {
                    let financier = |g: usize| bd.cur.financier[bd.gate_cur[g] as usize];
                    legs.push((TRADE, to, financier(b)));
                    legs.push((TRADE, financier(a as usize), from));
                }
                _ => legs.push((TRADE, to, from)),
            }
        }
    }
    let taxed = !inp.wedges.export_tax.is_empty();
    for (a, &gateway) in acc.gateway.iter().enumerate() {
        let rebate = acc.rebate[usize::from(inp.network.gateway_country[a])];
        if taxed {
            legs.push((EXPORT_TAX, rebate, gateway));
        }
        let origins = kernel.access_by_gateway().column(a).iter();
        legs.extend(origins.map(|&(o, _)| (TRADE, gateway, acc.market[o as usize])));
        if taxed {
            legs.push((EXPORT_TAX, gateway, rebate));
        }
    }
    let tariff = |(d, &market)| (TARIFF, market, acc.rebate[inp.country_of(d)]);
    legs.extend(acc.market.iter().enumerate().map(tariff));
}

/// The money legs of good `g`'s dispatch `r` in minor units, rounded half to even per leg,
/// as ledger entries in payment order, after the buyers' ([`buyer_orders`]): destinations
/// pay origins and their gateways, each gateway splits what it takes in over the legs that
/// fed it ([`split`]), so it pays out exactly that, and destinations pay tariffs to their
/// country's rebate account. In detail mode zero amounts are left out, as `pay` leaves them;
/// otherwise every leg's amount goes to `edge_amt` in the order of [`name_legs`].
#[allow(clippy::too_many_arguments)]
fn trade_legs<T: Real + Sync>(
    inp: &EconInputs,
    acc: &Accounts,
    kernel: &Kernel,
    g: usize,
    r: &Sourced<T>,
    p: &mut Payments<T>,
    (detail, border, crossed): (bool, Option<&Border>, &[usize]),
) {
    let (np, ng) = (kernel.n_provinces(), kernel.n_gateways());
    let e_prov = |d: usize| border.map_or(1.0, |b| b.prov[d]);
    let gk = kernel.good(g);
    let domestic = &gk.domestic;
    let taxed = !inp.wedges.export_tax.is_empty();
    let netted = !detail && !T::TANGENTS;
    let legs = if detail {
        0
    } else {
        // to and from the gateways, then the crossings, the tariffs and the export taxes
        domestic.entries.len()
            + 2 * gk.access.entries.len()
            + crossed.iter().sum::<usize>()
            + np
            + if taxed { 2 * ng } else { 0 }
    };
    // what is left of the last month's is written over
    p.edge_amt.resize(legs, 0);
    let mut paid = Paid {
        posts: &mut p.posts,
        entries: &mut p.entries,
        edge_amt: p.edge_amt.iter_mut(),
        detail,
    };
    if netted {
        // half of a good's legs, and each amount stands alone
        let amounts = paid.next(domestic.entries.len());
        (amounts.par_chunks_mut(NET_CHUNK).enumerate()).for_each(|(k, amounts)| {
            let first = k * NET_CHUNK;
            let mut o = domestic.offsets.partition_point(|&x| x as usize <= first) - 1;
            for (j, amount) in (first..).zip(amounts) {
                while domestic.offsets[o + 1] as usize <= j {
                    o += 1;
                }
                *amount = to_minor(r.domestic_value[j].value() / e_prov(o));
            }
        });
    }
    for o in 0..if netted { 0 } else { np } {
        let lo = gk.domestic.offsets[o] as usize;
        for (j, e) in gk.domestic.row(o).iter().enumerate() {
            let value = r.domestic_value[lo + j] / e_prov(o);
            let (from, to) = (acc.market[e.col as usize], acc.market[o]);
            paid.leg(TRADE, from, to, to_minor(value.value()), value);
        }
    }
    p.at_gateway.clear();
    p.at_gateway.resize(ng, 0);
    // what each gateway takes in, with tangents; split over its legs as `split` splits the
    // minor units, each part's tangent its weight's share of the total's. The tangent carriers
    // keep numeraire values, since a product's tangent reads its factors' values
    let mut at_t = vec![T::cst(0.0); if T::TANGENTS { ng } else { 0 }];
    for d in 0..np {
        let lo = gk.access.offsets[d] as usize;
        for (j, e) in gk.access.row(d).iter().enumerate() {
            let b = e.col as usize;
            let value = r.access_in_value[lo + j] / e_prov(d);
            let amount = to_minor(value.value());
            paid.leg(TRADE, acc.market[d], acc.gateway[b], amount, value);
            p.at_gateway[b] += amount;
            if T::TANGENTS {
                at_t[b] += value;
            }
        }
    }
    p.from_gateway.clear();
    p.from_gateway.resize(ng, 0);
    let mut from_t = vec![T::cst(0.0); if T::TANGENTS { ng } else { 0 }];
    let crossings = Crossed {
        acc,
        kernel,
        r,
        border,
        at: &p.at_gateway,
        at_t: &at_t,
    };
    if netted {
        // each task its own amounts and sums by origin gateway, joined in the order of the gateways
        let blocks: Vec<_> = ((0..ng).step_by(CROSSED).zip(crossed))
            .map(|(lo, &n)| (lo..ng.min(lo + CROSSED), paid.next(n)))
            .collect();
        let done: Vec<_> = (blocks.into_par_iter())
            .map(|(into, amounts)| {
                let mut amounts = amounts.iter_mut();
                let mut from = vec![0; ng];
                let leg = |_, _, _, amount, _| {
                    *amounts.next().expect("a leg beyond those named") = amount
                };
                crossings.pay(into, &mut Vec::new(), (&mut from, &mut []), leg);
                from
            })
            .collect();
        for from in done {
            for (total, x) in p.from_gateway.iter_mut().zip(from) {
                *total += x;
            }
        }
    } else {
        let from = (&mut p.from_gateway[..], &mut from_t[..]);
        crossings.pay(
            0..ng,
            &mut p.parts,
            from,
            |flow, from, to, amount, value| {
                paid.leg(flow, from, to, amount, value);
            },
        );
    }
    // with an export-tax table each origin gateway has two EXPORT_TAX legs with its country's
    // rebate account, the same for every good (ADR 0908): a subsidy paid in before it pays its
    // origins, and the tax, the last part of its split, paid out after; none without one
    for a in 0..ng {
        let legs = kernel.access_by_gateway().column(a);
        let (mut total, mut total_t) = (
            p.from_gateway[a],
            from_t.get(a).copied().unwrap_or_default(),
        );
        // the tax in the numeraire, as the origins' values it is split against are
        let (mut tax, mut rebate) = (T::cst(0.0), acc.gateway[a]);
        if taxed {
            rebate = acc.rebate[usize::from(inp.network.gateway_country[a])];
            tax = r.export_tax[a];
            // the subsidy paid in the gateway's currency
            let rate = border.map_or(1.0, |b| b.cur.e[b.gate_cur[a] as usize]);
            let subsidy = (-tax / rate).max(T::cst(0.0));
            let amount = to_minor(subsidy.value());
            paid.leg(EXPORT_TAX, rebate, acc.gateway[a], amount, subsidy);
            total += amount;
            if T::TANGENTS {
                total_t += subsidy;
            }
        }
        let tax = tax.max(T::cst(0.0));
        let weights = legs
            .iter()
            .map(|&(_, j)| r.access_out_value[j as usize].value());
        if taxed {
            let with_tax: Vec<f64> = weights.chain([tax.value()]).collect();
            split(total, with_tax.into_iter(), &mut p.parts);
        } else {
            split(total, weights, &mut p.parts);
        }
        let sum: T = if T::TANGENTS {
            let paid: T = legs
                .iter()
                .map(|&(_, j)| r.access_out_value[j as usize])
                .sum();
            if taxed { paid + tax } else { paid }
        } else {
            T::cst(0.0)
        };
        for (&(o, j), &part) in legs.iter().zip(p.parts.iter()) {
            let part_t = part_of(total_t, r.access_out_value[j as usize], sum);
            paid.leg(TRADE, acc.gateway[a], acc.market[o as usize], part, part_t);
        }
        if taxed {
            let part = p.parts[legs.len()];
            let part_t = part_of(total_t, tax, sum);
            paid.leg(EXPORT_TAX, acc.gateway[a], rebate, part, part_t);
        }
    }
    for d in 0..np {
        let rebate = acc.rebate[inp.country_of(d)];
        let value = r.tariff[d] / e_prov(d);
        paid.leg(
            TARIFF,
            acc.market[d],
            rebate,
            to_minor(value.value()),
            value,
        );
    }
    assert_eq!(paid.edge_amt.len(), 0, "a leg named and not paid");
}
