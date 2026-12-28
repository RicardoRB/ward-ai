//! A write of a member of a native prototype, unless it writes back the member itself, which the
//! code saved in a binding before.

use super::expression::{bare, member, name, node_at};
use super::support::{ViewedCheck, child, code, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::scope::{ReferenceAccess, UnitScopes};
use ward_analysis_engine::domain::check::{ForbiddenNodeCheck, RuleCheck, ScopeView};
use ward_analysis_engine::domain::rule::RuleMatch;

const SINGLE: &str = "singleExpression";
const PROTOTYPE: &str = "prototype";

/// The shapes of the rule, without the writes that restore a saved original.
pub struct ExtendNativeCheck(ForbiddenNodeCheck);

impl ExtendNativeCheck {
    /// The check over the shapes of `shapes`.
    #[must_use]
    pub const fn new(shapes: ForbiddenNodeCheck) -> Self {
        Self(shapes)
    }
}

/// A member of a native prototype: the native and the member.
type Native = (String, String);

fn native_member(node: &SyntaxNode) -> Option<Native> {
    let (object, wanted) = member(node)?;
    Some((native_prototype(object)?, wanted))
}

/// The native of `Native.prototype`.
fn native_prototype(node: &SyntaxNode) -> Option<String> {
    let (native, prototype) = member(node)?;
    (prototype == PROTOTYPE).then(|| name(native).map(text)).flatten()
}

/// The left and right side of `left = right`.
fn assignment(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    match code(node).as_slice() {
        [left, operator, right] if operator.kind == "'='" => Some((*left, *right)),
        _ => None,
    }
}

/// What each write of a name gives it, by the offset of the written name: `None` for a write that
/// gives no value, and no entry for a write this does not read.
type Writes = BTreeMap<usize, Option<Native>>;

fn writes(node: &SyntaxNode, found: &mut Writes) {
    match node.kind.as_str() {
        "variableDeclaration" => declarator(node, found),
        SINGLE => {
            if let Some((left, right)) = assignment(node)
                && let (Some(written), Some(value)) = (name(left), native_member(right))
            {
                found.insert(written.span.start_offset(), Some(value));
            }
        }
        _ => {}
    }
    node.children.iter().for_each(|child| writes(child, found));
}

/// `name = value`, `name: Type` and `{ member, member: name } = Native.prototype`.
fn declarator(node: &SyntaxNode, found: &mut Writes) {
    let parts = code(node);
    let Some(target) = parts.first().map(|first| if first.kind == "assignable" { child(first, "objectLiteral").unwrap_or(first) } else { *first }) else { return };
    let value = parts.iter().position(|part| part.kind == "'='").and_then(|at| parts.get(at + 1));
    if target.kind == "objectLiteral" {
        let Some(native) = value.and_then(|value| native_prototype(value)) else { return };
        for property in code(target).iter().filter(|part| part.kind == "propertyAssignment") {
            destructured(property, &native, found);
        }
        return;
    }
    let Some(written) = child(target, "identifier") else { return };
    match value {
        None => found.insert(written.span.start_offset(), None),
        Some(value) => match native_member(value) {
            Some(value) => found.insert(written.span.start_offset(), Some(value)),
            None => return,
        },
    };
}

fn destructured(property: &SyntaxNode, native: &str, found: &mut Writes) {
    match code(property).as_slice() {
        [shorthand] => {
            found.insert(shorthand.span.start_offset(), Some((native.to_owned(), text(shorthand))));
        }
        [key, colon, renamed] if colon.kind == "':'" => {
            found.insert(bare(renamed).span.start_offset(), Some((native.to_owned(), text(key))));
        }
        _ => {}
    }
}

/// Whether `value` is a binding whose every write gives it `written`, at least one of them.
fn restores(root: &SyntaxNode, scopes: &UnitScopes, value: &SyntaxNode, written: &Native, known: &mut Option<Writes>) -> bool {
    let Some(read) = name(value) else { return false };
    let at = read.span.start_offset();
    let binding = scopes.references().iter().find(|reference| reference.span.start_offset() == at).and_then(|reference| reference.resolved.as_ref());
    let Some(binding) = binding else { return false };
    let known = known.get_or_insert_with(|| {
        let mut found = Writes::new();
        writes(root, &mut found);
        found
    });
    let mut saved = false;
    let all = scopes
        .uses_of(binding)
        .into_iter()
        .filter(|reference| reference.access == ReferenceAccess::Write)
        .all(|reference| match known.get(&reference.span.start_offset()) {
            Some(Some(value)) => {
                saved = true;
                value == written
            }
            Some(None) => true,
            None => false,
        });
    all && saved
}

impl ViewedCheck for ExtendNativeCheck {
    fn scoped(&self, root: &SyntaxNode, unit: &SourceUnit, view: &ScopeView) -> Vec<RuleMatch> {
        let mut known = None;
        let mut found = self.0.matches(root, unit);
        found.retain(|matched| {
            let restored = matched.span.and_then(|span| node_at(root, &span, SINGLE)).and_then(assignment).is_some_and(|(left, right)| {
                native_member(left).is_some_and(|written| restores(root, view.scopes(), right, &written, &mut known))
            });
            !restored
        });
        found
    }
}
