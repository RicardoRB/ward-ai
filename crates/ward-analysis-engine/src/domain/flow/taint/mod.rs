//! Taint analysis over control-flow graphs: values from a source that reach a sink argument.

mod analysis;
mod bound_getters;
mod callers;
mod carried;
mod catalog;
mod dispatched;
mod member_lookup;
mod entry;
mod fields;
mod graph_digest;
mod file;
mod guarded;
mod guarded_calls;
mod halves;
mod local;
mod member_collections;
mod member_lookups;
mod origins;
mod overlay;
mod own_calls;
mod postings;
mod project_rule;
mod project_shared;
mod returns;
mod sanitized;
mod seeds;
mod shared;
mod spans;
mod spec;
mod stored_rounds;
mod stores;
mod summary;
mod surface;
#[cfg(test)]
mod test_graphs;
mod typed_calls;
mod unfollowed;
pub mod uses;
mod validating;

pub use catalog::GraphCatalog;
pub use entry::{Halves, TaintEntry};
pub use member_collections::slim;
pub use member_lookups::may_vouch;
pub use file::{TaintFinding, run, run_shared, run_viewed};
pub use postings::{DeclarationPostings, FileSet, SitePostings, ClosureSites};
pub use project_shared::ProjectShared;
pub use shared::{ComponentShared, FileShared};
#[cfg(any(test, feature = "verify-shared"))]
pub use shared::Alone;
pub use spec::TaintSpec;
pub use stored_rounds::RoundStore;
pub use summary::ProjectSummaries;
pub use graph_digest::BytesDigest;
pub use surface::{FileSurface, ProjectCalls};
