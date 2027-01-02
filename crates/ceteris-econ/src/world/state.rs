//! The `State` impl: tick hooks, the E5 invariants and restore, with the tags of its optional sections.

use super::*;

/// Relative rounding of market holdings that the transit accounts carry (`EconWorld::end_tick`).
const TRANSIT_ROUNDING: f64 = 1e-12;

/// Entries of the journal that one task of the budget check reads.
const JOURNAL_PART: usize = 1 << 14;

fn demand_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(DEMAND_TAG as usize)
}

fn monetary_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::monetary::SNAPSHOT_TAG as usize)
}

/// Whether one of the tagged sections that close the snapshot comes next.
fn tagged_next(d: &Decoder) -> bool {
    segments_next(d)
        || monetary_next(d)
        || fiscal_next(d)
        || energy_next(d)
        || state_cells_next(d)
        || capital_next(d)
        || currencies_next(d)
        || consumption_next(d)
        || banks_next(d)
        || firms_next(d)
        || housing_next(d)
        || risk_next(d)
        || payouts_next(d)
        || dear_money_next(d)
        || lending_limits_next(d)
        || forecasts_next(d)
        || export_prices_next(d)
        || markdowns_next(d)
        || refill_next(d)
        || full_cost_next(d)
        || outside_option_next(d)
        || contract_shares_next(d)
        || epidemics_next(d)
        || chokepoints_next(d)
        || growth_next(d)
        || catch_up_next(d)
        || sector_growth_next(d)
        || moving_parity_next(d)
        || slow_farms_next(d)
        || slow_layoffs_next(d)
        || stock_credit_next(d)
        || stocked_next(d)
        || anchored_next(d)
        || pay_growth_next(d)
        || lent_deficits_next(d)
        || transfer_fade_next(d)
        || fuel_saving_next(d)
        || oil_market_next(d)
        || input_choice_next(d)
        || demand_next(d)
        || crate::money_scale::pending_next(d)
        || crate::events::next(d)
}

fn consumption_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::consumption::SNAPSHOT_TAG as usize)
}

fn firms_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::entry_exit::SNAPSHOT_TAG as usize)
}

fn housing_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::housing::SNAPSHOT_TAG as usize)
}

fn export_prices_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::export_prices::SNAPSHOT_TAG as usize)
}

fn forecasts_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::output_target::SNAPSHOT_TAG as usize)
}

fn dear_money_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::dear_money::SNAPSHOT_TAG as usize)
}

fn lending_limits_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::lending_limits::SNAPSHOT_TAG as usize)
}

fn payouts_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::payout::SNAPSHOT_TAG as usize)
}

fn risk_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::risk::SNAPSHOT_TAG as usize)
}

fn markdowns_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(MARKDOWNS_TAG as usize)
}

fn full_cost_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(FULL_COST_TAG as usize)
}

fn outside_option_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(OUTSIDE_OPTION_TAG as usize)
}

fn chokepoints_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::chokepoint::SNAPSHOT_TAG as usize)
}

fn growth_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::growth::SNAPSHOT_TAG as usize)
}

fn catch_up_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::catch_up::SNAPSHOT_TAG as usize)
}

fn sector_growth_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::sector_growth::SNAPSHOT_TAG as usize)
}

fn epidemics_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::epidemic::SNAPSHOT_TAG as usize)
}

fn moving_parity_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(MOVING_PARITY_TAG as usize)
}

fn slow_farms_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(SLOW_FARMS_TAG as usize)
}

fn slow_layoffs_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(SLOW_LAYOFFS_TAG as usize)
}

fn stock_credit_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::stock_credit::SNAPSHOT_TAG as usize)
}

fn input_choice_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::input_choice::SNAPSHOT_TAG as usize)
}

fn stocked_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(STOCKED_TAG as usize)
}

fn essentials_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(ESSENTIALS_TAG as usize)
}

fn anchored_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(ANCHORED_TAG as usize)
}

fn lent_deficits_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::lent_deficits::SNAPSHOT_TAG as usize)
}

fn pay_growth_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::pay_growth::SNAPSHOT_TAG as usize)
}

fn transfer_fade_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(TRANSFER_FADE_TAG as usize)
}

fn fuel_saving_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::fuel_saving::SNAPSHOT_TAG as usize)
}

fn oil_market_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::oil_market::SNAPSHOT_TAG as usize)
}

fn contract_shares_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(CONTRACT_SHARES_TAG as usize)
}

fn refill_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(REFILL_TAG as usize)
}

fn banks_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::banks::SNAPSHOT_TAG as usize)
}

fn currencies_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::currency::SNAPSHOT_TAG as usize)
}

fn fiscal_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::fiscal::SNAPSHOT_TAG as usize)
}

fn energy_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::energy_policy::SNAPSHOT_TAG as usize)
}

fn state_cells_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::state_cells::SNAPSHOT_TAG as usize)
}

fn capital_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::investment::SNAPSHOT_TAG as usize)
}

fn segments_next(d: &Decoder) -> bool {
    d.peek_count() == Ok(crate::segments::SNAPSHOT_TAG as usize)
}

impl State for EconWorld {
    fn begin_tick(&mut self) {
        self.drop_zeros();
        self.open_tick();
    }

