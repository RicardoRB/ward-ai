//! Whether an expression is a constant expression the compiler folds: literals, parentheses, `+`
//! and the names of constant variables, followed over the syntax tree. The type facts keep the
//! value of a field that a literal initializes, so only the other constant variables are followed.
use crate::domain::checks::declaration_sites::declared_by;
use crate::domain::checks::jnodes::{kids, name as named};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use ward_analysis_engine::domain::check::text;

const EXPRESSION: &str = "expression";
const PRIMARY: &str = "primary";
const IDENTIFIER: &str = "identifier";
const PLUS: &str = "'+'";
/// How many names deep a chain of constant variables is followed.
const MAX_DEPTH: usize = 5;

/// Where an expression stands: its ancestors, the root first, and the node below the last one
/// that holds it.
#[derive(Clone, Copy)]
pub struct Place<'a, 't> {
    pub ancestors: &'t [&'a SyntaxNode],
    pub node: &'a SyntaxNode,
}

/// The expression inside any parentheses.
#[must_use]
pub fn unwrapped(expression: &SyntaxNode) -> &SyntaxNode {
    match expression.children.as_slice() {
        [primary] if primary.kind == PRIMARY => match primary.children.as_slice() {
            [_, inner, _] if inner.kind == EXPRESSION => unwrapped(inner),
            _ => expression,
        },
        _ => expression,
    }
}

/// The two sides of a `+` between two expressions.
#[must_use]
pub fn sum(expression: &SyntaxNode) -> Option<[&SyntaxNode; 2]> {
    match expression.children.as_slice() {
        [left, plus, right] if plus.kind == PLUS => Some([left, right]),
        _ => None,
    }
}

/// The literal an expression is, other than `null`, which no constant expression holds.
#[must_use]
pub fn literal(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    expression.child(PRIMARY)
        .and_then(|primary| primary.child("literal"))
        .filter(|literal| text(literal) != "null")
}

/// Whether `expression`, standing at `place`, is a constant expression.
#[must_use]
pub fn is_constant(expression: &SyntaxNode, place: Place, types: &UnitTypeFacts) -> bool {
    follows(expression, place, types, 0)
}

fn follows(expression: &SyntaxNode, place: Place, types: &UnitTypeFacts, depth: usize) -> bool {
    let inner = unwrapped(expression);
    if literal(inner).is_some() || types.constant(&inner.span).is_some() {
        return true;
    }
    if let Some(sides) = sum(inner) {
        return sides
            .into_iter()
            .all(|side| follows(side, place, types, depth));
    }
    let Some(name) = inner.child(PRIMARY).and_then(|primary| primary.child(IDENTIFIER)) else {
        return false;
    };
    depth < MAX_DEPTH
        && declared_value(&text(name), place)
            .is_some_and(|(value, at)| follows(value, at, types, depth + 1))
}

/// A declaration of a name, with its value when it is a constant variable.
struct Declared<'a> {
    constant: Option<&'a SyntaxNode>,
}

/// The value of the constant variable `name` stands for at `place`, with the place of the value.
fn declared_value<'a, 't>(
    name: &str,
    place: Place<'a, 't>,
) -> Option<(&'a SyntaxNode, Place<'a, 't>)> {
    let mut child = place.node;
    for (index, &scope) in place.ancestors.iter().enumerate().rev() {
        let found = match scope.kind.as_str() {
            "classBody" | "interfaceBody" | "recordBody" | "enumBodyDeclarations" => {
                member_value(name, scope)
            }
            "recordDeclaration" => component(name, scope),
            _ => declared_by(scope, child, name).map(|at| Declared {
                constant: local_value(scope, &at),
            }),
        };
        if let Some(declared) = found {
            let at = Place {
                ancestors: &place.ancestors[..=index],
                node: child,
            };
            return declared.constant.map(|value| (value, at));
        }
        if may_inherit(scope, &place.ancestors[..index]) {
            return None;
        }
        child = scope;
    }
    None
}

