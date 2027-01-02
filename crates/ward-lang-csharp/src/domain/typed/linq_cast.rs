//! `linq-type-check-and-cast`: `source.Where(a => a is T).Cast<T>()` and
//! `source.Where(a => a is T).Select(b => (T)b)`, which `OfType<T>()` says in one call. The
//! lambdas must have one implicit parameter and an expression body, and the source must be an
//! array or a known collection of `System.Collections.Generic`.

use super::library::{FACT_KINDS, call_parts, core, type_of};
use crate::domain::syntax::{child, name_text, sole_descendant, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("linq-type-check-and-cast", (KINDS, &[FactKind::Type], find)),
];

pub(super) const KINDS: &[&str] = FACT_KINDS;

const SOURCES: [&str; 7] = ["IEnumerable", "List", "IList", "ICollection", "IReadOnlyList", "IReadOnlyCollection", "HashSet"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if cast_of_checked(node, types) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// A call of the shape `[source, '.', name, type arguments?]`, with its plain arguments.
struct Member<'a> {
    source: &'a SyntaxNode,
    name: String,
    type_arguments: Option<String>,
    args: Vec<&'a SyntaxNode>,
}

fn member_call(node: &SyntaxNode) -> Option<Member<'_>> {
    let (callee, args) = call_parts(node)?;
    let (source, name, type_arguments) = match callee.children.as_slice() {
        [source, dot, name] if text(dot) == "." => (source, text(name), None),
        [source, dot, name, list] if text(dot) == "." && list.kind == "type_argument_list" => (source, text(name), Some(text(list))),
        _ => return None,
    };
    Some(Member { source, name, type_arguments, args })
}

/// The parameter and the expression of a lambda with one implicit parameter and an expression body.
fn simple_lambda(argument: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let lambda = core(argument);
    let parameter = sole_descendant(child(lambda, "anonymous_function_signature")?, "implicit_anonymous_function_parameter")?;
    let body = child(lambda, "anonymous_function_body")?;
    let expression = core(body.children.first()?);
    (lambda.kind == "lambda_expression" && child(body, "block").is_none()).then(|| (name_text(parameter), expression))
}

/// The text of `T` in `parameter is T`.
fn checked_type(parameter: &str, body: &SyntaxNode) -> Option<String> {
    let [left, is, pattern] = body.children.as_slice() else { return None };
    (text(is) == "is" && text(left) == parameter).then(|| text(pattern))
}

/// The text of `T` in `(T)parameter`.
fn cast_type(parameter: &str, body: &SyntaxNode) -> Option<String> {
    let [open, ty, close, operand] = body.children.as_slice() else { return None };
    (body.kind == "cast_expression" && text(open) == "(" && text(close) == ")" && text(core(operand)) == parameter).then(|| text(ty))
}

/// Whether the source is an array or a known generic collection.
fn known_source(types: &UnitTypeFacts, source: &SyntaxNode) -> bool {
    type_of(types, source).is_some_and(|t| {
        t.array_depth > 0 || t.name.strip_prefix("System.Collections.Generic.").is_some_and(|n| SOURCES.contains(&n))
    })
}

/// Whether `node` is `source.Where(a => a is T)` followed by `Cast<T>()` or `Select(b => (T)b)`.
fn cast_of_checked(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(outer) = member_call(node) else { return false };
    let Some(inner) = member_call(core(outer.source)).filter(|i| i.name == "Where" && i.args.len() == 1) else { return false };
    let Some(checked) = simple_lambda(inner.args[0]).and_then(|(parameter, body)| checked_type(&parameter, body)) else { return false };
    if !known_source(types, inner.source) {
        return false;
    }
    match outer.name.as_str() {
        "Cast" => outer.args.is_empty() && outer.type_arguments.is_some_and(|t| t == format!("<{checked}>")),
        "Select" => outer.args.len() == 1 && simple_lambda(outer.args[0]).and_then(|(parameter, body)| cast_type(&parameter, body)) == Some(checked),
        _ => false,
    }
}
