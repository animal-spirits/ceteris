//! Foreign-owned shares and their owners of the pack countries (specs/econ/SPEC.md, Pack
//! additions; ADR 0309).
//!
//! f_c,g is the foreign-owned share of AAMNE 2000 value added of good g (goods 1 to 6) in the
//! country's economies, capped at [`F_MAX`]; the owners are the parents of the foreign-owned
//! gross output of those goods. A host outside AAMNE takes its ICIO donor's; AAMNE's rest of
//! the world as a parent (and a parent outside the pack) is spread over the pack countries
//! outside AAMNE by GDP 2000.
//!
//! What crosses the border is earned after the wear of capital (BPM6 11.45; ADR 1233), while the model's owners share the gross
//! surplus. So the share written is f_c,g less the wear's part of the gross surplus ([`Foreign::after_wear`]); that part stays
//! with the host, which replaces the capital.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, StringArray};

use super::goods::Goods;
use crate::read::ByYear;
use crate::read::aamne::{Owned, Parents, ROW, covers};

/// Cap on a foreign-owned share (ADR 0309).
pub const F_MAX: f64 = 0.8;

/// Per pack country: foreign-owned share by good, owners (summing to 1 where some share is
/// nonzero), source and whether the cap binds.
#[derive(Clone, Debug, Default)]
pub struct Foreign {
    pub share: Vec<Vec<f64>>,
    pub owners: Vec<Vec<f64>>,
    /// `aamne`, `donor` (its ICIO donor's) or `none`.
    pub source: Vec<&'static str>,
    pub capped: Vec<bool>,
    /// Per country: the wear of capital's part of the gross surplus, which its foreign owners do not get.
    pub wear: Vec<f64>,
}

impl Foreign {
    /// The foreign owners' shares of the gross surplus once `wear` of it stays with the host.
    pub fn after_wear(mut self, wear: Vec<f64>) -> Self {
        for (share, &w) in self.share.iter_mut().zip(&wear) {
            share.iter_mut().for_each(|s| *s *= 1.0 - w);
        }
        self.wear = wear;
        self
    }
}

/// The consumption of fixed capital's part of the gross surplus of each pack country in `year`, at most 1: PWT's depreciation
/// `delta` times capital over GDP, `rnna / rgdpna`, over what labour leaves, `1 - labour_share`. A country's economies (`parts`)
/// weigh by GDP; one without data takes the mean of the others' by GDP.
pub fn wear(
    codes: &[String],
    parts: &dyn Fn(&str) -> Vec<String>,
    labour_share: &dyn Fn(&str) -> Option<f64>,
    pwt: &BTreeMap<&str, BTreeMap<String, ByYear>>,
    year: i64,
) -> Result<Vec<f64>, String> {
    let at = |name: &str, e: &str| pwt.get(name)?.get(e)?.get(&year).copied();
    // wear and GDP of an economy
    let of = |e: &String| {
        let gdp = at("rgdpna", e).filter(|y| *y > 0.0)?;
        Some((at("delta", e)? * at("rnna", e)?, gdp))
    };
    let sum =
        |v: &mut dyn Iterator<Item = (f64, f64)>| v.fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    let own: Vec<(f64, f64)> = codes
        .iter()
        .map(|c| sum(&mut parts(c).iter().filter_map(of)))
        .collect();
    let world = sum(&mut own.iter().copied());
    if world.1 <= 0.0 {
        return Err(format!("no wear of capital in PWT for {year}"));
    }
    codes
        .iter()
        .zip(own)
        .map(|(c, own)| {
            let s_l = labour_share(c)
                .filter(|s| *s < 1.0)
                .ok_or_else(|| format!("{c}: no labour share for the wear of capital"))?;
            let (wear, gdp) = if own.1 > 0.0 { own } else { world };
            Ok((wear / gdp / (1.0 - s_l)).min(1.0))
        })
        .collect()
}

/// Foreign-owned shares of `economies` pooled: foreign over all value added by good, capped.
fn shares(goods: &Goods, economies: &[&str], owned: &Owned) -> (Vec<f64>, bool) {
    let n = goods.len();
    let (mut dom, mut fr) = (vec![0.0; n], vec![0.0; n]);
    for e in economies {
        let (d, f) = &owned[*e];
        for g in (0..n).filter(|&g| covers(goods, g)) {
            dom[g] += d[g];
            fr[g] += f[g];
        }
    }
    let mut capped = false;
    let share = (0..n)
        .map(|g| {
            let total = dom[g] + fr[g];
            if !covers(goods, g) || total <= 0.0 || fr[g] <= 0.0 {
                return 0.0;
            }
            let s = fr[g] / total;
            capped |= s > F_MAX;
            s.min(F_MAX)
        })
        .collect();
    (share, capped)
}