    /// Invariants that hold on any world, in order: ledger (money, goods sign, goods
    /// identity), money per currency with the currency layer on (RFC 0366, exact), population, labour bounds, price bounds (every price and wage), inventory
    /// (S >= 0, and held by the market account to 1e-9 of the turnover S + Q + D), transit
    /// (pipeline and transit accounts agree to 1e-9, plus 1e-12 of the good's market turnover),
    /// selection (what T2b created less what it destroyed is its selection term less its melt,
    /// 1e-9 of its shipped and delivered units plus the transit rounding; ADR 0200), gateway
    /// clearing (money exact, goods 1e-9), and over this tick's evidence in
    /// [`Scratch`]: Leontief (inputs used = coef_k Y, 1e-12 relative to the larger of
    /// coef_k Y and what was available: the stock, and this tick's draws of a local good; a
    /// local good also [`CHAIN_STOP_TOLERANCE`] of the same and [`MARKET_DRAIN_TOLERANCE`] of
    /// its province's draws),
    /// dispatch mass (units dispatched = origin sales, 1e-12 of the larger plus the rounding below
    /// the normal range the kernel carries, [`dispatch_tolerance`])
    /// and income (wages, dividends and rebates credited to each pop in the journal equal
    /// its recorded income, exact in minor units); the world transfer account at zero
    /// (ADR 0100, exact); and with the fiscal system on, each government's postings equal
    /// to its budget (ADR 0873, exact).
    fn end_tick(&self, tick: u32) -> Result<(), Violation> {
        // at once, and the first that fails in this order is the one reported
        let ((ledger, columns), (accounts, flows)) = rayon::join(
            || rayon::join(|| self.check_ledger(tick), || self.check_columns(tick)),
            || rayon::join(|| self.check_accounts(tick), || self.check_flows(tick)),
        );
        ledger.and(columns).and(accounts).and(flows)
    }

