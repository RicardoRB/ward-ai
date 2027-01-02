//! Small readers of declarations and expressions that checks of several subjects share.
use crate::domain::checks::jnodes::{holder_modifiers, kids, field_names, imported, members_of, name};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::all_descendants;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use crate::domain::checks::members::FIELD;

const EXTENDS: &str = "'extends'";

pub(crate) fn extended(type_node: &SyntaxNode) -> Option<String> {
    let at = type_node.children.iter().position(|c| c.kind == EXTENDS)?;
    type_node.children.get(at + 1).map(text)
}

pub(crate) fn declares_modifier(ancestors: &[&SyntaxNode], modifier: &str) -> bool {
    ancestors
        .iter()
        .rfind(|n| n.kind == "typeDeclaration" || n.kind == members::MEMBER)
        .is_some_and(|wrapper| wrapper.children.iter().any(|c| text(c) == modifier))
}

const EXPRESSION: &str = "expression";

const PRIMARY: &str = "primary";

const LITERAL: &str = "literal";

const VARIABLE_ID: &str = "variableDeclaratorId";

const METHOD_CALL: &str = "methodCall";

pub(crate) fn has(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|c| c.kind == kind)
}

pub(crate) fn literal_of(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    if expression.kind != EXPRESSION || expression.children.len() != 1 {
        return None;
    }
    expression.child(PRIMARY)?.child(LITERAL)
}

pub(crate) fn declared_ids(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    if declaration.kind == "formalParameter" {
        return declaration.child(VARIABLE_ID).into_iter().collect();
    }
    declaration.child("variableDeclarators")
        .map(|list| kids(list, "variableDeclarator").into_iter().filter_map(|d| d.child(VARIABLE_ID)).collect())
        .unwrap_or_default()
}

pub(crate) fn called(expression: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode, String)> {
    let [receiver, dot, call] = expression.children.as_slice() else {
        return None;
    };
    if dot.kind != "'.'" || call.kind != METHOD_CALL {
        return None;
    }
    Some((receiver, call, text(call.child("identifier")?)))
}

pub(crate) fn only<'a>(kind: &str, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    visits(root, &|k| k == kind)
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}

pub(crate) fn modifier_words(node: &SyntaxNode) -> Vec<String> {
    node.children
        .iter()
        .filter(|c| c.kind == "modifier" || c.kind == "classOrInterfaceModifier")
        .map(text)
        .collect()
}

const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
];

pub(crate) fn identifier_span(node: &SyntaxNode) -> ward_analysis_api::domain::ir::Span {
    node.child("identifier").unwrap_or(node).span
}

pub(crate) fn classes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|k| k == "classDeclaration")
        .into_iter()
        .map(|v| v.node)
        .collect()
}

/// Whether the file declares a type called `simple`, or imports another one of that name than
/// `qualified`: a call on that name then does not name the library class.
pub(crate) fn shadowed(root: &SyntaxNode, simple: &str, qualified: &str) -> bool {
    let declared = visits(root, &|k| TYPE_KINDS.contains(&k))
        .into_iter()
        .any(|v| name(v.node) == simple);
    let suffix = format!(".{simple}");
    declared
        || imported(root)
            .iter()
            .any(|i| i.ends_with(&suffix) && i != qualified)
}

pub(crate) fn declared_names(node: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(node)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

pub(crate) fn fields_where(class: &SyntaxNode, wanted: fn(&[String]) -> bool) -> BTreeSet<String> {
    members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::FIELD)
        .filter(|m| wanted(&holder_modifiers(m.holder)))
        .flat_map(|m| field_names(m.node))
        .collect()
}

pub(crate) fn methods(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    super::jnodes::methods_of(class)
}

pub(crate) fn simple(written: &str) -> &str {
    let bare = written.split('<').next().unwrap_or(written);
    bare.rsplit('.').next().unwrap_or(bare)
}

pub(crate) fn has_modifier(member: &SyntaxNode, name: &str) -> bool {
    holder_modifiers(member).iter().any(|m| m == name)
}

pub(crate) fn field_members(class: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    let Some(body) = members::body(class) else {
        return Vec::new();
    };
    members::members(body)
        .into_iter()
        .filter_map(|member| {
            members::declaration(member)
                .filter(|d| d.kind == FIELD)
                .map(|d| (member, d))
        })
        .collect()
}

// ---- static-write-from-instance ----

pub(crate) fn written(target: &str) -> &str {
    target.strip_prefix("this.").unwrap_or(target)
}

pub(crate) fn field_declarations(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    members::body(class)
        .map(members::members)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| members::declaration(m).is_some_and(|d| d.kind == members::FIELD))
        .collect()
}
