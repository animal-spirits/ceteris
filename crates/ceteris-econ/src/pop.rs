//! Cohort cells, ageing, Brass mortality and tempo fertility (P4 Branch A, `specs/pop/SPEC.md`). Counts are exact integers;
//! every flow is a pair of transfers, so population changes only by births, deaths and moves.

use ceteris_core::apportion::largest_remainder;
use ceteris_core::invariant::overflow;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

/// Five-year age bands 0-4 .. 95-99 plus 100 and over (ADR 0722).
pub const N_AGE: usize = 21;
pub const N_SEX: usize = 2;
/// None or in school, below secondary, secondary, tertiary.
pub const N_EDU: usize = 4;
/// Cells per province.
pub const CELLS: usize = N_AGE * N_SEX * N_EDU;
/// Years per band: the share of a band that ages out each year is `1 / BAND_YEARS`.
const BAND_YEARS: u64 = 5;
/// Ticks (months) per ageing step.
pub const AGEING_PERIOD: u32 = 12;

/// Population by (province, age band, sex, education), province-major.
#[derive(Clone, Debug)]
pub struct Cohorts {
    n: Vec<u64>,
    /// Fifths of a person per cell not yet moved out of its band (0..5); carried so repeated
    /// floors do not bias ageing downward.
    residue: Vec<u8>,
    /// Deaths expected per cell and not yet taken, in persons, one per cell in the layout of
    /// `n`, within [-0.5, 0.5] (ADRs 0914, 0916).
    death_carry: Vec<f64>,
    /// Births expected per (province, sex) and not yet taken, in persons, [`N_SEX`] per
    /// province (ADRs 0915, 0916).
    birth_carry: Vec<f64>,
    scratch: Vec<u64>,
}

/// Equal by state, the carries by bit pattern; the scratch buffer is not state.
impl PartialEq for Cohorts {
    fn eq(&self, other: &Self) -> bool {
        let bits = |a: &[f64], b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
        };
        self.n == other.n
            && self.residue == other.residue
            && bits(&self.death_carry, &other.death_carry)
            && bits(&self.birth_carry, &other.birth_carry)
    }
}
impl Eq for Cohorts {}

#[inline]
pub fn cell(a: usize, s: usize, e: usize) -> usize {
    (a * N_SEX + s) * N_EDU + e
}

impl Cohorts {
    pub fn new(n_provinces: usize) -> Self {
        Self {
            n: vec![0; n_provinces * CELLS],
            residue: vec![0; n_provinces * CELLS],
            death_carry: vec![0.0; n_provinces * CELLS],
            birth_carry: vec![0.0; n_provinces * N_SEX],
            scratch: vec![0; CELLS],
        }
    }

    /// Cohorts with the counts `n`, [`CELLS`] per province in [`cell`] order, province-major,
    /// and every age residue and death and birth carry zero: the start of a run
    /// (`specs/pop/SPEC.md`, State components).
    pub fn from_counts(n: Vec<u64>) -> Self {
        assert!(
            !n.is_empty() && n.len().is_multiple_of(CELLS),
            "{} counts are not whole provinces of {CELLS} cells",
            n.len()
        );
        Self {
            residue: vec![0; n.len()],
            death_carry: vec![0.0; n.len()],
            birth_carry: vec![0.0; n.len() / CELLS * N_SEX],
            n,
            scratch: vec![0; CELLS],
        }
    }

    pub fn n_provinces(&self) -> usize {
        self.n.len() / CELLS
    }

    pub fn get(&self, p: usize, a: usize, s: usize, e: usize) -> u64 {
        self.n[p * CELLS + cell(a, s, e)]
    }

    pub fn set(&mut self, p: usize, a: usize, s: usize, e: usize, v: u64) {
        self.n[p * CELLS + cell(a, s, e)] = v;
    }

    pub fn counts(&self) -> &[u64] {
        &self.n
    }

    /// Replaces all counts, same length; for system 227, which builds the next state aside.
    pub(crate) fn replace_counts(&mut self, n: Vec<u64>) {
        assert_eq!(n.len(), self.n.len());
        self.n = n;
    }

    pub fn total(&self) -> u64 {
        self.n.iter().sum()
    }

    /// Persons of province `p` in the age bands `bands`, every sex and level.
    pub fn in_bands(&self, p: usize, bands: core::ops::Range<usize>) -> u64 {
        const BAND: usize = N_SEX * N_EDU;
        self.n[p * CELLS + bands.start * BAND..p * CELLS + bands.end * BAND]
            .iter()
            .sum()
    }

    /// Persons of province `p` in the age bands `bands` by education level, both sexes.
    pub fn by_level(&self, p: usize, bands: core::ops::Range<usize>) -> [u64; N_EDU] {
        let mut out = [0; N_EDU];
        for a in bands {
            for s in 0..N_SEX {
                for (e, n) in out.iter_mut().enumerate() {
                    *n += self.get(p, a, s, e);
                }
            }
        }
        out
    }

    /// Persons per province.
    pub fn province_totals(&self) -> Vec<u64> {
        self.n
            .as_chunks::<CELLS>()
            .0
            .iter()
            .map(|n| n.iter().sum())
            .collect()
    }

    /// Whether `tick` (the cohort tick count, never a date: ADR 0241) is an ageing tick.
    pub fn is_ageing_tick(tick: u32) -> bool {
        tick.is_multiple_of(AGEING_PERIOD)
    }

    /// Moves persons to the next band once: out of band `a < N_AGE - 1` goes
    /// `(N + residue) / 5`, the remainder carried in the cell's residue; the last band is
    /// absorbing. Outflows are taken from the pre-step counts, so nobody moves twice.
    pub fn age(&mut self) {
        self.age_entering(None);
    }

    /// [`Cohorts::age`], with band 10-14's outflow at education 0 entering 15-19 split across
    /// levels by `entry[p][s]` in province p (ADR 0731), largest remainder, so the counts sum
    /// to the outflow. Persons of 10-14 above education 0, whom no pack table or flow puts
    /// there, keep their level. `None` is plain ageing.
    pub fn age_entering(&mut self, entry: Option<&[[[f64; N_EDU]; N_SEX]]>) {
        const STRIDE: usize = N_SEX * N_EDU;
        if let Some(entry) = entry {
            assert_eq!(
                entry.len(),
                self.n_provinces(),
                "one entry split per province"
            );
        }
        for (p, (n, res)) in self
            .n
            .as_chunks_mut::<CELLS>()
            .0
            .iter_mut()
            .zip(self.residue.as_chunks_mut::<CELLS>().0.iter_mut())
            .enumerate()
        {
            let entry = entry.map(|x| &x[p]);
            let out = &mut self.scratch;
            for a in 0..N_AGE - 1 {
                for k in 0..N_SEX * N_EDU {
                    let c = a * N_SEX * N_EDU + k;
                    let total = n[c] + u64::from(res[c]);
                    out[c] = total / BAND_YEARS;
                    res[c] = (total % BAND_YEARS) as u8;
                }
            }
            for k in 0..N_SEX * N_EDU {
                out[(N_AGE - 1) * N_SEX * N_EDU + k] = 0;
            }
            let split =
                |c: usize| entry.is_some() && c / STRIDE == ENTRY_BAND && c.is_multiple_of(N_EDU);
            for c in 0..CELLS {
                n[c] -= out[c];
                if c >= STRIDE && !split(c - STRIDE) {
                    n[c] += out[c - STRIDE];
                }
            }
            if let Some(entry) = entry {
                for (s, shares) in entry.iter().enumerate() {
                    let moved = out[cell(ENTRY_BAND, s, 0)];
                    for (e, k) in apportion(moved, shares).into_iter().enumerate() {
                        n[cell(ENTRY_BAND + 1, s, e)] += k;
                    }
                }
            }
        }
    }

    /// Ageing on the monthly clock: acts only on ageing ticks.
    pub fn age_at(&mut self, tick: u32) {
        if Self::is_ageing_tick(tick) {
            self.age();
        }
    }
}

/// The whole persons in `x`, rounded down: a NaN, a negative or a count beyond `u64` is a
/// broken invariant (ADR 0214), never 0 or the bound a cast would give.
pub(crate) fn persons(x: f64) -> u64 {
    if x.is_nan() || x < 0.0 || x >= 2f64.powi(64) {
        overflow(format!(
            "a person count of {x} is not a whole number of persons"
        ));
    }
    x as u64
}

/// `persons(x)` held to `cap`, compared before converting so that a valid count rounded up to
/// the next float at the `u64` boundary takes the cap rather than halting.
fn capped(x: f64, cap: u64) -> u64 {
    if x >= cap as f64 { cap } else { persons(x) }
}

/// The whole persons a carried flow takes this month, `min(cap, max(0, round(target)))`:
/// `target`, the exact expectation plus the carry, rounded half away from zero (`libm::round`),
/// floored at zero, so a carry of -0.5 with nothing expected takes nobody, and held to `cap`
/// (ADRs 0914, 0915). A NaN target halts (ADR 0214).
pub(crate) fn carried(target: f64, cap: u64) -> u64 {
    let r = libm::round(target);
    if r <= 0.0 { 0 } else { capped(r, cap) }
}

/// Largest-remainder (Hamilton) rounding of `exact` to integers summing to `round(sum)`; ties
/// go to the lowest index, no cell exceeds its cap. Order-independent of threads: sequential.
fn hamilton<const K: usize>(exact: &[f64; K], cap: &[u64; K]) -> [u64; K] {
    let mut out = [0u64; K];
    let mut order: [usize; K] = core::array::from_fn(|k| k);
    hamilton_into(exact, cap, &mut out, &mut order);
    out
}

/// [`hamilton`] on slices: the one rounding routine behind both. `order` is scratch of the
/// same length.
pub(crate) fn hamilton_into(exact: &[f64], cap: &[u64], out: &mut [u64], order: &mut [usize]) {
    let mut floors = 0u128;
    let mut sum = 0.0;
    let mut caps = 0u128;
    for k in 0..exact.len() {
        out[k] = capped(exact[k], cap[k]);
        floors += u128::from(out[k]);
        sum += exact[k];
        caps += u128::from(cap[k]);
        order[k] = k;
    }
    let total = match u64::try_from(caps) {
        Ok(c) => capped(libm::round(sum), c),
        Err(_) => persons(libm::round(sum)),
    };
    let mut left = u128::from(total).saturating_sub(floors);
    let frac = |k: usize| exact[k] - libm::floor(exact[k]);
    order.sort_by(|&i, &j| frac(j).total_cmp(&frac(i)).then(i.cmp(&j)));
    for &k in order.iter() {
        if left == 0 {
            break;
        }
        if out[k] < cap[k] {
            out[k] += 1;
            left -= 1;
        }
    }
}

/// Largest-remainder split of exactly `total` persons in proportion to `weights` (not all
/// zero, none negative); ties go to the lowest index ([`largest_remainder`]).
fn apportion<const K: usize>(total: u64, weights: &[f64; K]) -> [u64; K] {
    let mut out = [0u64; K];
    largest_remainder(total, weights, &mut out);
    out
}

/// Bands 0-4 .. 10-14, below 15, which die at the national Brass level, whatever their
/// education (ADRs 0718, 0896).
pub const CHILD_BANDS: core::ops::Range<usize> = 0..3;

