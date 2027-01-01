//! Trade parameters with their register IDs (`specs/trade/SPEC.md`, Parameters).

use crate::goods::{Goods, p2};
use crate::re_storage::Steady;
use ceteris_core::real::Real;

/// What a pack with goods other than the ten says of each: the good of the ten it was part of, whose parameters it takes where the pack
/// has none of its own, and its trade elasticity with its class (RFC 0711).
#[derive(Clone, Debug, PartialEq)]
pub struct PackGoods {
    /// The good of the ten that each good was part of.
    pub part_of: Vec<u8>,
    /// The class of trade elasticity of each good, 0 for a local good.
    pub theta_class: Vec<u8>,
    /// The trade elasticity of that class, 0 for a local good.
    pub theta: Vec<f64>,
}

/// Theta classes of P01 among the ten goods (ADR 0023, Amendment 2026-10-29), whose defaults the parameters by class start with.
pub const N_CLASSES: usize = 5;
/// P01 theta of good 2 (coal and other mining), class 3, between machinery-class 7.68 and fuels' 16.91 (class 4; RFC 0355 draft): fitted so its share of
/// cross-border use at nu 0 meets its ICIO 2000 target; a 3-point estimate (theta 16.91, 13.53 and
/// 8.0 gave shares 0.2057, 0.2209 and 0.2780 against 0.2583), within two s.e. of the Mining
/// estimate 13.53 (3.67). A Mac fit refines it.
pub const GOOD2_THETA: f64 = 9.27;
/// theta of good 2 as the Mac fit of 2026-12-31 on the pack of ADRs 0812 and 1242 (epsilon 0.38991, commit 3e0b7320 with the
/// search of RFC 0688, #1529) refined it, the first whose answer does not depend on the theta it began from; the run-20261219T150318Z fit (epsilon 0.39019, commit 993bcdd8) gave 8.9075, the run-20261211T202605Z fit (epsilon 0.39017, commit 71832eee) gave 8.9251, the run-20261202T185252Z fit (epsilon 0.38952, commit 5dcc661) gave 8.9658 and the earlier d5e2 fit 9.0531. The P01 default and the fixture keep
/// [`GOOD2_THETA`]: the x10 border shock test of the fixture is a knife-edge in theta_2 (#673), so
/// moving the default would be a coin flip. Runs on the pack take this value ([`TradeParams::fitted`]).
pub const GOOD2_THETA_FITTED: f64 = 8.604091797359933;

/// P45: the share of last month's surprise in inflation by which people move the inflation they expect. Cieslak and Povala
/// (2015, p. 2865) fit this rule to surveys of expected inflation and keep 0.987 of the old value a month (RFC 0671, ADR 1207).
pub const EXPECTATION_GAIN: f64 = 0.013;

