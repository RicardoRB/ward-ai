//! Domain layer: no I/O, depends on nothing above it.

pub mod api;
pub mod dependency;
pub mod documentation;
pub mod flow;
mod idioms;
mod modern;
mod ordering;
pub mod scan;
pub mod scopes;
pub mod suppression;
pub mod syntax;
pub mod typed;
pub mod types;
