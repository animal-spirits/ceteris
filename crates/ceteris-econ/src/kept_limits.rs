//! Block limits kept between processes (#1884). A world whose parameters are not the calibration's measures the largest gains at
//! which its rules are stable ([`crate::block::BlockMap`]), which takes minutes of processor time for each member of an ensemble.
//! Where the environment names a folder in [`FOLDER`], a measured limit is written there and read back bit for bit by the next
//! run that would measure the same.

use std::fmt::Write as _;
use std::path::PathBuf;

use ceteris_core::snapshot::{Hash, hex, state_hash};

use crate::block::{BlockMap, Limit, Point};

/// The environment variable that names the folder. Unset, nothing is kept.
pub const FOLDER: &str = "CETERIS_LIMITS";

/// The code that measures. Limits kept by other code are not read.
const MEASURED_BY: [&str; 4] = [
    include_str!("block.rs"),
    include_str!("krylov.rs"),
    include_str!("world/limits.rs"),
    include_str!("../../ceteris-trade/src/stability.rs"),
];

/// A hash of what is written to it as text.
#[derive(Default)]
struct Digest {
    so_far: Hash,
    text: Vec<u8>,
}

impl Digest {
    fn fold(&mut self) {
        self.text.extend_from_slice(&self.so_far);
        self.so_far = state_hash(&self.text);
        self.text.clear();
    }

    fn end(mut self) -> Hash {
        self.fold();
        self.so_far
    }
}

impl std::fmt::Write for Digest {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.text.extend_from_slice(s.as_bytes());
        if self.text.len() >= 1 << 20 {
            self.fold();
        }
        Ok(())
    }
}

/// The hash of `x` as its debug text, in which every number reads back to its bits.
pub(crate) fn digest(x: &impl std::fmt::Debug) -> Hash {
    let mut d = Digest::default();
    write!(d, "{x:?}").expect("writes to memory");
    d.end()
}

/// The limits of one world in the folder.
pub(crate) struct Kept {
    folder: PathBuf,
    world: Hash,
}

impl Kept {
    /// Those of the world whose inputs and parameters `digest` tells apart, on the blocks of `map` and the markets' `values`.
    pub fn new(folder: PathBuf, world: Hash, map: &BlockMap, values: &[&[f64]]) -> Self {
        let world = digest(&(MEASURED_BY, world, map.digest(), values));
        Self { folder, world }
    }

    fn file(&self, component: Limit, point: &Point) -> PathBuf {
        let name = digest(&(self.world, component, point));
        self.folder.join(format!("{}.limit", hex(&name)))
    }

    /// The limits kept under `component` at `point`; none where there are none or the file is damaged.
    pub fn read(&self, component: Limit, point: &Point) -> Option<Vec<f64>> {
        let bytes = std::fs::read(self.file(component, point)).ok()?;
        let (sum, numbers) = bytes.split_at_checked(32)?;
        let (whole, rest) = numbers.as_chunks::<8>();
        if state_hash(numbers) != *sum || !rest.is_empty() {
            return None;
        }
        Some(whole.iter().map(|b| f64::from_le_bytes(*b)).collect())
    }

    /// Keeps `limits`. A folder that can't be written leaves the next run to measure again.
    pub fn write(&self, component: Limit, point: &Point, limits: &[f64]) {
        let numbers: Vec<u8> = limits.iter().flat_map(|x| x.to_le_bytes()).collect();
        let bytes = [&state_hash(&numbers)[..], &numbers].concat();
        let file = self.file(component, point);
        // written under a name of its own and renamed, so that no other process reads half a file
        let part = file.with_extension(std::process::id().to_string());
        let written = std::fs::create_dir_all(&self.folder)
            .and_then(|()| std::fs::write(&part, bytes))
            .and_then(|()| std::fs::rename(&part, &file));
        if let Err(e) = written {
            eprintln!("{FOLDER}: {}: {e}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::EconParams;
    use ceteris_trade::TradeParams;

    /// Limits come back bit for bit, only for the same world, component and point, and not from a damaged file.
    #[test]
    fn kept_limits_come_back_bit_for_bit() {
        let folder = tempfile::tempdir().unwrap();
        let map = BlockMap::new(Vec::new());
        let of = |world: u8, value: f64| {
            Kept::new(folder.path().join("limits"), [world; 32], &map, &[&[value]])
        };
        let point = Point::of(&EconParams::default(), &TradeParams::default());
        let limits = vec![0.1 + 0.2, f64::INFINITY, -0.0, 1e-310];
        let kept = of(1, 1.0);
        assert_eq!(kept.read(Limit::Price, &point), None);
        kept.write(Limit::Price, &point, &limits);
        let bits = |x: &[f64]| x.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        let back = of(1, 1.0).read(Limit::Price, &point).unwrap();
        assert_eq!(bits(&back), bits(&limits));
        assert_eq!(kept.read(Limit::Nominal, &point), None);
        let other = Point { eta: 0.5, ..point };
        assert_eq!(kept.read(Limit::Price, &other), None);
        assert_eq!(of(2, 1.0).read(Limit::Price, &point), None);
        assert_eq!(of(1, 2.0).read(Limit::Price, &point), None);
        let file = kept.file(Limit::Price, &point);
        let mut bytes = std::fs::read(&file).unwrap();
        bytes[40] ^= 1;
        std::fs::write(&file, bytes).unwrap();
        assert_eq!(kept.read(Limit::Price, &point), None);
    }
}
