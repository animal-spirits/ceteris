//! Section switches from a run (RFC 0373; ADRs 0417, 0418): a tick-0 module-switch edit
//! `section.<name>` builds the section from the world's inputs and Section 17 defaults. Value 1
//! switches it on, 0 is a no-op; a section already on stays as it is. Targets whose builder has
//! not landed are unknown. `section.re_storage`, the rational-expectations storage switch, is
//! built with the world, whose block limits are calibrated under it (RFC 0419 D7): a world
//! from inputs calibrated under it has it on, and on any other world it is refused.
//!
//! `section.currencies` opens the currency layer from the pack's `econ_currencies` table, the
//! currency each country holds on 2000-01-01 (ADRs 0525 to 0527); without the table it is
//! refused by name. `section.fx` switches on the exchange-rate rule with [`FX_GAMMA`] and
//! [`FX_HALF_LIFE`] and is refused unless `section.currencies` is on.
//!
//! `section.capital` switches capital on (#534, ADRs 0204, 0617, 0618) with two asset classes: structures,
//! built from the `Construction` good on [`STRUCTURES`], and equipment, built from every other
//! good on [`EQUIPMENT`]. It is refused by name on a world without a `Construction` good or
//! without investment demand. `section.investment_rule` switches on the 7.4 order rule over it
//! (RFC 0477) and is refused unless `section.capital` is on.

use crate::edit::EditError;
use crate::investment::Schedule;
use crate::monetary::{Policy, Rule};
use crate::world::EconWorld;

/// Taylor (1993, p. 202): `i = pi + 0.5 y + 0.5 (pi - 2) + 2`, annual rates. Every bank floats
/// on it from 2000 (shortcut #947: P35 per bank, the HLW r* and the 2000 regimes are not in the
/// pack).
pub const TAYLOR_1993: Rule = Rule {
    r_star: 0.02,
    a_pi: 0.5,
    a_y: 0.5,
    pi_star: 0.02,
    lower_bound: 0.0,
};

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
                w.monetary = Some(Policy::floating(w.inputs().n_countries(), TAYLOR_1993));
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
        "investment_rule" => {
            if !on {
                return Ok(());
            }
            match &w.capital {
                None => Err(EditError::NeedsSection {
                    target: target.to_string(),
                    needs: "section.capital".into(),
                }),
                Some(c) if c.rule.is_some() => Ok(()),
                Some(_) => {
                    w.open_investment_rule();
                    Ok(())
                }
            }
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
    use crate::fixture::small_world;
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

    /// Switched on, every country floats on the Taylor rule: rates start at r* + pi*, move with
    /// inflation and the employment gap, and a second switch leaves the section as it is.
    #[test]
    fn monetary_switches_on_with_the_taylor_rule() {
        let mut w = world();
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

    /// `section.investment_rule` needs capital; switched on it takes the orders as its
    /// references, a second switch changes nothing, and over 30 ticks with monetary policy on the
    /// orders stay finite and positive and a snapshot taken mid-quarter resumes bit for bit
    /// (RFC 0477 test 8).
    #[test]
    fn investment_rule_switches_on_over_capital_and_resumes_mid_quarter() {
        let world = || {
            EconWorld::new(
                Arc::new(crate::fixture::invest_world()),
                EconParams::default(),
                TradeParams::default(),
            )
        };
        let mut w = world();
        assert_eq!(
            switch(&mut w, "section.investment_rule", 1.0),
            Err(EditError::NeedsSection {
                target: "section.investment_rule".into(),
                needs: "section.capital".into(),
            })
        );
        for s in [
            "section.monetary",
            "section.capital",
            "section.investment_rule",
        ] {
            switch(&mut w, s, 1.0).unwrap();
        }
        let c = w.capital.as_ref().unwrap();
        assert_eq!(c.rule.as_ref().unwrap().reference, c.order);
        let before = w.digest();
        switch(&mut w, "section.investment_rule", 1.0).unwrap();
        assert_eq!(w.digest(), before);
        let mut sim = Sim::new(w.clone(), schedule(), SEED);
        sim.run_until(13).unwrap_or_else(|v| panic!("{v}"));
        let bytes = ceteris_core::snapshot::canonical(sim.tick(), sim.world());
        sim.run_until(30).unwrap_or_else(|v| panic!("{v}"));
        let c = sim.world().capital.as_ref().unwrap();
        let rule = c.rule.as_ref().unwrap();
        assert_eq!(rule.refreshes, 10);
        for (&o, &o0) in c.order.iter().zip(&rule.reference) {
            assert!(o.is_finite() && (o > 0.0) == (o0 > 0.0), "{o} from {o0}");
        }
        assert_ne!(c.order, rule.reference, "the rule moved no order");
        let profit = &sim.world().profit;
        assert!(profit.iter().any(|p| p.fract() != 0.0), "{profit:?}");
        let seen = crate::systems::investment_observation(sim.world()).profit;
        assert!(
            seen.iter()
                .zip(profit)
                .all(|(a, b)| a.to_bits() == b.to_bits())
        );
        let mut resumed = Sim::new(w, schedule(), SEED);
        resumed.load(&bytes).unwrap();
        resumed.run_until(30).unwrap_or_else(|v| panic!("{v}"));
        assert_eq!(resumed.state_hash(), sim.state_hash());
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