    /// Restores a snapshot of a world built from the same inputs. The snapshot opens with the
    /// inputs' digest without the network, which must be this live world's (else a
    /// `DecodeError`), the digest of its network, which must be one this run has had, and
    /// its parameters. The restored world shares this world's inputs, kernel and layout where
    /// the network and parameters are this world's, and rebuilds them where not; only the
    /// dynamic state is decoded.
    fn restore(&self, d: &mut Decoder) -> Result<Self, DecodeError> {
        let ng = self.inputs.n_goods();
        if decode_hash(d)? != self.base_digest {
            return Err(DecodeError("snapshot belongs to other inputs".into()));
        }
        let network = decode_hash(d)?;
        let mut tariff: Vec<f32> = d.u32s()?.into_iter().map(f32::from_bits).collect();
        let n_tariff = self.inputs.wedges.tariff.len();
        // tariffs, then NTBs, then export taxes (ADR 0908), each block present or not
        let export_tax = if tariff.len() == 3 * n_tariff {
            tariff.split_off(2 * n_tariff)
        } else {
            Vec::new()
        };
        if tariff.len() != n_tariff {
            expect_len("ntb", tariff.len(), 2 * n_tariff)?;
        }
        let mut ntb = tariff.split_off(n_tariff);
        if !export_tax.is_empty() && ntb.iter().all(|&f| f.to_bits() == 1.0f32.to_bits()) {
            // written in full beside an export tax; all 1 is the empty table
            ntb.clear();
        }
        let params = decode_params(
            d,
            (self.inputs.one_vintage(), self.params.technology),
            (self.inputs.has_transfers(), self.params.transfers),
            (
                self.inputs.has_drift(),
                (self.params.drift, self.params.drift_half_life),
            ),
            (self.inputs.has_phi(), self.params.critical_inputs),
        )?;
        let trade = decode_trade(
            d,
            &self.inputs.goods,
            self.trade.anchor.is_some(),
            self.trade.re_storage.is_some(),
        )?;
        let mut ledger = Ledger::decode_with_goods(d, ng)?;
        let mut markets = Markets::decode(d, &self.inputs.goods)?;
        // the policies are the restoring world's, built from the same parameters (ADR 0539)
        if let Some(re) = &self.markets.re {
            let normal = d.f64s()?;
            expect_len("normal supplies", normal.len(), re.cells.len())?;
            markets.re = Some(ReMarkets {
                normal,
                cells: re.cells.clone(),
            });
        }
        let pipeline = Pipeline::decode(d, ng)?;
        let mut columns = Vec::with_capacity(8);
        for _ in 0..8 {
            columns.push(d.f64s()?);
        }
        let [
            wage,
            employment,
            employed,
            income,
            output,
            sales,
            profit,
            price_index,
        ]: [Vec<f64>; 8] = columns.try_into().expect("eight columns");
        let expectation = d.f64s()?;
        let anchor_base = if trade.anchor.is_some() {
            match d.f64s()?.as_slice() {
                [] => None,
                &[i0, m0] => Some((i0, m0)),
                _ => return Err(DecodeError("anchor base".into())),
            }
        } else {
            None
        };
        let (consigned, anchor_chain) = if trade.anchor.is_some_and(|a| a.e3) {
            let consigned = d.f64s()?;
            let (price, bought, level) = (d.f64s()?, d.bools()?, d.f64s()?);
            let chain = match level.as_slice() {
                [] => None,
                &[level] => Some(AnchorChain {
                    price,
                    bought,
                    level,
                }),
                _ => return Err(DecodeError("anchor chain".into())),
            };
            (consigned, chain)
        } else {
            (vec![0.0; sales.len()], None)
        };
        let wage_clip_ticks = d.u32s()?;
        let lagged = d.f64s()?;
        let smooth_state = d.f64s()?;
        let (pop, people) = if d.at_end() || tagged_next(d) {
            (None, People::fixed(&self.inputs, &params.edu_eff))
        } else {
            let pop = Demography::decode(d)?;
            (Some(pop), People::decode(d, &self.inputs)?)
        };
        let disease = if pop.is_some()
            && !d.at_end()
            && d.peek_count()? == crate::disease::SNAPSHOT_TAG as usize
        {
            Some(Disease::decode(d)?)
        } else {
            None
        };
        let migration = if pop.is_some() && !d.at_end() && !tagged_next(d) {
            Some(Migration::decode(d)?)
        } else {
            None
        };
        let settlement = if migration.is_some() && !d.at_end() && !tagged_next(d) {
            Some(Settlement::decode(d)?)
        } else {
            None
        };
        let segments = if segments_next(d) {
            Some(Segments::decode(d, &self.inputs)?)
        } else {
            None
        };
        let monetary = if monetary_next(d) {
            Some(crate::monetary::Policy::decode(d)?)
        } else {
            None
        };
        let fiscal = if !fiscal_next(d) {
            None
        } else {
            let g = crate::fiscal::Government::decode(d)?;
            if g.extractive.iter().any(|&g| g >= self.inputs.n_goods()) {
                return Err(DecodeError("an extractive good out of range".into()));
            }
            expect_len(
                "fiscal countries",
                g.fiscal.len(),
                self.inputs.n_countries(),
            )?;
            Some(g)
        };
        let energy = if energy_next(d) {
            let p = crate::energy_policy::EnergyPolicy::decode(d)?;
            expect_len(
                "energy countries",
                p.countries.len(),
                self.inputs.n_countries(),
            )?;
            Some(p)
        } else {
            None
        };
        let state_cells = if state_cells_next(d) {
            let c = crate::state_cells::StateCells::decode(d)?;
            expect_len("state cells", c.share.len(), self.inputs.n_enterprises())?;
            Some(c)
        } else {
            None
        };
        let capital = if capital_next(d) {
            let c = crate::investment::Capital::decode(d)?;
            expect_len(
                "capital",
                c.pipelines.len() / c.classes,
                self.inputs.n_enterprises(),
            )?;
            Some(c)
        } else {
            None
        };

        let currencies = if currencies_next(d) {
            let c = crate::currency::Currencies::decode(d)?;
            expect_len(
                "currency countries",
                c.of_country.len(),
                self.inputs.n_countries(),
            )?;
            Some(c)
        } else {
            None
        };
        let consumption = if consumption_next(d) {
            let c = crate::consumption::Consumption::decode(d)?;
            expect_len("consumption pops", c.after.len(), self.inputs.n_pops())?;
            Some(c)
        } else {
            None
        };
        let banks = if banks_next(d) {
            let b = crate::banks::Banks::decode(d)?;
            expect_len("banks", b.account.len(), self.inputs.n_countries())?;
            expect_len("term loans", b.loans.len(), self.inputs.n_enterprises())?;
            Some(b)
        } else {
            None
        };
        let firms = if firms_next(d) {
            let f = crate::entry_exit::Firms::decode(d)?;
            expect_len("firms", f.cells.len(), self.inputs.n_enterprises())?;
            Some(f)
        } else {
            None
        };
        let housing = if housing_next(d) {
            let h = crate::housing::Housing::decode(d)?;
            expect_len("housing", h.price.len(), self.inputs.n_provinces())?;
            Some(h)
        } else {
            None
        };
        let risk = if risk_next(d) {
            let r = crate::risk::Risk::decode(d)?;
            if r.centre >= self.inputs.n_countries() {
                return Err(DecodeError("risk centre".into()));
            }
            Some(r)
        } else {
            None
        };
        let payouts = if payouts_next(d) {
            let n = self.inputs.n_enterprises();
            Some(crate::payout::Payouts::decode(d, n)?)
        } else {
            None
        };
        let dear_money = if dear_money_next(d) {
            let n = self.inputs.n_countries();
            Some(crate::dear_money::DearMoney::decode(d, n)?)
        } else {
            None
        };
        let lending_limits = if lending_limits_next(d) {
            let n = self.inputs.n_countries();
            Some(crate::lending_limits::LendingLimits::decode(d, n)?)
        } else {
            None
        };
        let forecasts = if forecasts_next(d) {
            let markets = self.markets.demand.len();
            Some(crate::output_target::Forecasts::decode(d, markets)?)
        } else {
            None
        };
        let export_prices = if export_prices_next(d) {
            let sizes = [
                self.inputs.n_countries(),
                self.inputs.goods.traded,
                currencies.as_ref().map_or(0, |c| c.e.len()),
            ];
            Some(crate::export_prices::ExportPrices::decode(d, sizes)?)
        } else {
            None
        };
        if markdowns_next(d) {
            d.u32()?;
            markets.markdowns = true;
        }
        let gradual_refill = refill_next(d);
        if gradual_refill {
            d.u32()?;
        }
        let full_cost = full_cost_next(d);
        if full_cost {
            d.u32()?;
        }
        let outside_option = outside_option_next(d);
        if outside_option {
            d.u32()?;
        }
        let contract_shares = contract_shares_next(d);
        if contract_shares {
            d.u32()?;
        }
        let epidemics = if epidemics_next(d) {
            let n = self.inputs.n_countries();
            Some(crate::epidemic::Epidemics::decode(d, n)?)
        } else {
            None
        };
        let chokepoints = if chokepoints_next(d) {
            let n = (self.inputs.chokepoints.as_ref()).map_or(0, |c| c.names.len());
            Some(crate::chokepoint::Closures::decode(d, n)?)
        } else {
            None
        };
        let growth = if growth_next(d) {
            Some(crate::growth::Growth::decode(d)?)
        } else {
            None
        };
        let catch_up = if catch_up_next(d) {
            let n = self.inputs.n_countries();
            Some(crate::catch_up::CatchUp::decode(d, n)?)
        } else {
            None
        };
        let sector_growth = if sector_growth_next(d) {
            let recipes = (self.recipes())
                .ok_or_else(|| DecodeError("sector growth where no good is farmed".into()))?;
            let n = self.inputs.n_countries();
            let cells = self.layout.basket.len();
            Some(crate::sector_growth::SectorGrowth::decode(
                d, recipes, n, cells,
            )?)
        } else {
            None
        };
        let moving_parity = moving_parity_next(d);
        if moving_parity {
            d.u32()?;
        }
        let slow_farms = slow_farms_next(d);
        if slow_farms {
            d.u32()?;
        }
        let slow_layoffs = slow_layoffs_next(d);
        if slow_layoffs {
            d.u32()?;
        }
        let stock_credit = if stock_credit_next(d) {
            let n = self.inputs.n_provinces();
            Some(crate::stock_credit::StockCredit::decode(d, n)?)
        } else {
            None
        };
        let stocked_prices = stocked_next(d);
        if stocked_prices {
            d.u32()?;
        }
        let essentials = essentials_next(d);
        if essentials {
            d.u32()?;
        }
        let anchored_expectations = anchored_next(d);
        if anchored_expectations {
            d.u32()?;
        }
        let pay_growth = if pay_growth_next(d) {
            let n = self.inputs.n_countries();
            Some(crate::pay_growth::PayGrowth::decode(d, n)?)
        } else {
            None
        };
        let lent_deficits = if lent_deficits_next(d) {
            let n = currencies.as_ref().map_or(0, |c| c.e.len());
            Some(crate::lent_deficits::LentDeficits::decode(d, n)?)
        } else {
            None
        };
        let transfer_fade = if transfer_fade_next(d) {
            d.u32()?;
            let left = d.f64()?;
            if !(0.0..=1.0).contains(&left) {
                return Err(DecodeError(format!("{left} of the transfers left")));
            }
            Some(left)
        } else {
            None
        };
        let fuel_saving = if fuel_saving_next(d) {
            let n = self.inputs.n_countries();
            Some(crate::fuel_saving::FuelSaving::decode(d, n)?)
        } else {
            None
        };
        let oil_market = if oil_market_next(d) {
            Some(crate::oil_market::OilMarket::decode(d, &self.inputs)?)
        } else {
            None
        };
        let input_choice = if input_choice_next(d) {
            Some(crate::input_choice::InputChoice::decode(d, &self.inputs)?)
        } else {
            None
        };
        let within = if demand_next(d) {
            d.u32()?;
            let within = (0..self.inputs.n_countries())
                .map(|_| d.f64s())
                .collect::<Result<Vec<_>, _>>()?;
            for w in &within {
                expect_len("household weights", w.len(), ng)?;
            }
            Some(within)
        } else {
            None
        };
        let money_scaled = if crate::money_scale::pending_next(d) {
            let from = ledger.journal().len();
            crate::money_scale::decode_pending(&mut ledger, d)?;
            Some(from)
        } else {
            None
        };
        let events = if crate::events::next(d) {
            Some(crate::events::decode(d)?)
        } else {
            None
        };
        let has_log = events.is_some();

        let inp = &*self.inputs;
        let (nc, np) = (inp.n_countries(), inp.n_provinces());
        let (n_pops, n_ent) = (inp.n_pops(), inp.n_enterprises());
        expect_len(
            "ledger accounts",
            ledger.n_accounts(),
            self.ledger.n_accounts(),
        )?;
        if let Some(c) = &currencies {
            for (k, &fin) in c.financier.iter().enumerate() {
                if fin.0 as usize >= ledger.n_accounts() {
                    return Err(DecodeError(format!(
                        "currency {k}: financier account {} beyond the ledger",
                        fin.0
                    )));
                }
                // a peg's defence moves the financier's balance to the mint in i64 steps
                if !crate::fx::absorbable(ledger.money_wide(fin)) {
                    return Err(DecodeError(format!(
                        "currency {k}: financier balance beyond {} transfers",
                        crate::fx::MAX_ABSORB_STEPS
                    )));
                }
            }
            for (k, &reserve) in c.reserve.iter().enumerate() {
                if reserve.0 as usize >= ledger.n_accounts() {
                    return Err(DecodeError(format!(
                        "currency {k}: reserve account {} beyond the ledger",
                        reserve.0
                    )));
                }
            }
        }
        if let Some(a) =
            (banks.iter().flat_map(|b| &b.account)).find(|a| a.0 as usize >= ledger.n_accounts())
        {
            return Err(DecodeError(format!(
                "bank account {} beyond the ledger",
                a.0
            )));
        }
        if let Some(a) = (fiscal.iter().flat_map(|g| &g.debt_holders))
            .find(|a| a.0 as usize >= ledger.n_accounts())
        {
            return Err(DecodeError(format!(
                "debt holders' account {} beyond the ledger",
                a.0
            )));
        }
        expect_len("market provinces", markets.n_provinces(), np)?;
        let country = |i: usize| self.inputs.country_of(i);
        validate_sourcing_state(
            &markets,
            &trade,
            &smooth_state,
            self.inputs.n_countries(),
            country,
        )?;
        // with government buyers once a purchase was set (ADR 0910)
        if pipeline.n_buyers() != n_pops + n_ent + np {
            expect_len("pipeline buyers", pipeline.n_buyers(), n_pops + n_ent)?;
        }
        if let Some(g) = fiscal.as_ref().filter(|g| g.buys()) {
            if g.standing() {
                expect_len("standing purchases", g.final_demand.len(), nc * ng)?;
            }
            if let Some(p) = &g.purchases {
                expect_len("purchases of provinces", p.per_head.len(), np)?;
            }
            if let Some(x) = g.final_demand.iter().find(|x| **x < 0) {
                return Err(DecodeError(format!("a standing purchase of {x}")));
            }
            expect_len(
                "buyers of the standing purchases",
                pipeline.n_buyers() - n_pops - n_ent,
                np,
            )?;
        }
        expect_len("wages", wage.len(), np)?;
        expect_len("wage clip ticks", wage_clip_ticks.len(), np)?;
        if let Some((d, c)) = &pop {
            expect_len("cohort provinces", c.n_provinces(), np)?;
            if let Some(g) = &d.ageing {
                expect_len("ageing countries", g.exit.len(), nc)?;
            }
            if let Some(b) = &d.mortality {
                expect_len("mortality countries", b.n_countries(), nc)?;
                expect_len("mortality standards", b.std_l.len(), nc)?;
            }
            if let Some(p) = &d.education {
                expect_len("progression countries", p.rate.len(), nc)?;
            }
            // empty until system 220 first adds a month, then one entry per country
            let drivers = d.education.as_ref().map(|p| p.drivers.named_columns());
            for (what, column) in drivers.into_iter().flatten() {
                if !column.is_empty() {
                    expect_len(what, column.len(), nc)?;
                }
            }
        }
        if let Some(s) = &settlement {
            expect_len("settlement provinces", s.n_provinces(), np)?;
            expect_len("settlement countries", s.income.len(), nc)?;
        }
        expect_len("expectation", expectation.len(), 2)?;
        expect_len("price index", price_index.len(), np * ng)?;
        for (what, column) in [("employed", &employed), ("income", &income)] {
            expect_len(what, column.len(), n_pops)?;
        }
        for (what, column) in [
            ("employment", &employment),
            ("output", &output),
            ("sales", &sales),
            ("profit", &profit),
        ] {
            expect_len(what, column.len(), n_ent)?;
        }

        let mut restored = EconWorld {
            inputs: Arc::clone(&self.inputs),
            kernel: Arc::clone(&self.kernel),
            target: Arc::clone(&self.target),
            smooth: smooth_state,
            weight_price: Vec::new(),
            params: self.params.clone(),
            trade: self.trade.clone(),
            layout: Arc::clone(&self.layout),
            digest: self.digest,
            base_digest: self.base_digest,
            network_digest: self.network_digest,
            networks: Arc::clone(&self.networks),
            ledger,
            balance_t: None,
            goods_t: None,
            seeds: Seeds::default(),
            markets,
            pipeline,
            price_index,
            wage,
            wage_clip_ticks,
            expected_inflation: expectation[0],
            price_level: expectation[1],
            anchor_base,
            employment,
            employed,
            income,
            output,
            consigned,
            anchor_chain,
            sales,
            profit,
            pop,
            people,
            migration,
            settlement,
            segments,
            monetary,
            fiscal,
            energy,
            state_cells,
            capital,
            currencies,
            consumption,
            banks,
            firms,
            housing,
            risk,
            payouts,
            dear_money,
            lending_limits,
            forecasts,
            export_prices,
            gradual_refill,
            full_cost,
            outside_option,
            epidemics,
            chokepoints,
            growth,
            catch_up,
            sector_growth,
            emissions_base: self.emissions_base.clone(),
            contract_shares,
            moving_parity,
            slow_farms,
            slow_layoffs,
            stock_credit,
            stocked_prices,
            essentials: None,
            anchored_expectations,
            pay_growth,
            lent_deficits,
            transfer_fade,
            fuel_saving,
            oil_market,
            input_choice,
            disease,
            demand_base: None,
            events: events.unwrap_or_default(),
            pop_drift: None,
            scratch: Scratch::new(nc, np, n_pops, n_ent, &inp.goods),
        };
        restored.scratch.money_scaled = money_scaled;
        restored
            .scratch
            .due
            .resize(restored.pipeline.n_buyers() * ng, 0.0);
        if restored.logging() && !has_log {
            return Err(DecodeError(
                "a logging section is on but the snapshot has no event log".into(),
            ));
        }
        let same_tariff = tariff
            .iter()
            .zip(&self.inputs.wedges.tariff)
            .all(|(a, b)| a.to_bits() == b.to_bits())
            && ntb.len() == self.inputs.wedges.ntb.len()
            && ntb
                .iter()
                .zip(&self.inputs.wedges.ntb)
                .all(|(a, b)| a.to_bits() == b.to_bits())
            && export_tax.len() == self.inputs.wedges.export_tax.len()
            && export_tax
                .iter()
                .zip(&self.inputs.wedges.export_tax)
                .all(|(a, b)| a.to_bits() == b.to_bits());
        if network != self.network_digest
            || !same_tariff
            || params != self.params
            || trade != self.trade
        {
            let mut inputs = (*self.inputs).clone();
            if network != self.network_digest {
                let had = self.networks.iter().find(|(d, _)| *d == network);
                let closed = (restored.chokepoints.as_ref()).zip(self.inputs.chokepoints.as_ref());
                inputs.network = (had.map(|(_, net)| (**net).clone()))
                    .or_else(|| {
                        let net = closed.map(|(x, all)| all.network(&self.inputs, &x.closed))?;
                        (crate::inputs::network_digest(&net) == network).then_some(net)
                    })
                    .ok_or_else(|| {
                        DecodeError("snapshot names a network this run has not had".into())
                    })?;
            }
            inputs.wedges.tariff = tariff;
            inputs.wedges.ntb = ntb;
            inputs.wedges.export_tax = export_tax;
            let inputs = Arc::new(inputs);
            restored.configure(inputs, network, params, trade);
        }
        match (within, &self.demand_base) {
            (Some(within), _) => {
                let mut weights = restored.layout.pigl.clone();
                for (w, v) in weights.iter_mut().zip(within) {
                    w.within = v;
                }
                restored.demand_base = self
                    .demand_base
                    .clone()
                    .or_else(|| Some(self.inputs.countries.pigl.clone()));
                restored.put_household_weights(Some(weights));
            }
            (None, Some(base)) => restored.put_household_weights(base.clone()),
            (None, None) => {}
        }
        restored.restore_fuel(self);
        if [&restored, self]
            .iter()
            .any(|w| w.sector_growth.is_some() || w.input_choice.is_some())
        {
            restored.fit_recipes();
        }
        restored.set_essentials(essentials);
        if restored.stocked_prices || self.stocked_prices {
            restored.fit_stock_gains();
        }
        if restored.trade.partial_adjustment() {
            let mut kernel = (*restored.target).clone();
            if !kernel.set_crossing_k(&lagged) {
                return Err(DecodeError(
                    "lagged crossings do not fit the kernel of the snapshot".into(),
                ));
            }
            restored.kernel = Arc::new(kernel);
        } else {
            expect_len("lagged crossings", lagged.len(), 0)?;
            restored.kernel = Arc::clone(&restored.target);
        }
        // the shares' prices are rebuilt from the smoothed state at the next tick's start
        Ok(restored)
    }
}

