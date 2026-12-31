//! Base income, preferences, wage floors and base delivered prices.

use super::*;

/// Population of each province's pops and of each country's pops.
pub(super) fn pop_people(inp: &EconInputs) -> (Vec<f64>, Vec<f64>) {
    let (mut province, mut country) = (vec![0.0; inp.n_provinces()], vec![0.0; inp.n_countries()]);
    for k in 0..inp.n_pops() {
        let i = inp.pops.province[k] as usize;
        province[i] += inp.pops.population[k];
        country[inp.country_of(i)] += inp.pops.population[k];
    }
    (province, country)
}

/// The profit pool of each country at the base point: sum (1 - f) (1 - s_L) VA0 over its
/// enterprises, plus its owner share of every host's foreign-owned sum f (1 - s_L) VA0 (ADR 0310).
pub(super) fn base_profit_pool(inp: &EconInputs) -> Vec<f64> {
    let nc = inp.n_countries();
    let (mut pool, mut abroad) = (vec![0.0; nc], vec![0.0; nc]);
    for e in 0..inp.n_enterprises() {
        let c = inp.country_of(inp.enterprises.province[e] as usize);
        let profit = (1.0 - inp.ent_s_l(e)) * inp.enterprises.va0[e];
        let f = inp.ent_foreign(e);
        pool[c] += (1.0 - f) * profit;
        abroad[c] += f * profit;
    }
    inp.pay_abroad(&abroad, &mut pool);
    pool
}

/// Household income per province at the base point, rebates aside: wages w0 (1 - u*) L^s
/// plus its pops' dividend shares of their country's profit pool sum (1 - s_L) VA0 (national
/// ownership; by population, or by wealth, ADR 0104). As
/// `ceteris_reference::io::Inputs::base_income`.
pub fn base_income(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let supply = inp.labour_supply(&params.edu_eff);
    let pool = base_profit_pool(inp);
    // by population as N_i / N_c, the order of the hashes before ADR 0104
    let share = if inp.pops.dividend.is_empty() {
        let (people, country_people) = pop_people(inp);
        (0..inp.n_provinces())
            .map(|i| {
                let n = country_people[inp.country_of(i)];
                if n > 0.0 { people[i] / n } else { 0.0 }
            })
            .collect()
    } else {
        let mut share = vec![0.0; inp.n_provinces()];
        for (k, &d) in inp.pops.dividend.iter().enumerate() {
            share[inp.pops.province[k] as usize] += d;
        }
        share
    };
    (0..inp.n_provinces())
        .map(|i| {
            let c = inp.country_of(i);
            let u = inp.countries.u_star[c];
            inp.provinces.w0[i] * (1.0 - u) * supply[i] + share[i] * pool[c]
        })
        .collect()
}

/// Base spending per person of each country: its provinces' [`base_income`] over its pops'
/// population, 0 for a country without people. As `ceteris_reference::io::Inputs::base_spend`.
pub fn base_spend(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let nc = inp.n_countries();
    let (mut spend, mut people) = (vec![0.0; nc], vec![0.0; nc]);
    for (i, income) in base_income(inp, params).into_iter().enumerate() {
        spend[inp.country_of(i)] += income;
    }
    for k in 0..inp.n_pops() {
        people[inp.country_of(inp.pops.province[k] as usize)] += inp.pops.population[k];
    }
    // a country without people (an uninhabited territory keeps a gateway) spends nothing
    spend
        .iter()
        .zip(&people)
        .map(|(s, &n)| if n > 0.0 { s / n } else { 0.0 })
        .collect()
}

/// Base income per person of each pop, rebates aside (ADR 0094): w0 (1 - u*) times its
/// effective labour, plus its dividend share of its country's base profit pool, over its
/// population; 0 without people. As `ceteris_reference::io::Inputs::pop_base_income`.
pub fn pop_base_income(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let pool = base_profit_pool(inp);
    let dividend = inp.pop_dividend_shares();
    (0..inp.n_pops())
        .map(|k| {
            let i = inp.pops.province[k] as usize;
            let c = inp.country_of(i);
            let n = inp.pops.population[k];
            if n > 0.0 {
                let effective =
                    params.edu_eff[usize::from(inp.pops.edu[k])] * inp.pops.labour_force[k];
                let wage = inp.provinces.w0[i] * (1.0 - inp.countries.u_star[c]) * effective;
                (wage + dividend[k] * pool[c]) / n
            } else {
                0.0
            }
        })
        .collect()
}