/// Brass relational life tables per country: `logit(1 - l_x) = alpha + beta * logit(1 -
/// l_x^std)` (`specs/pop/SPEC.md`, Mortality), alpha country c's level by education from age 15
/// and its national level below (ADR 0895). `std_l[c][s][a]` is country c's standard, its
/// survivorship to the start of band `a` (`std_l[c][s][0] = 1`, every entry positive): its own
/// 2000 table to 15 and its reference table above (ADRs 0895, 0896); the open band dies at the
/// rate `1 / e100[s]` a year of the country (ADR 0723). `std_l` and `country` have one entry per
/// country, in the world's country order.
#[derive(Clone, Debug, PartialEq)]
pub struct Brass {
    pub std_l: Vec<[[f64; N_AGE]; N_SEX]>,
    /// Per country, in the world's country order: slope, levels and e100.
    pub country: Vec<CountryMortality>,
}

impl Brass {
    /// Every province in one country of standard `std_l` and mortality `m`: the kernel outside
    /// a world.
    pub fn one(std_l: [[f64; N_AGE]; N_SEX], m: CountryMortality) -> Self {
        Self {
            std_l: vec![std_l],
            country: vec![m],
        }
    }

    pub fn n_countries(&self) -> usize {
        self.country.len()
    }

    /// Survivorship to the start of band `a` of sex `s` in country `c` at Brass level `alpha`
    /// and slope `beta`.
    fn transformed(&self, c: usize, s: usize, alpha: f64, beta: f64, a: usize) -> f64 {
        let l = self.std_l[c][s][a];
        if a == 0 {
            return 1.0;
        }
        let y = alpha + beta * libm::log((1.0 - l) / l);
        1.0 / (1.0 + libm::exp(y))
    }

    /// Probability of dying in one month for a person of country `c` in band `a`: from band
    /// survival `l_{a+1} / l_a` spread over 60 months, at the national level in
    /// [`CHILD_BANDS`] and at education `e`'s from 15; in the open band `1 - exp(-1 / (12
    /// e100))`.
    pub fn monthly_q(&self, c: usize, a: usize, s: usize, e: usize) -> f64 {
        let m = &self.country[c];
        if a == N_AGE - 1 {
            return 1.0 - libm::exp(-1.0 / (12.0 * m.e100[s]));
        }
        let alpha = if CHILD_BANDS.contains(&a) {
            m.national
        } else {
            m.alpha[e]
        };
        let ratio =
            self.transformed(c, s, alpha, m.beta, a + 1) / self.transformed(c, s, alpha, m.beta, a);
        1.0 - libm::pow(ratio.clamp(0.0, 1.0), 1.0 / 60.0)
    }

    /// Country `c`'s monthly risk of every cell, in [`cell`] order.
    fn table(&self, c: usize) -> [f64; CELLS] {
        let mut q = [0.0; CELLS];
        for a in 0..N_AGE {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    q[cell(a, s, e)] = self.monthly_q(c, a, s, e);
                }
            }
        }
        q
    }
}

/// Cause-group Brass level (ADR 0033, `specs/pop/SPEC.md` Branch B1): `alpha_e` is the sum of
/// the communicable, non-communicable and injury components plus additive hazards. Hazards are
/// zero until P7 and P8.
#[derive(Clone, Debug, PartialEq)]
pub struct CauseGroups {
    pub communicable: [f64; N_EDU],
    pub non_communicable: [f64; N_EDU],
    pub injuries: [f64; N_EDU],
    pub hazards: [f64; N_EDU],
}

impl CauseGroups {
    /// Components that sum to `alpha`, all on the first component, hazards zero.
    pub fn from_level(alpha: [f64; N_EDU]) -> Self {
        Self {
            communicable: alpha,
            non_communicable: [0.0; N_EDU],
            injuries: [0.0; N_EDU],
            hazards: [0.0; N_EDU],
        }
    }

    pub fn alpha(&self) -> [f64; N_EDU] {
        core::array::from_fn(|e| {
            self.communicable[e] + self.non_communicable[e] + self.injuries[e] + self.hazards[e]
        })
    }

    /// Country mortality `base` with its level by education the sum of these components; the
    /// slope, the national level of [`CHILD_BANDS`] and e100 are `base`'s (cause groups are
    /// research pack only and unfitted, ADR 0050).
    pub fn mortality(&self, base: CountryMortality) -> CountryMortality {
        CountryMortality {
            alpha: self.alpha(),
            ..base
        }
    }
}

/// Ages 15 to 64, the pack's working ages.
pub const WORKING_BANDS: core::ops::Range<usize> = 3..13;

/// First and one-past-last band of childbearing: 15-19 .. 45-49.
pub const FERT_BANDS: core::ops::Range<usize> = 3..10;
/// Standard deviation of age at childbearing, years (spread held fixed; only the mean shifts).
const TEMPO_SD: f64 = 5.5;
/// Male births per 100 female births (data constant).
const SEX_RATIO: [f64; N_SEX] = [105.0, 100.0];
/// Sub-points per band when integrating the age-at-birth density.
const SUBPOINTS: usize = 5;

/// Fertility by quantum and tempo (ADR 0032, Bongaarts and Feeney 1998): per (province,
/// education) a completed-fertility quantum `tfr`, a mean age at childbearing `mu` and its
/// drift `mu_rate` (years per year). Period fertility is `tfr * (1 - mu_rate)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Fertility {
    pub tfr: Vec<[f64; N_EDU]>,
    pub mu: Vec<[f64; N_EDU]>,
    pub mu_rate: Vec<[f64; N_EDU]>,
}

impl Fertility {
    pub fn uniform(n_provinces: usize, tfr: f64, mu: f64) -> Self {
        Self {
            tfr: vec![[tfr; N_EDU]; n_provinces],
            mu: vec![[mu; N_EDU]; n_provinces],
            mu_rate: vec![[0.0; N_EDU]; n_provinces],
        }
    }

    /// Share of the age-at-birth distribution in each childbearing band: a gamma density on
    /// age 15 with mean `mu` and fixed spread, truncated to 15-49 and renormalised.
    pub fn band_weights(mu: f64) -> [f64; FERT_BANDS.end - FERT_BANDS.start] {
        let m = (mu - 15.0).max(1.0);
        let shape = m * m / (TEMPO_SD * TEMPO_SD);
        let scale = TEMPO_SD * TEMPO_SD / m;
        let mut w = [0.0; FERT_BANDS.end - FERT_BANDS.start];
        for (i, a) in FERT_BANDS.enumerate() {
            for j in 0..SUBPOINTS {
                let y = (5 * a) as f64 + (j as f64 + 0.5) * 5.0 / SUBPOINTS as f64 - 15.0;
                w[i] += libm::exp((shape - 1.0) * libm::log(y) - y / scale);
            }
        }
        let total: f64 = w.iter().sum();
        w.map(|x| x / total)
    }

    /// Annual births per woman in each childbearing band.
    pub fn asfr(tfr: f64, mu: f64, mu_rate: f64) -> [f64; FERT_BANDS.end - FERT_BANDS.start] {
        let scale = tfr * (1.0 - mu_rate).max(0.0) / 5.0;
        Self::band_weights(mu).map(|x| x * scale)
    }
}

/// Persons born and dead in a step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Flows {
    /// Per province; empty while fertility is off.
    pub births: Vec<u64>,
    /// Per province; empty while mortality is off.
    pub deaths: Vec<u64>,
}

impl Flows {
    pub fn total_births(&self) -> u64 {
        self.births.iter().sum()
    }

    pub fn total_deaths(&self) -> u64 {
        self.deaths.iter().sum()
    }
}

impl Cohorts {
    /// One month of mortality, every province in country 0 of `brass`: the kernel outside a
    /// world. Each cell dies with its carry ([`Cohorts::die_with`]); returns the deaths per
    /// province.
    pub fn die(&mut self, brass: &Brass) -> Vec<u64> {
        let country = vec![0; self.n_provinces()];
        self.die_with(brass, &country, None)
    }

    /// One month of mortality, province p at the Brass table of its country `country[p]`
    /// (`specs/pop/SPEC.md`, Mortality), plus an additive monthly death probability per
    /// (province, band), `extra[p * N_AGE + a]`, on every sex and education cell (disease
    /// excess, B2). Each cell c takes `D = min(N, max(0, round(N min(q + extra, 1) + k)))`
    /// deaths, k its death carry, which becomes `clamp(N min(q + extra, 1) + k - D, -0.5, 0.5)`,
    /// so its cumulative deaths stay within one half of their expectation except across months
    /// where the cap or the floor binds (ADR 0914). Returns the deaths per province.
    pub fn die_with(
        &mut self,
        brass: &Brass,
        country: &[usize],
        extra: Option<&[f64]>,
    ) -> Vec<u64> {
        assert_eq!(
            country.len(),
            self.n_provinces(),
            "one country per province"
        );
        let q: Vec<[f64; CELLS]> = (0..brass.n_countries()).map(|c| brass.table(c)).collect();
        let mut deaths = vec![0; self.n_provinces()];
        for (p, (n, carry)) in self
            .n
            .as_chunks_mut::<CELLS>()
            .0
            .iter_mut()
            .zip(self.death_carry.as_chunks_mut::<CELLS>().0.iter_mut())
            .enumerate()
        {
            let q = &q[country[p]];
            for a in 0..N_AGE {
                let base = a * N_SEX * N_EDU;
                let add = extra.map_or(0.0, |x| x[p * N_AGE + a]);
                for c in base..base + N_SEX * N_EDU {
                    let target = n[c] as f64 * (q[c] + add).min(1.0) + carry[c];
                    let d = carried(target, n[c]);
                    n[c] -= d;
                    deaths[p] += d;
                    carry[c] = (target - d as f64).clamp(-0.5, 0.5);
                }
            }
        }
        deaths
    }

    /// One month of births: per province, mothers by education and band give the exact
    /// expectation B; sex s takes `max(0, round(B r_s + k_s))`, r_s its share of 105 to 100 and
    /// k_s the province's birth carry of the sex, which keeps the difference held to [-0.5, 0.5]
    /// (ADR 0915). Newborns enter band 0, education 0. Returns the births per province.
    pub fn bear(&mut self, fert: &Fertility) -> Vec<u64> {
        let mut births = vec![0; self.n_provinces()];
        let ratio: f64 = SEX_RATIO.iter().sum();
        for (p, (n, carry)) in self
            .n
            .as_chunks_mut::<CELLS>()
            .0
            .iter_mut()
            .zip(self.birth_carry.as_chunks_mut::<N_SEX>().0.iter_mut())
            .enumerate()
        {
            let mut exact = 0.0;
            for e in 0..N_EDU {
                let rates = Fertility::asfr(fert.tfr[p][e], fert.mu[p][e], fert.mu_rate[p][e]);
                for (i, a) in FERT_BANDS.enumerate() {
                    exact += rates[i] / 12.0 * n[cell(a, 1, e)] as f64;
                }
            }
            for (s, r) in SEX_RATIO.iter().enumerate() {
                let target = exact * r / ratio + carry[s];
                let b = carried(target, u64::MAX);
                carry[s] = (target - b as f64).clamp(-0.5, 0.5);
                n[cell(0, s, 0)] += b;
                births[p] += b;
            }
        }
        births
    }
}

/// Cohort bands whose education can still progress: 15-19 .. 30-34 (`specs/pop/SPEC.md`, A3).
pub const PROGRESS_BANDS: core::ops::Range<usize> = 3..7;
/// Band 10-14, whose outflow enters 15-19 split across levels (ADR 0731).
pub const ENTRY_BAND: usize = 2;
/// The bands the response f acts on, 10-14 .. 30-34: whose persons count as students when
/// system 232 adds education spending per student (#1647).
pub const STUDENT_BANDS: core::ops::Range<usize> = ENTRY_BAND..PROGRESS_BANDS.end;
/// Rows of the progression table per sex: start band 10-14 (the entry split), then 15-19 ..
/// 30-34, as `econ_progression`'s start bands 2..6.
pub const PROGRESSION_ROWS: usize = PROGRESS_BANDS.end - ENTRY_BAND;
/// Upper clamp of the response factor f.
const RESPONSE_MAX: f64 = 2.0;

