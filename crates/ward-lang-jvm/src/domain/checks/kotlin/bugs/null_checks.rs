//! The potential-bug checks of null tests: a null check turned into `let`, a null check of a mutable
//! property that the body then asserts, and a nullable parameter that the function never accepts.
use super::{ATOMIC, OPERATION, POSTFIX, child, nodes};
use crate::domain::checks::finder_checks::Hit;
use crate::domain::checks::kotlin::source_tokens::expression;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

const BODY: &str = "controlStructureBody";
const NULL: &str = "null";
const IDENTIFIER: &str = "simpleIdentifier";

/// The name `n` of a condition `n != null` (or `n == null` for `equal`), from its joined text.
fn null_test(condition: &SyntaxNode, equal: bool) -> Option<String> {
    let written = text(condition);
    let name = written.strip_suffix(if equal { "==null" } else { "!=null" })?;
    let word = !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    word.then(|| name.to_owned())
}

/// `if (x != null) { ... } else null` and `if (x == null) null else y`, both `x?.let { ... }`.
pub fn use_let(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    nodes(root, "ifExpression")
        .into_iter()
        .filter(|node| {
            let parts = node.children.as_slice();
            let [_, _, condition, _, then, ..] = parts else { return false };
            let otherwise = parts.iter().skip_while(|part| part.kind != "'else'").nth(1);
            let (Some(otherwise), true) = (otherwise, then.kind == BODY) else { return false };
            (null_test(condition, false).is_some() && text(otherwise) == NULL) || (null_test(condition, true).is_some() && text(then) == NULL)
        })
        .map(|node| Hit::at(node.span))
        .collect()
}

/// The nullable `var` properties of a class: constructor `var` parameters and `var` members.
fn mutable_properties(class: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for node in nodes(class, "classParameter") {
        if node.children.iter().any(|part| part.kind == "'var'") && let Some(name) = child(node, IDENTIFIER) {
            names.insert(text(name));
        }
    }
    for node in nodes(class, "propertyDeclaration") {
        if node.children.iter().any(|part| part.kind == "'var'") && let Some(name) = nodes(node, IDENTIFIER).first() {
            names.insert(text(name));
        }
    }
    names
}

/// The names a function declares itself, which shadow a property of the class.
fn local_names(function: &SyntaxNode) -> BTreeSet<String> {
    let parameters = nodes(function, "parameter").into_iter().filter_map(|parameter| child(parameter, IDENTIFIER));
    let locals = nodes(function, "variableDeclaration").into_iter().filter_map(|declaration| child(declaration, IDENTIFIER));
    parameters.chain(locals).map(text).collect()
}

fn asserts_not_null(body: &SyntaxNode, name: &str) -> bool {
    nodes(body, POSTFIX).into_iter().any(|post| {
        post.children.windows(2).any(|pair| pair[0].kind == ATOMIC && text(&pair[0]) == name && pair[1].kind == OPERATION && text(&pair[1]) == "!!")
    })
}

/// `if (p != null)` on a mutable property `p` of the class whose body then asserts `p!!`: another
/// thread can set `p` to null between the check and the assertion.
pub fn null_check_on_mutable_property(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for class in nodes(root, "classDeclaration") {
        let properties = mutable_properties(class);
        for function in nodes(class, "functionDeclaration") {
            let shadowed = local_names(function);
            for branch in nodes(function, "ifExpression") {
                let [_, _, condition, _, then, ..] = branch.children.as_slice() else { continue };
                let Some(name) = null_test(condition, false) else { continue };
                if properties.contains(&name) && !shadowed.contains(&name) && asserts_not_null(then, &name) {
                    found.push(Hit::with(condition.span, name));
                }
            }
        }
    }
    found
}

