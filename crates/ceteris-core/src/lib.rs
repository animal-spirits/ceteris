//! Core machinery for Ceteris Paribus: stable entity IDs, the system scheduler,
//! counter-based random streams, the money and goods ledger, the event log,
//! deterministic reductions, and snapshot and restore. See `specs/core/SPEC.md`.
//!
//! The feature `test-support` adds the P0 fixture (`toy`) and the flatness gate's arithmetic
//! (`flatness`), which tests, benchmarks and examples use and no run does (RFC 0507 D4).

pub mod apportion;
pub mod awake;
pub mod entity;
pub mod event;
#[cfg(feature = "test-support")]
pub mod flatness;
pub mod hazard;
pub mod invariant;
pub mod ledger;
pub mod real;
pub mod reduce;
pub mod rng;
pub mod rows;
pub mod schedule;
pub mod sim;
pub mod snapshot;
pub mod timing;
#[cfg(feature = "test-support")]
pub mod toy;
