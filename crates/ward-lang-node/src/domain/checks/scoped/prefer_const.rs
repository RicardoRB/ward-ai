//! The check of `let` bindings that are never assigned after their initialization.

use super::support::{ViewedCheck, fill, holds_offset, nodes_of, sort_by_start, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{
    Binding, BindingFlag, BindingKind, NameReference, ReferenceAccess, UnitScopes,
};
use ward_analysis_engine::domain::check::ScopeView;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports a `let` that is never assigned after its initialization, or assigned exactly once by a
/// plain statement in its own scope, like ESLint `prefer-const`.
#[derive(Debug, Clone)]
pub struct PreferConstCheck {
    all_destructured: bool,
    ignore_read_before_assign: bool,
    message: String,
}

/// What the check decides for one binding: the destructuring it belongs to, and its finding.
struct Verdict {
    destructuring: Option<Span>,
    found: Option<RuleMatch>,
}

/// Whether `c` is whitespace as Java's `Character.isWhitespace` tells it.
fn is_java_whitespace(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}')
        || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Whether the character at `at` is a plain `=`, not the start of `==`.
fn plain_equals(text: &[char], at: usize) -> bool {
    at < text.len() && text[at] == '=' && text.get(at + 1) != Some(&'=')
}

/// Whether the name at `offset` is followed by a plain `=` in the source.
fn assigns_after(offset: usize, text: &[char]) -> bool {
    let mut at = offset;
    while at < text.len() && is_java_whitespace(text[at]) {
        at += 1;
    }
    plain_equals(text, at)
}

/// Whether the write starts a statement and assigns with a plain `=`.
fn plain_assignment(write: &Span, text: &[char]) -> bool {
    let before = text[..write.start_offset().min(text.len())]
        .iter()
        .rev()
        .find(|c| !is_java_whitespace(**c));
    let statement_start = before.is_none_or(|c| ";{}".contains(*c));
    statement_start && assigns_after(write.end_offset(), text)
}

/// Whether a destructuring declaration has an initializer: a plain `=` after its pattern.
fn initialized_after_pattern(declaration: &str) -> bool {
    let chars: Vec<char> = declaration.chars().collect();
    let close = chars.iter().position(|c| *c == '}' || *c == ']');
    let from = close.map_or(0, |at| at + 1);
    chars
        .iter()
        .skip(from)
        .position(|c| *c == '=')
        .is_some_and(|at| chars.get(from + at + 1) != Some(&'='))
}

/// The innermost variable declaration whose span holds the start of `at`.
fn enclosing_declaration<'t>(node: &'t SyntaxNode, at: &Span) -> Option<&'t SyntaxNode> {
    let inner = node
        .children
        .iter()
        .rev()
        .find_map(|child| enclosing_declaration(child, at));
    inner.or_else(|| {
        (node.kind == "variableDeclaration"
            && super::support::holds_offset(&node.span, at.start_offset()))
            .then_some(node)
    })
}

/// The declaration text when it starts with a destructuring pattern, or empty otherwise.
fn pattern_text(declaration: &SyntaxNode) -> String {
    let source = text(declaration);
    if source.starts_with('{') || source.starts_with('[') {
        source
    } else {
        String::new()
    }
}

/// The declaration lists in the headers of loops: `forVariableDeclarationList` in TypeScript, a
/// `variableDeclarationList` of the loop itself in JavaScript.
fn for_header_spans(root: &SyntaxNode) -> Vec<Span> {
    nodes_of(root, "iterationStatement")
        .iter()
        .flat_map(|node| &node.children)
        .filter(|child| {
            matches!(
                child.kind.as_str(),
                "forVariableDeclarationList" | "variableDeclarationList"
            )
        })
        .map(|child| child.span)
        .collect()
}

/// Whether the declaration has a plain `=` of its own, after its name and any type annotation.
fn has_initializer(declaration: &SyntaxNode) -> bool {
    declaration
        .children
        .iter()
        .any(|child| child.children.is_empty() && text(child) == "=")
}

