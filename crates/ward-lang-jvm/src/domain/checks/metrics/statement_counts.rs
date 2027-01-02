//! How many statements a method, type or file has.
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;

// ---- ncss ----

const TYPES: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

const COUNTED: [&str; 10] = [
    "statement",
    "localVariableDeclaration",
    "fieldDeclaration",
    "methodDeclaration",
    "constructorDeclaration",
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

fn counts(node: &SyntaxNode) -> bool {
    let wraps_block =
        node.kind == "statement" && node.children.len() == 1 && node.children[0].kind == "block";
    COUNTED.contains(&node.kind.as_str()) && !wraps_block
}

fn count(node: &SyntaxNode, skips: &[&str]) -> usize {
    node.children
        .iter()
        .map(|child| {
            usize::from(counts(child))
                + if skips.contains(&child.kind.as_str()) {
                    0
                } else {
                    count(child, skips)
                }
        })
        .sum()
}

fn over(node: &SyntaxNode, value: usize, max: usize) -> Option<Hit> {
    (value > max).then(|| Hit::with_limit(node.span, value.to_string(), max.to_string()))
}

/// A method, type or file with more non-commenting source statements than allowed.
pub fn ncss(method_max: usize, class_max: usize, file_max: usize) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| {
            k == "methodDeclaration" || k == "constructorDeclaration"
        }) {
            hits.extend(over(
                visit.node,
                1 + count(visit.node, &["classBody", "classDeclaration"]),
                method_max,
            ));
        }
        for visit in visits(root, &|k| TYPES.contains(&k)) {
            hits.extend(over(visit.node, 1 + count(visit.node, &TYPES), class_max));
        }
        for visit in visits(root, &|k| k == "compilationunit") {
            hits.extend(over(visit.node, count(visit.node, &[]), file_max));
        }
        hits
    })
}
