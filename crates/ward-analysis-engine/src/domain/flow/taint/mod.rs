//! Taint analysis over control-flow graphs: values from a source that reach a sink argument.

mod analysis;
mod bound_getters;
mod carried;
mod dispatched;
mod entry;
mod fields;
mod file;
mod guarded;
mod guarded_calls;
mod local;
mod origins;
mod returns;
mod sanitized;
mod seeds;
mod spans;
mod spec;
mod stores;
mod summary;
mod unfollowed;
pub mod uses;
mod validating;

pub use entry::TaintEntry;
pub use file::{TaintFinding, run};
pub use spec::TaintSpec;
