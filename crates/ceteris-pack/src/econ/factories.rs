//! Which statistical regions make up which provinces, and manufacturing spread over the provinces by it (#1974).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::numeric::pairwise_sum;

/// Provinces that together cover the same ground as some regions of a source.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// Region codes of the source; their values are added up.
    pub regions: Vec<String>,
    /// Pack province ids; several share the value by the weight of `place`.
    pub provinces: Vec<String>,
}

/// The province values of one country, indexed as `ids`: each group's value is shared among its provinces by `weight`, else
/// equally. Every province of the country must be in one group and every group's regions must have a value.
pub fn place(
    groups: &[Group],
    values: &BTreeMap<String, f64>,
    ids: &[&str],
    weight: &[f64],
) -> Result<Vec<f64>, String> {
    let mut out = vec![f64::NAN; ids.len()];
    for g in groups {
        let mut value = 0.0;
        for r in &g.regions {
            // a region's value added can be negative; such a region places nothing
            value += values
                .get(r)
                .ok_or_else(|| format!("no value for region {r}"))?
                .max(0.0);
        }
        let members: Vec<usize> = g
            .provinces
            .iter()
            .map(|p| {
                ids.iter()
                    .position(|i| i == p)
                    .ok_or_else(|| format!("{p} is not a province of the pack"))
            })
            .collect::<Result<_, _>>()?;
        let w: Vec<f64> = members.iter().map(|&i| weight[i]).collect();
        let total = pairwise_sum(&w);
        for (k, &i) in members.iter().enumerate() {
            if !out[i].is_nan() {
                return Err(format!("{} is in two groups", ids[i]));
            }
            out[i] = value
                * if total > 0.0 {
                    w[k] / total
                } else {
                    1.0 / members.len() as f64
                };
        }
    }
    match out.iter().position(|v| v.is_nan()) {
        Some(i) => Err(format!("{} is in no group", ids[i])),
        None => Ok(out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(regions: &[&str], provinces: &[&str]) -> Group {
        let own = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect();
        Group {
            regions: own(regions),
            provinces: own(provinces),
        }
    }

    #[test]
    fn groups_keep_the_total_and_split_by_weight() {
        let values: BTreeMap<String, f64> = [("A1", 6.0), ("A2", 1.0), ("A3", 3.0)]
            .map(|(k, v)| (k.to_owned(), v))
            .into();
        let (ids, w) = (["P1", "P2", "P3"], [1.0, 2.0, 9.0]);
        let groups = [group(&["A1"], &["P1", "P2"]), group(&["A2", "A3"], &["P3"])];
        assert_eq!(place(&groups, &values, &ids, &w).unwrap(), [2.0, 4.0, 4.0]);
        assert_eq!(
            place(&groups, &values, &ids, &[0.0, 0.0, 9.0]).unwrap(),
            [3.0, 3.0, 4.0]
        );
        let e = place(&groups[..1], &values, &ids, &w).unwrap_err();
        assert!(e.contains("P3"), "{e}");
        let e = place(&[group(&["A9"], &["P1"])], &values, &ids, &w).unwrap_err();
        assert!(e.contains("A9"), "{e}");
        let twice = [group(&["A1"], &["P1", "P2"]), group(&["A2"], &["P2", "P3"])];
        assert!(
            place(&twice, &values, &ids, &w)
                .unwrap_err()
                .contains("two groups")
        );
    }
}
