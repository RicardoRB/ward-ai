//! The equality guards of Kotlin: where a condition holds only when a value equals one of a few
//! string literals, the value is that literal and counts as clean.

use super::syntax::{child, parts, text, token_text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The name that is one of a few literals wherever `condition` evaluates to `when`: a disjunction
/// of comparisons with literals fixes it when true, and a conjunction of their negations when
/// false. A conjunction fixes it when one conjunct does.
pub(super) fn fixed(condition: &SyntaxNode, when: bool) -> Option<String> {
    let node = peel(condition);
    match node.kind.as_str() {
        "parenthesizedExpression" => fixed(parts(node).get(1)?, when),
        "prefixUnaryExpression" => negated(node, when),
        "disjunction" | "conjunction" => logical(node, when),
        "equalityComparison" => compared(node, when),
        "postfixUnaryExpression" if when => equals_call(node),
        _ => None,
    }
}

/// The name that every one of the `when` conditions fixes: literals compared with `subject`, or,
/// without a subject, conditions that are true only for a literal.
pub(super) fn of_when_entry(subject: Option<&SyntaxNode>, conditions: &[&SyntaxNode]) -> Option<String> {
    let mut names = conditions.iter().map(|condition| match subject {
        Some(subject) => is_literal(condition).then(|| name_of(subject)).flatten(),
        None => fixed(condition, true),
    });
    let first = names.next()??;
    names.all(|name| name.as_ref() == Some(&first)).then_some(first)
}

/// The argument of a `require(..)` or `check(..)` statement.
pub(super) fn asserted(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let call = peel(statement);
    let [callee, operation] = parts(call)[..] else {
        return None;
    };
    if !matches!(text(callee).as_str(), "require" | "check") {
        return None;
    }
    arguments(operation)?.first().copied()
}

fn negated(node: &SyntaxNode, when: bool) -> Option<String> {
    let [operator, operand] = parts(node)[..] else {
        return None;
    };
    (text(operator) == "!").then(|| fixed(operand, !when)).flatten()
}

fn logical(node: &SyntaxNode, when: bool) -> Option<String> {
    let mut names = parts(node)
        .into_iter()
        .filter(|part| !part.children.is_empty())
        .map(|operand| fixed(operand, when));
    if (node.kind == "conjunction") == when {
        return names.find_map(|name| name);
    }
    let first = names.next()??;
    names.all(|name| name.as_ref() == Some(&first)).then_some(first)
}

fn compared(node: &SyntaxNode, when: bool) -> Option<String> {
    let [left, operator, right] = parts(node)[..] else {
        return None;
    };
    let wanted = if when { "==" } else { "!=" };
    (text(operator) == wanted).then(|| one_literal(left, right)).flatten()
}

/// `a.equals(b)` with one argument.
fn equals_call(node: &SyntaxNode) -> Option<String> {
    let [receiver, operation] = parts(node)[..] else {
        return None;
    };
    let [access, member] = parts(operation)[..] else {
        return None;
    };
    let [name, suffix] = parts(peel(member))[..] else {
        return None;
    };
    if text(access) != "." || text(name) != "equals" {
        return None;
    }
    let [argument] = arguments(suffix)?[..] else {
        return None;
    };
    one_literal(receiver, argument)
}

/// The arguments of a call suffix.
fn arguments(suffix: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let mut node = suffix;
    while node.kind != "valueArguments" {
        node = child(node, "valueArguments").or_else(|| parts(node).first().copied())?;
        if node.children.is_empty() {
            return None;
        }
    }
    Some(parts(node).into_iter().filter(|part| !part.children.is_empty()).collect())
}

/// The name on one side when the other side is a literal.
fn one_literal(left: &SyntaxNode, right: &SyntaxNode) -> Option<String> {
    match (is_literal(left), is_literal(right)) {
        (true, false) => name_of(right),
        (false, true) => name_of(left),
        _ => None,
    }
}

fn name_of(node: &SyntaxNode) -> Option<String> {
    let node = peel(node);
    (node.kind == "simpleIdentifier").then(|| text(node))
}

/// A one-line string literal without a template.
fn is_literal(node: &SyntaxNode) -> bool {
    let node = peel(node);
    node.kind == "lineStringLiteral"
        && parts(node).into_iter().all(|part| {
            part.children.is_empty()
                || (part.kind == "lineStringContent"
                    && parts(part).iter().all(|token| !token_text(token).starts_with('$')))
        })
}

/// The node below the wrappers that hold nothing but one other node.
fn peel(node: &SyntaxNode) -> &SyntaxNode {
    match parts(node)[..] {
        [only] if !only.children.is_empty() => peel(only),
        _ => node,
    }
}
