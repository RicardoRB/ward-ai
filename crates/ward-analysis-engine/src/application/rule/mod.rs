//! Loading rules and running them over units.
mod body;
mod cache;
mod catalog;
mod collector;
mod engine;
mod frontend;
mod generic;
mod matcher;
mod metadata;
mod modifiers;
mod prepared;
mod project;
mod registry;
mod rule_file;
mod trees;
mod unit_run;

pub use body::{BodyError, RuleBody};
pub use cache::CachedRun;
pub use catalog::{RuleLoad, RuleSource, load_rules, require_unique};
pub use engine::RuleEngine;
pub use frontend::FrontendSupport;
pub use generic::FORBIDDEN_NODE;
pub use matcher::DeclarativeRuleMatcher;
pub use modifiers::{ModifierTables, NoModifierTables, parse_modifier_table};
pub use registry::{BuiltCheck, CheckFactory, CheckProvider, CheckRegistry, RegistryError};
pub use rule_file::RuleFile;
