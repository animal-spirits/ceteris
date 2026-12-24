//! The rest of world's mortality tables (RFC 0547 D3, ADR 0897): built by the pack builder's
//! own functions from its members' summed 2000 cohorts and, per band and sex, their national
//! monthly risks weighted by their persons, so its 2000 deaths equal the sum of its members'.
//! Kept countries keep their rows.
//!
//! A member's national risk in a band is what its own tables give its own cohorts there: the
//! education mix's risk, equal to its national table's within ADR 0898's tolerance, as the
//! kernel applies it. The rest of world's national table is the survivorship of the combined
//! risks, its e100 the open band's combined risk read back as a life-table rate, and its e at
//! each edge the person-years of that table over its survivors (the trapezoid to 100 and
//! `l_100 e100`, the rule of the builder's e15). Its `rate_gap` has no WPP rows to compare with:
//! it is the largest of its members' (ADR 0958), a bound on its own gap, since its death rates
//! and the members' WPP rates are both person-weighted means of theirs.
//!
//! Its life-table flows (RFC 0556) keep its members' deaths and exits by kernel age group the
//! same way ([`combined_life`]), and its births are its members' summed.
//!
//! A band and sex where the rest of world has no persons has no deaths to keep. Its combined risk
//! is each member's risk there at the education shares the builder gives an empty band
//! ([`mortality::shares`]), weighted by the member's persons of that sex over all bands, equally
//! if no member has any; it only shapes the table those persons would age into.

use crate::econ::cohorts::Country;
use crate::econ::mortality::{self, CountryMortality, GROUPS, KERNEL_GROUPS, Life, SEXES};
use crate::read::people::COHORT_EDU;
use crate::read::wpp::{BANDS, EDGES, Infant, Table as LifeTable};

/// The sex shares of births, 105 boys to 100 girls, as the kernel splits them.
const SEX_SHARE: [f64; 2] = [105.0 / 205.0, 100.0 / 205.0];

use super::{Col, Table};

/// Columns of a builder table as a subset table.
fn table(columns: Vec<(String, arrow_array::ArrayRef)>) -> Result<Table, String> {
    use arrow_array::cast::AsArray;
    use arrow_array::types::{Float64Type, UInt8Type, UInt32Type};
    use arrow_schema::DataType;
    let mut t = Table {
        names: Vec::new(),
        cols: Vec::new(),
    };
    for (name, a) in columns {
        let col = match a.data_type() {
            DataType::Float64 => Col::F(a.as_primitive::<Float64Type>().values().to_vec()),
            DataType::UInt8 => Col::U8(a.as_primitive::<UInt8Type>().values().to_vec()),
            DataType::UInt32 => Col::U32(a.as_primitive::<UInt32Type>().values().to_vec()),
            other => return Err(format!("mortality column {name} is {other}")),
        };
        t.names.push(name);
        t.cols.push(col);
    }
    Ok(t)
}

fn keys(t: &Table, name: &str) -> Result<Vec<u64>, String> {
    let col = t.col(name)?;
    (0..t.rows()).map(|r| col.key(r)).collect()
}

/// Each country's rows of `econ_mortality_standard` and `econ_mortality`, `nc` countries.
fn countries(standard: &Table, rows: &Table, nc: usize) -> Result<Vec<CountryMortality>, String> {
    if standard.index("country").is_err() {
        return Err(
            "econ_mortality_standard has no country key: the pack predates RFC 0547; rebuild it"
                .into(),
        );
    }
    let n = nc * 2 * EDGES;
    if standard.rows() != n {
        return Err(format!(
            "econ_mortality_standard: {} rows, expected {n} ({nc} countries x 2 sexes x {EDGES} \
             ages)",
            standard.rows()
        ));
    }
    let (country, sex, age) = (
        keys(standard, "country")?,
        keys(standard, "sex")?,
        keys(standard, "age")?,
    );
    for r in 0..n {
        let want = (r / (2 * EDGES), r / EDGES % 2, 5 * (r % EDGES));
        if (country[r] as usize, sex[r] as usize, age[r] as usize) != want {
            return Err(format!(
                "econ_mortality_standard: row {r} is not (country, sex, age) {want:?}"
            ));
        }
    }
    let (l, e) = (standard.f64s("l")?, standard.f64s("e")?);
    if rows.rows() != nc {
        return Err(format!(
            "econ_mortality: {} rows, expected {nc}",
            rows.rows()
        ));
    }
    let f = |name: &str| rows.f64s(name);
    let (beta, alpha, e100_male, e100_female, rate_gap) = (
        f("beta")?,
        f("alpha")?,
        f("e100_male")?,
        f("e100_female")?,
        f("rate_gap")?,
    );
    let edu = (0..4)
        .map(|k| f(&format!("alpha_edu{k}")))
        .collect::<Result<Vec<_>, _>>()?;
    let life = lives(rows, nc)?;
    Ok((0..nc)
        .map(|c| {
            let at = |v: &[f64], s: usize| -> [f64; EDGES] {
                std::array::from_fn(|i| v[(c * 2 + s) * EDGES + i])
            };
            CountryMortality {
                standard: [at(l, 0), at(l, 1)],
                e: [at(e, 0), at(e, 1)],
                beta: beta[c],
                alpha: alpha[c],
                alpha_edu: std::array::from_fn(|k| edu[k][c]),
                e100: [e100_male[c], e100_female[c]],
                rate_gap: rate_gap[c],
                life: life[c],
            }
        })
        .collect())
}

