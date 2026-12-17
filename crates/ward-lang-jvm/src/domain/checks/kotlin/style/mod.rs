//! The Kotlin checks of the `style` family: the Checkstyle concepts and KDoc rules that read the
//! tree, as the Java `KotlinStyleChecks` builds them.
mod boolean_operators;
mod docs;
mod kdoc_prose;
mod kdoc_tags;
mod layout;
mod lines;
mod magic;
mod members;

pub use boolean_operators::boolean_complexity;
pub use docs::{
    kdoc_method, kdoc_position, missing_kdoc_type, undocumented_function, undocumented_member_property,
    undocumented_property,
};
pub use kdoc_prose::{kdoc_end_of_sentence, kdoc_references_private_property};
pub use kdoc_tags::{
    kdoc_atclause_order, kdoc_deprecated_tag, kdoc_illegal_tag, kdoc_on_private_function,
    kdoc_on_private_property, kdoc_outdated_param, kdoc_param_order, kdoc_tags_on_property,
    kdoc_tags_on_type, kdoc_type_param, kdoc_end_delimiter, kdoc_error_in_throws, kdoc_throws_order,
};
pub use lines::{equals_on_signature_line, left_curly, package_spacing, right_curly};
pub use layout::{multiple_declarations, one_statement_per_line, usage_distance};
pub use magic::magic_number;
pub use members::{constructor_grouping, hidden_field, overload_order};

use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, Visit, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Finds the places of one style check in a tree, given the unit and the rule's message.
pub type StyleFind = fn(&SyntaxNode, &SourceUnit, &str) -> Vec<RuleMatch>;

/// A style check: the rule's message and the finder that reports it.
pub struct StyleCheck {
    message: String,
    find: StyleFind,
}

impl StyleCheck {
    /// A check that reports `message` where `find` says.
    #[must_use]
    pub fn new(message: String, find: StyleFind) -> Self {
        Self { message, find }
    }
}

impl RuleCheck for StyleCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.find)(root, unit, &self.message)
    }
}

/// The nodes of `kind` at and below `root`, each with its ancestors.
fn visits_of<'a>(root: &'a SyntaxNode, kind: &str) -> Vec<Visit<'a>> {
    visits(root, &|k| k == kind)
}

/// The placeholder of a message that stands for a name, tag or value.
const VALUE: &str = "{value}";

/// `message` with its placeholder replaced by `value`.
fn with_value(message: &str, value: &str) -> String {
    message.replace(VALUE, value)
}