#[derive(Clone, Debug, PartialEq)]
pub struct TradeParams {
    /// The goods these parameters are for: every per-good field has one entry per good.
    pub goods: Goods,
    /// P01 trade elasticity theta_g per good, local goods 0 (unused). Prior 2.91 to 16.91, the
    /// range of the class values (ADR 0101). Each traded good carries its class's theta, derived
    /// by the ADR 0023 rule from the OECD concordance (`ceteris_pack::econ::theta`): Caliendo and
    /// Parro (2015, Table 1, 99% sample) sector estimates, with Auto and Other Transport at 8.22
    /// as in the authors' replication vector, harmonic means over the HS lines of the good with
    /// BACI 2000 trade weights: agriculture 9.11, crude oil, gas and refined fuels 17.64, coal and
    /// other mining 13.53, food 2.62, light manufacturing 7.46, chemicals and metals 3.00,
    /// machinery, electronics and vehicles 4.14; grouped into 4 classes within a factor 1.5 (good 2 later in a fifth of its own, ADR 0408), each
    /// at the harmonic mean over its lines, to two decimals. The test
    /// `fixture_theta_defaults_follow_the_estimator` (ceteris-pack) keeps these and `theta_class`
    /// equal to the estimator's output.
    pub theta: Vec<f64>,
    /// P01 theta class of each good (ADR 0023), 0 for the lowest theta; local goods 0
    /// (unused). Kernels stay per good, since weight classes are goods in P2 (ADR 0018); the
    /// map lets goods of one class share kernels once weight classes merge.
    pub theta_class: Vec<u8>,
    /// The class of freight of each good, by which `bulk_sea` and `bulk_port` go. The theta class among the ten; a pack with other goods
    /// gives each that of the good of the ten it was part of ([`PackGoods`]).
    pub freight_class: Vec<u8>,
    /// P150 theta scale: the kernel is built at theta_g times this (ADR 0101). Tariff
    /// experiments report the lane {0.6, 1, 1.4}.
    pub theta_scale: f64,
    /// P02 inventory target coverage s_g in months; local goods 0.
    pub coverage: Vec<f64>,
    /// P03a price response to the demand-supply gap, per month. Prior 0.01 to 0.5 (widened
    /// from 0.05 by owner decision, 2026-10-24, for stability), default 0.05 (owner decision,
    /// 2026-10-24, MIGRATION Task 6: at 0.02 the expectation loop of ADR 0019 breaks V1 for
    /// every gain in the P45 prior). The derived stability region (`specs/trade/SPEC.md`,
    /// Stability region) bounds it at 0.102 to 0.110 at theta 16.91, 0.165 to 0.189 at theta 9.27, 0.191 to 0.222
    /// at theta 7.68, 0.287 to 0.366 at theta 4.14 and 0.307 to 0.473 at theta 2.91. Growth
    /// factor per tick of a small deviation from the fixture's GE equilibrium between ticks 300
    /// and 600 at the per-good thetas before ADR 0101 (10.57, 5.19, 2.62), kappa2 = 0
    /// (frictionless / default): at the defaults (pi^e gain 0.006) 0.99597 / 0.99636 on the
    /// blessed fixture (after the theta task; 0.99644 / 0.99676 at MIGRATION Task 8 and
    /// 0.9963 / 0.9969 at Task 6, at the previous thetas);
    /// measured at MIGRATION Task 6, with pi^e = 0, kappa1 0.02: 0.9954 / 0.9954; 0.05:
    /// 0.9862 / 0.9871; 0.1: 0.9718 / 0.9756; 0.2: 1.0000 / 1.0000 (oscillates), the same with
    /// every crossing lag at 3 months (the full pack's cap).
    pub kappa1: f64,
    /// P03d share m of each market's stability limit (J2, `specs/trade/SPEC.md`, Stability
    /// region) that its price gain may use (ADR 0263): kappa1_cell = kappa1 min(1, 2 m /
    /// (kappa1 J_cell)), [`TradeParams::price_gain`]. Prior 0 to 1, start 0.5: J_ref = 20 at
    /// kappa1 0.05: frictionless the 298 traded cells of main's 0256 pack above 20 are capped;
    /// in the default mode none there (J at most 16.9), but 383 on the pre-0256 B scratch pack
    /// (J up to 32.4), pending B8 and an owner ruling (ADR 0263, As built).
    pub gain_share: f64,
    /// P03b price response to the inventory gap, per month. Prior 0 to 0.5 (widened from 0.05
    /// by owner decision, 2026-10-24), default 0: the inventory term is off and inventories
    /// are untargeted in P2, so the default sits on the region's edge kappa2 = 0, where only
    /// the stock is neutral (counted as inside, owner ruling, MIGRATION Task 6). At kappa1 0.05
    /// the region ends at kappa2 0.049 to 0.392 in the default mode and 0.059 to 0.347
    /// frictionless. With pi^e = 0, kappa2 = 0.05 overflows the ledger in the default mode at
    /// kappa1 0.02 and grows at 0.05 (1.0014), and decays frictionless at kappa1 0.02 and 0.05
    /// (0.9876, 0.9738). Each calibrated market runs kappa2 capped at the share P03d of its
    /// limit at its kappa1_cell (RFC 0406, [`TradeParams::inventory_gain`]).
    pub kappa2: f64,
    /// P03c price step clip of every good, in log points per month; it bounds the gap terms
    /// only, expected inflation passes through (ADR 0106). One value for every good (RFC 0371):
    /// monthly commodity moves exceed 0.1 (oil fell about 30% in one month in late 2008), and a
    /// lower clip on local goods than on the storable inputs they are made from traps output at
    /// zero after a border shock. Every tick it binds is counted per market
    /// (`Markets::clip_ticks`).
    pub c_max: f64,
    /// P191 wage step clip in log points per month (RFC 0371): it bounds the wage rule's gap
    /// term, expected inflation passes through (ADR 0106). Every tick it binds is counted per
    /// province.
    pub c_max_wage: f64,
    /// P45 expectation gain g: pi^e <- pi^e + g (ln(I_t / I_{t-1}) - pi^e) per month, I the
    /// world price index (ADR 0019), [`EXPECTATION_GAIN`] by default. Range 0.005 to 0.030 (RFC 0671).
    pub expectation_gain: f64,
    /// P05 non-tariff border friction nu per good, ad valorem equivalent (ADRs 0092, 0276): the
    /// default is the prior's start; a calibrated pack carries the values that match the ICIO
    /// 2000 cross-border share of each theta class (ADR 0408,
    /// `ceteris_calibrate::border`), which `EconInputs::trade_params` puts here. Local goods
    /// never cross a border.
    pub border_nu: Vec<f64>,
    /// P43 ad valorem cost of a day in transit, lambda_g.
    pub time_cost: Vec<f64>,
    /// P44 route-choice dispersion theta_r (ADR 0017): edge factors `a = t^-theta_r`, route
    /// costs `tau = [(I - A)^-1]^(-1/theta_r)`. Prior 41 to 182 (Fan, Lu and Luo 2021: 111.5,
    /// s.e. 35.4), value its point estimate. Unused in P2: route choice is deferred (ADR 0017),
    /// since no value in the prior brings the spectral radius below 1 on the P1 graph, and
    /// `Network::route_taus` stays `None`.
    pub theta_r: f64,
    /// P154 bulk freight rate (ADR 0247): multiplier on the sea cost per tonne-km (P04c, sea and
    /// canal edges) for the legs of each class of freight. 1 for classes 0 to 2; classes 3 (coal and
    /// other mining) and 4 (fuels) 0.017, the slope of 2000 tanker and dry-bulk voyage rates per tonne against sea
    /// km, 2.05e-4 USD (UNCTAD Review of Maritime Transport 2001 and 2002; trade SPEC,
    /// Parameters), over P04c's 0.0121 (ADR 0269, owner ruling 2026-10-31). On by default by
    /// owner ruling (2026-10-30). It reaches the kernel only through `Network::bulk`.
    pub bulk_sea: Vec<f64>,
    /// P155 bulk freight rate (ADR 0247): multiplier on the listed and minor port fees (P04m)
    /// per class of freight. 1 for classes 0 to 2; classes 3 and 4 0.40, half the fixed part of the same
    /// rates over the listed-port fee (on by default, as P154).
    pub bulk_port: Vec<f64>,
    /// P56 physical storage loss delta_g per month at the origin markets of the storable goods
    /// (ADR 0091; `Goods::storable`, 0 elsewhere). Competitive storage is off by default (owner
    /// ruling 2026-10-31: the approved values destabilize the fixture, ADR 0091 As built), so
    /// the default is 0; [`TradeParams::with_storage`] sets the approved values: agriculture 0.003, a world blend of commercial
    /// grain shrink (Hofstrand, ISU A2-33, 1995) and smallholder post-harvest losses (APHLIS);
    /// fuels 0.0005 and coal and mining 0.001 by judgement; chemicals and metals 0 (base metals do
    /// not deteriorate, Cafiero et al. 2011). Owner approval 2026-10-30; refit in P9.
    pub storage_loss: Vec<f64>,
    /// P56 money cost k_g of holding a unit for a month, interest 0.0047 (FRED TB3MS, 2000 mean
    /// 5.82% a year) plus physical storage: 0.009, 0.011, 0.007, 0.0067 (DESIGN 17, P56; weak).
    pub storage_cost: Vec<f64>,
    /// P144 speculation intensity psi_g in months (ADR 0091), 0 by default (storage off); the
    /// approved values ([`TradeParams::with_storage`]) are 10.42 (ADR 0732), 1.0, 3.571, 5.714, derived as
    /// lambda s_g / (zeta (k + delta)) from the stock-persistence target lambda = 1 - rho of
    /// Gorton, Hayashi and Rouwenhorst (2013, Table 2); not estimated (DESIGN 17). Good 5's
    /// 5.714 is the source sheet's 40 at zeta 0.5 rescaled to zeta 3.5 (40 x 0.5 / 3.5), where
    /// the formula gives 5.54; approved as rescaled.
    pub speculation: Vec<f64>,
    /// P145 convenience-yield elasticity zeta_g (ADR 0091): 1.8, 13, 3.5, 3.5, the slope of the
    /// basis in inventory of Gorton, Hayashi and Rouwenhorst (2013, Table 3) over k + delta, 3.5
    /// for goods 2 and 5 by owner choice (DESIGN 17).
    pub convenience: Vec<f64>,
    /// P146 gain g_s of each stored good's market expectation pi^e_og per month (ADR 0091): 0.006,
    /// P45's start, the constant learning gain of Milani (2007), 0.0183 a quarter (DESIGN 17;
    /// owner approval 2026-10-31).
    pub storage_gain: f64,
    /// ADR 0338 money-anchored price rule (trade SPEC, Money-anchored rule); `None` is the
    /// aggregate rule as built, bit for bit.
    pub anchor: Option<PriceAnchor>,
    /// The rational-expectations storage switch (ADR 0111, RFC 0419): `Some` replaces the
    /// stored goods' adaptive target by Deaton and Laroque's policy ([`ReStorage`]); `None`, the
    /// default, is the release rule. Encoded only when `Some`.
    pub re_storage: Option<ReStorage>,
    /// P53 monthly adjustment rate of cross-border sourcing by theta class (ADRs 0027, 0633),
    /// in (0, 1]. Each crossing's quantity weight moves toward its target in logs at this
    /// rate, so a permanent tariff change moves the exporter's ex-tariff value by
    /// (theta + 1)(1 - (1 - rho)^n) after n months. 1 is instant adjustment, the S12 switch
    /// off and the default until ADR 0590's test passes (ADR 0639); prior half-life 12 to 48
    /// months, rho = 1 - 2^(-1/half-life).
    pub rho: Vec<f64>,
}

