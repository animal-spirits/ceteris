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

use crate::edit::EditError;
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
}
