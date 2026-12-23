#![allow(clippy::needless_range_loop, clippy::too_many_lines)]
//! Diagnostic for #1708 (not for merge): the kernel's 2000 CDR as `mortality_wpp` measures it
//! (integer cohorts, every carry zero at the start), against the same year in floating point
//! (no rounding), per country, on the CI pack or the pack at `DIAG_PACK`. Needs no WPP file.
//! Prints one line per country: provinces, persons, nonempty cells, the integer and float CDR
//! of years 1 and 2, and the start stock's expected yearly deaths in cells that expect under
//! half a death in the year (the deaths a zero-carry start cannot take in year 1).

use std::path::PathBuf;

use ceteris_econ::pop::{
    Ageing, Brass, CELLS, Cohorts, Demography, Drivers, ENTRY_BAND, FERT_BANDS, Fertility, N_AGE,
    N_EDU, N_SEX, OPEN, PACK_CELLS, PROGRESS_BANDS, PackTables, Progression, cell,
};
use ceteris_econ_io::population;
use ceteris_geo::pack::{read_table, strings};

const GROUP: usize = N_SEX * N_EDU;
const SEX_RATIO: [f64; N_SEX] = [105.0, 100.0];

fn demography(t: &PackTables, c: usize, np: usize) -> Demography {
    let life = t.life.as_ref().expect("life-table columns");
    Demography {
        ageing: Some(Ageing {
            exit: life.exit.clone(),
        }),
        mortality: Some(Brass {
            std_l: t.std_l.clone(),
            country: t.mortality.clone(),
            factor: life.factor.clone(),
        }),
        fertility: Some(Fertility {
            tfr: vec![t.tfr[c]; np],
            mu: vec![t.mu[c]; np],
            mu_rate: vec![[0.0; N_EDU]; np],
        }),
        education: Some(Progression {
            rate: t.progression.clone(),
            eps_spend: 0.0,
            eps_income: 0.0,
            drivers: Drivers::default(),
        }),
    }
}

/// One float month of `die_and_age` then `bear`, every province in country `c`.
fn float_month(d: &Demography, n: &mut [f64], c: usize, fert_tfr: [f64; N_EDU], mu: [f64; N_EDU]) -> f64 {
    let brass = d.mortality.as_ref().unwrap();
    let exit = &d.ageing.as_ref().unwrap().exit[c];
    let entry = d.education.as_ref().unwrap().entry(c);
    let mut died = 0.0;
    for p in n.chunks_mut(CELLS) {
        let mut out = [0.0; CELLS];
        for k in 0..CELLS {
            let (a, s, e) = (k / GROUP, k % GROUP / N_EDU, k % N_EDU);
            let start = p[k];
            let q = (brass.annual_rate(c, a, s, e) / 12.0).min(1.0);
            let dd = start * q;
            died += dd;
            let mut left = start - dd;
            if a < OPEN {
                let x = (start * exit[s][a] / 12.0).min(left);
                left -= x;
                out[k] = x;
            }
            p[k] = left;
        }
        for k in 0..OPEN * GROUP {
            let (a, s) = (k / GROUP, k % GROUP / N_EDU);
            if a == ENTRY_BAND && k.is_multiple_of(N_EDU) {
                for e in 0..N_EDU {
                    p[cell(a + 1, s, e)] += out[k] * entry[s][e];
                }
            } else {
                p[k + GROUP] += out[k];
            }
        }
        let mut exact = 0.0;
        for e in 0..N_EDU {
            let rates = Fertility::asfr(fert_tfr[e], mu[e], 0.0);
            for (i, a) in FERT_BANDS.enumerate() {
                exact += rates[i] / 12.0 * p[cell(a, 1, e)];
            }
        }
        let ratio: f64 = SEX_RATIO.iter().sum();
        for (s, r) in SEX_RATIO.iter().enumerate() {
            p[cell(0, s, 0)] += exact * r / ratio;
        }
    }
    died
}