impl TradeParams {
    /// S12: whether any class adjusts partially.
    pub fn partial_adjustment(&self) -> bool {
        self.rho.iter().any(|&r| r != 1.0)
    }

    /// P53 of good `g`, by its theta class; 1 for a local good.
    pub fn rho_of(&self, g: usize) -> f64 {
        if self.goods.is_traded(g) {
            self.rho[usize::from(self.theta_class[g])]
        } else {
            1.0
        }
    }

    /// Refuses a per-good field without one entry per good of `goods`, a field by class without one for each class in use, a traded good's theta
    /// that is not finite and positive, and a border friction or transit cost that is not
    /// finite and non-negative (#1449): a negative one makes tau < 1, which creates goods.
    pub fn check_goods(&self) -> Result<(), String> {
        let n = self.goods.n();
        let lens = [
            ("theta", self.theta.len()),
            ("theta_class", self.theta_class.len()),
            ("freight_class", self.freight_class.len()),
            ("coverage", self.coverage.len()),
            ("border_nu", self.border_nu.len()),
            ("time_cost", self.time_cost.len()),
            ("storage_loss", self.storage_loss.len()),
            ("storage_cost", self.storage_cost.len()),
            ("speculation", self.speculation.len()),
            ("convenience", self.convenience.len()),
        ];
        if let Some((field, l)) = lens.iter().find(|(_, l)| *l != n) {
            return Err(format!("trade parameter {field} has {l} goods, not {n}"));
        }
        for (field, class, by_class) in [
            ("rho", &self.theta_class, &self.rho),
            ("bulk_sea", &self.freight_class, &self.bulk_sea),
            ("bulk_port", &self.freight_class, &self.bulk_port),
        ] {
            if let Some(g) =
                (self.goods.traded_goods()).find(|&g| usize::from(class[g]) >= by_class.len())
            {
                return Err(format!(
                    "invalid class {} of good {g}: trade parameter {field} has {} classes",
                    class[g],
                    by_class.len()
                ));
            }
        }
        if let Some(g) = (self.goods.traded_goods())
            .find(|&g| !(self.theta[g].is_finite() && self.theta[g] > 0.0))
        {
            return Err(format!(
                "trade parameter theta of good {g} is {}, not finite and positive",
                self.theta[g]
            ));
        }
        for (field, v) in [
            ("border_nu", &self.border_nu),
            ("time_cost", &self.time_cost),
        ] {
            if let Some((g, x)) = v
                .iter()
                .enumerate()
                .find(|(_, x)| !(x.is_finite() && **x >= 0.0))
            {
                return Err(format!(
                    "trade parameter {field} of good {g} is {x}, not finite and non-negative"
                ));
            }
        }
        Ok(())
    }

