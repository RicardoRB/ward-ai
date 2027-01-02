//! An inner class, or an anonymous class, that never uses the instance of the class around it.
//!
//! Only classes directly inside a top-level class with no superclass are checked, so that every
//! name the inner class could take from the outer one is known; a class that mentions any such
//! name, a type parameter of the outer class or the outer instance explicitly is treated as
//! using it.
use crate::domain::checks::fields::hidden_field::static_context;
use crate::domain::checks::jnodes::{field_names, holder_modifiers, members_of, name};
use crate::domain::checks::members::{CLASS_BODY, CONSTRUCTOR, FIELD, MEMBER};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const TYPES: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "classCreatorRest",
];
const CLASS: &str = "classDeclaration";
const CREATOR_REST: &str = "classCreatorRest";
const MEMBER_DEPTH: usize = 4;
const BODY_OFFSET: usize = 3;

/// The finder of the `inner-class-use` check; `anonymous` looks at anonymous classes, and
/// `constructor_only` reports a class that uses the outer instance only in its constructors.
pub fn inner_class_use(anonymous: bool, constructor_only: bool) -> FindBoxed {
    let wanted = if anonymous { CREATOR_REST } else { CLASS };
    Box::new(move |root, _| {
        visits(root, &|kind| kind == wanted)
            .iter()
            .filter_map(|visit| {
                let outer = outer_of(visit, anonymous)?;
                let body = visit.node.children.iter().find(|c| c.kind == CLASS_BODY)?;
                reported(visit.node, outer, body, constructor_only)
                    .then(|| Hit::at(visit.node.span))
            })
            .collect()
    })
}

fn reported(inner: &SyntaxNode, outer: &SyntaxNode, body: &SyntaxNode, only: bool) -> bool {
    if !only {
        return !uses_outer(outer, body);
    }
    let members = members_of(inner);
    let in_constructor = members
        .iter()
        .filter(|m| m.node.kind == CONSTRUCTOR)
        .any(|m| uses_outer(outer, m.holder));
    in_constructor
        && members
            .iter()
            .filter(|m| m.node.kind != CONSTRUCTOR)
            .all(|m| !uses_outer(outer, m.holder))
}

/// The top-level class around the node when the node is an instance inner class.
fn outer_of<'a>(visit: &Visit<'a>, anonymous: bool) -> Option<&'a SyntaxNode> {
    let up = &visit.ancestors;
    let types: Vec<&SyntaxNode> = up
        .iter()
        .copied()
        .filter(|node| TYPES.contains(&node.kind.as_str()))
        .collect();
    let [outer] = types.as_slice() else {
        return None;
    };
    let extends = outer.children.iter().any(|c| c.kind == "'extends'");
    if outer.kind != CLASS || extends {
        return None;
    }
    let instance = if anonymous {
        !static_context(up)
    } else {
        is_instance_member(up)
    };
    instance.then_some(*outer)
}

fn is_instance_member(up: &[&SyntaxNode]) -> bool {
    let size = up.len();
    size >= MEMBER_DEPTH
        && up[size - 1].kind == "memberDeclaration"
        && up[size - 2].kind == MEMBER
        && up[size - BODY_OFFSET].kind == CLASS_BODY
        && !holder_modifiers(up[size - 2])
            .iter()
            .any(|m| m == "static" || is_nested_annotation(m))
}

/// JUnit's `@Nested` needs the class to stay an inner class, so it cannot be made static.
fn is_nested_annotation(modifier: &str) -> bool {
    modifier
        .strip_prefix('@')
        .is_some_and(|name| name == "Nested" || name.ends_with(".Nested"))
}

fn uses_outer(outer: &SyntaxNode, inner: &SyntaxNode) -> bool {
    let names = outer_names(outer);
    text(inner).contains(&format!("{}.this", name(outer)))
        || descendants(inner, "identifier")
            .into_iter()
            .any(|node| names.contains(&text(node)))
}

fn outer_names(outer: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for member in members_of(outer) {
        if holder_modifiers(member.holder)
            .iter()
            .any(|m| m == "static")
        {
            continue;
        }
        if member.node.kind == FIELD {
            names.extend(field_names(member.node));
        }
        names.insert(name(member.node));
    }
    names.extend(
        descendants(outer, "typeParameter")
            .into_iter()
            .flat_map(|parameter| parameter.children.iter())
            .filter(|child| child.kind == "identifier")
            .map(text),
    );
    names
}
