//! Checks of closures, ternaries and C random calls, as `SwiftAnonymousArgumentCheck`,
//! `SwiftVoidFunctionInTernaryCheck` and `SwiftWeakRandomCheck` find them.
use super::trees::{child, compact, leaves, token};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// `swift-anonymous-argument`: a `$0`-style argument inside a closure that spans lines.
#[must_use]
pub fn anonymous_argument(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit_anonymous(root, None, &mut found);
    found
}

fn visit_anonymous(node: &SyntaxNode, owner: Option<&SyntaxNode>, found: &mut Vec<Span>) {
    let scope = if node.kind == "closure_expression" { Some(node) } else { owner };
    let anonymous = node.children.is_empty() && token(node).is_some_and(is_anonymous);
    if anonymous && scope.is_some_and(|closure| closure.span.end_line() > closure.span.start_line()) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| visit_anonymous(child, scope, found));
}

fn is_anonymous(text: &str) -> bool {
    text.strip_prefix('$').is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// `swift-void-function-in-ternary`: a ternary statement whose branches are both calls and whose
/// value is discarded.
#[must_use]
pub fn void_function_in_ternary(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    collect_ternaries(root, &mut Vec::new(), &mut found);
    found
}

fn collect_ternaries<'a>(node: &'a SyntaxNode, ancestors: &mut Vec<&'a SyntaxNode>, found: &mut Vec<Span>) {
    if node.kind == "binary_expressions"
        && is_void_ternary(node, ancestors)
        && let Some(question) = ternary_question(node)
    {
        found.push(question.span);
    }
    ancestors.push(node);
    node.children.iter().for_each(|child| collect_ternaries(child, ancestors, found));
    ancestors.pop();
}

fn conditional(binary: &SyntaxNode) -> Option<usize> {
    binary.children.iter().position(|part| part.kind == "conditional_operator")
}

fn is_void_ternary(list: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    list.children
        .iter()
        .find(|item| item.kind == "binary_expression" && conditional(item).is_some())
        .is_some_and(|item| branches_are_calls(item) && is_discarded(ancestors) && !assigns(list))
}

fn branches_are_calls(binary: &SyntaxNode) -> bool {
    let Some(operator) = conditional(binary) else {
        return false;
    };
    let parts = &binary.children;
    child(&parts[operator], "expression").is_some_and(is_call) && parts.get(operator + 1).is_some_and(is_call)
}

fn is_call(expression: &SyntaxNode) -> bool {
    let text = compact(expression);
    text.ends_with(')') && text.contains('(')
}

/// An operator token is split into characters, so the assignment is read from the text: an `=`
/// with no `=!<>~` before it and no `=` after it.
fn assigns(list: &SyntaxNode) -> bool {
    let text: Vec<char> = compact(list).chars().collect();
    let shift = |i: usize| i >= 2 && text[i - 1] == text[i - 2] && "<>".contains(text[i - 1]);
    (0..text.len()).any(|i| {
        text[i] == '=' && (i == 0 || !"=!<>~".contains(text[i - 1]) || shift(i)) && text.get(i + 1) != Some(&'=')
    })
}

fn ternary_question(list: &SyntaxNode) -> Option<&SyntaxNode> {
    list.children
        .iter()
        .filter(|item| item.kind == "binary_expression")
        .flat_map(|item| item.children.iter())
        .filter(|part| part.kind == "conditional_operator")
        .flat_map(leaves)
        .find(|leaf| token(leaf) == Some("?"))
}

/// Whether the expression whose ancestors are given is a statement of its own, as
/// `SwiftDiscardedStatement` decides it.
fn is_discarded(ancestors: &[&SyntaxNode]) -> bool {
    for index in (0..ancestors.len()).rev() {
        let kind = ancestors[index].kind.as_str();
        if kind == "statement" {
            return !is_sole_body_expression(ancestors, index)
                && !is_branch_value(ancestors, index)
                && !has_value_keyword(ancestors[index]);
        }
        if kind != "expression" && !kind.ends_with("_expression") && kind != "binary_expressions" {
            return false;
        }
    }
    false
}

fn is_sole_body_expression(ancestors: &[&SyntaxNode], index: usize) -> bool {
    let owner = ancestors[..index].iter().rposition(|a| a.kind == "statements");
    let count = owner.map_or(0, |owner| direct_statements(ancestors[owner]));
    let in_body = ancestors[..index]
        .iter()
        .any(|a| matches!(a.kind.as_str(), "closure_expression" | "function_body" | "getter_clause"));
    count == 1 && (in_body || owner.is_some_and(|owner| is_accessor_body(ancestors, owner)))
}

/// Whether the statements at `owner` are the body of a computed property or a subscript, whose
/// single expression is its value.
fn is_accessor_body(ancestors: &[&SyntaxNode], owner: usize) -> bool {
    let kind = |back: usize| owner.checked_sub(back).map(|index| ancestors[index].kind.as_str());
    kind(1) == Some("code_block") && matches!(kind(2), Some("variable_declaration" | "subscript_declaration"))
}

