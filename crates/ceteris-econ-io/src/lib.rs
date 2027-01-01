//! Pack reading, calibration files, run output and block tables for the economy (ADR 0865):
//! the I/O that `ceteris-econ`, the model, keeps out. The methods it adds to model types are
//! extension traits with the names they had there (ADR 0866).

#![warn(missing_docs)]

pub mod banks;
pub mod block_tables;
pub mod calibration;
pub mod catch_up;
pub mod distance;
pub mod emissions;
pub mod equilibrium;
pub mod export;
pub mod fertility_trend;
pub mod fiscal;
pub mod history;
pub mod migrants;
pub mod pack;
pub mod population;
pub mod settlement;
pub mod skills;

pub use calibration::CalibrationFiles;
pub use equilibrium::EquilibriumFile;
pub use pack::PackInputs;
