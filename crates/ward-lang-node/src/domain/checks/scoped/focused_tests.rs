//! The check of a test left focused or skipped: `describe.only`, `fit`, `fdescribe`, `xit`, `xtest`.

use super::support::{ViewedCheck, covers, text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, UnitScopes};
use ward_analysis_engine::domain::check::{ScopeView, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The modules that export the test functions of a runner.
const TEST_MODULES: [&str; 10] = [
    "vitest",
    "@jest/globals",
    "jest",
    "node:test",
    "bun:test",
    "mocha",
    "jasmine",
    "jasmine-core",
    "ava",
    "@playwright/test",
];

/// The functions that declare a suite or a test.
const RUNNERS: [&str; 3] = ["describe", "it", "test"];

/// The folders a test file sits in, and the names of its second extension.
const TEST_FOLDERS: [&str; 4] = ["__tests__", "test", "tests", "spec"];
const TEST_SUFFIXES: [&str; 2] = [".test.", ".spec."];

/// Reports a call of `describe`, `it` or `test` with the member `member` (`only`, `skip`) and a call
/// of their `prefix` forms (`fit` for `f`, `xit` for `x`), when the name is the one of a test runner:
/// a global that nothing in the file declares, or an import of a test module, in a file that is a
/// test file. A function, a variable, a parameter or an import of a project module with the same
/// name is not a runner. A file is a test file when its path says so (`*.test.*`, `*.spec.*`, a
/// `test`, `tests`, `spec` or `__tests__` folder), when it imports a test module, or when it calls a
/// global `describe`, `it` or `test`.
#[derive(Debug, Clone)]
pub struct FocusedTestCheck {
    member: String,
    prefix: String,
    message: String,
}

impl FocusedTestCheck {
    /// The check of the calls `<runner>.<member>` and `<prefix><runner>`.
    #[must_use]
    pub const fn new(member: String, prefix: String, message: String) -> Self {
        Self { member, prefix, message }
    }

    fn is_marked(&self, callee: &str) -> bool {
        RUNNERS.iter().any(|runner| {
            callee == format!("{runner}.{}", self.member) || callee == format!("{}{runner}", self.prefix)
        })
    }
}

fn callee_of(call: &SyntaxNode) -> Option<&SyntaxNode> {
    match call.children.as_slice() {
        [callee, arguments] if arguments.kind == "arguments" && callee.kind == "singleExpression" => Some(callee),
        _ => None,
    }
}

fn from_test_module(binding: &Binding) -> bool {
    binding.kind == BindingKind::Import
        && binding.origin.as_ref().is_some_and(|origin| TEST_MODULES.contains(&origin.specifier.as_str()))
}

/// Whether a reference reaches the runner: no declaration in the file, a global the environment of
/// the file provides, or an import of a test module. The head of a member call (`test.skip`) may
/// also be imported from a project module, the usual wrapper that re-exports the runner
/// (`import test from './helpers/test.js'`); a prefixed name (`fit`) imported from a project module
/// is a function of the project.
fn reaches_runner(resolved: Option<&Binding>, member_call: bool) -> bool {
    resolved.is_none_or(|binding| {
        binding.kind == BindingKind::Builtin
            || from_test_module(binding)
            || (member_call && binding.kind == BindingKind::Import)
    })
}

fn is_runner_name(scopes: &UnitScopes, callee: &SyntaxNode, name: &str, member_call: bool) -> bool {
    scopes
        .references()
        .iter()
        .find(|reference| reference.name == name && covers(&callee.span, &reference.span))
        .is_some_and(|reference| reaches_runner(reference.resolved.as_ref(), member_call))
}

fn path_is_test(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    TEST_SUFFIXES.iter().any(|suffix| lower.contains(suffix))
        || lower.split('/').rev().skip(1).any(|folder| TEST_FOLDERS.contains(&folder))
}

fn is_test_file(unit: &SourceUnit, scopes: &UnitScopes) -> bool {
    path_is_test(unit.path())
        || scopes.scopes().iter().flat_map(|scope| scope.bindings.iter()).any(from_test_module)
        || scopes
            .references()
            .iter()
            .any(|reference| RUNNERS.contains(&reference.name.as_str()) && reference.resolved.as_ref().is_none_or(|binding| binding.kind == BindingKind::Builtin))
}

/// The name that must be a runner: the head of `describe.only`, or the prefixed name itself.
fn head(callee: &str) -> &str {
    callee.split('.').next().unwrap_or(callee)
}

impl ViewedCheck for FocusedTestCheck {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        if !is_test_file(unit, scopes) {
            return Vec::new();
        }
        visits(root, &|kind| kind == "singleExpression")
            .into_iter()
            .filter_map(|visit| {
                let callee = callee_of(visit.node)?;
                let name = text(callee);
                (self.is_marked(&name) && is_runner_name(scopes, callee, head(&name), name.contains('.')))
                    .then(|| RuleMatch::at(visit.node.span, self.message.clone()))
            })
            .collect()
    }
}
