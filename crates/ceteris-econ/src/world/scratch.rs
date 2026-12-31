//! Per-tick buffers of the systems: scratch, columns, posts, payments, local clearing and orders.

use super::*;

/// The output that the enterprises of a market would make in a month if they could sell it (RFC 0621).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spare<T = f64> {
    /// This many times what they make.
    Times(T),
    /// These units, where they make next to nothing (RFC 0670).
    Units(T),
}

/// Per-tick evidence and buffers of the systems. Written within a tick before it is read,
/// so it is not part of snapshots; a restored world starts with it zeroed.
#[derive(Clone, Debug)]
pub struct Scratch<T: Real = f64> {
    /// Per country, this tick's output over what last tick's workforce would make; empty with population off.
    pub output_growth: Vec<f64>,
    /// The log growth a month of each country's prices of each good that comes from the good's own cost (RFC 0693); empty while all
    /// sectors grow alike.
    pub price_trend: Vec<f64>,
    /// The part of the hours of work that epidemics leave this month, per country; empty without one (RFC 0669).
    pub hours: Vec<f64>,
    /// The chance that this month's epidemics kill a person, `[province * N_AGE + age group]`; empty without one (RFC 0669).
    pub epidemic_deaths: Vec<f64>,
    /// Channel recording and shutdown ([`crate::channels`]); configuration, not state.
    pub channels: crate::channels::Channels,
    /// Output Y of each enterprise at E2.
    pub produced: Vec<T>,
    /// Inputs available before use (stock, plus for a local good the units drawn from this
    /// tick's output) and the quantity used at E2, `[enterprise * ng + k]`.
    pub input_before: Vec<T>,
    pub input_used: Vec<T>,
    /// Units of each local good an enterprise draws from this tick's output in the same-tick
    /// chain (`crate::local`), `[enterprise * ng + k]`; the rest of its use comes from
    /// its stock.
    pub from_output: Vec<T>,
    /// Units of local output drawn by intermediate users at E2 per province market,
    /// `[province * ng + g]` (0 for traded goods): part of the market's demand and sales.
    pub drawn: Vec<T>,
    /// Under system 233, each enterprise's units of a local energy good drawn at E2, as
    /// (account, good, units) in province then enterprise order, and where each province ends.
    pub energy_drawn: Vec<(AccountId, usize, f64)>,
    /// End of each province's draws in `energy_drawn`.
    pub energy_drawn_ends: Vec<u32>,
    /// Under system 233, the units each buyer took of the local energy goods at T3, as [`Scratch::energy_drawn`].
    pub energy_bought: Vec<(AccountId, usize, f64)>,
    pub energy_bought_ends: Vec<u32>,
    /// Passes of the same-tick chain per province at E2 (`local::fills`).
    pub chain_iterations: Vec<u32>,
    /// Whether the same-tick chain of a province met a fall its stall rule could not resolve
    /// (`local::Fills::stalled`): a diagnostic.
    pub chain_stalled: Vec<bool>,
    /// Units dispatched at T2b by each origin market, home purchases included,
    /// `[province * ng + g]`: the filled orders, equal to the market's sales.
    pub dispatched: Vec<T>,
    /// Notional demand per pop and input orders per enterprise in units, by good.
    pub pop_demand: Vec<T>,
    pub ent_order: Vec<T>,
    /// Spending on traded goods at the delivered price index, per pop and per enterprise,
    /// by good (0 for local goods).
    pub pop_spend: Vec<T>,
    pub ent_spend: Vec<T>,
    /// The government purchases of this tick's E3 (ADR 0910) per province and good, in value
    /// in the province's unit: a traded good's spent at its buyer price through the sourcing
    /// of the household class, a local good's at its posted price. Empty while none stands.
    pub gov_spend: Vec<T>,
    /// `pop_spend` and `ent_spend` regrouped by blocks of `SPEND_BLOCK` buyers, good-major
    /// inside a block (`[block][good][buyer % SPEND_BLOCK]`), so one good's buyers read
    /// sequentially in T2b; filled by `dispatch_gather`.
    pub pop_spend_t: Vec<T>,
    pub ent_spend_t: Vec<T>,
    /// Spending by class `[intermediate, household]` per destination cell, the sums of
    /// `ent_spend` and `pop_spend` over the province in ID order, given to `source` at T2.
    pub class_spend: Vec<[T; 2]>,
    /// Wages, dividends and rebates paid to each pop this tick, minor units.
    pub income_paid: Vec<i64>,
    /// The tangents of `income_paid` in a gradient run (numeraire, value 0; ADR 0473); empty
    /// in release.
    pub income_t: Vec<T>,
    /// Fill ratios `[intermediate, household]` per origin cell written by `Markets::clear`.
    pub fill: Vec<[T; 2]>,
    /// Local output perished per cell at T3.
    pub spoiled: Vec<T>,
    /// Pipeline arrivals at T1, `[g * n_buyers + buyer]` (pops, then enterprises).
    pub due: Vec<T>,
    /// Sourcing of each traded good: at unit spending from the price refresh of E3, then
    /// from T2 to its dispatch at T2b.
    pub sourced: Vec<Sourced<T>>,
    /// Per traded good, its columns for `sourced`.
    pub columns: Vec<Columns<T>>,
    /// Per traded good, the money legs of its dispatch at T2b.
    pub payments: Vec<Payments<T>>,
    /// Working space of `Ledger::post` at T2b.
    pub post: PostScratch,
    /// What a section switched on before the first tick has to say of its start (ADR 0884), for
    /// the run's log; not state.
    pub notes: Vec<String>,
    /// What the fiscal system reads and leaves for the end-of-tick checks.
    pub fiscal: FiscalTick,
    /// Whether T2b journals every leg (detail) or one netted entry per buyer and network leg
    /// (RFC 0316). Balances and hashes are the same.
    pub detail: bool,
    /// Where a `money_scale` edit since the last tick began its MONEY_SCALE entries in the
    /// journal, the first such edit's position: the next tick's journal carries the entries
    /// from there on ([`crate::world::EconWorld::open_tick`], ADR 0909).
    pub money_scaled: Option<usize>,
    /// How this month's search for clearing prices ended (RFC 0465); nothing without them.
    pub clearing: crate::clearing::Search,
    /// T2b's netted entries in blocks, and the sums over goods they come from.
    pub netted: Vec<Vec<Entry>>,
    pub buyer_tot: Vec<i64>,
    pub edge_tot: Vec<i64>,
    /// The network legs of `edge_tot`: what pays, from which account and to which.
    pub legs: Vec<NetworkLeg>,
    /// The price refresh of E3 when [`EconWorld::start_refresh`] began it early.
    pub refresh: Refresh<T>,
    /// What each enterprise makes now and at its natural-rate employment, from system 230 to 236
    /// (`systems::output_and_potential`).
    pub made: Option<Vec<[f64; 2]>>,
    /// What the work due this month on each enterprise's pipelines costs at its province's buyer prices, numeraire
    /// ([`crate::investment::Capital::need`]), from E3 to E4; empty with capital off.
    pub work_due: Vec<f64>,
    /// Per traded good, its ledger column while T1 and T2b move its goods.
    pub stock: Vec<GoodColumn>,
    /// Expected months in transit of each traded good to each destination, the arrival
    /// slots weighted by the units arriving per unit of spending (home 0, domestic 1, a
    /// crossing 1 + lag); 0 for local goods. `[province * ng + g]`, refreshed with
    /// [`EconWorld::price_index`].
    pub lead: Vec<T>,
    /// The kernel by which held baskets are counted, with the ids of the two kernels that it is made of.
    pub basket: Option<((u64, u64), Arc<Kernel>)>,
    /// Country-pair flows of the last 12 ticks, for the run export.
    pub flows: FlowWindow,
    /// Per traded good, this tick's T2b: goods it created less goods it destroyed (selection
    /// at home purchases and in transit, the melt), the same due from `dispatch`
    /// (`Sourced::selected - Sourced::lost`), and its shipped plus delivered units, the scale of
    /// the selection invariant.
    pub dispatch_made: Vec<T>,
    pub dispatch_due: Vec<T>,
    /// Per traded good, the units its buyers are due under slow sourcing (`ceteris_trade::units_due`); `None` where it is at once.
    pub units_due: Vec<Option<f64>>,
    pub dispatch_scale: Vec<T>,
    /// Per enterprise, the traded inputs whose cap cut its labour target at E1, a bit per good
    /// (`systems::scarcest_inputs`), and the employment E1 would have allocated on targets
    /// without the input cap (its employment where no cap binds in its province); E3 orders
    /// those inputs on the output at that employment (ADR 0266).
    pub short: Vec<u64>,
    /// Per market, the output its enterprises would make if they could sell it; empty without `section.output_target`
    /// (RFC 0621) and `section.markdowns` (RFC 0670).
    pub spare: Vec<Spare<T>>,
    pub notional: Vec<T>,
    /// Per enterprise, the employment E1 would have allocated on targets that only the traded inputs cap (RFC 0667). Empty
    /// without `section.contract_shares`.
    pub served: Vec<T>,
    /// Per market, the units of a scarce local good that enterprises could not get (`systems::demand`, RFC 0667). Empty without
    /// `section.contract_shares`.
    pub unserved: Vec<T>,
    /// Per country, this tick's multipliers of A and of L0 from the initial drift
    /// (`systems::drift`, ADR 0103), set at E0; 1 until then.
    pub drift: Vec<[f64; 2]>,
    /// Per enterprise: what its country's banks lost on its term loan this tick, minor units (RFC 0600); empty with banks off.
    pub lost_loans: Vec<i64>,
    /// Per province: the interest its households owe on their mortgages this tick, minor units (RFC 0612); empty with banks off.
    pub mortgage_due: Vec<i64>,
    /// Each country and bank that depositors may run this tick (RFC 0608); empty with banks off.
    pub weak_banks: Vec<(usize, usize)>,
    /// Per enterprise, this tick's capital factor on A (`Capital::factor`, set at E0); empty
    /// with capital off.
    pub cap: Vec<f64>,
}

