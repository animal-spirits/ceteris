//! The snapshot codec: hashes, parameters, trade, sourcing validation and `Encode`.

use super::*;

fn encode_hash(e: &mut Encoder, h: &Hash) {
    h.iter().for_each(|&b| e.u8(b));
}

pub(super) fn decode_hash(d: &mut Decoder) -> Result<Hash, DecodeError> {
    let mut h = [0u8; 32];
    for b in &mut h {
        *b = d.u8()?;
    }
    Ok(h)
}

/// `params` as snapshots carry them; S09 only where the inputs have more than one vintage, S22
/// only where they have transfer shares, S23 and P153 only where they have drifts and S24 only
/// where they have binding weights, as in [`static_digest`], since without them every setting
/// runs identically.
fn encode_params(
    e: &mut Encoder,
    params: &EconParams,
    one_vintage: bool,
    transfers_on: bool,
    has_drift: bool,
    has_phi: bool,
) {
    // destructured so a new parameter cannot be left out of snapshots
    let EconParams {
        sigma_demand,
        pigl,
        sigma_fl,
        kappa_w,
        delta_w,
        eta,
        edu_eff,
        frictionless,
        rationing,
        technology,
        write_off_months,
        transfers,
        drift,
        drift_half_life,
        critical_inputs,
        fixed_prices,
        clearing_prices,
    } = params;
    let Pigl {
        sigma_b,
        phi,
        gamma,
        theta,
        eps,
    } = pigl;
    e.f64s(&[*sigma_demand, *sigma_fl, *kappa_w, *delta_w, *eta]);
    e.f64s(&[*sigma_b, *phi, *gamma, *eps]);
    e.f64s(theta);
    e.f64s(edu_eff);
    // fixed prices (ADR 0911) beside the frictionless switch only when on, so a run without
    // them keeps its bytes
    if *clearing_prices {
        e.bools(&[*frictionless, *fixed_prices, true]);
    } else if *fixed_prices {
        e.bools(&[*frictionless, true]);
    } else {
        e.bools(&[*frictionless]);
    }
    e.u8(*rationing as u8);
    if !one_vintage {
        e.u8(*technology as u8);
    }
    e.f64(*write_off_months);
    if transfers_on {
        e.u8(*transfers as u8);
    }
    if has_drift {
        e.bools(&[*drift]);
        e.f64(*drift_half_life);
    }
    if has_phi {
        e.bools(&[*critical_inputs]);
    }
}

fn decode_array<const N: usize>(d: &mut Decoder, what: &str) -> Result<[f64; N], DecodeError> {
    let v = d.f64s()?;
    let n = v.len();
    v.try_into()
        .map_err(|_| DecodeError(format!("{what}: {n} entries, want {N}")))
}

/// Decodes [`encode_params`]; with one vintage S09 is `technology`, without transfer shares S22
/// is `transfers`, without drifts S23 and P153 are `drift` and without binding weights S24 is
/// `critical`, the restoring world's. Parameters outside their domains
/// ([`EconParams::validate`]) are refused.
pub(super) fn decode_params(
    d: &mut Decoder,
    (one_vintage, technology): (bool, Technology),
    (transfers_on, transfers): (bool, Transfers),
    (has_drift, drift): (bool, (bool, f64)),
    (has_phi, critical): (bool, bool),
) -> Result<EconParams, DecodeError> {
    let [sigma_demand, sigma_fl, kappa_w, delta_w, eta] = decode_array(d, "econ parameters")?;
    let [sigma_b, phi, gamma, eps] = decode_array(d, "PIGL parameters")?;
    let theta = decode_array(d, "PIGL theta")?;
    let edu_eff = decode_array(d, "education efficiencies")?;
    let (frictionless, fixed_prices, clearing_prices) = match d.bools()?[..] {
        [f] => (f, false, false),
        [f, true] => (f, true, false),
        [f, x, true] => (f, x, true),
        ref v => return Err(DecodeError(format!("switch: {} entries, want 1", v.len()))),
    };
    let rationing = match d.u8()? {
        0 => Rationing::Priority,
        1 => Rationing::Proportional,
        2 => Rationing::Mixed,
        b => return Err(DecodeError(format!("rationing {b}"))),
    };
    let technology = if one_vintage {
        technology
    } else {
        match d.u8()? {
            0 => Technology::PuttyClay,
            1 => Technology::FixedLeontief,
            b => return Err(DecodeError(format!("technology {b}"))),
        }
    };
    let params = EconParams {
        sigma_demand,
        pigl: Pigl {
            sigma_b,
            phi,
            gamma,
            theta,
            eps,
        },
        sigma_fl,
        kappa_w,
        delta_w,
        eta,
        edu_eff,
        frictionless,
        rationing,
        technology,
        write_off_months: d.f64()?,
        transfers: if transfers_on {
            match d.u8()? {
                0 => Transfers::Off,
                1 => Transfers::FixedShares,
                2 => Transfers::ObservedPath,
                b => return Err(DecodeError(format!("transfers {b}"))),
            }
        } else {
            transfers
        },
        drift: if has_drift {
            let [on] = decode_array_bool(d)?;
            on
        } else {
            drift.0
        },
        drift_half_life: if has_drift { d.f64()? } else { drift.1 },
        critical_inputs: if has_phi {
            let [on] = decode_array_bool(d)?;
            on
        } else {
            critical
        },
        fixed_prices,
        clearing_prices,
    };
    params.validate().map_err(DecodeError)?;
    Ok(params)
}

