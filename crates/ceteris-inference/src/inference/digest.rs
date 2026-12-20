//! SHA-256 of a result's floats, bit for bit, so a reproduced result is checked exactly.

use sha2::{Digest, Sha256};

/// Hex SHA-256 of `parts`, each prefixed with its length so the split is part of the hash.
pub fn digest(parts: &[&[f64]]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        for v in *p {
            h.update(v.to_bits().to_le_bytes());
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
