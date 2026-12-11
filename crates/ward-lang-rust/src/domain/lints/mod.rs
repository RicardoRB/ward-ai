//! Rust checks that the shape language cannot state: they compare a name or a line with other parts of the same
//! file. Each one is a function of the syntax tree that lists the places to report.
mod docs;
mod format_args;
mod generics;
mod impls;
mod labels;
mod names;
mod recursion;
mod unsafe_blocks;

use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A place a scan reports, and how sure the scan is of it.
pub(crate) struct Found {
    span: Span,
    certainty: Certainty,
}

impl Found {
    pub(crate) const fn sure(span: Span) -> Self {
        Self { span, certainty: Certainty::High }
    }

    pub(crate) const fn unsure(span: Span) -> Self {
        Self { span, certainty: Certainty::Low }
    }
}

/// A check made of one message and one scan of the tree.
struct Scan {
    message: String,
    scan: fn(&SyntaxNode) -> Vec<Found>,
}

impl RuleCheck for Scan {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.scan)(root)
            .into_iter()
            .map(|found| RuleMatch::at(found.span, self.message.clone()).with_certainty(found.certainty))
            .collect()
    }
}

fn boxed(message: String, scan: fn(&SyntaxNode) -> Vec<Found>) -> Box<dyn RuleCheck> {
    Box::new(Scan { message, scan })
}

/// A label that no `break` or `continue` below its loop or block names.
pub fn unused_labels(message: String) -> Box<dyn RuleCheck> {
    boxed(message, labels::unused)
}

/// A lifetime parameter of a function that nothing in the function names.
pub fn unused_lifetimes(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::unused_lifetimes)
}

/// A lifetime parameter of a function or impl that is named once besides its declaration.
pub fn single_use_lifetimes(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::single_use_lifetimes)
}

/// A type parameter of a free or inherent function that nothing in the function names.
pub fn unused_type_parameters(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::unused_type_parameters)
}

/// A function parameter `_a` next to a parameter `a`.
pub fn duplicate_underscore_argument(message: String) -> Box<dyn RuleCheck> {
    boxed(message, generics::duplicate_underscore_argument)
}

/// A function whose first reachable statement calls the function itself.
pub fn unconditional_recursion(message: String) -> Box<dyn RuleCheck> {
    boxed(message, recursion::scan)
}

/// An `unsafe` block without a `SAFETY:` comment above it.
pub fn undocumented_unsafe_blocks(message: String) -> Box<dyn RuleCheck> {
    boxed(message, unsafe_blocks::scan)
}

/// An inherent `impl` of a type that an earlier `impl` block of the same scope already names.
pub fn multiple_inherent_impl(message: String) -> Box<dyn RuleCheck> {
    boxed(message, impls::multiple_inherent)
}

/// A doc comment before a statement, a tail expression or a match arm.
pub fn unused_doc_comments(message: String) -> Box<dyn RuleCheck> {
    boxed(message, docs::unused)
}

/// A format macro whose named argument is taken by a placeholder without a name.
pub fn named_arguments_used_positionally(message: String) -> Box<dyn RuleCheck> {
    boxed(message, format_args::named_arguments_used_positionally)
}

/// A private item whose name no other part of the file spells.
pub fn dead_code(message: String) -> Box<dyn RuleCheck> {
    boxed(message, names::dead_code)
}

/// An import whose name no other part of the file spells.
pub fn unused_imports(message: String) -> Box<dyn RuleCheck> {
    boxed(message, names::unused_imports)
}
