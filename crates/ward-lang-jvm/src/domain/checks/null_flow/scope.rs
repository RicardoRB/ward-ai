//! What the file declares that the null data-flow needs: its methods and constructors with their
//! modifiers and whether they must not return null, the fields that must not hold null, and the
//! parameters annotated as possibly null. A method is found by its type, name and parameter count;
//! a key that two methods share is left out, so a call is never matched to the wrong one.

use super::syntax::{
    after_dot, annotations, descendants, first, identifier, modifiers, non_null, simple_name,
};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const TYPE_KINDS: [&str; 3] = ["classDeclaration", "enumDeclaration", "recordDeclaration"];
const CLOSED_KINDS: [&str; 2] = ["enumDeclaration", "recordDeclaration"];
const MODEL_TYPES: [&str; 2] = ["classDeclaration", "interfaceDeclaration"];
const NESTED: [&str; 2] = ["lambdaExpression", "classBody"];
const MEMBERS: [&str; 4] = [
    "methodDeclaration",
    "interfaceCommonBodyDeclaration",
    "fieldDeclaration",
    "constructorDeclaration",
];
const CONSTRUCTOR: &str = "constructorDeclaration";
const FINAL: &str = "final";

/// Which bodies a call of a method can reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dispatch {
    /// A private or static method, or a constructor: the call has one target.
    Nonvirtual,
    /// A final method, or one of a type no class can extend: every target is this method.
    Closed,
    /// A method a subclass may override.
    Open,
}

/// A method or constructor.
#[derive(Debug, Clone, Copy)]
pub(super) struct Method {
    /// Whether it must not return null.
    pub non_null_return: bool,
    /// Which bodies a call reaches.
    pub dispatch: Dispatch,
    /// Whether no call of it returns: it ends in a `throw`, has no `return` and no override.
    pub never_returns: bool,
}

/// The declarations of one file.
pub(super) struct NullScope {
    /// The methods by key `Type#name(count)`.
    pub methods: BTreeMap<String, Method>,
    /// The names of the fields that must not be null, by type.
    pub non_null_fields: BTreeMap<String, BTreeSet<String>>,
    /// The start offsets of the parameters annotated `@CheckForNull`.
    pub nullable_parameters: BTreeSet<usize>,
}

impl NullScope {
    /// Reads the declarations of `root`.
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let mut methods = BTreeMap::new();
        let mut repeated = BTreeSet::new();
        for visit in visits(root, &|kind| {
            kind == "methodDeclaration" || kind == CONSTRUCTOR
        }) {
            let key = method_key(&visit);
            if methods.insert(key.clone(), method(&visit)).is_some() {
                repeated.insert(key);
            }
        }
        for key in &repeated {
            methods.remove(key);
        }
        Self {
            methods,
            non_null_fields: fields(root),
            nullable_parameters: nullable_parameters(root),
        }
    }
}

/// The key of a method: the simple name of its type, its name and parameter count.
pub(crate) fn key(type_name: &str, name: &str, count: usize) -> String {
    format!("{}#{name}({count})", after_dot(type_name))
}

/// The key of the method or constructor that `visit` reaches.
pub(crate) fn method_key(visit: &Visit<'_>) -> String {
    let node = visit.node;
    let name = if node.kind == CONSTRUCTOR {
        "<init>".to_owned()
    } else {
        identifier(node)
    };
    let count = descendants(node)
        .into_iter()
        .filter(|part| part.kind == "formalParameter" && !inside_body(node, part))
        .count();
    key(&type_of(&visit.ancestors), &name, count)
}

fn inside_body(method: &SyntaxNode, part: &SyntaxNode) -> bool {
    method
        .children
        .iter()
        .filter(|child| child.kind == "methodBody" || child.kind == "block")
        .any(|body| {
            part.span.start_offset() >= body.span.start_offset()
                && part.span.end_offset() <= body.span.end_offset()
        })
}

/// The simple name of the innermost class, enum or record among `ancestors`, or empty.
pub(crate) fn type_of(ancestors: &[&SyntaxNode]) -> String {
    ancestors
        .iter()
        .rev()
        .find(|node| TYPE_KINDS.contains(&node.kind.as_str()))
        .map(|node| identifier(node))
        .unwrap_or_default()
}

