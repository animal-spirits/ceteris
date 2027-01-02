//! Cohort cells, ageing, Brass mortality and tempo fertility (P4 Branch A, `specs/pop/SPEC.md`). Counts are exact integers;
//! every flow is a pair of transfers, so population changes only by births, deaths and moves.
//! Deaths, births and exits are rounded as carried totals per country, (country, sex) and
//! (country, age group, sex), shared over their cells (RFC 0563, ADRs 0934 to 0938), a country's
//! deaths over age group and sex first, from carries started spread (RFC 0566, ADRs 0955, 0956).

use ceteris_core::apportion::largest_remainder;
use ceteris_core::invariant::overflow;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use rayon::prelude::*;

use crate::migration::{carries, is_share};
use crate::rounding::{Split, carried_share, carried_total, spread_start};

/// The kernel's age groups (ADR 0919): age 0, ages 1 to 4, the five-year bands 5-9 .. 95-99,
/// and 100 and over.
pub const N_AGE: usize = 22;
/// The open age group, 100 and over: absorbing, dying at `1 / e100` (ADRs 0723, 0917).
pub const OPEN: usize = N_AGE - 1;
/// The pack's age bands, five-year 0-4 .. 95-99 plus 100 and over (ADR 0722): band 0 is the
/// kernel's groups 0 and 1, band b > 0 its group b + 1 ([`band_of`]).
pub const N_BANDS: usize = 21;
pub const N_SEX: usize = 2;
/// None or in school, below secondary, secondary, tertiary.
pub const N_EDU: usize = 4;
/// Cells per province.
pub const CELLS: usize = N_AGE * N_SEX * N_EDU;
/// Cells per province of the pack's tables keyed by band (`econ_cohorts`, ADR 0717).
pub const PACK_CELLS: usize = N_BANDS * N_SEX * N_EDU;
/// Ticks (months) per year of the education step (system 223).
pub const AGEING_PERIOD: u32 = 12;
/// Cells of one age group: its sexes and levels, in [`cell`] order.
const GROUP: usize = N_SEX * N_EDU;

/// The pack band of kernel age group `a`: ages 0 and 1 to 4 are band 0-4.
pub const fn band_of(a: usize) -> usize {
    a.saturating_sub(1)
}

/// The first age, in years, of kernel age group `a`.
pub const fn age_of(a: usize) -> usize {
    match a {
        0 => 0,
        1 => 1,
        _ => 5 * (a - 1),
    }
}

/// Exit rates or rate factors by sex and age group of one country.
pub type ByGroup<const K: usize> = [[f64; K]; N_SEX];

/// Population by (province, age group, sex, education), province-major.
#[derive(Clone, Debug)]
pub struct Cohorts {
    n: Vec<u64>,
    /// Each cell's exact cumulative exits less its integer ones, in persons, one per cell in the
    /// layout of `n`, not clamped (ADRs 0936, 0938).
    age_carry: Vec<f64>,
    /// Each cell's exact cumulative deaths less its integer ones, in persons, one per cell in
    /// the layout of `n`, not clamped (ADRs 0934, 0938).
    death_carry: Vec<f64>,
    /// Each (province, sex)'s exact cumulative births less its integer ones, in persons,
    /// [`N_SEX`] per province, not clamped (ADRs 0935, 0938).
    birth_carry: Vec<f64>,
    /// Each (province, sex, level k from 1)'s exact cumulative entrants from group 10-14 into
    /// 15-19 at level k or above less its integer ones, in persons, then the same of those who
    /// make up a step on leaving each of [`PROGRESS_BANDS`] (ADR 1339), [`ENTRY`] per province,
    /// not clamped.
    entry_carry: Vec<f64>,
}

/// Entry carries of a province: by sex and level reached from 1, then the same by band left.
const ENTRY: usize = N_SEX * (N_EDU - 1) * (1 + PROGRESS_BANDS.end - PROGRESS_BANDS.start);

/// The chance that a pupil who leaves one of [`PROGRESS_BANDS`] at a level makes up the step to the
/// next (ADR 1339), by sex, band and level reached from 1.
type MadeUp = [[[f64; N_EDU - 1]; PROGRESSION_ROWS - 1]; N_SEX];

/// How a country's month of exits changes levels ([`Cohorts::die_and_age`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splits {
    /// The shares by level of those who enter 15-19 ([`Progression::entry`]).
    pub entry: [[f64; N_EDU]; N_SEX],
    made_up: MadeUp,
}

impl Splits {
    /// The entry split alone.
    pub fn entry(entry: [[f64; N_EDU]; N_SEX]) -> Self {
        Self {
            entry,
            made_up: MadeUp::default(),
        }
    }
}

/// The buffers of a month's carried totals, kept between the countries one core works through.
#[derive(Default)]
struct Scratch {
    group: Group,
    /// The country's (age group, sex) groups under its deaths, and the sums of their cells'
    /// carries (ADR 0955).
    ages: Group,
    /// The country's deaths and exits of the month, [`CELLS`] per province of the country.
    dead: Vec<u64>,
    moved: Vec<u64>,
    /// The month's entrants into 15-19 by sex and level, per province of the country.
    entered: Vec<[[u64; N_EDU]; N_SEX]>,
    /// Of its exits, those who make up a step, [`CELLS`] per province of the country.
    stepped: Vec<u64>,
}

/// One group of members under a carried total (`specs/pop/SPEC.md`, Equations, carried
/// totals): where each member's carry is, what it expects, its cap, and what it takes.
#[derive(Default)]
struct Group {
    at: Vec<usize>,
    expected: Vec<f64>,
    cap: Vec<u64>,
    carry: Vec<f64>,
    out: Vec<u64>,
    split: Split,
}

impl Group {
    fn clear(&mut self) {
        self.at.clear();
        self.expected.clear();
        self.cap.clear();
    }

    /// A member with its carry at `at` in the rows of a carry column end to end, expecting `expected` persons and
    /// giving at most `cap`, nothing where it expects nothing (ADR 0956).
    fn push(&mut self, at: usize, expected: f64, cap: u64) {
        self.at.push(at);
        self.expected.push(expected);
        self.cap.push(if expected == 0.0 { 0 } else { cap });
    }

    /// The members' share of `total`, or of their own carried total of the month where it is
    /// `None`, their carries read from and written back to the rows `column`; `self.out` then
    /// holds what each takes, in member order.
    fn take<const N: usize>(&mut self, column: &mut [&mut [f64; N]], total: Option<u64>) {
        self.carry.clear();
        self.carry
            .extend(self.at.iter().map(|&i| column[i / N][i % N]));
        self.out.clear();
        self.out.resize(self.at.len(), 0);
        let (expected, cap) = (&self.expected[..], Some(&self.cap[..]));
        let (carry, split, out) = (&mut self.carry, &mut self.split, &mut self.out);
        match total {
            Some(u) => carried_share(u, expected, cap, carry, split, out),
            None => {
                carried_total(expected, cap, carry, split, out);
            }
        }
        for (&i, &k) in self.at.iter().zip(&self.carry) {
            column[i / N][i % N] = k;
        }
    }
}

/// The country's `p`th province's cells of the (age group, sex) that starts at cell `first`, as
/// indices of a column with [`CELLS`] per province.
fn levels(p: usize, first: usize) -> core::ops::Range<usize> {
    p * CELLS + first..p * CELLS + first + N_EDU
}

/// What the provinces' cells of the (age group, sex) that starts at cell `first` take, [`N_EDU`]
/// per province in `by_level`, put in `column`, [`CELLS`] per province.
fn put_levels(column: &mut [u64], first: usize, by_level: &[u64]) {
    for (x, by_level) in column
        .as_chunks_mut::<CELLS>()
        .0
        .iter_mut()
        .zip(by_level.as_chunks::<N_EDU>().0)
    {
        x[first..first + N_EDU].copy_from_slice(by_level);
    }
}

/// Each country's provinces in ascending order, province p in country `country[p]`.
fn provinces_of(country: &[usize]) -> Vec<Vec<usize>> {
    let mut of = vec![Vec::new(); country.iter().max().map_or(0, |&c| c + 1)];
    for (p, &c) in country.iter().enumerate() {
        of[c].push(p);
    }
    of
}

/// A column with `N` values per province as each country's rows, in the order of [`provinces_of`],
/// so that the countries can be worked through at the same time.
fn rows_of<'a, T, const N: usize>(
    column: &'a mut [T],
    country: &[usize],
) -> Vec<Vec<&'a mut [T; N]>> {
    let mut of: Vec<Vec<_>> = Vec::new();
    of.resize_with(country.iter().max().map_or(0, |&c| c + 1), Vec::new);
    for (row, &c) in column.as_chunks_mut::<N>().0.iter_mut().zip(country) {
        of[c].push(row);
    }
    of
}

/// Equal by state, the carries by bit pattern.
impl PartialEq for Cohorts {
    fn eq(&self, other: &Self) -> bool {
        let bits = |a: &[f64], b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
        };
        self.n == other.n
            && bits(&self.age_carry, &other.age_carry)
            && bits(&self.death_carry, &other.death_carry)
            && bits(&self.birth_carry, &other.birth_carry)
            && bits(&self.entry_carry, &other.entry_carry)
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
            age_carry: vec![0.0; n_provinces * CELLS],
            death_carry: vec![0.0; n_provinces * CELLS],
            birth_carry: vec![0.0; n_provinces * N_SEX],
            entry_carry: vec![0.0; n_provinces * ENTRY],
        }
    }

    /// Cohorts with the counts `n`, [`CELLS`] per province in [`cell`] order, province-major,
    /// and every carry zero; a run starts the death and entry carries spread
    /// ([`Cohorts::spread_carries`]).
    pub fn from_counts(n: Vec<u64>) -> Self {
        assert!(
            !n.is_empty() && n.len().is_multiple_of(CELLS),
            "{} counts are not whole provinces of {CELLS} cells",
            n.len()
        );
        Self {
            age_carry: vec![0.0; n.len()],
            death_carry: vec![0.0; n.len()],
            birth_carry: vec![0.0; n.len() / CELLS * N_SEX],
            entry_carry: vec![0.0; n.len() / CELLS * ENTRY],
            n,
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

    /// The age, death, birth and entry carries.
    #[cfg(test)]
    pub(crate) fn carries(&self) -> [&[f64]; 4] {
        [
            &self.age_carry,
            &self.death_carry,
            &self.birth_carry,
            &self.entry_carry,
        ]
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
            .par_iter()
            .map(|n| n.iter().sum())
            .collect()
    }

    /// Whether `tick` (the cohort tick count, never a date: ADR 0241) is the education tick,
    /// month 0 of the cohort year (system 223).
    pub fn is_education_tick(tick: u32) -> bool {
        tick.is_multiple_of(AGEING_PERIOD)
    }

    /// The start of a run from the pack's five-year bands (ADR 0919): `bands`, [`PACK_CELLS`]
    /// per province in band order (band, sex, education), province-major; band b > 0 is kernel
    /// group b + 1. Province p is in country `country[p]`, whose age-0 start is `start[c]`. Per
    /// country and sex the age-0 target is its 2000 births times `L_0` times the sex's share of
    /// 105 to 100, rounded half away from zero and capped at the country's band-0 persons of the
    /// sex; it is apportioned over the country's provinces in proportion to their band-0 persons
    /// of the sex by largest remainder (ties to the lowest province index), and each province's
    /// share over its band-0 cells of the sex (all at education 0 in the pack) the same way,
    /// held to their counts. Ages 1 to 4 keep the rest. The death carries start spread
    /// ([`Cohorts::spread_carries`]), the others at zero.
    pub fn from_bands(bands: &[u64], country: &[usize], start: &[InfantStart]) -> Self {
        assert!(
            !bands.is_empty() && bands.len().is_multiple_of(PACK_CELLS),
            "{} counts are not whole provinces of {PACK_CELLS} cells",
            bands.len()
        );
        let np = bands.len() / PACK_CELLS;
        assert_eq!(country.len(), np, "one country per province");
        let mut n = vec![0; np * CELLS];
        for p in 0..np {
            for b in 0..N_BANDS {
                let group = if b == 0 { 1 } else { b + 1 };
                for k in 0..GROUP {
                    n[p * CELLS + group * GROUP + k] = bands[p * PACK_CELLS + b * GROUP + k];
                }
            }
        }
        let mut provinces = vec![Vec::new(); start.len()];
        for (p, &c) in country.iter().enumerate() {
            assert!(
                c < start.len(),
                "province {p} in country {c} of {}",
                start.len()
            );
            provinces[c].push(p);
        }
        let ratio: f64 = SEX_RATIO.iter().sum();
        for (c, ps) in provinces.iter().enumerate() {
            for (s, r) in SEX_RATIO.iter().enumerate() {
                let under_5 =
                    |p: usize| -> u64 { (0..N_EDU).map(|e| n[p * CELLS + cell(1, s, e)]).sum() };
                let weights: Vec<f64> = ps.iter().map(|&p| under_5(p) as f64).collect();
                let persons: u64 = ps.iter().map(|&p| under_5(p)).sum();
                if persons == 0 {
                    continue;
                }
                let target = start[c].births * start[c].big_l0[s] * r / ratio;
                let total = carried(target, persons);
                let mut share = vec![0u64; ps.len()];
                largest_remainder(total, &weights, &mut share);
                for (&p, &k) in ps.iter().zip(&share) {
                    let held: [u64; N_EDU] = core::array::from_fn(|e| n[p * CELLS + cell(1, s, e)]);
                    let k = k.min(held.iter().sum());
                    if k == 0 {
                        continue;
                    }
                    let by_level = apportion(k, &held.map(|x| x as f64));
                    for (e, &x) in by_level.iter().enumerate() {
                        let x = x.min(held[e]);
                        n[p * CELLS + cell(1, s, e)] -= x;
                        n[p * CELLS + cell(0, s, e)] += x;
                    }
                }
            }
        }
        let mut cohorts = Self::from_counts(n);
        cohorts.spread_carries(country);
        cohorts
    }

    /// Starts the death carries of a run spread over each (country, age group, sex)'s cells that
    /// hold someone, and the entry carries over each (country, sex, level)'s provinces with
    /// anyone below 15, province p in country `country[p]`, each sum zero (ADR 0956, RFC 0569,
    /// [`spread_start`]). From zero the units of a small total would go to its largest members
    /// for years (#1756, #1723); exits and births are frequent enough to start at zero.
    pub fn spread_carries(&mut self, country: &[usize]) {
        assert_eq!(
            country.len(),
            self.n_provinces(),
            "one country per province"
        );
        let mut at = Vec::new();
        for provinces in provinces_of(country) {
            for (g, first) in (0..CELLS).step_by(N_EDU).enumerate() {
                at.clear();
                at.extend(
                    provinces
                        .iter()
                        .flat_map(|&p| levels(p, first))
                        .filter(|&i| self.n[i] > 0),
                );
                spread_start(&at, g, &mut self.death_carry);
            }
            for k in 0..ENTRY {
                at.clear();
                at.extend(
                    provinces
                        .iter()
                        .filter(|&&p| self.in_bands(p, 0..ENTRY_BAND + 1) > 0)
                        .map(|&p| p * ENTRY + k),
                );
                spread_start(&at, k, &mut self.entry_carry);
            }
        }
    }

    /// One month's deaths and exits (system 220, ADRs 0917, 0918, 0934, 0936), both on the
    /// month-start counts N, each a carried total ([`carried_total`]) shared over its members in
    /// province-major cell order. With `brass`, each country's deaths are one total over its
    /// (age group, sex) groups, each group's then shared over its cells (ADR 0955): cell k of
    /// province p expects `N min(m / 12 + extra, 1)`, m its annual rate ([`Brass::annual_rate`]
    /// of its country `country[p]`), extra the additive monthly death probability of its
    /// (province, group), `extra[p * N_AGE + a]` (disease excess, B2), and gives at most N. With `ageing`, the exits of each (country, age group below the open one,
    /// sex) are one total over its (province, education) cells, each expecting `N x / 12`, x its
    /// country's exit rate, and giving at most N less its deaths; they enter the next group.
    /// With `splits`, one per country, group 10-14's movers at education 0 enter 15-19
    /// across the levels by their country's shares of its sex, carried ([`enter`], ADR 0731), and
    /// those of 15-19 to 30-34 make up a step at its chance, carried too ([`make_up`], ADR 1339);
    /// persons of 10-14 above education 0, whom no pack table or flow puts there, keep their
    /// level. Nobody moves more than one group. Returns the deaths per province, empty without
    /// `brass`. Halts, before it moves anyone, on a rate or an `extra` outside its domain
    /// (#1747): [`Brass::monthly_shares`], [`Ageing::out_of_domain`].
    pub fn die_and_age(
        &mut self,
        brass: Option<&Brass>,
        ageing: Option<&Ageing>,
        splits: Option<&[Splits]>,
        country: &[usize],
        extra: Option<&[f64]>,
    ) -> Vec<u64> {
        let np = self.n_provinces();
        assert_eq!(country.len(), np, "one country per province");
        let share = brass.map(|b| b.monthly_shares().unwrap_or_else(|why| panic!("{why}")));
        if let Some(why) = ageing.and_then(Ageing::out_of_domain) {
            panic!("{why}");
        }
        if let Some(x) = extra.and_then(|x| x.iter().find(|x| x.is_nan() || **x < 0.0)) {
            panic!("an added monthly death probability of {x} is negative or not a number");
        }
        let provinces = provinces_of(country);
        let died: Vec<Vec<u64>> = (
            &provinces,
            rows_of(&mut self.n, country),
            rows_of(&mut self.death_carry, country),
            rows_of(&mut self.age_carry, country),
            rows_of(&mut self.entry_carry, country),
        )
            .into_par_iter()
            .enumerate()
            .with_max_len(1)
            .map_init(
                Scratch::default,
                |scratch, (c, (provinces, n, death_carry, age_carry, entry_carry))| {
                    let of = CountryMonth {
                        provinces,
                        share: share.as_ref().map(|s| &s[c]),
                        exit: ageing.map(|g| &g.exit[c]),
                        splits: splits.map(|e| &e[c]),
                        extra,
                    };
                    of.pass(n, death_carry, age_carry, entry_carry, scratch)
                },
            )
            .collect();
        let mut deaths = vec![0; if share.is_some() { np } else { 0 }];
        for (&p, d) in provinces.iter().flatten().zip(died.iter().flatten()) {
            deaths[p] = *d;
        }
        deaths
    }

    /// One month of ageing alone, every province in country 0 of `ageing`: the kernel outside
    /// a world ([`Cohorts::die_and_age`] without deaths or the entry split).
    pub fn age(&mut self, ageing: &Ageing) {
        let country = vec![0; self.n_provinces()];
        self.die_and_age(None, Some(ageing), None, &country, None);
    }
}

/// A country's month of deaths and exits ([`Cohorts::die_and_age`]): its provinces and what its
/// cells die and leave at, each `None` with its mechanism off.
struct CountryMonth<'a> {
    provinces: &'a [usize],
    /// The monthly death share of every cell.
    share: Option<&'a [f64; CELLS]>,
    exit: Option<&'a ByGroup<OPEN>>,
    splits: Option<&'a Splits>,
    extra: Option<&'a [f64]>,
}

