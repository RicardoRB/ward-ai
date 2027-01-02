//! `String lower(String s) { return s.toLowerCase(); }` beside `lower(String, Locale)`: the
//! overload without a `Locale` offers the default locale on purpose, to a caller who asks for it
//! by leaving the locale out.
use crate::domain::checks::bindings::{plain_name, unwrapped};
use crate::domain::checks::jnodes::{kids, name};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const STATEMENT: &str = "statement";
const BLOCK_STATEMENT: &str = "blockStatement";

/// Whether the case call at `visit` is all that a method does with its only parameter, and its
/// type also declares the method with a `Locale`.
pub(crate) fn locale_overload_delegate(visit: &Visit, types: &UnitTypeFacts) -> bool {
    let Some(method) = visit
        .ancestors
        .iter()
        .rposition(|node| node.kind == "methodDeclaration")
    else {
        return false;
    };
    let declaration = visit.ancestors[method];
    only_parameter(declaration).is_some_and(|parameter| {
        returns_only(declaration, visit.node, &parameter)
            && has_locale_overload(&visit.ancestors[..method], &name(declaration), types)
    })
}

fn only_parameter(method: &SyntaxNode) -> Option<String> {
    let list = method.child("formalParameters")?;
    let parameters: Vec<&SyntaxNode> = list
        .children
        .iter()
        .flat_map(|child| match child.kind.as_str() {
            "formalParameterList" => kids(child, "formalParameter"),
            "formalParameter" => vec![child],
            _ => Vec::new(),
        })
        .collect();
    let [only] = parameters.as_slice() else {
        return None;
    };
    Some(text(only.child("variableDeclaratorId")?))
}

/// Whether the body returns the case call of `parameter`, at most after a null guard.
fn returns_only(method: &SyntaxNode, call: &SyntaxNode, parameter: &str) -> bool {
    let receiver = call.children.first().and_then(plain_name);
    if receiver.as_deref() != Some(parameter) {
        return false;
    }
    let statements = method.child("methodBody")
        .and_then(|body| body.child("block"))
        .map(|block| kids(block, BLOCK_STATEMENT))
        .unwrap_or_default();
    let returned = match statements.as_slice() {
        [last] => returned_value(last),
        [guard, last] if is_null_guard(guard, parameter) => returned_value(last),
        _ => None,
    };
    returned.is_some_and(|value| gives(unwrapped(value), call, parameter))
}

fn returned_value(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let statement = statement.child(STATEMENT).unwrap_or(statement);
    statement.child("'return'")?;
    statement.child(EXPRESSION)
}

/// Whether the value is the call, or a ternary that picks between it and nothing on a null check.
fn gives(value: &SyntaxNode, call: &SyntaxNode, parameter: &str) -> bool {
    if value.span == call.span {
        return true;
    }
    let [test, question, first, _, second] = value.children.as_slice() else {
        return false;
    };
    let other = match null_test(test, parameter) {
        Some(true) if second.span == call.span => first,
        Some(false) if first.span == call.span => second,
        _ => return false,
    };
    question.kind == "'?'" && is_nothing(other, parameter)
}

/// `Some(true)` for `p == null`, `Some(false)` for `p != null`.
fn null_test(test: &SyntaxNode, parameter: &str) -> Option<bool> {
    let [left, operator, right] = unwrapped(test).children.as_slice() else {
        return None;
    };
    let equal = match operator.kind.as_str() {
        "'=='" => true,
        "'!='" => false,
        _ => return None,
    };
    let sides = [(left, right), (right, left)];
    sides
        .iter()
        .any(|(name, null)| plain_name(name).as_deref() == Some(parameter) && text(null) == "null")
        .then_some(equal)
}

fn is_nothing(value: &SyntaxNode, parameter: &str) -> bool {
    text(value) == "null" || plain_name(value).as_deref() == Some(parameter)
}

fn is_null_guard(statement: &SyntaxNode, parameter: &str) -> bool {
    let Some(guard) = statement.child(STATEMENT) else {
        return false;
    };
    let [keyword, _, test, _, then] = guard.children.as_slice() else {
        return false;
    };
    let body = then.child("block").map_or_else(|| vec![then], |block| kids(block, BLOCK_STATEMENT));
    keyword.kind == "'if'"
        && null_test(test, parameter) == Some(true)
        && matches!(body.as_slice(), [only] if returned_value(only).is_some_and(|v| is_nothing(v, parameter)))
}

fn has_locale_overload(ancestors: &[&SyntaxNode], method: &str, types: &UnitTypeFacts) -> bool {
    ancestors
        .iter()
        .rev()
        .find_map(|node| types.members_of(&node.span).filter(|_| node.kind.ends_with("Declaration")))
        .is_some_and(|members| {
            members
                .methods
                .iter()
                .any(|other| other.name == method && takes_string_and_locale(other))
        })
}

fn takes_string_and_locale(method: &CallTarget) -> bool {
    let mut names: Vec<&str> = method.parameters.iter().map(|p| p.name.as_str()).collect();
    names.sort_unstable();
    names == ["java.lang.String", "java.util.Locale"]
}
