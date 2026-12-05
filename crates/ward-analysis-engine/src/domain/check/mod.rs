//! The generic checks a declarative rule body selects with `check = "<kind>"`.

mod declaration;
mod forbidden_node;
mod identifier_pattern;
mod measured;
mod modifier;
mod node_filter;
mod ordered_children;
mod required_node;
mod rule_check;
mod scoped;
mod sources;
mod text_match;
mod views;
mod walk;

pub use forbidden_node::{Condition, ForbiddenNodeCheck, Implicit, Position};
pub use identifier_pattern::{IdentifierPatternCheck, NameSite, first_descendant};
pub use measured::{CountCheck, DepthCheck};
pub use modifier::ModifierTable;
pub use node_filter::{Narrowing, NodeFilter, selects};
pub use ordered_children::{DuplicateCheck, GroupBy, OrderCheck};
pub use required_node::{RequiredNodeCheck, Requirement};
pub use rule_check::{ProjectCheck, RuleCheck};
pub use scoped::{
    ReassignedBindingCheck, UndefinedNameCheck, UnresolvedNameCheck, UnusedBindingCheck,
    UnusedBindings,
};
pub use sources::Sources;
pub use text_match::{Target, TextMatchCheck, TextRule};
pub use views::{FlowView, ScopeView, UnitViews};
pub use walk::{COMMENT_KIND, Visit, first_leaf, leaf_text, leaves, spaced_text, text, visits};