/// Per country, the calibrated PIGL weights (`Countries::pigl`) or else the weights inverted
/// jointly over its pops at the data state's prices (1 for traded goods, p_c for local goods,
/// ADR 0098), each at its [`pop_base_income`] and weighted by its base
/// spending (ADR 0094), and the within-pop log income dispersion every pop of the country uses,
/// which the weights carry. Panics where a country's shares cannot be inverted
/// (`invert_pigl_pops`).
pub fn household_preferences(
    inp: &EconInputs,
    params: &EconParams,
) -> (Vec<PiglWeights>, Vec<f64>) {
    let ng = inp.n_goods();
    let weights = match &inp.countries.pigl {
        Some(w) => w.clone(),
        None => {
            let income = pop_base_income(inp, params);
            let mut pops = vec![Vec::new(); inp.n_countries()];
            for k in 0..inp.n_pops() {
                pops[inp.country_of(inp.pops.province[k] as usize)].push(k);
            }
            pops.iter()
                .enumerate()
                .map(|(c, members)| {
                    let people: Vec<(f64, f64)> = members
                        .iter()
                        .map(|&k| (inp.pops.population[k], income[k]))
                        .collect();
                    let sigma = within_sigma(inp.countries.gini[c], &people);
                    let split = Split::of(inp, c);
                    let at: Vec<PopAt> = members
                        .iter()
                        .zip(&people)
                        .map(|(&k, &(n, m))| PopAt {
                            price: (0..ng)
                                .map(|g| inp.data_state_price(inp.pops.province[k] as usize, g))
                                .collect(),
                            income: split.household * m,
                            spend: n * split.household * m,
                        })
                        .collect();
                    let mut w =
                        invert_pigl_pops(&split.omega, &inp.goods.category, &at, sigma, params);
                    (w.gov, w.inv) = (split.gov, split.inv);
                    w
                })
                .collect()
        }
    };
    let sigma = weights.iter().map(|w| w.sigma).collect();
    (weights, sigma)
}

/// A country's final demand split over its demanders at the data (ADR 0099): households' part
/// of the final demand shares, the spending shares of government and investment (their parts
/// over all final demand, empty without the split) and the households' share of spending.
struct Split {
    omega: Vec<f64>,
    gov: Vec<f64>,
    inv: Vec<f64>,
    household: f64,
}

impl Split {
    fn of(inp: &EconInputs, c: usize) -> Split {
        let (omega, cs) = (&inp.countries.omega[c], &inp.countries);
        if cs.gov.is_empty() {
            return Split {
                omega: omega.to_vec(),
                gov: Vec::new(),
                inv: Vec::new(),
                household: 1.0,
            };
        }
        let total: f64 = omega.iter().sum();
        let (gov, inv) = (&cs.gov[c], &cs.inv[c]);
        let hh: Vec<f64> = (0..omega.len())
            .map(|g| (omega[g] - gov[g] - inv[g]).max(0.0))
            .collect();
        let gov: Vec<f64> = gov.iter().map(|x| x / total).collect();
        let inv: Vec<f64> = inv.iter().map(|x| x / total).collect();
        Split {
            // as `PiglWeights::household_share`, so the run spends what was inverted
            household: 1.0 - gov.iter().sum::<f64>() - inv.iter().sum::<f64>(),
            omega: hh,
            gov,
            inv,
        }
    }
}

/// Each province's frictionless wage floor at base consumer prices, z w0 / P0 (ADRs 0567,
/// 0568): z [`crate::systems::NON_EMPLOYMENT_VALUE`], P0 the province's row of
/// [`price_index_weights`] over its base delivered prices, unreachable goods left out, as
/// `ceteris_reference::model::Model::ln_floor`.
pub fn wage_floors(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let weights = price_index_weights(inp, params);
    let ng = inp.n_goods();
    inp.provinces
        .base_price
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let a = &weights[i * ng..(i + 1) * ng];
            let (num, den) = a
                .iter()
                .zip(q)
                .filter(|(_, q)| q.is_finite())
                .fold((0.0, 0.0), |(n, d), (a, q)| (n + a * q, d + a));
            crate::systems::NON_EMPLOYMENT_VALUE * inp.provinces.w0[i] * den / num
        })
        .collect()
}

