//! Constructors, layers, setters and accessors of `EconWorld`, and its lift to a gradient run.

use super::*;

impl<T: Real> EconWorld<T> {
    /// The part of the hours of work that an epidemic leaves in province `i` this month (ADR 1204); 1 without one.
    pub fn hours(&self, i: usize) -> f64 {
        let c = self.inputs.country_of(i);
        self.scratch.hours.get(c).copied().unwrap_or(1.0)
    }

    /// The pay of enterprise `e` at the current wages, for the hours worked.
    pub fn wage_bill(&self, e: usize) -> f64 {
        let i = self.inputs.enterprises.province[e] as usize;
        let wage = self.wage[i].value() * self.hours(i);
        match &self.segments {
            None => wage * self.employment[e].value(),
            Some(s) => (0..s.n_skills())
                .map(|k| s.pay(&self.inputs, e, k, wage))
                .sum(),
        }
    }

    /// Labour supply of province `i` in the units of `employment`.
    pub fn labour_supply(&self, i: usize) -> f64 {
        match &self.segments {
            None => self.people.supply[i],
            Some(s) => s.labour_supply(i),
        }
    }
}

impl EconWorld {
    /// Builds the kernel, opens the accounts and seeds the initial state: the calibrated
    /// steady state of `EconInputs::steady` (ADR 0089, [`EconWorld::start_steady`]) when the
    /// inputs carry one, else the 2000 data state: prices 1 (p_c for local goods, ADR 0098),
    /// base wages w0 and employment L0 from the inputs, unemployment at the natural rate u*,
    /// input stocks at E3's order-up-to level, (1 + COVER + L_k) months of base use (base
    /// output Y0 = A VA0 / a_VA, L_k the lead at those prices), origin inventories at
    /// coverage times own base output (see [`EconWorld::stock_base_output`]), nothing in
    /// flight, and one month of base
    /// dividends (the pop's population share of its country's profit pool, `(1 - s_L) VA0`
    /// per enterprise) minted to each pop: tick 0 wages are paid at E2, so tick 0 spending is
    /// one month of base income. Panics on invalid inputs or a base point other than base
    /// employment = (1 - u*) L^s under `params.edu_eff`, on a storage loss without speculation
    /// ([`TradeParams::check_storage`]), and on a calibrated start under structural
    /// parameters other than the defaults with the calibrated border friction
    /// ([`structural_digest`], [`EconInputs::trade_params`]).
    /// Parameters outside their domains ([`EconParams::validate`]) panic too. Block limits that
    /// fail at `params` and `trade` panic here; [`EconWorld::try_new`] returns
    /// them.
    pub fn new(inputs: Arc<EconInputs>, params: EconParams, trade: TradeParams) -> EconWorld {
        let kernel = Arc::new(Kernel::build(
            &inputs.network,
            &inputs.weight,
            &inputs.wedges,
            &trade,
        ));
        inputs.validate();
        params.validate().unwrap_or_else(|e| panic!("{e}"));
        trade.check_storage().unwrap_or_else(|e| panic!("{e}"));
        assert!(
            !params.critical_inputs || inputs.has_phi(),
            "S24 critical inputs needs binding weights phi in the inputs (ADR 0577)"
        );
        let inp = &*inputs;
        let (np, nc) = (inp.n_provinces(), inp.n_countries());
        let (n_pops, n_ent) = (inp.n_pops(), inp.n_enterprises());
        let target = Arc::clone(&kernel);
        let digest = static_digest(inp, &params, &trade);
        let (base_digest, network) = (inp.base_digest(), network_digest(&inp.network));
        let networks = Arc::new(vec![(network, Arc::new(inp.network.clone()))]);

        assert_eq!(
            trade.goods, inp.goods,
            "the trade parameters are for other goods than the inputs"
        );
        let (ng, n_traded) = (inp.n_goods(), inp.goods.traded);
        let mut ledger = Ledger::new(ng);
        let accounts = Accounts {
            pop: open_n(&mut ledger, n_pops),
            enterprise: open_n(&mut ledger, n_ent),
            market: open_wide_n(&mut ledger, np),
            gateway: open_wide_n(&mut ledger, inp.network.n_gateways()),
            transit: open_n(&mut ledger, n_traded),
            rebate: open_wide_n(&mut ledger, nc),
            dividend: open_wide_n(&mut ledger, nc),
            mint: ledger.open_wide(),
            transfer: transfers_on(inp, &params).then(|| ledger.open_wide()),
            foreign: inp.has_foreign().then(|| ledger.open_wide()),
            government: open_wide_n(&mut ledger, nc),
        };

        let edu_eff = |k: usize| params.edu_eff[usize::from(inp.pops.edu[k])];
        let layout = Layout::build(inp, &params, &trade, accounts);
        let employed: Vec<f64> = (0..n_pops)
            .map(|k| {
                let i = inp.pops.province[k] as usize;
                (1.0 - inp.countries.u_star[inp.country_of(i)]) * inp.pops.labour_force[k]
            })
            .collect();
        for i in 0..np {
            let l0: f64 = layout.enterprises(i).map(|e| inp.enterprises.l0[e]).sum();
            let u = inp.countries.u_star[inp.country_of(i)];
            let base = (1.0 - u) * layout.labour_supply[i];
            assert!(
                (l0 / base - 1.0).abs() <= LABOUR_TOLERANCE,
                "province {i}: base employment {l0} is not (1 - u*) L^s = {base}; \
                 fill the base point with these education efficiencies"
            );
            let effective: f64 = layout.pops(i).map(|k| edu_eff(k) * employed[k]).sum();
            assert!(effective > 0.0, "province {i} has no employed labour");
        }

        let mut markets = Markets::new(np, &inp.goods);
        markets.active = active_cells(inp);
        markets.markdowns = true;

        let mut w = EconWorld {
            wage: inp.provinces.w0.clone(),
            wage_clip_ticks: vec![0; np],
            expected_inflation: 0.0,
            price_level: 0.0,
            anchor_base: None,
            employment: inp.enterprises.l0.clone(),
            employed,
            income: vec![0.0; n_pops],
            output: vec![0.0; n_ent],
            sales: vec![0.0; n_ent],
            profit: vec![0.0; n_ent],
            consigned: vec![0.0; n_ent],
            anchor_chain: None,
            people: People::fixed(inp, &params.edu_eff),
            pop: None,
            migration: None,
            settlement: None,
            segments: None,
            monetary: None,
            fiscal: None,
            energy: None,
            state_cells: None,
            capital: None,
            currencies: None,
            consumption: None,
            banks: None,
            firms: None,
            housing: None,
            risk: None,
            payouts: None,
            dear_money: None,
            lending_limits: None,
            forecasts: None,
            export_prices: None,
            gradual_refill: true,
            full_cost: trade.anchor.is_none(),
            outside_option: false,
            epidemics: None,
            chokepoints: None,
            growth: None,
            catch_up: None,
            sector_growth: None,
            emissions_base: None,
            contract_shares: true,
            moving_parity: false,
            slow_farms: false,
            slow_layoffs: false,
            stock_credit: None,
            input_choice: None,
            stocked_prices: false,
            essentials: None,
            anchored_expectations: false,
            pay_growth: None,
            lent_deficits: None,
            transfer_fade: None,
            fuel_saving: None,
            oil_market: None,
            disease: None,
            demand_base: None,
            events: EventLog::default(),
            pop_drift: None,
            scratch: Scratch::new(nc, np, n_pops, n_ent, &inp.goods),
            ledger,
            balance_t: None,
            goods_t: None,
            seeds: Seeds::default(),
            markets,
            pipeline: Pipeline::new(n_pops + n_ent, ng),
            price_index: vec![0.0; np * ng],
            inputs,
            kernel,
            target,
            smooth: Vec::new(),
            weight_price: Vec::new(),
            params,
            trade,
            layout: Arc::new(layout),
            digest,
            base_digest,
            network_digest: network,
            networks,
        };
        match w.inputs.steady.clone() {
            Some(steady) => {
                assert_eq!(
                    structural_digest(&w.inputs, &w.params, &w.trade),
                    structural_digest(&w.inputs, &EconParams::default(), &w.inputs.trade_params()),
                    "the calibrated steady state was built under the default structural \
                     parameters and the calibrated border friction (`EconInputs::trade_params`); \
                     start from the data state (`--data-state`) or recalibrate"
                );
                w.start_steady(&steady)
            }
            None => {
                if w.inputs.market_elasticity.is_some() {
                    assert_eq!(
                        structural_digest(&w.inputs, &w.params, &w.trade),
                        structural_digest(
                            &w.inputs,
                            &EconParams::default(),
                            &w.inputs.trade_params()
                        ),
                        "the market elasticities were computed under the default structural \
                         parameters and the calibrated border friction \
                         (`EconInputs::trade_params`), so their price gains (ADR 0263) would be \
                         stale; recalibrate, or start inputs without a calibration"
                    );
                }
                w.start_data_state()
            }
        }
        if let Some(cells) = &w.layout.re_cells {
            w.markets.enable_re_storage(cells.clone());
        }
        if w.inputs.emissions.is_some() {
            w.emissions_base = Some(Arc::new(w.opening_activity()));
        }
        w
    }

    /// [`EconWorld::new`], returning the block whose limits fail at `params` and `trade`
    /// ([`check_run_limits`]) instead of panicking; the other panics of `new` stand.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the run's parameters ([`BlockError`]).
    pub fn try_new(
        inputs: Arc<EconInputs>,
        params: EconParams,
        trade: TradeParams,
    ) -> Result<EconWorld, BlockError> {
        check_run_limits(&inputs, &params, &trade)?;
        Ok(Self::new(inputs, params, trade))
    }

