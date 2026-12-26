//! Economic parameters with their register IDs (`specs/econ/SPEC.md`, Parameters).

use ceteris_trade::Rationing;

/// The multi-sector PIGL of Alder, Boppart and Mueller (2022), eqs. (19), (21) and (22), over
/// the categories of `demand::CATEGORY`. Start values: their pooled PIGL estimates (Tables 3
/// and A3, column 3), `specs/econ/SPEC.md`, Final demand.
#[derive(Clone, Debug, PartialEq)]
pub struct Pigl {
    /// P46 substitution sigma_B of the aggregator B(P) of the homothetic term.
    pub sigma_b: f64,
    /// P46 substitution phi of the aggregator Dtilde(P); 0 is its Leontief limit, where the
    /// aggregator is linear, sum_c theta_c P_c.
    pub phi: f64,
    /// P46 curvature gamma of D(P) in Dtilde(P) / B(P).
    pub gamma: f64,
    /// P46 weights theta_c of Dtilde(P), categories A, M, S; they sum to 1.
    pub theta: [f64; 3],
    /// P47 Engel parameter eps.
    pub eps: f64,
}

impl Default for Pigl {
    fn default() -> Self {
        Self {
            sigma_b: 0.26,
            phi: 0.0,
            gamma: 0.71,
            theta: [0.634, 0.082, 0.284],
            eps: 0.71,
        }
    }
}

/// S09: which input coefficients enterprises run on (ADR 0020).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Technology {
    /// Each enterprise's own coefficients, `EntData::coef`, fixed by its capacity vintages.
    PuttyClay,
    /// Every enterprise on the 2000 column, `EntData::column` (its country's ICIO column, or
    /// the calibrated per-enterprise column on a calibrated world), whatever its vintage.
    FixedLeontief,
}

/// S22: the trade-imbalance transfers D_c of ADR 0100 (as amended by ADRs 0299, 0300 and 0318 to 0321), paid at
/// E4 from one world transfer account (`specs/econ/SPEC.md`, Transfers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transfers {
    /// No transfers: balanced trade, each pop spends its income.
    Off,
    /// Each country's 2000 current-account deficit over its own GDP times its national income,
    /// less its income share of the world discrepancy (ADR 0315), `Countries::transfer` (default).
    FixedShares,
    /// The share of the tick's year, 2000 to 2024, `Countries::transfer_path`, fading with a
    /// 10-year half-life after it (lab profile; holdout scores are conditional forecasts).
    ObservedPath,
}

