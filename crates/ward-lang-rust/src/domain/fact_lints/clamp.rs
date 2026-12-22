//! `manual-clamp` (#1327): `value.max(low).min(high)` or `value.min(high).max(low)` where both bounds are known and
//! `low <= high`, so `clamp` is the same value and does not panic. A bound is a literal or an integer `const` of the
//! file; a float `const` is left alone, since a `NaN` value gives another result with `clamp`.
use super::receivers::{Bound, bounds_in_order, literal_bound};
use super::shapes::{every, method_call, unwrapped};
use crate::domain::trees::{child, name, text};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

struct Clamp {
    inner: Box<dyn RuleCheck>,
}

/// The shape check `inner`, with the matches whose bounds are known and in order.
#[must_use]
pub fn known_clamp(inner: Box<dyn RuleCheck>) -> Box<dyn RuleCheck> {
    Box::new(Clamp { inner })
}

impl RuleCheck for Clamp {
    fn node_kinds(&self) -> std::collections::BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let found = self.inner.matches(root, unit).into_iter();
        let in_order = found.filter(|found| found.span.as_ref().is_some_and(|span| ordered_at(root, span)));
        in_order.map(|found| RuleMatch { certainty: Certainty::High, ..found }).collect()
    }
}

fn ordered_at(root: &SyntaxNode, span: &Span) -> bool {
    let at = every(root, "expression").into_iter().filter(|e| e.span == *span);
    at.into_iter().filter_map(bounds).any(|pair| ordered(pair, &|bound| literal_bound(bound).or_else(|| constant_bound(root, bound))))
}

/// The lower and upper bound of `value.max(low).min(high)` or `value.min(high).max(low)`.
pub(super) fn bounds(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let bounding = |node| method_call(node).filter(|m| matches!(m.name.as_str(), "min" | "max") && m.arguments.len() == 1);
    let outer = bounding(node)?;
    let inner = bounding(outer.receiver).filter(|m| m.name != outer.name)?;
    Some(if outer.name == "min" { (inner.arguments[0], outer.arguments[0]) } else { (outer.arguments[0], inner.arguments[0]) })
}

/// Whether `resolve` knows both bounds and the lower is no greater than the upper.
pub(super) fn ordered((low, high): (&SyntaxNode, &SyntaxNode), resolve: &dyn Fn(&SyntaxNode) -> Option<Bound>) -> bool {
    resolve(low).zip(resolve(high)).is_some_and(|(low, high)| bounds_in_order(low, high))
}

/// The value of the integer constant that `argument` names, `LOW` or `Self::LOW`, when the file says which it is.
fn constant_bound(root: &SyntaxNode, argument: &SyntaxNode) -> Option<Bound> {
    let written = text(unwrapped(argument));
    let mut scopes = Vec::new();
    enclosing(root, &argument.span, &mut scopes);
    let value = match written.strip_prefix("Self::") {
        Some(associated) => scopes.iter().rev().find(|s| matches!(s.kind.as_str(), "inherentImpl" | "traitImpl")).map(|s| constants_of(s, associated)),
        None => visible_constants(&scopes, &written),
    };
    let [value] = value?[..] else { return None };
    literal_bound(value).filter(|bound| matches!(bound, Bound::Integer(_)))
}

/// The nodes that hold declarations around `span`, the outermost first.
fn enclosing<'a>(node: &'a SyntaxNode, span: &Span, scopes: &mut Vec<&'a SyntaxNode>) {
    if node.span.start_offset() > span.start_offset() || node.span.end_offset() < span.end_offset() {
        return;
    }
    if matches!(node.kind.as_str(), "crate" | "module" | "statements" | "inherentImpl" | "traitImpl") {
        scopes.push(node);
    }
    node.children.iter().for_each(|c| enclosing(c, span, scopes));
}

/// The values of the `const wanted` of the innermost scope which says anything about the name. An import of the
/// name, a glob other than `super::*`, or a module that does not take its parent's names ends the search.
fn visible_constants<'a>(scopes: &[&'a SyntaxNode], wanted: &str) -> Option<Vec<&'a SyntaxNode>> {
    for scope in scopes.iter().rev().filter(|s| !matches!(s.kind.as_str(), "inherentImpl" | "traitImpl")) {
        let values = constants_of(scope, wanted);
        if !values.is_empty() {
            return Some(values);
        }
        let imports: Vec<String> = scope.children.iter().filter_map(|member| declaration(member, "useDeclaration")).map(text).collect();
        let parent = imports.iter().any(|import| import.ends_with("super::*;"));
        let unknown = imports.iter().any(|import| import.contains(wanted) || (import.contains('*') && !import.ends_with("super::*;")));
        if unknown || (scope.kind == "module" && !parent) {
            return None;
        }
    }
    None
}

/// The values that `scope` itself gives `const wanted`, more than one when a `cfg` chooses between them.
fn constants_of<'a>(scope: &'a SyntaxNode, wanted: &str) -> Vec<&'a SyntaxNode> {
    let named = scope.children.iter().filter_map(|member| declaration(member, "constantItem")).filter(|constant| child(constant, "identifier").is_some_and(|i| name(i) == wanted));
    named.filter_map(|constant| child(constant, "expression")).collect()
}

/// The declaration of `kind` that a member of a scope is, through the wrappers around an item.
fn declaration<'a>(member: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    match member.kind.as_str() {
        k if k == kind => Some(member),
        "statement" | "item" | "visItem" | "associatedItem" => member.children.iter().find_map(|c| declaration(c, kind)),
        _ => None,
    }
}