fn decode_array_bool(d: &mut Decoder) -> Result<[bool; 1], DecodeError> {
    let v = d.bools()?;
    let n = v.len();
    v.try_into()
        .map_err(|_| DecodeError(format!("switch: {n} entries, want 1")))
}

fn encode_trade(e: &mut Encoder, trade: &TradeParams) {
    // destructured so a new parameter cannot be left out of snapshots
    let TradeParams {
        // the inputs' goods
        goods: _,
        theta,
        theta_class,
        freight_class,
        theta_scale,
        coverage,
        kappa1,
        gain_share,
        kappa2,
        c_max,
        c_max_wage,
        expectation_gain,
        border_nu,
        time_cost,
        theta_r,
        bulk_sea,
        bulk_port,
        rho,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
        storage_gain,
        anchor,
        re_storage,
    } = trade;
    e.f64s(theta);
    // the classes of freight follow where they are not those of the trade elasticity, so the ten goods keep their bytes
    let own_freight = freight_class != theta_class;
    let classes = theta_class
        .iter()
        .chain(own_freight.then_some(freight_class).into_iter().flatten());
    e.count(theta_class.len() * (1 + usize::from(own_freight)));
    classes.for_each(|&c| e.u8(c));
    e.f64s(&[
        *theta_scale,
        *kappa1,
        *gain_share,
        *kappa2,
        // RFC 0371: the wage clip in the slot of the one clip of prices and wages, the price
        // clip of every good in the storable clip's, so a world at the defaults keeps its bytes
        *c_max_wage,
        *c_max,
        *expectation_gain,
        *theta_r,
        *storage_gain,
    ]);
    for column in [
        coverage,
        border_nu,
        time_cost,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
    ] {
        e.f64s(column);
    }
    e.f64s(bulk_sea);
    e.f64s(bulk_port);
    e.f64s(rho);
    // the snapshot is restored into a world with the same setting, so off writes nothing
    if let Some(a) = anchor {
        let gains = [a.kappa_r_traded, a.kappa_r_local, a.kappa_b, a.kappa_m];
        // a fifth entry marks the E3 package, so worlds without it keep their bytes
        if a.e3 {
            e.f64s(&[gains[0], gains[1], gains[2], gains[3], 1.0]);
        } else {
            e.f64s(&gains);
        }
    }
    // likewise the storage switch (ADR 0542)
    if let Some(re) = re_storage {
        encode_re_storage(e, re);
    }
}

pub(super) fn encode_re_storage(e: &mut Encoder, re: &ReStorage) {
    let ReStorage { sigma, normal_gain } = re;
    e.f64s(sigma);
    e.f64(*normal_gain);
}

