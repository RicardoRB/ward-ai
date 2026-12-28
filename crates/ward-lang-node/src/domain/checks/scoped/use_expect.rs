//! A test that asserts nothing, past the plain `expect` and `assert` names that the shapes of the
//! rule already see: an `expect` or `assert` member (`t.assert`, a request's `.expect`), a name
//! imported from `node:assert`, a function of the file that asserts, and in TypeScript a check of
//! a type.

use super::expression::{member, name, node_at};
use super::support::{ViewedCheck, code, covers, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, BindingKind, NameReference, UnitScopes};
use ward_analysis_engine::domain::check::{ForbiddenNodeCheck, RuleCheck, ScopeView};
use ward_analysis_engine::domain::rule::RuleMatch;

const SINGLE: &str = "singleExpression";
/// The members and names that assert.
const MEMBERS: [&str; 2] = ["expect", "assert"];
const NAMES: [&str; 4] = ["expect", "assert", "expectTypeOf", "assertType"];
/// The modules whose every export asserts.
const ASSERTIONS: [&str; 4] = ["assert", "node:assert", "assert/strict", "node:assert/strict"];
/// The type assertions that check nothing.
const UNCHECKED: [&str; 3] = ["any", "unknown", "const"];
const DIRECTIVE: &str = "@ts-expect-error";

/// The shapes of the rule, without the tests that assert in another way.
pub struct UseExpectCheck(ForbiddenNodeCheck);

impl UseExpectCheck {
    /// The check over the shapes of `shapes`.
    #[must_use]
    pub const fn new(shapes: ForbiddenNodeCheck) -> Self {
        Self(shapes)
    }
}

/// What the search of one file knows: its tree and references, and the functions it has visited.
struct Search<'t> {
    root: &'t SyntaxNode,
    /// The references of the file by the offset where each starts.
    references: BTreeMap<usize, &'t NameReference>,
    visited: BTreeSet<usize>,
}

impl<'t> Search<'t> {
    fn new(root: &'t SyntaxNode, scopes: &'t UnitScopes) -> Self {
        let references = scopes.references().iter().map(|reference| (reference.span.start_offset(), reference)).collect();
        Self { root, references, visited: BTreeSet::new() }
    }

    /// Whether something below `node` asserts.
    fn asserts(&mut self, node: &SyntaxNode) -> bool {
        is_assertion_call(node) || self.names_an_assertion(node) || node.children.iter().any(|child| self.asserts(child))
    }

    /// Whether `node` is a name that asserts: one of `node:assert`, or a function of the file
    /// that asserts.
    fn names_an_assertion(&mut self, node: &SyntaxNode) -> bool {
        if node.kind != SINGLE {
            return false;
        }
        let Some(read) = name(node) else { return false };
        let word = text(read);
        if NAMES.contains(&word.as_str()) || is_prefixed(&word) {
            return true;
        }
        let at = read.span.start_offset();
        let Some(binding) = self.references.get(&at).and_then(|reference| reference.resolved.as_ref()) else { return false };
        match binding.kind {
            BindingKind::Import => binding.origin.as_ref().is_some_and(|origin| ASSERTIONS.contains(&origin.specifier.as_str())),
            BindingKind::Function | BindingKind::Variable | BindingKind::Constant => self.is_asserting_function(binding),
            _ => false,
        }
    }

    fn is_asserting_function(&mut self, binding: &Binding) -> bool {
        if !self.visited.insert(binding.declaration.start_offset()) {
            return false;
        }
        let root = self.root;
        function_of(root, &binding.declaration).is_some_and(|function| self.asserts(function))
    }
}

/// `expect…` and `assert…` followed by a capital.
fn is_prefixed(word: &str) -> bool {
    MEMBERS.iter().any(|prefix| word.strip_prefix(prefix).is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_uppercase())))
}

/// Whether `node` calls a chain with an `expect` or `assert` member.
fn is_assertion_call(node: &SyntaxNode) -> bool {
    let parts = code(node);
    if node.kind != SINGLE || parts.len() != 2 || parts[1].kind != "arguments" {
        return false;
    }
    let mut callee = parts[0];
    loop {
        if let Some((object, wanted)) = member(callee) {
            if MEMBERS.contains(&wanted.as_str()) {
                return true;
            }
            callee = object;
        } else {
            match code(callee).as_slice() {
                [inner, arguments] if arguments.kind == "arguments" => callee = *inner,
                _ => return false,
            }
        }
    }
}

/// The function that the name declared at `declaration` is: a function declaration, or a variable
/// whose value is a function.
fn function_of<'t>(node: &'t SyntaxNode, declaration: &Span) -> Option<&'t SyntaxNode> {
    if !covers(&node.span, declaration) {
        return None;
    }
    let inner = node.children.iter().find_map(|child| function_of(child, declaration));
    inner.or_else(|| declared_function(node, declaration))
}

fn declared_function<'t>(node: &'t SyntaxNode, declaration: &Span) -> Option<&'t SyntaxNode> {
    let parts = code(node);
    let named = |part: &SyntaxNode| part.span.start_offset() == declaration.start_offset();
    match node.kind.as_str() {
        "functionDeclaration" | "generatorFunctionDeclaration" => parts.iter().any(|part| named(part)).then_some(node),
        "variableDeclaration" => {
            let value = parts.iter().position(|part| part.kind == "'='").and_then(|at| parts.get(at + 1))?;
            let function = code(value).iter().any(|part| part.kind == "anonymousFunction");
            (function && parts.first().is_some_and(|part| named(part))).then_some(*value)
        }
        _ => None,
    }
}

/// Whether `node` holds a check of a type: a `@ts-expect-error` comment, or a type assertion.
fn checks_a_type(node: &SyntaxNode) -> bool {
    if node.kind == "comment" {
        return node.fields.get("text").is_some_and(|comment| comment.trim_start_matches(['/', '*']).trim_start().starts_with(DIRECTIVE));
    }
    is_type_assertion(node) || node.children.iter().any(checks_a_type)
}

/// `value as T`, `value satisfies T` and `<T>value`, where `T` is a type that the compiler checks.
fn is_type_assertion(node: &SyntaxNode) -> bool {
    let parts = code(node);
    let asserted = match parts.as_slice() {
        [_, keyword, asserted] if keyword.kind == "'as'" => Some(text(asserted)),
        [_, clause] if clause.kind == "satisfiesClause" => code(clause).last().map(|asserted| text(asserted)),
        [arguments, _] if arguments.kind == "typeArguments" => Some(text(arguments).trim_matches(['<', '>']).to_owned()),
        _ => None,
    };
    node.kind == SINGLE && asserted.is_some_and(|asserted| !UNCHECKED.contains(&asserted.as_str()))
}

impl ViewedCheck for UseExpectCheck {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let mut found = self.0.matches(root, unit);
        if found.is_empty() {
            return found;
        }
        let typed = unit.language() == AnalysisLanguage::TypeScript;
        let mut search = Search::new(root, view.scopes());
        found.retain(|matched| {
            let Some(test) = matched.span.and_then(|span| node_at(root, &span, SINGLE)) else { return true };
            search.visited.clear();
            !(typed && checks_a_type(test) || search.asserts(test))
        });
        found
    }
}
