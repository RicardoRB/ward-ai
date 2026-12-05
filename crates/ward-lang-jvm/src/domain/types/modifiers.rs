//! The access flags and annotations written in front of a declaration.
use super::model::{ABSTRACT, FINAL, PRIVATE, PROTECTED, PUBLIC, STATIC};
use super::scope::{Exists, TypeScope};
use super::syntax::{child, find, text};
use ward_analysis_api::domain::ir::SyntaxNode;

pub(super) fn flags(modifiers: &[&SyntaxNode]) -> u16 {
    modifiers
        .iter()
        .filter(|modifier| find(modifier, "annotation").is_none())
        .map(|modifier| match text(modifier).as_str() {
            "public" => PUBLIC,
            "private" => PRIVATE,
            "protected" => PROTECTED,
            "static" => STATIC,
            "final" => FINAL,
            "abstract" => ABSTRACT,
            _ => 0,
        })
        .fold(0, |all, flag| all | flag)
}

pub(super) fn has(modifiers: &[&SyntaxNode], word: &str) -> bool {
    modifiers.iter().filter(|modifier| find(modifier, "annotation").is_none()).any(|modifier| text(modifier) == word)
}

/// The qualified names of the annotations, a name that resolves to no class kept as written.
pub(super) fn annotations(modifiers: &[&SyntaxNode], scope: &TypeScope, exists: Exists<'_>) -> Vec<String> {
    modifiers
        .iter()
        .filter_map(|modifier| find(modifier, "annotation"))
        .filter_map(|annotation| child(annotation, "qualifiedName"))
        .map(|name| {
            let written = text(name);
            let segments: Vec<&str> = written.split('.').collect();
            scope.resolve(exists, &segments).or_else(|| scope.single_import(&written)).unwrap_or(written)
        })
        .collect()
}
