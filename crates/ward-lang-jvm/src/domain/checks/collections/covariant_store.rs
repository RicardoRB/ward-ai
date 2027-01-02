//! A store into an `Object[]` local that holds an array of a final library class, of a value of
//! another type: the store fails with `ArrayStoreException`. The array is read only when the local
//! is given its value once and the value stored is a literal or a `new` of a class that is not the
//! element type.
use crate::domain::tree_shapes::{ASSIGNMENT_PARTS, INDEX_PARTS};
use crate::domain::checks::jnodes::{kids, name};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// Classes that no other class extends, so a value of another class is never one of them.
const FINAL_ELEMENTS: [&str; 9] = ["String", "Integer", "Long", "Short", "Byte", "Character", "Boolean", "Double", "Float"];

/// The element type of `new T[n]` or `new T[] {..}`, when the array has one dimension.
fn created_element(initializer: &SyntaxNode) -> Option<String> {
    let value = initializer.child("expression")?;
    let creator = value.child("creator")?;
    let rest = creator.child("arrayCreatorRest")?;
    let dimensions = rest.children.iter().filter(|c| c.kind == "'['").count();
    let element = name(creator.child("createdName")?);
    (dimensions == 1 && FINAL_ELEMENTS.contains(&element.as_str())).then_some(element)
}

fn is_object_array(declaration: &SyntaxNode) -> bool {
    declaration.child("typeType").is_some_and(|ty| {
        text(ty) == "Object[]"
    })
}

/// The class a stored value has, when its written form shows it.
fn value_class(value: &SyntaxNode) -> Option<String> {
    if let Some(creator) = value.child("creator") {
        creator.child("classCreatorRest")?;
        return Some(name(creator.child("createdName")?));
    }
    let literal = value.child("primary")?.child("literal")?;
    let token = literal.children.first()?;
    let written = text(literal);
    match token.kind.as_str() {
        "STRING_LITERAL" => Some("String".to_owned()),
        "CHAR_LITERAL" => Some("Character".to_owned()),
        "BOOL_LITERAL" => Some("Boolean".to_owned()),
        "integerLiteral" if written.ends_with(['l', 'L']) => Some("Long".to_owned()),
        "integerLiteral" => Some("Integer".to_owned()),
        "floatLiteral" if written.ends_with(['f', 'F']) => Some("Float".to_owned()),
        "floatLiteral" => Some("Double".to_owned()),
        _ => None,
    }
}

/// The identifier a plain `x` expression names.
fn bare_name(expression: &SyntaxNode) -> Option<String> {
    let primary = expression.child("primary")?;
    (expression.children.len() == 1).then(|| primary.child("identifier").map(text))?
}

fn is_assignment(node: &SyntaxNode) -> bool {
    node.kind == "expression" && node.children.len() == ASSIGNMENT_PARTS && node.children[1].kind == "'='"
}

fn stores_into(body: &SyntaxNode, variable: &str, element: &str) -> Vec<Hit> {
    all_descendants(body)
        .into_iter()
        .filter(|n| is_assignment(n))
        .filter(|n| {
            let target = &n.children[0];
            target.children.len() == INDEX_PARTS
                && target.children[1].kind == "'['"
                && bare_name(&target.children[0]).as_deref() == Some(variable)
        })
        .filter(|n| value_class(&n.children[2]).is_some_and(|class| class != element))
        .map(|n| Hit::with(n.span, element))
        .collect()
}

fn reassigned(body: &SyntaxNode, variable: &str) -> bool {
    all_descendants(body).into_iter().filter(|n| is_assignment(n)).any(|n| bare_name(&n.children[0]).as_deref() == Some(variable))
}

/// A value of the wrong class stored into an `Object[]` local that holds an array of a final class.
pub fn covariant_store() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| matches!(k, "methodDeclaration" | "constructorDeclaration")) {
            let body = visit.node;
            for declaration in all_descendants(body).into_iter().filter(|n| n.kind == "localVariableDeclaration" && is_object_array(n)) {
                for declarator in kids(declaration.child("variableDeclarators").unwrap_or(declaration), "variableDeclarator") {
                    let Some(variable) = declarator.child("variableDeclaratorId").map(text) else { continue };
                    let Some(element) = declarator.child("variableInitializer").and_then(created_element) else { continue };
                    if !reassigned(body, &variable) {
                        hits.extend(stores_into(body, &variable, &element));
                    }
                }
            }
        }
        hits
    })
}
