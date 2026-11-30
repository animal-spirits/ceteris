//! The score table. Report-only until P9 (RFC 0314 D3): a miss is a row, never an error, and goes
//! to the owner with the table; no tolerance changes after a score is seen.

use crate::heldout::{Class, Target};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub source: String,
    pub class: Option<Class>,
    pub metric: String,
    pub tolerance: String,
    pub value: String,
    pub pass: bool,
}

impl Row {
    /// A row with the metric and tolerance pre-registered for `target`; None without an entry.
    pub fn preregistered(target: &Target, value: String, pass: bool) -> Option<Self> {
        let pre = target.prereg.as_ref()?;
        Some(Self {
            source: target.source.clone(),
            class: target.class,
            metric: pre.metric.clone(),
            tolerance: pre.tolerance.clone(),
            value,
            pass,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub rows: Vec<Row>,
}

impl Report {
    pub fn markdown(&self) -> String {
        let mut out = String::from(
            "Held-out scores, report-only until P9 (RFC 0314 D3). R rows are cross-checks, never independent passes.\n\n\
             | Source | Class | Metric | Tolerance | Value | Result |\n|---|---|---|---|---|---|\n",
        );
        for r in &self.rows {
            let class = match r.class {
                Some(Class::H) => "H",
                Some(Class::R) => "R",
                None => "-",
            };
            let result = if r.pass { "pass" } else { "miss" };
            out.push_str(&format!(
                "| {} | {class} | {} | {} | {} | {result} |\n",
                r.source, r.metric, r.tolerance, r.value
            ));
        }
        out
    }
}
