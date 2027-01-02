//! Java checks that count members, parameters or nesting and report past a limit.
use crate::domain::checks::jsyntax::{annotations_of, modifier_texts};
use crate::domain::checks::members;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, first_descendant, text, visits};

const CLASS: &str = "classDeclaration";
const INTERFACE: &str = "interfaceDeclaration";
const STATEMENT: &str = "statement";
const THEN: usize = 4;
const PUBLIC: &str = "public";

fn only<'a>(kinds: &[&str], root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
    visits(root, &|k| kinds.contains(&k))
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}

fn child_name(node: &SyntaxNode) -> String {
    node.children
        .iter()
        .find(|c| c.kind == "identifier")
        .map(text)
        .unwrap_or_default()
}

fn class_members(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    members::body(class)
        .map(members::members)
        .unwrap_or_default()
}

fn declares(member: &SyntaxNode, kind: &str) -> bool {
    members::declaration(member).is_some_and(|d| d.kind == kind)
}

fn is_if(node: &SyntaxNode) -> bool {
    node.kind == STATEMENT && text(node).starts_with("if(")
}

fn deepens(parts: &[SyntaxNode], inner: &SyntaxNode) -> usize {
    match parts.iter().position(|part| std::ptr::eq(part, inner)) {
        Some(THEN) => 1,
        Some(position) if position > THEN && !is_if(inner) => 1,
        _ => 0,
    }
}

fn nesting(ancestors: &[&SyntaxNode], node: &SyntaxNode) -> usize {
    ancestors
        .iter()
        .enumerate()
        .filter(|(_, outer)| is_if(outer))
        .map(|(index, outer)| {
            let inner = ancestors.get(index + 1).copied().unwrap_or(node);
            deepens(&outer.children, inner)
        })
        .sum()
}

/// An `if` nested `depth - 1` levels inside other `if` statements.
pub fn nested_if(depth: usize) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == STATEMENT)
            .into_iter()
            .filter(|visit| {
                is_if(visit.node)
                    && nesting(&visit.ancestors, visit.node) == depth.saturating_sub(1)
            })
            .map(|visit| Hit::with(visit.node.span, depth.to_string()))
            .collect()
    })
}

fn in_private_constructor(ancestors: &[&SyntaxNode]) -> bool {
    let Some(constructor) = ancestors
        .iter()
        .rposition(|a| a.kind == members::CONSTRUCTOR)
    else {
        return false;
    };
    ancestors[..constructor]
        .iter()
        .rev()
        .find(|a| a.kind == members::MEMBER)
        .is_some_and(|member| modifier_texts(member).iter().any(|m| m == "private"))
}

/// A parameter list of `minimum` or more parameters, outside private constructors.
pub fn parameter_limit(minimum: usize) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "formalParameters")
            .into_iter()
            .filter(|visit| !in_private_constructor(&visit.ancestors))
            .filter_map(|visit| {
                let count = all_descendants(visit.node)
                    .into_iter()
                    .filter(|n| n.kind == "formalParameter")
                    .count();
                (count >= minimum).then(|| Hit::with(visit.node.span, count.to_string()))
            })
            .collect()
    })
}

/// A class with more than `max` fields that are neither final nor static.
pub fn field_limit(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only(&[CLASS], root)
            .into_iter()
            .filter_map(|class| {
                let count = class_members(class)
                    .into_iter()
                    .filter(|m| declares(m, members::FIELD))
                    .filter(|m| {
                        let words = modifier_texts(m);
                        !words.iter().any(|w| w == "final" || w == "static")
                    })
                    .count();
                (count > max).then(|| Hit::with(class.span, count.to_string()))
            })
            .collect()
    })
}

fn children_of<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    node.children.iter().filter(|c| c.kind == kind).collect()
}

fn interface_methods(interface: &SyntaxNode) -> Vec<&SyntaxNode> {
    children_of(interface, "interfaceBody")
        .into_iter()
        .flat_map(|body| children_of(body, "interfaceBodyDeclaration"))
        .flat_map(|member| member.children.iter())
        .flat_map(|wrapper| wrapper.children.iter())
        .flat_map(|method| std::iter::once(method).chain(method.children.iter()))
        .filter(|node| node.kind == "interfaceCommonBodyDeclaration")
        .collect()
}

fn methods(type_node: &SyntaxNode) -> Vec<&SyntaxNode> {
    if type_node.kind == INTERFACE {
        return interface_methods(type_node);
    }
    class_members(type_node)
        .into_iter()
        .filter_map(members::declaration)
        .filter(|d| d.kind == members::METHOD)
        .collect()
}