/// Float yearly progression (ADR 0730), from the pre-step counts, top level down.
fn float_progress(d: &Demography, n: &mut [f64], c: usize) {
    let shares = d.education.as_ref().unwrap().shares(c);
    for p in n.chunks_mut(CELLS) {
        for a in PROGRESS_BANDS {
            for (s, rows) in shares.iter().enumerate() {
                let m = rows[a - ENTRY_BAND];
                let pre: [f64; N_EDU] = core::array::from_fn(|k| p[cell(a, s, k)]);
                for k in (0..N_EDU - 1).rev() {
                    let x = pre[k] * m[k];
                    p[cell(a, s, k)] -= x;
                    p[cell(a, s, k + 1)] += x;
                }
            }
        }
    }
}

fn pack() -> PathBuf {
    std::env::var_os("DIAG_PACK").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci"),
        PathBuf::from,
    )
}

#[test]
#[ignore = "diagnostic for #1708, prints only"]
fn cdr_integer_against_float() {
    let dir = pack();
    let codes = strings(&read_table(&dir.join("econ_countries.arrow")).unwrap(), "code").unwrap();
    let province_country =
        strings(&read_table(&dir.join("provinces.arrow")).unwrap(), "country").unwrap();
    let n_pack = province_country.len();
    let economy: Vec<u32> = (0..n_pack as u32).collect();
    let t = population::read(&dir, n_pack, &economy, codes.len()).unwrap().unwrap();
    let life = t.life.as_ref().unwrap();
    println!(
        "code provinces persons cells int1 float1 int2 float2 subhalf_deaths subhalf_per1000 \
         int_deaths1 float_deaths1"
    );
    for (c, code) in codes.iter().enumerate() {
        let mut cells = Vec::new();
        for (p, country) in province_country.iter().enumerate() {
            if country == code {
                cells.extend_from_slice(&t.cohorts[p * PACK_CELLS..(p + 1) * PACK_CELLS]);
            }
        }
        let np = cells.len() / PACK_CELLS;
        if np == 0 || cells.iter().sum::<u64>() == 0 {
            continue;
        }
        let d = demography(&t, c, np);
        let country = vec![c; np];
        let mut int = Cohorts::from_bands(&cells, &country, &life.start);
        let mut flt: Vec<f64> = int.counts().iter().map(|&x| x as f64).collect();
        let persons = int.total();
        let nonempty = int.counts().iter().filter(|&&x| x > 0).count();
        // expected yearly deaths of cells expecting under half a death in the year, start stock
        let brass = d.mortality.as_ref().unwrap();
        let mut subhalf = 0.0;
        for (k, &x) in int.counts().iter().enumerate() {
            let k = k % CELLS;
            let (a, s, e) = (k / GROUP, k % GROUP / N_EDU, k % N_EDU);
            let y = x as f64 * brass.annual_rate(c, a, s, e);
            if x > 0 && y < 0.5 {
                subhalf += y;
            }
        }
        let mut out = Vec::new();
        let (mut di1, mut df1) = (0.0, 0.0);
        for year in 0..2 {
            let (mut di, mut yi) = (0u64, int.total() as f64 / 2.0);
            let (mut df, mut yf) = (0.0, flt.iter().sum::<f64>() / 2.0);
            for tick in 0..12u32 {
                di += d.step_in(&mut int, 12 * year + tick, &country, None).total_deaths();
                if tick == 0 {
                    float_progress(&d, &mut flt, c);
                }
                df += float_month(&d, &mut flt, c, t.tfr[c], t.mu[c]);
                let w = if tick == 11 { 0.5 } else { 1.0 };
                yi += w * int.total() as f64;
                yf += w * flt.iter().sum::<f64>();
            }
            if year == 0 {
                (di1, df1) = (di as f64, df);
            }
            out.push(1000.0 * di as f64 / (yi / 12.0));
            out.push(1000.0 * df / (yf / 12.0));
        }
        println!(
            "{code} {np} {persons} {nonempty} {:.3} {:.3} {:.3} {:.3} {subhalf:.1} {:.3} {di1} {df1:.1}",
            out[0],
            out[1],
            out[2],
            out[3],
            1000.0 * subhalf / persons as f64
        );
    }
    let _ = N_AGE;
}

/// Integer emulation of `die_and_age` + `bear` with explicit carries, to try carry starts.
struct Emu {
    n: Vec<u64>,
    dc: Vec<f64>,
    ac: Vec<f64>,
    bc: Vec<f64>,
}

