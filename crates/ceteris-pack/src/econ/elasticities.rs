//! How strongly each country's investment follows the growth of an industry, `investment_elasticity` of `econ_countries` (ADR 0695):
//! Wurgler's (2000) estimate for his 65 countries, the mean of them for the others.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array};

/// The curated Table 2 of the paper.
pub const CONFIG: &str = include_str!("../../config/investment_elasticities.toml");
/// Its row in `config/sources.toml`.
pub const SOURCE: &str = "wurgler-2000";
/// The mean that the paper gives (Section 3.1), for a country outside its sample.
pub const MEAN: f64 = 0.429;

/// The estimates by ISO 3166 alpha-3 code.
///
/// # Errors
///
/// A file without the `elasticity` table, a key that is no code or a value that is no number.
pub fn parse(config: &str) -> Result<BTreeMap<String, f64>, String> {
    let table: toml::Table = config
        .parse()
        .map_err(|e| format!("investment elasticities: {e}"))?;
    table
        .get("elasticity")
        .and_then(toml::Value::as_table)
        .ok_or("investment elasticities: no [elasticity] table")?
        .iter()
        .map(|(code, v)| {
            let known = code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase());
            match v.as_float() {
                Some(x) if known => Ok((code.clone(), x)),
                _ => Err(format!("investment elasticities: {code} = {v}")),
            }
        })
        .collect()
}

/// The columns for the pack's `codes`.
pub fn columns(codes: &[String], estimates: &BTreeMap<String, f64>) -> Vec<(String, ArrayRef)> {
    let own: Vec<Option<f64>> = codes.iter().map(|c| estimates.get(c).copied()).collect();
    let value = own.iter().map(|x| x.unwrap_or(MEAN));
    let imputed: Vec<bool> = own.iter().map(Option::is_none).collect();
    vec![
        (
            "investment_elasticity".into(),
            Arc::new(Float64Array::from_iter_values(value)),
        ),
        (
            "investment_elasticity_imputed".into(),
            Arc::new(BooleanArray::from(imputed)),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Table 2 prints a mean of 0.429, a median of 0.344 and a standard deviation of 0.288.
    #[test]
    fn the_curated_table_has_the_papers_moments() {
        let mut x: Vec<f64> = parse(CONFIG).unwrap().into_values().collect();
        assert_eq!(x.len(), 65);
        x.sort_by(f64::total_cmp);
        assert_eq!(x[32], 0.344);
        let mean = x.iter().sum::<f64>() / 65.0;
        assert!((mean - MEAN).abs() < 0.002, "{mean}");
        let sd = (x.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / 64.0).sqrt();
        assert!((sd - 0.288).abs() < 0.002, "{sd}");
    }

    #[test]
    fn a_country_outside_the_sample_takes_the_mean() {
        let codes = ["DEU", "XXX"].map(String::from);
        let cols = columns(&codes, &parse(CONFIG).unwrap());
        let value = cols[0].1.as_any().downcast_ref::<Float64Array>().unwrap();
        let imputed = cols[1].1.as_any().downcast_ref::<BooleanArray>().unwrap();
        assert_eq!(value.values(), &[0.988, MEAN]);
        assert_eq!((imputed.value(0), imputed.value(1)), (false, true));
        assert!(parse("[elasticity]\nde = 1.0\n").is_err());
        assert!(parse("[elasticity]\nDEU = \"x\"\n").is_err());
        assert!(parse("").is_err());
    }
}