/// The foreign shares and owners of every pack country (`codes`). `parts` gives a country's
/// economies (ISO3), `donor` its ICIO donor economy, `gdp` its GDP 2000 (USD); `owned` and
/// `parents` are AAMNE's value added by ownership and foreign-owned output by parent.
pub fn foreign(
    goods: &Goods,
    codes: &[String],
    parts: &dyn Fn(&str) -> Vec<String>,
    donor: &dyn Fn(&str) -> Option<String>,
    gdp: &[f64],
    owned: &Owned,
    parents: &Parents,
) -> Result<Foreign, String> {
    let nc = codes.len();
    let hosted = |e: &str| e != ROW && owned.contains_key(e);
    let economies: Vec<Vec<String>> = codes.iter().map(|c| parts(c)).collect();
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    for (c, ps) in economies.iter().enumerate() {
        for p in ps {
            index.insert(p, c);
        }
    }
    let outside: Vec<usize> = (0..nc)
        .filter(|&c| !economies[c].iter().any(|p| hosted(p)))
        .collect();
    let outside_gdp: f64 = outside.iter().map(|&c| gdp[c]).sum();
    if outside_gdp <= 0.0 {
        return Err("no GDP outside AAMNE to spread its rest of the world over".into());
    }
    let mut out = Foreign::default();
    for (c, code) in codes.iter().enumerate() {
        let own: Vec<&str> = economies[c]
            .iter()
            .map(String::as_str)
            .filter(|p| hosted(p))
            .collect();
        let (from, source) = if !own.is_empty() {
            (own, "aamne")
        } else {
            match donor(code) {
                Some(d) if hosted(&d) => {
                    (vec![owned.get_key_value(&d).unwrap().0.as_str()], "donor")
                }
                _ => (Vec::new(), "none"),
            }
        };
        let (mut share, capped) = shares(goods, &from, owned);
        let mut owners = vec![0.0; nc];
        for e in &from {
            for (parent, &go) in parents.get(*e).into_iter().flatten() {
                let parent = parent.as_ref();
                match index.get(parent).filter(|_| parent != ROW) {
                    Some(&o) => owners[o] += go,
                    None => {
                        for &o in &outside {
                            owners[o] += go * gdp[o] / outside_gdp;
                        }
                    }
                }
            }
        }
        let total: f64 = owners.iter().sum();
        if total > 0.0 {
            owners.iter_mut().for_each(|o| *o /= total);
        } else {
            share = vec![0.0; goods.len()];
        }
        out.share.push(share);
        out.owners.push(owners);
        out.source.push(if total > 0.0 { source } else { "none" });
        out.capped.push(capped && total > 0.0);
    }
    Ok(out)
}

/// `econ_countries.arrow` columns: `foreign_0` to `foreign_9`, `owner_0` to `owner_<n-1>` (by
/// country index), `foreign_source`, `foreign_capped`, `foreign_wear`.
pub fn columns(f: &Foreign) -> Vec<(String, ArrayRef)> {
    let col = |v: Vec<f64>| -> ArrayRef { Arc::new(Float64Array::from(v)) };
    let mut out: Vec<(String, ArrayRef)> = (0..f.share.first().map_or(0, Vec::len))
        .map(|g| {
            (
                format!("foreign_{g}"),
                col(f.share.iter().map(|s| s[g]).collect()),
            )
        })
        .collect();
    for o in 0..f.owners.len() {
        out.push((
            format!("owner_{o}"),
            col(f.owners.iter().map(|w| w[o]).collect()),
        ));
    }
    out.push((
        "foreign_source".into(),
        Arc::new(StringArray::from(f.source.clone())),
    ));
    out.push((
        "foreign_capped".into(),
        Arc::new(BooleanArray::from(f.capped.clone())),
    ));
    out.push(("foreign_wear".into(), col(f.wear.clone())));
    out
}

