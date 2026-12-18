//! The pass bands of the flagship gates, read from the crate's `bands.toml` (spec 15.7, #1456):
//! the one place a band is written. The Rust tests, `scripts/flagship_score.sh` and
//! `scripts/pack_validation_compare.py` all score against it.

/// The bands file, compiled in.
pub const TOML: &str = include_str!("../bands.toml");

/// One moment's pass band: `min` and `max` inclusive, `below` strict.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Lowest passing value.
    pub min: Option<f64>,
    /// Highest passing value.
    pub max: Option<f64>,
    /// Every passing value is below this.
    pub below: Option<f64>,
}

impl Band {
    /// Whether `x` passes; NaN never does.
    pub fn contains(&self, x: f64) -> bool {
        !x.is_nan()
            && self.min.is_none_or(|m| x >= m)
            && self.max.is_none_or(|m| x <= m)
            && self.below.is_none_or(|b| x < b)
    }
}

impl std::fmt::Display for Band {
    /// `[min, max]`, `>= min`, `<= max` or `< below`, the strict bound last.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut parts = Vec::new();
        match (self.min, self.max) {
            (Some(lo), Some(hi)) => parts.push(format!("[{lo}, {hi}]")),
            (Some(lo), None) => parts.push(format!(">= {lo}")),
            (None, Some(hi)) => parts.push(format!("<= {hi}")),
            (None, None) => {}
        }
        if let Some(b) = self.below {
            parts.push(format!("< {b}"));
        }
        f.write_str(&parts.join(", "))
    }
}

/// The band of moment `id` in `text`, a bands file.
pub fn parse(text: &str, id: &str) -> Result<Band, String> {
    let table: toml::Table = text.parse().map_err(|e| format!("bands file: {e}"))?;
    let t = table
        .get(id)
        .and_then(|v| v.as_table())
        .ok_or_else(|| format!("bands file: no band `{id}`"))?;
    let num = |k: &str| -> Result<Option<f64>, String> {
        t.get(k)
            .map(|v| {
                v.as_float()
                    .ok_or_else(|| format!("bands file: `{id}.{k}` is not a float"))
            })
            .transpose()
    };
    let band = Band {
        min: num("min")?,
        max: num("max")?,
        below: num("below")?,
    };
    if band.min.is_none() && band.max.is_none() && band.below.is_none() {
        return Err(format!("bands file: `{id}` has no bound"));
    }
    Ok(band)
}

/// The band of moment `id` in the crate's `bands.toml`; panics on a missing or malformed band,
/// which the crate's tests rule out.
pub fn band(id: &str) -> Band {
    parse(TOML, id).unwrap_or_else(|e| panic!("{e}"))
}
