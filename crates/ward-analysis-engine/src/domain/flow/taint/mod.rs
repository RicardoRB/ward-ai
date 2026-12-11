//! Taint analysis over control-flow graphs: values from a source that reach a sink argument.

mod analysis;
mod bound_getters;
mod carried;
mod catalog;
mod dispatched;
mod entry;
mod fields;
mod file;
mod guarded;
mod guarded_calls;
mod local;
mod member_collections;
mod member_lookups;
mod origins;
mod overlay;
mod returns;
mod sanitized;
mod seeds;
mod shared;
mod spans;
mod spec;
mod stores;
mod summary;
mod surface;
mod typed_calls;
mod unfollowed;
pub mod uses;
mod validating;

pub use catalog::GraphCatalog;
pub use entry::TaintEntry;
pub use member_lookups::may_vouch;
pub use file::{TaintFinding, run, run_shared, run_viewed};
pub use shared::{ComponentShared, FileShared};
pub use spec::TaintSpec;
pub use summary::ProjectSummaries;
pub use surface::{FileSurface, ProjectCalls};