/// `anchored` and `re_storage` are the restoring world's settings, which the snapshot has.
pub(super) fn decode_trade(
    d: &mut Decoder,
    goods: &Goods,
    anchored: bool,
    re_storage: bool,
) -> Result<TradeParams, DecodeError> {
    let theta = d.f64s()?;
    let mut theta_class = (0..d.count()?)
        .map(|_| d.u8())
        .collect::<Result<Vec<_>, _>>()?;
    let own_freight = theta_class.len() == 2 * theta.len() && !theta.is_empty();
    let freight_class = if own_freight {
        theta_class.split_off(theta.len())
    } else {
        theta_class.clone()
    };
    let [
        theta_scale,
        kappa1,
        gain_share,
        kappa2,
        c_max_wage,
        c_max,
        expectation_gain,
        theta_r,
        storage_gain,
    ] = decode_array(d, "trade parameters")?;
    let mut columns = Vec::with_capacity(7);
    for _ in 0..7 {
        columns.push(d.f64s()?);
    }
    let [
        coverage,
        border_nu,
        time_cost,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
    ]: [Vec<f64>; 7] = columns.try_into().expect("seven columns");
    let trade = TradeParams {
        goods: goods.clone(),
        theta,
        theta_class,
        freight_class,
        theta_scale,
        coverage,
        kappa1,
        gain_share,
        kappa2,
        c_max,
        c_max_wage,
        expectation_gain,
        border_nu,
        time_cost,
        theta_r,
        bulk_sea: d.f64s()?,
        bulk_port: d.f64s()?,
        rho: d.f64s()?,
        storage_loss,
        storage_cost,
        speculation,
        convenience,
        storage_gain,
        anchor: if anchored {
            let (gains, e3) = match *d.f64s()?.as_slice() {
                [a, b, c, m] => ([a, b, c, m], false),
                [a, b, c, m, _] => ([a, b, c, m], true),
                _ => return Err(DecodeError("price anchor".into())),
            };
            let [kappa_r_traded, kappa_r_local, kappa_b, kappa_m] = gains;
            Some(PriceAnchor {
                kappa_r_traded,
                kappa_r_local,
                kappa_b,
                kappa_m,
                e3,
            })
        } else {
            None
        },
        re_storage: if re_storage {
            Some(ReStorage {
                sigma: d.f64s()?,
                normal_gain: d.f64()?,
            })
        } else {
            None
        },
    };
    trade.check_goods().map_err(DecodeError)?;
    if let Some(class) = trade.rho.iter().position(|&r| !(r > 0.0 && r <= 1.0)) {
        return Err(DecodeError(format!(
            "invalid short-run adjustment rate for class {class}"
        )));
    }
    Ok(trade)
}

pub(super) fn validate_sourcing_state(
    markets: &Markets,
    trade: &TradeParams,
    smooth: &[f64],
    n_countries: usize,
    country: impl Fn(usize) -> usize,
) -> Result<(), DecodeError> {
    let ng = trade.goods.n();
    let partial = trade.partial_adjustment();
    if !partial || !smooth.is_empty() {
        let len = if partial { n_countries * ng } else { 0 };
        expect_len("smoothed prices", smooth.len(), len)?;
    }
    if smooth.iter().any(|p| !p.is_finite()) {
        return Err(DecodeError("nonfinite smoothed price".into()));
    }
    for (cell, (&price, &active)) in markets.price.iter().zip(&markets.active).enumerate() {
        if active && trade.goods.is_traded(cell % ng) && !(price.is_finite() && price > 0.0) {
            return Err(DecodeError(format!(
                "invalid active traded market price at cell {cell}"
            )));
        }
    }
    if !partial {
        return Ok(());
    }
    let traded = (0..ng).filter(|&g| trade.goods.is_traded(g));
    let theta: Vec<f64> = traded.map(|g| trade.theta[g] * trade.theta_scale).collect();
    if let Some(g) = theta.iter().position(|t| !(t.is_finite() && *t > 0.0)) {
        return Err(DecodeError(format!(
            "invalid trade elasticity for good {g}"
        )));
    }
    let index = country_prices(markets, &[], &theta, (n_countries, ng), country);
    for (at, price) in index.into_iter().enumerate() {
        let (g, Some(price)) = (at % ng, price) else {
            continue;
        };
        let held = smooth.get(at).copied().filter(|&x| x != NO_SELLER_YET);
        let next = next_smoothed_price(price, theta[g], trade.rho_of(g), held);
        let weight = sourcing_weight_price(price, theta[g], next);
        if !(next.is_finite() && weight.is_finite() && weight > 0.0) {
            return Err(DecodeError(format!(
                "invalid smoothed price of good {g} in country {}",
                at / ng
            )));
        }
    }
    Ok(())
}

