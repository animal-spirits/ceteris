//! The pack's two skill tables (RFC 0584; `specs/pop/SPEC.md`, Skills and switching), which
//! `section.skills` starts from.

use std::path::Path;

use ceteris_econ::segments::SkillStart;
use ceteris_geo::pack::{PackError, read_table};

use crate::population::{bounded, check_keys, k};

/// Mean earnings of tertiary workers over the others' in 2000, by country.
pub const PREMIUM: &str = "econ_skill_premium.arrow";
/// The tertiary share of labour pay in 2000, by country and good.
pub const SECTOR_SKILL: &str = "econ_sector_skill.arrow";

/// A share of 0 or 1 leaves a sector without one of the groups at any wage.
const SHARE: [f64; 2] = [1e-4, 1.0 - 1e-4];

/// Both tables of a pack of `nc` countries and `ng` goods; `None` for a pack without
/// `econ_sector_skill`.
///
/// # Errors
///
/// `econ_skill_premium` missing beside it, rows out of key order, a premium below a tenth or above
/// ten, and a share outside [`SHARE`].
pub fn read(dir: &Path, nc: usize, ng: usize) -> Result<Option<SkillStart>, PackError> {
    if !dir.join(SECTOR_SKILL).exists() {
        return Ok(None);
    }
    let t = read_table(&dir.join(SECTOR_SKILL))?;
    let name = "econ_sector_skill";
    check_keys(&t, name, &[k("country", nc), k("good", ng)])?;
    let pay_share = bounded(&t, name, "tertiary_pay", SHARE[0], SHARE[1])?;
    let t = read_table(&dir.join(PREMIUM))?;
    let name = "econ_skill_premium";
    check_keys(&t, name, &[k("country", nc)])?;
    Ok(Some(SkillStart {
        premium: bounded(&t, name, "premium", 0.1, 10.0)?,
        pay_share,
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow_array::{ArrayRef, Float64Array, RecordBatch, UInt8Array, UInt32Array};

    use super::*;

    fn write(dir: &Path, name: &str, columns: Vec<(&str, ArrayRef)>) {
        let t = RecordBatch::try_from_iter(columns).unwrap();
        let file = std::fs::File::create(dir.join(name)).unwrap();
        let mut w = arrow_ipc::writer::FileWriter::try_new(file, &t.schema()).unwrap();
        w.write(&t).unwrap();
        w.finish().unwrap();
    }

    fn shares(dir: &Path, v: [f64; 4]) {
        write(
            dir,
            SECTOR_SKILL,
            vec![
                ("country", Arc::new(UInt32Array::from(vec![0, 0, 1, 1]))),
                ("good", Arc::new(UInt8Array::from(vec![0, 1, 0, 1]))),
                ("tertiary_pay", Arc::new(Float64Array::from(v.to_vec()))),
            ],
        );
    }

    #[test]
    fn both_tables_are_read_and_checked() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        assert_eq!(read(dir, 2, 2).unwrap(), None);
        shares(dir, [0.1, 0.4, 0.2, 0.5]);
        assert!(read(dir, 2, 2).is_err(), "the premium is missing");
        write(
            dir,
            PREMIUM,
            vec![
                ("country", Arc::new(UInt32Array::from(vec![0, 1]))),
                ("premium", Arc::new(Float64Array::from(vec![1.6, 2.2]))),
            ],
        );
        assert_eq!(
            read(dir, 2, 2).unwrap(),
            Some(SkillStart {
                premium: vec![1.6, 2.2],
                pay_share: vec![0.1, 0.4, 0.2, 0.5],
            })
        );
        assert!(read(dir, 3, 2).is_err());
        shares(dir, [0.1, 0.4, 0.0, 0.5]);
        assert!(read(dir, 2, 2).is_err(), "a sector without the group");
    }
}