impl EconWorld {
    /// A bank account that does not hold its book's equity and deposits less its term loans, or
    /// term loans that are not their borrowers' (RFC 0589).
    fn banks_violation(&self) -> Option<String> {
        let banks = self.banks.as_ref()?;
        let inp = &self.inputs;
        let mut owed = vec![0i128; inp.n_countries()];
        for (e, &x) in banks.loans.iter().enumerate() {
            owed[inp.country_of(inp.enterprises.province[e] as usize)] += i128::from(x);
        }
        for (c, book) in banks.books.iter().enumerate() {
            let held = self.ledger.money_wide(banks.account[c]);
            let (book, lent) =
                (book.as_ref()).map_or((0, 0), |b| (b.account(), b.loans.iter().sum()));
            if held != book {
                return Some(format!(
                    "country {c}: banks hold {held}, not the book's {book}"
                ));
            }
            if owed[c] != lent {
                return Some(format!(
                    "country {c}: enterprises owe {}, not {lent}",
                    owed[c]
                ));
            }
        }
        None
    }

    /// What breaks the government accounts' books this tick (ADRs 0627 and 0873), if anything:
    /// a flow that is not fiscal, one that moves the debt holders' accounts once a tick has opened
    /// (ADR 0869) but the debt that a government in default does not pay back (RFC 0654), a balance that is not its opening one plus the tick's postings, or taxes,
    /// transfers, interest, debt forgiven or loans of the IMF in the journal other than the budgets of system 232 and the wedges
    /// of system 233.
    fn budget_violation(&self) -> Option<String> {
        const FISCAL: [Flow; 12] = [
            TAX,
            GOV_TRANSFER,
            GOV_INTEREST,
            MONEY_SCALE,
            ONE_OFF,
            FINAL_DEMAND,
            DIVIDEND,
            MINT,
            RESCUE,
            LOAN,
            INTEREST,
            GOV_DEBT,
        ];
        let accounts = &self.layout.accounts.government;
        let holders: &[AccountId] = self.fiscal.as_ref().map_or(&[], |g| &g.debt_holders);
        // most entries touch neither, which the ends of the two runs of accounts tell without a look-up
        let (country, holder) = (place_in(accounts), place_in(holders));
        let opened = !self.scratch.fiscal.opening.is_empty();
        // the journal's blocks in tasks of about as many entries each, the sums whole numbers; the first entry at fault in
        // journal order
        let nets = |blocks: &[&[Entry]]| -> Result<Vec<[i128; FISCAL.len()]>, String> {
            let mut net = vec![[0i128; FISCAL.len()]; accounts.len()];
            for x in blocks.iter().copied().flatten() {
                let (from, to) = (country(x.from), country(x.to));
                let held = [x.from, x.to].map(|a| holder(a) != usize::MAX);
                let forgives = held[0] && to != usize::MAX;
                if (held[0] || held[1])
                    && x.flow != MONEY_SCALE
                    && (x.flow != GOV_DEBT || opened && !forgives)
                {
                    return Err(format!(
                        "flow {} moves a debt holders' account by {}",
                        x.flow.0, x.amount
                    ));
                }
                if from == usize::MAX && to == usize::MAX {
                    continue;
                }
                let Some(f) = FISCAL.iter().position(|&f| f == x.flow) else {
                    return Err(format!(
                        "flow {} moves a government account by {}",
                        x.flow.0, x.amount
                    ));
                };
                let amount = i128::from(x.amount);
                if let Some(n) = net.get_mut(from) {
                    n[f] -= amount;
                }
                if let Some(n) = net.get_mut(to) {
                    n[f] += amount;
                }
            }
            Ok(net)
        };
        let parts: Vec<&[Entry]> = self.ledger.journal().parts(JOURNAL_PART).collect();
        let mut net = vec![[0i128; FISCAL.len()]; accounts.len()];
        let mut held = 0;
        let tasks: Vec<&[&[Entry]]> = parts
            .chunk_by(|a, _| {
                held += a.len();
                let more = held < JOURNAL_PART;
                if !more {
                    held = 0;
                }
                more
            })
            .collect();
        for part in tasks.par_iter().map(|t| nets(t)).collect::<Vec<_>>() {
            match part {
                Err(detail) => return Some(detail),
                Ok(part) => (net.iter_mut().flatten())
                    .zip(part.iter().flatten())
                    .for_each(|(n, x)| *n += x),
            }
        }
        let tick = &self.scratch.fiscal;
        if tick.opening.is_empty() {
            return None;
        }
        if tick.budgets.len() != accounts.len() {
            return Some("the fiscal system set no budget".into());
        }
        for (c, (net, b)) in net.iter().zip(&tick.budgets).enumerate() {
            let of = |v: &[[i128; 2]]| v.get(c).copied().unwrap_or_default();
            let (all, own) = (of(&tick.wedges), of(&tick.own_wedges));
            let [wedges, subsidies] = [all[0] - own[0], all[1] - own[1]];
            let [tax, transfer, interest, scaled, .., lent, charged, debt] = *net;
            for (what, got, want) in [
                ("taxes", tax, b.revenue.iter().sum::<i128>() + wedges),
                ("transfers", -transfer, b.transfers() + subsidies),
                ("interest", -interest, b.interest),
                ("debt forgiven", debt, b.forgiven),
                ("the IMF's loan", lent + charged, b.fund),
            ] {
                if got != want {
                    return Some(format!(
                        "country {c}: {what} of {got} on the ledger, {want} in the budget"
                    ));
                }
            }
            // a money_scale edit's postings came before the tick opened (ADR 0909)
            let moved = net.iter().sum::<i128>() - scaled;
            let held = self.ledger.money_wide(accounts[c]);
            if held != tick.opening[c] + moved {
                return Some(format!(
                    "country {c}: the account holds {held}, not {} plus the tick's {moved}",
                    tick.opening[c]
                ));
            }
        }
        None
    }
}