/// Base household consumption quantities at prices 1, the weights of the world price index
/// over buyer prices: each country's final demand shares times the province's
/// [`base_income`], `[province * ng + g]`. The same weights as
/// `ceteris_reference::io::Inputs::index_weights`, so V1 normalizes run and reference alike.
pub fn price_index_weights(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let ng = inp.n_goods();
    let base = base_income(inp, params);
    let mut out = vec![0.0; inp.n_provinces() * ng];
    for i in 0..inp.n_provinces() {
        let c = inp.country_of(i);
        let income = base[i];
        let omega = &inp.countries.omega[c];
        let total: f64 = omega.iter().sum();
        for g in 0..ng {
            out[i * ng + g] = omega[g] / total * income;
        }
    }
    out
}

/// Whether a world of `inp` under `params` pays transfers (ADR 0100): S22 on and some share
/// nonzero.
pub fn transfers_on(inp: &EconInputs, params: &EconParams) -> bool {
    params.transfers != Transfers::Off && inp.has_transfers()
}

/// Creates `change` of `good` in `account`, or destroys `-change` of it.
pub(crate) fn adjust_stock(ledger: &mut Ledger, account: AccountId, good: usize, change: f64) {
    if change >= 0.0 {
        ledger.create(account, good, change);
    } else {
        ledger.destroy(account, good, -change);
    }
}

/// What was bought at the base prices, a quantity (RFC 0709): [`price_index_weights`] is what was spent, and this over the base
/// delivered price of each cell. 0 where nothing arrived.
pub fn basket(inp: &EconInputs, params: &EconParams) -> Vec<f64> {
    let price = inp.provinces.base_price.iter().flatten();
    (price_index_weights(inp, params).iter().zip(price))
        .map(|(spent, price)| spent / price)
        .collect()
}

/// Buyer prices of every cell, `[province * ng + g]`, with origins posting `price` on
/// `active` markets: a traded good's buyer price q_d = Gamma_d P_d (ADR 0200; `gamma` one
/// column per traded good; infinite where no active origin is reachable) and the expected
/// months in transit (`lead`, the arrival slots of `source` and `dispatch` of one unit at every
/// destination, weighted by the units arriving); a local good's posted price, lead 0.
/// `sourced` holds one sourcing per traded good, left at the unit spending: T2 sources the
/// same good at the same prices on it again, and `source` then reuses the origin access.
/// Traded goods run in parallel, each on its own `sourced` and `columns` entry. Without
/// `full`, the unit dispatch computes only the arrivals ([`arrivals`]), all that the index and
/// the lead read; with it, every output of `dispatch`. Under the currency layer `rate` holds
/// each province's rate: origin prices enter the kernel at their rate and a destination's
/// buyer price leaves it at one over its own, as at T2 (econ SPEC, Currencies); empty, prices
/// pass as posted.
#[allow(clippy::too_many_arguments)]
pub(super) fn delivered_prices<T: Real + Send + Sync>(
    full: bool,
    kernel: &Kernel,
    target: &Kernel,
    price: &[T],
    weight_price: &[T],
    active: &[bool],
    gamma: &[Vec<f64>],
    rate: &[f64],
    sourced: &mut [Sourced<T>],
    columns: &mut [Columns<T>],
    index: &mut [T],
    lead: &mut [T],
) {
    let ng = kernel.n_goods();
    let np = price.len() / ng;
    // `sourced[g]` and `columns[g]` belong to good g, so the traded goods must come first
    let n_traded = sourced.len();
    assert!(
        columns.len() == n_traded
            && (0..ng).all(|g| kernel.try_good(g).is_some() == (g < n_traded)),
        "traded goods must be goods 0 to {n_traded}"
    );
    let (zero, one) = (T::cst(0.0), T::cst(1.0));
    let (spend, fill) = (vec![[one, zero]; np], vec![[one; 2]; np]);
    sourced
        .par_iter_mut()
        .zip(columns.par_iter_mut())
        .enumerate()
        .for_each(|(g, (unit, col))| {
            let _span = timing::span("e3.refresh_good", g as u32);
            col.gather(price, active, g, ng);
            col.gather_weight(weight_price, g, ng);
            col.prices_to_numeraire(rate);
            let sticky = (!weight_price.is_empty()).then_some(Sticky {
                weight_price: &col.weight_price[..],
                target,
            });
            source_weighted(
                kernel,
                g,
                &col.price,
                sticky,
                &col.active,
                &gamma[g],
                &spend,
                unit,
            );
            if full {
                dispatch(kernel, g, &col.price, &fill, unit);
            } else {
                arrivals(kernel, g, unit);
            }
            col.index.clone_from(&unit.buyer_price);
            for (q, &e) in col.index.iter_mut().zip(rate) {
                *q = *q / e;
            }
            col.lead.clear();
            for d in 0..np {
                let slots = unit.arrive.iter().map(|a| a[d][INTERMEDIATE]);
                let units: T = slots.clone().sum();
                let weighted: T = slots.enumerate().map(|(s, x)| x * s as f64).sum();
                col.lead.push(if units.value() > 0.0 {
                    weighted / units
                } else {
                    zero
                });
            }
        });
    for d in 0..np {
        for g in 0..ng {
            let cell = d * ng + g;
            (index[cell], lead[cell]) = match columns.get(g) {
                Some(col) => (col.index[d], col.lead[d]),
                None => (price[cell], zero),
            };
        }
    }
}