/// One tick of the government accounts beside the ledger (ADRs 0871 and 0873); empty with the
/// fiscal system off and before the first tick.
#[derive(Clone, Debug, Default)]
pub struct FiscalTick {
    /// Each government account's balance at the start of the tick, minus the debt that interest
    /// is charged on.
    pub opening: Vec<i128>,
    /// Each country's debt at the start of the tick, from system 232.
    pub owed: Vec<i128>,
    /// Each country's budget, from system 232.
    pub budgets: Vec<crate::fiscal::Budget>,
    /// Per country, the energy wedges system 233 paid in and the subsidies it paid out; empty
    /// with the energy policy off.
    pub wedges: Vec<[i128; 2]>,
    /// The part of `wedges` on the government's own purchases, which it owes to itself.
    pub own_wedges: Vec<[i128; 2]>,
    /// Per country, what its state-owned enterprises paid the government this tick, minor units; empty without them.
    pub dividends: Vec<i128>,
    /// Whether `section.fiscal` set the rates on this world's bases (ADR 0976).
    pub on_bases: bool,
}

impl Scratch {
    pub(super) fn new(nc: usize, np: usize, n_pops: usize, n_ent: usize, goods: &Goods) -> Self {
        let (ng, n_traded) = (goods.n(), goods.traded);
        Self {
            channels: Default::default(),
            output_growth: Vec::new(),
            price_trend: Vec::new(),
            hours: Vec::new(),
            epidemic_deaths: Vec::new(),
            produced: vec![0.0; n_ent],
            input_before: vec![0.0; n_ent * ng],
            input_used: vec![0.0; n_ent * ng],
            from_output: vec![0.0; n_ent * ng],
            drawn: vec![0.0; np * ng],
            energy_drawn: Vec::new(),
            energy_drawn_ends: Vec::new(),
            energy_bought: Vec::new(),
            made: None,
            work_due: Vec::new(),
            energy_bought_ends: Vec::new(),
            chain_iterations: vec![0; np],
            chain_stalled: vec![false; np],
            dispatched: vec![0.0; np * ng],
            pop_demand: vec![0.0; n_pops * ng],
            ent_order: vec![0.0; n_ent * ng],
            pop_spend: vec![0.0; n_pops * ng],
            gov_spend: Vec::new(),
            ent_spend: vec![0.0; n_ent * ng],
            pop_spend_t: vec![0.0; n_pops.div_ceil(SPEND_BLOCK) * SPEND_BLOCK * ng],
            ent_spend_t: vec![0.0; n_ent.div_ceil(SPEND_BLOCK) * SPEND_BLOCK * ng],
            class_spend: vec![[0.0; 2]; np * ng],
            income_paid: vec![0; n_pops],
            income_t: Vec::new(),
            fill: vec![[1.0; 2]; np * ng],
            spoiled: vec![0.0; np * ng],
            due: vec![0.0; (n_pops + n_ent) * ng],
            sourced: (0..n_traded).map(|_| Sourced::new()).collect(),
            columns: vec![Columns::default(); n_traded],
            payments: vec![Payments::default(); n_traded],
            post: PostScratch::default(),
            notes: Vec::new(),
            fiscal: FiscalTick::default(),
            detail: false,
            money_scaled: None,
            clearing: Default::default(),
            netted: Vec::new(),
            buyer_tot: Vec::new(),
            edge_tot: Vec::new(),
            legs: Vec::new(),
            stock: Vec::new(),
            refresh: Refresh::default(),
            lead: vec![0.0; np * ng],
            basket: None,
            flows: FlowWindow::new(nc, np, ng, n_traded),
            dispatch_made: vec![0.0; n_traded],
            dispatch_due: vec![0.0; n_traded],
            units_due: vec![None; n_traded],
            dispatch_scale: vec![0.0; n_traded],
            short: vec![0; n_ent],
            spare: Vec::new(),
            notional: vec![0.0; n_ent],
            served: Vec::new(),
            unserved: Vec::new(),
            drift: vec![[1.0; 2]; nc],
            lost_loans: Vec::new(),
            mortgage_due: Vec::new(),
            weak_banks: Vec::new(),
            cap: Vec::new(),
        }
    }
}

