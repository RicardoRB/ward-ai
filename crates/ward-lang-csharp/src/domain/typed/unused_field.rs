//! `private-field-never-used`: a private field of a type that is not partial, whose name appears
//! nowhere else in the file, not even in an interpolated string. The type has no part in another
//! file, so nothing outside the file can name a private member.

use super::tree::{TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("private-field-never-used", private_field_never_used),
];

/// The declarator of each private field that nothing reads or writes.
#[must_use]
pub fn private_field_never_used(root: &SyntaxNode) -> Vec<Span> {
    let uses = Uses::of(root);
    let all = type_declarations(root);
    let mut found = Vec::new();
    for decl in classes_and_structs(&all, |d| partial_or_laid_out(d, &all)) {
        let inline_array = is_inline_array(decl);
        for field in decl.members.iter().filter(|m| m.body.kind == "field_declaration" && private_plain(&m.mods) && !m.attributed && !(inline_array && !m.mods.contains("static"))) {
            let Some(declarators) = child(field.body, "variable_declarators") else { continue };
            for declarator in children(declarators, "variable_declarator") {
                let name = child(declarator, "identifier").map(text).unwrap_or_default();
                if uses.exactly(&name, 1) {
                    found.push(declarator.span);
                }
            }
        }
    }
    found
}

fn private_plain(mods: &std::collections::BTreeSet<String>) -> bool {
    !["public", "protected", "internal", "const", "extern", "volatile"].iter().any(|m| mods.contains(*m))
}

/// A struct marked `[InlineArray(n)]`: the compiler requires its one instance field, which nothing reads.
fn is_inline_array(decl: &TypeDecl<'_>) -> bool {
    decl.node.kind == "struct_declaration"
        && decl.attributes.iter().any(|c| {
            let written = text(c);
            mentions(&written, "InlineArray") || mentions(&written, "InlineArrayAttribute")
        })
}

/// A type is partial, or lies inside one, or says how it is laid out in memory.
pub(super) fn partial_or_laid_out(decl: &TypeDecl<'_>, all: &[TypeDecl<'_>]) -> bool {
    all.iter().any(|d| d.mods.contains("partial") && contains(d.node, decl.node)) || decl.node.children.iter().any(|c| text(c).contains("StructLayout"))
}

fn contains(outer: &SyntaxNode, inner: &SyntaxNode) -> bool {
    outer.span.start_offset() <= inner.span.start_offset() && inner.span.end_offset() <= outer.span.end_offset()
}

/// How often each identifier is written in a file, and the interpolated strings that could name one.
pub(crate) struct Uses {
    names: HashMap<String, usize>,
    interpolated: Vec<String>,
}

impl Uses {
    pub(crate) fn of(root: &SyntaxNode) -> Self {
        let mut uses = Self { names: HashMap::new(), interpolated: Vec::new() };
        uses.count(root);
        uses
    }

    fn count(&mut self, node: &SyntaxNode) {
        if node.kind == "identifier" {
            *self.names.entry(text(node)).or_default() += 1;
        } else if node.children.is_empty() {
            let token = text(node);
            if token.starts_with('$') || token.starts_with("@$") {
                self.interpolated.push(token);
            }
        }
        node.children.iter().for_each(|c| self.count(c));
    }

    /// How often `name` is written as an identifier.
    pub(crate) fn written(&self, name: &str) -> usize {
        self.names.get(name).copied().unwrap_or(0)
    }

    /// Whether `name` is written `times` times in the file and no interpolated string names it.
    pub(crate) fn exactly(&self, name: &str, times: usize) -> bool {
        self.names.get(name).copied() == Some(times) && !self.interpolated.iter().any(|s| mentions(s, name))
    }
}

/// The class and struct declarations of `all` that `skip` does not skip.
pub(crate) fn classes_and_structs<'a, 't>(all: &'a [TypeDecl<'t>], skip: impl Fn(&TypeDecl<'t>) -> bool + 'a) -> impl Iterator<Item = &'a TypeDecl<'t>> + 'a {
    all.iter().filter(move |d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !skip(d))
}

fn mentions(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}