fn carried(target: f64, cap: u64) -> u64 {
    let r = libm::round(target);
    if r <= 0.0 {
        0
    } else if r >= cap as f64 {
        cap
    } else {
        r as u64
    }
}

/// Weyl sequence in [-0.5, 0.5): an equidistributed deterministic start.
fn weyl(i: usize, offset: f64) -> f64 {
    const PHI: f64 = 0.618_033_988_749_894_9;
    let x = (i as f64 + 1.0) * PHI + offset;
    x - libm::floor(x) - 0.5
}

#[derive(Clone, Copy, Debug)]
enum Start {
    Zero,
    DeathWeyl,
    AllWeyl,
}

impl Emu {
    fn new(n: &[u64], start: Start) -> Self {
        let np = n.len() / CELLS;
        let (dw, aw) = match start {
            Start::Zero => (false, false),
            Start::DeathWeyl => (true, false),
            Start::AllWeyl => (true, true),
        };
        Self {
            n: n.to_vec(),
            dc: (0..n.len()).map(|i| if dw { weyl(i, 0.0) } else { 0.0 }).collect(),
            ac: (0..n.len()).map(|i| if aw { weyl(i, 0.37) } else { 0.0 }).collect(),
            bc: (0..np * N_SEX).map(|i| if aw { weyl(i, 0.71) } else { 0.0 }).collect(),
        }
    }

    fn month(&mut self, d: &Demography, c: usize, tfr: [f64; N_EDU], mu: [f64; N_EDU]) -> u64 {
        let brass = d.mortality.as_ref().unwrap();
        let exit = &d.ageing.as_ref().unwrap().exit[c];
        let entry = d.education.as_ref().unwrap().entry(c);
        let mut died = 0;
        let np = self.n.len() / CELLS;
        for p in 0..np {
            let n = &mut self.n[p * CELLS..(p + 1) * CELLS];
            let dc = &mut self.dc[p * CELLS..(p + 1) * CELLS];
            let ac = &mut self.ac[p * CELLS..(p + 1) * CELLS];
            let mut out = [0u64; CELLS];
            for k in 0..CELLS {
                let (a, s, e) = (k / GROUP, k % GROUP / N_EDU, k % N_EDU);
                let start = n[k];
                let q = brass.annual_rate(c, a, s, e) / 12.0;
                let target = start as f64 * q.min(1.0) + dc[k];
                let dd = carried(target, start);
                dc[k] = (target - dd as f64).clamp(-0.5, 0.5);
                let mut left = start - dd;
                died += dd;
                if a < OPEN {
                    let target = start as f64 * exit[s][a] / 12.0 + ac[k];
                    let x = carried(target, left);
                    ac[k] = (target - x as f64).clamp(-0.5, 0.5);
                    left -= x;
                    out[k] = x;
                }
                n[k] = left;
            }
            for k in 0..OPEN * GROUP {
                if out[k] == 0 {
                    continue;
                }
                let (a, s) = (k / GROUP, k % GROUP / N_EDU);
                if a == ENTRY_BAND && k.is_multiple_of(N_EDU) {
                    let mut by = [0u64; N_EDU];
                    ceteris_core::apportion::largest_remainder(out[k], &entry[s], &mut by);
                    for (e, x) in by.into_iter().enumerate() {
                        n[cell(a + 1, s, e)] += x;
                    }
                } else {
                    n[k + GROUP] += out[k];
                }
            }
            let mut exact = 0.0;
            for e in 0..N_EDU {
                let rates = Fertility::asfr(tfr[e], mu[e], 0.0);
                for (i, a) in FERT_BANDS.enumerate() {
                    exact += rates[i] / 12.0 * n[cell(a, 1, e)] as f64;
                }
            }
            let ratio: f64 = SEX_RATIO.iter().sum();
            for (s, r) in SEX_RATIO.iter().enumerate() {
                let target = exact * r / ratio + self.bc[p * N_SEX + s];
                let b = carried(target, u64::MAX);
                self.bc[p * N_SEX + s] = (target - b as f64).clamp(-0.5, 0.5);
                n[cell(0, s, 0)] += b;
            }
        }
        died
    }