    /// The border friction of good `g`.
    pub fn border_nu_of(&self, g: usize) -> f64 {
        self.border_nu[g]
    }

    /// The bulk freight rate (ADR 0247) as the theta classes that use it and their (sea, port)
    /// multipliers, or `None` when every class is at 1. Panics when two classes use different
    /// rates: the network carries one set of bulk legs.
    pub fn bulk_rate(&self) -> Option<(Vec<bool>, f64, f64)> {
        let classes: Vec<bool> = (self.bulk_sea.iter().zip(&self.bulk_port))
            .map(|(&sea, &port)| sea != 1.0 || port != 1.0)
            .collect();
        let c = classes.iter().position(|&b| b)?;
        let rate = (self.bulk_sea[c], self.bulk_port[c]);
        for k in (0..classes.len()).filter(|&k| classes[k]) {
            let r = (self.bulk_sea[k], self.bulk_port[k]);
            assert!(
                r.0 > 0.0 && r.1 >= 0.0 && r.0.is_finite() && r.1.is_finite(),
                "bulk freight rate {r:?} of class {k}"
            );
            assert!(
                r == rate,
                "classes {c} and {k} have different bulk freight rates"
            );
        }
        Some((classes, rate.0, rate.1))
    }

    /// These parameters, of the ten goods, for the goods of a pack that says what each was part of and how elastic its trade is.
    ///
    /// # Panics
    ///
    /// Where `of` has another number of goods than `goods`, or a part of a good that these parameters don't have.
    #[must_use]
    pub fn for_pack(self, goods: Goods, of: &PackGoods) -> Self {
        assert_eq!(of.part_of.len(), goods.n(), "a good's part of the ten");
        let src = || of.part_of.iter().map(|&s| usize::from(s));
        let pick = |v: &[f64]| src().map(|s| v[s]).collect::<Vec<_>>();
        let freight_class: Vec<u8> = src().map(|s| self.freight_class[s]).collect();
        let classes = (goods.traded_goods()).map(|g| usize::from(of.theta_class[g]) + 1);
        // a class adjusts as fast as its first good did among the ten
        let rho = (0..classes.max().unwrap_or(0))
            .map(|c| {
                let first = (goods.traded_goods()).find(|&g| usize::from(of.theta_class[g]) == c);
                first.map_or(1.0, |g| self.rho_of(usize::from(of.part_of[g])))
            })
            .collect();
        Self {
            // a local good's is not read
            theta: (0..goods.n())
                .map(|g| {
                    if goods.is_traded(g) {
                        of.theta[g]
                    } else {
                        self.theta[usize::from(of.part_of[g])]
                    }
                })
                .collect(),
            theta_class: of.theta_class.clone(),
            freight_class,
            rho,
            coverage: pick(&self.coverage),
            border_nu: pick(&self.border_nu),
            time_cost: pick(&self.time_cost),
            storage_loss: pick(&self.storage_loss),
            storage_cost: pick(&self.storage_cost),
            speculation: pick(&self.speculation),
            convenience: pick(&self.convenience),
            goods,
            ..self
        }
    }