    /// Switches population on: `cohorts` in province order, evolving under `demography` at
    /// system 220, whose mortality and progression rows are one per country.
    pub fn with_population(mut self, demography: Demography, cohorts: Cohorts) -> EconWorld {
        assert_eq!(
            cohorts.n_provinces(),
            self.inputs.n_provinces(),
            "one cohort block per province"
        );
        let nc = self.inputs.n_countries();
        if let Some(b) = &demography.mortality {
            assert_eq!(b.n_countries(), nc, "one mortality row per country");
            assert_eq!(b.std_l.len(), nc, "one mortality standard per country");
        }
        if let Some(p) = &demography.education {
            assert_eq!(p.rate.len(), nc, "one progression row per country");
        }
        self.people.follow(&cohorts);
        self.pop = Some((demography, cohorts));
        self
    }

    /// Switches migration (system 227) on; requires population.
    pub fn with_migration(mut self, migration: Migration) -> EconWorld {
        let np = self.inputs.n_provinces();
        assert!(self.pop.is_some(), "migration needs population");
        assert_eq!(migration.v.len(), np, "one value per province");
        assert_eq!(migration.accounts.len(), self.inputs.n_countries());
        self.migration = Some(migration);
        self
    }

    /// Switches endemic disease on, with `coverage` per province held until edited; requires
    /// population, whose snapshot section it follows.
    pub fn with_disease(mut self, disease: Disease, coverage: Coverage) -> EconWorld {
        let n = self.inputs.n_provinces();
        assert!(self.pop.is_some(), "disease needs population");
        assert_eq!(disease.n_provinces(), n);
        assert_eq!(coverage.len(), n);
        self.disease = Some((disease, coverage));
        self
    }

    /// Switches settlement classes (system 229) on; requires population and migration, whose
    /// snapshot section it follows.
    pub fn with_settlement(mut self, settlement: Settlement) -> EconWorld {
        assert!(self.migration.is_some(), "settlement needs migration");
        assert_eq!(settlement.n_provinces(), self.inputs.n_provinces());
        assert_eq!(settlement.income.len(), self.inputs.n_countries());
        self.settlement = Some(settlement);
        self
    }

    /// Switches monetary policy (system 230) on, one bank per country.
    pub fn with_monetary(mut self, policy: crate::monetary::Policy) -> EconWorld {
        assert_eq!(policy.banks.len(), self.inputs.n_countries());
        self.monetary = Some(policy);
        self
    }

    /// Whether a section that writes the event log is on (RFC 0509): today the monetary
    /// section with its regime hazards, the banks, for the runs on them (RFC 0608), risk appetite (RFC 0620), epidemics (RFC 0669) and chokepoints (RFC 0679). The snapshot carries the log while this holds.
    pub fn logging(&self) -> bool {
        self.banks.is_some()
            || self.risk.is_some()
            || self.epidemics.is_some()
            || self.chokepoints.is_some()
            || self.monetary.as_ref().is_some_and(|m| m.hazards.is_some())
    }

    /// The event log (spec 4.1): every discrete decision of the run so far, in the order taken.
    pub fn events(&self) -> &EventLog {
        &self.events
    }

    /// Switches the energy wedges (system 233) on, one set per country. Needs the fiscal system:
    /// excise and subsidy post to the government account, which is untouched while fiscal is off
    /// (ADR 0359, #630).
    pub fn with_energy_policy(mut self, policy: crate::energy_policy::EnergyPolicy) -> EconWorld {
        assert!(
            self.fiscal.is_some(),
            "energy policy needs the fiscal system on first (ADR 0359)"
        );
        assert_eq!(policy.countries.len(), self.inputs.n_countries());
        assert!(policy.goods.iter().all(|&g| g < self.inputs.n_goods()));
        self.energy = Some(policy);
        self
    }

    /// Switches the state energy cells on: each enterprise's state share of its payout goes to
    /// its country's government account. Needs the fiscal system, as the energy wedges do.
    pub fn with_state_cells(mut self, cells: crate::state_cells::StateCells) -> EconWorld {
        assert!(
            self.fiscal.is_some(),
            "state cells need the fiscal system on first (ADR 0359)"
        );
        assert_eq!(cells.share.len(), self.inputs.n_enterprises());
        self.state_cells = Some(cells);
        self
    }

    /// Switches the capital pipelines (system 234) on, one per enterprise.
    pub fn with_capital(mut self, capital: crate::investment::Capital) -> EconWorld {
        assert_eq!(capital.pipelines.len(), self.inputs.n_enterprises());
        self.capital = Some(capital);
        self
    }

    /// The orders of capital switched on now, in money at this tick's prices, and their goods
    /// per unit (#534). Each country invests what its pops would spend at the fixed investment
    /// shares this tick, `I_c = sum_g inv_cg M_c` with `M_c` its pops' money and the wages they
    /// are paid at E2 at the current wage and employment. Each province
    /// keeps what its own pops invest (RFC 0650), split over its enterprises by gross operating surplus
    /// `(1 - s_L) VA0`, and what is invested in a province without surplus is split over the country's so; at the mix `inv_cg / sum inv_c` over the buyer price at its province
    /// (shares of goods without a finite price spread over the rest), so one unit of capital
    /// costs one unit of money at switch-on.
    pub fn capital_orders(&mut self) -> (Vec<f64>, Vec<Vec<f64>>) {
        self.refresh_price_index();
        let (inp, lay) = (&*self.inputs, &*self.layout);
        let ng = inp.n_goods();
        let (invested, surplus) = self.invested_and_surplus();
        let country = |i: usize| inp.country_of(i);
        // per country: what provinces without surplus invest, and the surplus of all
        let mut rest = vec![[0.0; 2]; inp.n_countries()];
        for (i, (&x, &y)) in invested.iter().zip(&surplus).enumerate() {
            let [stray, all] = &mut rest[country(i)];
            *all += y;
            if y <= 0.0 {
                *stray += x;
            }
        }
        (0..inp.n_enterprises())
            .map(|e| {
                let i = inp.enterprises.province[e] as usize;
                let c = country(i);
                let inv = &lay.pigl[c].inv;
                let price = &self.price_index[i * ng..(i + 1) * ng];
                let reach = |g: usize| inv[g] > 0.0 && price[g].is_finite() && price[g] > 0.0;
                let reached: f64 = (0..inv.len()).filter(|&g| reach(g)).map(|g| inv[g]).sum();
                if reached <= 0.0 || surplus[i] <= 0.0 {
                    return (0.0, vec![0.0; ng]);
                }
                let [stray, all] = rest[c];
                let order = (invested[i] / surplus[i] + stray / all) * self.base_surplus(e);
                let mix = (0..ng)
                    .map(|g| {
                        if reach(g) {
                            inv[g] / reached / price[g]
                        } else {
                            0.0
                        }
                    })
                    .collect();
                (order.max(0.0), mix)
            })
            .unzip()
    }

    /// Enterprise `e`'s gross operating surplus of the base, `(1 - s_L) VA0`.
    fn base_surplus(&self, e: usize) -> f64 {
        (1.0 - self.inputs.ent_s_l(e)) * self.inputs.enterprises.va0[e]
    }

    /// Per enterprise, its base surplus over what `order` costs it at switch-on ([`crate::investment::Capital::own`]).
    fn own_cover(&self, order: &[f64]) -> Vec<f64> {
        (order.iter().enumerate())
            .map(|(e, &o)| {
                if o > 0.0 {
                    self.base_surplus(e) / o
                } else {
                    f64::INFINITY
                }
            })
            .collect()
    }

    /// Per province: what its pops would spend on investment this tick, of their money and the wages they are
    /// paid at E2, and the base surplus of its enterprises.
    pub(crate) fn invested_and_surplus(&self) -> (Vec<f64>, Vec<f64>) {
        let (inp, lay) = (&*self.inputs, &*self.layout);
        let mut money = vec![0.0; inp.n_provinces()];
        let mut surplus = money.clone();
        for (k, &a) in lay.accounts.pop.iter().enumerate() {
            money[inp.pops.province[k] as usize] += to_numeraire(self.ledger.money(a));
        }
        for (e, &i) in inp.enterprises.province.iter().enumerate() {
            money[i as usize] += self.wage_bill(e);
            surplus[i as usize] += self.base_surplus(e);
        }
        for (i, m) in money.iter_mut().enumerate() {
            *m *= lay.pigl[inp.country_of(i)].inv.iter().sum::<f64>();
        }
        (money, surplus)
    }

    /// Switches capital on now (#534) with one asset class: [`EconWorld::capital_orders`] from
    /// the steady state of ADR 0204 they sustain and the goods in stock for it, with `stages` Erlang stages of mean total time
    /// `mean_time` months, depreciation `delta` a month and a permit lag of `permit_lag` months.
    pub fn open_capital(&mut self, stages: usize, mean_time: f64, delta: f64, permit_lag: usize) {
        let (order, mix) = self.capital_orders();
        let own = self.own_cover(&order);
        self.capital = Some(crate::investment::Capital::steady_state(
            order,
            mix,
            &[crate::investment::Schedule {
                stages,
                mean_time,
                delta,
                permit_lag,
            }],
        ));
        self.capital.as_mut().expect("switched on above").own = own;
        self.grow_capital(vec![0.0; self.inputs.n_countries()]);
        self.stock_investment_goods();
    }

