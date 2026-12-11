//! Native desktop app (ADR 0088): Slint panels over a wgpu map drawn into a texture.

pub mod a11y;
pub mod bench;
pub mod branches;
pub mod caches;
pub mod camera;
pub mod chunks;
pub mod clock;
pub mod commands;
pub mod comparison;
pub mod credits;
pub mod diffmap;
pub mod econ;
pub mod effects;
pub mod fan;
pub mod files;
pub mod fill;
pub mod formats;
pub mod freight;
pub mod ftl;
pub mod halt;
pub mod inspect;
pub mod labels;
pub mod log;
pub mod map;
pub mod modes;
pub mod pedia;
pub mod ramps;
pub mod session;
pub mod settings;
pub mod setup;
pub mod sim;
pub mod strings;
pub mod tokens;
pub mod web;
pub mod why;
pub mod workbench;

/// A Tracy zone over the rest of the enclosing scope with the `profile` feature; nothing
/// without it.
#[macro_export]
macro_rules! zone {
    ($name:literal) => {
        #[cfg(feature = "profile")]
        let _zone = tracy_client::span!($name);
    };
}