impl Transfers {
    /// The setting a steady state is calibrated under: the observed path starts from the 2000
    /// shares the fixed-share mode holds.
    pub fn calibrated(self) -> Transfers {
        match self {
            Transfers::ObservedPath => Transfers::FixedShares,
            other => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EconParams {
    /// P06 goods substitution sigma within a final demand category, prior 0.3 to 0.9.
    pub sigma_demand: f64,
    /// P46 and P47: PIGL across final demand categories (ADR 0021).
    pub pigl: Pigl,
    /// P08 capital-labour (F-L) substitution sigma_FL, prior 0.5 to 1.2.
    pub sigma_fl: f64,
    /// P39 wage adjustment speed kappa_w, per month.
    pub kappa_w: f64,
    /// P40 downward wage rigidity delta_w.
    pub delta_w: f64,
    /// P41 employment adjustment speed eta, per month.
    pub eta: f64,
    /// P42 education efficiency e_k: below secondary, secondary, tertiary.
    pub edu_eff: [f64; 3],
    /// Walrasian wage, eta = 1 and delta_w = 0 (V1 equilibrium nesting).
    pub frictionless: bool,
    /// S11 sharing of a shortfall between buyer classes, at origin markets and at what the
    /// same-tick chain leaves of local output: `Priority` (default, DESIGN 8.2),
    /// `Proportional` or `Mixed` (`specs/trade/SPEC.md`, Deviations, rationing row).
    pub rationing: Rationing,
    /// S09 input coefficients: `PuttyClay` (default) or `FixedLeontief`.
    pub technology: Technology,
    /// P148 loss write-off threshold M (ADR 0112): an enterprise keeps retained losses up to M
    /// months of its base sales, as failed firms did (ADR 1054); the rest is written off. Province markets keep the signed
    /// rule. An infinite M turns the write-off off.
    pub write_off_months: f64,
    /// S22 trade-imbalance transfers (ADR 0100): `FixedShares` (default), `Off` or
    /// `ObservedPath`. Inputs without transfer shares run alike under all three.
    pub transfers: Transfers,
    /// S23 initial drift (ADR 0103): A of each enterprise grows by its country's drift,
    /// `Countries::drift_a`, fading from the first tick. Inputs
    /// without drifts run alike either way.
    pub drift: bool,
    /// P153 half-life h of the initial drift, years, prior 3 to 15 (ADR 0103).
    pub drift_half_life: f64,
    /// S24 input binding (ADRs 0576 to 0580): `false` (default) caps output at every input,
    /// Leontief; `true` caps it at each input by its weight phi, `Countries::phi`. Inputs
    /// without weights refuse it at load.
    pub critical_inputs: bool,
    /// The fixprice nesting of ADR 0911 (`econ.fixed_prices`, a tick-0 switch, off by default,
    /// an instrument): no market reprices, no wage moves and pi^e stays 0, and E1 sets demand-led
    /// labour targets ([`crate::systems::labour`]). Refused with the money anchor, frictionless
    /// settings or the rational-expectations storage switch.
    pub fixed_prices: bool,
    /// S01's Walrasian option (`econ.price_formation`, a tick-0 switch, off by default): the prices of a month clear its markets
    /// ([`crate::clearing`]) and the price rule is off. Refused with fixed prices, the money anchor, the output target or the
    /// rational-expectations storage switch.
    pub clearing_prices: bool,
}

impl Default for EconParams {
    fn default() -> Self {
        Self {
            sigma_demand: 0.6,
            pigl: Pigl::default(),
            sigma_fl: 0.8,
            kappa_w: 0.1,
            delta_w: 0.5,
            eta: 0.3,
            edu_eff: [1.0, 1.5, 2.3],
            frictionless: false,
            rationing: Rationing::Priority,
            technology: Technology::PuttyClay,
            write_off_months: 3.0,
            transfers: Transfers::FixedShares,
            drift: true,
            drift_half_life: 7.0,
            critical_inputs: false,
            fixed_prices: false,
            clearing_prices: false,
        }
    }
}

/// Whether the rule that reads the parameter `name` is defined at `v` (#1449): NaN never; an
/// elasticity positive, and `sigma_demand` not 1, where the category price index divides by
/// 1 - sigma; a speed or gain non-negative and finite; the rigidity `delta_w` in [0, 1]; the
/// gain share in (0, 1], which divides the block limits; the write-off threshold and the drift
/// half-life non-negative and positive, each infinite to turn its rule off. An edit
/// ([`crate::edit`]) and [`EconParams::validate`] both hold a value to it.
pub(crate) fn in_domain(name: &str, v: f64) -> bool {
    match name {
        "sigma_demand" => v.is_finite() && v > 0.0 && v != 1.0,
        "sigma_fl" => v.is_finite() && v > 0.0,
        "kappa_w" | "eta" | "kappa1" | "kappa2" => v.is_finite() && v >= 0.0,
        "delta_w" => (0.0..=1.0).contains(&v),
        "gain_share" => v > 0.0 && v <= 1.0,
        "write_off_months" => v >= 0.0,
        "drift_half_life" => v > 0.0,
        _ => false,
    }
}

impl EconParams {
    /// Every parameter in its rule's domain ([`in_domain`]), each education efficiency finite
    /// and positive and every PIGL parameter finite (#1449). [`crate::world::EconWorld::new`]
    /// and a restored snapshot refuse parameters that fail.
    ///
    /// # Errors
    ///
    /// The first parameter out of its domain, by name and value.
    pub fn validate(&self) -> Result<(), String> {
        let scalars = [
            ("sigma_demand", self.sigma_demand),
            ("sigma_fl", self.sigma_fl),
            ("kappa_w", self.kappa_w),
            ("delta_w", self.delta_w),
            ("eta", self.eta),
            ("write_off_months", self.write_off_months),
            ("drift_half_life", self.drift_half_life),
        ];
        if let Some((name, v)) = scalars.into_iter().find(|&(n, v)| !in_domain(n, v)) {
            return Err(format!(
                "econ parameter {name} = {v} is outside its rule's domain"
            ));
        }
        if let Some(v) = self.edu_eff.iter().find(|v| !(v.is_finite() && **v > 0.0)) {
            return Err(format!(
                "education efficiency {v} is not finite and positive"
            ));
        }
        let p = &self.pigl;
        let pigl = [p.sigma_b, p.phi, p.gamma, p.eps]
            .into_iter()
            .chain(p.theta);
        if let Some(v) = pigl.into_iter().find(|v| !v.is_finite()) {
            return Err(format!("PIGL parameter {v} is not finite"));
        }
        Ok(())
    }

    pub fn frictionless() -> Self {
        Self {
            frictionless: true,
            eta: 1.0,
            delta_w: 0.0,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_refuses_a_nan_a_negative_and_an_out_of_range_parameter() {
        assert_eq!(EconParams::default().validate(), Ok(()));
        assert_eq!(EconParams::frictionless().validate(), Ok(()));
        let bad: [fn(&mut EconParams); 9] = [
            |p| p.sigma_demand = f64::NAN,
            |p| p.sigma_demand = 1.0,
            |p| p.kappa_w = -0.1,
            |p| p.delta_w = 1.5,
            |p| p.eta = f64::INFINITY,
            |p| p.drift_half_life = 0.0,
            |p| p.edu_eff[1] = -1.0,
            |p| p.edu_eff[2] = f64::NAN,
            |p| p.pigl.gamma = f64::NAN,
        ];
        for (i, edit) in bad.into_iter().enumerate() {
            let mut p = EconParams::default();
            edit(&mut p);
            assert!(p.validate().is_err(), "case {i}");
        }
        let p = EconParams {
            write_off_months: f64::INFINITY,
            ..EconParams::default()
        };
        assert_eq!(p.validate(), Ok(()));
    }
}