    /// These parameters for the goods table `goods`: each good takes the value of a good of the
    /// same kind in the current table (traded from traded, local from local, in turn). The
    /// identity when `goods` is the current table.
    #[must_use]
    pub fn for_goods(self, goods: Goods) -> Self {
        if goods == self.goods {
            return self;
        }
        let (td, nl) = (self.goods.traded, self.goods.n_local());
        assert!(
            goods.traded == 0 || td > 0,
            "no traded good in the current table to take a traded good's parameters from"
        );
        assert!(
            goods.n_local() == 0 || nl > 0,
            "no local good in the current table to take a local good's parameters from"
        );
        let src: Vec<usize> = (0..goods.n())
            .map(|g| {
                if goods.is_traded(g) {
                    g % td
                } else {
                    td + (g - goods.traded) % nl
                }
            })
            .collect();
        let pick = |v: &[f64]| src.iter().map(|&s| v[s]).collect::<Vec<_>>();
        Self {
            theta: pick(&self.theta),
            theta_class: src.iter().map(|&s| self.theta_class[s]).collect(),
            freight_class: src.iter().map(|&s| self.freight_class[s]).collect(),
            coverage: pick(&self.coverage),
            border_nu: pick(&self.border_nu),
            time_cost: pick(&self.time_cost),
            storage_loss: pick(&self.storage_loss),
            storage_cost: pick(&self.storage_cost),
            speculation: pick(&self.speculation),
            convenience: pick(&self.convenience),
            goods,
            ..self
        }
    }

    /// These parameters with the bulk freight rate off (P154 and P155 at 1 for every class), for
    /// a network without bulk legs: one built without a graph, or one with route taus.
    #[must_use]
    pub fn bulk_off(self) -> Self {
        Self {
            bulk_sea: vec![1.0; N_CLASSES],
            bulk_port: vec![1.0; N_CLASSES],
            ..self
        }
    }

    /// kappa1_cell of ADR 0263: kappa1 for a market whose loop gain kappa1 J stays within the
    /// share `gain_share` of its J2 limit 2, else the gain that puts it there, 2 m / J. Exactly
    /// kappa1 when uncapped.
    pub fn price_gain(&self, j: f64) -> f64 {
        self.kappa1 * (2.0 * self.gain_share / (self.kappa1 * j)).min(1.0)
    }

    /// kappa2_cell of a market with price gain `k1` (kappa1_cell), demand elasticity `e`,
    /// employment speed `eta` (P41), supply elasticity `eps` and coverage `cover` (P02): kappa2
    /// capped at the share m (P03d) of the market's kappa2 limit at `k1`
    /// ([`crate::stability::kappa2_limit`]; trade SPEC, Per-market inventory gain), so every
    /// market stays inside its region with the margin its price gain keeps. 0 at kappa2 0.
    pub fn inventory_gain(&self, k1: f64, e: f64, eta: f64, eps: f64, cover: f64) -> f64 {
        if self.kappa2 == 0.0 || self.gain_share <= 0.0 {
            return 0.0;
        }
        let upto = self.kappa2 / self.gain_share;
        match crate::stability::kappa2_limit(e, eta, eps, cover, k1, upto) {
            Some(limit) => self.kappa2.min(self.gain_share * limit),
            None => self.kappa2,
        }
    }

    /// [`Self::inventory_gain`] for buyers who follow the posted price at the monthly rate `rho` (ADR 1297): kappa2 capped at the
    /// share m of [`crate::slow_stability::kappa2_limit_slow`].
    pub fn slow_inventory_gain(
        &self,
        k1: f64,
        e: f64,
        rho: f64,
        eta: f64,
        eps: f64,
        cover: f64,
    ) -> f64 {
        if self.kappa2 == 0.0 || self.gain_share <= 0.0 {
            return 0.0;
        }
        let upto = self.kappa2 / self.gain_share;
        crate::slow_stability::kappa2_limit_slow(e, rho, eta, eps, cover, k1, upto)
            .map_or(self.kappa2, |limit| {
                self.kappa2.min(self.gain_share * limit)
            })
    }

