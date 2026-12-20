//! The Node inventory: the lockfile of the package manager, read per member of the project.

mod lock;
mod member;
mod npm;
mod pnpm;
mod resolution;
mod source;
mod workspaces;
mod yaml;
mod yarn_berry;
mod yarn_classic;
mod bun;

pub use source::NodeDependencySource;
pub use workspaces::patterns as workspace_patterns;
