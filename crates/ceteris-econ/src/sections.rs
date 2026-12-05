//! Section switches from a run (RFC 0373; ADRs 0417, 0418): a tick-0 module-switch edit
//! `section.<name>` builds the section from the world's inputs and Section 17 defaults. Value 1
//! switches it on, 0 is a no-op; a section already on stays as it is. Targets whose builder has
//! not landed are unknown. `section.re_storage`, the rational-expectations storage switch, is
//! built with the world, whose block limits are calibrated under it (RFC 0419 D7): a world
//! from inputs calibrated under it has it on, and on any other world it is refused.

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
        RE_STORAGE => match (on, w.trade().re_storage.is_some()) {
            (true, false) => Err(EditError::NotCalibratedUnder(target.to_string())),
            _ => Ok(()),
        },
        _ => Err(unknown()),
    }
}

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
}
