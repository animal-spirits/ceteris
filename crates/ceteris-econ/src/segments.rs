//! Labour market segments (`specs/pop/SPEC.md`, Skills and switching; ADRs 0105, 0519 to 0524;
//! RFC 0584): with `section.skills` a province's workers split into two skill groups, tertiary and
//! the rest, and with `section.sector_switching` into its sectors, one per good. E1 then clears a
//! wage in each segment, and workers move between the sectors of their province. State beside
//! [`EconWorld::wage`], which stays the province's mean wage.

use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::edit::EditError;
use crate::inputs::{EconInputs, N_EDU};
use crate::labour::{allocate, clearing_wage, wage_step_at};
use crate::people::People;
use crate::systems::{FARM_SPEED, MOST_LEAVE, NON_EMPLOYMENT_VALUE};
use crate::world::EconWorld;

/// Leading word of the snapshot section; no length prefix of another section reaches it.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6C02;

/// P186, the elasticity of substitution between the skill groups.
pub const SUBSTITUTION: f64 = 1.6;
/// P187, the cost of leaving a sector and the logit dispersion, in log wage, with every worker
/// choosing again each month (ADR 0523).
pub const LEAVING_COST: f64 = 3.48;
/// See [`LEAVING_COST`].
pub const DISPERSION: f64 = 0.574;
/// P188, the monthly weight of the newest wage in the expected one (ADR 0524).
pub const EXPECTATION_WEIGHT: f64 = 1.0 / 12.0;
/// P340, the part of a sector's jobless who find work in another sector each month: 16.4% of the jobless find work, the median of
/// 14 countries (Elsby, Hobijn and Sahin 2013), and 44% of those change trade (Carrillo-Tudela and Visschers 2023; RFC 0699).
pub const NEW_TRADE: f64 = 0.072;
/// P339, the part of what moves a sector's wage that is its own: how short it is of workers, against how short its province is over all
/// sectors (ADR 1268).
pub const OWN: f64 = 0.05;

/// The skill groups: the rest, and tertiary.
const LOW: usize = 0;
/// See [`LOW`].
const HIGH: usize = 1;

/// Step in log wage of a segment's labour-demand slope.
const SLOPE_STEP: f64 = 1e-6;
/// Relative difference below which wages, caps and demand count as the same in the clearing search.
const NEAR: f64 = 1e-9;
/// A wage, over the last one, at which every enterprise is at its cap.
const TINY_WAGE: f64 = 1e-6;
/// Most rounds of the clearing search over the caps that local goods set.
const CHAIN_PASSES: usize = 20;
/// Most rounds of it over a sector's premium and level of wages.
const LEVEL_PASSES: usize = 50;

/// What `section.skills` starts from (RFC 0584).
#[derive(Clone, Debug, PartialEq)]
pub struct SkillStart {
    /// Mean earnings of a tertiary worker over those of any other, by country.
    pub premium: Vec<f64>,
    /// The tertiary share of labour pay, `[country * n_goods + good]`.
    pub pay_share: Vec<f64>,
}

/// The segments of every province and what was matched to 2000. A segment is `[(i * n_sectors +
/// sector) * n_skills + skill]`, a cell of the wages, shares and expectations below.
#[derive(Clone, Debug, PartialEq)]
pub struct Segments {
    n_skills: usize,
    n_sectors: usize,
    /// Each skill's wage over the province's in 2000, `[i * n_skills + skill]`.
    base_wage: Vec<f64>,
    /// Each enterprise's workers of each skill in 2000, `[e * n_skills + skill]`.
    base: Vec<f64>,
    /// How far each sector draws workers beyond its wage, matched to its 2000 share.
    pull: Vec<f64>,
    /// Each segment's wage over the province's.
    wage: Vec<f64>,
    /// Each enterprise's workers of each skill, `[e * n_skills + skill]`.
    workers: Vec<f64>,
    /// Each sector's share of the labour supply of a skill in a province.
    share: Vec<f64>,
    /// The expected wage: a weighted mean of the log of `wage` over the 2000 one.
    expected: Vec<f64>,
    /// Labour supply by province and skill, `[i * n_skills + skill]`.
    supply: Vec<f64>,
}

/// One province's labour market as E1 finds it.
pub(crate) struct Market<'a> {
    pub province: usize,
    pub enterprises: core::ops::Range<usize>,
    /// The sector of every enterprise of the world.
    pub good: &'a [u8],
    /// The province's wage before the tick.
    pub wage: f64,
    /// The least wage at which its workers work.
    pub floor: f64,
    pub u_star: f64,
    pub expected_inflation: f64,
    pub kappa_w: f64,
    pub delta_w: f64,
    /// The trend a month that prices and pay are measured against, a log.
    pub trend: f64,
    pub c_max: f64,
    pub smooth: Option<f64>,
    pub gain_share: f64,
    pub eta: f64,
    /// By good, whether its enterprises close [`FARM_SPEED`] of their gap in place of `eta`.
    pub slow: Option<&'a [bool]>,
    /// Whether no enterprise lets more than [`MOST_LEAVE`] of its workers go in the month.
    pub slow_layoffs: bool,
    pub rule: Rule,
}

/// How wages move in E1.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Rule {
    /// By the wage rule on excess demand.
    Sticky,
    /// To the wage that clears (ADR 0089).
    Clearing,
    /// Not at all (ADR 0911).
    Held,
}

/// What the enterprises of a province want of labour.
pub(crate) struct Wants<'a> {
    /// The labour enterprise `e` wants at a price of its own for a unit.
    pub at: &'a dyn Fn(usize, f64) -> f64,
    /// The most each can use with the inputs it holds, in the order of the province.
    pub caps: &'a [f64],
    /// Labour cut to what the province's local goods allow.
    pub chained: &'a dyn Fn(Vec<f64>) -> Vec<f64>,
}