    /// Gives each enterprise the stock of traded goods that E3 has it hold for its investment (RFC 0629), `(COVER + L)`
    /// months of what its pipelines use, on top of what it holds for its output. Without it the first month's
    /// orders fill the whole stock at once.
    fn stock_investment_goods(&mut self) {
        let (inp, ng) = (&*self.inputs, self.inputs.n_goods());
        let capital = self.capital.as_ref().expect("capital on");
        let mut need = vec![0.0; ng];
        for (e, &i) in inp.enterprises.province.iter().enumerate() {
            capital.need(e, &mut need);
            let lead = &self.scratch.lead[i as usize * ng..];
            for (k, &n) in need.iter().enumerate().take(inp.goods.traded) {
                if n > 0.0 {
                    let stock = (crate::systems::COVER + lead[k]) * n;
                    self.ledger
                        .create(self.layout.accounts.enterprise[e], k, stock);
                }
            }
        }
    }

    /// Switches capital on now (#534) with one pipeline per enterprise and asset class, each
    /// class its goods and schedule (ADR 0204): each enterprise's
    /// [`EconWorld::capital_orders`] order is split over the classes by the cost of their goods
    /// in its mix at switch-on prices, each class's mix rescaled so a unit still costs a unit.
    /// Panics unless every good is in exactly one class.
    pub fn open_capital_classes(&mut self, classes: &[(Vec<usize>, crate::investment::Schedule)]) {
        let (order, mix) = self.capital_orders();
        let own = self.own_cover(&order);
        let (inp, ng) = (&*self.inputs, self.inputs.n_goods());
        let mut class_of = vec![usize::MAX; ng];
        for (a, (goods, _)) in classes.iter().enumerate() {
            for &g in goods {
                assert_eq!(class_of[g], usize::MAX, "good {g} in two asset classes");
                class_of[g] = a;
            }
        }
        assert!(
            class_of.iter().all(|&a| a != usize::MAX),
            "a good in no asset class"
        );
        let n = classes.len();
        let (mut orders, mut mixes) = (Vec::with_capacity(order.len() * n), Vec::new());
        for (e, (&o, m)) in order.iter().zip(&mix).enumerate() {
            let i = inp.enterprises.province[e] as usize;
            let price = &self.price_index[i * ng..(i + 1) * ng];
            for a in 0..n {
                let cost: f64 = (0..ng)
                    .filter(|&g| class_of[g] == a && m[g] > 0.0)
                    .map(|g| m[g] * price[g])
                    .sum();
                let part = (0..ng)
                    .map(|g| {
                        if class_of[g] == a && cost > 0.0 {
                            m[g] / cost
                        } else {
                            0.0
                        }
                    })
                    .collect();
                orders.push(if cost > 0.0 { o * cost } else { 0.0 });
                mixes.push(part);
            }
        }
        let schedules: Vec<_> = classes.iter().map(|(_, s)| *s).collect();
        self.capital = Some(crate::investment::Capital::steady_state(
            orders, mixes, &schedules,
        ));
        self.capital.as_mut().expect("switched on above").own = own;
        self.grow_capital(vec![0.0; self.inputs.n_countries()]);
        self.stock_investment_goods();
    }

    /// Switches growth of `rate` a year on (RFC 0681).
    pub fn open_growth(&mut self, rate: f64) {
        let was = self.paces();
        self.growth = Some(crate::growth::Growth::new(rate));
        self.grow_capital(was);
    }

    /// Has each country catch up from the pack's `econ_catch_up` (RFC 0691), or from `start`.
    pub fn open_catch_up(&mut self, start: &crate::catch_up::Start) {
        let was = self.paces();
        let labour = self.labour_shares();
        let people = crate::catch_up::human_capital(&self.schooling());
        self.catch_up = Some(crate::catch_up::CatchUp::new(start, labour, &people));
        self.grow_capital(was);
    }

    /// Has the sectors grow apart (RFC 0693). Returns whether they do: not where no good is farmed.
    pub fn open_sector_growth(&mut self) -> bool {
        let Some(recipes) = self.recipes() else {
            return false;
        };
        let was = self.paces();
        let countries = self.inputs.n_countries();
        self.sector_growth = Some(crate::sector_growth::SectorGrowth::new(recipes, countries));
        self.grow_capital(was);
        true
    }

    /// Has a layout just built, which knows only the opening's recipes, make its goods as they are made now.
    fn refit_recipes(&mut self) {
        self.refit_fuel();
        if self.sector_growth.is_some() || self.input_choice.is_some() {
            self.fit_recipes();
        }
    }

    /// The part of labour in what each country makes at the origin.
    fn labour_shares(&self) -> Vec<f64> {
        let inp = &*self.inputs;
        let mut sums = vec![[0.0; 2]; inp.n_countries()];
        for (e, (&i, &va)) in
            (inp.enterprises.province.iter().zip(&inp.enterprises.va0)).enumerate()
        {
            let of = &mut sums[inp.country_of(i as usize)];
            of[0] += inp.ent_s_l(e) * va;
            of[1] += va;
        }
        sums.iter().map(|[paid, made]| paid / made).collect()
    }

    /// The growth a year of what a worker makes in each country at the opening.
    pub(crate) fn paces(&self) -> Vec<f64> {
        let world = self.growth.map_or(0.0, |g| g.rate);
        let mut paces = vec![world; self.inputs.n_countries()];
        if let Some(c) = &self.catch_up {
            let people = crate::catch_up::human_capital(&self.schooling());
            (paces.iter_mut().enumerate()).for_each(|(k, p)| *p += c.yearly(k, &people));
        }
        if let Some(s) = &self.sector_growth {
            let (parts, size) = self.sector_parts(&s.recipes.sector);
            let (own, _) = crate::sector_growth::SectorGrowth::yearly(&parts, &size);
            paces.iter_mut().zip(own).for_each(|(p, x)| *p += x);
        }
        paces
    }

    /// Has capital, sized for countries that grow by `was` a year, be what the countries' growth now needs.
    fn grow_capital(&mut self, was: Vec<f64>) {
        let now = self.paces();
        if was == now {
            return;
        }
        let inp = &*self.inputs;
        let of = |by_country: Vec<f64>| -> Vec<f64> {
            let of = |&i: &u32| by_country[inp.country_of(i as usize)] / 12.0;
            inp.enterprises.province.iter().map(of).collect()
        };
        let (was, now) = (of(was), of(now));
        if let Some(capital) = &mut self.capital {
            capital.sustain_growth(&was, &now);
        }
    }

    /// Switches the 7.4 order rule on over capital switched on (RFC 0477): the orders now are
    /// its references O0, at each class's depreciation.
    pub fn open_investment_rule(&mut self) {
        let inp = &*self.inputs;
        let country = (0..inp.n_enterprises())
            .map(|e| inp.country_of(inp.enterprises.province[e] as usize) as u32)
            .collect();
        let c = self.capital.as_mut().expect("capital on");
        let delta: Vec<f64> = c.pipelines[..c.classes].iter().map(|p| p.delta()).collect();
        let mut rule = crate::investment_rule::OrderRule::new(
            c.order.clone(),
            country,
            inp.n_countries(),
            &delta,
        );
        let elasticity = &inp.countries.investment_elasticity;
        if !elasticity.is_empty() {
            rule.beta =
                crate::investment_rule::dispersions(crate::investment_rule::P11, elasticity);
        }
        c.rule = Some(rule);
    }

    /// Switches the government accounts (system 232) on, one per country; its rates are the
    /// reference rates of its spending (ADR 0972). Standing purchases
    /// it carries (ADR 0910), none or one per country and good, each at least 0, open the
    /// government buyers as [`EconWorld::set_final_demand`] does.
    pub fn with_fiscal(mut self, government: crate::fiscal::Government) -> EconWorld {
        self.open_fiscal(government);
        self
    }

    /// [`EconWorld::with_fiscal`] in place, for `section.fiscal`.
    pub(crate) fn open_fiscal(&mut self, mut government: crate::fiscal::Government) {
        use crate::fiscal::{SEIGNIORAGE, TARIFFS};
        assert_eq!(government.fiscal.len(), self.inputs.n_countries());
        let cells = self.inputs.n_countries() * self.inputs.n_goods();
        let purchases = &government.final_demand;
        assert!(
            purchases.is_empty() || purchases.len() == cells,
            "fiscal final demand of {} cells, not {cells}",
            purchases.len()
        );
        assert!(
            purchases.iter().all(|&x| x >= 0),
            "fiscal final demand below 0"
        );
        let unit = |x: f64| (0.0..=1.0).contains(&x);
        for f in &government.fiscal {
            assert!(unit(f.compliance), "fiscal compliance outside [0, 1]");
            for x in &f.instruments {
                assert!(
                    unit(x.rate) && unit(x.informality) && unit(x.capacity),
                    "fiscal rate, informality or capacity outside [0, 1]"
                );
            }
            // ADR 0870: the run measures trade taxes, and the central bank has no income yet
            for i in [TARIFFS, SEIGNIORAGE] {
                assert_eq!(
                    f.instruments[i].rate, 0.0,
                    "fiscal instrument {i} has no rate"
                );
            }
        }
        assert!(
            government.spending_share.len() == government.fiscal.len()
                && government.interest_rate.len() == government.fiscal.len(),
            "one set of spending shares and one interest rate per country"
        );
        assert!(
            government.interest_rate.iter().all(|r| r.is_finite()),
            "fiscal interest rate is not finite"
        );
        assert!(
            government.extractive.is_sorted_by(|a, b| a < b)
                && government
                    .extractive
                    .last()
                    .is_none_or(|&g| g < self.inputs.n_goods()),
            "extractive goods out of order or range"
        );
        assert_eq!(government.transfer.len(), government.fiscal.len());
        assert!(
            government.transfer.iter().all(|&x| x >= 0),
            "a monthly transfer below 0"
        );
        let rates = |f: &crate::fiscal::Fiscal| f.instruments.map(|x| x.rate);
        government.reference_rate = government.fiscal.iter().map(rates).collect();
        government.open_public_capital();
        if let Some(p) = &government.purchases {
            let n = government.fiscal.len();
            assert_eq!((p.share.len(), p.taken.len(), p.reserve.len()), (n, n, n));
            assert_eq!(p.per_head.len(), self.inputs.n_provinces());
        }
        let buys = government.buys();
        // with the section, as the banks' accounts are, so a world without it keeps its ledger (ADR 1095)
        government.debt_holders = open_wide_n(&mut self.ledger, government.fiscal.len());
        if let Some(cur) = &mut self.currencies {
            cur.of_account.extend(&cur.of_country);
        }
        self.fiscal = Some(government);
        if buys {
            self.open_government_buyers();
        }
    }