/// Each country's [`Life`] columns of `econ_mortality` (RFC 0556), refused by name for a pack
/// built before them.
fn lives(rows: &Table, nc: usize) -> Result<Vec<Life>, String> {
    let f = |name: &str| {
        rows.f64s(name).map_err(|e| {
            format!("{e}: econ_mortality has no life-table columns, the pack predates RFC 0556; rebuild it")
        })
    };
    let mut out = vec![
        Life {
            factor: [[0.0; KERNEL_GROUPS]; 2],
            exit: [[0.0; GROUPS]; 2],
            infant: [Infant {
                m0: 0.0,
                l1: 0.0,
                big_l0: 0.0,
                m1: 0.0,
                big_l1: 0.0,
            }; 2],
            births: 0.0,
        };
        nc
    ];
    for (s, sex) in SEXES.iter().enumerate() {
        for g in 0..KERNEL_GROUPS {
            let factor = f(&format!("m_over_h_{sex}_{g}"))?;
            for c in 0..nc {
                out[c].factor[s][g] = factor[c];
            }
        }
        for g in 0..GROUPS {
            let exit = f(&format!("exit_{sex}_{g}"))?;
            for c in 0..nc {
                out[c].exit[s][g] = exit[c];
            }
        }
        let infant = [
            f(&format!("m0_{sex}"))?,
            f(&format!("l1_{sex}"))?,
            f(&format!("big_l0_{sex}"))?,
            f(&format!("m1_{sex}"))?,
            f(&format!("big_l1_{sex}"))?,
        ];
        for (c, o) in out.iter_mut().enumerate() {
            o.infant[s] = Infant {
                m0: infant[0][c],
                l1: infant[1][c],
                big_l0: infant[2][c],
                m1: infant[3][c],
                big_l1: infant[4][c],
            };
        }
    }
    for (o, &b) in out.iter_mut().zip(f("births")?) {
        o.births = b;
    }
    Ok(out)
}

