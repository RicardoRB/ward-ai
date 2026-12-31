//! Domain layer: no I/O, depends on nothing above it.

pub mod api;
pub mod dependency;
pub mod excuses;
pub mod fact_lints;
pub mod flag_parameter;
pub mod flow;
pub mod lints;
mod placeholders;
pub mod scopes;
pub mod suppression;
pub mod test_code;
pub mod test_modules;
pub mod trees;
pub mod typed;