    /// Opens each country's `debt` in minor units, at least 0, on its government account against its debt holders' (ADR
    /// 0869), before the first tick with the fiscal system on.
    pub fn with_debt(mut self, debt: &[i64]) -> EconWorld {
        self.open_debt(debt);
        self
    }

    /// [`EconWorld::with_debt`] in place.
    pub(crate) fn open_debt(&mut self, debt: &[i64]) {
        let holders = &(self.fiscal.as_ref())
            .expect("a debt needs the fiscal system on first")
            .debt_holders;
        assert!(
            self.scratch.fiscal.opening.is_empty(),
            "the debt opens before the first tick"
        );
        assert_eq!(debt.len(), holders.len(), "one debt per country");
        for ((&d, &gov), &to) in debt
            .iter()
            .zip(&self.layout.accounts.government)
            .zip(holders)
        {
            assert!(d >= 0, "a debt below 0");
            if d > 0 {
                self.ledger.transfer(GOV_DEBT, gov, to, d);
            }
        }
    }

    /// What `section.fiscal` had to say of its start: each clamp, published rate left unused and
    /// trade-tax gap (ADR 0884). Empty on a restored world.
    pub fn start_notes(&self) -> &[String] {
        &self.scratch.notes
    }
    /// Switches the currency layer on (ADR 0228, RFC 0366): `of_country` is each country's
    /// currency index, dense from 0, shared by union members. Every rate stays 1 and nothing
    /// real changes; the currency accounts open after every existing one.
    pub fn with_currencies(mut self, of_country: Vec<u32>) -> EconWorld {
        self.open_currencies(of_country);
        self
    }

    /// [`EconWorld::with_currencies`] in place, for `section.currencies` (ADR 0527).
    pub(crate) fn open_currencies(&mut self, of_country: Vec<u32>) {
        let inp = Arc::clone(&self.inputs);
        assert_eq!(of_country.len(), inp.n_countries());
        let countries = self.countries_of_holders();
        self.currencies = Some(crate::currency::Currencies::open(
            &mut self.ledger,
            &self.layout.accounts,
            of_country,
            &inp.base_gdp(),
            &inp.network.gateway_country,
            &countries,
        ));
        self.rebase_price_level();
    }

    /// Switches firm entry and exit (system 244) on, every cell at its base (`section.entry_exit`). A
    /// traded manufacturing good's scale elasticity is P221 over its trade elasticity; the others' is 0.
    pub fn open_entry_exit(&mut self) {
        let inp = &*self.inputs;
        let scale = (inp.enterprises.good.iter())
            .map(|&g| {
                let g = usize::from(g);
                if g < inp.goods.traded && inp.goods.group[g] == 1 {
                    crate::entry_exit::SCALE / self.kernel.theta(g)
                } else {
                    0.0
                }
            })
            .collect();
        self.firms = Some(crate::entry_exit::Firms::new(
            scale,
            crate::entry_exit::GAIN,
            inp.n_countries(),
        ));
    }

    /// Switches house prices and home building (system 236) on over the order rule, every province at its base
    /// (`section.housing`, RFC 0611). `services` is the good whose enterprises own the homes: the part of a
    /// country's orders for their structures that is homes makes home building [`DWELLINGS`] of its GDP, at most all of them.
    ///
    /// [`DWELLINGS`]: crate::housing::DWELLINGS
    pub fn open_housing(&mut self, services: usize) {
        let inp = &*self.inputs;
        let c = self.capital.as_ref().expect("capital on");
        let rule = c.rule.as_ref().expect("the order rule on");
        let nc = inp.n_countries();
        let (mut gdp, mut orders) = (vec![0.0; nc], vec![0.0; nc]);
        for (e, &i) in inp.enterprises.province.iter().enumerate() {
            let k = inp.country_of(i as usize);
            gdp[k] += inp.enterprises.va0[e];
            if usize::from(inp.enterprises.good[e]) == services {
                orders[k] += rule.reference[e * c.classes];
            }
        }
        let share = (0..inp.n_provinces())
            .map(|i| {
                let k = inp.country_of(i);
                if orders[k] > 0.0 {
                    (crate::housing::DWELLINGS * gdp[k] / orders[k]).min(1.0)
                } else {
                    0.0
                }
            })
            .collect();
        self.housing = Some(crate::housing::Housing::new(services, share));
        self.open_mortgages();
    }

    /// Switches risk appetite (system 238) on at its average (`section.risk_appetite`, RFC 0620). Its centre is the country
    /// with the largest value added at the base.
    pub fn open_risk_appetite(&mut self) {
        let inp = &*self.inputs;
        let mut gdp = vec![0.0; inp.n_countries()];
        for (e, &i) in inp.enterprises.province.iter().enumerate() {
            gdp[inp.country_of(i as usize)] += inp.enterprises.va0[e];
        }
        let centre = (0..gdp.len())
            .rev()
            .max_by(|&a, &b| gdp[a].total_cmp(&gdp[b]))
            .expect("a country");
        self.risk = Some(crate::risk::Risk::new(centre));
    }

    /// Opens the mortgages of 2000 in the books of the banks once housing is on too (RFC 0612): a country's go to its
    /// provinces with pops by base value added. They are the debt that the homes there are carry at the base, and no balance moves.
    fn open_mortgages(&mut self) {
        let (Some(banks), Some(_)) = (&mut self.banks, &self.housing) else {
            return;
        };
        let inp = &*self.inputs;
        let n = inp.n_provinces();
        let gdp = inp.base_gdp();
        let mut value = vec![0.0; n];
        for (&i, &va) in (inp.enterprises.province.iter()).zip(&inp.enterprises.va0) {
            if !self.layout.pops(i as usize).is_empty() {
                value[i as usize] += va;
            }
        }
        let mut debt = vec![0i64; n];
        let mut parts = Vec::new();
        for (c, book) in banks.books.iter_mut().enumerate() {
            let Some(book) = book else { continue };
            let mine: Vec<usize> = (0..n).filter(|&i| inp.country_of(i) == c).collect();
            let total = i128::from(to_minor(book.mortgage_share * 12.0 * gdp[c]));
            crate::systems::split(total, mine.iter().map(|&i| value[i]), &mut parts);
            for (&i, &part) in mine.iter().zip(&parts) {
                debt[i] = part;
            }
            book.open_mortgages(total);
        }
        banks.homes = crate::banks::Mortgages {
            pledged: debt.clone(),
            debt,
            fall: vec![0.0; n],
            ratio: Vec::new(),
        };
    }

    /// Opens the banks of every country `start` has 2000 balance sheets for (RFC 0589, `section.banks`).
    /// A country's loans go to its enterprises by base gross operating surplus, which pays the
    /// interest. The accounts open empty, so no balance moves.
    pub fn open_banks(&mut self, start: &[Option<crate::banks::CountryBanks>]) {
        use crate::banks::{Banks, Book};
        let inp = Arc::clone(&self.inputs);
        let nc = inp.n_countries();
        assert_eq!(start.len(), nc);
        let country = |e: usize| inp.country_of(inp.enterprises.province[e] as usize);
        let surplus: Vec<f64> = (0..inp.n_enterprises())
            .map(|e| inp.enterprises.va0[e] * (1.0 - inp.ent_s_l(e)))
            .collect();
        let mut borrowers = vec![Vec::new(); nc];
        for e in 0..inp.n_enterprises() {
            borrowers[country(e)].push(e);
        }
        let gdp = inp.base_gdp();
        let mut loans = vec![0i64; inp.n_enterprises()];
        let mut parts = Vec::new();
        let books = (start.iter().zip(&borrowers).zip(&gdp))
            .map(|((start, borrowers), gdp)| {
                let start = start.as_ref().filter(|_| !borrowers.is_empty())?;
                assert!(start.is_valid(), "an archetype row out of range");
                let total = i128::from(to_minor(start.loans * 12.0 * gdp));
                crate::systems::split(total, borrowers.iter().map(|&e| surplus[e]), &mut parts);
                for (&e, &part) in borrowers.iter().zip(&parts) {
                    loans[e] = part;
                }
                let mut book = Book::open(start.archetypes, total);
                book.mortgage_share = start.mortgages;
                Some(book)
            })
            .collect();
        let account = open_wide_n(&mut self.ledger, nc);
        if let Some(cur) = &mut self.currencies {
            cur.of_account.extend(&cur.of_country);
        }
        self.banks = Some(Banks {
            account,
            books,
            loans,
            leverage: Vec::new(),
            real_rate: Vec::new(),
            uncovered: Vec::new(),
            withheld: Vec::new(),
            squeeze: Vec::new(),
            homes: crate::banks::Mortgages::default(),
        });
        self.open_mortgages();
    }