impl Encode for EconWorld {
    /// The inputs' digest without the network, the network's digest, the applied tariffs, NTBs
    /// and export taxes (edits change them mid-run) and both parameter sets, then the dynamic state.
    fn encode(&self, e: &mut Encoder) {
        encode_hash(e, &self.base_digest);
        encode_hash(e, &self.network_digest);
        // tariffs, then the NTB factors and the export taxes when either is set: with an
        // export tax the NTB block is written in full, 1 where the table is empty (ADR 0908),
        // so an empty export-tax table adds no bytes
        let wedges = &self.inputs.wedges;
        let ones;
        let ntb = if wedges.export_tax.is_empty() || !wedges.ntb.is_empty() {
            &wedges.ntb
        } else {
            ones = vec![1.0f32; wedges.tariff.len()];
            &ones
        };
        let tariff: Vec<u32> = wedges
            .tariff
            .iter()
            .chain(ntb)
            .chain(&wedges.export_tax)
            .map(|t| t.to_bits())
            .collect();
        e.u32s(&tariff);
        encode_params(
            e,
            &self.params,
            self.inputs.one_vintage(),
            self.inputs.has_transfers(),
            self.inputs.has_drift(),
            self.inputs.has_phi(),
        );
        encode_trade(e, &self.trade);
        self.ledger.encode(e);
        self.markets.encode(e);
        // Q_bar, written only under the storage switch (ADR 0538)
        if let Some(re) = &self.markets.re {
            e.f64s(&re.normal);
        }
        self.pipeline.encode(e);
        for column in [
            &self.wage,
            &self.employment,
            &self.employed,
            &self.income,
            &self.output,
            &self.sales,
            &self.profit,
            &self.price_index,
        ] {
            e.f64s(column);
        }
        e.f64s(&[self.expected_inflation, self.price_level]);
        if self.trade.anchor.is_some() {
            match self.anchor_base {
                Some((i0, m0)) => e.f64s(&[i0, m0]),
                None => e.f64s(&[]),
            }
        }
        if self.trade.anchor.is_some_and(|a| a.e3) {
            e.f64s(&self.consigned);
            match &self.anchor_chain {
                Some(c) => {
                    e.f64s(&c.price);
                    e.bools(&c.bought);
                    e.f64s(&[c.level]);
                }
                None => {
                    e.f64s(&[]);
                    e.bools(&[]);
                    e.f64s(&[]);
                }
            }
        }
        e.u32s(&self.wage_clip_ticks);
        // the lagged crossings are state; under instant adjustment there are none
        if self.trade.partial_adjustment() {
            e.f64s(&self.kernel.crossing_k());
        } else {
            e.f64s(&[]);
        }
        e.f64s(&self.smooth);
        if let Some((demography, cohorts)) = &self.pop {
            demography.encode(cohorts, e);
            self.people.encode(e);
            if let Some((dis, cov)) = &self.disease {
                dis.encode(cov, e);
            }
            if let Some(m) = &self.migration {
                m.encode(e);
                if let Some(s) = &self.settlement {
                    s.encode(e);
                }
            }
        }
        if let Some(s) = &self.segments {
            s.encode(e);
        }
        if let Some(m) = &self.monetary {
            m.encode(e);
        }
        if let Some(g) = &self.fiscal {
            g.encode(e);
        }
        if let Some(p) = &self.energy {
            p.encode(e);
        }
        if let Some(c) = &self.state_cells {
            c.encode(e);
        }
        if let Some(c) = &self.capital {
            c.encode(e);
        }
        if let Some(c) = &self.currencies {
            c.encode(e);
        }
        if let Some(c) = &self.consumption {
            c.encode(e);
        }
        if let Some(b) = &self.banks {
            b.encode(e);
        }
        if let Some(f) = &self.firms {
            f.encode(e);
        }
        if let Some(h) = &self.housing {
            h.encode(e);
        }
        if let Some(r) = &self.risk {
            r.encode(e);
        }
        if let Some(p) = &self.payouts {
            p.encode(e);
        }
        if let Some(d) = &self.dear_money {
            d.encode(e);
        }
        if let Some(l) = &self.lending_limits {
            l.encode(e);
        }
        if let Some(f) = &self.forecasts {
            f.encode(e);
        }
        if let Some(x) = &self.export_prices {
            x.encode(e);
        }
        if self.markets.markdowns {
            e.u32(MARKDOWNS_TAG);
        }
        if self.gradual_refill {
            e.u32(REFILL_TAG);
        }
        if self.full_cost {
            e.u32(FULL_COST_TAG);
        }
        if self.outside_option {
            e.u32(OUTSIDE_OPTION_TAG);
        }
        if self.contract_shares {
            e.u32(CONTRACT_SHARES_TAG);
        }
        if let Some(x) = &self.epidemics {
            x.encode(e);
        }
        if let Some(x) = &self.chokepoints {
            x.encode(e);
        }
        if let Some(x) = &self.growth {
            x.encode(e);
        }
        if let Some(x) = &self.catch_up {
            x.encode(e);
        }
        if let Some(x) = &self.sector_growth {
            x.encode(e);
        }
        if self.moving_parity {
            e.u32(MOVING_PARITY_TAG);
        }
        if self.slow_farms {
            e.u32(SLOW_FARMS_TAG);
        }
        if self.slow_layoffs {
            e.u32(SLOW_LAYOFFS_TAG);
        }
        if let Some(x) = &self.stock_credit {
            x.encode(e);
        }
        if self.stocked_prices {
            e.u32(STOCKED_TAG);
        }
        if self.essentials.is_some() {
            e.u32(ESSENTIALS_TAG);
        }
        if self.anchored_expectations {
            e.u32(ANCHORED_TAG);
        }
        if let Some(x) = &self.pay_growth {
            x.encode(e);
        }
        if let Some(x) = &self.lent_deficits {
            x.encode(e);
        }
        if let Some(left) = self.transfer_fade {
            e.u32(TRANSFER_FADE_TAG);
            e.f64(left);
        }
        if let Some(x) = &self.fuel_saving {
            x.encode(e);
        }
        if let Some(x) = &self.oil_market {
            x.encode(e);
        }
        if let Some(x) = &self.input_choice {
            x.encode(e);
        }
        if self.demand_base.is_some() {
            e.u32(DEMAND_TAG);
            for within in self.household_wants() {
                e.f64s(&within);
            }
        }
        // only between a money scale and the tick that takes its postings over (ADR 0909)
        if let Some(from) = self.scratch.money_scaled {
            crate::money_scale::encode_pending(&self.ledger, from, e);
        }
        // last, and only with a logging section on or an event logged, so the bytes of a run
        // with every logging section off are those it had before the log (RFC 0509)
        if self.logging() || !self.events.events().is_empty() {
            crate::events::encode(&self.events, e);
        }
    }
}