impl Scratch<f64> {
    /// This scratch with its quantities lifted to constants of `U` (see [`EconWorld::lift`]).
    pub(super) fn lift<U: Real>(&self) -> Scratch<U> {
        // a running refresh holds the sourcing and columns, read from prices fixed at its start
        assert!(
            self.refresh.0.is_none(),
            "lift a world with no price refresh running (take it with refresh_price_index)"
        );
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect();
        let c2 = |v: &[[f64; 2]]| v.iter().map(|&[a, b]| [U::cst(a), U::cst(b)]).collect();
        Scratch {
            output_growth: self.output_growth.clone(),
            price_trend: self.price_trend.clone(),
            hours: self.hours.clone(),
            epidemic_deaths: self.epidemic_deaths.clone(),
            channels: self.channels.clone(),
            produced: c(&self.produced),
            input_before: c(&self.input_before),
            input_used: c(&self.input_used),
            from_output: c(&self.from_output),
            drawn: c(&self.drawn),
            energy_drawn: self.energy_drawn.clone(),
            energy_drawn_ends: self.energy_drawn_ends.clone(),
            energy_bought: self.energy_bought.clone(),
            made: self.made.clone(),
            work_due: self.work_due.clone(),
            energy_bought_ends: self.energy_bought_ends.clone(),
            chain_iterations: self.chain_iterations.clone(),
            chain_stalled: self.chain_stalled.clone(),
            dispatched: c(&self.dispatched),
            gov_spend: c(&self.gov_spend),
            pop_demand: c(&self.pop_demand),
            ent_order: c(&self.ent_order),
            pop_spend: c(&self.pop_spend),
            ent_spend: c(&self.ent_spend),
            pop_spend_t: c(&self.pop_spend_t),
            ent_spend_t: c(&self.ent_spend_t),
            class_spend: c2(&self.class_spend),
            income_paid: self.income_paid.clone(),
            income_t: vec![U::cst(0.0); self.income_paid.len()],
            fill: c2(&self.fill),
            spoiled: c(&self.spoiled),
            due: c(&self.due),
            sourced: (0..self.sourced.len()).map(|_| Sourced::new()).collect(),
            columns: self.columns.iter().map(Columns::lift).collect(),
            payments: (0..self.payments.len())
                .map(|_| Payments::default())
                .collect(),
            post: self.post.clone(),
            detail: self.detail,
            money_scaled: self.money_scaled,
            clearing: self.clearing,
            notes: self.notes.clone(),
            fiscal: self.fiscal.clone(),
            netted: self.netted.clone(),
            buyer_tot: self.buyer_tot.clone(),
            edge_tot: self.edge_tot.clone(),
            legs: self.legs.clone(),
            refresh: Refresh::default(),
            stock: self.stock.clone(),
            lead: c(&self.lead),
            basket: self.basket.clone(),
            flows: self.flows.clone(),
            dispatch_made: c(&self.dispatch_made),
            dispatch_due: c(&self.dispatch_due),
            units_due: self.units_due.clone(),
            dispatch_scale: c(&self.dispatch_scale),
            short: self.short.clone(),
            spare: (self.spare.iter())
                .map(|x| match *x {
                    Spare::Times(x) => Spare::Times(U::cst(x)),
                    Spare::Units(x) => Spare::Units(U::cst(x)),
                })
                .collect(),
            notional: c(&self.notional),
            served: c(&self.served),
            unserved: c(&self.unserved),
            drift: self.drift.clone(),
            lost_loans: self.lost_loans.clone(),
            mortgage_due: self.mortgage_due.clone(),
            weak_banks: self.weak_banks.clone(),
            cap: self.cap.clone(),
        }
    }
}