/// Whether the statement at `index` is the only one of a branch of an `if` or a `switch` that is
/// used as a value.
fn is_branch_value(ancestors: &[&SyntaxNode], index: usize) -> bool {
    let Some(owner) = ancestors[..index].iter().rposition(|a| a.kind == "statements") else {
        return false;
    };
    if direct_statements(ancestors[owner]) != 1 {
        return false;
    }
    let mut at = owner;
    while at > 0 && matches!(ancestors[at - 1].kind.as_str(), "code_block" | "else_clause" | "switch_case" | "switch_cases") {
        at -= 1;
    }
    while at > 0 && matches!(ancestors[at - 1].kind.as_str(), "if_statement" | "else_clause" | "switch_statement") {
        at -= 1;
    }
    if at == owner || at == 0 {
        return false;
    }
    match ancestors[at - 1].kind.as_str() {
        "primary_expression" => true,
        "branch_statement" => at >= 2 && ancestors[at - 2].kind == "statement" && is_returned(ancestors, at - 2),
        _ => false,
    }
}

/// Whether the statement at `index` is the value of the property, subscript or function with a
/// result that holds it.
fn is_returned(ancestors: &[&SyntaxNode], index: usize) -> bool {
    let Some(owner) = ancestors[..index].iter().rposition(|a| a.kind == "statements") else {
        return false;
    };
    if direct_statements(ancestors[owner]) != 1 {
        return false;
    }
    let returns = ancestors[..owner].iter().rev().find(|a| a.kind == "function_declaration");
    let function_body = owner >= 2 && ancestors[owner - 2].kind == "function_body";
    is_accessor_body(ancestors, owner)
        || (function_body && returns.is_some_and(|f| child(f, "function_signature").is_some_and(|s| child(s, "function_result").is_some())))
        || is_branch_value(ancestors, index)
}

fn direct_statements(node: &SyntaxNode) -> usize {
    node.children
        .iter()
        .map(|child| match child.kind.as_str() {
            "statement" => 1,
            "statements" | "statements_impl" => direct_statements(child),
            _ => 0,
        })
        .sum()
}

fn has_value_keyword(statement: &SyntaxNode) -> bool {
    statement
        .children
        .iter()
        .flat_map(leaves)
        .any(|leaf| matches!(token(leaf), Some("return" | "let" | "var")))
}

const NAMES: &str = "rand|random|srand|srandom|drand48|lrand48";
static CALL: LazyLock<Option<Regex>> = LazyLock::new(|| compile(&format!("(?:^|[^A-Za-z0-9_.])({NAMES})\\(")));
static DECLARATION: LazyLock<Option<Regex>> = LazyLock::new(|| compile(&format!("\\bfunc\\s+({NAMES})\\b")));
static SEED: LazyLock<Option<Regex>> = LazyLock::new(|| compile("\\bsrand48\\(\\s*([0-9]+|[A-Za-z_][A-Za-z0-9_]*)\\s*\\)"));

/// The pattern, or none if it does not compile (the constants do).
fn compile(pattern: &str) -> Option<Regex> {
    Regex::new(pattern).ok()
}

/// `swift-weak-random`: a call of a C random function, unless the file declares that name itself
/// or seeds `drand48`/`lrand48` with a constant or a parameter for repeatable data.
pub struct WeakRandom {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for WeakRandom {
    fn matches(&self, _root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let text = unit.text();
        let seeded = seeded_for_repeatable_data(text);
        let declared: HashSet<&str> = DECLARATION.iter().flat_map(|declaration| declaration.captures_iter(text)).filter_map(|c| c.get(1)).map(|m| m.as_str()).collect();
        let mut found = Vec::new();
        let mut offset = 0;
        for (index, line) in text.split('\n').enumerate() {
            if let Some(name) = CALL.as_ref().and_then(|call| call.captures(line)).and_then(|c| c.get(1))
                && !declared.contains(name.as_str())
                && !(seeded && name.as_str().ends_with("rand48"))
            {
                let start = utf16(&line[..name.start()]);
                let end = start + utf16(name.as_str());
                if let Ok(span) = Span::new(index + 1, start + 1, index + 1, end + 1, offset + start, offset + end) {
                    found.push(RuleMatch::at(span, self.message.clone()));
                }
            }
            offset += utf16(line) + 1;
        }
        found
    }
}

fn utf16(text: &str) -> usize {
    text.encode_utf16().count()
}

fn seeded_for_repeatable_data(text: &str) -> bool {
    SEED.iter().flat_map(|seed| seed.captures_iter(text)).filter_map(|c| c.get(1)).any(|argument| {
        let argument = argument.as_str();
        argument.starts_with(|c: char| c.is_ascii_digit()) || is_parameter(text, argument)
    })
}

fn is_parameter(text: &str, name: &str) -> bool {
    let pattern = format!("(?:init|func\\s+\\w+)\\s*\\([^)]*\\b{}\\s*:", regex::escape(name));
    Regex::new(&pattern).is_ok_and(|parameter| parameter.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_anonymous_argument_needs_digits_after_the_dollar() {
        assert!(is_anonymous("$0") && is_anonymous("$12"));
        assert!(!is_anonymous("$") && !is_anonymous("$a") && !is_anonymous("x0"));
    }

    #[test]
    fn a_seed_counts_when_it_is_a_constant_or_a_parameter() {
        assert!(seeded_for_repeatable_data("srand48(42)"));
        assert!(seeded_for_repeatable_data("func f(seed: Int) { srand48(seed) }"));
        assert!(!seeded_for_repeatable_data("srand48(time(nil))"));
        assert!(!seeded_for_repeatable_data("let s = 1; srand48(s)"));
    }
}