/// One country's progression rows: by sex, start band 10-14 .. 30-34 and transition into
/// education 1, 2, 3, as `econ_progression`'s `rate_1..3`.
pub type ProgressionRates = [[[f64; N_EDU - 1]; PROGRESSION_ROWS]; N_SEX];

/// Education progression (A3, ADRs 0730, 0731, P164). `rate[c]` is `econ_progression`'s
/// `rate_1..3` of country c by sex and start band: for 10-14 the entry split `r_k`, for 15-19 ..
/// 30-34 the yearly rates `m_{b,k}` of moving `k - 1 -> k`, both fitted so the ageing tick
/// reproduces the reconstruction's 1995 to 2000 change. The response of country c
/// `f_c = clamp((spend_c / spend_ref_c)^eps_spend * (income_c / income_ref_c)^eps_income, 0, 2)`
/// scales each, capped at 1; the ratios are [`Drivers`]'s.
#[derive(Clone, Debug, PartialEq)]
pub struct Progression {
    /// Per country, in the world's country order: by sex, start band 10-14 .. 30-34 and
    /// transition into education 1, 2, 3.
    pub rate: Vec<ProgressionRates>,
    pub eps_spend: f64,
    pub eps_income: f64,
    /// Per country, education spending per student and household income per person against
    /// their references, and the sums that measure them (system 223, #1647).
    pub drivers: Drivers,
}

impl Progression {
    /// The response f of country `c`.
    pub fn response(&self, c: usize) -> f64 {
        let f = libm::pow(self.drivers.spend_ratio(c), self.eps_spend)
            * libm::pow(self.drivers.income_ratio(c), self.eps_income);
        f.clamp(0.0, RESPONSE_MAX)
    }

    /// `min(rate f, 1)` for every row of country `c`, at its f.
    pub fn shares(&self, c: usize) -> ProgressionRates {
        let f = self.response(c);
        self.rate[c].map(|rows| rows.map(|r| r.map(|x| (x * f).min(1.0))))
    }

    /// Entrants' shares by education into 15-19 (ADR 0731), by sex, in country `c`: `1 - r1`,
    /// `r1 (1 - r2)`, `r1 r2 (1 - r3)`, `r1 r2 r3`, each `r_k` scaled by f and capped at 1.
    pub fn entry(&self, c: usize) -> [[f64; N_EDU]; N_SEX] {
        self.shares(c).map(|rows| {
            let r = rows[0];
            let mut out = [0.0; N_EDU];
            let mut reach = 1.0;
            for k in 1..N_EDU {
                out[k - 1] = reach * (1.0 - r[k - 1]);
                reach *= r[k - 1];
            }
            out[N_EDU - 1] = reach;
            out
        })
    }
}

/// What the response f reads (A3, #1647), per country. Every vector is empty, before system
/// 220 first adds a month, and every country is then at its reference (both ratios 1), or has
/// one entry per country. System 220 adds each month's household income of the country's pops
/// deflated by its consumer price level, and their persons; system 232, with fiscal on, adds
/// the month's education spending deflated the same way, and the persons in bands 10-14 ..
/// 30-34, the bands f acts on. On the ageing tick system 223 measures the year,
/// [`Drivers::measure`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drivers {
    /// Spending per student against its reference, which f reads; 1 until measured.
    pub spend_ratio: Vec<f64>,
    /// Income per person against its reference, which f reads; 1 until measured.
    pub income_ratio: Vec<f64>,
    /// Spending per student of the first year measured with a positive value; 0 until then.
    pub spend_ref: Vec<f64>,
    /// Income per person of the first year measured with a positive value; 0 until then.
    pub income_ref: Vec<f64>,
    /// Real household income since the last ageing tick (system 220).
    pub income: Vec<f64>,
    /// Person-months of the pops that income is paid to since the last ageing tick (system 220).
    pub persons: Vec<f64>,
    /// Real education spending, minor units, since the last ageing tick (system 232).
    pub spend: Vec<f64>,
    /// Student-months, persons in [`STUDENT_BANDS`], since the last ageing tick (system 232).
    pub students: Vec<f64>,
}

impl Drivers {
    /// One country at the given ratios with nothing measured, for the kernel outside a world.
    pub fn at(spend_ratio: f64, income_ratio: f64) -> Self {
        Self {
            spend_ratio: vec![spend_ratio],
            income_ratio: vec![income_ratio],
            spend_ref: vec![0.0],
            income_ref: vec![0.0],
            income: vec![0.0],
            persons: vec![0.0],
            spend: vec![0.0],
            students: vec![0.0],
        }
    }

    /// Country `c`'s spending ratio.
    pub fn spend_ratio(&self, c: usize) -> f64 {
        entry_or_reference(&self.spend_ratio, c)
    }

    /// Country `c`'s income ratio.
    pub fn income_ratio(&self, c: usize) -> f64 {
        entry_or_reference(&self.income_ratio, c)
    }

    fn columns(&self) -> [&Vec<f64>; 8] {
        self.named_columns().map(|(_, v)| v)
    }

    /// Every column with its name, in snapshot order: what a restore checks against the
    /// world's countries.
    pub(crate) fn named_columns(&self) -> [(&'static str, &Vec<f64>); 8] {
        [
            ("education drivers spend_ratio", &self.spend_ratio),
            ("education drivers income_ratio", &self.income_ratio),
            ("education drivers spend_ref", &self.spend_ref),
            ("education drivers income_ref", &self.income_ref),
            ("education drivers income", &self.income),
            ("education drivers persons", &self.persons),
            ("education drivers spend", &self.spend),
            ("education drivers students", &self.students),
        ]
    }

    /// One entry per country from the first month on.
    fn sized(&mut self, n: usize) {
        if self.spend_ratio.is_empty() {
            *self = Self {
                spend_ratio: vec![1.0; n],
                income_ratio: vec![1.0; n],
                spend_ref: vec![0.0; n],
                income_ref: vec![0.0; n],
                income: vec![0.0; n],
                persons: vec![0.0; n],
                spend: vec![0.0; n],
                students: vec![0.0; n],
            };
        }
        assert!(
            self.columns().iter().all(|v| v.len() == n),
            "education drivers: one entry per country, {n} countries"
        );
    }

    /// Adds a month of each country's real household income and its persons (system 220).
    pub fn add_income(&mut self, income: &[f64], persons: &[f64]) {
        assert_eq!(income.len(), persons.len());
        self.sized(income.len());
        for c in 0..income.len() {
            self.income[c] += income[c];
            self.persons[c] += persons[c];
        }
    }

    /// Adds a month of each country's real education spending and its students (system 232).
    pub fn add_spending(&mut self, spend: &[f64], students: &[f64]) {
        assert_eq!(spend.len(), students.len());
        self.sized(spend.len());
        for c in 0..spend.len() {
            self.spend[c] += spend[c];
            self.students[c] += students[c];
        }
    }

    /// The year's measure (system 223, before progression): per country, income per person
    /// and spending per student over the months added since the last ageing tick. Each
    /// becomes its reference the first time it is positive (in a run from 2000, the first
    /// year's, the 2000 value) and is then divided by it; a country with no persons or no
    /// students this year keeps its ratio, as does one with no reference yet. The sums are
    /// cleared.
    pub fn measure(&mut self) {
        for c in 0..self.spend_ratio.len() {
            measure(
                &mut self.income[c],
                &mut self.persons[c],
                &mut self.income_ref[c],
                &mut self.income_ratio[c],
            );
            measure(
                &mut self.spend[c],
                &mut self.students[c],
                &mut self.spend_ref[c],
                &mut self.spend_ratio[c],
            );
        }
    }

    fn encode(&self, e: &mut Encoder) {
        for v in self.columns() {
            e.f64s(v);
        }
    }

    fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        let mut v: Vec<Vec<f64>> = (0..8).map(|_| d.f64s()).collect::<Result<_, _>>()?;
        if v.iter().any(|x| x.len() != v[0].len()) {
            return Err(DecodeError(
                "education drivers: columns of different lengths".into(),
            ));
        }
        let mut next = || v.remove(0);
        Ok(Self {
            spend_ratio: next(),
            income_ratio: next(),
            spend_ref: next(),
            income_ref: next(),
            income: next(),
            persons: next(),
            spend: next(),
            students: next(),
        })
    }
}

/// `v[c]`, or 1 (at the reference) while nothing has been measured and `v` is empty.
fn entry_or_reference(v: &[f64], c: usize) -> f64 {
    if v.is_empty() { 1.0 } else { v[c] }
}

/// One measure of [`Drivers::measure`]: `sum / count` where `count > 0`, the reference set to
/// it the first time it is positive, the ratio `max(value, 0) / reference` once a reference
/// exists; then both sums cleared.
fn measure(sum: &mut f64, count: &mut f64, reference: &mut f64, ratio: &mut f64) {
    if *count > 0.0 {
        let value = *sum / *count;
        if *reference <= 0.0 && value > 0.0 {
            *reference = value;
        }
        if *reference > 0.0 {
            *ratio = value.max(0.0) / *reference;
        }
    }
    *sum = 0.0;
    *count = 0.0;
}

/// Headship rates `h[a][s][e]`, households per person (A3).
#[derive(Clone, Debug, PartialEq)]
pub struct Headship {
    pub h: [[[f64; N_EDU]; N_SEX]; N_AGE],
}

impl Headship {
    pub fn households(&self, cohorts: &Cohorts, p: usize) -> f64 {
        let mut sum = 0.0;
        for a in 0..N_AGE {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    sum += self.h[a][s][e] * cohorts.get(p, a, s, e) as f64;
                }
            }
        }
        sum
    }
}

impl Cohorts {
    /// One yearly education step (ADR 0730): in bands 15-19 .. 30-34 the share `min(m f, 1)`
    /// of each level `k - 1` moves to `k`, from the top level down, so nobody moves two levels:
    /// every outflow is taken from the pre-step count. Per band and sex the three moves are
    /// rounded together by largest remainder, none above its cell's count. Province p takes
    /// the f of its country `country[p]`.
    pub fn progress(&mut self, prog: &Progression, country: &[usize]) {
        assert_eq!(
            country.len(),
            self.n_provinces(),
            "one country per province"
        );
        for (n, &c) in self.n.as_chunks_mut::<CELLS>().0.iter_mut().zip(country) {
            let shares = prog.shares(c);
            for a in PROGRESS_BANDS {
                for (s, rows) in shares.iter().enumerate() {
                    let m = rows[a - ENTRY_BAND];
                    let exact: [f64; N_EDU - 1] =
                        core::array::from_fn(|k| n[cell(a, s, k)] as f64 * m[k]);
                    let cap: [u64; N_EDU - 1] = core::array::from_fn(|k| n[cell(a, s, k)]);
                    let out = hamilton(&exact, &cap);
                    for k in (0..N_EDU - 1).rev() {
                        n[cell(a, s, k)] -= out[k];
                        n[cell(a, s, k + 1)] += out[k];
                    }
                }
            }
        }
    }
}

