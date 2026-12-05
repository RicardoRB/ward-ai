//! The generic checks a declarative rule body selects with `check = "<kind>"`.

mod declaration;
mod flow_checks;
mod forbidden_node;
mod identifier_pattern;
mod measured;
mod metric;
mod modifier;
mod node_filter;
mod rule_check;
mod scoped;
mod sources;
mod taint;
mod text_match;
mod views;
mod walk;

pub use flow_checks::{UnreachableCodeCheck, UnusedAssignmentCheck};
pub use forbidden_node::{Condition, ForbiddenNodeCheck, Implicit, Position};
pub use identifier_pattern::{IdentifierPatternCheck, NameSite, first_descendant};
pub use measured::{CountCheck, DepthCheck};
pub use metric::MetricCheck;
pub use modifier::ModifierTable;
pub use node_filter::{Narrowing, NodeFilter, selects};
pub use rule_check::{ProjectCheck, RuleCheck};
pub use scoped::{UndefinedNameCheck, UnusedBindingCheck, UnusedBindings};
pub use sources::Sources;
pub use taint::TaintCheck;
pub use text_match::{Target, TextMatchCheck, TextRule};
pub use views::{FlowView, ScopeView, UnitViews};
pub use walk::{COMMENT_KIND, Visit, first_leaf, leaf_text, leaves, spaced_text, text, visits};
