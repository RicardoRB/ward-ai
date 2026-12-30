//! The dependency analysis of TypeScript and JavaScript files for the `ward` gate's cross-file
//! passes: each file is summarized by its module references and exported names, and each reference
//! is resolved to a project file as Node and TypeScript do without a type checker.
mod layout;
mod module_resolver;
mod resolver;
mod specifiers;
mod summarizer;
pub mod tsconfig_text;

pub use module_resolver::ModuleResolver;
pub use layout::{ExportEntry, NodePackage, NodeProjectLayout, NodeTsConfig};
pub use resolver::NodeResolver;
pub use specifiers::{bind_gives_any, declares_alias, index_may_be_undefined, resolve};
pub use summarizer::NodeFileSummarizer;
