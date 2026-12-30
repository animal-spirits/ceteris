//! `econ_settlement` (RFC 0581): each province's persons in rural areas, towns and cities at the
//! origin, and as they were spread five years before.

use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, UInt8Array, UInt32Array};

use crate::cache::Cache;
use crate::raster::geotiff;
use crate::raster::population::{BLOCK_ROWS, CellOwner};
use crate::raster::settlement::{CLASSES, province_classes};

/// The written table.
pub const TABLE: &str = "econ_settlement.arrow";

/// Years between the epochs of the settlement layers.
pub const STEP: i64 = 5;

/// Persons by class.
pub type Classes = [f64; CLASSES];

/// The population and the settlement layer of the epoch `year`, on one grid of 30 arc seconds.
pub fn layers(year: i64) -> [String; 2] {
    let name = |layer, version| format!("GHS_{layer}_E{year}_GLOBE_R2023A_4326_30ss_{version}.tif");
    [name("POP", "V1_0"), name("SMOD", "V2_0")]
}

/// Persons `[province][class]` at the last epoch up to `year` and at the one before it. `None`
/// where a layer is not cached (ADR 0983's rule for a table without its files).
///
/// # Errors
///
/// A layer that cannot be read, or two layers on different grids.
pub fn load(
    cache: &Cache,
    owner: &mut CellOwner,
    year: i64,
) -> Result<Option<[Vec<Classes>; 2]>, String> {
    let epoch = year - year.rem_euclid(STEP);
    let names = [layers(epoch), layers(epoch - STEP)];
    let names: Vec<&str> = names.iter().flatten().map(String::as_str).collect();
    let Some(paths) = cache.open_together(&names)? else {
        return Ok(None);
    };
    let mut at = |i: usize| {
        let (mut people, mut codes) = (
            geotiff::open(&paths[2 * i])?,
            geotiff::open(&paths[2 * i + 1])?,
        );
        province_classes(&mut people, &mut codes, owner, BLOCK_ROWS)
    };
    Ok(Some([at(0)?, at(1)?]))
}

/// Rows by (province, class): the `population` of the pack's provinces in the class shares of
/// `now`, and in those of `before`. A province the layers have nobody in is rural, and one they
/// have nobody in five years before keeps its shares.
pub fn rows(population: &[f64], [now, before]: &[Vec<Classes>; 2]) -> (Vec<[Classes; 2]>, String) {
    let shares = |c: &Classes| {
        let all: f64 = c.iter().sum();
        (all > 0.0).then(|| c.map(|x| x / all))
    };
    let mut empty = 0;
    let rows: Vec<[Classes; 2]> = population
        .iter()
        .zip(now.iter().zip(before))
        .map(|(&n, (now, before))| {
            let now = shares(now).unwrap_or_else(|| {
                empty += 1;
                [1.0, 0.0, 0.0]
            });
            [now, shares(before).unwrap_or(now)].map(|s| s.map(|x| x * n))
        })
        .collect();
    let share = |k: usize| {
        let of = |c: usize| rows.iter().map(|r| r[k][c]).sum::<f64>();
        let all: f64 = (0..CLASSES).map(of).sum();
        [0, 1, 2].map(|c| 100.0 * of(c) / all)
    };
    let ([r, t, c], [r0, t0, c0]) = (share(0), share(1));
    let report = format!(
        "settlement: {r:.1}% of persons in the country, {t:.1}% in towns, {c:.1}% in cities, from \
         {r0:.1}, {t0:.1} and {c0:.1} five years before; {empty} provinces without persons in the \
         layers, rural"
    );
    (rows, report)
}

/// The table's columns, by province and then class.
pub fn columns(rows: &[[Classes; 2]]) -> Vec<(String, ArrayRef)> {
    let n = rows.len();
    let province = (0..n * CLASSES).map(|i| (i / CLASSES) as u32);
    let class = (0..n * CLASSES).map(|i| (i % CLASSES) as u8);
    let persons = |k: usize| -> ArrayRef {
        Arc::new(Float64Array::from_iter_values(
            rows.iter().flat_map(|r| r[k]),
        ))
    };
    vec![
        (
            "province".into(),
            Arc::new(UInt32Array::from_iter_values(province)),
        ),
        (
            "class".into(),
            Arc::new(UInt8Array::from_iter_values(class)),
        ),
        ("persons".into(), persons(0)),
        ("persons_before".into(), persons(1)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provinces_take_the_layers_shares_of_their_own_persons() {
        let now = vec![[5.0, 3.0, 2.0], [0.0; 3], [1.0, 1.0, 0.0]];
        let before = vec![[12.0, 4.0, 4.0], [7.0, 0.0, 0.0], [0.0; 3]];
        let (r, report) = rows(&[100.0, 40.0, 10.0], &[now, before]);
        assert_eq!(r[0], [[50.0, 30.0, 20.0], [60.0, 20.0, 20.0]]);
        assert_eq!(r[1], [[40.0, 0.0, 0.0], [40.0, 0.0, 0.0]]);
        assert_eq!(r[2], [[5.0, 5.0, 0.0], [5.0, 5.0, 0.0]]);
        assert!(report.contains("; 1 provinces without"), "{report}");
        let c = columns(&r);
        assert!(c.iter().all(|x| x.1.len() == 9));
        assert_eq!(
            layers(2000)[1],
            "GHS_SMOD_E2000_GLOBE_R2023A_4326_30ss_V2_0.tif"
        );
    }
}
