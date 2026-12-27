//! Persons by settlement class and province: a population grid summed under a grid of Degree of
//! Urbanisation codes on the same pixels (ADR 0994).

use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;

use zip::ZipArchive;

use super::geotiff::{self, Raster};
use super::population::{CellOwner, Grid, pixel_centre};

/// Rural, town and city, in the order of the model's classes.
pub const CLASSES: usize = 3;

/// The class of a GHS-SMOD level 2 code: 30 is an urban centre; 21 to 23 are suburban, semi-dense
/// and dense urban clusters; 10 to 13 are water and rural cells.
fn class(code: f64) -> Option<usize> {
    match code {
        10.0 | 11.0 | 12.0 | 13.0 => Some(0),
        21.0 | 22.0 | 23.0 => Some(1),
        30.0 => Some(2),
        _ => None,
    }
}

/// Persons `[province][class]` of `population` by the codes of `settlement`, read `block_rows`
/// rows at a time. A person on a pixel without a code lives in the country.
///
/// # Errors
///
/// Grids that are not the same pixels, and a code that is no settlement class.
pub fn province_classes(
    population: &mut impl Grid,
    settlement: &mut impl Grid,
    owner: &mut CellOwner,
    block_rows: usize,
) -> Result<Vec<[f64; CLASSES]>, String> {
    let (width, height, transform) = (
        population.width(),
        population.height(),
        population.transform(),
    );
    let other = (
        settlement.width(),
        settlement.height(),
        settlement.transform(),
    );
    // a thousandth of a pixel over the whole grid
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-3 * transform[0].abs();
    if (width, height) != (other.0, other.1)
        || !transform.iter().zip(&other.2).all(|(&a, &b)| close(a, b))
    {
        return Err(format!(
            "population grid {width} by {height} at {transform:?}, settlement grid {} by {} at {:?}",
            other.0, other.1, other.2
        ));
    }
    let (none, no_code) = (population.nodata(), settlement.nodata());
    let is = |v: f64, nodata: Option<f32>| nodata.is_some_and(|n| v == f64::from(n));
    let mut total = vec![[0.0; CLASSES]; owner.provinces()];
    for row0 in (0..height).step_by(block_rows) {
        let rows = block_rows.min(height - row0);
        let (people, codes) = (population.rows(row0, rows)?, settlement.rows(row0, rows)?);
        for (i, (&v, &code)) in people.iter().zip(&codes).enumerate() {
            let (v, code): (f64, f64) = (v.into(), code.into());
            if v.is_nan() || v <= 0.0 || is(v, none) {
                continue;
            }
            let (row, col) = (row0 + i / width, i % width);
            let c = if is(code, no_code) {
                0
            } else {
                class(code)
                    .ok_or_else(|| format!("row {row}, column {col}: settlement code {code}"))?
            };
            let (lat, lng) = pixel_centre(&transform, row, col);
            let p = owner.of_point(lat, lng)?;
            if p >= 0 {
                total[p as usize][c] += v;
            }
        }
    }
    Ok(total)
}

/// The one `.tif` member of the zip at `path`, held in memory as it is stored.
pub fn zipped(path: &Path) -> Result<Raster<Cursor<Vec<u8>>>, String> {
    let fail = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = File::open(path).map_err(|e| fail(&e))?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| fail(&e))?;
    let names: Vec<String> = zip
        .file_names()
        .map(|n| n.map(|n| n.into_owned()))
        .collect::<Result<_, _>>()
        .map_err(|e| fail(&e))?;
    let mut rasters = names.iter().filter(|n| n.ends_with(".tif"));
    let (Some(name), None) = (rasters.next(), rasters.next()) else {
        return Err(fail(&format!("not one .tif among {names:?}")));
    };
    let mut bytes = Vec::new();
    zip.by_name(name)
        .map_err(|e| fail(&e))?
        .read_to_end(&mut bytes)
        .map_err(|e| fail(&e))?;
    geotiff::from_bytes(bytes, name)
}

#[cfg(test)]
mod tests {
    use super::super::population::{Band, cell_of};
    use super::*;
    use h3o::Resolution;

    fn band(values: Vec<f64>, west: f64) -> Band {
        Band {
            width: 4,
            height: 2,
            transform: [0.01, 0.0, west, 0.0, -0.01, 0.51],
            values,
        }
    }

    #[test]
    fn persons_go_to_the_class_of_their_pixel() {
        let cell = cell_of(0.5, 0.5, Resolution::Four).unwrap();
        let mut owner = CellOwner::new([(u64::from(cell), 0)], 2).unwrap();
        let mut people = band(vec![1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 0.0, -200.0], 0.49);
        let codes = vec![10.0, 13.0, 21.0, 22.0, 23.0, 30.0, 99.0, 99.0];
        let mut sum = |codes: Vec<f64>, west: f64| {
            province_classes(&mut people, &mut band(codes, west), &mut owner, 1)
        };
        // pixels without persons may hold any code
        assert_eq!(
            sum(codes.clone(), 0.49).unwrap(),
            [[3.0, 28.0, 32.0], [0.0; 3]]
        );
        let mut bad = codes.clone();
        bad[2] = 24.0;
        let e = sum(bad, 0.49).unwrap_err();
        assert!(e.contains("row 0, column 2: settlement code 24"), "{e}");
        assert!(sum(codes, 0.5).unwrap_err().contains("settlement grid"));
    }
}