impl CountryMonth<'_> {
    /// Moves the country's persons, its rows of the counts and of the carries given province by
    /// province. Returns its deaths per province, empty with mortality off.
    fn pass(
        &self,
        mut n: Vec<&mut [u64; CELLS]>,
        mut death_carry: Vec<&mut [f64; CELLS]>,
        mut age_carry: Vec<&mut [f64; CELLS]>,
        mut entry_carry: Vec<&mut [f64; ENTRY]>,
        scratch: &mut Scratch,
    ) -> Vec<u64> {
        let Scratch {
            group,
            ages,
            dead,
            moved,
            entered,
            stepped,
        } = scratch;
        let mut deaths = Vec::new();
        let np = self.provinces.len();
        dead.clear();
        dead.resize(np * CELLS, 0);
        moved.clear();
        moved.resize(np * CELLS, 0);
        if let Some(share) = self.share {
            let expects = |i: usize| {
                let (j, k) = (i / CELLS, i % CELLS);
                let add = (self.extra).map_or(0.0, |x| x[self.provinces[j] * N_AGE + k / GROUP]);
                n[j][k] as f64 * (share[k] + add).min(1.0)
            };
            ages.clear();
            let mut ages_carry = [0.0; CELLS / N_EDU];
            for (g, first) in (0..CELLS).step_by(N_EDU).enumerate() {
                let (mut e, mut r, mut cap) = (0.0, 0.0, 0);
                for i in (0..np).flat_map(|j| levels(j, first)) {
                    let (x, held) = (expects(i), n[i / CELLS][i % CELLS]);
                    e += x;
                    r += death_carry[i / CELLS][i % CELLS];
                    cap += if x == 0.0 { 0 } else { held };
                }
                ages.push(g, e, cap);
                ages_carry[g] = r;
            }
            ages.take(&mut [&mut ages_carry], None);
            for (first, &u) in (0..CELLS).step_by(N_EDU).zip(&ages.out) {
                group.clear();
                for i in (0..np).flat_map(|j| levels(j, first)) {
                    group.push(i, expects(i), n[i / CELLS][i % CELLS]);
                }
                group.take(&mut death_carry, Some(u));
                put_levels(dead, first, &group.out);
            }
            deaths.extend(
                dead.as_chunks::<CELLS>()
                    .0
                    .iter()
                    .map(|d| d.iter().sum::<u64>()),
            );
        }
        if let Some(exit) = self.exit {
            for first in (0..OPEN * GROUP).step_by(N_EDU) {
                let (a, s) = (first / GROUP, first % GROUP / N_EDU);
                group.clear();
                for i in (0..np).flat_map(|j| levels(j, first)) {
                    let held = n[i / CELLS][i % CELLS];
                    group.push(i, held as f64 * exit[s][a] / 12.0, held - dead[i]);
                }
                group.take(&mut age_carry, None);
                put_levels(moved, first, &group.out);
            }
        }
        stepped.clear();
        stepped.resize(np * CELLS, 0);
        if let Some(splits) = self.splits {
            enter(&splits.entry, moved, &mut entry_carry, group, entered);
            make_up(&splits.made_up, moved, &mut entry_carry, group, stepped);
        }
        for (j, n) in n.iter_mut().enumerate() {
            let (dead, moved) = (&dead[j * CELLS..], &moved[j * CELLS..]);
            let stepped = &stepped[j * CELLS..];
            for k in 0..CELLS {
                n[k] -= dead[k] + moved[k];
            }
            for k in 0..OPEN * GROUP {
                if moved[k] == 0 {
                    continue;
                }
                let (a, s) = (k / GROUP, k % GROUP / N_EDU);
                match self.splits {
                    Some(_) if a == ENTRY_BAND && k.is_multiple_of(N_EDU) => {
                        for (e, x) in entered[j][s].iter().enumerate() {
                            n[cell(a + 1, s, e)] += x;
                        }
                    }
                    _ => {
                        n[k + GROUP] += moved[k] - stepped[k];
                        if stepped[k] > 0 {
                            n[k + GROUP + 1] += stepped[k];
                        }
                    }
                }
            }
        }
        deaths
    }
}

/// Splits a country's exits of group 10-14 at education 0, `moved` with [`CELLS`] per province,
/// over the levels they enter 15-19 at by its shares `entry`, into `entered` by province, sex and
/// level (ADR 0731). Per sex, those reaching level 1 or above are a carried total over the
/// provinces, each expecting its movers times the share of the levels from 1 and giving at most its
/// movers; of those, the ones reaching 2 or above, then 3, likewise, each giving at most the
/// province's that reached the level before (RFC 0569). At a level of share zero everyone goes on,
/// so nobody stays there.
fn enter(
    entry: &[[f64; N_EDU]; N_SEX],
    moved: &[u64],
    carry: &mut [&mut [f64; ENTRY]],
    group: &mut Group,
    entered: &mut Vec<[[u64; N_EDU]; N_SEX]>,
) {
    let movers = |j: usize, s: usize| moved[j * CELLS + cell(ENTRY_BAND, s, 0)];
    entered.clear();
    entered.extend((0..carry.len()).map(|j| core::array::from_fn(|s| [movers(j, s), 0, 0, 0])));
    for (s, share) in entry.iter().enumerate() {
        for k in 1..N_EDU {
            let reach: f64 = share[k..].iter().sum();
            group.clear();
            for (j, by_sex) in entered.iter().enumerate() {
                let at = j * ENTRY + s * (N_EDU - 1) + k - 1;
                group.push(at, movers(j, s) as f64 * reach, by_sex[s][k - 1]);
            }
            if share[k - 1] == 0.0 {
                group.out.clone_from(&group.cap);
            } else {
                group.take(carry, None);
            }
            for (by_sex, &on) in entered.iter_mut().zip(&group.out) {
                by_sex[s][k - 1] -= on;
                by_sex[s][k] = on;
            }
        }
    }
}

/// Of a country's exits of 15-19 to 30-34, `moved` with [`CELLS`] per province, those who make up
/// the step to the next level as they leave, into `stepped` at the cell they leave (ADR 1339). Per
/// band, sex and level they are a carried total over the provinces, each expecting its movers times
/// the chance and giving at most its movers, so nobody makes up two levels at once.
fn make_up(
    chance: &MadeUp,
    moved: &[u64],
    carry: &mut [&mut [f64; ENTRY]],
    group: &mut Group,
    stepped: &mut [u64],
) {
    for (s, bands) in chance.iter().enumerate() {
        for (b, by_level) in bands.iter().enumerate() {
            for (k, &chance) in by_level.iter().enumerate() {
                if chance == 0.0 {
                    continue;
                }
                let from = cell(PROGRESS_BANDS.start + b, s, k);
                let at = ((1 + b) * N_SEX + s) * (N_EDU - 1) + k;
                group.clear();
                for j in 0..carry.len() {
                    let movers = moved[j * CELLS + from];
                    group.push(j * ENTRY + at, movers as f64 * chance, movers);
                }
                group.take(carry, None);
                for (j, &up) in group.out.iter().enumerate() {
                    stepped[j * CELLS + from] = up;
                }
            }
        }
    }
}

/// The life table's exit rates (ADR 0918): `exit[c][s][a]`, a year, of age group `a` below the
/// open one, sex `s`, country `c` (in the world's country order), `l_{a+1} / L_a` of the
/// national 2000 table (groups 0 and 1 from WPP's rows of ages 0 and 1; `1 / n` for a group
/// without deaths), the `exit_{sex}_{a}` columns of `econ_mortality`. Every month a twelfth of
/// it leaves each cell on its month-start count, with the month's deaths
/// ([`Cohorts::die_and_age`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Ageing {
    /// Per country: the exit rate a year by sex and age group below the open one.
    pub exit: Vec<ByGroup<OPEN>>,
}

impl Ageing {
    /// The first exit rate that is not twelve times a monthly share in [0, 1], named (#1747):
    /// above it a group's expected exits exceed its persons every month and its carries grow
    /// without bound (ADR 0938).
    fn out_of_domain(&self) -> Option<String> {
        self.exit.iter().enumerate().find_map(|(c, by_sex)| {
            by_sex.iter().enumerate().find_map(|(s, rates)| {
                rates.iter().enumerate().find_map(|(a, &x)| {
                    (!is_share(x / 12.0)).then(|| {
                        format!(
                            "ageing: country {c} sex {s} group {a} leaves at {x} a year, not in \
                             [0, 12]"
                        )
                    })
                })
            })
        })
    }

    /// One country at `exit`.
    pub fn one(exit: ByGroup<OPEN>) -> Self {
        Self { exit: vec![exit] }
    }

    /// One country whose groups below the open one leave at `1 / n` a year, n their years:
    /// the exits of a life table without deaths (ADR 0918), for the kernel's tests and the toy.
    pub fn uniform() -> Self {
        Self::one([core::array::from_fn(|a| 1.0 / (age_of(a + 1) - age_of(a)) as f64); N_SEX])
    }
}

/// The start of age 0 of a country (ADR 0919): its 2000 births and `L_0`, the person-years of
/// age 0 of its WPP table at radix 1, by sex.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfantStart {
    /// The country's 2000 births, both sexes.
    pub births: f64,
    /// `L_0` by sex, male then female.
    pub big_l0: [f64; N_SEX],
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
/// (`specs/pop/SPEC.md`, Equations, carried totals). A NaN target halts (ADR 0214).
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

/// [`hamilton`] on slices. `order` is scratch of the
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

/// Age groups 0 .. 10-14, below 15, which die at the national Brass level, whatever their
/// education (ADRs 0718, 0896).
pub const CHILD_BANDS: core::ops::Range<usize> = 0..4;

/// Brass relational life tables per country: `logit(1 - l_x) = alpha + beta * logit(1 -
/// l_x^std)` (`specs/pop/SPEC.md`, Mortality), alpha country c's level by education from age 15
/// and its national level below (ADR 0895). `std_l[c][s][b]` is country c's standard, its
/// survivorship to the start of pack band `b` (`std_l[c][s][0] = 1`, every entry positive): its
/// own 2000 table to 15 and its reference table above (ADRs 0895, 0896). A cell's annual death
/// rate is the hazard of its Brass monthly risk times `factor[c][s][a]`, the national 2000
/// table's `m / h` of its age group (ADR 0917); the open group dies at `factor / e100[s]` a year
/// of the country, its factor 1 (ADR 0723). `std_l`, `country` and `factor` have one entry per
/// country, in the world's country order.
#[derive(Clone, Debug, PartialEq)]
pub struct Brass {
    pub std_l: Vec<[[f64; N_BANDS]; N_SEX]>,
    /// Per country, in the world's country order: slope, levels and e100.
    pub country: Vec<CountryMortality>,
    /// Per country: the rate factor `m / h` by sex and age group (ADR 0917), the
    /// `m_over_h_{sex}_{a}` columns of `econ_mortality`.
    pub factor: Vec<ByGroup<N_AGE>>,
}

impl Brass {
    /// Every province in one country of standard `std_l`, mortality `m` and rate factors
    /// `factor`: the kernel outside a world.
    pub fn one(
        std_l: [[f64; N_BANDS]; N_SEX],
        m: CountryMortality,
        factor: ByGroup<N_AGE>,
    ) -> Self {
        Self {
            std_l: vec![std_l],
            country: vec![m],
            factor: vec![factor],
        }
    }

    pub fn n_countries(&self) -> usize {
        self.country.len()
    }

    /// Survivorship to the start of pack band `b` of sex `s` in country `c` at Brass level
    /// `alpha` and slope `beta`.
    fn transformed(&self, c: usize, s: usize, alpha: f64, beta: f64, b: usize) -> f64 {
        let l = self.std_l[c][s][b];
        if b == 0 {
            return 1.0;
        }
        let y = alpha + beta * libm::log((1.0 - l) / l);
        1.0 / (1.0 + libm::exp(y))
    }

