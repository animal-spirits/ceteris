//! What the rest of world's rates of the population tables are weighted by (RFC 0663): the people that each rate acts on, so
//! that its births, schooling and households are the sums of its members'.

use super::{Col, Table};
use crate::econ::progression::{ENTRY, STEPS};
use crate::read::people::COHORT_EDU;
use crate::read::wpp::BANDS;

/// Persons of each country by sex, band and education.
pub type People = Vec<[[[f64; COHORT_EDU]; BANDS]; 2]>;

/// Bands of ages 15 to 49.
const FERTILE: std::ops::Range<usize> = 3..10;

/// [`People`] of `nc` countries from `econ_cohorts`, province p in country `country[p]`.
pub fn people(cohorts: &Table, country: &[Option<usize>], nc: usize) -> Result<People, String> {
    let mut out: People = vec![[[[0.0; COHORT_EDU]; BANDS]; 2]; nc];
    let key = |name: &str| -> Result<Vec<usize>, String> {
        let col = cohorts.col(name)?;
        (0..cohorts.rows())
            .map(|r| Ok(col.key(r)? as usize))
            .collect()
    };
    let (province, band, sex, edu) = (key("province")?, key("band")?, key("sex")?, key("edu")?);
    let persons = key("persons")?;
    for r in 0..cohorts.rows() {
        if let Some(c) = country[province[r]] {
            out[c][sex[r]][band[r]][edu[r]] += persons[r] as f64;
        }
    }
    Ok(out)
}

/// `t` with the columns `names` added, `of` a row's keys.
fn with<const N: usize, const K: usize>(
    t: &Table,
    names: [String; N],
    keys: [&str; K],
    of: impl Fn(usize, [usize; K]) -> [f64; N],
) -> Result<Table, String> {
    let cols = keys.map(|k| t.col(k));
    let mut added: [Vec<f64>; N] = std::array::from_fn(|_| Vec::with_capacity(t.rows()));
    for r in 0..t.rows() {
        let mut key = [0; K];
        for (k, col) in key.iter_mut().zip(&cols) {
            *k = col.as_ref().map_err(Clone::clone)?.key(r)? as usize;
        }
        for (column, x) in added.iter_mut().zip(of(r, key)) {
            column.push(x);
        }
    }
    let mut out = Table {
        names: t.names.clone(),
        cols: t.cols.clone(),
    };
    for (name, column) in names.into_iter().zip(added) {
        out.names.push(name);
        out.cols.push(Col::F(column));
    }
    Ok(out)
}

/// `econ_fertility` with each row's women from 15 to 49 and the births they have.
pub fn fertility(t: &Table, people: &People) -> Result<Table, String> {
    let tfr = t.f64s("tfr")?;
    with(
        t,
        ["women".into(), "births".into()],
        ["country", "edu"],
        |r, [c, e]| {
            let women: f64 = FERTILE.map(|a| people[c][1][a][e]).sum();
            [women, women * tfr[r]]
        },
    )
}

/// `econ_progression` with those who can move into each level: whom the level below holds, and at the entry split, which all of
/// the band pass, the whole band.
pub fn progression(t: &Table, people: &People) -> Result<Table, String> {
    let names: [String; STEPS] = std::array::from_fn(|k| format!("from_{}", k + 1));
    with(t, names, ["country", "sex", "band"], |_, [c, s, a]| {
        let levels = &people[c][s][a];
        std::array::from_fn(|k| {
            if a == ENTRY {
                levels.iter().sum()
            } else {
                levels[k]
            }
        })
    })
}

/// `econ_headship` with each row's persons.
pub fn headship(t: &Table, people: &People) -> Result<Table, String> {
    with(
        t,
        ["persons".into()],
        ["country", "sex", "band"],
        |_, [c, s, a]| [people[c][s][a].iter().sum()],
    )
}

/// `econ_fertility_trend` with each country's persons, none where it has no figures.
pub fn fertility_trend(t: &Table, people: &People) -> Result<Table, String> {
    let known = t.f64s("now")?;
    with(t, ["persons".into()], ["country"], |r, [c]| {
        let all: f64 = people[c].iter().flatten().flatten().sum();
        [if known[r] > 0.0 { all } else { 0.0 }]
    })
}

/// `t` without its last `n` columns.
pub fn without(mut t: Table, n: usize) -> Table {
    let left = t.names.len() - n;
    t.names.truncate(left);
    t.cols.truncate(left);
    t
}
