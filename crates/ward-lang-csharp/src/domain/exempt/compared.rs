//! A protocol or a cipher mode that the code only tests or takes away: `mode == CipherMode.ECB`,
//! `case CipherMode.ECB:`, `flags &= ~SslProtocols.Tls`, `(flags & SslProtocols.Tls) != 0`.

use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::SyntaxNode;

/// What has happened to the value on the way up.
#[derive(Clone, Copy)]
enum Value {
    Itself,
    /// Under a `~`: removed if it is then `&`ed.
    Inverted,
    /// `&`ed with another: a test if the result is compared.
    Masked,
}

pub(super) fn only(path: &[&SyntaxNode]) -> bool {
    let mut value = Value::Itself;
    for pair in path.windows(2).rev() {
        let (node, under) = (pair[0], pair[1]);
        if node.kind.ends_with("pattern") {
            return matches!(value, Value::Itself);
        }
        if hands_on(node, under) {
            continue;
        }
        value = match step(value, node) {
            Step::Up(next) => next,
            Step::Done(found) => return found,
        };
    }
    false
}

/// Whether `node` is its child `under` and nothing more: `CipherMode.ECB` is one value.
fn hands_on(node: &SyntaxNode, under: &SyntaxNode) -> bool {
    let member_access = node.kind == "primary_expression" && node.children.get(1).is_some_and(|dot| text(dot) == ".");
    node.children.len() == 1 || member_access || in_parentheses(node, under)
}

/// What the operator of `node` does with the value under it.
enum Step {
    Up(Value),
    /// Whether the value is only compared or removed.
    Done(bool),
}

fn step(value: Value, node: &SyntaxNode) -> Step {
    match value {
        Value::Itself => of_itself(node),
        Value::Inverted => Step::Done(has(node, "&") || node.children.iter().any(|child| child.kind == "assignment_operator" && text(child) == "&=")),
        Value::Masked if has(node, "|") => Step::Up(value),
        Value::Masked => Step::Done(compares(node)),
    }
}

fn of_itself(node: &SyntaxNode) -> Step {
    if compares(node) || is_argument_of_has_flag(node) {
        Step::Done(true)
    } else if has(node, "|") {
        Step::Up(Value::Itself)
    } else if has(node, "~") {
        Step::Up(Value::Inverted)
    } else if has(node, "&") {
        Step::Up(Value::Masked)
    } else {
        Step::Done(false)
    }
}

fn has(node: &SyntaxNode, token: &str) -> bool {
    node.children.iter().any(|child| text(child) == token)
}

fn compares(node: &SyntaxNode) -> bool {
    has(node, "==") || has(node, "!=") || has(node, "is")
}

/// `(under)`.
fn in_parentheses(node: &SyntaxNode, under: &SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [open, inner, close] if text(open) == "(" && text(close) == ")" && std::ptr::eq(inner, under))
}

/// `value.HasFlag(…)`.
fn is_argument_of_has_flag(node: &SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [callee, open, ..] if text(open) == "(" && text(callee).ends_with(".HasFlag"))
}