/// The rest of world's [`Life`] from its `members` (RFC 0556): births summed; the rows of ages
/// 0 and 1 weighted by each member's births, so the rest of world's start of age 0 (births
/// times `L_0`) is its members' summed; and by sex and group the members' annual death rates
/// (each one's factor times the hazard of its band's monthly risk, `q_member`) and exit rates,
/// weighted by their persons in the group (age 0 and ages 1 to 4 split as the run's start
/// splits band 0, ADR 0919), else by their persons of that sex, else equally. The factor is
/// the combined rate over the hazard of the rest of world's own band risk `q`, so its deaths
/// in each group are its members' summed.
fn combined_life(
    input: &[CountryMortality],
    by_country: &[Country],
    members: &[usize],
    q_member: &dyn Fn(usize, usize, usize) -> f64,
    q: &[[f64; EDGES]; 2],
) -> Life {
    let births: f64 = members.iter().map(|&c| input[c].life.births).sum();
    let mut infant = [Infant {
        m0: 0.0,
        l1: 0.0,
        big_l0: 0.0,
        m1: 0.0,
        big_l1: 0.0,
    }; 2];
    for (s, o) in infant.iter_mut().enumerate() {
        for &c in members {
            let w = if births > 0.0 {
                input[c].life.births / births
            } else {
                1.0 / members.len() as f64
            };
            let r = &input[c].life.infant[s];
            o.m0 += w * r.m0;
            o.l1 += w * r.l1;
            o.big_l0 += w * r.big_l0;
            o.m1 += w * r.m1;
            o.big_l1 += w * r.big_l1;
        }
    }
    let mut life = Life {
        factor: [[1.0; KERNEL_GROUPS]; 2],
        exit: [[0.0; GROUPS]; 2],
        infant,
        births,
    };
    for s in 0..2 {
        // (persons in the group, persons of the sex) by member
        let weights: Vec<([f64; KERNEL_GROUPS], f64)> = members
            .iter()
            .map(|&c| {
                let n = &by_country[c].counts[s];
                let band = |b: usize| n[b].iter().sum::<u64>() as f64;
                let under_5 = band(0);
                let start = SEX_SHARE[s] * input[c].life.births * input[c].life.infant[s].big_l0;
                let age_0 = if under_5 > 0.0 {
                    start.min(under_5)
                } else {
                    0.0
                };
                let groups = std::array::from_fn(|g| match g {
                    0 => age_0,
                    1 => under_5 - age_0,
                    _ => band(g - 1),
                });
                (groups, n.iter().flatten().sum::<u64>() as f64)
            })
            .collect();
        for g in 0..KERNEL_GROUPS {
            let band = g.saturating_sub(1);
            let in_group: f64 = weights.iter().map(|w| w.0[g]).sum();
            let of_sex: f64 = weights.iter().map(|w| w.1).sum();
            let w = |k: usize| {
                if in_group > 0.0 {
                    weights[k].0[g] / in_group
                } else if of_sex > 0.0 {
                    weights[k].1 / of_sex
                } else {
                    1.0 / members.len() as f64
                }
            };
            let (mut rate, mut exit) = (0.0, 0.0);
            for (k, &c) in members.iter().enumerate() {
                let h = -12.0 * libm::log1p(-q_member(c, s, band));
                rate += w(k) * input[c].life.factor[s][g] * h;
                if g < GROUPS {
                    exit += w(k) * input[c].life.exit[s][g];
                }
            }
            let h = -12.0 * libm::log1p(-q[s][band]);
            life.factor[s][g] = if h > 0.0 { rate / h } else { 1.0 };
            if g < GROUPS {
                life.exit[s][g] = exit;
            }
        }
    }
    life
}

/// Persons by country, sex, band and education of `econ_cohorts`, each province in the country
/// `province_country` gives it.
fn cohorts_by_country(
    cohorts: &Table,
    province_country: &[Option<usize>],
    nc: usize,
) -> Result<Vec<Country>, String> {
    let mut out = vec![
        Country {
            counts: [[[0; COHORT_EDU]; BANDS]; 2],
            donor: None,
        };
        nc
    ];
    let (province, band, sex, edu) = (
        keys(cohorts, "province")?,
        keys(cohorts, "band")?,
        keys(cohorts, "sex")?,
        keys(cohorts, "edu")?,
    );
    let Col::U64(persons) = cohorts.col("persons")? else {
        return Err("econ_cohorts.persons is not u64".into());
    };
    for r in 0..cohorts.rows() {
        let (p, a, s, e) = (
            province[r] as usize,
            band[r] as usize,
            sex[r] as usize,
            edu[r] as usize,
        );
        if a >= BANDS || s >= 2 || e >= COHORT_EDU {
            return Err(format!("econ_cohorts: row {r} has cell ({a}, {s}, {e})"));
        }
        let Some(c) = province_country.get(p).copied().flatten() else {
            if persons[r] == 0 {
                continue;
            }
            return Err(format!(
                "econ_cohorts: pack province {p} has persons and no econ_countries country"
            ));
        };
        let cell = &mut out[c].counts[s][a][e];
        *cell = cell
            .checked_add(persons[r])
            .ok_or("econ_cohorts: persons beyond u64")?;
    }
    Ok(out)
}

/// The national tables of the combined monthly risks `q` by sex and band: l from 1 by each
/// band's survival `(1 - q)^60`, e100 from the open band's risk as a life-table rate, e at each
/// edge by the trapezoid to 100 and `l_100 e100`, and m twelve times each risk.
fn national(q: &[[f64; EDGES]; 2]) -> [LifeTable; 2] {
    q.map(|q| {
        let mut l = [1.0; EDGES];
        for a in 0..EDGES - 1 {
            l[a + 1] = l[a] * libm::pow(1.0 - q[a], 60.0);
        }
        let e100 = -1.0 / (12.0 * libm::log1p(-q[EDGES - 1]));
        let mut e = [0.0; EDGES];
        let mut years = l[EDGES - 1] * e100;
        e[EDGES - 1] = e100;
        for i in (0..EDGES - 1).rev() {
            years += 2.5 * (l[i] + l[i + 1]);
            e[i] = years / l[i];
        }
        LifeTable {
            l,
            e,
            m: q.map(mortality::band_rate),
        }
    })
}