impl EconWorld {
    /// [`State::end_tick`]: money and goods of the ledger, and money by currency.
    fn check_ledger(&self, tick: u32) -> Result<(), Violation> {
        let _span = timing::span("end.ledger", timing::NONE);
        self.ledger.check(tick)?;
        if let Some(c) = &self.currencies
            && let Some((k, sum)) = c
                .balances(&self.ledger)
                .into_iter()
                .enumerate()
                .find(|&(_, sum)| sum != 0)
        {
            let detail = format!("currency {k}: balances sum to {sum}");
            return Err(Violation::new(tick, "currency money", detail));
        }
        Ok(())
    }

    /// [`State::end_tick`]: persons, columns, prices, stocks and what is in transit.
    fn check_columns(&self, tick: u32) -> Result<(), Violation> {
        let ng = self.inputs.n_goods();
        let (inp, lay) = (&*self.inputs, &*self.layout);
        let fail = |invariant, detail| Err(Violation::new(tick, invariant, detail));
        let span = timing::span("end.columns", timing::NONE);

        if let Some((p, excess)) = self.pop_drift {
            let detail = format!(
                "province {p}: {excess} persons beyond births less deaths and net migration"
            );
            return fail("cohort conservation", detail);
        }

        // pops and enterprises are fixed tables; their populations live in the immutable
        // inputs, so only the dynamic columns can drift
        let pops = [self.employed.len(), self.income.len()];
        let ents = [
            self.employment.len(),
            self.output.len(),
            self.sales.len(),
            self.profit.len(),
        ];
        if pops.iter().any(|&n| n != inp.n_pops()) || ents.iter().any(|&n| n != inp.n_enterprises())
        {
            return fail(
                "population",
                format!("pop columns {pops:?}, enterprise columns {ents:?}"),
            );
        }

        for k in 0..inp.n_pops() {
            let (e, lf) = (self.employed[k], self.people.labour_force[k]);
            if !(e >= 0.0 && e <= lf * (1.0 + LABOUR_TOLERANCE)) {
                return fail(
                    "labour",
                    format!("pop {k} employs {e} of labour force {lf}"),
                );
            }
        }
        for i in 0..inp.n_provinces() {
            let l = &self.employment[lay.enterprises(i)];
            if let Some(x) = l.iter().find(|x| !(x.is_finite() && **x >= 0.0)) {
                return fail("labour", format!("province {i}: enterprise employment {x}"));
            }
            let (total, supply) = (fixed_sum(l), self.labour_supply(i));
            if total > supply * (1.0 + LABOUR_TOLERANCE) {
                return fail(
                    "labour",
                    format!("province {i}: employment {total} of supply {supply}"),
                );
            }
        }

        drop(span);
        let span = timing::span("end.bounds", timing::NONE);
        let bad = |x: &f64| !(x.is_finite() && *x > 0.0);
        if let Some(cell) = self.markets.price.iter().position(bad) {
            let detail = format!("cell {cell} price {}", self.markets.price[cell]);
            return fail("price bounds", detail);
        }
        if let Some(i) = self.wage.iter().position(bad) {
            return fail(
                "price bounds",
                format!("province {i} wage {}", self.wage[i]),
            );
        }

        drop(span);
        let span = timing::span("end.inventory", timing::NONE);
        for (i, &account) in lay.accounts.market.iter().enumerate() {
            for g in 0..ng {
                let cell = i * ng + g;
                let s = self.markets.inventory[cell];
                let held = self.ledger.goods(account, g);
                // both sides are sums of the order of the turnover, so their rounding is too
                let turnover = s + self.markets.supply[cell] + self.markets.demand[cell];
                if s.is_nan()
                    || s < 0.0
                    || (held - s).abs() > GOODS_TOLERANCE * turnover.max(held).max(1.0)
                {
                    let detail = format!("province {i} good {g}: stock {s}, market holds {held}");
                    return fail("inventory", detail);
                }
            }
        }
        drop(span);
        let _span = timing::span("end.transit", timing::NONE);
        let in_flight = self.pipeline.in_flight_cached();
        for (g, &account) in lay.accounts.transit.iter().enumerate() {
            let (flight, held) = (in_flight[g], self.ledger.goods(account, g));
            // the account is filled with differences of market holdings, so it carries their
            // rounding, a few ulps of each market's turnover: shipments far below a market's
            // stock can vanish from it
            let turnover: f64 = (0..lay.accounts.market.len())
                .map(|i| i * ng + g)
                .map(|c| {
                    self.markets.inventory[c] + self.markets.supply[c] + self.markets.demand[c]
                })
                .sum();
            let rounding = TRANSIT_ROUNDING * turnover;
            if (held - flight).abs() > GOODS_TOLERANCE * flight.max(held).max(1.0) + rounding {
                return fail(
                    "transit",
                    format!("good {g}: pipeline {flight}, account {held}"),
                );
            }
            // ADR 0200: what T2b created less what it destroyed is its selection less its melt
            let sc = &self.scratch;
            let (made, due) = (sc.dispatch_made[g], sc.dispatch_due[g]);
            let gap = (made - due).abs();
            if gap.is_nan() || gap > GOODS_TOLERANCE * sc.dispatch_scale[g].max(1.0) + rounding {
                return fail(
                    "selection",
                    format!("good {g}: dispatch made {made}, selection less melt {due}"),
                );
            }
        }
        Ok(())
    }

