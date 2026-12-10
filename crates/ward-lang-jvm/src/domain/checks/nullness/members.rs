//! Reads the fields, methods and initializer blocks that make up the body of a type.
use super::model::{Field, Method, Param, Returns};
use super::syntax::{self, Notes, annotations, first, notes_in, scan};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const MEMBERS: [&str; 4] = [
    "methodDeclaration",
    "interfaceCommonBodyDeclaration",
    "fieldDeclaration",
    "constructorDeclaration",
];
const HOLDERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];
const TYPE_TYPE: &str = "typeType";

/// Reads one entry of a class or interface body into the field, method or initializer lists.
pub(super) fn read<'a>(
    entry: &'a SyntaxNode,
    fields: &mut Vec<Field<'a>>,
    methods: &mut Vec<Method<'a>>,
    initializers: &mut Vec<&'a SyntaxNode>,
) {
    let Some(member) = scan(Some(entry), &MEMBERS).into_iter().next() else {
        initializers.extend(first(entry, "block"));
        return;
    };
    let held = notes_in(entry);
    if member.kind == "fieldDeclaration" {
        fields.extend(fields_of(member, &held, has_modifier(entry, "static")));
    } else {
        methods.push(method(member, &held, has_modifier(entry, "private")));
    }
}

fn has_modifier(entry: &SyntaxNode, wanted: &str) -> bool {
    let modifiers: BTreeSet<String> = entry
        .children
        .iter()
        .filter(|child| HOLDERS.contains(&child.kind.as_str()))
        .map(text)
        .collect();
    modifiers.contains(wanted)
}

fn fields_of<'a>(node: &'a SyntaxNode, held: &Notes<'a>, is_static: bool) -> Vec<Field<'a>> {
    let type_node = first(node, TYPE_TYPE).unwrap_or(node);
    let notes = held.merged(annotations(type_node));
    visits(node, &|kind| kind == "variableDeclarator")
        .iter()
        .map(|visit| Field {
            name: declared_name(visit.node),
            node: visit.node,
            notes: notes.clone(),
            primitive: syntax::is_primitive(type_node),
            array: syntax::is_array(type_node),
            init: visit.node.children.iter().any(|child| text(child) == "="),
            is_static,
            type_node,
        })
        .collect()
}

fn method<'a>(node: &'a SyntaxNode, held: &Notes<'a>, is_private: bool) -> Method<'a> {
    let type_node = first(node, "typeTypeOrVoid").and_then(|kind| first(kind, TYPE_TYPE));
    let own = held.merged(annotations(node));
    let notes = type_node.map_or_else(|| own.clone(), |t| own.merged(annotations(t)));
    let returns = type_node.map_or(Returns::Nothing, |t| {
        if syntax::is_primitive(t) {
            Returns::Primitive
        } else {
            Returns::Reference
        }
    });
    Method {
        name: first(node, "identifier").map(text).unwrap_or_default(),
        node,
        body: body_of(node),
        params: params(node),
        notes,
        constructor: node.kind == "constructorDeclaration",
        returns,
        is_private,
    }
}

fn body_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let child = node
        .children
        .iter()
        .find(|child| child.kind == "methodBody" || child.kind == "block")?;
    if child.kind == "block" {
        Some(child)
    } else {
        first(child, "block")
    }
}

fn params(method: &SyntaxNode) -> Vec<Param<'_>> {
    let Some(list) = first(method, "formalParameters") else {
        return Vec::new();
    };
    visits(list, &|kind| kind == "formalParameter")
        .iter()
        .map(|visit| param(visit.node))
        .collect()
}

fn param(node: &SyntaxNode) -> Param<'_> {
    let type_node = first(node, TYPE_TYPE).unwrap_or(node);
    let varargs = node.children.iter().any(|child| text(child) == "...");
    Param {
        name: declared_name(node),
        node,
        notes: notes_in(node).merged(annotations(type_node)),
        primitive: syntax::is_primitive(type_node) && !varargs,
        varargs,
    }
}

/// The name a variable declarator or parameter declares, without array brackets.
fn declared_name(node: &SyntaxNode) -> String {
    first(node, "variableDeclaratorId")
        .and_then(|id| first(id, "identifier"))
        .map(text)
        .unwrap_or_default()
}