/// What E1 leaves in one province.
pub(crate) struct Cleared {
    /// The province's wage: the mean over its segments by their labour supply.
    pub wage: f64,
    /// Each segment's wage over it.
    pub relative: Vec<f64>,
    /// Workers by enterprise and skill.
    pub workers: Vec<f64>,
    /// The labour of each enterprise in the units of its production function.
    pub labour: Vec<f64>,
    /// The same without the input caps.
    pub notional: Vec<f64>,
    /// What each enterprise would want without those caps.
    pub free: Vec<f64>,
    /// Whether a wage met its clip.
    pub clipped: bool,
}

impl Segments {
    /// The segments of 2000: every province's wage bill, labour and labour supply are the ones it
    /// has without segments, and nobody has reason to change sector. `skills` splits workers by
    /// skill and `sectors` by sector.
    fn start(
        inp: &EconInputs,
        people: &People,
        edu_eff: &[f64; N_EDU],
        skills: Option<&SkillStart>,
        sectors: bool,
    ) -> Self {
        let (np, ng) = (inp.n_provinces(), inp.n_goods());
        let n_skills = if skills.is_some() { 2 } else { 1 };
        let n_sectors = if sectors { ng } else { 1 };
        let supply = supply_by_skill(inp, people, edu_eff, n_skills);
        let ent = &inp.enterprises;
        let mut base_wage = vec![1.0; np * n_skills];
        let mut base = ent.l0.clone();
        if let Some(start) = skills {
            // a tertiary worker's wage per efficiency unit over the others', from earnings a head
            let ratio = wage_ratios(inp, people, edu_eff, &start.premium);
            let mut of: Vec<Vec<usize>> = vec![Vec::new(); np];
            for (e, &i) in ent.province.iter().enumerate() {
                of[i as usize].push(e);
            }
            base = vec![0.0; ent.l0.len() * n_skills];
            for (i, of) in of.iter().enumerate() {
                let c = inp.country_of(i);
                let total = supply[i * 2] + supply[i * 2 + HIGH];
                let high = supply[i * 2 + HIGH] / total;
                let low_wage = 1.0 / (high * ratio[c] + 1.0 - high);
                let wages = [low_wage, low_wage * ratio[c]];
                base_wage[i * 2..(i + 1) * 2].copy_from_slice(&wages);
                let odds: Vec<(f64, f64)> = of
                    .iter()
                    .map(|&e| {
                        let p = start.pay_share[c * ng + usize::from(ent.good[e])];
                        (ent.l0[e], p / (1.0 - p))
                    })
                    .collect();
                let paid = balance(&odds, wages[HIGH] * high);
                for (&e, pay) in of.iter().zip(paid) {
                    base[e * 2] = (1.0 - pay) * ent.l0[e] / wages[LOW];
                    base[e * 2 + HIGH] = pay * ent.l0[e] / wages[HIGH];
                }
            }
        }
        let cell = |e: usize, k: usize| {
            let g = if sectors { usize::from(ent.good[e]) } else { 0 };
            (ent.province[e] as usize * n_sectors + g) * n_skills + k
        };
        let mut share = vec![0.0; np * n_sectors * n_skills];
        for e in 0..ent.l0.len() {
            for k in 0..n_skills {
                share[cell(e, k)] += base[e * n_skills + k];
            }
        }
        let mut pull = vec![0.0; share.len()];
        for i in 0..np {
            for k in 0..n_skills {
                let at = |s: usize| (i * n_sectors + s) * n_skills + k;
                let total: f64 = (0..n_sectors).map(|s| share[at(s)]).sum();
                if total > 0.0 {
                    let n: Vec<f64> = (0..n_sectors).map(|s| share[at(s)] / total).collect();
                    for (s, a) in pulls(&n).into_iter().enumerate() {
                        share[at(s)] = n[s];
                        pull[at(s)] = a;
                    }
                }
            }
        }
        let wage = (0..share.len())
            .map(|s| base_wage[s / (n_sectors * n_skills) * n_skills + s % n_skills])
            .collect();
        Self {
            n_skills,
            n_sectors,
            base_wage,
            workers: base.clone(),
            base,
            pull,
            wage,
            expected: vec![0.0; share.len()],
            share,
            supply,
        }
    }

    /// Whether workers differ by skill.
    pub fn by_skill(&self) -> bool {
        self.n_skills == 2
    }

    /// Whether workers differ by sector.
    pub fn by_sector(&self) -> bool {
        self.n_sectors > 1
    }

    /// The number of skill groups.
    pub fn n_skills(&self) -> usize {
        self.n_skills
    }

    /// The group of a pop with education `edu`.
    pub fn skill_of(&self, edu: u8) -> usize {
        usize::from(self.by_skill() && usize::from(edu) == N_EDU - 1)
    }

    /// The pay of enterprise `e`'s workers of skill `k` at the province wage `wage`.
    pub fn pay(&self, inp: &EconInputs, e: usize, k: usize, wage: f64) -> f64 {
        let s = self.cell(
            inp.enterprises.province[e] as usize,
            inp.enterprises.good[e],
            k,
        );
        wage * self.wage[s] * self.workers[e * self.n_skills + k]
    }

    /// The wage of skill `k` in the sector of `good` in province `i` over the province's.
    pub fn wage_of(&self, i: usize, good: u8, k: usize) -> f64 {
        self.wage[self.cell(i, good, k)]
    }