/// Countries by source, capped, and the largest shares of goods 1 to 6 with their hosts.
pub fn report(f: &Foreign, codes: &[String]) -> String {
    let count = |s: &str| f.source.iter().filter(|&&x| x == s).count();
    let mut top: Vec<(f64, &str, usize)> = f
        .share
        .iter()
        .zip(codes)
        .flat_map(|(s, c)| s.iter().enumerate().map(move |(g, &s)| (s, c.as_str(), g)))
        .collect();
    top.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)).then(a.2.cmp(&b.2)));
    let top: Vec<String> = top
        .iter()
        .take(5)
        .map(|(s, c, g)| format!("{c} good {g} {s:.3}"))
        .collect();
    format!(
        "foreign owners (ADR 0309): {} AAMNE, {} donor, {} none, {} capped at {F_MAX}; {:.0}% to {:.0}% of a surplus stays for wear; top {}",
        count("aamne"),
        count("donor"),
        count("none"),
        f.capped.iter().filter(|&&c| c).count(),
        100.0 * f.wear.iter().copied().fold(1.0, f64::min),
        100.0 * f.wear.iter().copied().fold(0.0, f64::max),
        top.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::econ::goods::TEN;

    fn owned(rows: &[(&str, f64, f64)]) -> Owned {
        rows.iter()
            .map(|&(c, d, f)| {
                let mut a = (vec![0.0; TEN.len()], vec![0.0; TEN.len()]);
                for g in 0..TEN.len() {
                    a.0[g] = d;
                    a.1[g] = f;
                }
                (c.to_owned(), a)
            })
            .collect()
    }

    #[test]
    fn shares_owners_donors_and_the_rest_of_the_world() {
        let owned = owned(&[("AAA", 1.0, 1.0), ("BBB", 1.0, 9.0), ("ROW", 1.0, 1.0)]);
        let parents: Parents = [
            ("AAA", vec![("BBB", 3.0), ("ROW", 1.0)]),
            ("BBB", vec![("AAA", 2.0)]),
        ]
        .into_iter()
        .map(|(h, ps)| {
            (
                h.to_owned(),
                ps.into_iter().map(|(p, x)| (Arc::from(p), x)).collect(),
            )
        })
        .collect();
        let codes: Vec<String> = ["AAA", "BBB", "CCC", "DDD"].map(String::from).to_vec();
        let donor = |c: &str| (c == "CCC").then(|| "AAA".to_owned());
        let f = foreign(
            &TEN,
            &codes,
            &|c| vec![c.to_owned()],
            &donor,
            &[4.0, 4.0, 1.0, 3.0],
            &owned,
            &parents,
        )
        .unwrap();
        assert_eq!(f.source, ["aamne", "aamne", "donor", "none"]);
        assert_eq!(f.share[0][1], 0.5);
        assert_eq!(f.share[0][0], 0.0);
        assert_eq!(f.share[0][7], 0.0);
        assert_eq!(f.share[1][3], F_MAX);
        assert_eq!(f.capped, [false, true, false, false]);
        // AAA: 3 of 4 to BBB, the rest of the world's 1 to CCC and DDD by GDP 1 : 3
        assert_eq!(f.owners[0], [0.0, 0.75, 0.0625, 0.1875]);
        assert_eq!(f.owners[1], [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(f.owners[2], f.owners[0]);
        assert_eq!(f.share[3], vec![0.0; TEN.len()]);
    }

    #[test]
    fn the_wear_of_capital_stays_with_the_host() {
        let series = |rows: &[(&str, f64)]| -> BTreeMap<String, ByYear> {
            (rows.iter())
                .map(|&(e, v)| (e.to_owned(), [(2000, v)].into_iter().collect()))
                .collect()
        };
        // AAA wears out 0.05 of 3 years' output, and BBB with two economies 0.1 of 2 and 0.04 of 1
        let pwt: BTreeMap<&str, BTreeMap<String, ByYear>> = [
            (
                "delta",
                series(&[("AAA", 0.05), ("BBB", 0.1), ("BB2", 0.04)]),
            ),
            (
                "rnna",
                series(&[("AAA", 30.0), ("BBB", 20.0), ("BB2", 30.0)]),
            ),
            (
                "rgdpna",
                series(&[("AAA", 10.0), ("BBB", 10.0), ("BB2", 30.0)]),
            ),
        ]
        .into_iter()
        .collect();
        let codes: Vec<String> = ["AAA", "BBB", "CCC"].map(String::from).to_vec();
        let parts = |c: &str| match c {
            "BBB" => vec!["BBB".to_owned(), "BB2".to_owned()],
            _ => vec![c.to_owned()],
        };
        let labour = |c: &str| Some(if c == "AAA" { 0.6 } else { 0.5 });
        let wear = wear(&codes, &parts, &labour, &pwt, 2000).unwrap();
        // CCC has no data and takes the world's 4.7 of 50
        for (got, want) in wear.iter().zip([0.375, 3.2 / 40.0 / 0.5, 4.7 / 50.0 / 0.5]) {
            assert!((got - want).abs() < 1e-12, "{got} against {want}");
        }
        let f = Foreign {
            share: vec![vec![0.4; TEN.len()]; 3],
            ..Foreign::default()
        };
        let f = f.after_wear(wear);
        assert!((f.share[0][1] - 0.25).abs() < 1e-12);
        assert_eq!(f.wear.len(), 3);
    }
}