/// One traded good's columns over provinces, gathered from the `[province * ng + g]`
/// arrays so that each good's sourcing and dispatch run on their own: posted prices, active
/// origins, spending by class, fill ratios, and the buyer price and lead of the price refresh.
#[derive(Clone, Debug, Default)]
pub struct Columns<T: Real = f64> {
    pub price: Vec<T>,
    /// The prices of the origin shares under sticky sourcing (S12), empty when instant.
    pub weight_price: Vec<T>,
    pub active: Vec<bool>,
    pub spend: Vec<[T; 2]>,
    /// The spending in the numeraire, as the kernel reads it; empty without the currency layer.
    pub spend_num: Vec<[T; 2]>,
    pub fill: Vec<[T; 2]>,
    pub index: Vec<T>,
    pub lead: Vec<T>,
}

impl<T: Real> Columns<T> {
    /// Posted prices and active origins of good `g` of `n_goods`.
    pub fn gather(&mut self, price: &[T], active: &[bool], g: usize, n_goods: usize) {
        let cells = (0..price.len() / n_goods).map(|o| o * n_goods + g);
        self.price.clear();
        self.price.extend(cells.clone().map(|c| price[c]));
        self.active.clear();
        self.active.extend(cells.map(|c| active[c]));
    }

    /// Converts the gathered prices, and the smoothed ones, from each origin's currency to the
    /// numeraire at the provinces' rates `rate`; nothing for empty `rate`.
    pub fn prices_to_numeraire(&mut self, rate: &[f64]) {
        for (p, &e) in self.price.iter_mut().zip(rate) {
            *p = *p * e;
        }
        for (p, &e) in self.weight_price.iter_mut().zip(rate) {
            *p = *p * e;
        }
    }