    /// The share of the workers of skill `k` in province `i` who are in the sector of `good`.
    pub fn share_of(&self, i: usize, good: u8, k: usize) -> f64 {
        self.share[self.cell(i, good, k)]
    }

    /// Labour supply of province `i` in the units of [`EconWorld::employment`]: each skill's at
    /// its wage of 2000 over the province's.
    pub fn labour_supply(&self, i: usize) -> f64 {
        (i * self.n_skills..(i + 1) * self.n_skills)
            .map(|k| self.base_wage[k] * self.supply[k])
            .sum()
    }

    /// Reads the labour supply off `people` at the start of E1.
    pub(crate) fn read(&mut self, inp: &EconInputs, people: &People, edu_eff: &[f64; N_EDU]) {
        self.supply = supply_by_skill(inp, people, edu_eff, self.n_skills);
    }

    fn cell(&self, i: usize, good: u8, k: usize) -> usize {
        let g = if self.by_sector() {
            usize::from(good)
        } else {
            0
        };
        (i * self.n_sectors + g) * self.n_skills + k
    }

    /// The cells of province `i`.
    fn cells(&self, i: usize) -> core::ops::Range<usize> {
        let n = self.n_sectors * self.n_skills;
        i * n..(i + 1) * n
    }

    /// The units of enterprise `e`'s production function, its labour of 2000.
    fn base_labour(&self, i: usize, e: usize) -> f64 {
        (0..self.n_skills)
            .map(|k| self.base_wage[i * self.n_skills + k] * self.base[e * self.n_skills + k])
            .sum()
    }

    /// Province `i`'s wages by cell.
    fn wages(&self, i: usize, wage: f64) -> Vec<f64> {
        self.wage[self.cells(i)].iter().map(|r| wage * r).collect()
    }

    /// The cells of enterprise `e` over the province's first, by skill.
    fn at(&self, m: &Market, e: usize) -> [usize; 2] {
        let first = self.cells(m.province).start;
        core::array::from_fn(|k| self.cell(m.province, m.good[e], k.min(self.n_skills - 1)) - first)
    }

    /// Enterprise `e`'s wages over those of 2000, by skill.
    fn ratios(&self, m: &Market, wage: &[f64], e: usize) -> [f64; 2] {
        let at = self.at(m, e);
        core::array::from_fn(|k| {
            let k = k.min(self.n_skills - 1);
            wage[at[k]] / (m.wage * self.base_wage[m.province * self.n_skills + k])
        })
    }

    /// What a unit of labour costs enterprise `e` at the cheapest mix of skills.
    fn cost(&self, m: &Market, wage: &[f64], e: usize) -> f64 {
        m.wage * self.unit_cost(m.province, e, self.ratios(m, wage, e))
    }

    /// `labour` by enterprise in workers of each skill, at the cheapest mix.
    fn split(&self, m: &Market, wage: &[f64], labour: &[f64]) -> Vec<f64> {
        let mix = |e| self.mix(m.province, e, self.ratios(m, wage, e));
        m.enterprises
            .clone()
            .zip(labour)
            .flat_map(|(e, &l)| mix(e).into_iter().take(self.n_skills).map(move |x| x * l))
            .collect()
    }

