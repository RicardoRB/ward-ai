//! The Gradle inventory: `gradle.lockfile` when the project locks every configuration, otherwise
//! the resolved graph that an init script writes for each project of the build.

mod declarations;
mod lock_source;
mod lockfiles;
mod modules;
mod tool;
mod tsv;

pub use lock_source::GradleLockfileOnly;
pub use tool::GradleDependencySource;
