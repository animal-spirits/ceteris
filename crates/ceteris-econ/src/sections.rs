//! Section switches from a run (RFC 0373; ADRs 0417, 0418): a tick-0 module-switch edit
//! `section.<name>` builds the section from the world's inputs and Section 17 defaults. Value 1
//! switches it on, 0 is a no-op; a section already on stays as it is. Targets whose builder has
//! not landed are unknown. `section.re_storage`, the rational-expectations storage switch, is
//! built with the world, whose block limits are calibrated under it (RFC 0419 D7): a world
//! from inputs calibrated under it has it on, and on any other world it is refused.
//!
//! `section.monetary` builds one central bank per country from the pack's `econ_monetary` and
//! `econ_currencies` tables ([`central_banks`]); without them it is refused by name.
//!
//! `section.currencies` opens the currency layer from the pack's `econ_currencies` table, the
//! currency each country holds on 2000-01-01 (ADRs 0525 to 0527); without the table it is
//! refused by name. `section.fx` switches on the exchange-rate rule with [`FX_GAMMA`] and
//! [`FX_HALF_LIFE`] and is refused unless `section.currencies` is on.
//!
//! `section.capital` switches capital on (#534, ADRs 0204, 0617, 0618) with two asset classes: structures,
//! built from the `Construction` good on [`STRUCTURES`], and equipment, built from every other
//! good on [`EQUIPMENT`]. It is refused by name on a world without a `Construction` good or
//! without investment demand.

use crate::edit::EditError;
use crate::inputs::EconInputs;
use crate::investment::Schedule;
use crate::monetary::{CentralBank, Policy, Regime, Rule};
use crate::world::EconWorld;

/// One bank per country from the pack's `econ_monetary` (RFC 0473, ADRs 0677 to 0682), `None`
/// without it or without `econ_currencies`. The first country of each currency by index sets its
/// rate, as the currency layer's bank (ADR 0676), and the currency's other countries follow it.
/// A pegged currency's bank defends its anchor currency's bank with its own rule as fallback and
/// a zero defence premium (FX pressure on pegs is zero, system 230); any other bank, freely
/// falling included, floats on its rule. The annual HLW update stays off (ADR 0681, #1314).
pub fn central_banks(inputs: &EconInputs) -> Option<Policy> {
    let (map, starts) = (inputs.currencies.as_ref()?, inputs.monetary.as_ref()?);
    let mut bank = vec![usize::MAX; map.codes.len()];
    for (k, &c) in map.of_country.iter().enumerate().rev() {
        bank[c as usize] = k;
    }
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
                    defence_premium: 0.0,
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

pub fn switch(w: &mut EconWorld, target: &str, value: f64) -> Result<(), EditError> {
    let unknown = || EditError::UnknownTarget(target.to_string());
    let name = target.strip_prefix("section.").ok_or_else(unknown)?;
    let on = match value {
        0.0 => false,
        1.0 => true,
        _ => return Err(EditError::OutOfRange(target.to_string())),
    };
    match name {
        "monetary" => {
            if on && w.monetary.is_none() {
                w.monetary = Some(central_banks(w.inputs()).ok_or_else(|| EditError::NoTable {
                    target: target.to_string(),
                    table: "econ_monetary".into(),
                })?);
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
                Some(_) => w.open_fx(FX_GAMMA, FX_HALF_LIFE).map_err(|c| {
                    let codes = w.inputs().currencies.as_ref().map(|m| &m.codes);
                    EditError::NoOutput {
                        target: target.to_string(),
                        currency: codes
                            .and_then(|m| m.get(c as usize).cloned())
                            .unwrap_or_else(|| c.to_string()),
                    }
                }),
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
        RE_STORAGE => match (on, w.trade().re_storage.is_some()) {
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
                Regime::Float(rule(&TAYLOR_1993)),
                Regime::Follower { anchor: 1 },
                Regime::HardPeg {
                    anchor: 1,
                    fallback: rule(&peg),
                    defence_premium: 0.0,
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

    /// The schedules' monthly depreciation compounds to PWT's annual rates.
    #[test]
    fn depreciation_compounds_to_the_annual_rates() {
        for (s, annual) in [(STRUCTURES, 0.02), (EQUIPMENT, 0.15)] {
            let year = 1.0 - libm::pow(1.0 - s.delta, 12.0);
            assert!((year - annual).abs() < 1e-14, "{year}");
        }
    }
}
