//! The generic checks a declarative rule body selects with `check = "<kind>"`.

mod cognitive;
mod counted;
mod declaration;
mod duplicate;
mod flow_checks;
mod forbidden_node;
mod identifier_pattern;
mod line_length;
mod lines;
mod literal;
mod measured;
mod callbacks;
mod metric;
mod modifier;
mod node_filter;
mod order;
mod preceding_comment;
mod required_node;
mod rule_check;
mod scoped;
mod shape;
mod sources;
mod taint;
mod text_match;
mod unreferenced_name;
mod unused_parameter;
mod variable_distance;
mod unused_assignment;
mod walk;

pub use cognitive::CognitiveComplexityCheck;
pub use counted::CountedKinds;
pub use declaration::{only_modifiers_before, previous_siblings};
pub use duplicate::DuplicateCheck;
pub use flow_checks::UnreachableCodeCheck;
pub use forbidden_node::{AncestorFilter, Condition, ScopeFilter, ContextMessage, ForbiddenNodeCheck, Implicit, Position};
pub use identifier_pattern::{IdentifierPatternCheck, NameSite, first_descendant};
pub use line_length::LineLengthCheck;
pub use lines::LinesCheck;
pub use literal::LiteralCheck;
pub use measured::{CountCheck, CountPlace, DepthCheck};
pub use callbacks::callback_names;
pub use metric::MetricCheck;
pub use modifier::ModifierTable;
pub use node_filter::{Narrowing, NodeFilter, selects};
pub use order::{GroupBy, OrderCheck};
pub use preceding_comment::PrecedingCommentCheck;
pub use required_node::{RequiredNodeCheck, Requirement};
pub use rule_check::{ProjectCheck, RuleCheck};
// Declared with the rules, which also name it; a check implements it beside `ProjectCheck`.
pub use crate::domain::rule::FileSummaries;
pub use scoped::{
    ReassignedBindingCheck, UndefinedNameCheck, UnresolvedNameCheck, UnusedBindingCheck,
    UnusedBindings,
};
pub use shape::Shape;
pub use sources::{Sources, has_generated_header, is_generated_source};
pub use taint::TaintCheck;
pub use text_match::{Target, TextMatchCheck, TextRule};
pub use unreferenced_name::{UnreferencedNameCheck, code_name};
pub use unused_parameter::{FunctionFilter, UnusedParameterCheck, is_unused_parameter};
pub use variable_distance::VariableDistanceCheck;
pub use unused_assignment::UnusedAssignmentCheck;
// Kept so the callers of the views still name them through `check`.
pub use crate::domain::flow::RelatedGraphs;
pub use crate::domain::views::{FlowView, RelatedFile, RelatedFiles, ScopeView, SharedWork, UnitViews};
pub use walk::{COMMENT_KIND, Visit, first_leaf, leaf_text, leaves, spaced_text, text, visits};
