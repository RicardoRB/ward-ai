//! A protocol or a cipher mode that the code only tests or takes away: `mode == CipherMode.ECB`,
//! `case CipherMode.ECB:`, `flags &= ~SslProtocols.Tls`, `(flags & SslProtocols.Tls) != 0`.

use crate::domain::query::path_to;
use crate::domain::syntax::{child, children, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// What has happened to the value on the way up.
#[derive(Clone, Copy)]
enum Value {
    Itself,
    /// Under a `~`: removed if it is then `&`ed.
    Inverted,
    /// `&`ed with another: a test if the result is compared.
    Masked,
}

/// Whether the value is only compared or removed, and what the comparison lets through does not use
/// the value it was compared with.
pub(super) fn only(path: &[&SyntaxNode]) -> bool {
    compared(path) && !guards_a_use(path)
}

fn compared(path: &[&SyntaxNode]) -> bool {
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

/// The `every mode of the line` form, for a rule that gives one match for each line: each
/// `CipherMode` it looks for on the line is only compared, and nothing else on it is a match.
pub(super) fn every_one_of_the_line(root: &SyntaxNode, span: &Span, line: &str) -> bool {
    if line.contains(".Create(") || line.contains("CryptoServiceProvider") {
        return false;
    }
    let modes: Vec<usize> = line.match_indices("CipherMode.").filter(|(at, name)| ["ECB", "OFB", "CFB"].iter().any(|mode| line[at + name.len()..].starts_with(mode))).map(|(at, _)| line[..at].chars().count()).collect();
    let Some(first) = modes.first() else { return false };
    modes.iter().all(|column| {
        let column = span.start_column() + column - first;
        let offset = span.start_offset();
        let at = Span::new(span.start_line(), column, span.start_line(), column, offset, offset + 1).unwrap_or(*span);
        only(&path_to(root, &at))
    })
}

/// Whether the value compared with is used where the comparison leads: `if (m == CipherMode.ECB)
/// { a.Mode = m; }` uses the mode it names.
fn guards_a_use(path: &[&SyntaxNode]) -> bool {
    let Some(at) = path.iter().rposition(|node| compares(node) || matches!(node.kind.as_str(), "switch_label" | "switch_expression_arm")) else { return false };
    let subjects = subjects(path, at);
    !subjects.is_empty() && led_to(path, at).into_iter().any(|branch| uses(branch, &subjects))
}

/// The names that the comparison at `at` of `path` tests.
fn subjects(path: &[&SyntaxNode], at: usize) -> Vec<String> {
    let node = path[at];
    let tested: Option<&SyntaxNode> = match node.kind.as_str() {
        "switch_label" => path[..at].iter().rev().find(|n| n.kind == "switch_statement").and_then(|n| child(n, "selector_expression")),
        "switch_expression_arm" => path[..at].iter().rev().find(|n| n.children.get(1).is_some_and(|k| text(k) == "switch")).and_then(|n| n.children.first()),
        _ => Some(node),
    };
    let mut found = Vec::new();
    if let Some(tested) = tested {
        names(tested, &mut found);
    }
    found
}

fn names(node: &SyntaxNode, found: &mut Vec<String>) {
    let written = text(node);
    let constant = ["CipherMode.", "SslProtocols.", "SecurityProtocolType."].iter().any(|kind| written.contains(&format!("{kind}")));
    let plain = written.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && written.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'));
    if plain && !constant {
        found.push(written);
        return;
    }
    node.children.iter().for_each(|part| names(part, found));
}

/// The code that the comparison at `at` of `path` decides.
fn led_to<'a>(path: &[&'a SyntaxNode], at: usize) -> Vec<&'a SyntaxNode> {
    for above in (0..=at).rev() {
        let node = path[above];
        match node.kind.as_str() {
            "switch_section" => return children(node, "statement_list").collect(),
            "switch_expression_arm" => return node.children.last().into_iter().collect(),
            "conditional_expression" if node.children.len() > 1 => return node.children.iter().skip(1).collect(),
            "if_statement" => return decided_by(path, above),
            _ => {}
        }
    }
    Vec::new()
}

/// The branches of the `if` at `at`, and what follows it where a branch leaves the block.
fn decided_by<'a>(path: &[&'a SyntaxNode], at: usize) -> Vec<&'a SyntaxNode> {
    let node = path[at];
    let mut found: Vec<&SyntaxNode> = children(node, "embedded_statement").collect();
    let leaves = found.len() == 1 && ["return", "throw", "continue", "break"].iter().any(|way| has_below(found[0], way));
    if leaves && let Some(list) = path[..at].iter().rev().find(|n| n.kind == "statement_list") {
        found.extend(list.children.iter().filter(|statement| statement.span.start_offset() >= node.span.end_offset()));
    }
    found
}

fn has_below(node: &SyntaxNode, token: &str) -> bool {
    (node.children.is_empty() && text(node) == token) || node.children.iter().any(|part| has_below(part, token))
}

/// Whether `node` gives one of `subjects` as a value: assigns it, passes it or returns it.
fn uses(node: &SyntaxNode, subjects: &[String]) -> bool {
    if node.kind == "throw_statement" || text(node).starts_with("nameof(") {
        return false;
    }
    let given = |value: Option<&SyntaxNode>| value.is_some_and(|value| subjects.contains(&text(value)));
    let gives = match node.kind.as_str() {
        "argument_value" | "local_variable_initializer" => subjects.contains(&text(node)),
        "expression" => node.children.len() > 1 && given(node.children.last()),
        "member_initializer" | "return_statement" => node.children.iter().any(|part| subjects.contains(&text(part))),
        "conditional_expression" => node.children.iter().skip(1).any(|part| subjects.contains(&text(part))),
        "switch_expression_arm" => given(node.children.last()),
        _ => false,
    };
    gives || node.children.iter().any(|part| uses(part, subjects))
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
