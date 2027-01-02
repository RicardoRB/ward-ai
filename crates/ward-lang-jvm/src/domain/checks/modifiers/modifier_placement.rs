//! The checks over the order, the place and the redundancy of modifiers and annotations.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text, visits};

const ANNOTATION: &str = "annotation";
const ARGUMENTS: &str = "annotationFieldValues";
const KEYWORD_ORDER: [&str; 14] = [
    "public",
    "protected",
    "private",
    "abstract",
    "default",
    "static",
    "sealed",
    "non-sealed",
    "final",
    "transient",
    "volatile",
    "synchronized",
    "native",
    "strictfp",
];
const ORDER_KINDS: [&str; 4] = [
    "modifier",
    "classOrInterfaceModifier",
    "variableModifier",
    "interfaceMethodModifier",
];
const HOLDER_KINDS: [&str; 2] = ["modifier", "classOrInterfaceModifier"];
const OPENJDK_MODIFIERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];
const OPENJDK_KINDS: [&str; 4] = [
    ANNOTATION,
    "modifier",
    "classOrInterfaceModifier",
    "variableModifier",
];
const INTERFACE_BODY: &str = "interfaceBodyDeclaration";
const CLASS_BODY: &str = "classBodyDeclaration";
const REDUNDANT_KINDS: [&str; 3] = [
    "modifier",
    "classOrInterfaceModifier",
    "interfaceMethodModifier",
];
const METHOD_KINDS: [&str; 2] = [
    "interfaceMethodDeclaration",
    "genericInterfaceMethodDeclaration",
];
const NESTED_TYPES: [&str; 3] = [
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
];
const METHOD_REDUNDANT: [&str; 2] = ["public", "abstract"];
const CONSTANT_REDUNDANT: [&str; 3] = ["public", "static", "final"];
const STATIC: [&str; 1] = ["static"];

fn is_annotation_text(node: &SyntaxNode) -> bool {
    text(node).trim().starts_with('@')
}

/// The token leaf that starts at or after `offset`, the first in source order.
fn first_from(tokens: &[&SyntaxNode], offset: usize) -> Option<usize> {
    tokens
        .iter()
        .position(|token| token.span.start_offset() >= offset)
}

/// The modifiers out of the order of JLS 8.1.1 and the annotations after a keyword modifier.
pub fn modifier_order() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        check_order(root, &mut hits);
        all_descendants(root)
            .into_iter()
            .for_each(|node| check_order(node, &mut hits));
        hits
    })
}

fn check_order(holder: &SyntaxNode, hits: &mut Vec<Hit>) {
    let mut highest: Option<usize> = None;
    let mut keyword_seen = false;
    let last_modifier = holder
        .children
        .iter()
        .rposition(|child| ORDER_KINDS.contains(&child.kind.as_str()));
    for (at, child) in holder
        .children
        .iter()
        .enumerate()
        .filter(|(_, child)| ORDER_KINDS.contains(&child.kind.as_str()))
    {
        let word = text(child);
        let word = word.trim();
        if word.starts_with('@') {
            let on_type = last_modifier == Some(at)
                && holder.children.get(at + 1).is_some_and(leads_with_type);
            if keyword_seen && !on_type {
                hits.push(Hit::at(child.span));
            }
        } else if let Some(rank) = KEYWORD_ORDER.iter().position(|name| *name == word) {
            if highest.is_some_and(|top| rank < top) {
                hits.push(Hit::at(child.span));
            }
            highest = highest.max(Some(rank));
            keyword_seen = true;
        }
    }
}

/// Whether the node is, or starts with, a written type other than `void`: an annotation that
/// is the last modifier before one may be a type annotation, which may follow a keyword.
fn leads_with_type(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "typeType" => true,
        "typeTypeOrVoid" => node.children.first().is_some_and(|c| c.kind == "typeType"),
        "memberDeclaration" | "fieldDeclaration" | "methodDeclaration" => {
            node.children.first().is_some_and(leads_with_type)
        }
        "genericMethodDeclaration" => node.children.get(1).is_some_and(leads_with_type),
        _ => false,
    }
}

