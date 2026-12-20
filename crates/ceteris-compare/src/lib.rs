//! The tariff experiment against the reference equilibrium (design 14.7): [`comparison`] holds
//! the outcomes, the agreement test and the settled horizon, and [`compare`] runs a branch against
//! the reference, the one path `ceteris explain --reference` and the app share. Split from
//! `ceteris-calibrate` so the app depends on these types alone (#1463).

#![warn(missing_docs)]

pub mod compare;
pub mod comparison;
