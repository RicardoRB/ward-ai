//! The incompatible changes between a baseline API and a revision of it.

mod change;
mod comparison;
mod index;
mod layout;
mod kinds;
mod members;
mod modules;
mod options;
mod ports;
mod release_tags;
mod signatures;

pub use change::ApiChange;
pub use comparison::compare;
pub use modules::{MOVED, moved, owner};
pub use layout::{main_roots, modules};
pub use options::ApiCompatOptions;
pub use ports::{ApiSurfaces, RevisionFiles, RevisionReadError, RevisionSnapshot, WorkingFiles};
pub use release_tags::highest;
