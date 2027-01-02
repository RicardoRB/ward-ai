//! Javadoc checks that read the declaration a comment documents.
use crate::domain::checks::javadoc::comment_tags::{Declaration, MODIFIER_KINDS, comment_text, is_javadoc, kinds_of, rows_of};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};

// ---- inherit-doc ----

const TYPES: [&str; 4] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
];
const ALWAYS: [&str; 3] = [
    "fieldDeclaration",
    "constructorDeclaration",
    "compactConstructorDeclaration",
];
const KINDS: [&str; 9] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "fieldDeclaration",
    "constructorDeclaration",
    "compactConstructorDeclaration",
    "methodDeclaration",
    "interfaceMethodDeclaration",
];
const OBJECT_METHODS: [&str; 5] = ["toString", "equals", "hashCode", "clone", "finalize"];

fn has_supertype(class: &SyntaxNode) -> bool {
    class
        .children
        .iter()
        .any(|c| c.kind == "'extends'" || c.kind == "'implements'")
}

fn enclosing_type<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    for ancestor in ancestors.iter().rev() {
        if ancestor.kind == "classCreatorRest" || ancestor.kind == "enumConstant" {
            return None;
        }
        if TYPES.contains(&ancestor.kind.as_str()) {
            return Some(ancestor);
        }
    }
    None
}

fn method_name(method: &SyntaxNode) -> String {
    let skipped = kinds_of(&[
        "typeTypeOrVoid",
        "typeType",
        "typeParameters",
        "formalParameters",
        "annotation",
    ]);
    first_descendant(method, "identifier", &skipped)
        .map(text)
        .unwrap_or_default()
}

/// A `{@inheritDoc}` in the Javadoc of a declaration that inherits nothing.
pub fn inherit_doc() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| KINDS.contains(&k)) {
            let declaration = Declaration::of(&visit, &modifier_kinds);
            let Some(comment) = declaration.previous_sibling().filter(|c| is_javadoc(c)) else {
                continue;
            };
            if !comment_text(comment).contains("{@inheritDoc}") {
                continue;
            }
            let kind = visit.node.kind.as_str();
            let lacks = if ALWAYS.contains(&kind) {
                true
            } else if TYPES.contains(&kind) {
                !has_supertype(visit.node)
            } else {
                enclosing_type(&visit.ancestors).is_some_and(|t| !has_supertype(t))
                    && !declaration
                        .modifiers(visit.node, &modifier_kinds)
                        .iter()
                        .any(|m| m == "Override")
                        && !OBJECT_METHODS.contains(&method_name(visit.node).as_str())
            };
            if lacks
                && let Some(row) = rows_of(comment)
                    .into_iter()
                    .find(|r| r.text.contains("{@inheritDoc}"))
            {
                let at = row
                    .text
                    .find("{@inheritDoc}")
                    .map_or(0, |byte| row.text[..byte].chars().count());
                hits.push(Hit::at(row.at(at, comment.span)));
            }
        }
        hits
    })
}
