//! The typed checks of void values: a void expression used as a value, and a callback that
//! returns a value where a void return is expected.

use super::promises::union_parts;
use super::void_promises::{plain_arguments, return_statements, returns_void};
use super::{ARGUMENTS, EXPRESSION, SEQUENCE, TypedFind, children, is_promise, type_of, walk};
use crate::domain::checks::lint::text::{has_token, is_token, nodes_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

fn is_last(node: &SyntaxNode, parent: &SyntaxNode) -> bool {
    parent.children.last().is_some_and(|last| std::ptr::eq(last, node))
}

/// Whether `node` is the right side of an assignment `target = node`.
fn is_assigned(node: &SyntaxNode, parent: &SyntaxNode) -> bool {
    parent.kind == EXPRESSION
        && matches!(parent.children.as_slice(), [_, operator, _] if is_token(Some(operator), "="))
        && is_last(node, parent)
}

/// Whether the expression `node` is used as a value: initialiser, assigned or passed value,
/// property value or the body of an arrow function.
fn is_value_position(node: &SyntaxNode, parent: &SyntaxNode) -> bool {
    let plain = !has_token(parent, "...");
    match parent.kind.as_str() {
        "variableDeclaration" | "argument" | "propertyAssignment" | "arrowFunctionBody" => {
            plain && is_last(node, parent)
        }
        _ => is_assigned(node, parent),
    }
}

/// Reports a call whose type is `void` where its result is used as a value.
#[derive(Debug, Clone)]
pub struct ConfusingVoidCheck {
    message: String,
}

impl ConfusingVoidCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl TypedFind for ConfusingVoidCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        walk(root, None, &mut |node, parent| {
            let is_void = node.kind == EXPRESSION
                && type_of(types, node).is_some_and(|ty| ty.array_depth == 0 && ty.name == "void");
            if is_void && parent.is_some_and(|parent| is_value_position(node, parent)) {
                found.push(RuleMatch::at(node.span, self.message.clone()));
            }
        });
        found
    }
}

/// Reports a function passed where a function returning void is expected, when it returns a
/// value of a known type that is not void, a promise or `any`.
#[derive(Debug, Clone)]
pub struct StrictVoidReturnCheck {
    message: String,
}

impl StrictVoidReturnCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The function an argument is, when it is an arrow function or a function expression that is
/// not async: its returned expressions.
fn returned_values(argument: &SyntaxNode) -> Vec<&SyntaxNode> {
    let Some(anonymous) = argument.children.first().filter(|first| first.kind == "anonymousFunction") else {
        return Vec::new();
    };
    let function = anonymous.children.iter().find(|child| child.kind == "arrowFunctionDeclaration");
    let is_async = has_token(anonymous, "async") || function.is_some_and(|function| has_token(function, "async"));
    if is_async || has_token(anonymous, "*") {
        return Vec::new();
    }
    let body = match function {
        Some(function) => children(function, "arrowFunctionBody").next(),
        None => children(anonymous, "functionBody").next(),
    };
    let Some(body) = body else {
        return Vec::new();
    };
    let direct: Vec<&SyntaxNode> = children(body, EXPRESSION).collect();
    if !direct.is_empty() {
        return direct;
    }
    return_statements(body)
        .into_iter()
        .flat_map(|statement| children(statement, SEQUENCE))
        .collect()
}

/// Whether a value of this type is a real value that a void return should not hand back.
fn is_real_value(ty: &TypeRef) -> bool {
    ty.array_depth > 0
        || (!is_promise(ty)
            && union_parts(&ty.name).into_iter().all(|part| {
                !matches!(part, "void" | "undefined" | "null" | "never" | "any" | "unknown")
                    && !part.starts_with("Promise<")
            }))
}

impl TypedFind for StrictVoidReturnCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Call]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for call in nodes_of(root, EXPRESSION) {
            let [_, arguments] = call.children.as_slice() else {
                continue;
            };
            let Some(target) = types.call_target(&call.span).filter(|_| arguments.kind == ARGUMENTS) else {
                continue;
            };
            let rest = if target.is_varargs { target.parameters.len().saturating_sub(1) } else { target.parameters.len() };
            for (argument, parameter) in plain_arguments(arguments).into_iter().zip(&target.parameters).take(rest) {
                if returns_void(parameter) {
                    found.extend(
                        returned_values(argument)
                            .into_iter()
                            .filter(|value| type_of(types, value).is_some_and(is_real_value))
                            .map(|value| RuleMatch::at(value.span, self.message.clone())),
                    );
                }
            }
        }
        found
    }
}