    /// The country of each pop, enterprise and province.
    pub(super) fn countries_of_holders(&self) -> crate::currency::CountryOf {
        let inp = &self.inputs;
        crate::currency::CountryOf {
            pop: (0..inp.n_pops())
                .map(|k| inp.country_of(inp.pops.province[k] as usize))
                .collect(),
            enterprise: (0..inp.n_enterprises())
                .map(|e| inp.country_of(inp.enterprises.province[e] as usize))
                .collect(),
            province: (0..inp.n_provinces()).map(|i| inp.country_of(i)).collect(),
            bank: self
                .banks
                .as_ref()
                .map_or(Vec::new(), |b| b.account.clone()),
            debt_holders: (self.fiscal.iter())
                .flat_map(|g| g.debt_holders.iter().copied())
                .collect(),
        }
    }

    /// Per ledger account, the country that owns it, for an entry's conversion.
    fn entry_owners(&self) -> Vec<Option<usize>> {
        let holders = self.countries_of_holders();
        crate::currency::account_countries(
            self.ledger.n_accounts(),
            &self.layout.accounts,
            &self.inputs.network.gateway_country,
            &holders,
        )
    }

    /// Whether `country`'s entry into `host`'s currency converts within range (RFC 0482): both
    /// rates finite and positive, every converted balance within its account's kind and every
    /// mint and receiving account within its own, and the restated integer amounts within their
    /// types ([`Self::local_amounts_fit`]). A refused entry changes nothing. Needs the currency
    /// layer and two different currencies.
    pub fn union_entry_fits(&self, country: usize, host: usize) -> bool {
        let cur = self.currencies.as_ref().expect("an entry needs currencies");
        let (x, u) = (
            cur.of_country[country] as usize,
            cur.of_country[host] as usize,
        );
        let (ex, eu) = (cur.e[x], cur.e[u]);
        if !(ex.is_finite() && ex > 0.0 && eu.is_finite() && eu > 0.0) {
            return false;
        }
        if ex != eu && !self.local_amounts_fit(country, ex, eu) {
            return false;
        }
        let l = &self.ledger;
        let fits = |a: AccountId, v: Option<i128>| {
            v.is_some_and(|v| l.is_wide(a) || i64::try_from(v).is_ok())
        };
        let (mut out_x, mut in_u) = (Some(0i128), Some(0i128));
        for (a, _) in (self.entry_owners().iter().enumerate()).filter(|(_, o)| **o == Some(country))
        {
            let a = AccountId(a as u32);
            let b = l.money_wide(a);
            let got = cur.convert_wide(x, u, b);
            if !fits(a, got) {
                return false;
            }
            out_x = out_x.and_then(|s| s.checked_add(b));
            in_u = in_u.and_then(|s| s.checked_add(got?));
        }
        let mint_x = out_x.and_then(|s| l.money_wide(cur.mint[x]).checked_add(s));
        let mint_u = in_u.and_then(|s| l.money_wide(cur.mint[u]).checked_sub(s));
        if !fits(cur.mint[x], mint_x) || !fits(cur.mint[u], mint_u) {
            return false;
        }
        let retires = cur.of_country.iter().filter(|&&c| c as usize == x).count() == 1;
        if retires {
            let q = l.money_wide(cur.financier[x]);
            let got = cur.convert_wide(x, u, q);
            let fin = got.and_then(|g| l.money_wide(cur.financier[u]).checked_add(g));
            let mint = got.and_then(|g| mint_u?.checked_sub(g));
            let into = if u as u32 == cur.numeraire {
                cur.financier[u]
            } else {
                cur.reserve[u]
            };
            let reserve = l.money_wide(cur.reserve[x]);
            let base = if into == cur.financier[u] {
                fin
            } else {
                Some(l.money_wide(into))
            };
            let gains = base.and_then(|b| b.checked_add(reserve));
            if !fits(cur.financier[u], fin) || !fits(cur.mint[u], mint) || !fits(into, gains) {
                return false;
            }
        }
        true
    }

    /// Country `country` enters the currency of country `host` at this tick boundary (RFC
    /// 0472, ADRs 0673 to 0676): at a cross rate r = e_X / e_U other than 1, every level in its
    /// local unit is first restated at r (RFC 0482, ADRs 0712 and 0713); its accounts convert
    /// onto the host's currency U
    /// ([`crate::currency::Currencies::enter`]); its central bank leaves policy and follows U's
    /// bank, or the root of U's bank's follower chain. Its old regime and neutral-rate filter pass
    /// to its heir, the next bank of X if X carries on and U's bank if X retires, when the heir
    /// anchored on it; every other bank that pegged to or followed it re-points to the heir. The
    /// last index of U, and of the
    /// entrant's old currency X if it carries on, and U's money anchor I0 and M0 are re-taken
    /// at the current prices on the new membership. Needs the currency layer; the caller
    /// checks the countries ([`crate::edit`]) and the conversions ([`Self::union_entry_fits`]).
    pub fn enter_union(&mut self, country: usize, host: usize) {
        use crate::monetary::Regime;
        let owner = self.entry_owners();
        let cur = self.currencies.as_ref().expect("an entry needs currencies");
        let (from, to) = (cur.of_country[country], cur.of_country[host]);
        let (ex, eu) = (cur.e[from as usize], cur.e[to as usize]);
        let before = self
            .monetary
            .clone()
            .map(|p| (p, crate::systems::observe_areas(self)));
        if ex != eu {
            self.restate_local(country, ex, eu);
        }
        let cur = self.currencies.as_mut().expect("checked");
        let (x, retired) = cur.enter(
            &mut self.ledger,
            &owner,
            &self.inputs.base_gdp(),
            country,
            host,
        );
        let u = cur.of_country[country] as usize;
        if let Some(p) = &mut self.export_prices {
            p.enter(country, [from, to], |k| cur.e[k as usize] / eu, retired);
        }
        let bank_u = cur.bank[u] as usize;
        let heir = if retired {
            bank_u
        } else {
            cur.bank[x] as usize
        };
        if let Some(policy) = &mut self.monetary {
            let inherits = matches!(
                policy.banks[heir].regime,
                Regime::Follower { anchor } | Regime::HardPeg { anchor, .. } if anchor == country
            );
            if inherits && !policy.hlw.is_empty() {
                policy.hlw.swap(country, heir);
            }
            policy.hand_on_pegs(country, heir, if retired { ex / eu } else { 1.0 });
            let banks = &mut policy.banks;
            let prior = banks[country].regime;
            for (k, b) in banks.iter_mut().enumerate() {
                b.regime = match b.regime {
                    _ if k == country => continue,
                    _ if k == heir && inherits => prior,
                    Regime::Follower { anchor } if anchor == country => {
                        Regime::Follower { anchor: heir }
                    }
                    Regime::HardPeg { anchor, fallback } if anchor == country => Regime::HardPeg {
                        anchor: heir,
                        fallback,
                    },
                    r => r,
                };
            }
            let mut anchor = bank_u;
            for _ in 0..banks.len() {
                match banks[anchor].regime {
                    Regime::Follower { anchor: a } if a != country => anchor = a,
                    _ => break,
                }
            }
            banks[country].regime = Regime::Follower { anchor };
        }
        let moved: Vec<usize> = std::iter::once(u).chain((!retired).then_some(x)).collect();
        let index = self.area_price_index();
        let cur = self.currencies.as_mut().expect("checked");
        for &a in &moved {
            cur.retake_level(a, index[a]);
        }
        crate::systems::retake_money_anchor(self, &moved);
        if let Some((prior, seen)) = before {
            let now = crate::systems::observe_areas(self);
            let cur = self.currencies.as_ref().expect("checked");
            let policy = self.monetary.as_mut().expect("checked");
            for (k, &a) in cur.of_country.iter().enumerate() {
                if moved.contains(&(a as usize)) {
                    policy.retake(
                        k,
                        &prior,
                        now.level[k] / seen.level[k],
                        now.output[k] / seen.output[k],
                    );
                }
            }
        }
    }

    /// Endows country `country`'s central bank with `amount` minor units of numeraire money as
    /// foreign reserves, issued by the numeraire's mint into its currency's reserve account
    /// under [`RESERVES`] (RFC 0454). Needs the currency layer; the numeraire holds none of its
    /// own, and a union's members share their anchor's account.
    pub fn with_reserves(mut self, country: usize, amount: i64) -> EconWorld {
        self.endow_reserves(country, amount);
        self
    }

    /// [`EconWorld::with_reserves`] in place, before the first tick and before a
    /// [`crate::sfc::LedgerView`] is made: the view reads a tick's flows from its journal, which
    /// each tick clears at its start, so an endowment between ticks would not close its
    /// matrices.
    pub fn endow_reserves(&mut self, country: usize, amount: i64) {
        let cur = self.currencies.as_ref().expect("reserves need currencies");
        let c = cur.of_country[country];
        assert_ne!(
            c, cur.numeraire,
            "the numeraire holds no reserves of its own"
        );
        assert!(amount >= 0, "reserves are an asset");
        let (from, to) = (cur.mint[cur.numeraire as usize], cur.reserve[c as usize]);
        self.ledger.transfer(RESERVES, from, to, amount);
    }

    /// Switches the exchange-rate rule of system 231 on (ADR 0228, ADRs 0403 to 0407): `gamma`
    /// is P184, `half_life` P185 in months. Needs the currency layer. P184 is scaled each tick
    /// by Y_c(t), the area's annual potential output at posted prices
    /// ([`crate::fx::nominal_output`], RFC 0498); at the data state that is 12 times the monthly
    /// value added of the currency's countries.
    pub fn with_fx(mut self, gamma: f64, half_life: f64) -> EconWorld {
        if let Err(c) = self.open_fx(gamma, half_life) {
            panic!("currency {c} has no output");
        }
        self
    }