    /// The Brass probability of dying in one month for a person of country `c` in age group
    /// `a`: from the survival `l_{b+1} / l_b` of its pack band b spread over 60 months (ages 0
    /// and 1 to 4 both band 0-4's), at the national level in [`CHILD_BANDS`] and at education
    /// `e`'s from 15; in the open group `1 - exp(-1 / (12 e100))`.
    pub fn monthly_q(&self, c: usize, a: usize, s: usize, e: usize) -> f64 {
        let m = &self.country[c];
        if a == OPEN {
            return 1.0 - libm::exp(-1.0 / (12.0 * m.e100[s]));
        }
        let alpha = if CHILD_BANDS.contains(&a) {
            m.national
        } else {
            m.alpha[e]
        };
        let b = band_of(a);
        let ratio =
            self.transformed(c, s, alpha, m.beta, b + 1) / self.transformed(c, s, alpha, m.beta, b);
        1.0 - libm::pow(ratio.clamp(0.0, 1.0), 1.0 / 60.0)
    }

    /// The annual death rate of a cell (ADR 0917): the hazard `-12 ln(1 - q)` of its Brass
    /// monthly risk times its age group's rate factor; in the open group `factor / e100`.
    pub fn annual_rate(&self, c: usize, a: usize, s: usize, e: usize) -> f64 {
        let f = self.factor[c][s][a];
        if a == OPEN {
            return f / self.country[c].e100[s];
        }
        -12.0 * libm::log1p(-self.monthly_q(c, a, s, e)) * f
    }

    /// Every country's monthly death share of every cell, a twelfth of its annual rate, in
    /// [`cell`] order. Refused, named, on a rate factor that is negative or not finite or an
    /// annual rate that is negative or not a number (#1747): a cell expects `N min(m / 12 +
    /// extra, 1)` deaths, and `min` would read a NaN as everyone dying. A rate may be infinite
    /// (a Brass risk of 1), which kills the cell.
    fn monthly_shares(&self) -> Result<Vec<[f64; CELLS]>, String> {
        let of: Vec<Result<_, String>> = (0..self.n_countries())
            .into_par_iter()
            .map(|c| {
                let mut q = [0.0; CELLS];
                for a in 0..N_AGE {
                    for s in 0..N_SEX {
                        for e in 0..N_EDU {
                            let (f, m) = (self.factor[c][s][a], self.annual_rate(c, a, s, e));
                            if !f.is_finite() || f < 0.0 || m.is_nan() || m < 0.0 {
                                return Err(format!(
                                    "mortality: country {c} group {a} sex {s} level {e} dies at \
                                     {m} a year, rate factor {f}"
                                ));
                            }
                            q[cell(a, s, e)] = m / 12.0;
                        }
                    }
                }
                Ok(q)
            })
            .collect();
        // the first country's refusal, whichever core found it
        of.into_iter().collect()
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
pub const WORKING_BANDS: core::ops::Range<usize> = 4..14;

/// First and one-past-last age group of childbearing: 15-19 .. 45-49.
pub const FERT_BANDS: core::ops::Range<usize> = 4..11;
/// Standard deviation of age at childbearing, years (spread held fixed; only the mean shifts).
const TEMPO_SD: f64 = 5.5;
/// Male births per 100 female births (data constant).
const SEX_RATIO: [f64; N_SEX] = [105.0, 100.0];
/// The largest sum of the birth carries' absolute values a decode accepts, `2^53` persons
/// (#1743): births have no cap (ADR 0935), so a carry past the counts would be born whole. Women
/// bear at most a share in [0, 1] a month ([`Fertility::monthly_rates`]), so a month moves the sum
/// by at most twice the women plus one half a country and sex, and a run from zero carries on
/// fewer than 2^33 women does not reach the limit within 2^18 months.
const BIRTH_CARRY_LIMIT: f64 = 9_007_199_254_740_992.0;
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
                let y = age_of(a) as f64 + (j as f64 + 0.5) * 5.0 / SUBPOINTS as f64 - 15.0;
                w[i] += libm::exp((shape - 1.0) * libm::log(y) - y / scale);
            }
        }
        let total: f64 = w.iter().sum();
        w.map(|x| x / total)
    }

    /// Whether provinces `p` and `q` have the same fertility, value for value.
    fn same_rates(&self, p: usize, q: usize) -> bool {
        self.tfr[p] == self.tfr[q] && self.mu[p] == self.mu[q] && self.mu_rate[p] == self.mu_rate[q]
    }

    /// Births a woman a month in province `p`, by education and childbearing band. Refused,
    /// named, on a mean age or drift that is not finite or a share outside [0, 1] (#1747):
    /// above it births would exceed the women, and a birth total has no cap (ADR 0935).
    fn monthly_rates(
        &self,
        p: usize,
    ) -> Result<[[f64; FERT_BANDS.end - FERT_BANDS.start]; N_EDU], String> {
        let mut out = [[0.0; FERT_BANDS.end - FERT_BANDS.start]; N_EDU];
        for (e, rates) in out.iter_mut().enumerate() {
            let (tfr, mu, drift) = (self.tfr[p][e], self.mu[p][e], self.mu_rate[p][e]);
            *rates = Self::asfr(tfr, mu, drift).map(|x| x / 12.0);
            if !(mu.is_finite() && drift.is_finite() && rates.iter().all(|&x| is_share(x))) {
                return Err(format!(
                    "fertility: province {p} level {e} at TFR {tfr}, mean age {mu} and drift \
                     {drift} bears {rates:?} a woman a month, not in [0, 1]"
                ));
            }
        }
        Ok(out)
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
    /// world ([`Cohorts::die_with`]). Returns the deaths per province.
    pub fn die(&mut self, brass: &Brass) -> Vec<u64> {
        let country = vec![0; self.n_provinces()];
        self.die_with(brass, &country, None)
    }

    /// One month of mortality alone, province p at the Brass table of its country `country[p]`
    /// (`specs/pop/SPEC.md`, Mortality), plus the additive monthly death probability `extra`:
    /// [`Cohorts::die_and_age`] without ageing. Returns the deaths per province.
    pub fn die_with(
        &mut self,
        brass: &Brass,
        country: &[usize],
        extra: Option<&[f64]>,
    ) -> Vec<u64> {
        self.die_and_age(Some(brass), None, None, country, extra)
    }

    /// One month of births (ADR 0935): per province, mothers by education and band give the
    /// exact expectation B; each (country, sex)'s births are one carried total
    /// ([`carried_total`]) over the provinces of the country `country[p]`, province p expecting
    /// `B r_s`, r_s the sex's share of 105 to 100, with no cap. Newborns enter age 0, education
    /// 0. Returns the births per province. Halts, before anyone is born, on a rate outside its
    /// domain (#1747).
    pub fn bear(&mut self, fert: &Fertility, country: &[usize]) -> Vec<u64> {
        let np = self.n_provinces();
        assert_eq!(country.len(), np, "one country per province");
        let exact: Vec<f64> = self
            .n
            .as_chunks::<CELLS>()
            .0
            .par_iter()
            .enumerate()
            .map_init(
                || None,
                |last: &mut Option<(usize, _)>, (p, n)| {
                    // provinces of a country bear at the same rates, worked out once in a row
                    let rates = match last {
                        Some((q, rates)) if fert.same_rates(*q, p) => *rates,
                        _ => fert.monthly_rates(p).unwrap_or_else(|why| panic!("{why}")),
                    };
                    *last = Some((p, rates));
                    let mut b = 0.0;
                    for (e, rates) in rates.iter().enumerate() {
                        for (r, a) in rates.iter().zip(FERT_BANDS) {
                            b += r * n[cell(a, 1, e)] as f64;
                        }
                    }
                    b
                },
            )
            .collect();
        let mut births = vec![0; np];
        let ratio: f64 = SEX_RATIO.iter().sum();
        let mut group = Group::default();
        for (provinces, mut carry) in provinces_of(country)
            .into_iter()
            .zip(rows_of::<_, N_SEX>(&mut self.birth_carry, country))
        {
            for (s, r) in SEX_RATIO.iter().enumerate() {
                group.clear();
                for (j, &p) in provinces.iter().enumerate() {
                    group.push(j * N_SEX + s, exact[p] * r / ratio, u64::MAX);
                }
                group.take(&mut carry, None);
                for (&p, &b) in provinces.iter().zip(&group.out) {
                    self.n[p * CELLS + cell(0, s, 0)] += b;
                    births[p] += b;
                }
            }
        }
        births
    }
}

/// Age groups whose education can still progress: 15-19 .. 30-34 (`specs/pop/SPEC.md`, A3).
pub const PROGRESS_BANDS: core::ops::Range<usize> = 4..8;
/// Age group 10-14, whose exits enter 15-19 split across levels (ADR 0731).
pub const ENTRY_BAND: usize = 3;
/// The bands the response f acts on, 10-14 .. 30-34: whose persons count as students when
/// system 232 adds education spending per student (#1647).
pub const STUDENT_BANDS: core::ops::Range<usize> = ENTRY_BAND..PROGRESS_BANDS.end;
/// Rows of the progression table per sex: start group 10-14 (the entry split), then 15-19 ..
/// 30-34, as `econ_progression`'s start bands 2..6 (`band_of(ENTRY_BAND)` on).
pub const PROGRESSION_ROWS: usize = PROGRESS_BANDS.end - ENTRY_BAND;
/// What says in a snapshot that education is on. It was 1 while [`Drivers::spend_ref`] was spending
/// alone; such a snapshot is refused, since this build would compare spending over income with it.
const EDUCATION: u8 = 2;
/// P369, the part of all spending on schooling that families pay, which no budget cuts (UNESCO 2021).
const FAMILIES: f64 = 0.3;
/// Upper clamp of the response factor f.
const RESPONSE_MAX: f64 = 2.0;

/// One country's progression rows: by sex, start band 10-14 .. 30-34 and transition into
/// education 1, 2, 3, as `econ_progression`'s `rate_1..3`.
pub type ProgressionRates = [[[f64; N_EDU - 1]; PROGRESSION_ROWS]; N_SEX];

/// Education progression (A3, ADRs 0730, 0731, P164). `rate[c]` is `econ_progression`'s
/// `rate_1..3` of country c by sex and start band: for 10-14 the entry split `r_k`, for 15-19 ..
/// 30-34 the yearly rates `m_{b,k}` of moving `k - 1 -> k`, both fitted so the yearly step
/// reproduces the reconstruction's 1995 to 2000 change. The response of country c
/// `f_c = clamp((0.3 + 0.7 spend_c / spend_ref_c)^eps_spend * (income_c / income_ref_c)^eps_income, 0, 2)`
/// acts on the chance `1 - m` of staying behind, which goes to its power (ADR 1337), so nearly certain
/// steps hardly move and a cut counts as much as a rise; the ratios are [`Drivers`]'s.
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
    /// Per country, by how much a year the log odds of the steps into primary and secondary school rise
    /// ([`crate::schooling`]); empty without `section.school_trend` (RFC 0736).
    pub rise: Vec<[f64; crate::schooling::RISING]>,
}

impl Progression {
    /// The response f of country `c`.
    pub fn response(&self, c: usize) -> f64 {
        let paid = FAMILIES + (1.0 - FAMILIES) * self.drivers.spend_ratio(c);
        let f = libm::pow(paid, self.eps_spend)
            * libm::pow(self.drivers.income_ratio(c), self.eps_income);
        f.clamp(0.0, RESPONSE_MAX)
    }

    /// `1 - (1 - rate)^f` for every row of country `c`, at its f; the rates themselves at f = 1.
    pub fn shares(&self, c: usize) -> ProgressionRates {
        let f = self.response(c);
        let at = |rate: f64| match f {
            1.0 => rate,
            0.0 => 0.0,
            _ => -libm::expm1(f * libm::log1p(-rate)),
        };
        self.rate[c].map(|rows| rows.map(|r| r.map(at)))
    }

    /// Entrants' shares by education into 15-19 (ADR 0731), by sex, in country `c`: `1 - r1`,
    /// `r1 (1 - r2)`, `r1 r2 (1 - r3)`, `r1 r2 r3`, each `r_k` at f ([`Progression::shares`]).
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

    /// Country `c`'s splits, where people leave the age groups at the rates `exit` a year. The
    /// rates of 15-19 to 30-34 are fitted to [`STEPS`] yearly steps in a group, and a pupil who
    /// leaves at an even chance every month meets fewer or more. The steps met leave `q` of them
    /// at the level on average ([`left_behind`]), where five leave `(1 - m)^5`, so who leaves
    /// makes up the step at the chance `1 - (1 - m)^5 / q` (ADR 1339).
    pub fn splits(&self, c: usize, exit: Option<&ByGroup<OPEN>>) -> Splits {
        let mut out = Splits::entry(self.entry(c));
        let Some(exit) = exit else {
            return out;
        };
        for ((rows, exit), made_up) in self.shares(c).iter().zip(exit).zip(&mut out.made_up) {
            for ((row, a), made_up) in rows[1..].iter().zip(PROGRESS_BANDS).zip(made_up) {
                *made_up = row.map(|m| {
                    let after_all = (0..STEPS).fold(1.0, |left, _| left * (1.0 - m));
                    (1.0 - after_all / left_behind(m, exit[a] / 12.0)).max(0.0)
                });
            }
        }
        out
    }
}

/// The yearly steps in an age group of five years that the rates are fitted to (ADR 0730).
const STEPS: usize = 5;

/// The part of those who enter an age group that leaves it with no step taken, at the chance `m` a
/// step each January and `exit` of them leaving at the end of every month, January's included, where
/// as many enter in each month of the year.
fn left_behind(m: f64, exit: f64) -> f64 {
    if exit <= 0.0 || m <= 0.0 {
        return 1.0;
    }
    let (mut stay, mut met) = (1.0, 0.0);
    for _ in 0..12 {
        met += stay / 12.0;
        stay *= 1.0 - exit;
    }
    // of those there just before a January, who leave without the step before the next or after it
    let left = (1.0 - m) * (1.0 - stay) / (1.0 - stay * (1.0 - m));
    1.0 - met + met * left
}