    /// These parameters with competitive storage on at the owner-approved values (2026-10-30,
    /// agriculture's psi 2026-12-13, ADR 0732; DESIGN 17 P56, P144 to P146): delta 0.003, 0.0005,
    /// 0.001, 0 and psi 10.42, 1.0, 3.571, 5.714
    /// for goods 0, 1, 2, 5. Off by default until a value set passes the stability checks
    /// (ADR 0091, As built).
    #[must_use]
    pub fn with_storage(self) -> Self {
        assert_eq!(
            self.goods,
            Goods::p2(),
            "the approved storage values are for the P2 goods"
        );
        Self {
            storage_loss: vec![0.003, 0.0005, 0.001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            speculation: vec![10.42, 1.0, 3.571, 0.0, 0.0, 5.714, 0.0, 0.0, 0.0, 0.0],
            ..self
        }
    }

    /// Whether good `g`'s origin markets hold stock by competitive storage (ADR 0091): a
    /// storable good with a positive speculation intensity or storage loss. Otherwise the
    /// stock rule applies, kappa2 term included.
    pub fn stores(&self, g: usize) -> bool {
        self.goods.storable[g] && (self.speculation[g] > 0.0 || self.storage_loss[g] > 0.0)
    }

    /// Refuses a storable good with a storage loss and no speculation (P56 delta > 0, P144 psi
    /// = 0): its stock would spoil with nothing targeting it, a slowly growing root of the
    /// storage loop (trade SPEC, Competitive storage). Refuses a stored good without a positive
    /// cover (P02), convenience elasticity (P145) or carrying cost k + delta (P56): the order's
    /// adjustment speed and target stock divide by them (ADR 0280).
    pub fn check_storage(&self) -> Result<(), String> {
        if let Some(g) = (0..self.goods.n()).find(|&g| {
            self.goods.storable[g] && self.storage_loss[g] > 0.0 && self.speculation[g] <= 0.0
        }) {
            return Err(format!(
                "good {g} has a storage loss {} and no speculation intensity: an untargeted \
                 stock that spoils; set P144 psi or P56 delta 0",
                self.storage_loss[g]
            ));
        }
        if let Some(re) = &self.re_storage {
            if re.sigma.len() != self.goods.n() {
                return Err(format!(
                    "the storage switch has {} shock sizes for {} goods",
                    re.sigma.len(),
                    self.goods.n()
                ));
            }
            if !(re.normal_gain > 0.0 && re.normal_gain <= 1.0) {
                return Err(format!(
                    "the storage switch's normal-supply gain (P190) is {}, outside (0, 1]",
                    re.normal_gain
                ));
            }
            if let Some(g) = (0..self.goods.n())
                .find(|&g| self.stores(g) && !(re.sigma[g] > 0.0 && re.sigma[g].is_finite()))
            {
                return Err(format!(
                    "good {g} is stored under the storage switch with shock size (P189) {}; \
                     the pack supplies it (#960)",
                    re.sigma[g]
                ));
            }
        }
        for g in (0..self.goods.n()).filter(|&g| self.stores(g)) {
            let carry = self.storage_cost[g] + self.storage_loss[g];
            for (name, x) in [
                ("cover s (P02)", self.coverage[g]),
                ("convenience elasticity zeta (P145)", self.convenience[g]),
                ("carrying cost k + delta (P56)", carry),
            ] {
                if x.is_nan() || x <= 0.0 {
                    return Err(format!(
                        "good {g} is stored with {name} {x}: the storage order divides by it"
                    ));
                }
            }
        }
        Ok(())
    }

    /// The storage order's factor on the static elasticity of an origin's orders (trade SPEC,
    /// Storage loop): (1 + psi zeta (k + delta)) / (1 + delta s) where good `g` is stored, 1
    /// otherwise.
    pub fn order_response(&self, g: usize) -> f64 {
        if !self.stores(g) {
            return 1.0;
        }
        debug_assert!(
            self.re_storage.is_none(),
            "under the storage switch the response is per market (`TradeParams::re_loop`)"
        );
        let c = self.convenience[g] * (self.storage_cost[g] + self.storage_loss[g]);
        (1.0 + self.speculation[g] * c) / (1.0 + self.storage_loss[g] * self.coverage[g])
    }

    /// The merchants' adjustment speed lambda_g toward the target stock, per month (ADR 0280):
    /// psi zeta (k + delta) / s_g, the stock-persistence rate 1 - rho of Gorton, Hayashi and
    /// Rouwenhorst from which P144 psi is derived; 0.075, 0.15, 0.05 and 0.067 for goods
    /// 0, 1, 2 and 5 at the approved values.
    pub fn storage_adjustment(&self, g: usize) -> f64 {
        let carry = self.storage_cost[g] + self.storage_loss[g];
        self.speculation[g] * self.convenience[g] * carry / self.coverage[g]
    }

    /// The stock S* merchants want to hold at buyers' orders `d` and expectation `pi` (ADR
    /// 0280): s_g D max(0, 1 + pi / (zeta (k + delta))), the cover at which ADR 0091's expected
    /// net return pi + (k + delta)(z^-zeta - 1) is zero, to first order in pi (Working 1949). At
    /// pi = 0 it is P02 cover; with no buyers it is 0.
    pub fn storage_target<T: Real>(&self, g: usize, d: T, pi: T) -> T {
        let carry = self.storage_cost[g] + self.storage_loss[g];
        T::cst(self.coverage[g])
            * d
            * (T::cst(1.0) + pi / T::cst(self.convenience[g] * carry)).max(T::cst(0.0))
    }
}

impl TradeParams {
    /// The defaults with good 2's theta at the fitted [`GOOD2_THETA_FITTED`].
    #[must_use]
    pub fn fitted() -> Self {
        let mut p = Self::default();
        p.theta[2] = GOOD2_THETA_FITTED;
        p
    }
}

impl Default for TradeParams {
    fn default() -> Self {
        Self {
            goods: Goods::p2(),
            theta: vec![
                7.68,
                16.91,
                GOOD2_THETA,
                2.91,
                7.68,
                2.91,
                4.14,
                0.0,
                0.0,
                0.0,
            ],
            theta_class: vec![2, 4, 3, 0, 2, 0, 1, 0, 0, 0],
            freight_class: vec![2, 4, 3, 0, 2, 0, 1, 0, 0, 0],
            theta_scale: 1.0,
            coverage: vec![3.0, 1.0, 2.0, 2.0, 2.0, 2.0, 2.0, 0.0, 0.0, 0.0],
            kappa1: 0.05,
            gain_share: 0.5,
            kappa2: 0.0,
            c_max: 0.3,
            c_max_wage: 0.1,
            expectation_gain: EXPECTATION_GAIN,
            border_nu: vec![0.3; p2::N],
            time_cost: vec![
                0.002, 0.002, 0.002, 0.005, 0.010, 0.010, 0.010, 0.0, 0.0, 0.0,
            ],
            theta_r: 111.5,
            bulk_sea: vec![1.0, 1.0, 1.0, 0.017, 0.017],
            bulk_port: vec![1.0, 1.0, 1.0, 0.40, 0.40],
            storage_loss: vec![0.0; p2::N],
            storage_cost: vec![0.009, 0.011, 0.007, 0.0, 0.0, 0.0067, 0.0, 0.0, 0.0, 0.0],
            speculation: vec![0.0; p2::N],
            convenience: vec![1.8, 13.0, 3.5, 0.0, 0.0, 3.5, 0.0, 0.0, 0.0, 0.0],
            storage_gain: 0.006,
            anchor: None,
            re_storage: None,
            rho: vec![1.0; N_CLASSES],
        }
    }
}

/// The rational-expectations storage switch's parameters (RFC 0419).
#[derive(Clone, Debug, PartialEq)]
pub struct ReStorage {
    /// P189 log sd sigma_g of the supply shock per tick of each good, used at the stored goods
    /// (ADR 0536): sqrt(12) times the sd of log world production about a linear trend, annual
    /// 1980 to 1999, from the pack (#960); agriculture's literature check 0.0727.
    pub sigma: Vec<f64>,
    /// P190 gain g_n of each stored market's normal supply per month (ADR 0538).
    pub normal_gain: f64,
}

impl ReStorage {
    /// P190's value, 2/13: mean age 5.5 months, that of a 12-month window (Gorton, Hayashi and
    /// Rouwenhorst 2013).
    pub const NORMAL_GAIN: f64 = 2.0 / 13.0;
}

/// The storage loop's coefficients at a stored market under the switch, linearised at its
/// policy's steady state (RFC 0419 D7, ADR 0541; trade SPEC, Storage loop), in units of its
/// steady supply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReLoop {
    /// rho R: the orders' response to the buyers' orders, J's storage factor on demand.
    pub demand: f64,
    /// a = 1 - lambda I': the orders' response to supply, J's storage factor on supply.
    pub supply: f64,
    /// rho C': the orders' response to the stock deviation sigma.
    pub stock: f64,
    /// lambda I' m: the orders' fall per unit deviation n of the normal supply.
    pub normal: f64,
    /// g_n (P190).
    pub gain: f64,
}