    /// [`EconWorld::with_fx`] in place, for `section.fx` (ADR 0527). A currency whose countries
    /// have no value added has no Y_c to scale P184 by, and is refused by its index.
    pub(crate) fn open_fx(&mut self, gamma: f64, half_life: f64) -> Result<(), u32> {
        assert!(
            gamma >= 0.0 && half_life > 0.0,
            "fx parameters out of range"
        );
        assert!(self.currencies.is_some(), "with_fx needs currencies");
        let y = crate::fx::nominal_output(self);
        let cur = self.currencies.as_mut().expect("checked");
        if let Some(c) = (0..y.len()).find(|&c| !cur.retired[c] && !crate::fx::is_scale(y[c])) {
            return Err(c as u32);
        }
        cur.fx = Some(crate::currency::Fx {
            gamma,
            decay: 1.0 - libm::exp2(-1.0 / half_life),
            base: cur.price_level.clone(),
        });
        Ok(())
    }

    /// The 2000 data state of [`EconWorld::new`] on a world fresh from its accounts.
    fn start_data_state(&mut self) {
        let ng = self.inputs.n_goods();
        let (inp, lay) = (Arc::clone(&self.inputs), Arc::clone(&self.layout));
        let (inp, lay) = (&*inp, &*lay);
        let accounts = &lay.accounts;
        // one month of base dividends, minted: the national profit pool now, wages at E2
        let pool = base_profit_pool(inp);
        for k in 0..inp.n_pops() {
            let i = inp.pops.province[k] as usize;
            let dividends = lay.dividend[k] * pool[inp.country_of(i)];
            self.ledger
                .transfer(MINT, accounts.mint, accounts.pop[k], to_minor(dividends));
        }
        // local goods at the country's price level p_c (ADR 0098), traded goods at 1
        for i in 0..inp.n_provinces() {
            for g in inp.goods.traded..ng {
                self.markets.price[i * ng + g] = inp.data_state_price(i, g);
            }
        }
        self.refresh_price_index();
        // input stocks at E3's order-up-to level, (1 + COVER + L_k) months of base use with
        // L_k the lead at these prices (0 for local goods) and Y0 = A VA0 / a_VA, nothing in
        // flight: the inventory position of the steady state (RFC 0513)
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / lay.a_va[e];
            for k in 0..ng {
                let target = 1.0 + crate::systems::COVER + self.scratch.lead[i * ng + k];
                let q = target * lay.coef[e][k] * y0;
                if q > 0.0 {
                    self.ledger.create(accounts.enterprise[e], k, q);
                }
            }
        }
        self.rebase_price_level();
        self.stock_base_output();
    }

    /// The calibrated steady state at the start of a tick (ADR 0089, stage 5), on a world
    /// fresh from its accounts: posted prices, the last D, Q and sales, merchant and input
    /// stocks, the goods in flight, each pop's money and last income, each enterprise's last
    /// output, sales and profit; wages w0, employment L0 and unemployment u* as in the data
    /// state; buyer prices refreshed at the posted prices, pi^e = 0.
    fn start_steady(&mut self, s: &Steady) {
        let (ng, nt) = (self.inputs.n_goods(), self.inputs.goods.traded);
        let (inp, lay) = (Arc::clone(&self.inputs), Arc::clone(&self.layout));
        let (inp, lay) = (&*inp, &*lay);
        let acc = &lay.accounts;
        let m = &mut self.markets;
        m.price.copy_from_slice(&s.price);
        m.supply.copy_from_slice(&s.supply);
        m.demand.copy_from_slice(&s.demand);
        m.demand_int.copy_from_slice(&s.demand_int);
        m.demand_hh.copy_from_slice(&s.demand_hh);
        m.sales.copy_from_slice(&s.sales);
        for (cell, &stock) in s.inventory.iter().enumerate() {
            let held = if m.active[cell] && cell % ng < nt {
                stock
            } else {
                0.0
            };
            m.inventory[cell] = held;
            if held > 0.0 {
                self.ledger.create(acc.market[cell / ng], cell % ng, held);
            }
        }
        for e in 0..inp.n_enterprises() {
            for (k, &stock) in s.stock[e].iter().enumerate() {
                if stock > 0.0 {
                    self.ledger.create(acc.enterprise[e], k, stock);
                }
            }
        }
        let mut in_flight = vec![0.0; inp.n_goods()];
        for &(buyer, g, ahead, units) in &s.pipeline {
            let g = usize::from(g);
            self.pipeline
                .push(usize::from(ahead), buyer as usize, g, units);
            in_flight[g] += units;
        }
        for (g, &units) in in_flight.iter().enumerate() {
            if units > 0.0 {
                self.ledger.create(acc.transit[g], g, units);
            }
        }
        for k in 0..inp.n_pops() {
            self.ledger
                .transfer(MINT, acc.mint, acc.pop[k], to_minor(s.money[k]));
        }
        self.income.copy_from_slice(&s.income);
        self.output.copy_from_slice(&s.output);
        self.sales.copy_from_slice(&s.ent_sales);
        self.profit.copy_from_slice(&s.profit);
        self.refresh_price_index();
        self.rebase_price_level();
    }

    /// Moves a world at the start of a tick off its state, for V1 from a perturbed steady
    /// state (ADR 0089, Tests): every active posted price, every wage, and every positive
    /// input stock and merchant stock times its own factor 1 + size (2u - 1), u uniform from
    /// one Philox stream of `seed`, drawn in that order (cells, provinces, enterprise by
    /// good, cells). Stocks are created or destroyed in the ledger; buyer prices and the price
    /// level follow the new prices, pi^e is kept. Returns the factors in drawing order.
    pub fn perturb(&mut self, seed: u64, size: f64) -> Vec<f64> {
        let ng = self.inputs.n_goods();
        use ceteris_core::entity::{EntityId, Kind};
        use ceteris_core::schedule::SystemId;
        let mut stream = Seed(seed).stream(0, SystemId::OFF_TICK, Kind(0), EntityId(0));
        let mut factors = Vec::new();
        let mut draw = || {
            let f = 1.0 + size * (2.0 * stream.uniform() - 1.0);
            factors.push(f);
            f
        };
        let lay = Arc::clone(&self.layout);
        let acc = &lay.accounts;
        for c in 0..self.markets.price.len() {
            if self.markets.active[c] {
                self.markets.price[c] *= draw();
            }
        }
        for w in &mut self.wage {
            *w *= draw();
        }
        for &account in &acc.enterprise {
            for k in 0..ng {
                let held = self.ledger.goods(account, k);
                if held > 0.0 {
                    adjust_stock(&mut self.ledger, account, k, held * (draw() - 1.0));
                }
            }
        }
        for c in 0..self.markets.inventory.len() {
            let held = self.markets.inventory[c];
            if held > 0.0 {
                let change = held * (draw() - 1.0);
                self.markets.inventory[c] += change;
                adjust_stock(&mut self.ledger, acc.market[c / ng], c % ng, change);
            }
        }
        self.refresh_price_index();
        self.rebase_price_level();
        factors
    }

    /// Money issued by the mint, numeraire units (the M of the money anchor, ADR 0338).
    pub fn money_issued(&self) -> f64 {
        -to_numeraire_wide(self.ledger.money_wide(self.layout.accounts.mint))
    }

    /// Origin inventories of the data state at coverage times the origin's own base output
    /// of the good, s_g Y0 with Y0 = A VA0 / a_VA, at every active traded cell; local goods
    /// hold none.
    fn stock_base_output(&mut self) {
        let (inp, lay) = (Arc::clone(&self.inputs), Arc::clone(&self.layout));
        let (inp, lay) = (&*inp, &*lay);
        let ng = inp.n_goods();
        for e in 0..inp.n_enterprises() {
            let (o, g) = (
                inp.enterprises.province[e] as usize,
                usize::from(inp.enterprises.good[e]),
            );
            let y0 = inp.enterprises.a[e] * inp.enterprises.va0[e] / lay.a_va[e];
            let stock = self.trade.coverage[g] * y0;
            if inp.goods.is_traded(g) && self.markets.active[o * ng + g] && stock > 0.0 {
                self.markets.inventory[o * ng + g] += stock;
                self.ledger.create(lay.accounts.market[o], g, stock);
            }
        }
    }

    /// Sets every crossing's transit lag to `lag` months (`Kernel::set_crossing_lags`), on
    /// a world with nothing in flight. Lags only time deliveries, so steady states stay;
    /// for nesting tests and stability studies. The lags are not in the static digest:
    /// snapshots restore only through this world, which shares its kernel.
    pub fn set_crossing_lags(&mut self, lag: u8) {
        let empty = (0..self.inputs.n_goods()).all(|g| self.pipeline.in_flight(g) == 0.0);
        assert!(
            empty,
            "crossing lags change only on a world with nothing in flight"
        );
        Arc::make_mut(&mut self.target).set_crossing_lags(lag);
        if self.trade.partial_adjustment() {
            Arc::make_mut(&mut self.kernel).set_crossing_lags(lag);
        } else {
            self.kernel = Arc::clone(&self.target);
        }
    }

    /// Replaces the trade network (system T0 of the trade SPEC: the kernel follows the graph
    /// version), for example after a chokepoint closes: the inputs `Arc` gets a copy of the
    /// inputs with `network`, the kernel is rebuilt from it and the static digest follows.
    /// Called between ticks; the buyer prices of the last E3 stand until the next E3 sources
    /// over the new kernel, and goods already in flight arrive as scheduled, so the same
    /// network leaves the run unchanged. The network must keep the provinces and gateways,
    /// whose accounts are open. The price gains stay those of the calibration (ADR 0263, As
    /// built), as the coefficients and Gamma do: J needs the calibrated spending, which a run
    /// does not have. Snapshots name the network by its digest; the run keeps every network
    /// it has had, so a restore returns to the one its snapshot names. Crossing lags set by
    /// [`EconWorld::set_crossing_lags`] do not carry over to the new kernel.
    pub fn set_network(&mut self, network: Network) {
        let old = &self.inputs.network;
        assert!(
            network.province_country == old.province_country
                && network.gateway_country == old.gateway_country,
            "a new network must keep the provinces and gateways"
        );
        let digest = network_digest(&network);
        if !self.networks.iter().any(|(d, _)| *d == digest) {
            Arc::make_mut(&mut self.networks).push((digest, Arc::new(network.clone())));
        }
        let mut inputs = (*self.inputs).clone();
        inputs.network = network;
        self.configure(
            Arc::new(inputs),
            digest,
            self.params.clone(),
            self.trade.clone(),
        );
    }

    /// Closes the chokepoints that `closed` names and opens every other (RFC 0679), between ticks or at the end of one:
    /// [`EconWorld::set_network`] with the network that is left, or the run's first one when all are open.
    ///
    /// # Panics
    ///
    /// Unless `section.chokepoints` is on.
    pub fn close_chokepoints(&mut self, closed: Vec<bool>) {
        let network = if closed.contains(&true) {
            let all = self.inputs.chokepoints.as_ref();
            all.expect("the section's graph")
                .network(&self.inputs, &closed)
        } else {
            Network::clone(&self.networks[0].1)
        };
        self.set_network(network);
        let state = self.chokepoints.as_mut();
        state.expect("section.chokepoints is on").closed = closed;
    }

    /// Replaces the applied tariffs between ticks, an ex-post policy edit: the kernel is
    /// rebuilt as in [`EconWorld::set_network`] and the digest follows.
    pub fn set_wedges(&mut self, wedges: ceteris_trade::network::Wedges) {
        let mut inputs = (*self.inputs).clone();
        inputs.wedges = wedges;
        self.configure(
            Arc::new(inputs),
            self.network_digest,
            self.params.clone(),
            self.trade.clone(),
        );
    }

    /// Replaces every country's household PIGL weights between ticks, a demand-shift edit (ADR
    /// 0422): they become the inputs' calibrated weights (`Countries::pigl`), so a later
    /// parameter edit rebuilds the layout from them, and the layout is rebuilt now.
    pub fn set_household_weights(&mut self, weights: Vec<PiglWeights>) {
        if self.demand_base.is_none() {
            self.demand_base = Some(self.inputs.countries.pigl.clone());
        }
        self.put_household_weights(Some(weights));
    }

    pub(super) fn put_household_weights(&mut self, weights: Option<Vec<PiglWeights>>) {
        let mut inputs = (*self.inputs).clone();
        inputs.countries.pigl = weights;
        let inputs = Arc::new(inputs);
        let accounts = self.layout.accounts.clone();
        self.layout = Arc::new(Layout::build(&inputs, &self.params, &self.trade, accounts));
        self.refit_recipes();
        if self.stocked_prices {
            self.fit_stock_gains();
        }
        self.set_essentials(self.essentials.is_some());
        self.configure(
            inputs,
            self.network_digest,
            self.params.clone(),
            self.trade.clone(),
        );
    }

    /// Sets `country`'s standing purchase of `good` to `minor` units a month from this tick
    /// (ADR 0910), opening the pipeline's government buyers at the first nonzero one. Needs the
    /// fiscal system; the caller has checked the indices and the amount.
    pub fn set_final_demand(&mut self, country: usize, good: usize, minor: i64) {
        let (nc, ng) = (self.inputs.n_countries(), self.inputs.n_goods());
        let g = self
            .fiscal
            .as_mut()
            .expect("final demand needs the fiscal system");
        if g.final_demand.is_empty() {
            g.final_demand = vec![0; nc * ng];
        }
        g.final_demand[country * ng + good] = minor;
        if minor > 0 {
            self.open_government_buyers();
        }
    }

    /// Opens the pipeline's government buyers of ADR 0910, one per province, and their rows of
    /// the delivery scratch, unless they are open.
    fn open_government_buyers(&mut self) {
        if !self.government_buyers() {
            let (np, ng) = (self.inputs.n_provinces(), self.inputs.n_goods());
            self.pipeline.add_buyers(np);
            self.scratch.due.resize(self.pipeline.n_buyers() * ng, 0.0);
        }
    }

    /// Every pi^e at 0, under fixed prices (ADR 0911): the world's, each currency area's and
    /// each storing origin market's, which nothing updates while the switch is on.
    pub fn hold_expected_inflation(&mut self) {
        self.expected_inflation = 0.0;
        if let Some(c) = &mut self.currencies {
            c.expected_inflation.fill(0.0);
        }
        self.markets.expectation.fill(0.0);
    }

    /// Sets the merchant stock of `good` at `province`'s market between ticks, an inventory
    /// edit (ADR 0423); the units added or removed are created or destroyed in the ledger, so
    /// the goods identity closes.
    pub fn set_stock(&mut self, province: usize, good: usize, stock: f64) {
        let cell = province * self.inputs.n_goods() + good;
        let change = stock - self.markets.inventory[cell];
        self.markets.inventory[cell] = stock;
        let account = self.layout.accounts.market[province];
        adjust_stock(&mut self.ledger, account, good, change);
    }

    /// Replaces the economic parameters between ticks, an ex-post intervention: the layout
    /// is rebuilt under them and the dynamic state stands. A structural change (see
    /// [`structural_digest`]) moves a calibrated world off its steady state, the PIGL
    /// parameters too, since the calibrated weights were inverted at the defaults.
    pub fn set_params(&mut self, params: EconParams) {
        self.configure(
            Arc::clone(&self.inputs),
            self.network_digest,
            params,
            self.trade.clone(),
        );
    }

    /// [`EconWorld::set_params`], returning the block whose limits fail under `params` instead of
    /// panicking; the world is unchanged then.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the new parameters ([`BlockError`]).
    pub fn try_set_params(&mut self, params: EconParams) -> Result<(), BlockError> {
        check_run_limits(&self.inputs, &params, &self.trade)?;
        self.set_params(params);
        Ok(())
    }

    /// Scales each gain of the price rule as the run applies it by its factor in `k` (#1193):
    /// the rule's parameter and its cap by the same factor, nothing measured again, so a gain
    /// min(p, c) runs at k min(p, c) and every gain `k` leaves at 1 is held. The radius
    /// diagnostic's term shares, ablations and tick-length check step this world; a run edits
    /// its parameters with [`EconWorld::set_trade_params`], which measures the caps again.
    pub fn scale_price_gains(&mut self, k: &GainScale) {
        // a factor of 0 zeros the gain where its cap is infinite
        let times = |x: f64, f: f64| if f == 0.0 { 0.0 } else { x * f };
        let lay = Arc::make_mut(&mut self.layout);
        for g in &mut lay.price_gain {
            *g = times(*g, k.flow);
        }
        for g in &mut lay.inventory_gain {
            *g = times(*g, k.stock);
        }
        for (i, g) in lay.anchor_gain_cap.iter_mut().enumerate() {
            let f = if self.markets.is_traded(i) {
                k.origin_traded
            } else {
                k.origin_local
            };
            *g = times(*g, f);
        }
        for g in &mut lay.good_gain_cap {
            *g = times(*g, k.good_level);
        }
        lay.nominal_gain = times(lay.nominal_gain, k.nominal);
        let t = &mut self.trade;
        t.kappa1 = times(t.kappa1, k.flow);
        t.kappa2 = times(t.kappa2, k.stock);
        if let Some(a) = &mut t.anchor {
            a.kappa_r_traded = times(a.kappa_r_traded, k.origin_traded);
            a.kappa_r_local = times(a.kappa_r_local, k.origin_local);
            a.kappa_b = times(a.kappa_b, k.good_level);
            a.kappa_m = times(a.kappa_m, k.nominal);
        }
    }

    /// Replaces the trade parameters between ticks, an ex-post intervention as
    /// [`EconWorld::set_params`]; the kernel is rebuilt under them. Panics on parameters for
    /// other goods or an invalid storage set ([`TradeParams::check_storage`]).
    pub fn set_trade_params(&mut self, trade: TradeParams) {
        assert_eq!(
            trade.goods, self.inputs.goods,
            "the trade parameters are for other goods than the inputs"
        );
        trade.check_storage().unwrap_or_else(|e| panic!("{e}"));
        self.configure(
            Arc::clone(&self.inputs),
            self.network_digest,
            self.params.clone(),
            trade,
        );
    }

    /// [`EconWorld::set_trade_params`], returning the block whose limits fail under `trade`
    /// instead of panicking; the world is unchanged then. The other panics of
    /// `set_trade_params` stand.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the new parameters ([`BlockError`]).
    pub fn try_set_trade_params(&mut self, trade: TradeParams) -> Result<(), BlockError> {
        check_run_limits(&self.inputs, &self.params, &trade)?;
        self.set_trade_params(trade);
        Ok(())
    }

    /// [`EconWorld::set_params`] and [`EconWorld::set_trade_params`] together, the limits checked
    /// at both new parameter sets at once: neither is applied where they fail.
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the new parameters ([`BlockError`]).
    pub fn try_set_all_params(
        &mut self,
        params: EconParams,
        trade: TradeParams,
    ) -> Result<(), BlockError> {
        check_run_limits(&self.inputs, &params, &trade)?;
        if params != self.params {
            self.set_params(params);
        }
        if trade != self.trade {
            self.set_trade_params(trade);
        }
        Ok(())
    }

    /// Moves the world's static parts to `inputs` (its network named by `network`) under
    /// `params` and `trade`, rebuilding the kernel and the layout where they change.
    pub(super) fn configure(
        &mut self,
        inputs: Arc<EconInputs>,
        network: Hash,
        params: EconParams,
        trade: TradeParams,
    ) {
        let kernel_held = network == self.network_digest
            && trade == self.trade
            && self
                .scratch
                .channels
                .is_shut(crate::channels::Channel::TradeShares);
        if !kernel_held
            && (network != self.network_digest
                || trade != self.trade
                || !Arc::ptr_eq(&inputs, &self.inputs))
        {
            let target = Arc::new(Kernel::build(
                &inputs.network,
                &inputs.weight,
                &inputs.wedges,
                &trade,
            ));
            // a tariff edit leaves the lagged crossings behind their new target; any other
            // change starts the kernel at its target
            if trade.partial_adjustment() && trade == self.trade && self.kernel.same_legs(&target) {
                Arc::make_mut(&mut self.kernel).adjust_toward(&target, |_| 0.0);
            } else {
                self.kernel = Arc::clone(&target);
            }
            self.target = target;
        }
        let mut accounts = self.layout.accounts.clone();
        if accounts.transfer.is_none() && transfers_on(&inputs, &params) {
            accounts.transfer = Some(self.ledger.open_wide());
        }
        if accounts.foreign.is_none() && inputs.has_foreign() {
            accounts.foreign = Some(self.ledger.open_wide());
        }
        let rebuilt =
            params != self.params || trade != self.trade || accounts != self.layout.accounts;
        if rebuilt {
            self.layout = Arc::new(Layout::build(&inputs, &params, &trade, accounts));
        }
        self.digest = static_digest(&inputs, &params, &trade);
        self.network_digest = network;
        self.inputs = inputs;
        self.params = params;
        self.people.weigh(&self.inputs, &self.params.edu_eff);
        self.trade = trade;
        if rebuilt {
            self.refit_recipes();
            if self.stocked_prices {
                self.fit_stock_gains();
            }
            self.set_essentials(self.essentials.is_some());
        }
    }

    /// [`EconWorld::sim`] on [`EconWorld::try_new`].
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the run's parameters ([`BlockError`]).
    pub fn try_sim(
        inputs: Arc<EconInputs>,
        params: EconParams,
        trade: TradeParams,
    ) -> Result<Sim<EconWorld>, BlockError> {
        Self::try_sim_seeded(inputs, params, trade, crate::systems::SEED)
    }

    /// [`EconWorld::try_sim`] whose systems draw from `seed`'s streams: an ensemble member's or
    /// a workbench branch's (RFC 0517).
    ///
    /// # Errors
    ///
    /// A block with no stable gain scale at the run's parameters ([`BlockError`]).
    pub fn try_sim_seeded(
        inputs: Arc<EconInputs>,
        params: EconParams,
        trade: TradeParams,
        seed: Seed,
    ) -> Result<Sim<EconWorld>, BlockError> {
        Ok(Sim::new(
            EconWorld::try_new(inputs, params, trade)?,
            crate::systems::schedule(),
            seed,
        ))
    }

    /// A run of this world from the data state on the P2 schedule.
    pub fn sim(inputs: Arc<EconInputs>, params: EconParams, trade: TradeParams) -> Sim<EconWorld> {
        Sim::new(
            EconWorld::new(inputs, params, trade),
            crate::systems::schedule(),
            crate::systems::SEED,
        )
    }

    pub fn inputs(&self) -> &EconInputs {
        &self.inputs
    }

    pub fn kernel(&self) -> &Kernel {
        &self.kernel
    }

    pub fn params(&self) -> &EconParams {
        &self.params
    }

    pub fn trade(&self) -> &TradeParams {
        &self.trade
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// [`static_digest`] of this world.
    pub fn digest(&self) -> Hash {
        self.digest
    }
}

