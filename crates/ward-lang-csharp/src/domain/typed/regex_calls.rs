//! `regex-is-match-before-match`: an `if` that tests `IsMatch` and then calls `Match` with the same
//! pattern and input inside, so the expression runs twice where one `Match` and its `Success`
//! answer both. Both calls must resolve to `Regex` methods, and the receiver, pattern and input
//! must read the same twice.

use super::library::{FACT_KINDS, MemberCall, as_call, call_of, plain_if, stable_key};
use super::tree::DEFERRED;
use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("regex-is-match-before-match", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;
const REGEX: &str = "System.Text.RegularExpressions.Regex";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if let Some((condition, branch)) = plain_if(node)
        && let Some(test) = as_call(condition).filter(|c| is_regex_call(c, "IsMatch", types) && stable(c))
        && calls_in(branch).into_iter().any(|m| is_regex_call(&m, "Match", types) && same_call(&test, &m))
    {
        found.push(test.node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

fn is_regex_call(call: &MemberCall<'_>, name: &str, types: &UnitTypeFacts) -> bool {
    call.name == name && call_of(types, call.node, REGEX).is_some_and(|t| t.name == name)
}

fn stable(call: &MemberCall<'_>) -> bool {
    stable_key(call.receiver) && call.args.iter().all(|a| stable_key(a))
}

fn same_call(first: &MemberCall<'_>, second: &MemberCall<'_>) -> bool {
    text(first.receiver) == text(second.receiver) && first.args.len() == second.args.len() && first.args.iter().zip(&second.args).all(|(a, b)| text(a) == text(b))
}

/// The calls of the branch that do not run later, in a lambda or a local function.
fn calls_in(branch: &SyntaxNode) -> Vec<MemberCall<'_>> {
    let mut found = Vec::new();
    collect(branch, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<MemberCall<'a>>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    found.extend(as_call(node));
    node.children.iter().for_each(|c| collect(c, found));
}