/// Whether `scope` is the body of a class that has a supertype, whose fields could hide an outer
/// name.
fn may_inherit(scope: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
    scope.kind == "classBody"
        && above.last().is_some_and(|owner| {
            owner.kind == "classCreatorRest"
                || owner.child("'extends'").is_some()
                || owner.child("'implements'").is_some()
        })
}

fn component<'a>(name: &str, record: &SyntaxNode) -> Option<Declared<'a>> {
    record.child("recordHeader")
        .and_then(|header| header.child("recordComponentList"))
        .into_iter()
        .flat_map(|list| kids(list, "recordComponent"))
        .any(|part| named(part) == name)
        .then_some(Declared { constant: None })
}

/// The field `name` of a class or interface body, when it declares one.
fn member_value<'a>(name: &str, body: &'a SyntaxNode) -> Option<Declared<'a>> {
    body.children.iter().find_map(|member| {
        class_field(name, member).or_else(|| interface_constant(name, member))
    })
}

fn class_field<'a>(name: &str, member: &'a SyntaxNode) -> Option<Declared<'a>> {
    let field = member.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration"))?;
    let declarator = declarators(field).find(|d| declarator_name(d) == name)?;
    let is_final = kids(member, "modifier")
        .into_iter()
        .filter_map(|modifier| modifier.child("classOrInterfaceModifier"))
        .any(|modifier| modifier.child("'final'").is_some());
    Some(Declared {
        constant: initializer(declarator).filter(|_| is_final && is_value_type(field)),
    })
}

/// An interface field is final without saying so.
fn interface_constant<'a>(name: &str, member: &'a SyntaxNode) -> Option<Declared<'a>> {
    let constant = member.child("interfaceMemberDeclaration").and_then(|m| m.child("constDeclaration"))?;
    let declarator = kids(constant, "constantDeclarator")
        .into_iter()
        .find(|d| named(d) == name)?;
    Some(Declared {
        constant: initializer(declarator).filter(|_| is_value_type(constant)),
    })
}

/// The value of the local declared at `at` by a statement of `block`, when it is a constant
/// variable: a parameter or another kind of declaration is not.
fn local_value<'a>(block: &'a SyntaxNode, at: &Span) -> Option<&'a SyntaxNode> {
    block
        .children
        .iter()
        .filter_map(|statement| statement.child("localVariableDeclaration"))
        .filter(|declaration| {
            declaration.child("variableModifier").is_some_and(|m| m.child("'final'").is_some())
        })
        .find_map(|declaration| {
            if declaration.child(IDENTIFIER).is_some_and(|id| id.span == *at) {
                return declaration.child(EXPRESSION);
            }
            let declarator = declarators(declaration).find(|d| {
                d.child("variableDeclaratorId").is_some_and(|id| id.span == *at)
            })?;
            initializer(declarator).filter(|_| is_value_type(declaration))
        })
}

fn declarators(declaration: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    declaration.child("variableDeclarators")
        .into_iter()
        .flat_map(|list| kids(list, "variableDeclarator"))
}

fn declarator_name(declarator: &SyntaxNode) -> String {
    declarator.child("variableDeclaratorId")
        .map(named)
        .unwrap_or_default()
}

fn initializer(declarator: &SyntaxNode) -> Option<&SyntaxNode> {
    declarator.child("variableInitializer").and_then(|value| value.child(EXPRESSION))
}

/// Whether the declared type is a primitive or `String`, the types of constant variables.
fn is_value_type(declaration: &SyntaxNode) -> bool {
    let Some(written) = declaration.child("typeType").filter(|ty| ty.child("'['").is_none()) else {
        return false;
    };
    written.child("primitiveType").is_some()
        || written.child("classOrInterfaceType").is_some_and(|ty| {
            let written = text(ty);
            written == "String" || written == "java.lang.String"
        })
}
