//! The check of a function written inside a loop that reads a variable the loop changes.

use super::support::{ViewedCheck, covers, fill, sort_by_start};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingFlag, BindingKind, ReferenceAccess};
use ward_analysis_engine::domain::check::{ScopeView, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const FUNCTIONS: [&str; 2] = ["functionDeclaration", "anonymousFunction"];
const LOOP: &str = "iterationStatement";
const CALL: &str = "singleExpression";

/// Reports each function declared in a loop that reads a variable the loop, or code after it,
/// can still change: a closure made in each round would then see the last value.
#[derive(Debug, Clone)]
pub struct LoopFunctionCheck {
    message: String,
}

impl LoopFunctionCheck {
    /// The check; `{value}` in the message is the list of names.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The loops that hold the function, innermost first, without crossing another function.
fn enclosing_loops<'t>(ancestors: &[&'t SyntaxNode]) -> Vec<&'t SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .take_while(|node| !FUNCTIONS.contains(&node.kind.as_str()))
        .filter(|node| node.kind == LOOP)
        .copied()
        .collect()
}

/// Whether the function is called where it is written: `(function () {})()`.
fn is_called_at_once(function: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let mut current = function;
    for parent in ancestors.iter().rev() {
        let parts: Vec<&SyntaxNode> = parent.children.iter().filter(|part| part.kind != "comment").collect();
        let is_wrapper = matches!(parts.as_slice(), [only] if std::ptr::eq(*only, current))
            || matches!(parts.as_slice(), [open, inner, close]
                if std::ptr::eq(*inner, current) && open.kind == "'('" && close.kind == "')'");
        if is_wrapper {
            current = parent;
            continue;
        }
        return parent.kind == CALL
            && matches!(parts.as_slice(), [callee, arguments] if std::ptr::eq(*callee, current) && arguments.kind == "arguments");
    }
    false
}

impl ViewedCheck for LoopFunctionCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let mut found: Vec<RuleMatch> = visits(root, &|kind| FUNCTIONS.contains(&kind))
            .into_iter()
            .filter(|visit| visit.node.kind != "anonymousFunction" || !is_called_at_once(visit.node, &visit.ancestors))
            .filter_map(|visit| {
                let loops = enclosing_loops(&visit.ancestors);
                let names: BTreeSet<&str> = scopes
                    .references()
                    .iter()
                    .filter(|reference| covers(&visit.node.span, &reference.span))
                    .filter_map(|reference| reference.resolved.as_ref())
                    .filter(|binding| !covers(&visit.node.span, &binding.declaration))
                    .filter(|binding| is_unsafe(binding, &loops, scopes.uses_of(binding)))
                    .map(|binding| binding.name.as_str())
                    .collect();
                (!loops.is_empty() && !names.is_empty()).then(|| {
                    let list = names.into_iter().map(|name| format!("'{name}'")).collect::<Vec<_>>().join(", ");
                    RuleMatch::at(visit.node.span, fill(&self.message, &list))
                })
            })
            .collect();
        sort_by_start(&mut found);
        found
    }
}

/// Whether a function written in these loops can read another value than the one of its round:
/// the variable is written inside the outermost loop that does not declare it, or after it.
fn is_unsafe(binding: &Binding, loops: &[&SyntaxNode], uses: Vec<&ward_analysis_api::domain::scope::NameReference>) -> bool {
    if !matches!(binding.kind, BindingKind::Variable | BindingKind::Parameter) || binding.has(BindingFlag::Const) {
        return false;
    }
    let lexical = binding.has(BindingFlag::Lexical);
    let border = loops
        .iter()
        .filter(|node| !(lexical && covers(&node.span, &binding.declaration)))
        .map(|node| node.span.start_offset())
        .min();
    border.is_some_and(|border| {
        uses.iter().any(|used| used.access != ReferenceAccess::Read && used.span.start_offset() >= border)
            || (!lexical && loops.iter().any(|node| covers(&node.span, &binding.declaration)))
    })
}