    /// Sets the spending in the numeraire, from each destination's currency; empty without
    /// the currency layer (`rate` empty).
    pub fn spend_to_numeraire(&mut self, rate: &[f64]) {
        self.spend_num.clear();
        self.spend_num.extend(
            self.spend
                .iter()
                .zip(rate)
                .map(|(s, &e)| [s[0] * e, s[1] * e]),
        );
    }

    /// The smoothed prices of good `g`, or none for an empty `weight`.
    pub fn gather_weight(&mut self, weight: &[T], g: usize, n_goods: usize) {
        self.weight_price.clear();
        self.weight_price
            .extend(weight.iter().skip(g).step_by(n_goods));
    }
}

impl Columns {
    /// These columns as constants of `U`.
    fn lift<U: Real>(&self) -> Columns<U> {
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect();
        let c2 = |v: &[[f64; 2]]| v.iter().map(|x| x.map(U::cst)).collect();
        Columns {
            price: c(&self.price),
            weight_price: c(&self.weight_price),
            active: self.active.clone(),
            spend: c2(&self.spend),
            spend_num: c2(&self.spend_num),
            fill: c2(&self.fill),
            index: c(&self.index),
            lead: c(&self.lead),
        }
    }
}

/// A tangent posting of a parallel task (E2's provinces, T2b's and T3's goods), applied to the
/// shadows (ADRs 0473, 0479) after every task, in task order.
#[derive(Clone, Debug)]
pub(crate) enum Post<T> {
    /// Money from, to, amount in numeraire.
    Money(AccountId, AccountId, T),
    Ship(AccountId, AccountId, usize, T),
    Create(AccountId, usize, T),
    Destroy(AccountId, usize, T),
    /// Income paid to pop k, numeraire.
    Income(usize, T),
}

