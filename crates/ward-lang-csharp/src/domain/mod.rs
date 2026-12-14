//! Domain layer: no I/O, depends on nothing above it.

pub mod api;
pub mod dependency;
pub mod documentation;
pub mod flow;
mod modern;
mod ordering;
pub mod scan;
pub mod scopes;
pub mod suppression;
pub mod types;
pub mod syntax;