    fn progress(&mut self, d: &Demography, c: usize) {
        let np = self.n.len() / CELLS;
        let mut co = Cohorts::from_counts(self.n.clone());
        d.year_in(&mut co, &vec![c; np]);
        self.n = co.counts().to_vec();
    }

    fn total(&self) -> f64 {
        self.n.iter().sum::<u64>() as f64
    }
}

/// CDR of years 1 and 2 of an emulated run from `cells` (pack bands) with carry start `start`.
fn emu_cdr(t: &PackTables, c: usize, cells: &[u64], start: Start) -> [f64; 2] {
    let np = cells.len() / PACK_CELLS;
    let d = demography(t, c, np);
    let life = t.life.as_ref().unwrap();
    let int = Cohorts::from_bands(cells, &vec![c; np], &life.start);
    let mut emu = Emu::new(int.counts(), start);
    let mut out = [0.0; 2];
    for o in &mut out {
        let (mut died, mut years) = (0u64, emu.total() / 2.0);
        for tick in 0..12 {
            if tick == 0 {
                emu.progress(&d, c);
            }
            died += emu.month(&d, c, t.tfr[c], t.mu[c]);
            years += if tick == 11 { 0.5 } else { 1.0 } * emu.total();
        }
        *o = 1000.0 * died as f64 / (years / 12.0);
    }
    out
}

fn float_cdr(t: &PackTables, c: usize, cells: &[u64]) -> f64 {
    let np = cells.len() / PACK_CELLS;
    let d = demography(t, c, np);
    let life = t.life.as_ref().unwrap();
    let int = Cohorts::from_bands(cells, &vec![c; np], &life.start);
    let mut flt: Vec<f64> = int.counts().iter().map(|&x| x as f64).collect();
    let (mut died, mut years) = (0.0, flt.iter().sum::<f64>() / 2.0);
    // progression at tick 0 on the integer stock, as the kernel
    let mut co = Cohorts::from_counts(int.counts().to_vec());
    d.year_in(&mut co, &vec![c; np]);
    flt = co.counts().iter().map(|&x| x as f64).collect();
    for tick in 0..12 {
        died += float_month(&d, &mut flt, c, t.tfr[c], t.mu[c]);
        years += if tick == 11 { 0.5 } else { 1.0 } * flt.iter().sum::<f64>();
    }
    1000.0 * died / (years / 12.0)
}

/// The carry starts on every country of the pack, and on small places made from MLT, SVN and
/// LVA by dividing every cell by k (round half up), each against the float year.
#[test]
#[ignore = "diagnostic for #1708, prints only"]
fn carry_starts() {
    let dir = pack();
    let codes = strings(&read_table(&dir.join("econ_countries.arrow")).unwrap(), "code").unwrap();
    let province_country =
        strings(&read_table(&dir.join("provinces.arrow")).unwrap(), "country").unwrap();
    let n_pack = province_country.len();
    let economy: Vec<u32> = (0..n_pack as u32).collect();
    let t = population::read(&dir, n_pack, &economy, codes.len()).unwrap().unwrap();
    let only: Option<Vec<String>> =
        std::env::var("DIAG_ONLY").ok().map(|s| s.split(',').map(str::to_owned).collect());
    println!("place persons float zero1 zero2 deathweyl1 deathweyl2 allweyl1 allweyl2");
    for (c, code) in codes.iter().enumerate() {
        if only.as_ref().is_some_and(|o| !o.contains(code)) {
            continue;
        }
        let mut cells = Vec::new();
        for (p, country) in province_country.iter().enumerate() {
            if country == code {
                cells.extend_from_slice(&t.cohorts[p * PACK_CELLS..(p + 1) * PACK_CELLS]);
            }
        }
        if cells.iter().sum::<u64>() == 0 {
            continue;
        }
        let scales: &[u64] = if ["MLT", "SVN", "LVA", "CYP", "LUX"].contains(&code.as_str()) {
            &[1, 4, 16, 36, 100]
        } else {
            &[1]
        };
        for &k in scales {
            let cells: Vec<u64> = cells.iter().map(|&x| (x + k / 2) / k).collect();
            let persons: u64 = cells.iter().sum();
            if persons == 0 {
                continue;
            }
            let f = float_cdr(&t, c, &cells);
            let z = emu_cdr(&t, c, &cells, Start::Zero);
            let dw = emu_cdr(&t, c, &cells, Start::DeathWeyl);
            let aw = emu_cdr(&t, c, &cells, Start::AllWeyl);
            println!(
                "{code}/{k} {persons} {f:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3}",
                z[0], z[1], dw[0], dw[1], aw[0], aw[1]
            );
        }
    }
}

