//! SQL text built with `format!` and handed to a query method, unless every value placed in the text is a literal or a
//! `const`/`static` item: such a statement is fixed at compile time and no run-time value can change it.
use super::Found;
use crate::domain::trees::{child, children, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const METHODS: [&str; 13] = [
    "execute",
    "execute_batch",
    "batch_execute",
    "prepare",
    "prepare_cached",
    "query",
    "query_row",
    "query_one",
    "query_opt",
    "query_map",
    "query_as",
    "query_scalar",
    "sql_query",
];
const FUNCTIONS: [&str; 4] = ["query", "query_as", "query_scalar", "sql_query"];

/// The check of a shape that finds a query method handed a binding of a `format!`, without the
/// matches whose text is fixed at compile time.
struct RuntimeText {
    inner: Box<dyn RuleCheck>,
}

/// `inner`, without the matches whose binding, one that is not `mut` and so takes no more text,
/// holds a `format!` of literals and constants only.
#[must_use]
pub fn without_constant_text(inner: Box<dyn RuleCheck>) -> Box<dyn RuleCheck> {
    Box::new(RuntimeText { inner })
}

impl RuleCheck for RuntimeText {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let found = self.inner.matches(root, unit).into_iter();
        found.filter(|found| !found.span.as_ref().is_some_and(|call| holds_constant_text(root, call))).collect()
    }
}

/// Whether the block at `span` passes `format!` bindings to queries and every one of them is constant.
fn holds_constant_text(root: &SyntaxNode, span: &Span) -> bool {
    let mut texts = Vec::new();
    formatted_bindings(root, root, span, &mut texts);
    !texts.is_empty() && texts.into_iter().all(constant_binding)
}

/// The `let`s of a `format!` that the query calls inside `span` pass, by name.
fn formatted_bindings<'a>(root: &'a SyntaxNode, node: &SyntaxNode, span: &Span, found: &mut Vec<&'a SyntaxNode>) {
    let inside = span.start_offset() <= node.span.start_offset() && node.span.end_offset() <= span.end_offset();
    if inside && node.kind == "expression" && let Some(argument) = query_argument(node) {
        let mut bindings = Vec::new();
        bindings_before(root, text(argument).trim_start_matches('&'), &node.span, &mut bindings);
        found.extend(bindings.pop().filter(|statement| format_of(statement).is_some()));
    }
    node.children.iter().for_each(|c| formatted_bindings(root, c, span, found));
}

fn format_of(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let invocation = child(child(statement, "expression")?, "macroInvocation")?;
    (child(invocation, "simplePath").map(text).as_deref() == Some("format")).then_some(invocation)
}

/// A binding that takes no more text (not `mut`) and whose `format!` holds only constants.
fn constant_binding(statement: &SyntaxNode) -> bool {
    let mutable = find(statement, "identifierPattern").is_some_and(|pattern| child(pattern, "'mut'").is_some());
    !mutable && format_of(statement).is_some_and(constant_only)
}

/// The `let`s of `name` that are in scope at `span`, in a block around it and written before it, the last one last.
fn bindings_before<'a>(node: &'a SyntaxNode, name_bound: &str, span: &Span, bindings: &mut Vec<&'a SyntaxNode>) {
    let inside = node.span.start_offset() <= span.start_offset() && span.end_offset() <= node.span.end_offset();
    if !inside {
        return;
    }
    for member in &node.children {
        let statement = find_let(member).filter(|l| l.span.end_offset() <= span.start_offset());
        let bound = statement.and_then(|l| find(l, "identifierPattern")).and_then(|p| child(p, "identifier"));
        if bound.is_some_and(|identifier| name(identifier) == name_bound) {
            bindings.extend(statement);
        }
        bindings_before(member, name_bound, span, bindings);
    }
}

/// The `let` that a member of a block is, directly or as a `statement`.
fn find_let(member: &SyntaxNode) -> Option<&SyntaxNode> {
    match member.kind.as_str() {
        "letStatement" => Some(member),
        "statement" => child(member, "letStatement"),
        _ => None,
    }
}

/// A query method or function that takes SQL text built with `format!` from a value that is not fixed at compile time.
pub(crate) fn sql_string_formatting(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "expression"
        && let Some(format) = formatted_argument(node)
        && !constant_only(format)
    {
        found.push(Found::unsure(node.span));
    }
    node.children.iter().for_each(|c| visit(c, found));
}

/// The `format!` call that is the first argument (possibly borrowed) of a query method or function call.
fn formatted_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let first = query_argument(call)?;
    let target = child(first, "expression").filter(|_| child(first, "'&'").is_some()).unwrap_or(first);
    let invocation = child(target, "macroInvocation")?;
    (child(invocation, "simplePath").map(text).as_deref() == Some("format")).then_some(invocation)
}

