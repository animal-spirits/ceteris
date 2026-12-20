#![allow(clippy::disallowed_methods)]
// offline owner-side estimation: its output is shipped as pack data or reports, never recomputed by a run
//! Estimation and simulation-based inference over runs, split from `ceteris-calibrate` (#1463):
//! [`inference`], the spec 15.2 tools (emulators, history matching, ABC, NPE and their
//! diagnostics); [`face`], the V5 face-validity review; [`rho`] and [`rho_panel`], the trade
//! adjustment rates; and [`speeds`], [`speed_series`], [`speed_shocks`] and [`speed_search`],
//! the P9 Branch E2 price, wage and inventory speeds.

pub mod face;
pub mod inference;
pub mod rho;
pub mod rho_panel;
pub mod speed_search;
pub mod speed_series;
pub mod speed_shocks;
pub mod speeds;
