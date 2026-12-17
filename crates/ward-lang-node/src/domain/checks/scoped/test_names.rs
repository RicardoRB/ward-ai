//! The check of the word a test is declared with: `test` outside a suite, `it` inside one.

use super::support::{ViewedCheck, covers, text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{BindingKind, UnitScopes};
use ward_analysis_engine::domain::check::{ScopeView, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The modules whose `describe`, `it` and `test` the check reads.
const TEST_MODULES: [&str; 6] = ["vitest", "@jest/globals", "node:test", "bun:test", "mocha", "@playwright/test"];

/// Reports a test declared with `test` inside `describe`, and one declared with `it` outside it.
/// The name must be the test function of the runner: a global nothing in the file declares, or an
/// import of a test module.
#[derive(Debug, Clone)]
pub struct ConsistentTestNameCheck {
    message: String,
}

impl ConsistentTestNameCheck {
    /// The check; `{value}` in the message is the word to use.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn callee_name(call: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    match call.children.as_slice() {
        [callee, arguments] if arguments.kind == "arguments" && callee.kind == "singleExpression" => {
            Some((text(callee), callee))
        }
        _ => None,
    }
}

fn is_runner_name(scopes: &UnitScopes, callee: &SyntaxNode, name: &str) -> bool {
    scopes
        .references()
        .iter()
        .find(|reference| reference.name == name && covers(&callee.span, &reference.span))
        .is_some_and(|reference| match &reference.resolved {
            None => true,
            Some(binding) => {
                binding.kind == BindingKind::Import
                    && binding.origin.as_ref().is_some_and(|origin| TEST_MODULES.contains(&origin.specifier.as_str()))
            }
        })
}

impl ViewedCheck for ConsistentTestNameCheck {
    fn scoped(&self, root: &SyntaxNode, _unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        visits(root, &|kind| kind == "singleExpression")
            .into_iter()
            .filter_map(|visit| {
                let (name, callee) = callee_name(visit.node)?;
                let wanted = match name.as_str() {
                    "test" => "it",
                    "it" => "test",
                    _ => return None,
                };
                let in_suite = visit
                    .ancestors
                    .iter()
                    .filter(|part| part.kind == "singleExpression")
                    .filter_map(|part| callee_name(part))
                    .any(|(outer, outer_callee)| outer == "describe" && is_runner_name(scopes, outer_callee, "describe"));
                let misplaced = (name == "test") == in_suite;
                (misplaced && is_runner_name(scopes, callee, &name))
                    .then(|| RuleMatch::at(callee.span, self.message.replace("{value}", wanted)))
            })
            .collect()
    }
}