    /// [`State::end_tick`]: the accounts that end a tick at zero, public budgets and banks.
    fn check_accounts(&self, tick: u32) -> Result<(), Violation> {
        let (ng, lay) = (self.inputs.n_goods(), &*self.layout);
        let fail = |invariant, detail| Err(Violation::new(tick, invariant, detail));
        let _span = timing::span("end.gateway", timing::NONE);
        if let Some(a) = lay
            .accounts
            .gateway
            .iter()
            .find(|&&a| self.ledger.money_wide(a) != 0)
        {
            let detail = format!("gateway account {a:?} holds {}", self.ledger.money_wide(*a));
            return fail("gateway clearing", detail);
        }
        for &a in &lay.accounts.gateway {
            if let Some(g) = (0..ng).find(|&g| self.ledger.goods(a, g).abs() > GOODS_TOLERANCE) {
                let detail = format!(
                    "gateway account {a:?} holds {} of good {g}",
                    self.ledger.goods(a, g)
                );
                return fail("gateway clearing", detail);
            }
        }
        if let Some(a) = lay.accounts.transfer
            && self.ledger.money_wide(a) != 0
        {
            let detail = format!("world transfer account holds {}", self.ledger.money_wide(a));
            return fail("transfers", detail);
        }
        if let Some(a) = lay.accounts.foreign
            && self.ledger.money_wide(a) != 0
        {
            let detail = format!("world dividend account holds {}", self.ledger.money_wide(a));
            return fail("foreign dividends", detail);
        }
        if let Some(detail) = self.budget_violation() {
            return fail("budget", detail);
        }
        if let Some(detail) = self.banks_violation() {
            return fail("banks", detail);
        }
        Ok(())
    }