    /// Workers by enterprise and skill summed by cell.
    fn total(&self, m: &Market, workers: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.n_sectors * self.n_skills];
        for (e, w) in m.enterprises.clone().zip(workers.chunks(self.n_skills)) {
            for (s, x) in self.at(m, e).into_iter().zip(w) {
                out[s] += x;
            }
        }
        out
    }

    /// E1 in one province. Each enterprise buys its unit of labour at the least cost over the
    /// skills, and each segment's wage moves on that segment's own demand and supply.
    pub(crate) fn clear(&self, m: &Market, wants: &Wants) -> Cleared {
        let (i, ns) = (m.province, self.n_skills);
        let ents = m.enterprises.clone();
        let wage = self.wages(i, m.wage);
        let supply: Vec<f64> = self.share[self.cells(i)]
            .iter()
            .enumerate()
            .map(|(s, x)| x * self.supply[i * ns + s % ns])
            .collect();
        let costs =
            |wage: &[f64]| -> Vec<f64> { ents.clone().map(|e| self.cost(m, wage, e)).collect() };
        let free = |cost: &[f64]| -> Vec<f64> {
            ents.clone()
                .zip(cost)
                .map(|(e, &w)| (wants.at)(e, w))
                .collect()
        };
        let targets = |cost: &[f64]| -> Vec<f64> {
            let capped = free(cost).into_iter().zip(wants.caps);
            (wants.chained)(capped.map(|(l, &cap)| l.min(cap)).collect())
        };
        let (next, clipped) = match m.rule {
            Rule::Held => (wage.clone(), false),
            Rule::Sticky => self.stepped(m, &wage, &supply, |wage| {
                self.total(m, &self.split(m, wage, &targets(&costs(wage))))
            }),
            Rule::Clearing => {
                let mut wage = self.clearing(m, &wage, &supply, wants);
                for (s, w) in wage.iter_mut().enumerate() {
                    *w = w.max(m.floor * self.base_wage[i * ns + s % ns]);
                }
                (wage, false)
            }
        };
        // the wages the targets are set at: the last ones under the wage rule
        let set_at = if m.rule == Rule::Clearing {
            &next
        } else {
            &wage
        };
        let cost = costs(set_at);
        let hired = |wanted: &[f64]| -> Vec<f64> {
            let before = &self.workers[ents.start * ns..ents.end * ns];
            let mut wanted = wanted.to_vec();
            for (j, x) in wanted.iter_mut().enumerate() {
                if (m.slow).is_some_and(|s| s[usize::from(m.good[ents.start + j / ns])]) {
                    *x = before[j] + FARM_SPEED / m.eta * (*x - before[j]);
                } else if m.slow_layoffs {
                    *x = x.max(before[j] * (1.0 - MOST_LEAVE / m.eta));
                }
            }
            let mut out = vec![0.0; wanted.len()];
            for (s, &supply) in supply.iter().enumerate() {
                let here: Vec<usize> = ents
                    .clone()
                    .enumerate()
                    .filter(|&(_, e)| self.at(m, e)[s % ns] == s)
                    .map(|(j, _)| j * ns + s % ns)
                    .collect();
                let pick = |v: &[f64]| here.iter().map(|&j| v[j]).collect::<Vec<f64>>();
                let mut l = vec![0.0; here.len()];
                allocate(&pick(&wanted), &pick(before), m.eta, supply, &mut l);
                for (&j, l) in here.iter().zip(l) {
                    out[j] = l;
                }
            }
            out
        };
        let labour = |workers: &[f64]| -> Vec<f64> {
            ents.clone()
                .zip(workers.chunks(ns))
                .map(|(e, w)| self.labour(i, e, w))
                .collect()
        };
        let workers = hired(&self.split(m, set_at, &targets(&cost)));
        let free = free(&cost);
        let notional = labour(&hired(&self.split(m, set_at, &free)));
        let all: f64 = supply.iter().sum();
        let mean = next.iter().zip(&supply).map(|(w, s)| w * s).sum::<f64>() / all;
        Cleared {
            wage: mean,
            relative: next.iter().map(|w| w / mean).collect(),
            labour: labour(&workers),
            workers,
            free,
            notional,
            clipped,
        }
    }

    /// The wage rule on each segment's own excess `demand`, and whether a wage met its clip.
    fn stepped(
        &self,
        m: &Market,
        wage: &[f64],
        supply: &[f64],
        demand: impl Fn(&[f64]) -> Vec<f64>,
    ) -> (Vec<f64>, bool) {
        let ns = self.n_skills;
        // demand's slope along a move of all wages together and, with two skills, along one of the
        // skill premium: the larger bounds a segment's own and cross effect together
        let mut slope = vec![0.0f64; wage.len()];
        for d in 0..ns {
            let moved = |h: f64| {
                let step = |s: usize| if d == 1 && s % ns == LOW { -h } else { h };
                let wage = wage.iter().enumerate();
                demand(
                    &wage
                        .map(|(s, w)| w * libm::exp(step(s)))
                        .collect::<Vec<f64>>(),
                )
            };
            let (down, up) = (moved(-SLOPE_STEP), moved(SLOPE_STEP));
            for ((x, d), u) in slope.iter_mut().zip(down).zip(up) {
                *x = x.max((d - u).abs() / (2.0 * SLOPE_STEP));
            }
        }
        let mut clipped = false;
        let wanted = demand(wage);
        // by skill, how many more workers the whole province wants than it has, and demand's slope there
        let everywhere: Vec<[f64; 2]> = (0..ns)
            .map(|k| {
                let of = |v: &[f64]| v.iter().skip(k).step_by(ns).sum::<f64>();
                [of(&wanted) / of(supply) - 1.0, of(&slope) / of(supply)]
            })
            .collect();
        let next = wanted
            .into_iter()
            .enumerate()
            .map(|(s, d)| {
                // a segment without workers has no market: its wage follows expected prices
                let (excess, slope) = if supply[s] > 0.0 {
                    ((d - supply[s]) / supply[s], slope[s] / supply[s])
                } else {
                    (-m.u_star, 0.0)
                };
                let [excess, slope] = if self.by_sector() && supply[s] > 0.0 {
                    let mixed = |own: f64, all: f64| OWN * own + (1.0 - OWN) * all;
                    let [all, steep] = everywhere[s % ns];
                    [mixed(excess, all), mixed(slope, steep)]
                } else {
                    [excess, slope]
                };
                let kappa = if m.kappa_w * slope > 2.0 * m.gain_share {
                    2.0 * m.gain_share / slope
                } else {
                    m.kappa_w
                };
                clipped |= (kappa * (excess + m.u_star)).abs() > m.c_max;
                let pi = m.expected_inflation;
                wage_step_at(
                    wage[s], excess, m.u_star, pi, kappa, m.delta_w, m.c_max, m.smooth, m.trend,
                )
                .max(m.floor * self.base_wage[m.province * ns + s % ns])
            })
            .collect();
        (next, clipped)
    }

    /// The wage of each skill at which the demand for it is its supply less the natural rate, one
    /// sector a province. The caps that the province's local goods set are found again at the wages
    /// that result.
    fn clearing(&self, m: &Market, wage: &[f64], supply: &[f64], wants: &Wants) -> Vec<f64> {
        assert!(!self.by_sector(), "frictionless settings have no sectors");
        let mut caps = wants.caps.to_vec();
        let mut next = wage.to_vec();
        for _ in 0..CHAIN_PASSES {
            next = self.clear_at(m, wage, supply, wants, &caps);
            let wanted = self.labour_at(m, &next, wants, wants.caps);
            let fed = (wants.chained)(wanted.clone());
            let again: Vec<f64> = fed
                .iter()
                .zip(&wanted)
                .zip(wants.caps)
                .map(|((&fed, &wanted), &cap)| if fed < wanted { fed } else { cap })
                .collect();
            if again.iter().zip(&caps).all(|(&a, &b)| a == b || near(a, b)) {
                break;
            }
            caps = again;
        }
        next
    }

    /// The labour each enterprise wants at `wage`, at most `caps`.
    fn labour_at(&self, m: &Market, wage: &[f64], wants: &Wants, caps: &[f64]) -> Vec<f64> {
        m.enterprises
            .clone()
            .zip(caps)
            .map(|(e, &cap)| (wants.at)(e, self.cost(m, wage, e)).min(cap))
            .collect()
    }

    /// [`Segments::clearing`] at given caps: in turn the premium at which the enterprises want the
    /// skills in the proportion they are there, and the level at which they want them all. Where
    /// every enterprise that hires is at its cap below the supply, any lower wage would do, and
    /// the last wage stays or the highest that still fills the caps is taken (ADR 0266); where
    /// none hires the wage halves.
    fn clear_at(
        &self,
        m: &Market,
        wage: &[f64],
        supply: &[f64],
        wants: &Wants,
        caps: &[f64],
    ) -> Vec<f64> {
        let moved = |level: f64, premium: f64, wage: &[f64]| -> Vec<f64> {
            wage.iter()
                .enumerate()
                .map(|(k, w)| w * if k == HIGH { level * premium } else { level })
                .collect()
        };
        let workers = |labour: &[f64], wage: &[f64]| self.total(m, &self.split(m, wage, labour));
        let natural = (1.0 - m.u_star) * supply.iter().sum::<f64>();
        let two = supply.len() == 2 && supply.iter().all(|&s| s > 0.0);
        let mut wage = wage.to_vec();
        for _ in 0..LEVEL_PASSES {
            // the labour of each enterprise holds while the premium is sought, so the proportion
            // wanted falls from no bound to nothing in it
            let mut premium = 1.0;
            if two {
                let there = supply[HIGH] / supply[LOW];
                let held = self.labour_at(m, &wage, wants, caps);
                let wanted = |q: f64| {
                    let hired = workers(&held, &moved(1.0, q, &wage));
                    hired[HIGH] / hired[LOW]
                };
                let now = wanted(1.0);
                if now > 0.0 && now.is_finite() && !near(now, there) {
                    premium = clearing_wage(1.0, there, wanted);
                }
            }
            let at = |level: f64| {
                let w = moved(level, premium, &wage);
                workers(&self.labour_at(m, &w, wants, caps), &w)
                    .iter()
                    .sum::<f64>()
            };
            let most = at(TINY_WAGE);
            let level = if most == 0.0 {
                return moved(0.5, 1.0, &wage);
            } else if near(at(1.0), natural) {
                1.0
            } else if most > natural * (1.0 + NEAR) {
                clearing_wage(1.0, natural, at)
            } else if at(1.0) >= most * (1.0 - NEAR) {
                1.0
            } else {
                let (mut lo, mut hi) = (libm::log(TINY_WAGE), 0.0);
                for _ in 0..60 {
                    let mid = 0.5 * (lo + hi);
                    if at(libm::exp(mid)) >= most * (1.0 - NEAR) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                libm::exp(lo)
            };
            wage = moved(level, premium, &wage);
            if !two || (near(level, 1.0) && near(premium, 1.0)) {
                break;
            }
        }
        wage
    }

    /// The cost of a unit of enterprise `e`'s labour over that of 2000, at each skill's wage over
    /// its own of 2000: the CES cost function in its share form.
    fn unit_cost(&self, i: usize, e: usize, wage: [f64; 2]) -> f64 {
        if self.n_skills == 1 {
            return wage[0];
        }
        let power = 1.0 - SUBSTITUTION;
        libm::pow(
            self.pay_shares(i, e)
                .iter()
                .zip(wage)
                .filter(|(p, _)| **p > 0.0)
                .map(|(p, w)| p * libm::pow(w, power))
                .sum(),
            1.0 / power,
        )
    }

    /// Workers of each skill in a unit of enterprise `e`'s labour at those wages.
    fn mix(&self, i: usize, e: usize, wage: [f64; 2]) -> [f64; 2] {
        let l0 = self.base_labour(i, e);
        let cost = self.unit_cost(i, e, wage);
        core::array::from_fn(|k| {
            if k >= self.n_skills || self.base[e * self.n_skills + k] == 0.0 {
                0.0
            } else if self.n_skills == 1 {
                1.0
            } else {
                self.base[e * 2 + k] / l0 * libm::pow(cost / wage[k], SUBSTITUTION)
            }
        })
    }

    /// The labour of `workers` by skill in the units of enterprise `e`'s production function.
    fn labour(&self, i: usize, e: usize, workers: &[f64]) -> f64 {
        if self.n_skills == 1 {
            return workers[0];
        }
        let power = (SUBSTITUTION - 1.0) / SUBSTITUTION;
        let sum: f64 = self
            .pay_shares(i, e)
            .iter()
            .enumerate()
            .filter(|(_, p)| **p > 0.0)
            .map(|(k, p)| p * libm::pow(workers[k] / self.base[e * 2 + k], power))
            .sum();
        self.base_labour(i, e) * libm::pow(sum, 1.0 / power)
    }

    /// Each skill's share of enterprise `e`'s labour pay in 2000.
    fn pay_shares(&self, i: usize, e: usize) -> [f64; 2] {
        let l0 = self.base_labour(i, e);
        core::array::from_fn(|k| {
            if l0 > 0.0 {
                self.base_wage[i * 2 + k] * self.base[e * 2 + k] / l0
            } else {
                0.0
            }
        })
    }

    /// Takes over what E1 left in province `i`, whose enterprises are `ents`, and returns the
    /// share of each skill's labour supply in work.
    pub(crate) fn put(&mut self, i: usize, ents: core::ops::Range<usize>, c: &Cleared) -> [f64; 2] {
        let (cells, ns) = (self.cells(i), self.n_skills);
        self.wage[cells].copy_from_slice(&c.relative);
        self.workers[ents.start * ns..ents.end * ns].copy_from_slice(&c.workers);
        core::array::from_fn(|k| {
            if k >= ns || self.supply[i * ns + k] == 0.0 {
                return 0.0;
            }
            let hired: f64 = c.workers.iter().skip(k).step_by(ns).sum();
            hired / self.supply[i * ns + k]
        })
    }

    /// The share of each cell's workers whom its enterprises employ; 1 where there are none.
    pub(crate) fn in_work(&self, inp: &EconInputs) -> Vec<f64> {
        let nk = self.n_skills;
        let mut hired = vec![0.0; self.share.len()];
        let ent = &inp.enterprises;
        for (e, (&i, &good)) in ent.province.iter().zip(&ent.good).enumerate() {
            for k in 0..nk {
                hired[self.cell(i as usize, good, k)] += self.workers[e * nk + k];
            }
        }
        (hired.iter().zip(&self.share).enumerate())
            .map(|(j, (hired, share))| {
                let here = share * self.supply[j / (self.n_sectors * nk) * nk + j % nk];
                if here > 0.0 {
                    (hired / here).min(1.0)
                } else {
                    1.0
                }
            })
            .collect()
    }

    /// A month of moves between sectors on the expected wages. A worker who leaves pays
    /// [`LEAVING_COST`]; at the wages of 2000 as many leave each sector as come. Then the jobless who find work in another
    /// sector go there ([`new_trades`]).
    pub(crate) fn switch(&mut self, in_work: &[f64]) {
        let (ns, nk) = (self.n_sectors, self.n_skills);
        if ns == 1 {
            return;
        }
        let stay = 1.0 - libm::exp(-LEAVING_COST / DISPERSION);
        let idle = NON_EMPLOYMENT_VALUE;
        for i in 0..self.supply.len() / nk {
            for k in 0..nk {
                let at = |s: usize| (i * ns + s) * nk + k;
                let mut draw = vec![0.0; ns];
                for (s, b) in draw.iter_mut().enumerate() {
                    let j = at(s);
                    let earned = idle + (1.0 - idle) * in_work[j];
                    let now = libm::log(self.wage[j] / self.base_wage[i * nk + k] * earned);
                    self.expected[j] += EXPECTATION_WEIGHT * (now - self.expected[j]);
                    *b = self.pull[j] * libm::exp(self.expected[j] / DISPERSION);
                }
                let all: f64 = draw.iter().sum();
                if all == 0.0 {
                    continue;
                }
                // a worker of sector s goes to d with probability draw[d] (d = s, or exp(-cost)) / z
                let z = |s: usize| draw[s] * stay + (1.0 - stay) * all;
                let per: Vec<f64> = (0..ns).map(|s| self.share[at(s)] / z(s)).collect();
                let moving: f64 = per.iter().sum();
                let next: Vec<f64> = (0..ns)
                    .map(|d| draw[d] * (stay * per[d] + (1.0 - stay) * moving))
                    .collect();
                let total: f64 = next.iter().sum();
                let next: Vec<f64> = next.into_iter().map(|x| x / total).collect();
                let hired: Vec<f64> = (0..ns).map(|s| next[s] * in_work[at(s)]).collect();
                for (s, x) in new_trades(&next, &hired).into_iter().enumerate() {
                    self.share[at(s)] = x;
                }
            }
        }
    }

    /// The tagged section after settlement's.
    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.u32(self.n_skills as u32);
        e.u32(self.n_sectors as u32);
        for v in [
            &self.base_wage,
            &self.base,
            &self.pull,
            &self.wage,
            &self.workers,
            &self.share,
            &self.expected,
            &self.supply,
        ] {
            e.f64s(v);
        }
    }

    /// The section [`Segments::encode`] wrote, for the provinces and enterprises of `inp`.
    pub fn decode(d: &mut Decoder, inp: &EconInputs) -> Result<Self, DecodeError> {
        let misfit = || DecodeError("labour segments do not fit".into());
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("labour segments tag".into()));
        }
        let (n_skills, n_sectors) = (d.u32()? as usize, d.u32()? as usize);
        if !(1..=2).contains(&n_skills) || (n_sectors != 1 && n_sectors != inp.n_goods()) {
            return Err(misfit());
        }
        let (by_skill, by_enterprise) =
            (inp.n_provinces() * n_skills, inp.n_enterprises() * n_skills);
        let cells = by_skill * n_sectors;
        let mut column = |len: usize| {
            let v = d.f64s()?;
            if v.len() == len && v.iter().all(|x| x.is_finite()) {
                Ok(v)
            } else {
                Err(misfit())
            }
        };
        Ok(Self {
            n_skills,
            n_sectors,
            base_wage: column(by_skill)?,
            base: column(by_enterprise)?,
            pull: column(cells)?,
            wage: column(cells)?,
            workers: column(by_enterprise)?,
            share: column(cells)?,
            expected: column(cells)?,
            supply: column(by_skill)?,
        })
    }
}