/// Base delivered prices and selection constants per province, in the data state (every price
/// 1, the traded markets of [`active_cells`], which do not depend on input coefficients) over
/// the kernel of `inp`'s network under `trade`. The base price of a traded good is the
/// delivered unit price of the physical arrivals, 1 / alpha_d with alpha_d the units that
/// survive the losses per unit of spending (infinite where no active origin is reachable), and
/// Gamma = (1 / alpha_d) / P_d (ADR 0200; 1 where unreachable), so that the buyer price of tick
/// 0, Gamma P_d, is the base price. Local goods: the country's price level p_c (ADR 0098) and 1.
pub fn base_delivered_prices(inp: &EconInputs, trade: &TradeParams) -> (Rows<f64>, Rows<f64>) {
    let (ng, nt) = (inp.n_goods(), inp.goods.traded);
    let kernel = Kernel::build(&inp.network, &inp.weight, &inp.wedges, trade);
    let np = inp.n_provinces();
    let ent = &inp.enterprises;
    let mut active = vec![false; np * ng];
    for e in 0..inp.n_enterprises() {
        let g = usize::from(ent.good[e]);
        if g < nt && ent.a[e] * ent.va0[e] > 0.0 {
            active[ent.province[e] as usize * ng + g] = true;
        }
    }
    let (mut index, mut lead) = (vec![0.0; np * ng], vec![0.0; np * ng]);
    let price = vec![1.0; np * ng];
    let n_traded = inp.goods.traded;
    let mut sourced: Vec<Sourced> = (0..n_traded).map(|_| Sourced::new()).collect();
    let mut columns = vec![Columns::default(); n_traded];
    let ones = vec![vec![1.0; np]; n_traded];
    delivered_prices(
        true,
        &kernel,
        &kernel,
        &price,
        &[],
        &active,
        &ones,
        &[],
        &mut sourced,
        &mut columns,
        &mut index,
        &mut lead,
    );
    let (mut base, mut gamma) = (Rows::filled(np, ng, 1.0), Rows::filled(np, ng, 1.0));
    for d in 0..np {
        for g in nt..ng {
            base[d][g] = inp.data_state_price(d, g);
        }
    }
    for (g, unit) in sourced.iter().enumerate() {
        for d in 0..np {
            let alpha: f64 = unit.survived.iter().map(|s| s[d]).sum();
            let ces = unit.price_index[d];
            if alpha > 0.0 {
                base[d][g] = 1.0 / alpha;
                gamma[d][g] = base[d][g] / ces;
            } else {
                base[d][g] = f64::INFINITY;
            }
        }
    }
    (base, gamma)
}