    /// [`State::end_tick`]: inputs used, goods sent and income paid.
    fn check_flows(&self, tick: u32) -> Result<(), Violation> {
        let (ng, nt) = (self.inputs.n_goods(), self.inputs.goods.traded);
        let (inp, lay) = (&*self.inputs, &*self.layout);
        let fail = |invariant, detail| Err(Violation::new(tick, invariant, detail));
        let span = timing::span("end.leontief", timing::NONE);
        let sc = &self.scratch;
        // the first failing enterprise in index order, as the serial scan reports it
        let leontief = (0..inp.n_enterprises())
            .into_par_iter()
            .find_map_first(|e| {
                let province = inp.enterprises.province[e] as usize;
                for k in 0..ng {
                    let traded = k < nt;
                    let (used, before) = (sc.input_used[e * ng + k], sc.input_before[e * ng + k]);
                    // under S24 an input with phi < 1 may run out: used = min(coef_k Y, M_k),
                    // traded (ADR 0578) or local (ADR 0579, #1024)
                    let want = lay.coef[e][k] * sc.produced[e];
                    let want = if self.params.critical_inputs {
                        want.min(before)
                    } else {
                        want
                    };
                    let gap = (used - want).abs();
                    let tolerance = if traded {
                        LEONTIEF_TOLERANCE * want.max(before)
                    } else {
                        (LEONTIEF_TOLERANCE + CHAIN_STOP_TOLERANCE) * want.max(before)
                            + market_drain_tolerance(ng) * sc.drawn[province * ng + k]
                    };
                    if gap.is_nan() || gap > tolerance {
                        return Some(format!(
                            "enterprise {e} used {used} of good {k}, a Y = {want}"
                        ));
                    }
                }
                None
            });
        if let Some(detail) = leontief {
            return fail("leontief", detail);
        }

        drop(span);
        let span = timing::span("end.dispatch", timing::NONE);
        let traded: Vec<usize> = (0..nt).collect();
        let m = &self.markets;
        for (cell, (&sent, &sold)) in sc.dispatched.iter().zip(&m.sales).enumerate() {
            let (o, g) = (cell / ng, cell % ng);
            let Ok(t) = traded.binary_search(&g) else {
                continue;
            };
            // products below the normal range round absolutely: what the kernel carries for
            // them, and a subnormal fill's own rounding of avail / D
            let r = &sc.sourced[t];
            let f = sc.fill[cell];
            let below = |x: f64| {
                if x < f64::MIN_POSITIVE {
                    f64::from_bits(1)
                } else {
                    0.0
                }
            };
            // nothing was dispatched before a world's first T2b, so nothing was rounded
            let rounding = r.shipped_rounding.get(o).copied().unwrap_or(0.0)
                + f[0] * r.orders_rounding[o][0]
                + f[1] * r.orders_rounding[o][1]
                + below(f[0]) * m.demand_int[cell]
                + below(f[1]) * m.demand_hh[cell];
            let gap = (sent - sold).abs();
            if gap.is_nan() || gap > dispatch_tolerance(sent, sold, rounding) {
                let detail = format!("cell {cell}: dispatched {sent} of sales {sold}");
                return fail("dispatch mass", detail);
            }
        }

        // pops hold the first account IDs; the ledger tallies the income flows per account
        // as it posts them, the sum the journal gives, in i128 on every account (#1446)
        drop(span);
        let _span = timing::span("end.income", timing::NONE);
        let credited = |k: usize| self.ledger.tally(AccountId(k as u32));
        if let Some(k) = (0..inp.n_pops()).find(|&k| credited(k) != i128::from(sc.income_paid[k])) {
            let detail = format!(
                "pop {k}: journal credits {}, income paid {}",
                credited(k),
                sc.income_paid[k]
            );
            return fail("income", detail);
        }
        Ok(())
    }
}

/// The place of an account in `run`, or `usize::MAX`.
pub(crate) fn place_in(run: &[AccountId]) -> impl Fn(AccountId) -> usize + Sync {
    let lo = run.iter().map(|a| a.0).min().unwrap_or(0);
    let len = run.iter().map(|a| a.0 - lo + 1).max().unwrap_or(0);
    let mut place = vec![usize::MAX; len as usize];
    for (at, a) in run.iter().enumerate() {
        place[(a.0 - lo) as usize] = at;
    }
    move |a| (place.get(a.0.wrapping_sub(lo) as usize)).map_or(usize::MAX, |&at| at)
}