const fn candidate(binding: &Binding) -> bool {
    matches!(binding.kind, BindingKind::Variable)
}

impl PreferConstCheck {
    /// The check; `{value}` in the message is the name.
    #[must_use]
    pub const fn new(
        all_destructured: bool,
        ignore_read_before_assign: bool,
        message: String,
    ) -> Self {
        Self {
            all_destructured,
            ignore_read_before_assign,
            message,
        }
    }

    fn verdict(
        &self,
        root: &SyntaxNode,
        source: &[char],
        scopes: &UnitScopes,
        binding: &Binding,
    ) -> Verdict {
        let declaration = enclosing_declaration(root, &binding.declaration);
        let pattern = declaration.map(pattern_text).unwrap_or_default();
        let initialized = if pattern.is_empty() {
            let end = binding.declaration.start_offset() + binding.name.chars().count();
            assigns_after(end, source) || declaration.is_some_and(has_initializer)
        } else {
            initialized_after_pattern(&pattern)
        };
        let destructuring = if pattern.is_empty() {
            None
        } else {
            declaration.map(|node| node.span)
        };
        Verdict {
            destructuring,
            found: self.report(binding, initialized, scopes, source),
        }
    }

    fn report(
        &self,
        binding: &Binding,
        initialized: bool,
        scopes: &UnitScopes,
        source: &[char],
    ) -> Option<RuleMatch> {
        let uses = scopes.uses_of(binding);
        let writes: Vec<&NameReference> = uses
            .iter()
            .copied()
            .filter(|use_| use_.access == ReferenceAccess::Write)
            .filter(|use_| use_.span.start_offset() != binding.declaration.start_offset())
            .collect();
        if initialized {
            return writes
                .is_empty()
                .then(|| self.at(binding, binding.declaration));
        }
        match writes.as_slice() {
            [write] => self.single_write(binding, &uses, write, source),
            _ => None,
        }
    }

    fn single_write(
        &self,
        binding: &Binding,
        uses: &[&NameReference],
        write: &NameReference,
        source: &[char],
    ) -> Option<RuleMatch> {
        if write.scope != binding.scope || !plain_assignment(&write.span, source) {
            return None;
        }
        let read_before = uses.iter().any(|use_| {
            use_.access != ReferenceAccess::Write
                && use_.span.start_offset() < write.span.start_offset()
        });
        if read_before {
            return (!self.ignore_read_before_assign)
                .then(|| self.at(binding, binding.declaration));
        }
        Some(self.at(binding, write.span))
    }

    fn at(&self, binding: &Binding, span: Span) -> RuleMatch {
        RuleMatch::at(span, fill(&self.message, &binding.name))
    }
}

impl ViewedCheck for PreferConstCheck {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let scopes = view.scopes();
        let source: Vec<char> = unit.text().chars().collect();
        let mut found = Vec::new();
        let mut order: Vec<Span> = Vec::new();
        let mut groups: HashMap<Span, Vec<Option<RuleMatch>>> = HashMap::new();
        let for_headers = for_header_spans(root);
        let bindings = scopes.bindings().into_iter().filter(|binding| {
            candidate(binding)
                && binding.has(BindingFlag::Lexical)
                && !binding.has(BindingFlag::Exported)
        });
        for binding in bindings {
            let verdict = self.verdict(root, &source, scopes, binding);
            let header = for_headers
                .iter()
                .find(|span| holds_offset(span, binding.declaration.start_offset()));
            match verdict.destructuring.or(header.copied()) {
                None => found.extend(verdict.found),
                Some(host) => {
                    let group = groups.entry(host).or_default();
                    if group.is_empty() {
                        order.push(host);
                    }
                    group.push(verdict.found);
                }
            }
        }
        for host in order {
            let group = groups.remove(&host).unwrap_or_default();
            // The declarations of a loop header cannot be split: none is `const` unless all are.
            let in_header = for_headers.contains(&host);
            if !(self.all_destructured || in_header) || group.iter().all(Option::is_some) {
                found.extend(group.into_iter().flatten());
            }
        }
        sort_by_start(&mut found);
        found
    }
}