/// A country's Brass mortality from `econ_mortality` (ADRs 0895 to 0897, 0723): the slope, the
/// national level, the level by education and life expectancy at 100 by sex, which closes the
/// open band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CountryMortality {
    /// Brass slope beta, both sexes.
    pub beta: f64,
    /// National Brass level alpha, both sexes, which [`CHILD_BANDS`] die at (ADR 0895).
    pub national: f64,
    /// Brass level alpha by education, from age 15.
    pub alpha: [f64; N_EDU],
    /// Life expectancy at 100, years, male then female.
    pub e100: [f64; N_SEX],
}

/// The pack's population tables (RFC 0483, ADRs 0716 to 0721) as a run reads them, which
/// `section.population` builds the section from (`specs/pop/SPEC.md`, Run switch). Country rows
/// are in pack country order; provinces are the run's (the economy's), not the pack's.
#[derive(Clone, Debug, PartialEq)]
pub struct PackTables {
    /// `econ_cohorts`: persons by run province, band, sex and education, [`CELLS`] per province
    /// in [`cell`] order, the layout of [`Cohorts::from_counts`].
    pub cohorts: Vec<u64>,
    /// Persons of `econ_cohorts` in pack provinces outside the economy, which a run does not
    /// carry, as it carries none of their econ pops.
    pub outside: u64,
    /// `econ_mortality_standard`: survivorship `l_x` per country by sex at `x = 0, 5, ..., 100`,
    /// the `std_l` of [`Brass`].
    pub std_l: Vec<[[f64; N_AGE]; N_SEX]>,
    /// `econ_mortality`, per country.
    pub mortality: Vec<CountryMortality>,
    /// `econ_fertility`: TFR by country and education, births per woman.
    pub tfr: Vec<[f64; N_EDU]>,
    /// `econ_fertility`: mean age at childbearing by country and education, years.
    pub mu: Vec<[f64; N_EDU]>,
    /// `econ_progression`'s `rate_1..3` per country, the `rate` of [`Progression`]: by sex,
    /// start band 10-14 (the entry split) to 30-34 and transition into education 1, 2, 3.
    pub progression: Vec<ProgressionRates>,
    /// `econ_headship`'s `h` per country, band and sex, households per person; `None` for a
    /// pack without the table (the CI pack until #1604).
    pub headship: Option<Vec<[[f64; N_SEX]; N_AGE]>>,
}

/// Demography on the monthly clock: education and age (yearly, system 223), then mortality and
/// fertility (system 220), in that order. A `None` mechanism is off and leaves counts as ageing
/// alone does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Demography {
    pub mortality: Option<Brass>,
    pub fertility: Option<Fertility>,
    /// Yearly, on ageing ticks, before ageing, with the entry split into 15-19.
    pub education: Option<Progression>,
}

impl Demography {
    /// [`Demography::step_in`] with every province in country 0 and no added hazard: the
    /// kernel outside a world.
    pub fn step(&self, cohorts: &mut Cohorts, tick: u32) -> Flows {
        let country = vec![0; cohorts.n_provinces()];
        self.step_in(cohorts, tick, &country, None)
    }

    /// One tick, province p in country `country[p]`, with an additive monthly death
    /// probability per (province, band), `extra[p * N_AGE + a]` (disease excess, B2):
    /// [`Demography::year_in`] on an ageing tick, then [`Demography::month_with`].
    pub fn step_in(
        &self,
        cohorts: &mut Cohorts,
        tick: u32,
        country: &[usize],
        extra: Option<&[f64]>,
    ) -> Flows {
        if Cohorts::is_ageing_tick(tick) {
            self.year_in(cohorts, country);
        }
        self.month_with(cohorts, country, extra)
    }

    /// [`Demography::year_in`] with every province in country 0: the kernel outside a world.
    pub fn year(&self, cohorts: &mut Cohorts) {
        self.year_in(cohorts, &vec![0; cohorts.n_provinces()]);
    }

    /// The yearly components, system 223 on the ageing tick (`Cadence::Annual { month: 0 }`):
    /// education progression, then ageing with band 10-14's outflow split across levels on
    /// entry to 15-19 (ADRs 0730, 0731), province p at the response of its country
    /// `country[p]`; without education, ageing alone. Both only move persons between cells of
    /// a province, so each province's total is unchanged.
    pub fn year_in(&self, cohorts: &mut Cohorts, country: &[usize]) {
        match &self.education {
            Some(p) => {
                cohorts.progress(p, country);
                let entry: Vec<_> = country.iter().map(|&c| p.entry(c)).collect();
                cohorts.age_entering(Some(&entry));
            }
            None => cohorts.age(),
        }
    }

    /// The monthly components of system 220: mortality, province p at its country
    /// `country[p]`'s Brass table, with the additive death probability `extra`, then fertility.
    pub fn month_with(
        &self,
        cohorts: &mut Cohorts,
        country: &[usize],
        extra: Option<&[f64]>,
    ) -> Flows {
        let deaths = self
            .mortality
            .as_ref()
            .map_or_else(Vec::new, |b| cohorts.die_with(b, country, extra));
        let births = self
            .fertility
            .as_ref()
            .map_or_else(Vec::new, |f| cohorts.bear(f));
        Flows { births, deaths }
    }
}

/// Snapshot encoding of the demography state: cohorts (counts, age residues, then the death and
/// birth carries, ADR 0916), then the mechanisms in field order,
/// each behind a presence byte; mortality's and progression's rows are one per country, in
/// country order. Absent entirely when population is off.
impl Demography {
    pub fn encode(&self, cohorts: &Cohorts, e: &mut Encoder) {
        e.i64s(
            &cohorts
                .n
                .iter()
                .map(|&v| i64::try_from(v).expect("count"))
                .collect::<Vec<_>>(),
        );
        e.u32s(
            &cohorts
                .residue
                .iter()
                .map(|&r| u32::from(r))
                .collect::<Vec<_>>(),
        );
        e.f64s(&cohorts.death_carry);
        e.f64s(&cohorts.birth_carry);
        e.u8(u8::from(self.mortality.is_some()));
        if let Some(b) = &self.mortality {
            e.f64s(&b.std_l.iter().flat_map(|t| t.concat()).collect::<Vec<_>>());
            let rows = &b.country;
            e.f64s(&rows.iter().map(|m| m.beta).collect::<Vec<_>>());
            e.f64s(&rows.iter().map(|m| m.national).collect::<Vec<_>>());
            e.f64s(&rows.iter().flat_map(|m| m.alpha).collect::<Vec<_>>());
            e.f64s(&rows.iter().flat_map(|m| m.e100).collect::<Vec<_>>());
        }
        e.u8(u8::from(self.fertility.is_some()));
        if let Some(f) = &self.fertility {
            for col in [&f.tfr, &f.mu, &f.mu_rate] {
                e.f64s(&col.concat());
            }
        }
        e.u8(u8::from(self.education.is_some()));
        if let Some(p) = &self.education {
            e.f64s(
                &p.rate
                    .iter()
                    .flat_map(|r| r.as_flattened().as_flattened())
                    .copied()
                    .collect::<Vec<_>>(),
            );
            e.f64s(&[p.eps_spend, p.eps_income]);
            p.drivers.encode(e);
        }
    }

    pub fn decode(d: &mut Decoder) -> Result<(Self, Cohorts), DecodeError> {
        let n = d
            .i64s()?
            .into_iter()
            .map(|v| u64::try_from(v).map_err(|_| DecodeError("negative cohort count".into())))
            .collect::<Result<Vec<_>, _>>()?;
        let residue = d
            .u32s()?
            .into_iter()
            .map(|r| u8::try_from(r).map_err(|_| DecodeError("cohort residue".into())))
            .collect::<Result<Vec<_>, _>>()?;
        if n.is_empty() || n.len() % CELLS != 0 || residue.len() != n.len() {
            return Err(DecodeError("cohort cells do not fit the layout".into()));
        }
        let death_carry = carries(d, "death", n.len())?;
        let birth_carry = carries(d, "birth", n.len() / CELLS * N_SEX)?;
        let cohorts = Cohorts {
            n,
            residue,
            death_carry,
            birth_carry,
            scratch: vec![0; CELLS],
        };
        let np = cohorts.n_provinces();
        let mut demography = Demography::default();
        if take_flag(d)? {
            let std_l = d.f64s()?;
            let beta = d.f64s()?;
            let nc = beta.len();
            if nc == 0 {
                return Err(DecodeError("mortality: no country rows".into()));
            }
            if std_l.len() != nc * N_SEX * N_AGE {
                return Err(DecodeError(format!(
                    "mortality: {} standard values for {nc} countries",
                    std_l.len()
                )));
            }
            let national = take(d, nc)?;
            let alpha = take(d, nc * N_EDU)?;
            let e100 = take(d, nc * N_SEX)?;
            demography.mortality = Some(Brass {
                std_l: (0..nc)
                    .map(|c| {
                        std::array::from_fn(|s| {
                            std::array::from_fn(|a| std_l[(c * N_SEX + s) * N_AGE + a])
                        })
                    })
                    .collect(),
                country: (0..nc)
                    .map(|c| CountryMortality {
                        beta: beta[c],
                        national: national[c],
                        alpha: std::array::from_fn(|e| alpha[c * N_EDU + e]),
                        e100: std::array::from_fn(|s| e100[c * N_SEX + s]),
                    })
                    .collect(),
            });
        }
        if take_flag(d)? {
            let mut cols = Vec::new();
            for _ in 0..3 {
                let v = take(d, np * N_EDU)?;
                cols.push(
                    (0..np)
                        .map(|p| std::array::from_fn(|e| v[p * N_EDU + e]))
                        .collect::<Vec<[f64; N_EDU]>>(),
                );
            }
            let mu_rate = cols.pop().unwrap();
            let mu = cols.pop().unwrap();
            let tfr = cols.pop().unwrap();
            demography.fertility = Some(Fertility { tfr, mu, mu_rate });
        }
        if take_flag(d)? {
            const ROW: usize = N_SEX * PROGRESSION_ROWS * (N_EDU - 1);
            let rate = d.f64s()?;
            if rate.is_empty() || !rate.len().is_multiple_of(ROW) {
                return Err(DecodeError(format!(
                    "progression: {} rates are not whole countries of {ROW}",
                    rate.len()
                )));
            }
            let k = take(d, 2)?;
            let drivers = Drivers::decode(d)?;
            let at = |c: usize, s: usize, b: usize, e: usize| {
                rate[c * ROW + (s * PROGRESSION_ROWS + b) * (N_EDU - 1) + e]
            };
            demography.education = Some(Progression {
                rate: (0..rate.len() / ROW)
                    .map(|c| {
                        std::array::from_fn(|s| {
                            std::array::from_fn(|b| std::array::from_fn(|e| at(c, s, b, e)))
                        })
                    })
                    .collect(),
                eps_spend: k[0],
                eps_income: k[1],
                drivers,
            });
        }
        Ok((demography, cohorts))
    }
}

fn take(d: &mut Decoder, len: usize) -> Result<Vec<f64>, DecodeError> {
    let v = d.f64s()?;
    if v.len() == len {
        Ok(v)
    } else {
        Err(DecodeError(format!(
            "demography column: {} entries, want {len}",
            v.len()
        )))
    }
}

/// A carry column of `len` entries, each finite and within one half of zero (ADRs 0914 to 0916).
fn carries(d: &mut Decoder, what: &str, len: usize) -> Result<Vec<f64>, DecodeError> {
    let v = d.f64s()?;
    if v.len() != len {
        return Err(DecodeError(format!(
            "{what} carries: {} entries, want {len}",
            v.len()
        )));
    }
    if let Some(x) = v.iter().find(|x| !(-0.5..=0.5).contains(*x)) {
        return Err(DecodeError(format!(
            "{what} carry {x} is not within one half"
        )));
    }
    Ok(v)
}

