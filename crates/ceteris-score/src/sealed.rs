//! The sealed window (ADR 0107; PREREGISTRATION.md section 1): targets dated 2019 to 2024 are
//! read only under the sealed-gate flag, once per phase gate, and opening the gate writes a
//! changelog entry, so every sealed score is on record.

use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;

use crate::vintage::Date;

pub const SEALED: RangeInclusive<i32> = 2019..=2024;

/// The sealed-gate flag: only `SealedGate::open` makes one, and it records the opening.
#[derive(Debug, PartialEq, Eq)]
pub struct SealedGate {
    gate: String,
}

impl SealedGate {
    /// The phase gate this flag was opened for.
    pub fn gate(&self) -> &str {
        &self.gate
    }

    /// Opens the gate `gate` on `date`: inserts a `### Sealed gate` entry at the top of the
    /// Unreleased section of `changelog`, then returns the flag.
    pub fn open(changelog: &Path, gate: &str, date: Date) -> Result<Self, String> {
        if gate.trim().is_empty() || gate.contains('\n') {
            return Err("a sealed gate needs a one-line name".into());
        }
        let text =
            fs::read_to_string(changelog).map_err(|e| format!("{}: {e}", changelog.display()))?;
        let head = "## Unreleased\n";
        let at = text
            .find(head)
            .ok_or_else(|| format!("{}: no '## Unreleased' section", changelog.display()))?
            + head.len();
        let entry = format!(
            "\n### Sealed gate: {gate} ({date})\n\n- `ceteris-score` opened the sealed window \
             ({}-{}) for the {gate} gate score (ADR 0107).\n",
            SEALED.start(),
            SEALED.end()
        );
        let out = format!("{}{entry}{}", &text[..at], &text[at..]);
        fs::write(changelog, out).map_err(|e| format!("{}: {e}", changelog.display()))?;
        Ok(Self {
            gate: gate.to_owned(),
        })
    }
}

/// Refuses a target dated in the sealed window without the flag.
pub fn admit(year: i32, gate: Option<&SealedGate>) -> Result<(), String> {
    if SEALED.contains(&year) && gate.is_none() {
        return Err(format!(
            "{year} is in the sealed window {}-{}: score it only under the sealed-gate flag",
            SEALED.start(),
            SEALED.end()
        ));
    }
    Ok(())
}
