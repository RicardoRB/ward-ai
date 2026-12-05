//! The Node inventory: the lockfile of the package manager, read per member of the project.

mod lock;
mod member;
mod npm;
mod resolution;
mod source;

pub use source::NodeDependencySource;