fn is_accessor(method: &SyntaxNode) -> bool {
    let name = child_name(method);
    let trivial = first_descendant(method, "block", &BTreeSet::new()).map_or(0, |block| {
        block
            .children
            .iter()
            .filter(|c| c.kind == "blockStatement")
            .count()
    }) <= 1;
    ["get", "set", "is"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        && trivial
}

/// A type with more than `max` methods that are not trivial accessors.
pub fn method_limit(max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only(&[CLASS, INTERFACE], root)
            .into_iter()
            .filter_map(|type_node| {
                let count = methods(type_node)
                    .into_iter()
                    .filter(|m| !is_accessor(m))
                    .count();
                (count > max).then(|| Hit::with(type_node.span, count.to_string()))
            })
            .collect()
    })
}

/// A class with `minimum` or more public methods and fields.
pub fn public_count(minimum: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only(&[CLASS], root)
            .into_iter()
            .filter_map(|class| {
                let count = class_members(class)
                    .into_iter()
                    .filter(|m| modifier_texts(m).iter().any(|w| w == PUBLIC))
                    .filter(|m| declares(m, members::METHOD) || declares(m, members::FIELD))
                    .count();
                (count >= minimum).then(|| Hit::with(class.span, count.to_string()))
            })
            .collect()
    })
}

fn in_groups(node: &SyntaxNode, kind: &str) -> usize {
    node.children
        .iter()
        .filter(|c| c.kind == "switchBlockStatementGroup")
        .flat_map(|group| group.children.iter())
        .filter(|c| c.kind == kind)
        .count()
}

/// A `switch` with `threshold` or more statements per label.
pub fn switch_density(threshold: usize) -> FindBoxed {
    Box::new(move |root, _| {
        only(&[STATEMENT], root)
            .into_iter()
            .filter(|node| text(node).starts_with("switch("))
            .filter_map(|node| {
                let labels = in_groups(node, "switchLabel");
                let density = in_groups(node, "blockStatement").checked_div(labels)?;
                (density >= threshold).then(|| Hit::with(node.span, density.to_string()))
            })
            .collect()
    })
}

fn wrapper_of<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|a| a.kind == members::MEMBER || a.kind == "typeDeclaration")
        .copied()
}

fn is_static(member: &SyntaxNode) -> bool {
    member.children.iter().any(|c| text(c) == "static")
        || modifier_texts(member).iter().any(|m| m == "static")
}

fn is_main(member: &SyntaxNode) -> bool {
    members::declaration(member)
        .is_some_and(|d| d.kind == members::METHOD && child_name(d) == "main")
}

fn is_utility_body(class: &SyntaxNode) -> bool {
    let all = class_members(class);
    all.iter().all(|m| is_static(m))
        && !all.iter().any(|m| is_main(m))
        && all
            .iter()
            .any(|m| !modifier_texts(m).iter().any(|w| w == "private"))
}

fn has_private_constructor(class: &SyntaxNode) -> bool {
    class_members(class).into_iter().any(|m| {
        modifier_texts(m).iter().any(|w| w == "private") && declares(m, members::CONSTRUCTOR)
    })
}

fn is_concrete_utility(class: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let words = wrapper_of(ancestors)
        .map(modifier_texts)
        .unwrap_or_default();
    let hidden = words.iter().any(|w| w == "abstract" || w == "private");
    let derived = class
        .children
        .iter()
        .any(|c| matches!(text(c).as_str(), "extends" | "implements"));
    !hidden && !derived && is_utility_body(class)
}