fn method(visit: &Visit<'_>) -> Method {
    let up = &visit.ancestors;
    let entry = up
        .iter()
        .rev()
        .find(|node| node.kind == "classBodyDeclaration");
    let held = entry.map(|entry| modifiers(entry)).unwrap_or_default();
    let has = |word: &str| held.iter().any(|modifier| modifier == word);
    let dispatch = if has("static") || has("private") || visit.node.kind == CONSTRUCTOR {
        Dispatch::Nonvirtual
    } else if has(FINAL) || closed(up) {
        Dispatch::Closed
    } else {
        Dispatch::Open
    };
    Method {
        non_null_return: entry.is_some_and(|entry| non_null(entry)),
        dispatch,
        never_returns: dispatch != Dispatch::Open && always_throws(visit.node),
    }
}

/// Whether the last statement of the method is a `throw` and no statement of it returns.
fn always_throws(method: &SyntaxNode) -> bool {
    let Some(block) = first(method, "methodBody").and_then(|body| first(body, "block")) else {
        return false;
    };
    let ends_thrown = block
        .children
        .iter()
        .rfind(|child| child.kind == "blockStatement")
        .is_some_and(|last| text(last).starts_with("throw"));
    ends_thrown
        && !descendants(block)
            .into_iter()
            .any(|node| node.kind == "statement" && text(node).starts_with("return"))
}

/// Whether the type that declares the method is final, an enum or a record.
fn closed(up: &[&SyntaxNode]) -> bool {
    let Some(index) = up
        .iter()
        .rposition(|node| TYPE_KINDS.contains(&node.kind.as_str()))
    else {
        return false;
    };
    CLOSED_KINDS.contains(&up[index].kind.as_str()) || index > 0 && final_holder(up, index)
}

fn final_holder(up: &[&SyntaxNode], index: usize) -> bool {
    let wrapper = up[index - 1];
    let holder = if wrapper.kind == "memberDeclaration" && index > 1 {
        up[index - 2]
    } else {
        wrapper
    };
    modifiers(holder).iter().any(|modifier| modifier == FINAL)
}

/// The fields that must not be null and are not primitive, by the name of their type.
fn fields(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for visit in visits(root, &|kind| MODEL_TYPES.contains(&kind)) {
        let names = out.entry(identifier(visit.node)).or_default();
        for body in visit
            .node
            .children
            .iter()
            .filter(|body| body.kind == "classBody" || body.kind == "interfaceBody")
        {
            for entry in &body.children {
                names.extend(non_null_fields(entry));
            }
        }
    }
    out
}

/// The non-null reference fields that one entry of a type body declares.
fn non_null_fields(entry: &SyntaxNode) -> Vec<String> {
    let Some(member) = first_member(entry) else {
        return Vec::new();
    };
    if member.kind != "fieldDeclaration" {
        return Vec::new();
    }
    let type_node = first(member, "typeType").unwrap_or(member);
    let marked = non_null(entry) || non_null(type_node);
    if !marked || is_primitive(type_node) {
        return Vec::new();
    }
    visits(member, &|kind| kind == "variableDeclarator")
        .iter()
        .map(|visit| {
            first(visit.node, "variableDeclaratorId")
                .map(identifier)
                .unwrap_or_default()
        })
        .collect()
}

/// The first member declaration in `node`, not entering lambdas, class bodies or types.
fn first_member(node: &SyntaxNode) -> Option<&SyntaxNode> {
    for child in &node.children {
        if MEMBERS.contains(&child.kind.as_str()) {
            return Some(child);
        }
        let skipped =
            NESTED.contains(&child.kind.as_str()) || MODEL_TYPES.contains(&child.kind.as_str());
        if !skipped && let Some(found) = first_member(child) {
            return Some(found);
        }
    }
    None
}

fn is_primitive(type_node: &SyntaxNode) -> bool {
    first(type_node, "primitiveType").is_some()
        && !type_node.children.iter().any(|child| text(child) == "[")
}

fn nullable_parameters(root: &SyntaxNode) -> BTreeSet<usize> {
    visits(root, &|kind| kind == "formalParameter")
        .iter()
        .filter(|visit| {
            annotations(visit.node)
                .into_iter()
                .any(|note| simple_name(note) == "CheckForNull")
        })
        .filter_map(|visit| first(visit.node, "variableDeclaratorId"))
        .map(|id| id.span.start_offset())
        .collect()
}