/// Largest-remainder apportionment of exactly `total` over carried targets `t` (expectation
/// plus carry), none above its cap: floors of the targets (at least 0), then one each to the
/// largest residuals `t - out`, or one each back from the smallest; ties to the lower index.
fn carried_hamilton(t: &[f64], cap: &[u64], total: u64, out: &mut [u64]) {
    let mut s = 0u64;
    for k in 0..t.len() {
        let f = libm::floor(t[k]);
        out[k] = if f <= 0.0 { 0 } else if f >= cap[k] as f64 { cap[k] } else { f as u64 };
        s += out[k];
    }
    let mut order: Vec<usize> = (0..t.len()).collect();
    let res = |k: usize, out: &[u64]| t[k] - out[k] as f64;
    if s < total {
        order.sort_by(|&i, &j| res(j, out).total_cmp(&res(i, out)).then(i.cmp(&j)));
        while s < total {
            let before = s;
            for &k in &order {
                if s == total {
                    break;
                }
                if out[k] < cap[k] {
                    out[k] += 1;
                    s += 1;
                }
            }
            assert!(s > before, "caps bind");
        }
    } else if s > total {
        order.sort_by(|&i, &j| res(i, out).total_cmp(&res(j, out)).then(i.cmp(&j)));
        while s > total {
            for &k in &order {
                if s == total {
                    break;
                }
                if out[k] > 0 {
                    out[k] -= 1;
                    s -= 1;
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Levels {
    deaths: bool,
    births: bool,
    exits: bool,
}

/// The kernel month with deaths (and optionally births and exits) rounded as one carried
/// largest remainder per country (per country, group and sex for exits).
struct Emu2 {
    n: Vec<u64>,
    dc: Vec<f64>,
    ac: Vec<f64>,
    bc: Vec<f64>,
    kd: f64,
    kb: [f64; N_SEX],
    ka: [[f64; OPEN]; N_SEX],
    lv: Levels,
    births: u64,
}

impl Emu2 {
    fn new(n: &[u64], lv: Levels) -> Self {
        let np = n.len() / CELLS;
        Self {
            n: n.to_vec(),
            dc: vec![0.0; n.len()],
            ac: vec![0.0; n.len()],
            bc: vec![0.0; np * N_SEX],
            kd: 0.0,
            kb: [0.0; N_SEX],
            ka: [[0.0; OPEN]; N_SEX],
            lv,
            births: 0,
        }
    }

    fn month(&mut self, d: &Demography, c: usize, tfr: [f64; N_EDU], mu: [f64; N_EDU]) -> u64 {
        let brass = d.mortality.as_ref().unwrap();
        let exit = &d.ageing.as_ref().unwrap().exit[c];
        let entry = d.education.as_ref().unwrap().entry(c);
        let len = self.n.len();
        let np = len / CELLS;
        let q: Vec<f64> = (0..CELLS)
            .map(|k| {
                let (a, s, e) = (k / GROUP, k % GROUP / N_EDU, k % N_EDU);
                (brass.annual_rate(c, a, s, e) / 12.0).min(1.0)
            })
            .collect();
        // deaths
        let mut dead = vec![0u64; len];
        let t: Vec<f64> = (0..len).map(|i| self.n[i] as f64 * q[i % CELLS] + self.dc[i]).collect();
        if self.lv.deaths {
            let e: f64 = (0..len).map(|i| self.n[i] as f64 * q[i % CELLS]).sum();
            let cap: u64 = self.n.iter().sum();
            let total = carried(e + self.kd, cap);
            self.kd = e + self.kd - total as f64;
            carried_hamilton(&t, &self.n, total, &mut dead);
            for i in 0..len {
                self.dc[i] = (t[i] - dead[i] as f64).clamp(-1.0, 1.0);
            }
        } else {
            for i in 0..len {
                dead[i] = carried(t[i], self.n[i]);
                self.dc[i] = (t[i] - dead[i] as f64).clamp(-0.5, 0.5);
            }
        }
        // exits
        let left: Vec<u64> = (0..len).map(|i| self.n[i] - dead[i]).collect();
        let mut out = vec![0u64; len];
        let ta: Vec<f64> = (0..len)
            .map(|i| {
                let k = i % CELLS;
                let (a, s) = (k / GROUP, k % GROUP / N_EDU);
                if a < OPEN { self.n[i] as f64 * exit[s][a] / 12.0 + self.ac[i] } else { 0.0 }
            })
            .collect();
        if self.lv.exits {
            for a in 0..OPEN {
                for s in 0..N_SEX {
                    let idx: Vec<usize> = (0..np)
                        .flat_map(|p| (0..N_EDU).map(move |e| p * CELLS + cell(a, s, e)))
                        .collect();
                    let e: f64 = idx.iter().map(|&i| self.n[i] as f64 * exit[s][a] / 12.0).sum();
                    let caps: Vec<u64> = idx.iter().map(|&i| left[i]).collect();
                    let tt: Vec<f64> = idx.iter().map(|&i| ta[i]).collect();
                    let total = carried(e + self.ka[s][a], caps.iter().sum());
                    self.ka[s][a] = e + self.ka[s][a] - total as f64;
                    let mut o = vec![0u64; idx.len()];
                    carried_hamilton(&tt, &caps, total, &mut o);
                    for (j, &i) in idx.iter().enumerate() {
                        out[i] = o[j];
                        self.ac[i] = (ta[i] - o[j] as f64).clamp(-1.0, 1.0);
                    }
                }
            }
        } else {
            for i in 0..len {
                if (i % CELLS) / GROUP < OPEN {
                    out[i] = carried(ta[i], left[i]);
                    self.ac[i] = (ta[i] - out[i] as f64).clamp(-0.5, 0.5);
                }
            }
        }
        let died = dead.iter().sum();
        for p in 0..np {
            let n = &mut self.n[p * CELLS..(p + 1) * CELLS];
            for k in 0..CELLS {
                n[k] = left[p * CELLS + k] - out[p * CELLS + k];
            }
            for k in 0..OPEN * GROUP {
                let x = out[p * CELLS + k];
                if x == 0 {
                    continue;
                }
                let (a, s) = (k / GROUP, k % GROUP / N_EDU);
                if a == ENTRY_BAND && k.is_multiple_of(N_EDU) {
                    let mut by = [0u64; N_EDU];
                    ceteris_core::apportion::largest_remainder(x, &entry[s], &mut by);
                    for (e, x) in by.into_iter().enumerate() {
                        n[cell(a + 1, s, e)] += x;
                    }
                } else {
                    n[k + GROUP] += x;
                }
            }
        }
        // births
        let ratio: f64 = SEX_RATIO.iter().sum();
        let exact: Vec<f64> = (0..np)
            .map(|p| {
                let n = &self.n[p * CELLS..(p + 1) * CELLS];
                let mut x = 0.0;
                for e in 0..N_EDU {
                    let rates = Fertility::asfr(tfr[e], mu[e], 0.0);
                    for (i, a) in FERT_BANDS.enumerate() {
                        x += rates[i] / 12.0 * n[cell(a, 1, e)] as f64;
                    }
                }
                x
            })
            .collect();
        for (s, r) in SEX_RATIO.iter().enumerate() {
            let tb: Vec<f64> = (0..np).map(|p| exact[p] * r / ratio + self.bc[p * N_SEX + s]).collect();
            let mut b = vec![0u64; np];
            if self.lv.births {
                let e: f64 = exact.iter().map(|x| x * r / ratio).sum();
                let total = carried(e + self.kb[s], u64::MAX);
                self.kb[s] = e + self.kb[s] - total as f64;
                carried_hamilton(&tb, &vec![u64::MAX; np], total, &mut b);
                for p in 0..np {
                    self.bc[p * N_SEX + s] = (tb[p] - b[p] as f64).clamp(-1.0, 1.0);
                }
            } else {
                for p in 0..np {
                    b[p] = carried(tb[p], u64::MAX);
                    self.bc[p * N_SEX + s] = (tb[p] - b[p] as f64).clamp(-0.5, 0.5);
                }
            }
            for p in 0..np {
                self.n[p * CELLS + cell(0, s, 0)] += b[p];
                self.births += b[p];
            }
        }
        died
    }
}

/// CDR of years 1..=3, births of the three years and end persons, for `lv`.
fn emu2(t: &PackTables, c: usize, cells: &[u64], lv: Levels) -> ([f64; 3], u64, u64) {
    let np = cells.len() / PACK_CELLS;
    let d = demography(t, c, np);
    let life = t.life.as_ref().unwrap();
    let int = Cohorts::from_bands(cells, &vec![c; np], &life.start);
    let mut emu = Emu2::new(int.counts(), lv);
    let mut out = [0.0; 3];
    for o in &mut out {
        let total = |e: &Emu2| e.n.iter().sum::<u64>() as f64;
        let (mut died, mut years) = (0u64, total(&emu) / 2.0);
        for tick in 0..12 {
            if tick == 0 {
                let mut co = Cohorts::from_counts(emu.n.clone());
                d.year_in(&mut co, &vec![c; np]);
                emu.n = co.counts().to_vec();
            }
            died += emu.month(&d, c, t.tfr[c], t.mu[c]);
            years += if tick == 11 { 0.5 } else { 1.0 } * total(&emu);
        }
        *o = 1000.0 * died as f64 / (years / 12.0);
    }
    let persons = emu.n.iter().sum();
    (out, emu.births, persons)
}

/// Float CDR of years 1..=3, births and end persons.
fn float3(t: &PackTables, c: usize, cells: &[u64]) -> ([f64; 3], f64, f64) {
    let np = cells.len() / PACK_CELLS;
    let d = demography(t, c, np);
    let life = t.life.as_ref().unwrap();
    let int = Cohorts::from_bands(cells, &vec![c; np], &life.start);
    let mut flt: Vec<f64> = int.counts().iter().map(|&x| x as f64).collect();
    let mut out = [0.0; 3];
    let mut births = 0.0;
    for (y, o) in out.iter_mut().enumerate() {
        let (mut died, mut years) = (0.0, flt.iter().sum::<f64>() / 2.0);
        for tick in 0..12 {
            if tick == 0 {
                if y == 0 {
                    let mut co = Cohorts::from_counts(int.counts().to_vec());
                    d.year_in(&mut co, &vec![c; np]);
                    flt = co.counts().iter().map(|&x| x as f64).collect();
                } else {
                    float_progress(&d, &mut flt, c);
                }
            }
            let before0: f64 = (0..np).map(|p| flt[p * CELLS] + flt[p * CELLS + N_EDU]).sum();
            died += float_month(&d, &mut flt, c, t.tfr[c], t.mu[c]);
            let _ = before0;
            years += if tick == 11 { 0.5 } else { 1.0 } * flt.iter().sum::<f64>();
        }
        *o = 1000.0 * died / (years / 12.0);
    }
    births += 0.0;
    (out, births, flt.iter().sum())
}

/// Country-level carried rounding against the per-cell zero start and the float year.
#[test]
#[ignore = "diagnostic for #1708, prints only"]
fn country_level_rounding() {
    let dir = pack();
    let codes = strings(&read_table(&dir.join("econ_countries.arrow")).unwrap(), "code").unwrap();
    let province_country =
        strings(&read_table(&dir.join("provinces.arrow")).unwrap(), "country").unwrap();
    let n_pack = province_country.len();
    let economy: Vec<u32> = (0..n_pack as u32).collect();
    let t = population::read(&dir, n_pack, &economy, codes.len()).unwrap().unwrap();
    let only: Option<Vec<String>> =
        std::env::var("DIAG_ONLY").ok().map(|s| s.split(',').map(str::to_owned).collect());
    let variants = [
        ("cell", Levels { deaths: false, births: false, exits: false }),
        ("D", Levels { deaths: true, births: false, exits: false }),
        ("DB", Levels { deaths: true, births: true, exits: false }),
        ("DBX", Levels { deaths: true, births: true, exits: true }),
    ];
    println!("place persons | float y1 y2 y3 end | variant y1 y2 y3 births end ...");
    for (c, code) in codes.iter().enumerate() {
        if only.as_ref().is_some_and(|o| !o.contains(code)) {
            continue;
        }
        let mut cells = Vec::new();
        for (p, country) in province_country.iter().enumerate() {
            if country == code {
                cells.extend_from_slice(&t.cohorts[p * PACK_CELLS..(p + 1) * PACK_CELLS]);
            }
        }
        if cells.iter().sum::<u64>() == 0 {
            continue;
        }
        let scales: &[u64] = if ["MLT", "SVN", "LVA", "CYP", "LUX"].contains(&code.as_str()) {
            &[1, 4, 16, 36, 100, 300]
        } else {
            &[1]
        };
        for &k in scales {
            let cells: Vec<u64> = cells.iter().map(|&x| (x + k / 2) / k).collect();
            let persons: u64 = cells.iter().sum();
            if persons == 0 {
                continue;
            }
            let (f, _, fend) = float3(&t, c, &cells);
            let mut line = format!(
                "{code}/{k} {persons} | float {:.3} {:.3} {:.3} {fend:.0}",
                f[0], f[1], f[2]
            );
            for (name, lv) in variants {
                let (y, b, end) = emu2(&t, c, &cells, lv);
                line += &format!(" | {name} {:.3} {:.3} {:.3} {b} {end}", y[0], y[1], y[2]);
            }
            println!("{line}");
        }
    }
}

/// #1708, SDN's e0: for every country of `PARTS` and, as a control, a few with their own rows,
/// WPP's e0 as `country_tables` gives it (l and e averaged by persons) against the e0 its own
/// l and m imply, `sum_b (l_b - l_{b+1}) / m_b + l_100 e_100` (the kernel's stationary e0 of
/// rates m and exits `l_{b+1} m_b / (l_b - l_{b+1})`, bands as WPP's, infants aside). Needs the
/// pinned WPP files in the fetch cache.
#[test]
#[ignore = "diagnostic for #1708, prints only; needs WPP in the fetch cache"]
fn parts_e0_of_the_combined_tables() {
    use ceteris_pack::read::people::PARTS;
    use ceteris_pack::read::wpp::{EDGES, LIFE_TABLE, POPULATION, read_life_tables, read_population};
    let files = [LIFE_TABLE, POPULATION].map(ceteris_pack::fetch::path_of);
    if !files.iter().all(|f| f.exists()) {
        eprintln!("skipping: WPP files not in the fetch cache");
        return;
    }
    let tables = read_life_tables(&files[0], 2000).unwrap();
    let population = read_population(&files[1], 2000).unwrap();
    let implied = |t: &ceteris_pack::read::wpp::Table| -> f64 {
        let mut e = 0.0;
        for b in 0..EDGES - 1 {
            let d = t.l[b] - t.l[b + 1];
            e += if t.m[b] > 0.0 { d / t.m[b] } else { 5.0 * t.l[b] };
        }
        e + t.l[EDGES - 1] * t.e[EDGES - 1]
    };
    println!("code sex e0_table e0_implied_by_l_and_m difference");
    let mut rows: Vec<(String, Vec<String>)> = PARTS
        .iter()
        .map(|(c, p)| ((*c).to_owned(), p.iter().map(|x| (*x).to_owned()).collect()))
        .collect();
    for c in ["SDN", "SSD", "DEU", "NER", "MLT", "AIA", "NRU"] {
        rows.push((format!("{c}(own)"), vec![c.to_owned()]));
    }
    for (code, parts) in rows {
        let Ok(t) = ceteris_pack::econ::mortality::country_tables(&parts, &tables, &population)
        else {
            println!("{code}: no tables");
            continue;
        };
        for (s, t) in t.iter().enumerate() {
            let i = implied(t);
            println!("{code} {s} {:.3} {i:.3} {:+.3}", t.e[0], i - t.e[0]);
        }
    }
}