fn take_flag(d: &mut Decoder) -> Result<bool, DecodeError> {
    match d.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        b => Err(DecodeError(format!("invalid presence byte {b}"))),
    }
}

/// The toy's progression rows: entry split into 15-19, then the yearly rates of 15-19 .. 30-34.
const TOY_RATES: [[f64; N_EDU - 1]; PROGRESSION_ROWS] = [
    [0.8, 0.5, 0.1],
    [0.3, 0.2, 0.1],
    [0.3, 0.2, 0.1],
    [0.2, 0.1, 0.1],
    [0.1, 0.05, 0.05],
];

/// A populated toy demography with all three mechanisms on, every one of `n_countries`
/// countries at the same mortality and progression rows, for tests of the wiring and the
/// tick-cost bench (`benches/pop.rs`); never a calibration input.
pub fn toy(n_provinces: usize, n_countries: usize) -> (Demography, Cohorts) {
    let mut std_l = [[1.0; N_AGE]; N_SEX];
    for row in &mut std_l {
        for (a, v) in row.iter_mut().enumerate() {
            *v = libm::exp(-0.004 * a as f64 * a as f64 / 4.0).max(1e-6);
        }
    }
    let mut cohorts = Cohorts::new(n_provinces);
    for p in 0..n_provinces {
        for a in 0..N_AGE {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    cohorts.set(p, a, s, e, 1000 + (97 * p + 13 * a + 7 * s + e) as u64);
                }
            }
        }
    }
    let demography = Demography {
        mortality: Some(Brass {
            std_l: vec![std_l; n_countries],
            country: vec![
                CountryMortality {
                    beta: 1.0,
                    national: 0.0,
                    alpha: [0.0; N_EDU],
                    e100: [2.0; N_SEX],
                };
                n_countries
            ],
        }),
        fertility: Some(Fertility::uniform(n_provinces, 2.1, 28.0)),
        education: Some(Progression {
            rate: vec![[TOY_RATES; N_SEX]; n_countries],
            eps_spend: 1.0,
            eps_income: 0.0,
            drivers: Drivers::default(),
        }),
    };
    (demography, cohorts)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_valid_count_rounded_up_at_the_u64_boundary_takes_its_cap() {
        assert_eq!(super::capped(2f64.powi(64), u64::MAX - 1), u64::MAX - 1);
        let cap = [1u64 << 63, (1u64 << 63) - 2048, 1024];
        assert_eq!(
            crate::admission::hamilton(&cap.map(|c| c as f64), &cap),
            cap
        );
        assert!(std::panic::catch_unwind(|| super::capped(f64::NAN, 5)).is_err());
    }

    #[test]
    fn a_person_count_that_is_nan_or_negative_is_refused() {
        assert_eq!(super::persons(3.7), 3);
        for x in [f64::NAN, -1.0, f64::INFINITY] {
            assert!(
                std::panic::catch_unwind(|| super::persons(x)).is_err(),
                "{x}"
            );
        }
    }

    use super::*;
    use proptest::prelude::*;

    fn filled(seed: u64, provinces: usize) -> Cohorts {
        let mut c = Cohorts::new(provinces);
        let mut x = seed | 1;
        for v in &mut c.n {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *v = x % 5000;
        }
        c
    }

    fn prog(f: f64) -> Progression {
        Progression {
            rate: vec![[TOY_RATES; N_SEX]; 2],
            eps_spend: 1.0,
            eps_income: 0.0,
            drivers: Drivers::at(f, 1.0),
        }
    }

    #[test]
    fn added_hazards_at_zero_equal_the_brass_level() {
        let (d, _) = toy(1, 1);
        let base = d.mortality.unwrap();
        let alpha = [0.3, 0.1, -0.1, -0.4];
        let level = Brass::one(
            base.std_l[0],
            CountryMortality {
                alpha,
                ..base.country[0]
            },
        );
        let mut g = CauseGroups::from_level([0.0; N_EDU]);
        g.communicable = alpha.map(|x| x * 0.5);
        g.non_communicable = alpha.map(|x| x * 0.25);
        g.injuries = alpha.map(|x| x * 0.25);
        let split = Brass::one(base.std_l[0], g.mortality(base.country[0]));
        for e in 0..N_EDU {
            assert!((split.country[0].alpha[e] - level.country[0].alpha[e]).abs() < 1e-15);
            for a in 0..N_AGE {
                assert_eq!(
                    split.monthly_q(0, a, 0, e).to_bits(),
                    level.monthly_q(0, a, 0, e).to_bits()
                );
            }
        }
        g.hazards = [0.2; N_EDU];
        assert!(
            Brass::one(base.std_l[0], g.mortality(base.country[0])).monthly_q(0, 10, 0, 0)
                > split.monthly_q(0, 10, 0, 0)
        );
    }

    #[test]
    fn education_progression_conserves_and_leaves_other_bands_fixed() {
        let mut c = filled(11, 3);
        let before = c.clone();
        c.progress(&prog(1.0), &[0; 3]);
        assert_eq!(c.total(), before.total());
        for p in 0..3 {
            for a in (0..N_AGE).filter(|a| !PROGRESS_BANDS.contains(a)) {
                for s in 0..N_SEX {
                    for e in 0..N_EDU {
                        assert_eq!(c.get(p, a, s, e), before.get(p, a, s, e));
                    }
                }
            }
            for a in PROGRESS_BANDS {
                for s in 0..N_SEX {
                    let tot = |c: &Cohorts| (0..N_EDU).map(|e| c.get(p, a, s, e)).sum::<u64>();
                    assert_eq!(tot(&c), tot(&before));
                    assert!(c.get(p, a, s, 0) < before.get(p, a, s, 0));
                }
            }
        }
    }

    #[test]
    fn progression_responds_to_spending_and_income() {
        let hi = prog(1.5).shares(0);
        let lo = prog(0.5).shares(0);
        assert!(hi[0][1][0] > lo[0][1][0]);
        assert!(hi[1][0][1] > lo[1][0][1]);
        assert_eq!(
            prog(1.0).shares(0)[0],
            TOY_RATES,
            "f = 1 keeps the fitted rates"
        );
        assert_eq!(prog(1e9).shares(0)[0][1][2], 0.2, "f is clamped at 2");
        assert_eq!(prog(1e9).shares(0)[0][0][0], 1.0, "m f is capped at 1");
        assert_eq!(prog(0.0).shares(0)[0], [[0.0; N_EDU - 1]; PROGRESSION_ROWS]);
    }

    /// #1647: the first year measured with a positive income per person is the reference, set
    /// once; income above it raises f (eps_income > 0), below it lowers f, and a country with
    /// no persons in the year keeps its ratio. Before anything is measured every country is at
    /// its reference.
    #[test]
    fn income_above_the_first_year_reference_raises_the_response() {
        let mut p = Progression {
            eps_income: 0.5,
            drivers: Drivers::default(),
            ..prog(1.0)
        };
        assert_eq!(p.response(0), 1.0, "nothing measured: at the reference");
        p.drivers.add_income(&[400.0, 0.0], &[5.0, 0.0]);
        p.drivers.add_income(&[600.0, 0.0], &[5.0, 0.0]);
        p.drivers.measure();
        assert_eq!(
            p.drivers.income_ref,
            [100.0, 0.0],
            "income per person-month"
        );
        assert_eq!(p.drivers.income_ratio, [1.0, 1.0]);
        assert_eq!(p.response(0), 1.0);
        assert_eq!(
            (p.drivers.income[0], p.drivers.persons[0]),
            (0.0, 0.0),
            "cleared"
        );

        p.drivers.add_income(&[1500.0, 0.0], &[10.0, 0.0]);
        p.drivers.measure();
        assert_eq!(
            p.drivers.income_ref,
            [100.0, 0.0],
            "the reference is set once"
        );
        assert_eq!(p.drivers.income_ratio, [1.5, 1.0]);
        assert_eq!(p.response(0), libm::pow(1.5, 0.5));
        assert!(p.response(0) > 1.0);
        assert!(p.shares(0)[0][1][0] > TOY_RATES[1][0]);
        assert_eq!(
            p.response(1),
            1.0,
            "a country without persons keeps its ratio"
        );

        p.drivers.add_income(&[500.0, 0.0], &[10.0, 0.0]);
        p.drivers.measure();
        assert_eq!(p.drivers.income_ref[0], 100.0);
        assert!(p.response(0) < 1.0);
        p.drivers.add_income(&[-50.0, 0.0], &[10.0, 0.0]);
        p.drivers.measure();
        assert_eq!(
            p.response(0),
            0.0,
            "negative income is a ratio of 0, never NaN"
        );
    }

    /// #1647: with only income added (system 232 is off without fiscal), the spending ratio
    /// stays 1 and no spending reference is set; spending per student-month is measured like
    /// income when it is added.
    #[test]
    fn without_spending_added_the_spend_ratio_stays_one() {
        let mut d = Drivers::default();
        for _ in 0..3 {
            d.add_income(&[120.0], &[10.0]);
            d.measure();
        }
        assert_eq!((d.spend_ratio[0], d.spend_ref[0]), (1.0, 0.0));
        d.add_spending(&[300.0], &[3.0]);
        d.measure();
        d.add_spending(&[600.0], &[4.0]);
        d.measure();
        assert_eq!((d.spend_ref[0], d.spend_ratio[0]), (100.0, 1.5));
    }

    /// #1647: each province progresses at its own country's response.
    #[test]
    fn each_province_takes_its_countrys_response() {
        let mut d = Drivers::default();
        d.add_income(&[0.0, 0.0], &[0.0, 0.0]);
        d.spend_ratio = vec![1.5, 0.0];
        let p = Progression {
            drivers: d,
            ..prog(1.0)
        };
        let mut c = Cohorts::new(2);
        for q in 0..2 {
            c.set(q, 3, 0, 0, 1000);
        }
        c.progress(&p, &[0, 1]);
        assert_eq!(c.get(0, 3, 0, 1), 450, "0.3 f, f = 1.5");
        assert_eq!(c.get(1, 3, 0, 1), 0, "f = 0");
        let mut a = Cohorts::new(2);
        let mut b = Cohorts::new(2);
        for q in 0..2 {
            a.set(q, ENTRY_BAND, 0, 0, 1000);
            b.set(q, ENTRY_BAND, 0, 0, 1000);
        }
        Demography {
            education: Some(p.clone()),
            ..Default::default()
        }
        .year_in(&mut a, &[1, 1]);
        assert_eq!(a.get(0, 3, 0, 0), 200, "f = 0: every entrant at none");
        Demography {
            education: Some(p),
            ..Default::default()
        }
        .year_in(&mut b, &[0, 0]);
        assert!(b.get(0, 3, 0, 0) < 200);
    }

    /// A progression whose rows are all `row` at f = 1.
    fn flat(rows: [[f64; N_EDU - 1]; PROGRESSION_ROWS]) -> Demography {
        Demography {
            education: Some(Progression {
                rate: vec![[rows; N_SEX]],
                ..prog(1.0)
            }),
            ..Default::default()
        }
    }

    /// RFC 0488 Tests: with every rate 1, a person at none is at level 1 after one tick, not
    /// higher, wherever ageing takes them.
    #[test]
    fn a_person_moves_one_level_a_year() {
        let d = flat([[0.0; N_EDU - 1], [1.0; 3], [1.0; 3], [1.0; 3], [1.0; 3]]);
        let mut c = Cohorts::new(1);
        for a in PROGRESS_BANDS {
            c.set(0, a, 1, 0, 1000);
        }
        d.year(&mut c);
        for a in 0..N_AGE {
            assert_eq!(c.get(0, a, 1, 0), 0, "band {a} at none");
            assert_eq!(
                c.get(0, a, 1, 2) + c.get(0, a, 1, 3),
                0,
                "band {a} above level 1"
            );
        }
        assert_eq!((0..N_AGE).map(|a| c.get(0, a, 1, 1)).sum::<u64>(), 4000);
        assert_eq!(
            c.get(0, 7, 1, 1),
            200,
            "a fifth of 30-34 ages on at level 1"
        );
    }

    /// ADR 0730: progression runs before ageing, so the fifth of 30-34 that ages on carries
    /// this year's progression, and the entrants to 15-19 are not progressed on entry.
    #[test]
    fn progression_runs_before_ageing() {
        let mut rows = [[0.0; N_EDU - 1]; PROGRESSION_ROWS];
        rows[1] = [1.0, 0.0, 0.0];
        rows[4] = [1.0, 0.0, 0.0];
        let d = flat(rows);
        let mut c = Cohorts::new(1);
        c.set(0, ENTRY_BAND, 0, 0, 1000);
        c.set(0, 6, 0, 0, 1000);
        d.year(&mut c);
        assert_eq!(c.get(0, 7, 0, 1), 200);
        assert_eq!(c.get(0, 7, 0, 0), 0);
        assert_eq!(c.get(0, 6, 0, 1), 800);
        assert_eq!(c.get(0, 3, 0, 0), 200, "entrants wait a year in 15-19");
        assert_eq!(c.get(0, 3, 0, 1), 0);
    }

    /// ADR 0731: band 10-14's outflow at none enters 15-19 at levels 0..3 with shares
    /// `1 - r1`, `r1 (1 - r2)`, `r1 r2 (1 - r3)`, `r1 r2 r3`, summing to the outflow.
    #[test]
    fn the_entry_split_divides_the_10_14_outflow() {
        let mut rows = [[0.0; N_EDU - 1]; PROGRESSION_ROWS];
        rows[0] = [0.8, 0.5, 0.1];
        let d = flat(rows);
        let mut c = Cohorts::new(1);
        for s in 0..N_SEX {
            c.set(0, ENTRY_BAND, s, 0, 1000);
        }
        c.set(0, ENTRY_BAND, 1, 2, 10);
        d.year(&mut c);
        for s in 0..N_SEX {
            let entered: [u64; N_EDU] = core::array::from_fn(|e| c.get(0, 3, s, e));
            let want = if s == 0 {
                [40, 80, 72, 8]
            } else {
                [40, 80, 74, 8]
            };
            assert_eq!(entered, want, "sex {s}");
            assert_eq!(c.get(0, ENTRY_BAND, s, 0), 800);
        }
        // largest remainder: 7 persons at 0.2, 0.4, 0.36, 0.04 are 1.4, 2.8, 2.52, 0.28
        assert_eq!(apportion(7, &[0.2, 0.4, 0.36, 0.04]), [1, 3, 3, 0]);
        assert_eq!(apportion(3, &[1.0, 1.0, 1.0, 0.0]), [1, 1, 1, 0]);
        assert_eq!(
            apportion(1, &[0.5, 0.5]),
            [1, 0],
            "ties to the lowest index"
        );
        // above 2^53 a quarter of 9007199254740995 rounds up four times: the surplus goes back
        let big = 9_007_199_254_740_995;
        let split = apportion(big, &[0.25; 4]);
        assert_eq!(split.iter().sum::<u64>(), big, "#1495");
    }

    /// RFC 0488 Tests: f = 0 freezes attainment; the year is then ageing alone.
    #[test]
    fn f_zero_freezes_attainment() {
        let d = Demography {
            education: Some(prog(0.0)),
            ..Default::default()
        };
        let mut a = filled(13, 2);
        let mut b = a.clone();
        d.year(&mut a);
        b.age();
        assert_eq!(a, b);
    }

    /// The kernel's integer step follows the builder's real-valued step
    /// (`ceteris_pack::econ::progression::step`, on which ADRs 0730 and 0731 fit the rates):
    /// progression from the top level down, then a fifth of each band ages, the 10-14 outflow
    /// split on entry. On large cells every count is within rounding of it.
    #[test]
    fn the_integer_step_follows_the_real_valued_step() {
        let p = prog(1.0);
        let d = Demography {
            education: Some(p.clone()),
            ..Default::default()
        };
        let mut c = Cohorts::new(1);
        let mut x = vec![0.0f64; CELLS];
        for a in 0..N_AGE {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    let v = if a <= ENTRY_BAND && e > 0 {
                        0
                    } else {
                        1_000_000 + 7919 * (a * 8 + s * 4 + e) as u64
                    };
                    c.set(0, a, s, e, v);
                    x[cell(a, s, e)] = v as f64;
                }
            }
        }
        d.year(&mut c);
        let shares = p.shares(0);
        let entry = p.entry(0);
        for a in PROGRESS_BANDS {
            for s in 0..N_SEX {
                let m = shares[s][a - ENTRY_BAND];
                for k in (1..N_EDU).rev() {
                    let moved = m[k - 1] * x[cell(a, s, k - 1)];
                    x[cell(a, s, k - 1)] -= moved;
                    x[cell(a, s, k)] += moved;
                }
            }
        }
        for a in (0..N_AGE - 1).rev() {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    let out = x[cell(a, s, e)] / 5.0;
                    x[cell(a, s, e)] -= out;
                    if a == ENTRY_BAND && e == 0 {
                        for (k, share) in entry[s].iter().enumerate() {
                            x[cell(a + 1, s, k)] += out * share;
                        }
                    } else {
                        x[cell(a + 1, s, e)] += out;
                    }
                }
            }
        }
        for a in 0..N_AGE {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    let (got, want) = (c.get(0, a, s, e) as f64, x[cell(a, s, e)]);
                    assert!(
                        (got - want).abs() <= 3.0,
                        "band {a} sex {s} level {e}: {got} against {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn education_off_equals_status_quo() {
        let mut a = filled(3, 2);
        let mut b = a.clone();
        let off = Demography::default();
        for t in 0..36 {
            assert_eq!(off.step(&mut a, t), Flows::default());
            b.age_at(t);
        }
        assert_eq!(a, b);
    }

    #[test]
    fn demography_progresses_education_on_ageing_ticks_only() {
        let d = Demography {
            education: Some(prog(1.0)),
            ..Default::default()
        };
        let mut c = filled(5, 1);
        let before = c.clone();
        d.step(&mut c, 1);
        assert_eq!(c, before);
        d.step(&mut c, 12);
        assert_ne!(c, before);
    }

    #[test]
    fn households_sum_headship_over_cells() {
        let mut c = Cohorts::new(2);
        c.set(1, 5, 0, 2, 100);
        c.set(1, 6, 1, 3, 50);
        let mut h = Headship {
            h: [[[0.0; N_EDU]; N_SEX]; N_AGE],
        };
        h.h[5][0][2] = 0.5;
        h.h[6][1][3] = 0.4;
        assert_eq!(h.households(&c, 1), 70.0);
        assert_eq!(h.households(&c, 0), 0.0);
    }

    #[test]
    fn population_is_conserved_by_cohort_cell() {
        // Ageing is a pure transfer: per province, sex and education the total over bands is
        // unchanged, and no cell goes negative (u64 would panic in debug).
        let mut c = filled(7, 3);
        let before = c.clone();
        for t in 0..120 {
            c.age_at(t);
        }
        assert_eq!(c.total(), before.total());
        for p in 0..3 {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    let sum = |c: &Cohorts| (0..N_AGE).map(|a| c.get(p, a, s, e)).sum::<u64>();
                    assert_eq!(sum(&c), sum(&before));
                }
            }
        }
    }

    /// Persons moving one step along `chain` (bands, or education levels) between two
    /// snapshots: the movers from step `k` to `k + 1` are what steps above `k` gained. Asserts
    /// the chain total is unchanged and each step loses at most what it held.
    fn chain_moves(before: &[u64], after: &[u64], chain: &[usize]) {
        let total = |n: &[u64]| chain.iter().map(|&i| n[i]).sum::<u64>();
        assert_eq!(total(after), total(before), "chain {chain:?}");
        for k in 0..chain.len() - 1 {
            let gained: i128 = chain[k + 1..]
                .iter()
                .map(|&i| i128::from(after[i]) - i128::from(before[i]))
                .sum();
            assert!(
                (0..=i128::from(before[chain[k]])).contains(&gained),
                "chain {chain:?} step {k}: {gained} movers from {}",
                before[chain[k]]
            );
        }
    }

    /// #1290: `N_{t+1} = N_t + births - deaths + inflow - outflow` per cohort cell, each flow
    /// measured from the counts around its own kernel: ageing and education move persons one
    /// step up their chain, deaths only remove, births only enter band 0 at education 0, and
    /// migration only changes province. Kernels run in [`Demography::step_in`]'s order, then
    /// the migration step, over three years of a two-country run with every mechanism on.
    #[test]
    fn every_flow_is_conserved_by_cohort_cell() {
        use crate::migration::{ChoiceSet, Migration};
        const P: usize = 3;
        let (d, mut c) = toy(P, 1);
        let cost = [0.0, 0.5, 2.0, 0.5, 0.0, 2.0, 2.0, 2.0, 0.0];
        let mut m = Migration::new(ChoiceSet::dense(&cost, P), 2, 0.95, 0.7, 0.05);
        let (wage, country) = ([1.0, 1.5, 3.0], [0, 0, 1]);
        let at = |p: usize, a: usize, s: usize, e: usize| p * CELLS + cell(a, s, e);
        let (mut moved, mut gained_at_ageing) = (0, 0);
        for t in 0..36 {
            let mut reference = c.clone();
            let flows = d.step(&mut reference, t);

            let n0 = c.counts().to_vec();
            if Cohorts::is_ageing_tick(t) {
                c.progress(d.education.as_ref().unwrap(), &[0; P]);
            }
            let n1 = c.counts().to_vec();
            for p in 0..P {
                for a in 0..N_AGE {
                    for s in 0..N_SEX {
                        let levels: Vec<_> = (0..N_EDU).map(|e| at(p, a, s, e)).collect();
                        chain_moves(&n0, &n1, &levels);
                        if !PROGRESS_BANDS.contains(&a) {
                            assert!(levels.iter().all(|&i| n1[i] == n0[i]), "band {a}");
                        }
                    }
                }
            }

            // ageing with the entry split is plain ageing, a step up each (sex, level) chain of
            // bands, but for 10-14's movers at none, who enter 15-19 spread over the levels
            let mut plain = c.clone();
            plain.age_at(t);
            if Cohorts::is_ageing_tick(t) {
                c.age_entering(Some(&[d.education.as_ref().unwrap().entry(0); P]));
            }
            let n2 = c.counts().to_vec();
            let flat = plain.counts();
            for p in 0..P {
                for s in 0..N_SEX {
                    for e in 0..N_EDU {
                        let bands: Vec<_> = (0..N_AGE).map(|a| at(p, a, s, e)).collect();
                        chain_moves(&n1, flat, &bands);
                    }
                    let entry: Vec<_> = (0..N_EDU).map(|e| at(p, 3, s, e)).collect();
                    let lifted: i128 = entry[1..]
                        .iter()
                        .map(|&i| i128::from(n2[i]) - i128::from(flat[i]))
                        .sum();
                    assert!(entry[1..].iter().all(|&i| n2[i] >= flat[i]));
                    assert_eq!(
                        i128::from(flat[entry[0]]) - i128::from(n2[entry[0]]),
                        lifted
                    );
                    // the movers out of 10-14 at none are what the older bands at none gained
                    let movers: i128 = (ENTRY_BAND + 1..N_AGE)
                        .map(|a| at(p, a, s, 0))
                        .map(|i| i128::from(flat[i]) - i128::from(n1[i]))
                        .sum();
                    assert!(
                        lifted <= movers,
                        "province {p} sex {s}: {lifted} of {movers}"
                    );
                }
            }
            for (i, (&got, &want)) in n2.iter().zip(flat).enumerate() {
                if i % CELLS / (N_SEX * N_EDU) != 3 {
                    assert_eq!(got, want, "cell {i}");
                }
            }
            gained_at_ageing += usize::from(n2 != n1);

            let deaths = c.die(d.mortality.as_ref().unwrap());
            let n3 = c.counts().to_vec();
            assert!(n3.iter().zip(&n2).all(|(after, before)| after <= before));
            for (p, &dead) in deaths.iter().enumerate() {
                let range = p * CELLS..(p + 1) * CELLS;
                assert_eq!(
                    n2[range.clone()].iter().sum::<u64>() - n3[range].iter().sum::<u64>(),
                    dead
                );
            }

            let births = c.bear(d.fertility.as_ref().unwrap());
            let n4 = c.counts().to_vec();
            for (p, &born) in births.iter().enumerate() {
                let newborn = [at(p, 0, 0, 0), at(p, 0, 1, 0)];
                for i in p * CELLS..(p + 1) * CELLS {
                    if !newborn.contains(&i) {
                        assert_eq!(n4[i], n3[i], "province {p} cell {}", i - p * CELLS);
                    }
                }
                let entered: u64 = newborn.iter().map(|&i| n4[i] - n3[i]).sum();
                assert_eq!(entered, born);
            }
            assert_eq!(c, reference, "the kernels in order are the demography step");
            assert_eq!(Flows { births, deaths }, flows);

            let net = m
                .step(&mut c, &wage, &country, t, |o| {
                    ceteris_core::rng::Seed(42).stream(
                        t,
                        ceteris_core::schedule::SystemId(227),
                        crate::migration::KIND,
                        ceteris_core::entity::EntityId(o as u32),
                    )
                })
                .net;
            let n5 = c.counts().to_vec();
            for k in 0..CELLS {
                let across = |n: &[u64]| (0..P).map(|p| n[p * CELLS + k]).sum::<u64>();
                assert_eq!(across(&n5), across(&n4), "cell {k} over provinces");
            }
            for (p, &arrived) in net.iter().enumerate() {
                let range = p * CELLS..(p + 1) * CELLS;
                let change = n5[range.clone()].iter().sum::<u64>() as i64
                    - n4[range].iter().sum::<u64>() as i64;
                assert_eq!(change, arrived);
            }
            moved += usize::from(n5 != n4);
        }
        assert_eq!(gained_at_ageing, 3, "ageing on ticks 0, 12 and 24 only");
        assert!(moved > 30, "migration moved persons on {moved} of 36 ticks");
    }

    #[test]
    fn ageing_shifts_bands_once_per_year() {
        let mut c = Cohorts::new(1);
        for a in 0..N_AGE {
            c.set(0, a, 0, 2, 1000);
        }
        let start = c.clone();
        for t in 1..12 {
            c.age_at(t);
        }
        assert_eq!(c, start, "no step off the yearly tick");
        c.age_at(12);
        // One fifth leaves each band exactly once: no one crosses two bands.
        assert_eq!(c.get(0, 0, 0, 2), 800);
        for a in 1..N_AGE - 1 {
            assert_eq!(c.get(0, a, 0, 2), 1000, "band {a}: out 200, in 200");
        }
        assert_eq!(c.get(0, N_AGE - 1, 0, 2), 1200);
    }

    #[test]
    fn residue_removes_the_floor_bias() {
        // 3 persons in band 0: floor(3/5) = 0 forever without the carry; with it, 3 per 5 years.
        let mut c = Cohorts::new(1);
        c.set(0, 0, 0, 0, 3);
        for _ in 0..5 {
            c.age();
        }
        assert_eq!(c.get(0, 1, 0, 0), 3 - c.get(0, 0, 0, 0) - c.get(0, 2, 0, 0));
        assert!(c.get(0, 1, 0, 0) + c.get(0, 2, 0, 0) >= 2);
    }

    proptest! {
        #[test]
        fn ageing_conserves_and_is_deterministic(seed in any::<u64>(), years in 1u32..40) {
            let mut a = filled(seed, 2);
            let mut b = a.clone();
            let total = a.total();
            for t in 0..years * 12 {
                a.age_at(t);
                b.age_at(t);
            }
            prop_assert_eq!(a.total(), total);
            prop_assert_eq!(a, b);
        }
    }

    /// Gompertz-like survivorship, enough to exercise the transform.
    fn std_l() -> [[f64; N_AGE]; N_SEX] {
        let mut l = [[1.0; N_AGE]; N_SEX];
        for (s, row) in l.iter_mut().enumerate() {
            for (a, v) in row.iter_mut().enumerate() {
                let x = 5.0 * a as f64;
                *v = libm::exp(
                    -0.0002 * (1.0 + 0.1 * s as f64) * (libm::exp(0.085 * x) - 1.0) / 0.085 * 1.0,
                )
                .max(1e-6);
            }
        }
        l
    }

    fn row(alpha: f64) -> CountryMortality {
        CountryMortality {
            beta: 1.0,
            national: alpha,
            alpha: [alpha; N_EDU],
            e100: [1.8, 2.2],
        }
    }

    fn brass(alpha: f64) -> Brass {
        Brass::one(std_l(), row(alpha))
    }

    #[test]
    fn brass_identity_reproduces_the_standard() {
        let b = brass(0.0);
        for a in 0..N_AGE - 1 {
            let want = 1.0 - libm::pow(b.std_l[0][0][a + 1] / b.std_l[0][0][a], 1.0 / 60.0);
            assert!((b.monthly_q(0, a, 0, 0) - want).abs() < 1e-12, "band {a}");
        }
        assert!(brass(0.5).monthly_q(0, 10, 0, 0) > b.monthly_q(0, 10, 0, 0));
        assert!(brass(-0.5).monthly_q(0, 10, 0, 0) < b.monthly_q(0, 10, 0, 0));
    }

    /// ADR 0718: bands below 15 die at the national level whatever their education, and from
    /// 15 each level dies at its own alpha.
    #[test]
    fn bands_below_15_take_the_national_level() {
        let b = Brass::one(
            std_l(),
            CountryMortality {
                national: 0.4,
                alpha: [0.6, 0.2, 0.0, -0.3],
                ..row(0.0)
            },
        );
        let national = brass(0.4);
        for a in CHILD_BANDS {
            for e in 0..N_EDU {
                assert_eq!(
                    b.monthly_q(0, a, 1, e).to_bits(),
                    national.monthly_q(0, a, 1, 0).to_bits(),
                    "band {a}, education {e}"
                );
            }
        }
        let adult = CHILD_BANDS.end;
        for e in 0..N_EDU {
            let own = brass(b.country[0].alpha[e]);
            assert_eq!(
                b.monthly_q(0, adult, 1, e).to_bits(),
                own.monthly_q(0, adult, 1, e).to_bits()
            );
        }
        assert!(b.monthly_q(0, adult, 1, 0) > b.monthly_q(0, adult, 1, 3));
    }

    /// #1653: each province dies at its own country's Brass table; a country's row does not
    /// reach the provinces of another.
    #[test]
    fn each_province_dies_at_its_countrys_table() {
        let b = Brass {
            std_l: vec![std_l(); 2],
            country: vec![row(-0.5), row(0.8)],
        };
        let mut c = filled(3, 2);
        c.n.copy_within(..CELLS, CELLS);
        let low = c.clone().die(&Brass::one(std_l(), row(-0.5)));
        let high = c.clone().die(&Brass::one(std_l(), row(0.8)));
        let mut mixed = c.clone();
        let d = mixed.die_with(&b, &[0, 1], None);
        assert_eq!(d, [low[0], high[1]]);
        assert!(d[1] > d[0]);
        let mut swapped = c;
        assert_eq!(swapped.die_with(&b, &[1, 0], None), [high[0], low[1]]);
    }

    /// #1653, RFC 0547: the snapshot keeps every country's mortality standard and rows and its
    /// progression rows, in order, and refuses mortality columns of different lengths.
    #[test]
    fn per_country_rows_survive_a_snapshot() {
        let (mut d, c) = toy(2, 3);
        let b = d.mortality.as_mut().unwrap();
        for (k, m) in b.country.iter_mut().enumerate() {
            m.beta += 0.1 * k as f64;
            m.national = -0.2 * k as f64;
            m.alpha = [0.3, 0.1, -0.1, -0.4].map(|x| x + k as f64);
            m.e100 = [1.5 + k as f64, 2.5];
        }
        for (k, t) in b.std_l.iter_mut().enumerate() {
            t[1][7] *= 1.0 - 0.01 * k as f64;
        }
        d.education.as_mut().unwrap().rate[2] = [[[0.05; N_EDU - 1]; PROGRESSION_ROWS]; N_SEX];
        let mut e = Encoder::default();
        d.encode(&c, &mut e);
        let bytes = e.into_bytes();
        let mut dec = Decoder::new(&bytes);
        let (back, cohorts) = Demography::decode(&mut dec).unwrap();
        assert!(dec.at_end());
        assert_eq!((back, cohorts), (d.clone(), c.clone()));

        d.mortality.as_mut().unwrap().country.clear();
        let mut e = Encoder::default();
        d.encode(&c, &mut e);
        let bytes = e.into_bytes();
        let err = Demography::decode(&mut Decoder::new(&bytes)).unwrap_err();
        assert!(err.0.contains("no country rows"), "{}", err.0);

        let (mut d, c) = toy(2, 3);
        d.mortality.as_mut().unwrap().std_l.pop();
        let mut e = Encoder::default();
        d.encode(&c, &mut e);
        let bytes = e.into_bytes();
        let err = Demography::decode(&mut Decoder::new(&bytes)).unwrap_err();
        assert!(
            err.0.contains("standard values for 3 countries"),
            "{}",
            err.0
        );
    }

    /// #1653: each province progresses at its own country's rates; a country of zero rates
    /// leaves its provinces' attainment fixed.
    #[test]
    fn each_province_progresses_at_its_countrys_rates() {
        let p = Progression {
            rate: vec![
                [TOY_RATES; N_SEX],
                [[[0.0; N_EDU - 1]; PROGRESSION_ROWS]; N_SEX],
            ],
            drivers: Drivers::default(),
            ..prog(1.0)
        };
        let mut c = Cohorts::new(2);
        for q in 0..2 {
            c.set(q, 3, 0, 0, 1000);
        }
        c.progress(&p, &[0, 1]);
        assert_eq!(c.get(0, 3, 0, 1), 300, "country 0's rate 0.3");
        assert_eq!(c.get(1, 3, 0, 1), 0, "country 1's rate 0");
        assert_eq!(p.entry(1), [[1.0, 0.0, 0.0, 0.0]; N_SEX]);
        assert_ne!(p.entry(0), p.entry(1));
    }

    /// The open band dies at 1 / e100 a year whatever alpha (ADR 0723): over a year its monthly
    /// risk compounds to 1 - exp(-1 / e100).
    #[test]
    fn the_open_band_dies_at_one_over_e100() {
        let open = N_AGE - 1;
        for alpha in [-0.5, 0.0, 0.5] {
            let b = brass(alpha);
            for s in 0..N_SEX {
                let year = 1.0 - libm::pow(1.0 - b.monthly_q(0, open, s, 0), 12.0);
                let want = 1.0 - libm::exp(-1.0 / b.country[0].e100[s]);
                assert!(
                    (year - want).abs() < 1e-12,
                    "sex {s}: {year} against {want}"
                );
            }
        }
    }

    #[test]
    fn hamilton_preserves_the_rounded_total() {
        let r = hamilton(&[1.5, 2.25, 0.25, 1.0], &[9; 4]);
        assert_eq!(r.iter().sum::<u64>(), 5);
        assert_eq!(r, [2, 2, 0, 1]);
        assert_eq!(
            hamilton(&[0.5, 0.5], &[9; 2]),
            [1, 0],
            "ties to the lowest index"
        );
        assert_eq!(
            hamilton(&[0.9, 0.9], &[0, 9]),
            [0, 1],
            "capped at the cell count"
        );
    }

    #[test]
    fn mortality_off_equals_status_quo() {
        let mut off = filled(11, 3);
        let mut ageing_only = off.clone();
        let d = Demography::default();
        for t in 0..120 {
            assert_eq!(d.step(&mut off, t), Flows::default());
            ageing_only.age_at(t);
        }
        assert_eq!(off, ageing_only);
    }

    #[test]
    fn deaths_and_births_balance_the_population_change() {
        let mut c = filled(5, 4);
        let mut fert = Fertility::uniform(4, 2.1, 28.0);
        fert.mu_rate[1] = [0.05; N_EDU];
        let d = Demography {
            mortality: Some(brass(0.0)),
            fertility: Some(fert),
            education: None,
        };
        let mut pop = c.total();
        for t in 0..240 {
            let f = d.step(&mut c, t);
            pop = pop + f.total_births() - f.total_deaths();
            assert_eq!(c.total(), pop);
        }
        assert!(c.total() != filled(5, 4).total());
    }

    /// ADR 0914: a cell expecting 0.3 deaths a month, alone in its band, records 3 or 4 deaths
    /// in a year, its cumulative deaths within one half of their expectation every month. The
    /// rounding per band without a carry recorded none.
    #[test]
    fn a_cell_expecting_under_half_a_death_a_month_records_its_expectation() {
        let b = brass(0.0);
        let (a, s, e) = (1, 0, 2);
        let rate = 0.3 / 1000.0;
        let q = b.monthly_q(0, a, s, e);
        assert!(q < rate, "the standard's risk {q} is below the target");
        let mut extra = vec![0.0; N_AGE];
        extra[a] = rate - q;
        let mut c = Cohorts::new(1);
        c.set(0, a, s, e, 1000);
        let (mut died, mut expected) = (0u64, 0.0);
        for month in 0..12 {
            expected += c.get(0, a, s, e) as f64 * (q + extra[a]).min(1.0);
            died += c.die_with(&b, &[0], Some(&extra))[0];
            assert!(
                (died as f64 - expected).abs() <= 0.5,
                "month {month}: {died} deaths against {expected}"
            );
        }
        assert!((3..=4).contains(&died), "{died} deaths in a year");
        assert_eq!(c.get(0, a, s, e), 1000 - died);
    }

    /// ADR 0915: a province expecting 0.4 births a month has 4 or 5 in a year, each sex within
    /// one of its 105 to 100 share; one expecting a birth a month has about as many girls as
    /// boys, where the largest remainder split gave every birth to a boy. Without the carry the
    /// first province had none.
    #[test]
    fn a_small_province_has_its_expected_births_of_each_sex() {
        let (band, mu) = (5, 28.0);
        let per_tfr = Fertility::asfr(1.0, mu, 0.0)[band - FERT_BANDS.start] / 12.0;
        for monthly in [0.4, 1.0] {
            let mut c = Cohorts::new(1);
            c.set(0, band, 1, 0, 1000);
            let tfr = monthly / (1000.0 * per_tfr);
            let fert = Fertility::uniform(1, tfr, mu);
            let exact = 1000.0 * Fertility::asfr(tfr, mu, 0.0)[band - FERT_BANDS.start] / 12.0;
            assert!((exact - monthly).abs() < 1e-12, "{exact}");
            let mut born = 0;
            for month in 1..=12 {
                born += c.bear(&fert)[0];
                for (s, r) in SEX_RATIO.iter().enumerate() {
                    let share = exact * f64::from(month) * r / SEX_RATIO.iter().sum::<f64>();
                    let got = c.get(0, 0, s, 0) as f64;
                    assert!(
                        (got - share).abs() <= 0.5,
                        "{monthly} a month, month {month}, sex {s}: {got} against {share}"
                    );
                }
            }
            let year = 12.0 * exact;
            assert!(
                (libm::floor(year) as u64..=libm::ceil(year) as u64).contains(&born),
                "{born} births against {year}"
            );
            assert_eq!(born, c.get(0, 0, 0, 0) + c.get(0, 0, 1, 0));
        }
    }

    /// ADR 0914: where the cap binds the carry stays within one half, and a cell its deaths
    /// empty and arrivals refill keeps its carry, so its cumulative deaths stay within one half
    /// of their expectation across the refills. Resetting the carry of the empty cell broke the
    /// bound: one person at risk 0.375 refilled after each death died 3 times in 6 months
    /// against 2.25 expected.
    #[test]
    fn a_refilled_cell_keeps_the_half_person_bound() {
        let b = brass(0.0);
        let (a, s, e) = (1, 1, 0);
        let q = b.monthly_q(0, a, s, e);
        let at = |risk: f64| {
            let mut x = vec![0.0; N_AGE];
            x[a] = risk - q;
            x
        };
        let i = cell(a, s, e);

        // the cap binds: 1 + 0.5 rounds to 2, held to the one person there
        let mut c = Cohorts::new(1);
        c.set(0, a, s, e, 1);
        c.death_carry[i] = 0.5;
        assert_eq!(c.die_with(&b, &[0], Some(&at(1.0))), [1]);
        assert_eq!(c.get(0, a, s, e), 0);
        assert!((-0.5..=0.5).contains(&c.death_carry[i]));

        // a carry of -0.5 with nothing expected takes nobody, not -1
        let mut c = Cohorts::new(1);
        c.death_carry[i] = -0.5;
        assert_eq!(c.die_with(&b, &[0], Some(&at(0.0))), [0]);
        assert!((-0.5..=0.5).contains(&c.death_carry[i]));

        let risk = at(0.375);
        let mut c = Cohorts::new(1);
        let (mut died, mut expected, mut refills) = (0u64, 0.0, 0);
        for month in 0..24 {
            if c.get(0, a, s, e) == 0 {
                c.set(0, a, s, e, 1);
                refills += 1;
            }
            expected += c.get(0, a, s, e) as f64 * (q + risk[a]).min(1.0);
            died += c.die_with(&b, &[0], Some(&risk))[0];
            assert!(
                (died as f64 - expected).abs() <= 0.5 + 1e-12,
                "month {month}: {died} deaths against {expected}"
            );
            assert!((-0.5..=0.5).contains(&c.death_carry[i]));
        }
        assert!(refills > 5, "{refills} refills");
    }

    /// ADR 0916: the death and birth carries round-trip through the snapshot bit for bit, and a
    /// restore refuses carries that do not fit the cohort layout or exceed one half.
    #[test]
    fn the_carries_survive_a_snapshot() {
        let (d, mut c) = toy(2, 1);
        for t in 0..5 {
            d.step(&mut c, t);
        }
        assert!(c.death_carry.iter().any(|&k| k != 0.0));
        assert!(c.birth_carry.iter().any(|&k| k != 0.0));
        let encode = |c: &Cohorts| {
            let mut e = Encoder::default();
            d.encode(c, &mut e);
            e.into_bytes()
        };
        let bytes = encode(&c);
        let mut dec = Decoder::new(&bytes);
        let (back, cohorts) = Demography::decode(&mut dec).unwrap();
        assert!(dec.at_end());
        assert_eq!(back, d);
        assert_eq!(cohorts, c);
        let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&cohorts.death_carry), bits(&c.death_carry));
        assert_eq!(bits(&cohorts.birth_carry), bits(&c.birth_carry));

        let refused = |c: Cohorts, what: &str| {
            let err = Demography::decode(&mut Decoder::new(&encode(&c))).unwrap_err();
            assert!(err.0.contains(what), "{}", err.0);
        };
        let mut short = c.clone();
        short.death_carry.pop();
        refused(short, "death carries");
        let mut long = c.clone();
        long.birth_carry.push(0.0);
        refused(long, "birth carries");
        let mut wide = c.clone();
        wide.birth_carry[1] = 0.75;
        refused(wide, "birth carry 0.75");
        let mut nan = c;
        nan.death_carry[3] = f64::NAN;
        refused(nan, "death carry NaN");
    }

    /// ADR 0916: equal counts with different carries are different states.
    #[test]
    fn cohorts_differing_only_in_a_carry_differ() {
        let c = filled(9, 2);
        let mut other = c.clone();
        assert_eq!(c, other);
        other.death_carry[5] = -0.0;
        assert_ne!(c, other, "compared by bit pattern");
        let mut other = c.clone();
        other.birth_carry[3] = 0.25;
        assert_ne!(c, other);
    }

    #[test]
    fn postponement_lowers_period_tfr_and_not_cohort_fertility() {
        // Bongaarts and Feeney 1998: mean age rising r years per year lowers period TFR by
        // 1 - r while the cohort's completed fertility keeps the quantum.
        let (tfr, mu0, r) = (2.0, 26.0, 0.1);
        let period = |t: f64| Fertility::asfr(tfr, mu0 + r * t, r).iter().sum::<f64>() * 5.0;
        let cohort = |born: f64| {
            (0..35)
                .map(|y| {
                    let t = born + 15.0 + f64::from(y);
                    let band = (y / 5) as usize;
                    Fertility::asfr(tfr, mu0 + r * t, r)[band]
                })
                .sum::<f64>()
        };
        let flat = Fertility::asfr(tfr, mu0, 0.0).iter().sum::<f64>() * 5.0;
        assert!((flat - tfr).abs() < 1e-12);
        assert!((period(30.0) - tfr * (1.0 - r)).abs() < 1e-12);
        let cf = cohort(0.0);
        assert!(
            (cf - tfr).abs() / tfr < 0.06,
            "cohort {cf} vs quantum {tfr}"
        );
        assert!(cf > period(30.0) + 0.1);
    }

    proptest! {
        #[test]
        fn demography_balances_and_is_deterministic(seed in any::<u64>(), years in 1u32..20) {
            let mut a = filled(seed, 2);
            let mut b = a.clone();
            let d = Demography {
                mortality: Some(brass(0.2)),
                fertility: Some(Fertility::uniform(2, 3.0, 29.0)),
                education: None,
            };
            let mut pop = a.total();
            for t in 0..years * 12 {
                let f = d.step(&mut a, t);
                d.step(&mut b, t);
                pop = pop + f.total_births() - f.total_deaths();
            }
            prop_assert_eq!(a.total(), pop);
            prop_assert_eq!(a, b);
        }
    }
}
