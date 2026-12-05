//! Javadoc checks that read the declaration a comment documents.
use super::javadoc::{Declaration, MODIFIER_KINDS, comment_text, is_javadoc, kinds_of, rows_of};
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{first_descendant, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

fn regex(source: &str) -> JavaRegex {
    JavaRegex::new(source).unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"))
}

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

// ---- missing-deprecated ----

const METHOD_KINDS: [&str; 3] = [
    "methodDeclaration",
    "interfaceMethodDeclaration",
    "genericMethodDeclaration",
];

fn javadoc_before(offset: usize, written: &str) -> Option<&str> {
    let before = written[..offset.min(written.len())].trim_end();
    if !before.ends_with("*/") {
        return None;
    }
    let open = before.rfind("/*")?;
    before[open..].starts_with("/**").then(|| &before[open..])
}

fn has_annotation(child: &SyntaxNode, annotation: &str) -> bool {
    let written = text(child);
    let written = written.trim();
    written == annotation || written.starts_with(&format!("{annotation}("))
}

/// A declaration whose Javadoc has `tag` but that lacks `annotation`.
pub fn missing_deprecated(tag: &str, annotation: String, methods_only: bool) -> FindBoxed {
    let pattern = if tag.starts_with('@') {
        regex(&format!(
            "(?<!\\{{@code )(?<!\\{{@literal )(?<![\\w{{]){}(?!\\w)",
            quote(tag)
        ))
    } else {
        regex(&quote(tag))
    };
    Box::new(move |root, unit| {
        let source = unit.text();
        all_descendants(root)
            .into_iter()
            .filter(|n| n.kind == "classBodyDeclaration" || n.kind == "interfaceBodyDeclaration")
            .filter(|member| !member.children.is_empty())
            .filter(|member| {
                let start = member.children[0]
                    .span
                    .byte_range(source)
                    .map_or(0, |r| r.start);
                let Some(javadoc) = javadoc_before(start, source) else {
                    return false;
                };
                pattern.is_match(javadoc)
                    && (!methods_only
                        || all_descendants(member)
                            .into_iter()
                            .any(|n| METHOD_KINDS.contains(&n.kind.as_str())))
                    && !member
                        .children
                        .iter()
                        .any(|c| has_annotation(c, &annotation))
            })
            .map(|member| Hit::at(member.children[0].span))
            .collect()
    })
}

fn quote(literal: &str) -> String {
    format!("\\Q{literal}\\E")
}
