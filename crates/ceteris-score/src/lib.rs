//! The held-out scorer (spec 15.3, 15.4, 15.6, 15.7; RFC 0314; #246, #739, #741): the one library
//! reader of held-out files (sources registered `use = "validation"` and classed H or R), each
//! opened only through `files` (ADR 0796); real-time vintages and the sealed window; the scoring metrics with their Monte
//! Carlo error; the macro benchmarks and their closed-form predictive distributions (RFC 0511);
//! the Diebold-Mariano and Giacomini-White tests of a model against a benchmark (RFC 0521);
//! the ensemble forecasts of an external model, run outside the workspace (RFC 0525);
//! and a report that records a miss without failing. Scores are report-only until P9 (RFC 0314
//! D3). No crate but the CLI may depend on this one, so calibration cannot link a held-out reader.
//! No crate depends on it yet; its first dependent is the P9 scorecard command (#1486, RFC 0507
//! D6).

pub mod benchmark;
pub mod compare;
pub mod external;
pub mod files;
pub mod heldout;
pub mod metrics;
pub mod mrio;
pub mod predictive;
pub mod report;
pub mod sealed;
pub mod t0;
pub mod vintage;