/// What the response f reads (A3, #1647), per country. Every vector is empty, before system
/// 220 first adds a month, and every country is then at its reference (both ratios 1), or has
/// one entry per country. System 220 adds each month's household income of the country's pops
/// deflated by its consumer price level, and their persons; system 232, with fiscal on, adds
/// the month's education spending deflated the same way, and the persons in bands 10-14 ..
/// 30-34, the bands f acts on. On the education tick system 223 measures the year,
/// [`Drivers::measure`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drivers {
    /// Spending per student over income per person, against its reference, which f reads; 1
    /// until measured.
    pub spend_ratio: Vec<f64>,
    /// Income per person against its reference, which f reads; 1 until measured.
    pub income_ratio: Vec<f64>,
    /// Spending per student over income per person of the first year measured with a positive
    /// value; 0 until then.
    pub spend_ref: Vec<f64>,
    /// Income per person of the first year measured with a positive value; 0 until then.
    pub income_ref: Vec<f64>,
    /// Real household income since the last education tick (system 220).
    pub income: Vec<f64>,
    /// Person-months of the pops that income is paid to since the last education tick (system 220).
    pub persons: Vec<f64>,
    /// Real education spending, minor units, since the last education tick (system 232).
    pub spend: Vec<f64>,
    /// Student-months, persons in [`STUDENT_BANDS`], since the last education tick (system 232).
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

    /// The year's measure (system 223, before progression): per country, income per person,
    /// and spending per student over income per person (ADR 1337), over the months added since
    /// the last education tick. Each becomes its reference the first time it is positive (in a
    /// run from 2000, the first year's, the 2000 value) and is then divided by it; a country
    /// with no persons or no students this year keeps its ratio, as does one with no reference
    /// yet, and one whose people earn nothing keeps its spending ratio. The sums are cleared.
    pub fn measure(&mut self) {
        for c in 0..self.spend_ratio.len() {
            if self.income[c] > 0.0 && self.persons[c] > 0.0 {
                self.spend[c] /= self.income[c] / self.persons[c];
            } else {
                (self.spend[c], self.students[c]) = (0.0, 0.0);
            }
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
    /// One yearly education step (ADR 0730): in bands 15-19 .. 30-34 the share `1 - (1 - m)^f`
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
        let provinces = self.n.as_chunks_mut::<CELLS>().0.par_iter_mut();
        provinces.zip(country).for_each(|(n, &c)| {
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
        });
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

/// `econ_mortality`'s life-table columns (RFC 0556, ADRs 0917 to 0919), per country in pack
/// country order: the rate factors of [`Brass`], the exit rates of [`Ageing`] and the age-0
/// start of [`Cohorts::from_bands`].
#[derive(Clone, Debug, PartialEq)]
pub struct LifeTables {
    /// `m_over_h_{sex}_{a}`: the rate factor by sex and age group (ADR 0917).
    pub factor: Vec<ByGroup<N_AGE>>,
    /// `exit_{sex}_{a}`: the exit rate a year by sex and age group below the open one (ADR 0918).
    pub exit: Vec<ByGroup<OPEN>>,
    /// `births` and `big_l0_{sex}`: the age-0 start (ADR 0919).
    pub start: Vec<InfantStart>,
}

/// The pack's population tables (RFC 0483, ADRs 0716 to 0721) as a run reads them, which
/// `section.population` builds the section from (`specs/pop/SPEC.md`, Run switch). Country rows
/// are in pack country order; provinces are the run's (the economy's), not the pack's.
#[derive(Clone, Debug, PartialEq)]
pub struct PackTables {
    /// `econ_cohorts`: persons by run province, pack band, sex and education, [`PACK_CELLS`]
    /// per province, the layout of [`Cohorts::from_bands`].
    pub cohorts: Vec<u64>,
    /// Persons of `econ_cohorts` in pack provinces outside the economy, which a run does not
    /// carry, as it carries none of their econ pops.
    pub outside: u64,
    /// `econ_mortality_standard`: survivorship `l_x` per country by sex at `x = 0, 5, ..., 100`,
    /// the `std_l` of [`Brass`].
    pub std_l: Vec<[[f64; N_BANDS]; N_SEX]>,
    /// `econ_mortality`, per country.
    pub mortality: Vec<CountryMortality>,
    /// `econ_mortality`'s life-table columns; `None` for a pack built before RFC 0556 (the
    /// committed CI pack until it is cut again, #1695), on which `section.population` is
    /// refused by name.
    pub life: Option<LifeTables>,
    /// `econ_fertility`: TFR by country and education, births per woman.
    pub tfr: Vec<[f64; N_EDU]>,
    /// `econ_fertility`: mean age at childbearing by country and education, years.
    pub mu: Vec<[f64; N_EDU]>,
    /// `econ_progression`'s `rate_1..3` per country, the `rate` of [`Progression`]: by sex,
    /// start band 10-14 (the entry split) to 30-34 and transition into education 1, 2, 3.
    pub progression: Vec<ProgressionRates>,
    /// `econ_headship`'s `h` per country, pack band and sex, households per person; `None` for
    /// a pack without the table (the CI pack until #1604).
    pub headship: Option<Vec<[[f64; N_SEX]; N_BANDS]>>,
    /// By country, births per woman ten years before the origin and at it from `econ_fertility_trend` (RFC 0722); `None` for a
    /// country without figures and for a pack without the table.
    pub fertility_trend: Option<Vec<Option<[f64; 2]>>>,
}

/// Demography on the monthly clock: education progression (yearly, system 223), then deaths
/// and ageing on the month-start stock, then fertility (system 220, every month), in that
/// order. A `None` mechanism is off: without `ageing` nobody changes age group.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Demography {
    /// Every month, with the deaths (ADR 0918).
    pub ageing: Option<Ageing>,
    pub mortality: Option<Brass>,
    pub fertility: Option<Fertility>,
    /// Yearly on the education tick, before that month's ageing; its entry split acts on
    /// every month's exits from 10-14.
    pub education: Option<Progression>,
    /// Yearly on the education tick: moves the levels of `mortality` (RFC 0657).
    pub health: Option<crate::health::Health>,
    /// Births per woman a year by which each country's rate falls beyond [`crate::births::PACE`], less every year (RFC 0722).
    pub own_falls: Option<Vec<f64>>,
    /// The same for countries whose families are small already ([`crate::births::small_falls`]); `None` without
    /// `section.small_families` (RFC 0731).
    pub small_falls: Option<Vec<f64>>,
}

impl Demography {
    /// [`Demography::step_in`] with every province in country 0 and no added hazard: the
    /// kernel outside a world.
    pub fn step(&self, cohorts: &mut Cohorts, tick: u32) -> Flows {
        let country = vec![0; cohorts.n_provinces()];
        self.step_in(cohorts, tick, &country, None)
    }

    /// One tick, province p in country `country[p]`, with an additive monthly death
    /// probability per (province, age group), `extra[p * N_AGE + a]` (disease excess, B2):
    /// [`Demography::year_in`] on the education tick, then [`Demography::month_with`].
    pub fn step_in(
        &self,
        cohorts: &mut Cohorts,
        tick: u32,
        country: &[usize],
        extra: Option<&[f64]>,
    ) -> Flows {
        if Cohorts::is_education_tick(tick) {
            self.year_in(cohorts, country);
        }
        self.month_with(cohorts, country, extra)
    }

    /// [`Demography::year_in`] with every province in country 0: the kernel outside a world.
    pub fn year(&self, cohorts: &mut Cohorts) {
        self.year_in(cohorts, &vec![0; cohorts.n_provinces()]);
    }

    /// The yearly component, system 223 on the education tick (`Cadence::Annual { month: 0
    /// }`): education progression (ADR 0730), province p at the response of its country
    /// `country[p]`; nothing without education. It only moves persons between levels of a
    /// cell's group, so each province's total is unchanged.
    pub fn year_in(&self, cohorts: &mut Cohorts, country: &[usize]) {
        if let Some(p) = &self.education {
            cohorts.progress(p, country);
        }
    }

    /// The monthly components of system 220: deaths at province p's country `country[p]`'s
    /// Brass table and rate factors, with the additive death probability `extra`, and exits to
    /// the next age group, both on the month-start stock, at the splits of each country's
    /// response ([`Progression::splits`]; ADRs 0917, 0918, 0731, 1339); then fertility.
    pub fn month_with(
        &self,
        cohorts: &mut Cohorts,
        country: &[usize],
        extra: Option<&[f64]>,
    ) -> Flows {
        // the splits of every country a province is in, up to the last such country
        let countries = country.iter().max().map_or(0, |&c| c + 1);
        let splits: Option<Vec<Splits>> = self.education.as_ref().map(|p| {
            (0..countries)
                .map(|c| p.splits(c, self.ageing.as_ref().map(|a| &a.exit[c])))
                .collect()
        });
        let deaths = cohorts.die_and_age(
            self.mortality.as_ref(),
            self.ageing.as_ref(),
            splits.as_deref(),
            country,
            extra,
        );
        let births = self
            .fertility
            .as_ref()
            .map_or_else(Vec::new, |f| cohorts.bear(f, country));
        Flows { births, deaths }
    }
}

/// Snapshot encoding of the demography state: cohorts (counts, then the age, death, birth and
/// entry carries, ADR 0938, RFC 0569), then the mechanisms in field order, each behind a presence byte;
/// ageing's, mortality's and progression's rows are one per country, in country order. Absent
/// entirely when population is off.
impl Demography {
    pub fn encode(&self, cohorts: &Cohorts, e: &mut Encoder) {
        e.i64s(
            &cohorts
                .n
                .iter()
                .map(|&v| i64::try_from(v).expect("count"))
                .collect::<Vec<_>>(),
        );
        e.f64s(&cohorts.age_carry);
        e.f64s(&cohorts.death_carry);
        e.f64s(&cohorts.birth_carry);
        e.f64s(&cohorts.entry_carry);
        e.u8(u8::from(self.ageing.is_some()));
        if let Some(g) = &self.ageing {
            e.f64s(&g.exit.iter().flat_map(|t| t.concat()).collect::<Vec<_>>());
        }
        e.u8(u8::from(self.mortality.is_some()));
        if let Some(b) = &self.mortality {
            e.f64s(&b.std_l.iter().flat_map(|t| t.concat()).collect::<Vec<_>>());
            let rows = &b.country;
            e.f64s(&rows.iter().map(|m| m.beta).collect::<Vec<_>>());
            e.f64s(&rows.iter().map(|m| m.national).collect::<Vec<_>>());
            e.f64s(&rows.iter().flat_map(|m| m.alpha).collect::<Vec<_>>());
            e.f64s(&rows.iter().flat_map(|m| m.e100).collect::<Vec<_>>());
            e.f64s(&b.factor.iter().flat_map(|t| t.concat()).collect::<Vec<_>>());
        }
        e.u8(u8::from(self.fertility.is_some()));
        if let Some(f) = &self.fertility {
            for col in [&f.tfr, &f.mu, &f.mu_rate] {
                e.f64s(&col.concat());
            }
        }
        e.u8(EDUCATION * u8::from(self.education.is_some()));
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
        let has = [
            self.health.is_some(),
            self.own_falls.is_some(),
            self.small_falls.is_some(),
            self.education.as_ref().is_some_and(|p| !p.rise.is_empty()),
        ];
        e.u8((0..4).map(|i| u8::from(has[i]) << i).sum());
        if let Some(h) = &self.health {
            h.encode(e);
        }
        for x in [&self.own_falls, &self.small_falls].into_iter().flatten() {
            e.f64s(x);
        }
        if let Some(p) = self.education.as_ref().filter(|_| has[3]) {
            e.f64s(p.rise.as_flattened());
        }
    }

    pub fn decode(d: &mut Decoder) -> Result<(Self, Cohorts), DecodeError> {
        let n = d
            .i64s()?
            .into_iter()
            .map(|v| u64::try_from(v).map_err(|_| DecodeError("negative cohort count".into())))
            .collect::<Result<Vec<_>, _>>()?;
        if n.is_empty() || n.len() % CELLS != 0 {
            return Err(DecodeError("cohort cells do not fit the layout".into()));
        }
        let age_carry = carries(d, "age", n.len(), None)?;
        let death_carry = carries(d, "death", n.len(), None)?;
        let birth_carry = carries(d, "birth", n.len() / CELLS * N_SEX, None)?;
        let size: f64 = birth_carry.iter().map(|x| x.abs()).sum();
        if size > BIRTH_CARRY_LIMIT {
            return Err(DecodeError(format!(
                "birth carries sum to {size:e} in absolute value, beyond 2^53 persons"
            )));
        }
        let entry_carry = carries(d, "entry", n.len() / CELLS * ENTRY, None)?;
        let cohorts = Cohorts {
            n,
            age_carry,
            death_carry,
            birth_carry,
            entry_carry,
        };
        let np = cohorts.n_provinces();
        let mut demography = Demography::default();
        if take_flag(d)? {
            const ROW: usize = N_SEX * OPEN;
            let exit = d.f64s()?;
            if exit.is_empty() || !exit.len().is_multiple_of(ROW) {
                return Err(DecodeError(format!(
                    "ageing: {} exit rates are not whole countries of {ROW}",
                    exit.len()
                )));
            }
            demography.ageing = Some(Ageing {
                exit: (0..exit.len() / ROW)
                    .map(|c| {
                        std::array::from_fn(|s| {
                            std::array::from_fn(|a| exit[c * ROW + s * OPEN + a])
                        })
                    })
                    .collect(),
            });
        }
        if take_flag(d)? {
            let std_l = d.f64s()?;
            let beta = d.f64s()?;
            let nc = beta.len();
            if nc == 0 {
                return Err(DecodeError("mortality: no country rows".into()));
            }
            if std_l.len() != nc * N_SEX * N_BANDS {
                return Err(DecodeError(format!(
                    "mortality: {} standard values for {nc} countries",
                    std_l.len()
                )));
            }
            let national = take(d, nc)?;
            let alpha = take(d, nc * N_EDU)?;
            let e100 = take(d, nc * N_SEX)?;
            let factor = take(d, nc * N_SEX * N_AGE)?;
            demography.mortality = Some(Brass {
                std_l: (0..nc)
                    .map(|c| {
                        std::array::from_fn(|s| {
                            std::array::from_fn(|b| std_l[(c * N_SEX + s) * N_BANDS + b])
                        })
                    })
                    .collect(),
                factor: (0..nc)
                    .map(|c| {
                        std::array::from_fn(|s| {
                            std::array::from_fn(|a| factor[(c * N_SEX + s) * N_AGE + a])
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
        let education = d.u8()?;
        if education != 0 && education != EDUCATION {
            return Err(DecodeError(format!(
                "education of a build before ADR 1337, whose budgets are not over income: {education}"
            )));
        }
        if education == EDUCATION {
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
                rise: Vec::new(),
            });
        }
        // 2 more where births fall at each country's own pace (RFC 0722), 4 where small families do too (RFC 0731), and 8 where schooling rises
        // with time (RFC 0736)
        let health = d.u8()?;
        if health > 15 {
            return Err(DecodeError(format!("invalid presence byte {health}")));
        }
        let countries = demography.mortality.as_ref().map_or(0, Brass::n_countries);
        if health & 1 == 1 {
            demography.health = Some(crate::health::Health::decode(d, countries)?);
        }
        if health & 2 == 2 {
            demography.own_falls = Some(take(d, countries)?);
        }
        if health & 4 == 4 {
            demography.small_falls = Some(take(d, countries)?);
        }
        if health & 8 == 8 {
            let p = (demography.education.as_mut())
                .ok_or_else(|| DecodeError("schooling rises without education".into()))?;
            let rise = take(d, crate::schooling::RISING * p.rate.len())?;
            p.rise = rise.as_chunks().0.to_vec();
        }
        // #1747: a rate outside its domain would grow its flows' carries without bound
        match demography.out_of_domain() {
            Some(why) => Err(DecodeError(why)),
            None => Ok((demography, cohorts)),
        }
    }

    /// The first exit rate, death rate or birth rate outside its domain, named.
    fn out_of_domain(&self) -> Option<String> {
        let exits = self.ageing.as_ref().and_then(Ageing::out_of_domain);
        exits
            .or_else(|| self.mortality.as_ref()?.monthly_shares().err())
            .or_else(|| {
                let f = self.fertility.as_ref()?;
                (0..f.tfr.len()).find_map(|p| f.monthly_rates(p).err())
            })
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

/// A populated toy demography with every mechanism on, every one of `n_countries` countries
/// at the same exit, mortality and progression rows (exits at `1 / n` a year, rate factors 1),
/// for tests of the wiring and the tick-cost bench (`benches/pop.rs`); never a calibration
/// input.
pub fn toy(n_provinces: usize, n_countries: usize) -> (Demography, Cohorts) {
    let mut std_l = [[1.0; N_BANDS]; N_SEX];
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
        ageing: Some(Ageing {
            exit: vec![Ageing::uniform().exit[0]; n_countries],
        }),
        mortality: Some(Brass {
            std_l: vec![std_l; n_countries],
            factor: vec![[[1.0; N_AGE]; N_SEX]; n_countries],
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
            rise: Vec::new(),
        }),
        health: None,
        own_falls: None,
        small_falls: None,
    };
    (demography, cohorts)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_valid_count_rounded_up_at_the_u64_boundary_takes_its_cap() {
        assert_eq!(super::capped(2f64.powi(64), u64::MAX - 1), u64::MAX - 1);
        let cap = [1u64 << 63, (1u64 << 63) - 2048, 1024];
        assert_eq!(super::hamilton(&cap.map(|c| c as f64), &cap), cap);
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
            eps_spend: 0.0,
            eps_income: 1.0,
            drivers: Drivers::at(1.0, f),
            rise: Vec::new(),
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
            base.factor[0],
        );
        let mut g = CauseGroups::from_level([0.0; N_EDU]);
        g.communicable = alpha.map(|x| x * 0.5);
        g.non_communicable = alpha.map(|x| x * 0.25);
        g.injuries = alpha.map(|x| x * 0.25);
        let split = Brass::one(base.std_l[0], g.mortality(base.country[0]), base.factor[0]);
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
            Brass::one(base.std_l[0], g.mortality(base.country[0]), base.factor[0])
                .monthly_q(0, 10, 0, 0)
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
        let most = prog(1e9).shares(0)[0];
        assert!((most[1][2] - 0.19).abs() < 1e-12, "f is clamped at 2");
        assert!((most[0][0] - 0.96).abs() < 1e-12, "no chance passes 1");
        let sure = Progression {
            rate: vec![[[[1.0, 0.0, 0.5]; PROGRESSION_ROWS]; N_SEX]],
            ..prog(0.7)
        };
        assert_eq!(sure.shares(0)[0][0][..2], [1.0, 0.0]);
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
    /// stays 1 and no spending reference is set. Spending per student-month counts over income
    /// per person-month (ADR 1337): half as much again at the same income is a ratio of 1.5, and
    /// half as much again when everyone earns half as much again is 1.
    #[test]
    fn without_spending_added_the_spend_ratio_stays_one() {
        let mut d = Drivers::default();
        for _ in 0..3 {
            d.add_income(&[120.0], &[10.0]);
            d.measure();
        }
        assert_eq!((d.spend_ratio[0], d.spend_ref[0]), (1.0, 0.0));
        let mut year = |income: f64, spend: f64, students: f64| {
            d.add_income(&[income], &[10.0]);
            d.add_spending(&[spend], &[students]);
            d.measure();
            (d.spend_ref[0], d.spend_ratio[0])
        };
        assert_eq!(year(500.0, 300.0, 3.0), (2.0, 1.0));
        assert_eq!(year(500.0, 600.0, 4.0), (2.0, 1.5));
        assert_eq!(year(750.0, 600.0, 4.0), (2.0, 1.0));
        assert_eq!(
            year(0.0, 600.0, 4.0),
            (2.0, 1.0),
            "nobody earns: it keeps its ratio"
        );
    }

    /// ADR 1337: a snapshot whose reference is spending alone has 1 where this build writes 2, and is
    /// refused by name rather than read as spending over income.
    #[test]
    fn a_snapshot_with_spending_alone_is_refused() {
        let bytes = |education: Option<Progression>| {
            let d = Demography {
                education,
                ..Default::default()
            };
            let mut e = Encoder::default();
            d.encode(&Cohorts::new(1), &mut e);
            e.into_bytes()
        };
        let (mut with, without) = (bytes(Some(prog(1.0))), bytes(None));
        assert!(Demography::decode(&mut Decoder::new(&with)).is_ok());
        let at = with.iter().zip(&without).position(|(x, y)| x != y).unwrap();
        assert_eq!((with[at], without[at]), (EDUCATION, 0));
        with[at] = 1;
        let refused = Demography::decode(&mut Decoder::new(&with)).unwrap_err();
        assert!(refused.0.contains("ADR 1337"), "{refused:?}");
    }

    /// #1647: each province progresses at its own country's response.
    #[test]
    fn each_province_takes_its_countrys_response() {
        let mut d = Drivers::default();
        d.add_income(&[0.0, 0.0], &[0.0, 0.0]);
        d.income_ratio = vec![1.5, 0.0];
        let p = Progression {
            drivers: d,
            ..prog(1.0)
        };
        let first = PROGRESS_BANDS.start;
        let mut c = Cohorts::new(2);
        for q in 0..2 {
            c.set(q, first, 0, 0, 1000);
        }
        c.progress(&p, &[0, 1]);
        assert_eq!(c.get(0, first, 0, 1), 414, "1 - 0.7^1.5");
        assert_eq!(c.get(1, first, 0, 1), 0, "f = 0");
        // a month's exits from 10-14, a fifth of each cell, enter 15-19 at each country's split
        let mut a = Cohorts::new(2);
        let mut b = Cohorts::new(2);
        for q in 0..2 {
            a.set(q, ENTRY_BAND, 0, 0, 1000);
            b.set(q, ENTRY_BAND, 0, 0, 1000);
        }
        let ageing = Ageing {
            exit: vec![[[12.0 / 5.0; OPEN]; N_SEX]; 2],
        };
        let d = Demography {
            ageing: Some(ageing),
            education: Some(p),
            ..Default::default()
        };
        d.month_with(&mut a, &[1, 1], None);
        assert_eq!(a.get(0, first, 0, 0), 200, "f = 0: every entrant at none");
        d.month_with(&mut b, &[0, 0], None);
        assert!(b.get(0, first, 0, 0) < 200);
    }

    /// A progression whose rows are `rows` at f = 1, every group below the open one leaving
    /// at 2.4 a year, a fifth of each cell a month.
    fn flat(rows: [[f64; N_EDU - 1]; PROGRESSION_ROWS]) -> Demography {
        Demography {
            ageing: Some(Ageing::one([[12.0 / 5.0; OPEN]; N_SEX])),
            education: Some(Progression {
                rate: vec![[rows; N_SEX]],
                ..prog(1.0)
            }),
            ..Default::default()
        }
    }

    /// RFC 0488 Tests: with every rate 1, a person at none is at level 1 after the education
    /// tick, not higher, and stays there through the year's monthly ageing until the next.
    #[test]
    fn a_person_moves_one_level_a_year() {
        let d = flat([[0.0; N_EDU - 1], [1.0; 3], [1.0; 3], [1.0; 3], [1.0; 3]]);
        let mut c = Cohorts::new(1);
        for a in PROGRESS_BANDS {
            c.set(0, a, 1, 0, 1000);
        }
        c.progress(d.education.as_ref().unwrap(), &[0]);
        for a in PROGRESS_BANDS {
            assert_eq!(c.get(0, a, 1, 1), 1000, "group {a}");
        }
        // who leaves a group makes up one step more at most (ADR 1339), and nobody else moves up
        d.step(&mut c, 1);
        for a in PROGRESS_BANDS {
            assert_eq!((c.get(0, a, 1, 0), c.get(0, a, 1, 1)), (0, 800));
            assert_eq!((c.get(0, a + 1, 1, 2), c.get(0, a + 1, 1, 3)), (200, 0));
        }
    }

    /// ADR 0730: on the education tick progression runs before the month's ageing, so the
    /// fifth of 30-34 that ages on that month carries this year's progression, and the entrants
    /// to 15-19 are not progressed on entry.
    #[test]
    fn progression_runs_before_ageing() {
        let mut rows = [[0.0; N_EDU - 1]; PROGRESSION_ROWS];
        rows[1] = [1.0, 0.0, 0.0];
        rows[4] = [1.0, 0.0, 0.0];
        let d = flat(rows);
        let (top, first) = (PROGRESS_BANDS.end - 1, PROGRESS_BANDS.start);
        let mut c = Cohorts::new(1);
        c.set(0, ENTRY_BAND, 0, 0, 1000);
        c.set(0, top, 0, 0, 1000);
        d.step(&mut c, 0);
        assert_eq!(c.get(0, top + 1, 0, 1), 200);
        assert_eq!(c.get(0, top + 1, 0, 0), 0);
        assert_eq!(c.get(0, top, 0, 1), 800);
        assert_eq!(c.get(0, first, 0, 0), 200, "entrants wait a year in 15-19");
        assert_eq!(c.get(0, first, 0, 1), 0);
    }

    /// ADR 0731: group 10-14's exits at none enter 15-19 at levels 0..3 with shares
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
        // a month off the education tick: the split acts on every month's exits
        d.step(&mut c, 1);
        for s in 0..N_SEX {
            let entered: [u64; N_EDU] = core::array::from_fn(|e| c.get(0, ENTRY_BAND + 1, s, e));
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

    /// ADR 1339: a group is left at an even rate every month, and still a pupil gets the five yearly
    /// steps in it that the rates are fitted to. The rates are about Germany's, where two in seven
    /// of those who go on to secondary school from 15 to 19 do so in any year.
    #[test]
    fn nobody_leaves_the_ages_of_schooling_short_of_a_step() {
        let mut rows = [[0.0; N_EDU - 1]; PROGRESSION_ROWS];
        rows[0] = [0.98, 0.2, 0.0];
        rows[1] = [0.01, 0.7, 0.006];
        rows[2] = [0.0, 0.01, 0.08];
        rows[3] = [0.0, 0.0, 0.03];
        let d = flat(rows);
        let mut c = Cohorts::new(2);
        for t in 0..12 * 80 {
            for s in 0..N_SEX {
                c.set(0, ENTRY_BAND, s, 0, 1_000_000);
            }
            d.step(&mut c, t);
        }
        // the builder's step (`ceteris_pack::econ::progression`) on someone who enters at 15
        let mut want = d.education.as_ref().unwrap().entry(0)[0];
        for row in &rows[1..] {
            for _ in 0..STEPS {
                for k in (0..N_EDU - 1).rev() {
                    let on = want[k] * row[k];
                    want[k] -= on;
                    want[k + 1] += on;
                }
            }
        }
        let after = PROGRESS_BANDS.end;
        let all: u64 = (0..N_EDU).map(|e| c.get(0, after, 0, e)).sum();
        let got: [f64; N_EDU] = core::array::from_fn(|e| c.get(0, after, 0, e) as f64 / all as f64);
        let from = |x: &[f64; N_EDU], k: usize| x[k..].iter().sum::<f64>();
        assert!(
            (from(&got, 1) - from(&want, 1)).abs() < 1e-3,
            "{got:?} {want:?}"
        );
        assert!(
            (from(&got, 2) - from(&want, 2)).abs() < 1e-3,
            "{got:?} {want:?}"
        );
        assert!((got[3] - want[3]).abs() < 1e-2, "{got:?} {want:?}");
    }

    /// RFC 0488 Tests: f = 0 freezes attainment; a year is then ageing alone, every entrant
    /// to 15-19 at none.
    #[test]
    fn f_zero_freezes_attainment() {
        let ageing = Ageing::uniform();
        let d = Demography {
            ageing: Some(ageing.clone()),
            education: Some(prog(0.0)),
            ..Default::default()
        };
        let mut a = filled(13, 2);
        let mut b = a.clone();
        for t in 0..12 {
            d.step(&mut a, t);
            b.age(&ageing);
        }
        assert_eq!(a, b);
    }

    /// The kernel's integer step follows the builder's real-valued step
    /// (`ceteris_pack::econ::progression::step`, on which ADRs 0730 and 0731 fit the rates):
    /// progression from the top level down on the education tick, then that month's exits, a
    /// fifth of each group at 2.4 a year, the 10-14 exits split on entry. On large cells every
    /// count is within rounding of it, with those who make up a step as they leave (ADR 1339).
    #[test]
    fn the_integer_step_follows_the_real_valued_step() {
        let p = prog(1.0);
        let d = Demography {
            ageing: Some(Ageing::one([[12.0 / 5.0; OPEN]; N_SEX])),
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
        d.step(&mut c, 0);
        let shares = p.shares(0);
        let Splits { entry, made_up } = p.splits(0, Some(&d.ageing.as_ref().unwrap().exit[0]));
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
        for a in (0..OPEN).rev() {
            for s in 0..N_SEX {
                for e in 0..N_EDU {
                    let out = x[cell(a, s, e)] / 5.0;
                    x[cell(a, s, e)] -= out;
                    if a == ENTRY_BAND && e == 0 {
                        for (k, share) in entry[s].iter().enumerate() {
                            x[cell(a + 1, s, k)] += out * share;
                        }
                    } else if PROGRESS_BANDS.contains(&a) && e < N_EDU - 1 {
                        let up = out * made_up[s][a - PROGRESS_BANDS.start][e];
                        x[cell(a + 1, s, e)] += out - up;
                        x[cell(a + 1, s, e + 1)] += up;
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
        let ageing = Ageing::uniform();
        let off = Demography {
            ageing: Some(ageing.clone()),
            ..Default::default()
        };
        for t in 0..36 {
            assert_eq!(off.step(&mut a, t), Flows::default());
            b.age(&ageing);
        }
        assert_eq!(a, b);
    }

    #[test]
    fn demography_progresses_education_on_education_ticks_only() {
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
        // Ageing is a pure transfer: per province, sex and education the total over groups is
        // unchanged, and no cell goes negative (u64 would panic in debug).
        let mut c = filled(7, 3);
        let before = c.clone();
        for _ in 0..120 {
            c.age(&Ageing::uniform());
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
    /// measured from the counts around its own kernel: education moves persons one level up on
    /// the education tick; deaths only remove (the same as mortality alone, both on the
    /// month-start stock); exits move persons one group up their chain, at most each cell's
    /// count less its deaths; 10-14's exits at none enter 15-19 spread over the levels; births
    /// only enter age 0 at education 0; and migration only changes province. Kernels run in
    /// [`Demography::step_in`]'s order, then the migration step, over three years of a
    /// two-country run with every mechanism on, 22 age groups.
    #[test]
    fn every_flow_is_conserved_by_cohort_cell() {
        use crate::migration::{ChoiceSet, Migration};
        const P: usize = 3;
        let (d, mut c) = toy(P, 1);
        let cost = [0.0, 0.5, 2.0, 0.5, 0.0, 2.0, 2.0, 2.0, 0.0];
        let mut m = Migration::new(ChoiceSet::dense(&cost, P), 2, 0.95, 0.7, 0.05);
        let (wage, country) = ([1.0, 1.5, 3.0], [0, 0, 1]);
        let at = |p: usize, a: usize, s: usize, e: usize| p * CELLS + cell(a, s, e);
        let (brass, ageing) = (d.mortality.as_ref().unwrap(), d.ageing.as_ref().unwrap());
        let splits = [d
            .education
            .as_ref()
            .unwrap()
            .splits(0, Some(&ageing.exit[0]))];
        let (mut moved, mut aged) = (0, 0);
        for t in 0..36 {
            let mut reference = c.clone();
            let flows = d.step(&mut reference, t);

            let n0 = c.counts().to_vec();
            if Cohorts::is_education_tick(t) {
                c.progress(d.education.as_ref().unwrap(), &[0; P]);
            }
            let n1 = c.counts().to_vec();
            for p in 0..P {
                for a in 0..N_AGE {
                    for s in 0..N_SEX {
                        let levels: Vec<_> = (0..N_EDU).map(|e| at(p, a, s, e)).collect();
                        chain_moves(&n0, &n1, &levels);
                        if !PROGRESS_BANDS.contains(&a) {
                            assert!(levels.iter().all(|&i| n1[i] == n0[i]), "group {a}");
                        }
                    }
                }
            }

            // deaths alone take what the month's deaths and exits take in deaths
            let mut dead = c.clone();
            let deaths = dead.die(brass);
            let n2 = dead.counts().to_vec();
            assert!(n2.iter().zip(&n1).all(|(after, before)| after <= before));
            for (p, &died) in deaths.iter().enumerate() {
                let range = p * CELLS..(p + 1) * CELLS;
                assert_eq!(
                    n1[range.clone()].iter().sum::<u64>() - n2[range].iter().sum::<u64>(),
                    died
                );
            }
            // the exits are a step up each (sex, level) chain of groups from what deaths left
            let mut plain = c.clone();
            let plain_deaths = plain.die_and_age(Some(brass), Some(ageing), None, &[0; P], None);
            assert_eq!(plain_deaths, deaths);
            c.die_and_age(Some(brass), Some(ageing), Some(&splits), &[0; P], None);
            let (flat, n3) = (plain.counts().to_vec(), c.counts().to_vec());
            for p in 0..P {
                for s in 0..N_SEX {
                    for e in 0..N_EDU {
                        let groups: Vec<_> = (0..N_AGE).map(|a| at(p, a, s, e)).collect();
                        chain_moves(&n2, &flat, &groups);
                    }
                    // but for 10-14's movers at none, who enter 15-19 spread over the levels, and
                    // those who make up a step as they enter the groups after it
                    for a in ENTRY_BAND + 1..=PROGRESS_BANDS.end {
                        let from = |n: &[u64], k: usize| {
                            (k..N_EDU).map(|e| n[at(p, a, s, e)]).sum::<u64>()
                        };
                        assert_eq!(from(&n3, 0), from(&flat, 0), "group {a}");
                        assert!((1..N_EDU).all(|k| from(&n3, k) >= from(&flat, k)));
                    }
                }
            }
            for (i, (&got, &want)) in n3.iter().zip(&flat).enumerate() {
                if !(ENTRY_BAND + 1..=PROGRESS_BANDS.end).contains(&(i % CELLS / GROUP)) {
                    assert_eq!(got, want, "cell {i}");
                }
            }
            aged += usize::from(flat != n2);

            let births = c.bear(d.fertility.as_ref().unwrap(), &[0; P]);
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
        assert_eq!(aged, 36, "ageing every month");
        assert!(moved > 30, "migration moved persons on {moved} of 36 ticks");
    }

    /// ADRs 0918 and 0936, the invariant `Ageing monthly`: each month a cell's exits are at most
    /// its count less its deaths, even where the exit rate asks for more, and nobody moves more
    /// than one group (persons in one group reach only the next). A group whose expected exits
    /// exceed that keeps the rest in its carries, here its deaths.
    #[test]
    fn ageing_moves_at_most_one_group_a_month() {
        let mut c = Cohorts::new(1);
        for e in 0..N_EDU {
            c.set(0, 6, 1, e, 1000);
        }
        let ageing = Ageing::uniform();
        c.age(&ageing);
        // a sixtieth of 4000 is 66.7: 67 in all, 16.7 a cell
        assert_eq!((0..N_EDU).map(|e| c.get(0, 7, 1, e)).sum::<u64>(), 67);
        for a in 0..N_AGE {
            for e in 0..N_EDU {
                let n = c.get(0, a, 1, e);
                match a {
                    6 => assert_eq!(n, 1000 - c.get(0, 7, 1, e)),
                    7 => assert!((16..=17).contains(&n), "level {e}: {n}"),
                    _ => assert_eq!(n, 0, "group {a}"),
                }
            }
        }
        // everyone expected to leave: deaths first, exits the rest
        let brass = Brass::one(std_l(), row(0.5), [[1.0; N_AGE]; N_SEX]);
        let greedy = Ageing::one([[12.0; OPEN]; N_SEX]);
        let mut c = Cohorts::new(1);
        for a in 0..N_AGE {
            c.set(0, a, 0, 2, 50);
        }
        let start = c.clone();
        let deaths = c.clone().die(&brass)[0];
        assert!(deaths > 0);
        let mut alone = c.clone();
        alone.die(&brass);
        c.die_and_age(Some(&brass), Some(&greedy), None, &[0], None);
        for a in 0..N_AGE {
            let left = alone.get(0, a, 0, 2);
            let inflow = if a == 0 { 0 } else { alone.get(0, a - 1, 0, 2) };
            let stays = if a == OPEN { left } else { 0 };
            assert_eq!(c.get(0, a, 0, 2), stays + inflow, "group {a}");
            assert!(left <= start.get(0, a, 0, 2));
        }
        for a in 0..OPEN {
            let died = start.get(0, a, 0, 2) - alone.get(0, a, 0, 2);
            assert_eq!(c.age_carry[cell(a, 0, 2)], died as f64, "group {a}");
        }
        assert_eq!(c.total(), start.total() - deaths);
    }

    /// ADR 0918: the age carry takes the rounding bias out of small cells: 3 persons expecting
    /// 0.05 exits a month leave at their expectation, the cumulative exits within one half of
    /// it every month, where rounding each month moved nobody.
    #[test]
    fn the_age_carry_removes_the_rounding_bias() {
        let ageing = Ageing::one([[0.2; OPEN]; N_SEX]);
        let mut c = Cohorts::new(1);
        c.set(0, 2, 0, 0, 3);
        let mut expected = 0.0;
        for month in 0..60 {
            expected += c.get(0, 2, 0, 0) as f64 * 0.2 / 12.0;
            c.age(&ageing);
            let left = (3 - c.get(0, 2, 0, 0)) as f64;
            assert!(
                (left - expected).abs() <= 0.5 + 1e-12,
                "month {month}: {left} exits against {expected}"
            );
        }
        assert!(c.get(0, 2, 0, 0) < 3, "some aged on");
    }

    proptest! {
        #[test]
        fn ageing_conserves_and_is_deterministic(seed in any::<u64>(), years in 1u32..40) {
            let mut a = filled(seed, 2);
            let mut b = a.clone();
            let total = a.total();
            let ageing = Ageing::uniform();
            for _ in 0..years * 12 {
                a.age(&ageing);
                b.age(&ageing);
            }
            prop_assert_eq!(a.total(), total);
            prop_assert_eq!(a, b);
        }
    }

    /// Gompertz-like survivorship, enough to exercise the transform.
    fn std_l() -> [[f64; N_BANDS]; N_SEX] {
        let mut l = [[1.0; N_BANDS]; N_SEX];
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
        Brass::one(std_l(), row(alpha), [[1.0; N_AGE]; N_SEX])
    }

    /// Ages 0 and 1 to 4 both take band 0-4's Brass risk; each group's annual rate is the
    /// hazard of its risk times its rate factor (ADR 0917).
    #[test]
    fn brass_identity_reproduces_the_standard() {
        let b = brass(0.0);
        for a in 0..OPEN {
            let k = band_of(a);
            let want = 1.0 - libm::pow(b.std_l[0][0][k + 1] / b.std_l[0][0][k], 1.0 / 60.0);
            assert!((b.monthly_q(0, a, 0, 0) - want).abs() < 1e-12, "group {a}");
        }
        assert_eq!(b.monthly_q(0, 0, 1, 0), b.monthly_q(0, 1, 1, 0));
        let mut f = b.clone();
        f.factor[0][1][9] = 1.5;
        let h = -12.0 * libm::log1p(-b.monthly_q(0, 9, 1, 2));
        assert_eq!(f.annual_rate(0, 9, 1, 2), h * 1.5);
        assert_eq!(b.annual_rate(0, 9, 1, 2), h);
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
            [[1.0; N_AGE]; N_SEX],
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
            factor: vec![[[1.0; N_AGE]; N_SEX]; 2],
        };
        let one = filled(3, 1);
        let low = one.clone().die(&brass(-0.5))[0];
        let high = one.clone().die(&brass(0.8))[0];
        assert!(high > low);
        let c = Cohorts::from_counts(one.n.repeat(2));
        assert_eq!(c.clone().die_with(&b, &[0, 1], None), [low, high]);
        assert_eq!(c.clone().die_with(&b, &[1, 0], None), [high, low]);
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
        for (k, f) in b.factor.iter_mut().enumerate() {
            f[0][1] = 1.1 + 0.1 * k as f64;
        }
        for (k, x) in d.ageing.as_mut().unwrap().exit.iter_mut().enumerate() {
            x[1][0] = 0.9 + 0.01 * k as f64;
        }
        d.education.as_mut().unwrap().rate[2] = [[[0.05; N_EDU - 1]; PROGRESSION_ROWS]; N_SEX];
        d.own_falls = Some(vec![0.05, -0.02, 0.0]);
        d.small_falls = Some(vec![0.0, 0.0, 0.01]);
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
        let first = PROGRESS_BANDS.start;
        let mut c = Cohorts::new(2);
        for q in 0..2 {
            c.set(q, first, 0, 0, 1000);
        }
        c.progress(&p, &[0, 1]);
        assert_eq!(c.get(0, first, 0, 1), 300, "country 0's rate 0.3");
        assert_eq!(c.get(1, first, 0, 1), 0, "country 1's rate 0");
        assert_eq!(p.entry(1), [[1.0, 0.0, 0.0, 0.0]; N_SEX]);
        assert_ne!(p.entry(0), p.entry(1));
    }

    /// The open group dies at 1 / e100 a year whatever alpha (ADRs 0723, 0917): its annual
    /// rate is its factor, 1, over e100, and its Brass monthly risk compounds over a year to
    /// 1 - exp(-1 / e100).
    #[test]
    fn the_open_band_dies_at_one_over_e100() {
        let open = OPEN;
        for alpha in [-0.5, 0.0, 0.5] {
            let b = brass(alpha);
            for s in 0..N_SEX {
                assert_eq!(b.annual_rate(0, open, s, 2), 1.0 / b.country[0].e100[s]);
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
        let ageing = Ageing::uniform();
        let d = Demography {
            ageing: Some(ageing.clone()),
            ..Default::default()
        };
        for t in 0..120 {
            assert_eq!(d.step(&mut off, t), Flows::default());
            ageing_only.age(&ageing);
        }
        assert_eq!(off, ageing_only);
    }

    #[test]
    fn deaths_and_births_balance_the_population_change() {
        let mut c = filled(5, 4);
        let mut fert = Fertility::uniform(4, 2.1, 28.0);
        fert.mu_rate[1] = [0.05; N_EDU];
        let d = Demography {
            ageing: Some(Ageing::uniform()),
            mortality: Some(brass(0.0)),
            fertility: Some(fert),
            education: None,
            health: None,
            own_falls: None,
            small_falls: None,
        };
        let mut pop = c.total();
        for t in 0..240 {
            let f = d.step(&mut c, t);
            pop = pop + f.total_births() - f.total_deaths();
            assert_eq!(c.total(), pop);
        }
        assert!(c.total() != filled(5, 4).total());
    }

    /// ADR 0934: a country of one cell expecting 0.3 deaths a month records 3 or
    /// 4 deaths in a year, its cumulative deaths within one half of their expectation every
    /// month. The rounding per band without a carry recorded none.
    #[test]
    fn a_cell_expecting_under_half_a_death_a_month_records_its_expectation() {
        let b = brass(0.0);
        let (a, s, e) = (1, 0, 2);
        let rate = 0.3 / 1000.0;
        let q = b.annual_rate(0, a, s, e) / 12.0;
        assert!(
            q < rate,
            "the standard's monthly share {q} is below the target"
        );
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

    /// ADR 0935: a country of one province expecting 0.4 births a month has 4 or 5 in a year, each sex within
    /// one of its 105 to 100 share; one expecting a birth a month has about as many girls as
    /// boys, where the largest remainder split gave every birth to a boy. Without the carry the
    /// first province had none.
    #[test]
    fn a_small_province_has_its_expected_births_of_each_sex() {
        let (band, mu) = (6, 28.0);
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
                born += c.bear(&fert, &[0])[0];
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

    /// Deaths at the added monthly risk alone: every rate factor zero.
    fn no_deaths() -> Brass {
        Brass::one(std_l(), row(0.0), [[0.0; N_AGE]; N_SEX])
    }

    /// ADR 0934 for a country of one cell: where the cap binds the carry stays within one half,
    /// and a cell its deaths empty and arrivals refill keeps its carry, so its cumulative deaths
    /// stay within one half of their expectation across the refills. Resetting the carry of the
    /// empty cell broke the bound: one person at risk 0.375 refilled after each death died 3
    /// times in 6 months against 2.25 expected.
    #[test]
    fn a_refilled_cell_keeps_the_half_person_bound() {
        let b = no_deaths();
        let (a, s, e) = (1, 1, 0);
        let at = |risk: f64| {
            let mut x = vec![0.0; N_AGE];
            x[a] = risk;
            x
        };
        let i = cell(a, s, e);

        // the cap binds: 1 + 0.5 rounds to 2, held to the one person there
        let mut c = Cohorts::new(1);
        c.set(0, a, s, e, 1);
        c.death_carry[i] = 0.5;
        assert_eq!(c.die_with(&b, &[0], Some(&at(1.0))), [1]);
        assert_eq!((c.get(0, a, s, e), c.death_carry[i]), (0, 0.5));

        // nothing expected takes nobody and keeps the carry
        assert_eq!(c.die_with(&b, &[0], Some(&at(1.0))), [0]);
        assert_eq!(c.death_carry[i], 0.5);

        let risk = at(0.375);
        let mut c = Cohorts::new(1);
        let (mut died, mut expected, mut refills) = (0u64, 0.0, 0);
        for month in 0..24 {
            if c.get(0, a, s, e) == 0 {
                c.set(0, a, s, e, 1);
                refills += 1;
            }
            expected += c.get(0, a, s, e) as f64 * risk[a];
            died += c.die_with(&b, &[0], Some(&risk))[0];
            assert!(
                (died as f64 - expected).abs() <= 0.5 + 1e-12,
                "month {month}: {died} deaths against {expected}"
            );
            assert!((-0.5..=0.5).contains(&c.death_carry[i]));
        }
        assert!(refills > 5, "{refills} refills");
    }

    /// RFC 0563 D6 criterion 4 for deaths (ADR 0934): two countries of 1,056 cells of one
    /// person, their provinces interleaved, each cell expecting 0.001 deaths a month in one and
    /// 0.002 in the other, record their cumulative expectation within one half every month for
    /// 120 months, where a carry of each cell's own from zero would take nobody in the first
    /// (0.12 a cell over the run).
    #[test]
    fn a_country_of_small_cells_records_its_expected_deaths() {
        let mut b = no_deaths();
        b.std_l = vec![b.std_l[0]; 2];
        b.country = vec![b.country[0]; 2];
        b.factor = vec![b.factor[0]; 2];
        let country: Vec<usize> = (0..12).map(|p| p % 2).collect();
        let risk = |p: usize| 0.001 * (1 + country[p]) as f64;
        let extra: Vec<f64> = (0..12 * N_AGE).map(|i| risk(i / N_AGE)).collect();
        let mut c = Cohorts::from_counts(vec![1; 12 * CELLS]);
        let (mut died, mut expected) = ([0u64; 2], [0.0f64; 2]);
        for month in 0..120 {
            for (p, n) in c.province_totals().into_iter().enumerate() {
                expected[country[p]] += n as f64 * risk(p);
            }
            for (p, d) in c
                .die_with(&b, &country, Some(&extra))
                .into_iter()
                .enumerate()
            {
                died[country[p]] += d;
            }
            for k in 0..2 {
                let gap = died[k] as f64 - expected[k];
                assert!(gap.abs() <= 0.5 + 1e-9, "country {k} month {month}: {gap}");
                let carry: f64 = (0..12)
                    .filter(|&p| country[p] == k)
                    .flat_map(|p| &c.death_carry[p * CELLS..(p + 1) * CELLS])
                    .sum();
                assert!((carry + gap).abs() < 1e-9, "the country's carry is the sum");
            }
        }
        assert!(died[0] > 100 && died[1] > 200, "{died:?}");
        println!("deaths over 120 months {died:?} against {expected:.3?}");
    }

    /// RFC 0566 D3 criterion 5 (ADRs 0955, 0956): in the countries of the test above, started
    /// spread, every (age group, sex)'s cumulative deaths stay within one and a half persons of
    /// their expectation every month for 120 months, and the country's within one half.
    #[test]
    fn each_age_group_dies_at_its_expectation() {
        let mut b = no_deaths();
        b.std_l = vec![b.std_l[0]; 2];
        b.country = vec![b.country[0]; 2];
        b.factor = vec![b.factor[0]; 2];
        let country: Vec<usize> = (0..12).map(|p| p % 2).collect();
        let risk = |p: usize| 0.001 * (1 + country[p]) as f64;
        let extra: Vec<f64> = (0..12 * N_AGE).map(|i| risk(i / N_AGE)).collect();
        let mut c = Cohorts::from_counts(vec![1; 12 * CELLS]);
        c.spread_carries(&country);
        let mut gap = [[0.0f64; CELLS / N_EDU]; 2];
        let mut largest = 0.0f64;
        for month in 0..120 {
            let before = c.n.clone();
            c.die_with(&b, &country, Some(&extra));
            for (i, (&n, &left)) in before.iter().zip(&c.n).enumerate() {
                let p = i / CELLS;
                gap[country[p]][i % CELLS / N_EDU] += (n - left) as f64 - n as f64 * risk(p);
            }
            for (k, by_group) in gap.iter().enumerate() {
                let total: f64 = by_group.iter().sum();
                assert!(
                    total.abs() <= 0.5 + 1e-9,
                    "country {k} month {month}: {total}"
                );
                for (g, x) in by_group.iter().enumerate() {
                    largest = largest.max(x.abs());
                    assert!(x.abs() <= 1.5, "country {k} group {g} month {month}: {x}");
                }
            }
        }
        println!("largest gap of an age group and sex {largest:.3}");
    }

    /// RFC 0569: the entry carries start as the midpoints over the provinces with anyone below 15.
    #[test]
    fn a_run_starts_its_entry_carries_spread_with_a_zero_sum() {
        const P: usize = 6;
        let mut c = Cohorts::new(P);
        for p in 0..P - 1 {
            c.set(p, p % 4, 0, 0, 10);
        }
        c.set(P - 1, ENTRY_BAND + 1, 0, 0, 10);
        c.spread_carries(&[0; P]);
        for k in 0..ENTRY {
            let mut start: Vec<f64> = (0..P).map(|p| c.entry_carry[p * ENTRY + k]).collect();
            assert_eq!(start.pop(), Some(0.0), "nobody there to enter");
            start.sort_by(f64::total_cmp);
            assert_eq!(
                start,
                [-0.4, -0.2, 0.0, 0.2, 0.4].map(|x: f64| (x + 0.5) - 0.5)
            );
        }
    }

    /// RFC 0569 (#1723): 40 provinces of 3 to 400 movers' stock, refilled every month, entering
    /// at shares down to one in a thousand. After every month of ten years each province's
    /// entrants at each level are within two persons of their expectation, the country's reaching
    /// a level or above within one half, and nobody enters at a level of share zero. The largest
    /// remainder split of each month, which carried nothing, gave the rarest level to nobody.
    #[test]
    fn entrants_reach_their_levels_in_small_provinces() {
        const P: usize = 40;
        let shares = [[0.001, 0.609, 0.35, 0.04], [0.3, 0.0, 0.7, 0.0]];
        let stock = |p: usize| 3 + (397 * p / (P - 1)) as u64;
        let country = [0; P];
        let mut c = Cohorts::new(P);
        for p in 0..P {
            for s in 0..N_SEX {
                c.set(p, ENTRY_BAND, s, 0, stock(p));
            }
        }
        c.spread_carries(&country);
        let mut gap = vec![0.0f64; P * GROUP];
        let mut largest = 0.0f64;
        for month in 0..120 {
            c.die_and_age(
                None,
                Some(&Ageing::uniform()),
                Some(&[Splits::entry(shares)]),
                &country,
                None,
            );
            for p in 0..P {
                for (s, share) in shares.iter().enumerate() {
                    let moved = stock(p) - c.get(p, ENTRY_BAND, s, 0);
                    let entered: [u64; N_EDU] =
                        core::array::from_fn(|e| c.get(p, ENTRY_BAND + 1, s, e));
                    assert_eq!(entered.iter().sum::<u64>(), moved);
                    for e in 0..N_EDU {
                        if share[e] == 0.0 {
                            assert_eq!(entered[e], 0, "month {month} province {p} level {e}");
                        }
                        let g = &mut gap[p * GROUP + s * N_EDU + e];
                        *g += entered[e] as f64 - moved as f64 * share[e];
                        largest = largest.max(g.abs());
                        c.set(p, ENTRY_BAND + 1, s, e, 0);
                    }
                    c.set(p, ENTRY_BAND, s, 0, stock(p));
                }
            }
            for s in 0..N_SEX {
                for k in 1..N_EDU {
                    let reached: f64 = (0..P)
                        .flat_map(|p| &gap[p * GROUP + s * N_EDU + k..(p * N_SEX + s + 1) * N_EDU])
                        .sum();
                    assert!(
                        reached.abs() <= 0.5 + 1e-9,
                        "month {month} sex {s} level {k}: {reached}"
                    );
                }
            }
        }
        println!("largest gap of a province, sex and level {largest:.3}");
        assert!(largest <= 2.0, "{largest}");
    }

    /// ADR 0956: a run's death carries are the midpoints of [-0.5, 0.5] over the cells of each
    /// (country, age group, sex) that hold someone, so they sum to zero; an empty cell's and every
    /// age and birth carry start at zero.
    #[test]
    fn a_run_starts_its_death_carries_spread_with_a_zero_sum() {
        const P: usize = 7;
        let country = [0, 1, 0, 0, 1, 0, 0];
        let mut c = Cohorts::from_counts(
            (0..P * CELLS)
                .map(|i| ((i / CELLS + i % CELLS) % 5) as u64)
                .collect(),
        );
        c.spread_carries(&country);
        for k in 0..2 {
            for first in (0..CELLS).step_by(N_EDU) {
                let (mut held, empty): (Vec<usize>, Vec<usize>) = (0..P)
                    .filter(|&p| country[p] == k)
                    .flat_map(|p| levels(p, first))
                    .partition(|&i| c.n[i] > 0);
                assert!(empty.iter().all(|&i| c.death_carry[i] == 0.0));
                let sum: f64 = held.iter().map(|&i| c.death_carry[i]).sum();
                let m = held.len() as f64;
                assert!(sum.abs() <= 1e-12 * m, "country {k} cell {first}: {sum}");
                held.sort_by(|&a, &b| c.death_carry[a].total_cmp(&c.death_carry[b]));
                for (r, &i) in held.iter().enumerate() {
                    assert_eq!(c.death_carry[i], (r as f64 + 0.5) / m - 0.5);
                }
            }
        }
        assert!(c.age_carry.iter().chain(&c.birth_carry).all(|&k| k == 0.0));
    }

    /// ADR 0956: a member expecting nothing takes nothing and keeps its carry. A province without
    /// a woman of childbearing age bears nobody, though a birth total has no cap and its carry of
    /// 0.49 is the largest.
    #[test]
    fn a_province_without_mothers_bears_nobody() {
        let mut c = Cohorts::new(3);
        for p in 0..2 {
            c.set(p, 6, 1, 0, 1000);
        }
        c.birth_carry[2 * N_SEX..].fill(0.49);
        for _ in 0..24 {
            let births = c.bear(&Fertility::uniform(3, 2.0, 28.0), &[0; 3]);
            assert!(births[0] > 0 && births[2] == 0, "{births:?}");
        }
        assert_eq!(c.birth_carry[2 * N_SEX..], [0.49; N_SEX]);
    }

    /// RFC 0563 D6 criterion 4 for births (ADR 0935): a country of 1,000 provinces, each
    /// expecting 0.001 births a month of each sex on average, has each sex's cumulative
    /// expectation within one half every month for 120 months. The largest gap of a province's
    /// carry to its share of the sex's is reported: the targets below zero sum to less than -1
    /// in most months, where only ADR 0964 bounds it.
    #[test]
    fn a_country_of_small_provinces_has_its_expected_births_of_each_sex() {
        const P: usize = 1000;
        let band = 6;
        let mut c = Cohorts::new(P);
        for p in 0..P {
            c.set(p, band, 1, 0, 1 + p as u64 % 3);
        }
        let women = c.total() as f64;
        let per_tfr = Fertility::asfr(1.0, 28.0, 0.0)[band - FERT_BANDS.start] / 12.0;
        let monthly = 0.002 * P as f64;
        let fert = Fertility::uniform(P, monthly / women / per_tfr, 28.0);
        let ratio: f64 = SEX_RATIO.iter().sum();
        let (mut born, mut largest) = ([0u64; N_SEX], 0.0f64);
        for month in 1..=120 {
            c.bear(&fert, &[0; P]);
            for (s, r) in SEX_RATIO.iter().enumerate() {
                born[s] = (0..P).map(|p| c.get(p, 0, s, 0)).sum();
                let want = monthly * r / ratio * f64::from(month);
                let gap = born[s] as f64 - want;
                assert!(gap.abs() <= 0.5 + 1e-9, "sex {s} month {month}: {gap}");
                let carry = |p: usize| c.birth_carry[p * N_SEX + s];
                let total: f64 = (0..P).map(carry).sum();
                assert!((total + gap).abs() < 1e-9, "the sex's carry is the sum");
                for p in 0..P {
                    let w = c.get(p, band, 1, 0) as f64 / women;
                    largest = largest.max((carry(p) - total * w).abs());
                }
            }
        }
        println!("births {born:?} over 120 months, a member within {largest:.4}");
        assert_eq!(born.iter().sum::<u64>(), 240);
    }

    /// RFC 0563 D6 criterion 4 for exits (ADR 0936): every (country, age group, sex) of 1,000
    /// cells of one person, each expecting 0.001 exits a month, has its cumulative exits within
    /// one half of their expectation every month for 120 months, as its expected exits never
    /// exceed its persons.
    #[test]
    fn each_age_group_exits_at_its_expectation() {
        const P: usize = 250;
        let ageing = Ageing::one([[0.012; OPEN]; N_SEX]);
        let mut c = Cohorts::from_counts(vec![1; P * CELLS]);
        let held = |c: &Cohorts, a: usize, s: usize| -> u64 {
            (0..P)
                .flat_map(|p| (0..N_EDU).map(move |e| (p, e)))
                .map(|(p, e)| c.get(p, a, s, e))
                .sum()
        };
        let (mut left, mut expected) = ([[0u64; OPEN]; N_SEX], [[0.0f64; OPEN]; N_SEX]);
        for month in 0..120 {
            let before: [[u64; N_AGE]; N_SEX] =
                core::array::from_fn(|s| core::array::from_fn(|a| held(&c, a, s)));
            c.age(&ageing);
            for s in 0..N_SEX {
                let mut entered = 0;
                for a in 0..OPEN {
                    let x = before[s][a] + entered - held(&c, a, s);
                    left[s][a] += x;
                    expected[s][a] += before[s][a] as f64 * 0.001;
                    entered = x;
                    let gap = left[s][a] as f64 - expected[s][a];
                    assert!(
                        gap.abs() <= 0.5 + 1e-9,
                        "group {a} sex {s} month {month}: {gap}"
                    );
                }
            }
        }
        assert!(left.iter().flatten().all(|&x| x > 100), "{left:?}");
    }

    /// RFC 0563 D3's and D5's cases, where the month's deaths leave fewer persons than the
    /// exits expected and the group's carry is not held to one half: 100 persons expecting 5
    /// exits with 99 deaths take 1 and keep 4; an age-0 group of 120 expecting 10 with 120
    /// deaths keeps 10, and with one newborn and no deaths the next month takes 1 and keeps
    /// 9 + 1/12. Two provinces of 100 expecting 10 exits each with 100 and 0 deaths take 0 and
    /// 20 and keep 10 and -10, the group's carry 0.
    #[test]
    fn deaths_that_empty_a_group_leave_its_exits_in_the_carry() {
        let b = no_deaths();
        let run = |c: &mut Cohorts, a: usize, exit: f64, risk: &[f64]| {
            let mut rates = [[0.0; OPEN]; N_SEX];
            rates[0][a] = exit;
            let mut extra = vec![0.0; risk.len() * N_AGE];
            for (p, &r) in risk.iter().enumerate() {
                extra[p * N_AGE + a] = r;
            }
            let country = vec![0; risk.len()];
            let ageing = Ageing::one(rates);
            c.die_and_age(Some(&b), Some(&ageing), None, &country, Some(&extra))
        };
        let mut c = Cohorts::new(1);
        c.set(0, 5, 0, 0, 100);
        assert_eq!(run(&mut c, 5, 0.6, &[0.99]), [99]);
        assert_eq!((c.get(0, 5, 0, 0), c.get(0, 6, 0, 0)), (0, 1));
        assert_eq!(c.age_carry[cell(5, 0, 0)], 4.0);

        let mut c = Cohorts::new(1);
        c.set(0, 0, 0, 0, 120);
        assert_eq!(run(&mut c, 0, 1.0, &[1.0]), [120]);
        assert_eq!(c.age_carry[cell(0, 0, 0)], 10.0);
        c.set(0, 0, 0, 0, 1);
        assert_eq!(run(&mut c, 0, 1.0, &[0.0]), [0]);
        assert_eq!(c.get(0, 1, 0, 0), 1);
        assert!((c.age_carry[cell(0, 0, 0)] - (9.0 + 1.0 / 12.0)).abs() < 1e-12);

        let mut c = Cohorts::new(2);
        c.set(0, 5, 0, 0, 100);
        c.set(1, 5, 0, 0, 100);
        assert_eq!(run(&mut c, 5, 1.2, &[1.0, 0.0]), [100, 0]);
        assert_eq!((c.get(0, 6, 0, 0), c.get(1, 6, 0, 0)), (0, 20));
        let k = cell(5, 0, 0);
        assert_eq!((c.age_carry[k], c.age_carry[CELLS + k]), (10.0, -10.0));
    }

    /// ADR 0938: the age, death and birth carries round-trip through the snapshot bit for bit,
    /// beyond one half too, and a restore refuses a column of the wrong length, a carry that is
    /// not finite, a column beyond the split's arithmetic (#1745) and birth carries beyond 2^53
    /// persons, which no cap would hold (#1743).
    #[test]
    fn the_carries_survive_a_snapshot() {
        let (d, mut c) = toy(2, 1);
        for t in 0..5 {
            d.step(&mut c, t);
        }
        assert!(c.carries().iter().all(|v| v.iter().any(|&k| k != 0.0)));
        c.age_carry[7] = -0.625;
        c.birth_carry[1] = 0.75;
        c.death_carry[2] = 1e300;
        c.entry_carry[4] = -1e300;
        let encode = |c: &Cohorts| {
            let mut e = Encoder::default();
            d.encode(c, &mut e);
            e.into_bytes()
        };
        let bytes = encode(&c);
        let mut dec = Decoder::new(&bytes);
        let (back, mut cohorts) = Demography::decode(&mut dec).unwrap();
        assert!(dec.at_end());
        assert_eq!(back, d);
        assert_eq!(cohorts, c);
        // the largest death carry takes everyone it can and halts nothing, and neither does an
        // entry carry of any size, held to the movers
        let before = cohorts.total();
        let flows = d.step(&mut cohorts, 5);
        assert_eq!(flows.total_deaths(), before);

        let refused = |c: Cohorts, what: &str| {
            let err = Demography::decode(&mut Decoder::new(&encode(&c))).unwrap_err();
            assert!(err.0.contains(what), "{}", err.0);
        };
        let mut short = c.clone();
        short.death_carry.pop();
        refused(short, "death carries");
        let mut short = c.clone();
        short.age_carry.pop();
        refused(short, "age carries");
        let mut long = c.clone();
        long.birth_carry.push(0.0);
        refused(long, "birth carries");
        let mut long = c.clone();
        long.entry_carry.push(0.0);
        refused(long, "entry carries");
        let mut inf = c.clone();
        inf.entry_carry[1] = f64::INFINITY;
        refused(inf, "entry carry inf");
        let mut nan = c.clone();
        nan.death_carry[3] = f64::NAN;
        refused(nan, "death carry NaN");
        let mut wide = c.clone();
        (wide.age_carry[0], wide.age_carry[1]) = (f64::MAX / 6.0, -f64::MAX / 6.0);
        refused(wide, "age carries sum to");
        let mut wide = c;
        wide.birth_carry[1] = 1e16;
        refused(wide, "birth carries sum to 1e16");
    }

    /// #1743, as #1747 for migration: a month halts before it moves anyone, and a decode
    /// refuses, naming it, on an exit rate or a birth rate that is not a monthly share in [0, 1],
    /// a rate factor that is negative or not finite, a mortality level that is not a number and
    /// a tempo that is not finite. An added risk that is negative or NaN halts the month.
    #[test]
    fn a_rate_outside_its_domain_is_refused() {
        type Spoil = fn(&mut Demography, f64);
        let ageing: Spoil = |d, x| d.ageing.as_mut().unwrap().exit[1][0][3] = x;
        let factor: Spoil = |d, x| d.mortality.as_mut().unwrap().factor[1][1][4] = x;
        let level: Spoil = |d, x| d.mortality.as_mut().unwrap().country[1].alpha[2] = x;
        let tfr: Spoil = |d, x| d.fertility.as_mut().unwrap().tfr[1][2] = x;
        let mu: Spoil = |d, x| d.fertility.as_mut().unwrap().mu[1][2] = x;
        let drift: Spoil = |d, x| d.fertility.as_mut().unwrap().mu_rate[1][2] = x;
        let (nan, inf) = (f64::NAN, f64::INFINITY);
        let cases: [(&str, Spoil, &[f64]); 6] = [
            (
                "ageing: country 1",
                ageing,
                &[-1e-9, 12.001, 1e307, nan, inf],
            ),
            ("mortality: country 1", factor, &[-1e-9, nan, inf]),
            ("mortality: country 1", level, &[nan]),
            ("fertility: province 1", tfr, &[-1e-9, 1e3, nan, inf]),
            ("fertility: province 1", mu, &[nan, inf]),
            ("fertility: province 1", drift, &[nan, inf, -1e3]),
        ];
        let (d, c) = toy(2, 2);
        let encoded = |d: &Demography| {
            let mut e = Encoder::default();
            d.encode(&c, &mut e);
            e.into_bytes()
        };
        assert!(Demography::decode(&mut Decoder::new(&encoded(&d))).is_ok());
        let message = |e: Box<dyn std::any::Any + Send>| *e.downcast::<String>().unwrap();
        for (what, spoil, values) in cases {
            for &x in values {
                let mut bad = d.clone();
                spoil(&mut bad, x);
                let why = Demography::decode(&mut Decoder::new(&encoded(&bad)))
                    .expect_err(&format!("{what} {x} decoded"));
                assert!(why.0.starts_with(what), "{x}: {}", why.0);
                let mut c = c.clone();
                let halted = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
                    bad.month_with(&mut c, &[0, 1], None)
                }));
                let why = message(halted.expect_err(&format!("{what} {x} stepped")));
                assert!(why.starts_with(what), "{x}: {why}");
            }
        }
        for x in [-1e-9, nan] {
            let mut extra = vec![0.0; 2 * N_AGE];
            extra[5] = x;
            let mut c = c.clone();
            let halted = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
                d.month_with(&mut c, &[0, 1], Some(&extra))
            }));
            let why = message(halted.expect_err("a bad added risk stepped"));
            assert!(why.contains("added monthly death probability"), "{why}");
        }
    }

    /// Equal counts with different carries are different states.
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
        let mut other = c.clone();
        other.age_carry[11] = 0.125;
        assert_ne!(c, other);
        let mut other = c.clone();
        other.entry_carry[7] = 0.125;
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
                ageing: Some(Ageing::uniform()),
                mortality: Some(brass(0.2)),
                fertility: Some(Fertility::uniform(2, 3.0, 29.0)),
                education: None,
                health: None,
                own_falls: None,
                small_falls: None,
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

    /// A stationary life table by hand on the pack's edges with its rows of ages 0 and 1, as
    /// the float copy's (`the_life_table_year_keeps_a_stationary_population`, #1695): Gompertz
    /// survival at `scale` below a child mortality of `q0` in the first year and `q14` from 1
    /// to 5; person-years by the trapezoid in each band, age 0's with deaths at 0.3 years, the
    /// open group `l_100 e100`; m = d / L, the open group's `1 / e100`. Returns l at the
    /// edges, and by kernel group the person-years L, the death rate m and the exit rate
    /// `l_{x+n} / L_x`.
    fn stationary(
        scale: f64,
        q0: f64,
        q14: f64,
        e100: f64,
    ) -> ([f64; N_BANDS], [f64; N_AGE], [f64; N_AGE], [f64; OPEN]) {
        let g =
            |x: f64| libm::exp(-0.0005 * x - scale * 0.00005 * (libm::exp(0.09 * x) - 1.0) / 0.09);
        let (l1, l5) = (1.0 - q0, (1.0 - q0) * (1.0 - q14));
        let l: [f64; N_BANDS] = core::array::from_fn(|b| {
            if b == 0 {
                1.0
            } else {
                l5 * g(5.0 * b as f64) / g(5.0)
            }
        });
        let mut big = [0.0; N_AGE];
        let mut m = [0.0; N_AGE];
        let mut exit = [0.0; OPEN];
        big[0] = 0.3 + 0.7 * l1;
        big[1] = 2.0 * (l1 + l5);
        m[0] = (1.0 - l1) / big[0];
        m[1] = (l1 - l5) / big[1];
        exit[0] = l1 / big[0];
        exit[1] = l5 / big[1];
        for a in 2..OPEN {
            let b = band_of(a);
            big[a] = 2.5 * (l[b] + l[b + 1]);
            m[a] = (l[b] - l[b + 1]) / big[a];
            exit[a] = l[b + 1] / big[a];
        }
        big[OPEN] = l[N_BANDS - 1] * e100;
        m[OPEN] = 1.0 / e100;
        (l, big, m, exit)
    }

    /// The kernel's 2000 year on the stationary tables of both sexes, births of `radix` a year
    /// (fertility set so the stationary women bear them): the CDR per 1000 of the year's mean
    /// persons (the trapezoid of the thirteen month-boundary stocks) over the table's
    /// `1000 / e0`, less 1. Each cell starts at `radix` times its sex's share of births times
    /// its group's person-years; it dies at its Brass hazard (the table as the standard, level
    /// 0) times the factor `m / h`, and leaves at `exit(sex, group)` a year.
    fn stationary_gap(radix: f64, exit: &dyn Fn(usize, usize) -> f64) -> f64 {
        let sexes = [
            stationary(1.6, 0.14, 0.09, 1.6),
            stationary(1.2, 0.12, 0.085, 1.9),
        ];
        let ratio: f64 = SEX_RATIO.iter().sum();
        let share = SEX_RATIO.map(|r| r / ratio);
        let mortality = CountryMortality {
            beta: 1.0,
            national: 0.0,
            alpha: [0.0; N_EDU],
            e100: [1.6, 1.9],
        };
        let mut b = Brass::one([sexes[0].0, sexes[1].0], mortality, [[1.0; N_AGE]; N_SEX]);
        for (s, sex) in sexes.iter().enumerate() {
            for a in 0..OPEN {
                let h = -12.0 * libm::log1p(-b.monthly_q(0, a, s, 0));
                b.factor[0][s][a] = sex.2[a] / h;
            }
        }
        let ageing = Ageing::one(core::array::from_fn(|s| {
            core::array::from_fn(|a| exit(s, a))
        }));
        let mut c = Cohorts::new(1);
        for (s, sex) in sexes.iter().enumerate() {
            for (a, &years) in sex.1.iter().enumerate() {
                c.set(0, a, s, 0, libm::round(radix * share[s] * years) as u64);
            }
        }
        let women: f64 = FERT_BANDS
            .zip(Fertility::band_weights(28.0))
            .map(|(a, w)| w / 5.0 * c.get(0, a, 1, 0) as f64)
            .sum();
        let d = Demography {
            ageing: Some(ageing),
            mortality: Some(b),
            fertility: Some(Fertility::uniform(1, radix / women, 28.0)),
            education: None,
            health: None,
            own_falls: None,
            small_falls: None,
        };
        let (mut died, mut years) = (0u64, c.total() as f64 / 2.0);
        for month in 1..=12 {
            died += d.step(&mut c, month).total_deaths();
            years += c.total() as f64 * if month == 12 { 0.5 } else { 1.0 };
        }
        let cdr = 1000.0 * died as f64 / (years / 12.0);
        let e0 = (0..N_SEX)
            .map(|s| share[s] * sexes[s].1.iter().sum::<f64>())
            .sum::<f64>();
        cdr / (1000.0 / e0) - 1.0
    }

    /// RFC 0556 (ADRs 0917 to 0919): on a stationary life table the kernel's year, deaths at
    /// the table's m and exits at its `l_{x+n} / L_x` a twelfth a month on the month-start
    /// stock, with age 0 apart, reproduces the table's CDR `1 / e0`. With births of 10^9 a
    /// year the carries hold each of the 44 cells' cumulative deaths and exits, and each sex's
    /// births, within half a person of their expectation, so the year's deaths are within
    /// about 70 of 10^9 and the mean persons within a few persons of 6 10^10: the gap is held
    /// to 1e-6. With exits at a fixed fifth of a band a year (a quarter from ages 1 to 4, all
    /// of age 0) it is off by several per 1000.
    #[test]
    fn the_kernel_keeps_a_stationary_life_table() {
        let tables = [
            stationary(1.6, 0.14, 0.09, 1.6).3,
            stationary(1.2, 0.12, 0.085, 1.9).3,
        ];
        let exact = stationary_gap(1e9, &|s, a| tables[s][a]);
        let fixed = stationary_gap(1e9, &|_, a| 1.0 / (age_of(a + 1) - age_of(a)) as f64);
        eprintln!("stationary CDR: off by {exact:.2e}; {fixed:.2e} at a fixed share");
        assert!(exact.abs() <= 1e-6, "off by {exact}");
        assert!(fixed.abs() > 1e-3, "fixed-share ageing off by only {fixed}");
    }

    /// ADR 0918: a month's cohort of 10^6 newborns, dying at `m_0` and leaving at `l_1 / L_0`
    /// a year (`l_1` 0.9, `L_0` 0.93), has reached ages 1 to 4 within its first year as the
    /// monthly flows give it: a share `x / (m + x) (1 - (1 - (m + x) / 12)^12)` of them, about
    /// 0.61 (`x / (m + x)` is `l_1`, since `m + x = 1 / L_0`), within 12 persons (a half for
    /// each month's rounding). Ages 1 to 4 neither die nor leave here, so they count who
    /// arrived. Under ADR 0722's yearly fifth a fifth of the survivors had, on month 12.
    #[test]
    fn a_newborn_reaches_ages_1_to_4_within_its_first_year() {
        let (l1, big_l0) = (0.9, 0.93);
        let (m, x) = ((1.0 - l1) / big_l0, l1 / big_l0);
        let mut b = brass(0.0);
        let h = -12.0 * libm::log1p(-b.monthly_q(0, 0, 0, 0));
        b.factor[0] = [[0.0; N_AGE]; N_SEX];
        b.factor[0][0][0] = m / h;
        let mut exit = [[0.0; OPEN]; N_SEX];
        exit[0][0] = x;
        let d = Demography {
            ageing: Some(Ageing::one(exit)),
            mortality: Some(b),
            ..Default::default()
        };
        let mut c = Cohorts::new(1);
        c.set(0, 0, 0, 0, 1_000_000);
        for t in 1..=12 {
            d.step(&mut c, t);
        }
        let want = 1e6 * x / (m + x) * (1.0 - libm::pow(1.0 - (m + x) / 12.0, 12.0));
        let got = c.get(0, 1, 0, 0) as f64;
        assert!((got - want).abs() <= 12.0, "{got} against {want}");
        assert!((0.6..0.7).contains(&(got / 1e6)), "{got}");
    }

    /// ADR 0919: the start of a run splits band 0. Per country and sex the age-0 target is its
    /// births times `L_0` times the sex's share of 105 to 100, rounded and capped at the
    /// country's band-0 persons of the sex, apportioned over its provinces by their band-0
    /// persons (largest remainder, ties to the lowest index) and taken from each province's
    /// band-0 cells; ages 1 to 4 keep the rest, and every other band moves up one group.
    #[test]
    fn the_start_split_gives_age_0_births_times_l0_capped() {
        // provinces 0 and 2 in country 0, province 1 in country 1
        let mut bands = vec![0u64; 3 * PACK_CELLS];
        let at =
            |p: usize, b: usize, s: usize, e: usize| p * PACK_CELLS + (b * N_SEX + s) * N_EDU + e;
        for (p, n) in [(0, 300), (1, 50), (2, 101)] {
            for s in 0..N_SEX {
                bands[at(p, 0, s, 0)] = n + s as u64;
                bands[at(p, 7, s, 2)] = 10 * (p + 1) as u64 + s as u64;
            }
        }
        let start = [
            InfantStart {
                births: 410.0,
                big_l0: [0.95, 0.96],
            },
            InfantStart {
                births: 1000.0,
                big_l0: [0.9, 0.9],
            },
        ];
        let c = Cohorts::from_bands(&bands, &[0, 1, 0], &start);
        // country 0, men: 410 x 0.95 x 105 / 205 = 199.5 -> 200 (half away from zero) of 401,
        // 300 : 101 -> 149.63, 50.37 -> 150 and 50; women: 410 x 0.96 x 100 / 205 = 192 of 403,
        // 301 : 102 -> 143.41, 48.59 -> 143 and 49
        assert_eq!((c.get(0, 0, 0, 0), c.get(2, 0, 0, 0)), (150, 50));
        assert_eq!((c.get(0, 0, 1, 0), c.get(2, 0, 1, 0)), (143, 49));
        assert_eq!((c.get(0, 1, 0, 0), c.get(2, 1, 0, 0)), (150, 51));
        // country 1: 461 and 439 asked of 50 and 51 persons: all of band 0 is age 0
        assert_eq!((c.get(1, 0, 0, 0), c.get(1, 0, 1, 0)), (50, 51));
        assert_eq!((c.get(1, 1, 0, 0), c.get(1, 1, 1, 0)), (0, 0));
        for p in 0..3 {
            for s in 0..N_SEX {
                assert_eq!(
                    c.get(p, 8, s, 2),
                    bands[at(p, 7, s, 2)],
                    "band 7 is group 8"
                );
                assert_eq!(c.get(p, 7, s, 2), 0);
            }
        }
        assert_eq!(c.total(), bands.iter().sum::<u64>());
        let mut want = Cohorts::from_counts(c.counts().to_vec());
        assert_ne!(c, want, "the carries start spread");
        want.spread_carries(&[0, 1, 0]);
        assert_eq!(c, want);
    }

    /// ADR 0917, RFC 0556 review: a group whose survival is equal at both edges has zero
    /// hazard, so at factor 1 it dies at nothing; its exit rate `1 / n` moves a fifth of a
    /// band a year.
    #[test]
    fn a_group_without_deaths_dies_at_nothing() {
        let mut l = std_l();
        l[0][4] = l[0][3];
        let b = Brass::one(l, row(0.0), [[1.0; N_AGE]; N_SEX]);
        assert_eq!(b.annual_rate(0, 4, 0, 0), 0.0);
        let mut c = Cohorts::new(1);
        c.set(0, 4, 0, 0, 6000);
        let d = Demography {
            ageing: Some(Ageing::uniform()),
            mortality: Some(b),
            ..Default::default()
        };
        let flows = d.step(&mut c, 1);
        assert_eq!(flows.total_deaths(), 0);
        assert_eq!((c.get(0, 4, 0, 0), c.get(0, 5, 0, 0)), (5900, 100));
    }
}
