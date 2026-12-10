//! The Cargo inventory: `Cargo.lock` for the packages, the `Cargo.toml` of each workspace member
//! for what it declares.

mod lock;
mod manifest;
mod source;

pub use source::CargoDependencySource;