/// A utility class that can be instantiated.
pub fn utility_class() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == CLASS)
            .into_iter()
            .filter(|v| {
                is_concrete_utility(v.node, &v.ancestors) && !has_private_constructor(v.node)
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn missing_super_call(method: &SyntaxNode, name: &str) -> bool {
    first_descendant(method, "block", &BTreeSet::new()).is_some()
        && !text(method).contains(&format!("super.{name}("))
}

/// A `clone` or `finalize` method that is declared, or that does not call its super method.
pub fn object_method(name: &'static str, require_super: bool) -> FindBoxed {
    let skipped: BTreeSet<String> = [
        "typeTypeOrVoid",
        "typeType",
        "typeParameters",
        "formalParameters",
        "annotation",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    Box::new(move |root, _| {
        only(&[members::METHOD], root)
            .into_iter()
            .filter_map(|method| {
                let id = first_descendant(method, "identifier", &skipped)?;
                let bare = !all_descendants(method)
                    .iter()
                    .any(|n| n.kind == "formalParameter");
                (text(id) == name && bare && (!require_super || missing_super_call(method, name)))
                    .then(|| Hit::at(id.span))
            })
            .collect()
    })
}

const TYPES: [&str; 5] = [
    CLASS,
    "enumDeclaration",
    "recordDeclaration",
    INTERFACE,
    "annotationTypeDeclaration",
];
const WRAPPERS: [&str; 3] = [
    "typeDeclaration",
    members::MEMBER,
    "interfaceBodyDeclaration",
];

fn nearest_type(up: &[&SyntaxNode], before: usize) -> Option<usize> {
    (0..before)
        .rev()
        .find(|&i| TYPES.contains(&up[i].kind.as_str()))
}

fn anonymous_body(up: &[&SyntaxNode]) -> bool {
    (1..up.len())
        .rev()
        .find(|&i| up[i].kind == members::CLASS_BODY)
        .is_some_and(|i| matches!(up[i - 1].kind.as_str(), "classCreatorRest" | "enumConstant"))
}

fn declared_hidden(up: &[&SyntaxNode], type_index: usize) -> bool {
    (0..type_index)
        .rev()
        .map(|i| up[i])
        .find(|w| WRAPPERS.contains(&w.kind.as_str()))
        .is_some_and(|w| {
            w.kind != "interfaceBodyDeclaration" && !modifier_texts(w).iter().any(|m| m == PUBLIC)
        })
}

fn hidden_type(up: &[&SyntaxNode]) -> bool {
    let Some(nearest) = nearest_type(up, up.len()) else {
        return anonymous_body(up);
    };
    if matches!(
        up[nearest].kind.as_str(),
        INTERFACE | "annotationTypeDeclaration"
    ) {
        return false;
    }
    let mut current = Some(nearest);
    while let Some(index) = current {
        if declared_hidden(up, index) {
            return true;
        }
        current = nearest_type(up, index);
    }
    false
}

fn exempt(member: &SyntaxNode) -> bool {
    let method = members::declaration(member)
        .is_some_and(|d| d.kind == members::METHOD || d.kind == "genericMethodDeclaration");
    let main = modifier_texts(member).iter().any(|m| m == "static") && is_main(member);
    method && (annotations_of(member).contains("Override") || main || is_object_method(member))
}

/// `toString()`, `hashCode()` and `equals(Object)` override `Object` and cannot drop `public`.
fn is_object_method(member: &SyntaxNode) -> bool {
    let Some(method) = members::declaration(member) else {
        return false;
    };
    let parameters: Vec<String> = all_descendants(method)
        .into_iter()
        .filter(|node| matches!(node.kind.as_str(), "formalParameter" | "lastFormalParameter"))
        .filter_map(|parameter| parameter.children.iter().find(|child| child.kind == "typeType").map(text))
        .collect();
    match child_name(method).as_str() {
        "toString" | "hashCode" => parameters.is_empty(),
        "equals" => matches!(parameters.as_slice(), [one] if one == "Object" || one == "java.lang.Object"),
        _ => false,
    }
}

/// A public method of a type with supertypes can be the one an interface or a superclass requires to be public,
/// which only the source of that supertype tells.
fn may_implement_inherited(v: &Visit<'_>) -> bool {
    let method = members::declaration(v.node)
        .is_some_and(|d| d.kind == members::METHOD || d.kind == "genericMethodDeclaration");
    let owner = v.ancestors.iter().rev().find(|a| TYPES.contains(&a.kind.as_str()));
    method && owner.is_some_and(|o| o.children.iter().any(|c| matches!(c.kind.as_str(), "'extends'" | "'implements'")))
}

/// A `public` member of a type that is not public.
pub fn public_in_non_public() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| {
            k == members::MEMBER || k == "compactConstructorDeclaration"
        })
        .into_iter()
        .filter(|v| modifier_texts(v.node).iter().any(|m| m == PUBLIC))
        .filter(|v| !exempt(v.node) && !declares(v.node, "recordDeclaration"))
        .filter(|v| !may_implement_inherited(v))
        .filter(|v| hidden_type(&v.ancestors))
        .map(|v| {
            let at = v
                .node
                .children
                .iter()
                .find(|c| text(c) == PUBLIC)
                .unwrap_or(v.node);
            Hit::at(at.span)
        })
        .collect()
    })
}