impl TradeParams {
    /// [`ReLoop`] of a market of stored good `g` whose policy has steady state `steady`:
    /// `kappa_w = (1 - delta x_n) / (1 - delta I_n)`, `R = 1 + Lambda (1 - I' kappa_w)`,
    /// `C' = delta s - Lambda (1 - (1 - delta) I')`, `m = x_n - kappa_w I_n`, `Lambda = psi c =
    /// lambda s` (ADR 0280). At `I' = 0` it is the release rule's `r` with no expectation.
    pub fn re_loop(&self, g: usize, steady: Steady) -> ReLoop {
        let re = self.re_storage.as_ref().expect("the storage switch");
        let (delta, cover) = (self.storage_loss[g], self.coverage[g]);
        let big_lambda = self.storage_adjustment(g) * cover;
        let lambda = self.storage_adjustment(g);
        let rho = 1.0 / (1.0 + delta * cover);
        let Steady {
            x: x_n,
            carry: i_n,
            slope,
        } = steady;
        let kappa_w = (1.0 - delta * x_n) / (1.0 - delta * i_n);
        ReLoop {
            demand: rho * (1.0 + big_lambda * (1.0 - slope * kappa_w)),
            supply: 1.0 - lambda * slope,
            stock: rho * (delta * cover - big_lambda * (1.0 - (1.0 - delta) * slope)),
            normal: lambda * slope * (x_n - kappa_w * i_n),
            gain: re.normal_gain,
        }
    }
}

/// Gains of the money-anchored price rule (ADR 0338).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PriceAnchor {
    /// P03a kappa_r of traded goods, divided by E_g = theta_g + 1 per good.
    pub kappa_r_traded: f64,
    /// P03a kappa_r of local goods, E_g = 1.
    pub kappa_r_local: f64,
    /// P178 good-level gain kappa_b.
    pub kappa_b: f64,
    /// P177 money-anchor gain kappa_m.
    pub kappa_m: f64,
    /// ADR 0343 (RFC 0342): index over cells that trade and pay on sales; traded input orders are
    /// not limited by cash (ADR 0571, RFC 0430). Off by default.
    pub e3: bool,
}

