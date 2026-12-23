//! Vocabulary of the native gates: no I/O.

pub mod api_compat;
pub mod build_policy;
pub mod dependency;
pub mod gate;
pub mod license;
pub mod module_builder;
pub mod path_glob;
pub mod patterns;
pub mod process;
pub mod project;
pub mod trust;
pub mod vulnerability;

#[cfg(test)]
pub(crate) mod test_support;
pub mod secrets;
pub mod coverage;
pub mod path;
pub mod target_version;