/// Whether two values are the same to the clearing search.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= NEAR * b.abs()
}

/// Labour supply by province and skill, in efficiency units.
fn supply_by_skill(
    inp: &EconInputs,
    people: &People,
    edu_eff: &[f64; N_EDU],
    n_skills: usize,
) -> Vec<f64> {
    if n_skills == 1 {
        return people.supply.clone();
    }
    let mut out = vec![0.0; inp.n_provinces() * 2];
    for (k, (&i, &e)) in inp.pops.province.iter().zip(&inp.pops.edu).enumerate() {
        let e = usize::from(e);
        out[i as usize * 2 + usize::from(e == N_EDU - 1)] += edu_eff[e] * people.labour_force[k];
    }
    out
}

/// The shares of the workers by sector once [`NEW_TRADE`] of each sector's jobless have found work in another. They find it in
/// proportion to the jobs there, so that with as many jobless everywhere as many leave each sector as come (RFC 0699).
fn new_trades(share: &[f64], hired: &[f64]) -> Vec<f64> {
    let jobs: f64 = hired.iter().sum();
    if jobs <= 0.0 {
        return share.to_vec();
    }
    let idle = |(share, hired): (&f64, &f64)| NEW_TRADE * (share - hired);
    let found: f64 = share.iter().zip(hired).map(idle).sum();
    (share.iter().zip(hired))
        .map(|(share, hired)| share - idle((share, hired)) + found * hired / jobs)
        .collect()
}