impl EconWorld<f64> {
    /// This world as the start of a gradient run in `U` (ADR 0475): every float of its state
    /// a constant, both tangent shadows empty (ADR 0473, ADR 0479). The mechanisms whose state
    /// stays `f64` must be off; a world with one on panics, naming them.
    pub fn lift<U: Real>(&self) -> EconWorld<U> {
        let on: Vec<&str> = [
            ("demography", self.pop.is_some()),
            ("migration", self.migration.is_some()),
            ("settlement", self.settlement.is_some()),
            ("labour segments", self.segments.is_some()),
            ("monetary policy", self.monetary.is_some()),
            ("fiscal policy", self.fiscal.is_some()),
            ("energy policy", self.energy.is_some()),
            ("state cells", self.state_cells.is_some()),
            ("capital", self.capital.is_some()),
            ("currencies", self.currencies.is_some()),
            ("consumption", self.consumption.is_some()),
            ("banks", self.banks.is_some()),
            ("firm entry and exit", self.firms.is_some()),
            ("housing", self.housing.is_some()),
            ("risk appetite", self.risk.is_some()),
            ("slow payouts", self.payouts.is_some()),
            ("dear money", self.dear_money.is_some()),
            ("stock credit", self.stock_credit.is_some()),
            ("input choice", self.input_choice.is_some()),
            ("lending limits", self.lending_limits.is_some()),
            ("output target", self.forecasts.is_some()),
            ("export prices", self.export_prices.is_some()),
            ("disease", self.disease.is_some()),
            ("epidemics", self.epidemics.is_some()),
            ("chokepoints", self.chokepoints.is_some()),
            ("growth", self.growth.is_some()),
            ("catch-up", self.catch_up.is_some()),
            ("pay that grows", self.pay_growth.is_some()),
            (
                "deficits that lenders pay for",
                self.lent_deficits.is_some(),
            ),
            ("sector growth", self.sector_growth.is_some()),
            ("fuel saving", self.fuel_saving.is_some()),
            ("oil market", self.oil_market.is_some()),
            ("price anchor", self.trade.anchor.is_some()),
            ("partial adjustment", self.trade.partial_adjustment()),
        ]
        .into_iter()
        .filter_map(|(name, on)| on.then_some(name))
        .collect();
        assert!(
            on.is_empty(),
            "a gradient run has no tangents through: {on:?}"
        );
        let c = |v: &[f64]| v.iter().map(|&x| U::cst(x)).collect();
        let n_accounts = self.ledger.n_accounts();
        EconWorld {
            inputs: Arc::clone(&self.inputs),
            kernel: Arc::clone(&self.kernel),
            target: Arc::clone(&self.target),
            smooth: c(&self.smooth),
            weight_price: c(&self.weight_price),
            params: self.params.clone(),
            trade: self.trade.clone(),
            layout: Arc::clone(&self.layout),
            digest: self.digest,
            base_digest: self.base_digest,
            network_digest: self.network_digest,
            networks: Arc::clone(&self.networks),
            ledger: self.ledger.clone(),
            balance_t: Some(BalanceTangents::new(n_accounts)),
            goods_t: Some(GoodsTangents::new(n_accounts, self.inputs.n_goods())),
            seeds: Seeds::default(),
            markets: self.markets.lift(),
            pipeline: self.pipeline.lift(),
            price_index: c(&self.price_index),
            wage: c(&self.wage),
            wage_clip_ticks: self.wage_clip_ticks.clone(),
            expected_inflation: U::cst(self.expected_inflation),
            price_level: U::cst(self.price_level),
            anchor_base: self.anchor_base,
            employment: c(&self.employment),
            employed: c(&self.employed),
            income: c(&self.income),
            output: c(&self.output),
            sales: c(&self.sales),
            profit: c(&self.profit),
            consigned: c(&self.consigned),
            anchor_chain: None,
            people: self.people.clone(),
            pop: None,
            migration: None,
            settlement: None,
            segments: None,
            monetary: None,
            fiscal: None,
            energy: None,
            state_cells: None,
            capital: None,
            currencies: None,
            consumption: None,
            banks: None,
            firms: None,
            housing: None,
            risk: None,
            payouts: None,
            dear_money: None,
            lending_limits: None,
            forecasts: None,
            export_prices: None,
            gradual_refill: self.gradual_refill,
            full_cost: self.full_cost,
            outside_option: false,
            epidemics: None,
            chokepoints: None,
            growth: None,
            catch_up: None,
            sector_growth: None,
            emissions_base: None,
            contract_shares: self.contract_shares,
            moving_parity: self.moving_parity,
            slow_farms: self.slow_farms,
            slow_layoffs: self.slow_layoffs,
            stock_credit: None,
            input_choice: None,
            stocked_prices: self.stocked_prices,
            essentials: self.essentials.clone(),
            anchored_expectations: self.anchored_expectations,
            pay_growth: None,
            lent_deficits: None,
            transfer_fade: self.transfer_fade,
            fuel_saving: None,
            oil_market: None,
            disease: None,
            demand_base: self.demand_base.clone(),
            events: self.events.clone(),
            pop_drift: self.pop_drift,
            scratch: self.scratch.lift(),
        }
    }
}

fn open_n(ledger: &mut Ledger, n: usize) -> Vec<AccountId> {
    (0..n).map(|_| ledger.open()).collect()
}

fn open_wide_n(ledger: &mut Ledger, n: usize) -> Vec<AccountId> {
    (0..n).map(|_| ledger.open_wide()).collect()
}
