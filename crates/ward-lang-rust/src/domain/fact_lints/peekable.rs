//! What `unused-peekable` asks of the code after the binding: that every use of it is one that any
//! iterator allows, so that dropping the call to `peekable` changes nothing. Peeking is not the only
//! use of the type: a trait of the project or of another crate may be implemented for `Peekable` and
//! not for the iterator below it, and code that takes the value may name its type.
use super::shapes::{every, method_call, unwrapped};
use crate::domain::trees::{child, find, leaves, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The traits of the standard library whose methods every iterator has, as the facts name them.
const ANY_ITERATOR: [&str; 5] = ["Iterator", "DoubleEndedIterator", "ExactSizeIterator", "IntoIterator", "Clone"];
/// The methods that give the iterator itself back, or another of its type.
const SAME_ITERATOR: [&str; 3] = ["by_ref", "into_iter", "clone"];

struct OnlyIterated {
    inner: Box<dyn RuleCheck>,
}

/// The check `inner` of `let` statements, with a match kept only where the binding is only iterated:
/// the receiver of a standard iterator method, or what a `for` loops over. Any other use, and a call
/// that the facts do not resolve, drops the match.
#[must_use]
pub fn only_iterated(inner: Box<dyn RuleCheck>) -> Box<dyn RuleCheck> {
    Box::new(OnlyIterated { inner })
}

impl RuleCheck for OnlyIterated {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        self.inner.needs()
    }

    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let blocks = every(root, "statements");
        let mut found = self.inner.matches_typed(root, unit, types);
        found.retain(|found| found.span.as_ref().is_some_and(|span| iterated_after(&blocks, span, types)));
        found
    }
}

/// The `let` statement that the statement `node` is, when it is one.
fn let_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "letStatement" { Some(node) } else { child(node, "letStatement") }
}

/// Whether the statements after the `let` at `span`, in its block, only iterate what it binds.
fn iterated_after(blocks: &[&SyntaxNode], span: &Span, types: &UnitTypeFacts) -> bool {
    blocks.iter().any(|block| {
        let mut rest = block.children.iter();
        let Some(statement) = rest.by_ref().find_map(|node| let_of(node).filter(|statement| statement.span == *span)) else { return false };
        let bound = child(statement, "patternNoTopAlt").and_then(|pattern| find(pattern, "identifierPattern")).and_then(|pattern| child(pattern, "identifier"));
        let Some(bound) = bound else { return false };
        let binding = Binding { name: name(bound), types };
        rest.all(|node| binding.only_iterated(node))
    })
}

struct Binding<'a> {
    name: String,
    types: &'a UnitTypeFacts,
}

impl Binding<'_> {
    /// Whether every use of the binding at and below `node` is one that any iterator allows.
    fn only_iterated(&self, node: &SyntaxNode) -> bool {
        if self.held(node).is_some() {
            return false;
        }
        if let Some(call) = method_call(node)
            && let Some(standard) = self.held(call.receiver)
        {
            return standard && self.standard(node) && node.children.iter().skip(1).all(|part| self.only_iterated(part));
        }
        match node.kind.as_str() {
            "iteratorLoopExpression" => node.children.iter().all(|part| self.looped(part).unwrap_or_else(|| self.only_iterated(part))),
            "tokenTree" => !self.mentioned(node),
            "macroInvocation" | "macroInvocationSemi" if self.captured(node) => false,
            "structExprField" if node.children.len() == 1 => !self.mentioned(node),
            _ => node.children.iter().all(|part| self.only_iterated(part)),
        }
    }

    /// When `value` is the iterator itself, as written or through methods that give it back, whether
    /// each of those methods is a standard one.
    fn held(&self, value: &SyntaxNode) -> Option<bool> {
        let value = unwrapped(value);
        let variable = match value.children.as_slice() {
            [path] if path.kind == "pathExpression" => path,
            _ => value,
        };
        if variable.kind == "pathExpression" && text(variable) == self.name {
            return Some(true);
        }
        let call = method_call(value).filter(|call| SAME_ITERATOR.contains(&call.name.as_str()))?;
        self.held(call.receiver).map(|standard| standard && self.standard(value))
    }

    /// The same for what a `for` loops over, which may also be a mutable borrow of the iterator.
    fn looped(&self, part: &SyntaxNode) -> Option<bool> {
        let value = unwrapped(part);
        match value.children.as_slice() {
            [borrow, .., operand] if text(borrow) == "&" => self.held(operand),
            _ => self.held(value),
        }
    }

    /// Whether the method that `node` calls is one of a standard iterator trait.
    fn standard(&self, node: &SyntaxNode) -> bool {
        let Some(target) = self.types.call_target(&node.span) else { return false };
        target.annotations.iter().any(|note| note.strip_prefix("trait-fn:").is_some_and(|owner| ANY_ITERATOR.contains(&owner)))
    }

    /// Whether a string given to the macro call `node` captures the binding, as `"{it:?}"` does.
    fn captured(&self, node: &SyntaxNode) -> bool {
        let mut all = Vec::new();
        leaves(node, &mut all);
        all.iter().filter(|leaf| leaf.kind.ends_with("STRING_LITERAL")).any(|leaf| captures(&text(leaf), &self.name))
    }

    fn mentioned(&self, node: &SyntaxNode) -> bool {
        let mut all = Vec::new();
        leaves(node, &mut all);
        all.iter().any(|leaf| text(leaf) == self.name)
    }
}

/// Whether the format string `literal` has a `{name}` or `{name:..}`; `{{` writes a brace.
fn captures(literal: &str, name: &str) -> bool {
    let unescaped = literal.replace("{{", "");
    unescaped.split('{').skip(1).any(|part| part.strip_prefix(name).is_some_and(|rest| rest.starts_with(['}', ':'])))
}