/// The name `p` that a leading statement of a function fails on when it is null: `requireNotNull(p)`,
/// `checkNotNull(p)`, `p!!` (alone, in a chain, or as the value of a `val`), or `if (p == null) throw`.
fn asserted_name(statement: &SyntaxNode) -> Option<String> {
    if let Some(branch) = nodes(statement, "ifExpression").first().filter(|_| expression(statement, "ifExpression").is_some()) {
        let [_, _, condition, _, then] = branch.children.as_slice() else { return None };
        return (then.kind == BODY && text(then).starts_with("throw")).then(|| null_test(condition, true)).flatten();
    }
    let value = expression(statement, POSTFIX).or_else(|| nodes(statement, "propertyDeclaration").first().and_then(|declaration| child(declaration, "expression")).and_then(|value| expression(value, POSTFIX)))?;
    asserted_by_postfix(value)
}

fn asserted_by_postfix(post: &SyntaxNode) -> Option<String> {
    let [head, operation, ..] = post.children.as_slice() else { return None };
    if head.kind != ATOMIC || head.children.len() != 1 || head.children[0].kind != IDENTIFIER {
        return None;
    }
    let name = text(head);
    if text(operation) == "!!" {
        return Some(name);
    }
    let guard = matches!(name.as_str(), "requireNotNull" | "checkNotNull") && operation.kind == OPERATION;
    let argument = nodes(operation, "valueArgument").into_iter().next()?;
    let target = expression(argument, ATOMIC).filter(|atomic| atomic.children.len() == 1 && atomic.children[0].kind == IDENTIFIER)?;
    guard.then(|| text(target))
}

/// The nullable parameters of a function, by name, with the span of each.
fn nullable_parameters(function: &SyntaxNode) -> Vec<(String, ward_analysis_api::domain::ir::Span)> {
    let Some(list) = child(function, "functionValueParameters") else { return Vec::new() };
    list.children
        .iter()
        .filter(|part| part.kind == "functionValueParameter" && !part.children.iter().any(|c| c.kind == "'='"))
        .filter_map(|part| {
            let parameter = child(part, "parameter")?;
            let nullable = child(parameter, "type").is_some_and(|ty| child(ty, "nullableType").is_some());
            nullable.then(|| Some((text(child(parameter, IDENTIFIER)?), parameter.span))).flatten()
        })
        .collect()
}

/// Whether a function may be overridden, or is one that a supertype or platform fixes.
fn is_fixed_signature(function: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let modifiers = child(function, "functionModifierList").map(text).unwrap_or_default();
    let word = |name: &str| modifiers.contains(name);
    let in_interface = ancestors.iter().rev().find(|a| a.kind == "classDeclaration").is_some_and(|class| class.children.iter().any(|part| part.kind == "'interface'"));
    word("override") || word("open") || word("abstract") || word("external") || word("actual") || word("expect") || in_interface
}

/// The names asserted non-null by the leading statements of the body, or by an expression body
/// that starts with `p!!`. The scan stops at the first statement that is not such an assertion, so
/// an assertion below a branch or an early return is not read.
fn leading_assertions(function: &SyntaxNode) -> Vec<String> {
    let Some(body) = child(function, "functionBody") else { return Vec::new() };
    if let Some(value) = child(body, "expression") {
        return expression(value, POSTFIX).and_then(asserted_by_postfix).into_iter().collect();
    }
    let Some(statements) = child(body, "block").and_then(|block| child(block, "statements")) else { return Vec::new() };
    statements.children.iter().filter(|part| part.kind == "statement").map_while(asserted_name).collect()
}

/// A nullable parameter that the function's leading statements fail on when it is null: the type
/// promises more than the function accepts, so a caller learns at run time what a non-null type
/// would tell at compile time. Overridable functions and parameters with a default are skipped.
pub fn can_be_non_nullable(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    visits(root, &|kind| kind == "functionDeclaration")
        .into_iter()
        .filter(|visit| !is_fixed_signature(visit.node, &visit.ancestors))
        .flat_map(|visit| {
            let asserted = leading_assertions(visit.node);
            nullable_parameters(visit.node).into_iter().filter(move |(name, _)| asserted.contains(name)).map(|(name, span)| Hit::with(span, name))
        })
        .collect()
}
