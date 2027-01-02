//! Returned array fields.
use crate::domain::checks::jnodes::{
    array_names, kid, name,
};
use crate::domain::checks::jsyntax::modifier_texts;
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The children of `return value;`: the keyword, the value and the semicolon.
const RETURN_STATEMENT_PARTS: usize = 3;

/// The receiver, the dot and the name of a member access.
const MEMBER_ACCESS_PARTS: usize = 3;

/// Whether the array does not leave the class: a private method returns it and every call only
/// reads its length or an element, or iterates it.
fn stays_inside(root: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some(at) = ancestors.iter().rposition(|a| a.kind == members::METHOD) else {
        return false;
    };
    let Some(holder) = ancestors[..at].iter().rfind(|a| a.kind == "classBodyDeclaration") else {
        return false;
    };
    // an element of an array of arrays is an array of the field itself
    let one_dimension = kid(ancestors[at], "typeTypeOrVoid").map(text).is_some_and(|ty| !ty.ends_with("[][]"));
    if !one_dimension || !modifier_texts(holder).iter().any(|m| m == "private") {
        return false;
    }
    let method = name(ancestors[at]);
    let referred = format!("::{method}");
    !visits(root, &|k| k == "expression")
        .iter()
        .any(|v| text(v.node).ends_with(&referred))
        && visits(root, &|k| k == "methodCall")
        .iter()
        .filter(|call| name(call.node) == method)
        .all(|call| read_in_place(&call.ancestors))
}

/// Whether the call is the receiver of `.length` or of an index, or the source of a for-each.
fn read_in_place(ancestors: &[&SyntaxNode]) -> bool {
    let [.., user, expression] = ancestors else {
        return false;
    };
    if expression.kind != "expression" {
        return false;
    }
    let parts = &user.children;
    let receiver = parts.first().is_some_and(|first| first.span == expression.span);
    let indexed = receiver && parts.get(1).is_some_and(|p| p.kind == "'['");
    let measured = receiver && parts.len() == MEMBER_ACCESS_PARTS && text(&parts[2]) == "length";
    let iterated = user.kind == "enhancedForControl" && parts.last().is_some_and(|last| last.span == expression.span && last.kind == "expression");
    indexed || measured || iterated
}

/// `return field;` of a non-empty array field.
pub fn method_returns_internal_array() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for body in visits(root, &|k| k == members::CLASS_BODY) {
            let arrays = array_names(body.node);
            for statement in visits(body.node, &|k| k == "statement") {
                let parts = &statement.node.children;
                let returned = parts.len() == RETURN_STATEMENT_PARTS
                    && parts[0].kind == "'return'"
                    && parts[1].kind == "expression"
                    && arrays.contains(&text(&parts[1]));
                if returned && !stays_inside(root, &statement.ancestors) {
                    hits.push(Hit::with(statement.node.span, text(&parts[1])));
                }
            }
        }
        hits
    })
}
