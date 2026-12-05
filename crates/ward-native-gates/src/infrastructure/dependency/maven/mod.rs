//! The Maven inventory: the verbose TGF tree of the whole reactor.

mod modules;
mod tgf;
mod tgf_block;
mod tool;

pub use modules::MavenModules;
pub use tool::MavenDependencySource;