impl<T: Real> Post<T> {
    pub(crate) fn apply(self, w: &mut EconWorld<T>) {
        let (money, goods) = (w.balance_t.as_mut(), w.goods_t.as_mut());
        match self {
            Post::Money(from, to, x) => {
                if let Some(m) = money {
                    m.transfer(from, to, x);
                }
            }
            Post::Ship(from, to, g, x) => {
                if let Some(s) = goods {
                    s.ship(from, to, g, x);
                }
            }
            Post::Create(a, g, x) => {
                if let Some(s) = goods {
                    s.create(a, g, x);
                }
            }
            Post::Destroy(a, g, x) => {
                if let Some(s) = goods {
                    s.destroy(a, g, x);
                }
            }
            Post::Income(k, x) => w.scratch.income_t[k] += x.tangent(),
        }
    }
}

/// A leg that money takes over the trade network: its flow, from which account and to which.
pub type NetworkLeg = (Flow, AccountId, AccountId);

/// One traded good's dispatch to its buyers and its money legs at T2b, computed in the
/// good's task and applied afterwards (`systems::buyer_orders`, `systems::trade_legs`): each
/// buyer's order in province and buyer order, with the end of each province's orders, and the
/// ledger entries, the buyers' payments then the legs. `buyers`, `at_gateway`,
/// `from_gateway` and `parts` are working space.
#[derive(Clone, Debug, Default)]
pub struct Payments<T: Real = f64> {
    pub orders: Vec<Order<T>>,
    pub order_ends: Vec<u32>,
    pub entries: Vec<Entry>,
    /// Netted mode: the good's rounded payment per buyer index (pops, then enterprises) and per
    /// network leg in the order of [`Scratch::legs`], zero where none
    /// ([`Payments::entries`] holds the same amounts one by one in detail mode).
    pub buyer_amt: Vec<i64>,
    pub edge_amt: Vec<i64>,
    pub buyers: Vec<Buyer<T>>,
    pub at_gateway: Vec<i64>,
    pub from_gateway: Vec<i64>,
    pub parts: Vec<i64>,
    /// T2b's pipeline shipments of the good, (slot, buyer, units) in order, applied after
    /// the per-good tasks, and the goods its selection created.
    pub pushes: Vec<ceteris_trade::pipeline::Push<T>>,
    pub made: T,
    /// The good's tangent postings in a gradient run, applied after every good in good order.
    pub(crate) posts: Vec<Post<T>>,
}

/// What a block of provinces leaves of its T3 clearing of the local goods, beside its ledger moves.
#[derive(Clone, Debug)]
pub(crate) struct LocalClear<T: Real> {
    /// Per local good, the quantities used up and the tangent postings, in turn.
    pub used: Vec<Vec<f64>>,
    pub posts: Vec<Vec<Post<T>>>,
    /// As [`Scratch::energy_bought`], for the block.
    pub bought: Vec<(AccountId, usize, f64)>,
    pub bought_ends: Vec<u32>,
}

impl<T: Real> LocalClear<T> {
    pub fn new(goods: usize, provinces: usize) -> Self {
        Self {
            used: vec![Vec::new(); goods],
            posts: vec![Vec::new(); goods],
            bought: Vec::new(),
            bought_ends: Vec::with_capacity(provinces),
        }
    }
}

/// One buyer of a traded good at its destination: ledger account, pipeline index, class
/// and spending.
#[derive(Clone, Debug)]
pub struct Buyer<T: Real = f64> {
    pub account: AccountId,
    pub index: usize,
    pub class: usize,
    pub spend: T,
}

/// One buyer's share of a good's dispatch: units it may take home now (at most what the
/// market holds), units due in each pipeline slot 1 to 4, and whether it consumes them.
#[derive(Clone, Debug)]
pub struct Order<T: Real = f64> {
    pub account: AccountId,
    pub buyer: usize,
    pub household: bool,
    /// Delivered units bought at home, and the origin units shipped for them (ADR 0200).
    pub home: T,
    pub home_shipped: T,
    pub slots: [T; 4],
}
