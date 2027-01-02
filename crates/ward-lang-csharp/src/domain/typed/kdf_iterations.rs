//! `kdf-iteration-count-from-flow`: `new Rfc2898DeriveBytes(password, salt, iterations)` whose iteration count is a local that
//! the body gives an integer literal below 100000 in some declaration or assignment, so the count
//! may be too small on some path. The creation must resolve to `Rfc2898DeriveBytes`. A body that
//! assigns `IterationCount` of an object is left out, because that is the fix. A count that is a
//! parameter, a field or the result of a call is unknown and is not reported; a literal written in the
//! call is the business of `weak-pbkdf2-iterations`.

use super::library::{core, is_type, type_of};
use super::scope_values::{assigned_values, scopes, value_of, walk};
use crate::domain::syntax::{child, children, is_assignment, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("kdf-iteration-count-from-flow", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "simple_name", "object_creation_expression"];
const DERIVE: &str = "System.Security.Cryptography.Rfc2898DeriveBytes";
const MINIMUM: i64 = 100_000;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for scope in scopes(root) {
        let mut sets_count = false;
        walk(scope, &mut |node| sets_count |= is_assignment(node) && text(&node.children[0]).ends_with(".IterationCount"));
        if sets_count {
            continue;
        }
        let low: Vec<String> = assigned_values(scope).into_iter().filter(|(_, values)| values.iter().any(|value| literal(value_of(value)).is_some_and(|n| n < MINIMUM))).map(|(name, _)| name).collect();
        walk(scope, &mut |node| {
            if count_argument(node, types).is_some_and(|argument| low.contains(&text(core(argument)))) {
                found.push(node.span);
            }
        });
    }
    found
}

/// The value of an integer literal, with digit separators and a type suffix removed.
fn literal(node: &SyntaxNode) -> Option<i64> {
    if node.kind != "literal" {
        return None;
    }
    let written: String = text(node).chars().filter(|c| *c != '_').collect();
    written.trim_end_matches(['u', 'U', 'l', 'L']).parse().ok()
}

/// The iteration count argument of a creation of the derivation.
fn count_argument<'a>(node: &'a SyntaxNode, types: &UnitTypeFacts) -> Option<&'a SyntaxNode> {
    if node.kind != "object_creation_expression" || !is_type(type_of(types, node), DERIVE) {
        return None;
    }
    children(child(node, "argument_list")?, "argument").nth(2)
}
