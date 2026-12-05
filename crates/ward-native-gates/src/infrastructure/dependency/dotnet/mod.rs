//! The .NET inventory: `packages.lock.json` or `obj/project.assets.json` of each project of the
//! solution.

mod nuget;
mod projects;
mod source;

pub use source::DotnetDependencySource;