/// `econ_mortality_standard` and `econ_mortality` of the subset: the kept countries' rows in
/// their new order (`map[c]`, old country to new), then the rest of world's (`row_index`) built
/// from its members (the countries `map` sends to it), each province of `econ_cohorts` in the
/// old country `province_country` gives it.
pub(super) fn subset(
    standard: &Table,
    rows: &Table,
    cohorts: &Table,
    province_country: &[Option<usize>],
    map: &[u32],
    row_index: u32,
) -> Result<(Table, Table), String> {
    let nc = map.len();
    let input = countries(standard, rows, nc)?;
    let by_country = cohorts_by_country(cohorts, province_country, nc)?;
    let members: Vec<usize> = (0..nc).filter(|&c| map[c] == row_index).collect();
    let mut deaths = [[0.0f64; EDGES]; 2];
    let mut persons = [[0u64; EDGES]; 2];
    let mut row_cohorts = Country {
        counts: [[[0; COHORT_EDU]; BANDS]; 2],
        donor: None,
    };
    if members.is_empty() {
        return Err("the rest of world has no member countries to build its mortality from".into());
    }
    // the fallback for a band without persons: each member's risk there at the builder's shares
    // for an empty band, weighted by its persons of that sex (`weighted`, `weight`), else equally
    // (`equal`)
    let mut weighted = [[0.0f64; EDGES]; 2];
    let mut weight = [0.0f64; 2];
    let mut equal = [[0.0f64; EDGES]; 2];
    let mut rate_gap: f64 = 0.0;
    for &c in &members {
        rate_gap = rate_gap.max(input[c].rate_gap);
        let own = &by_country[c];
        let own_shares = mortality::shares(own);
        for s in 0..2 {
            let w = own.counts[s].iter().flatten().sum::<u64>() as f64;
            weight[s] += w;
            for a in 0..EDGES {
                let r = mortality::shares_risk(&input[c], &own_shares[s][a], s, a);
                weighted[s][a] += w * r;
                equal[s][a] += r;
                let n: u64 = own.counts[s][a].iter().sum();
                if let Some(q) = mortality::mix_risk(&input[c], own, s, a) {
                    deaths[s][a] += n as f64 * q;
                }
                persons[s][a] += n;
                for e in 0..COHORT_EDU {
                    row_cohorts.counts[s][a][e] += own.counts[s][a][e];
                }
            }
        }
    }
    let mut q = [[0.0; EDGES]; 2];
    for s in 0..2 {
        for a in 0..EDGES {
            q[s][a] = if persons[s][a] > 0 {
                deaths[s][a] / persons[s][a] as f64
            } else if weight[s] > 0.0 {
                weighted[s][a] / weight[s]
            } else {
                equal[s][a] / members.len() as f64
            };
        }
    }
    let q_member = |c: usize, s: usize, a: usize| {
        mortality::mix_risk(&input[c], &by_country[c], s, a).unwrap_or_else(|| {
            mortality::shares_risk(&input[c], &mortality::shares(&by_country[c])[s][a], s, a)
        })
    };
    let life = combined_life(&input, &by_country, &members, &q_member, &q);
    let (mut row, _) = mortality::country(&national(&q), &life.infant, life.births, &row_cohorts)
        .map_err(|e| format!("rest of world mortality: {e}"))?;
    row.rate_gap = rate_gap;
    row.life = life;
    let mut out: Vec<(u32, CountryMortality)> = (0..nc)
        .filter(|&c| map[c] != row_index)
        .map(|c| (map[c], input[c].clone()))
        .collect();
    out.sort_by_key(|(k, _)| *k);
    let mut kept: Vec<CountryMortality> = out.into_iter().map(|(_, m)| m).collect();
    kept.push(row);
    Ok((
        table(mortality::columns(&kept))?,
        table(mortality::country_columns(&kept))?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Combined risks read back from the national table they build: the band's survival over
    /// 60 months and the open band's rate give the risks again.
    #[test]
    fn the_combined_table_gives_its_risks_back() {
        let q: [[f64; EDGES]; 2] = std::array::from_fn(|s| {
            std::array::from_fn(|a| 1e-4 * (1.0 + s as f64) * (a + 1) as f64)
        });
        let t = national(&q);
        for (s, (t, q)) in t.iter().zip(&q).enumerate() {
            for (a, &want) in q.iter().enumerate() {
                let back = mortality::national_risk(&t.l, t.e[EDGES - 1], a);
                assert!((back / want - 1.0).abs() < 1e-10, "sex {s} band {a}");
            }
            assert_eq!(t.l[0], 1.0);
        }
    }
}