/// The first argument of a query method or function call.
fn query_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let params = child(call, "callParams")?;
    let callee = if let Some(segment) = call_method(call) {
        METHODS.contains(&segment.as_str()).then_some(())
    } else {
        call_function(call).filter(|last| FUNCTIONS.contains(&last.as_str())).map(|_| ())
    };
    callee?;
    child(params, "expression")
}

/// The name of the method a call expression calls, when it is `receiver.name(...)`.
fn call_method(call: &SyntaxNode) -> Option<String> {
    child(call, "'.'")?;
    child(call, "pathExprSegment").and_then(|s| find(s, "identifier")).map(name)
}

/// The last segment of the path a call expression calls, when it is `path(...)`.
fn call_function(call: &SyntaxNode) -> Option<String> {
    let callee = child(call, "expression")?;
    let path = child(child(callee, "pathExpression")?, "pathInExpression")?;
    children(path, "pathExprSegment").last().and_then(|s| find(s, "identifier")).map(name)
}

/// Whether every argument of the `format!` call, and every name its placeholders capture, is fixed at compile time.
fn constant_only(invocation: &SyntaxNode) -> bool {
    let Some(arguments) = child(invocation, "delimTokenTree") else { return false };
    let mut expressions = children(arguments, "expression");
    let Some(template) = expressions.next().map(text).and_then(|literal| template_of(&literal)) else {
        return false;
    };
    let named: Vec<(String, bool)> = children(arguments, "macroNamedArgument")
        .map(|named| {
            let label = child(named, "identifier").map(name).unwrap_or_default();
            (label, child(named, "expression").is_some_and(|value| fixed(&text(value))))
        })
        .collect();
    expressions.all(|argument| fixed(&text(argument)))
        && named.iter().all(|(_, constant)| *constant)
        && captured_names(&template)
            .iter()
            .all(|captured| screaming_case(captured) || named.iter().any(|(label, _)| label == captured))
}

/// The text between the quotes of a string literal, and whether escapes apply to it.
fn template_of(literal: &str) -> Option<(String, bool)> {
    if let Some(inner) = literal.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Some((inner.to_owned(), true));
    }
    let raw = literal.strip_prefix('r')?;
    let hashes = raw.chars().take_while(|c| *c == '#').count();
    let body = raw[hashes..].strip_prefix('"')?;
    let inner = body.strip_suffix(&"#".repeat(hashes))?.strip_suffix('"')?;
    Some((inner.to_owned(), false))
}

/// A literal, or a path to an item whose name is written in upper case, as a `const` or `static` is.
fn fixed(argument: &str) -> bool {
    let bare = argument.trim_start_matches('&');
    literal(bare) || path_to_constant(bare)
}

fn literal(text: &str) -> bool {
    let number = text.strip_prefix('-').unwrap_or(text);
    text.starts_with('"')
        || (text.starts_with('\'') && text.ends_with('\'') && text.len() > 2)
        || text == "true"
        || text == "false"
        || number.chars().next().is_some_and(|c| c.is_ascii_digit())
        && number.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

fn path_to_constant(text: &str) -> bool {
    text.split("::").all(|segment| !segment.is_empty() && segment.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        && text.rsplit("::").next().is_some_and(screaming_case)
}

fn screaming_case(name: &str) -> bool {
    name.chars().any(|c| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// The names that the placeholders of a format string read from the scope: `{name}`, and the `width$` and `prec$` of a
/// specification. Positional placeholders take the arguments, which are checked on their own.
fn captured_names((template, escapes): &(String, bool)) -> Vec<String> {
    let chars: Vec<char> = template.chars().collect();
    let mut names = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '\\' if *escapes => at += skip_escape(&chars[at..]),
            '{' if chars.get(at + 1) == Some(&'{') => at += 2,
            '{' => {
                let end = chars[at..].iter().position(|c| *c == '}').map_or(chars.len(), |p| at + p);
                let inner: String = chars[at + 1..end.min(chars.len())].iter().collect();
                names.extend(placeholder_names(&inner));
                at = end + 1;
            }
            _ => at += 1,
        }
    }
    names
}

fn skip_escape(rest: &[char]) -> usize {
    if rest.get(1) == Some(&'u') && rest.get(2) == Some(&'{') {
        return rest.iter().position(|c| *c == '}').map_or(rest.len(), |p| p + 1);
    }
    2
}

fn placeholder_names(inner: &str) -> Vec<String> {
    let (argument, spec) = inner.split_once(':').unwrap_or((inner, ""));
    let mut names = vec![argument.trim().to_owned()];
    names.extend(spec.split('$').collect::<Vec<_>>().split_last().map_or_else(Vec::new, |(_, before)| {
        before.iter().filter_map(|part| trailing_identifier(part)).collect()
    }));
    names.retain(|n| n.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_'));
    names
}

fn trailing_identifier(part: &str) -> Option<String> {
    let name: String = part.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
    (!name.is_empty()).then_some(name)
}
