//! The mortality standard of the 2000 population tables (RFC 0483, ADR 0718): WPP 2024's World
//! abridged life table for 2000 by sex at x = 0, 5, ..., 100.

use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, UInt8Array};

use crate::read::wpp::{EDGES, LifeTables, Table};

pub const TABLE: &str = "econ_mortality_standard.arrow";

/// The World's tables, by sex.
pub fn standard(tables: &LifeTables) -> Result<&[Table; 2], String> {
    let world = tables
        .world
        .as_ref()
        .ok_or("WPP life tables: no World table")?;
    for (s, t) in world.iter().enumerate() {
        let ok = t.l[0] == 1.0
            && t.l.windows(2).all(|p| p[1] <= p[0])
            && t.l.iter().all(|&l| l > 0.0)
            && t.e.iter().all(|&e| e.is_finite() && e > 0.0);
        if !ok {
            return Err(format!("WPP World life table, sex {s}: {t:?}"));
        }
    }
    Ok(world)
}

/// `econ_mortality_standard.arrow`: sex (0 male, 1 female), age x, l at x and e at x.
pub fn columns(standard: &[Table; 2]) -> Vec<(String, ArrayRef)> {
    let rows = || (0..2).flat_map(|s| (0..EDGES).map(move |i| (s, i)));
    vec![
        (
            "sex".into(),
            Arc::new(UInt8Array::from_iter_values(rows().map(|(s, _)| s as u8))),
        ),
        (
            "age".into(),
            Arc::new(UInt8Array::from_iter_values(
                rows().map(|(_, i)| 5 * i as u8),
            )),
        ),
        (
            "l".into(),
            Arc::new(
                rows()
                    .map(|(s, i)| standard[s].l[i])
                    .collect::<Float64Array>(),
            ),
        ),
        (
            "e".into(),
            Arc::new(
                rows()
                    .map(|(s, i)| standard[s].e[i])
                    .collect::<Float64Array>(),
            ),
        ),
    ]
}

/// One line: e0 and e15 of the standard by sex.
pub fn report(standard: &[Table; 2]) -> String {
    format!(
        "mortality standard (WPP World 2000): e0 {:.2} / {:.2}, e15 {:.2} / {:.2} (male / female)",
        standard[0].e[0], standard[1].e[0], standard[0].e[3], standard[1].e[3]
    )
}