impl Default for PriceAnchor {
    fn default() -> Self {
        Self {
            kappa_r_traded: 0.25,
            kappa_r_local: 0.05,
            kappa_b: 0.3,
            kappa_m: 0.2,
            e3: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_goods_refuses_a_value_that_creates_goods_or_divides_by_zero() {
        assert!(TradeParams::default().check_goods().is_ok());
        let bad: [fn(&mut TradeParams); 9] = [
            |p| p.theta_class[2] = 5,
            |p| p.rho.truncate(4),
            |p| p.bulk_sea.truncate(4),
            |p| p.theta[0] = f64::NAN,
            |p| p.theta[0] = 0.0,
            |p| p.border_nu[3] = -0.1,
            |p| p.border_nu[3] = f64::INFINITY,
            |p| p.time_cost[4] = -0.001,
            |p| p.time_cost[4] = f64::NAN,
        ];
        for (k, change) in bad.iter().enumerate() {
            let mut p = TradeParams::default();
            change(&mut p);
            assert!(p.check_goods().is_err(), "change {k}");
        }
    }

    /// P154 and P155 default to the sourced bulk freight rate for class 3 only (ADR 0247,
    /// owner ruling 2026-10-30).
    #[test]
    fn bulk_rate_is_on_for_class_3_by_default() {
        assert_eq!(
            TradeParams::default().bulk_rate(),
            Some((vec![false, false, false, true, true], 0.017, 0.40))
        );
    }

    /// RFC 0355: coal and other mining (good 2) is theta class 3 on its own at GOOD2_THETA, ordered
    /// between class 2 and fuels (good 1, class 4 at 16.91); both ship at the bulk rate, and the
    /// class values are nondecreasing in the class index.
    #[test]
    fn good_2_has_its_own_theta_class() {
        let p = TradeParams::default();
        assert_eq!((p.theta_class[2], p.theta[2]), (3, GOOD2_THETA));
        assert_eq!((p.theta_class[1], p.theta[1]), (4, 16.91));
        let members = |c: u8| (0..7).filter(|&g| p.theta_class[g] == c).count();
        assert_eq!((members(3), members(4)), (1, 1));
        let by_class: Vec<f64> = (0..N_CLASSES as u8)
            .map(|c| p.theta[(0..7).find(|&g| p.theta_class[g] == c).unwrap()])
            .collect();
        assert!(by_class.is_sorted(), "{by_class:?}");
        assert!(p.bulk_sea[3] == p.bulk_sea[4] && p.bulk_port[3] == p.bulk_port[4]);
    }

    /// ADR 0263: below J_ref = 2 m / kappa1 the gain is kappa1 bit for bit; above it the loop
    /// gain kappa1_cell J is 2 m.
    /// kappa2_cell: 0 when the inventory term is off; kappa2 where the market's limit is above
    /// kappa2 / m; else the share m of the limit, inside the region at the cell's kappa1.
    #[test]
    fn inventory_gain_caps_at_the_share_of_the_limit() {
        let p = TradeParams::default();
        assert_eq!(p.inventory_gain(0.05, 0.6, 0.3, 2.61, 1.0), 0.0);
        let on = |kappa2| TradeParams {
            kappa2,
            ..p.clone()
        };
        // oil, default mode: limit about 0.040 at kappa1 0.05
        let limit = crate::stability::kappa2_limit(0.6, 0.3, 2.61, 1.0, 0.05, 1.0).unwrap();
        assert_eq!(on(0.01).inventory_gain(0.05, 0.6, 0.3, 2.61, 1.0), 0.01);
        for kappa2 in [0.03, 0.05, 0.5] {
            let k = on(kappa2).inventory_gain(0.05, 0.6, 0.3, 2.61, 1.0);
            assert_eq!(k, 0.5 * limit, "kappa2 {kappa2}");
            assert!(crate::stability::stable(0.6, 0.3, 2.61, 1.0, 0.05, k));
        }
        // a market whose region reaches past kappa2 / m keeps kappa2
        assert_eq!(on(0.05).inventory_gain(0.05, 0.6, 0.3, 0.9, 3.0), 0.05);
    }

    #[test]
    fn price_gain_caps_at_the_share_of_the_limit() {
        let p = TradeParams::default();
        assert_eq!((p.kappa1, p.gain_share), (0.05, 0.5));
        for j in [0.0, 0.6, 12.5, 16.9, 20.0] {
            assert_eq!(p.price_gain(j).to_bits(), p.kappa1.to_bits(), "J {j}");
        }
        for j in [20.5, 36.9, 42.0, 1e6] {
            let loop_gain = p.price_gain(j) * j;
            assert!((loop_gain - 1.0).abs() < 1e-15, "J {j}: {loop_gain}");
        }
        let p = TradeParams {
            gain_share: 0.25,
            kappa1: 0.1,
            ..p
        };
        assert_eq!(p.price_gain(5.0), 0.1);
        assert!((p.price_gain(10.0) - 0.05).abs() < 1e-17);
    }

    /// A stored good needs a positive cover, convenience elasticity and carrying cost: the
    /// order's adjustment speed psi zeta (k + delta) / s and target s D (1 + pi / (zeta (k +
    /// delta))) divide by them (ADR 0280). The approved values and storage off pass.
    #[test]
    fn check_storage_refuses_a_stored_good_without_cover_zeta_or_carry() {
        let on = TradeParams::default().with_storage();
        assert!(TradeParams::default().check_storage().is_ok());
        assert!(on.check_storage().is_ok());
        let mut cover = on.clone();
        cover.coverage[1] = 0.0;
        let mut zeta = on.clone();
        zeta.convenience[2] = 0.0;
        let mut carry = on.clone();
        (carry.storage_cost[5], carry.storage_loss[5]) = (0.0, 0.0);
        for (name, p, good) in [("cover", cover, 1), ("zeta", zeta, 2), ("carry", carry, 5)] {
            let err = p.check_storage().expect_err(name);
            assert!(err.starts_with(&format!("good {good} ")), "{name}: {err}");
        }
    }

    /// A NaN multiplier is reported as a bad rate, not as two classes that differ.
    #[test]
    #[should_panic(expected = "bulk freight rate (NaN, 1.0) of class 3")]
    fn bulk_rate_rejects_nan() {
        TradeParams {
            bulk_sea: vec![1.0, 1.0, 1.0, f64::NAN, 1.0],
            ..TradeParams::default().bulk_off()
        }
        .bulk_rate();
    }
}