/// Each country's tertiary wage over the others', an efficiency unit, at which mean earnings a
/// head have its premium.
fn wage_ratios(
    inp: &EconInputs,
    people: &People,
    edu_eff: &[f64; N_EDU],
    premium: &[f64],
) -> Vec<f64> {
    let mut low = vec![[0.0; 2]; inp.n_countries()];
    for (k, (&i, &e)) in inp.pops.province.iter().zip(&inp.pops.edu).enumerate() {
        let e = usize::from(e);
        if e < N_EDU - 1 {
            let c = &mut low[inp.country_of(i as usize)];
            c[0] += edu_eff[e] * people.labour_force[k];
            c[1] += people.labour_force[k];
        }
    }
    low.iter()
        .zip(premium)
        .map(|([units, heads], p)| {
            if *heads > 0.0 {
                p * units / heads / edu_eff[N_EDU - 1]
            } else {
                1.0
            }
        })
        .collect()
}

/// Each enterprise's tertiary pay share, from its `(labour, odds)` with every odds moved by one
/// factor, so that the province's tertiary share of pay is `target`.
fn balance(ents: &[(f64, f64)], target: f64) -> Vec<f64> {
    let at = |x: f64| ents.iter().map(move |&(_, o)| o * x / (1.0 + o * x));
    let labour: f64 = ents.iter().map(|e| e.0).sum();
    if target <= 0.0 || target >= 1.0 || labour == 0.0 {
        return vec![target.clamp(0.0, 1.0); ents.len()];
    }
    let (mut lo, mut hi) = (-60.0f64, 60.0f64);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let share: f64 = at(libm::exp(mid))
            .zip(ents)
            .map(|(p, e)| p * e.0)
            .sum::<f64>()
            / labour;
        if share < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(libm::exp(0.5 * (lo + hi))).collect()
}

