//! The held-out scorer (spec 15.3, 15.4, 15.7; RFC 0314; #246): the one library reader of the
//! sources registered `use = "validation"`, the scoring metrics, and a report that records a miss
//! without failing. Scores are report-only until P9 (RFC 0314 D3). No crate but the CLI may
//! depend on this one, so calibration cannot link a held-out reader.

pub mod heldout;
pub mod metrics;
pub mod mrio;
pub mod report;
pub mod t0;