/// Tag of the household-weights section a snapshot carries after a demand-shift edit (ADR 0422).
pub(super) const DEMAND_TAG: u32 = 0x3A6E_6F06;
/// Marks a world whose sellers mark down excess stock (RFC 0592).
pub(super) const MARKDOWNS_TAG: u32 = 0x3A6E_6F0C;
/// Marks gradual refills of local goods on (RFC 0602).
pub(super) const REFILL_TAG: u32 = 0x3A6E_6F0D;
/// Marks a world whose sellers ask their full cost when short of goods (RFC 0626).
pub(super) const FULL_COST_TAG: u32 = 0x3A6E_6F2B;

/// Marks a run whose wage floor moves with what work pays (RFC 0661).
pub(super) const OUTSIDE_OPTION_TAG: u32 = 0x3A6E_6F4D;

/// Marks a run that shares scarce local goods by contract (RFC 0667).
pub(super) const CONTRACT_SHARES_TAG: u32 = 0x3A6E_6F4E;
/// Marks a parity that moves (RFC 0694).
pub(super) const MOVING_PARITY_TAG: u32 = 0x3A6E_6F56;
/// Marks farms that change their hiring slowly (RFC 0702).
pub(super) const SLOW_FARMS_TAG: u32 = 0x3A6E_6F5A;
/// Marks a world whose enterprises let no more of their workers go in a month than left in the worst month of the record.
pub(super) const SLOW_LAYOFFS_TAG: u32 = 0x3A6E_6F5D;
/// Marks a world whose sellers' prices look at their stock (RFC 0716).
pub(super) const STOCKED_TAG: u32 = 0x3A6E_6F62;
/// Opens nothing: basic food and energy come first (RFC 0720).
pub(super) const ESSENTIALS_TAG: u32 = 0x3A6E_6F64;
/// Marks a world whose people expect their central bank's target in part.
pub(super) const ANCHORED_TAG: u32 = 0x3A6E_6F5E;
/// Marks what is left of transfers that fade (RFC 0694).
pub(super) const TRANSFER_FADE_TAG: u32 = 0x3A6E_6F57;

pub(super) fn expect_len(what: &str, got: usize, want: usize) -> Result<(), DecodeError> {
    if got == want {
        Ok(())
    } else {
        Err(DecodeError(format!(
            "{what}: {got} entries, world has {want}"
        )))
    }
}
