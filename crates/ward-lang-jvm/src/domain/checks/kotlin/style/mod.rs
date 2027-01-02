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

pub use boolean_operators::*;
pub use docs::*;
pub use kdoc_prose::*;
pub use kdoc_tags::*;
pub use lines::*;
pub use layout::*;
pub use magic::*;
pub use members::*;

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
