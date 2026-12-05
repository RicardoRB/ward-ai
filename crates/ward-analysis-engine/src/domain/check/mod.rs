//! The generic checks a declarative rule body selects with `check = "<kind>"`.

mod declaration;
mod forbidden_node;
mod modifier;
mod node_filter;
mod rule_check;
mod sources;
mod walk;

pub use forbidden_node::{Condition, ForbiddenNodeCheck, Implicit, Position};
pub use modifier::ModifierTable;
pub use node_filter::{Narrowing, NodeFilter};
pub use rule_check::{ProjectCheck, RuleCheck};
pub use sources::Sources;
