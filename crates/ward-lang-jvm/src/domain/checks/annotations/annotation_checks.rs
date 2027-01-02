//! The checks over where annotations stand and which annotations a declaration must carry.
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const ANNOTATION: &str = "annotation";
const PACKAGE: &str = "package";
const HOLDERS: [&str; 2] = ["modifier", "classOrInterfaceModifier"];
const ACCESS: [&str; 3] = ["public", "protected", "private"];
const WATCHED_KINDS: [&str; 4] = [
    "modifier",
    "classOrInterfaceModifier",
    "variableModifier",
    "interfaceMethodModifier",
];
const METHOD_KINDS: [&str; 3] = ["methodDeclaration", "interfaceMethodDeclaration", "genericMethodDeclaration"];
const BODIES: [&str; 2] = ["classBodyDeclaration", "interfaceBodyDeclaration"];
const QUOTE: &str = "\"";
const QUOTE_MINIMUM: usize = 2;

/// An annotation of a declaration whose next token starts on another line.
pub fn annotation_on_same_line() -> FindBoxed {
    Box::new(|root, _| {
        let tokens = leaves(root);
        visits(root, &|kind| kind == ANNOTATION)
            .into_iter()
            .filter(|visit| {
                visit.ancestors.last().is_some_and(|holder| HOLDERS.contains(&holder.kind.as_str()))
            })
            .filter(|visit| {
                tokens
                    .iter()
                    .find(|token| token.span.start_offset() >= visit.node.span.end_offset())
                    .is_some_and(|next| next.span.start_line() != visit.node.span.end_line())
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

/// An annotation on the `package` declaration of a file other than `package-info.java`.
pub fn package_annotation() -> FindBoxed {
    Box::new(|root, unit| {
        if unit.path().rsplit('/').next() == Some("package-info.java") {
            return Vec::new();
        }
        visits(root, &|kind| kind == "packageDeclaration")
            .into_iter()
            .flat_map(|visit| visit.node.children.iter().filter(|c| c.kind == ANNOTATION))
            .map(|annotation| Hit::at(annotation.span))
            .collect()
    })
}

/// A `@SuppressWarnings` annotation that names a warning the pattern matches.
pub fn suppress_warnings(format: JavaRegex) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kind == ANNOTATION)
            .into_iter()
            .filter(|visit| text(visit.node).starts_with("@SuppressWarnings"))
            .filter(|visit| names_bad_warning(visit.node, &format))
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}

fn names_bad_warning(annotation: &SyntaxNode, format: &JavaRegex) -> bool {
    leaves(annotation).into_iter().map(leaf_text).any(|literal| {
        literal.len() >= QUOTE_MINIMUM
            && literal.starts_with(QUOTE)
            && literal.ends_with(QUOTE)
            && format.is_match(&literal[1..literal.len() - 1])
    })
}

/// The watched annotations a declaration carries without the access level the rule allows.
pub fn annotated_declaration_visibility(
    annotations: BTreeSet<String>,
    visibility: BTreeSet<String>,
) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for node in all_descendants(root) {
            if WATCHED_KINDS.contains(&node.kind.as_str()) {
                continue;
            }
            let items: Vec<&SyntaxNode> = node
                .children
                .iter()
                .filter(|child| WATCHED_KINDS.contains(&child.kind.as_str()))
                .collect();
            let access = access_of(&items);
            for item in items {
                if is_watched(&text(item), &annotations) && !visibility.contains(&access) {
                    hits.push(Hit::at(item.span));
                }
            }
        }
        hits
    })
}

fn access_of(items: &[&SyntaxNode]) -> String {
    items
        .iter()
        .map(|item| text(item).trim().to_owned())
        .find(|word| ACCESS.contains(&word.as_str()))
        .unwrap_or_else(|| PACKAGE.to_owned())
}

fn is_watched(item: &str, annotations: &BTreeSet<String>) -> bool {
    let Some(rest) = item.trim().strip_prefix('@') else {
        return false;
    };
    let name = rest.split('(').next().unwrap_or("").trim();
    annotations
        .iter()
        .any(|full| full == name || full.ends_with(&format!(".{name}")))
}

/// The regular expression that finds `tag` in a Javadoc comment.
#[must_use]
pub fn tag_pattern(tag: &str) -> String {
    let quoted: String = tag
        .chars()
        .flat_map(|c| {
            let escaped = "\\.[]{}()*+-?^$|".contains(c);
            escaped.then_some('\\').into_iter().chain(std::iter::once(c))
        })
        .collect();
    if tag.starts_with('@') {
        format!("(?<!\\{{@code )(?<!\\{{@literal )(?<![\\w{{]){quoted}(?!\\w)")
    } else {
        quoted
    }
}

/// A member whose Javadoc carries `tag` but that lacks the `annotation`.
pub fn javadoc_annotation(
    tag: JavaRegex,
    annotation: String,
    methods_only: bool,
) -> FindBoxed {
    Box::new(move |root, unit| {
        let mut hits = Vec::new();
        for node in all_descendants(root) {
            let Some(first) = node.children.first() else {
                continue;
            };
            if BODIES.contains(&node.kind.as_str())
                && is_missing(node, &tag, &annotation, methods_only, unit.text())
            {
                hits.push(Hit::at(first.span));
            }
        }
        hits
    })
}

fn is_missing(
    member: &SyntaxNode,
    tag: &JavaRegex,
    annotation: &str,
    methods_only: bool,
    source: &str,
) -> bool {
    let Some(start) = member.children.first().map(|first| first.span.start_offset()) else {
        return false;
    };
    let Some(javadoc) = javadoc_before(start, source) else {
        return false;
    };
    if !tag.is_match(javadoc) {
        return false;
    }
    if methods_only && !all_descendants(member).iter().any(|n| METHOD_KINDS.contains(&n.kind.as_str())) {
        return false;
    }
    // A private or static method overrides nothing, and the annotation on it does not compile.
    if annotation == "@Override" && overrides_nothing(member) {
        return false;
    }
    !member.children.iter().any(|child| {
        let word = text(child);
        let word = word.trim();
        word == annotation || word.starts_with(&format!("{annotation}("))
    })
}

fn overrides_nothing(member: &SyntaxNode) -> bool {
    let interface_words = all_descendants(member).into_iter().filter(|n| n.kind == "interfaceMethodModifier");
    member
        .children
        .iter()
        .chain(interface_words)
        .any(|word| matches!(text(word).trim(), "private" | "static"))
}

/// The Javadoc comment that ends just before the code point `offset`, when there is one.
fn javadoc_before(offset: usize, source: &str) -> Option<&str> {
    let end = source
        .char_indices()
        .nth(offset)
        .map_or(source.len(), |(index, _)| index);
    let before = source[..end].trim_end();
    if !before.ends_with("*/") {
        return None;
    }
    let open = before.rfind("/*")?;
    before[open..].starts_with("/**").then(|| &before[open..])
}