/// An annotation of a declaration that shares its line with the token after it.
pub fn annotation_location(allow_parameterless: bool, allow_parameterized: bool) -> FindBoxed {
    Box::new(move |root, _| {
        let tokens = leaves(root);
        visits(root, &|kind| kind == ANNOTATION)
            .into_iter()
            .filter(|visit| {
                visit
                    .ancestors
                    .last()
                    .is_some_and(|holder| HOLDER_KINDS.contains(&holder.kind.as_str()))
            })
            .filter(|visit| {
                misplaced(
                    &tokens,
                    visit.node,
                    allow_parameterless,
                    allow_parameterized,
                )
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn misplaced(
    tokens: &[&SyntaxNode],
    annotation: &SyntaxNode,
    allow_parameterless: bool,
    allow_parameterized: bool,
) -> bool {
    let Some(next) = first_from(tokens, annotation.span.end_offset()).map(|at| tokens[at]) else {
        return false;
    };
    if next.span.start_line() != annotation.span.end_line() {
        return false;
    }
    if annotation
        .children
        .iter()
        .any(|child| child.kind == ARGUMENTS)
    {
        !allow_parameterized
    } else {
        !allow_parameterless
    }
}

/// The annotations of a declaration that neither all share a line with it, nor each have their own.
pub fn openjdk_annotation_location() -> FindBoxed {
    Box::new(|root, _| {
        let tokens = leaves(root);
        let mut hits = Vec::new();
        for node in all_descendants(root) {
            if !OPENJDK_MODIFIERS.contains(&node.kind.as_str()) && !node.children.is_empty() {
                check_declaration(node, &tokens, &mut hits);
            }
        }
        hits
    })
}

fn starts_where_the_previous_ends(annotations: &[&SyntaxNode]) -> bool {
    annotations
        .windows(2)
        .all(|pair| pair[1].span.start_line() == pair[0].span.end_line())
}

fn check_declaration(holder: &SyntaxNode, tokens: &[&SyntaxNode], hits: &mut Vec<Hit>) {
    let annotations: Vec<&SyntaxNode> = holder
        .children
        .iter()
        .filter(|child| OPENJDK_KINDS.contains(&child.kind.as_str()))
        .filter(|child| is_annotation_text(child))
        .collect();
    let Some(last) = annotations.last() else {
        return;
    };
    let chained = first_from(tokens, last.span.end_offset())
        .is_none_or(|at| tokens[at].span.start_line() == last.span.end_line());
    if chained && starts_where_the_previous_ends(&annotations) {
        return;
    }
    for annotation in annotations {
        let shares = first_from(tokens, annotation.span.end_offset())
            .is_some_and(|at| tokens[at].span.start_line() == annotation.span.end_line());
        if shares {
            hits.push(Hit::at(annotation.span));
        }
    }
}

/// The modifiers the language already implies on interface members and nested types.
pub fn redundant_modifier() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for node in all_descendants(root) {
            if node.kind == INTERFACE_BODY || node.kind == CLASS_BODY {
                check_member(node, &mut hits);
            }
        }
        hits
    })
}

fn check_member(holder: &SyntaxNode, hits: &mut Vec<Hit>) {
    let in_interface = holder.kind == INTERFACE_BODY;
    let modifiers: Vec<&SyntaxNode> = holder
        .children
        .iter()
        .filter(|child| REDUNDANT_KINDS.contains(&child.kind.as_str()))
        .collect();
    for member in holder
        .children
        .iter()
        .filter(|child| child.kind.to_lowercase().ends_with("memberdeclaration"))
    {
        let declaration = member.children.first().unwrap_or(member);
        let kind = declaration.kind.as_str();
        if in_interface && METHOD_KINDS.contains(&kind) {
            report(&modifiers, &METHOD_REDUNDANT, hits);
            let own: Vec<&SyntaxNode> = declaration
                .children
                .iter()
                .filter(|child| child.kind == "interfaceMethodModifier")
                .collect();
            report(&own, &METHOD_REDUNDANT, hits);
        } else if in_interface && kind == "constDeclaration" {
            report(&modifiers, &CONSTANT_REDUNDANT, hits);
        } else if NESTED_TYPES.contains(&kind) {
            report(&modifiers, &STATIC, hits);
        }
    }
}

fn report(items: &[&SyntaxNode], redundant: &[&str], hits: &mut Vec<Hit>) {
    items
        .iter()
        .filter(|item| redundant.contains(&text(item).trim()))
        .for_each(|item| hits.push(Hit::at(item.span)));
}