/// The pull of each sector at which its share `n` of the workers stays put at equal expected
/// wages. With `a` the pulls, `A` their sum and `x = exp(-cost / dispersion)`, the logit moves
/// are in balance where `a_s (a_s (1 - x) + x A)` is in proportion to `n_s`.
fn pulls(n: &[f64]) -> Vec<f64> {
    let x = libm::exp(-LEAVING_COST / DISPERSION);
    let of = |all: f64| -> Vec<f64> {
        n.iter()
            .map(|&n| {
                let b = x * all;
                if n > 0.0 {
                    2.0 * n / (b + libm::sqrt(b * b + 4.0 * (1.0 - x) * n))
                } else {
                    0.0
                }
            })
            .collect()
    };
    let (mut lo, mut hi) = (0.0, of(0.0).iter().sum::<f64>());
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if of(mid).iter().sum::<f64>() > mid {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    of(0.5 * (lo + hi))
}

/// Switches a split of the labour market on in `w`, before its first tick: by skill or by sector,
/// beside the other if that is on already.
///
/// # Errors
///
/// The skill split without its table, and the sector split with frictionless settings: workers who
/// are slow to change sector are a friction, and wages that clear every month on them cycle.
pub fn open(w: &mut EconWorld, target: &str, skills: bool, sectors: bool) -> Result<(), EditError> {
    if sectors && w.params().frictionless {
        return Err(EditError::Excludes {
            target: target.to_owned(),
            other: "frictionless".into(),
        });
    }
    let on = w.segments.as_ref();
    let skills = skills || on.is_some_and(Segments::by_skill);
    let sectors = sectors || on.is_some_and(Segments::by_sector);
    let start = if skills {
        let table = w.inputs().skills.clone();
        Some(table.ok_or_else(|| EditError::NoTable {
            target: target.to_owned(),
            table: "econ_sector_skill".into(),
        })?)
    } else {
        None
    };
    let mut s = Segments::start(
        w.inputs(),
        &w.people,
        &w.params().edu_eff,
        start.as_deref(),
        sectors,
    );
    // a world that starts off the 2000 labour starts its segments off it alike
    for (e, workers) in s.workers.chunks_mut(s.n_skills).enumerate() {
        let l0 = w.inputs().enterprises.l0[e];
        if l0 > 0.0 {
            workers.iter_mut().for_each(|x| *x *= w.employment[e] / l0);
        }
    }
    w.segments = Some(s);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{small_world, with_skills};
    use crate::params::EconParams;

    /// Ten sectors of one province at one wage.
    fn ten(share: Vec<f64>) -> Segments {
        Segments {
            n_skills: 1,
            n_sectors: 10,
            base_wage: vec![1.0],
            base: Vec::new(),
            pull: pulls(&[0.1; 10]),
            wage: vec![1.0; 10],
            workers: Vec::new(),
            expected: vec![0.0; 10],
            share,
            supply: vec![1.0],
        }
    }

    /// The two moments of Artuc, Chaudhuri and McLaren (2010) that P187 is matched on (ADR 0523).
    #[test]
    fn workers_move_as_often_and_as_far_as_the_estimates_say() {
        let mut first = vec![0.0; 10];
        first[0] = 1.0;
        let mut s = ten(first);
        (0..12).for_each(|_| s.switch(&[1.0; 10]));
        assert!((1.0 - s.share[0] - 0.216).abs() < 2e-3, "{}", s.share[0]);
        let mut s = ten(vec![0.1; 10]);
        s.wage[0] = libm::exp(0.01);
        (0..2400).for_each(|_| s.switch(&[1.0; 10]));
        let response = libm::log(s.share[0] / s.share[1]) / 0.01;
        assert!((response - 3.45).abs() < 0.02, "{response}");
    }

    /// Unequal sectors, one of them empty, keep their workers at the wages of 2000.
    #[test]
    fn nobody_moves_at_the_wages_of_2000() {
        let n = [0.6, 0.25, 0.1499, 0.0001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut s = ten(n.to_vec());
        s.pull = pulls(&n);
        (0..240).for_each(|_| s.switch(&[1.0; 10]));
        for (now, was) in s.share.iter().zip(n) {
            assert!((now - was).abs() < 1e-12, "{now} {was}");
        }
        s.wage[0] = 0.9;
        s.switch(&[1.0; 10]);
        assert!(s.share[0] < 0.6 && s.share[1] > 0.25);
        assert!((s.share.iter().sum::<f64>() - 1.0).abs() < 1e-15);
        assert_eq!(s.share[9], 0.0);
    }

    /// Where half the workers of a sector have no job and pay is the same everywhere, workers leave it, and where jobs are as scarce
    /// in every sector nobody has reason to.
    #[test]
    fn workers_leave_where_jobs_are_missing() {
        let mut s = ten(vec![0.1; 10]);
        (0..60).for_each(|_| s.switch(&[0.8; 10]));
        assert!(s.share.iter().all(|x| (x - 0.1).abs() < 1e-12));
        let mut in_work = [0.95; 10];
        in_work[0] = 0.5;
        (0..60).for_each(|_| s.switch(&in_work));
        assert!(s.share[0] < 0.07, "{}", s.share[0]);
    }

    /// Jobless workers take the jobs that there are: a sector with half its workers idle loses them within years, and
    /// sectors with as many jobless each keep their workers (RFC 0699).
    #[test]
    fn the_jobless_take_work_in_other_sectors() {
        let even = [0.3, 0.7];
        let kept = new_trades(&even, &even.map(|x| x * 0.9));
        assert!(kept.iter().zip(even).all(|(a, b)| (a - b).abs() < 1e-15));
        // 15 jobs for 30 workers in one sector, and as many jobs as workers in the other
        let mut share = vec![0.3, 0.7];
        let mut months = 0;
        while share[0] > 0.2 {
            share = new_trades(&share, &[0.15, share[1]]);
            assert!((share.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            months += 1;
        }
        assert!((12..36).contains(&months), "{months}");
    }

    fn started() -> (EconInputs, Segments) {
        let inp = with_skills(small_world());
        let edu_eff = EconParams::default().edu_eff;
        let people = People::fixed(&inp, &edu_eff);
        let s = Segments::start(&inp, &people, &edu_eff, inp.skills.as_deref(), true);
        (inp, s)
    }

    /// Each province hires both groups in the proportion they live there, and a good that pays its
    /// graduates a larger share in the table does so in every province.
    #[test]
    fn the_start_meets_the_workers_and_the_pay_shares() {
        let (inp, s) = started();
        for i in 0..inp.n_provinces() {
            let ents =
                || (0..inp.n_enterprises()).filter(|&e| inp.enterprises.province[e] as usize == i);
            let rate = 1.0 - inp.countries.u_star[inp.country_of(i)];
            for k in 0..2 {
                let hired: f64 = ents().map(|e| s.base[e * 2 + k]).sum();
                let there = s.supply[i * 2 + k];
                assert!((hired / there - rate).abs() < 1e-9, "{hired} {there}");
            }
            let mut by_good: Vec<(u8, f64)> = ents()
                .filter(|&e| inp.enterprises.l0[e] > 0.0)
                .map(|e| (inp.enterprises.good[e], s.pay_shares(i, e)[HIGH]))
                .collect();
            by_good.sort_by_key(|x| x.0);
            assert!(by_good.windows(2).all(|w| w[0].1 < w[1].1), "{by_good:?}");
        }
    }

    /// At the cheapest mix a unit of labour takes workers who cost what the unit does and make one
    /// unit, and a dearer skill is used less.
    #[test]
    fn the_cheapest_mix_costs_a_unit_and_makes_a_unit() {
        let (inp, s) = started();
        for e in 0..inp.n_enterprises() {
            let i = inp.enterprises.province[e] as usize;
            if inp.enterprises.l0[e] == 0.0 {
                continue;
            }
            let wage = [0.9, 1.3];
            let mix = s.mix(i, e, wage);
            let paid: f64 = (0..2)
                .map(|k| mix[k] * wage[k] * s.base_wage[i * 2 + k])
                .sum();
            assert!((paid / s.unit_cost(i, e, wage) - 1.0).abs() < 1e-12);
            assert!((s.labour(i, e, &mix) - 1.0).abs() < 1e-12);
            let even = s.mix(i, e, [1.0, 1.0]);
            let ratio = (mix[HIGH] / mix[LOW]) / (even[HIGH] / even[LOW]);
            assert!((libm::log(ratio) / libm::log(1.3 / 0.9) + SUBSTITUTION).abs() < 1e-9);
        }
    }
}
