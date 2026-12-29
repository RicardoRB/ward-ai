//! The uses of the names that the imports and the tagged declarations of a file bind, and the
//! import locals it declares again, read in one pass over its identifiers.

use super::{DEFAULT, NAMESPACE_IMPORT, NameReference, NameUses};
use crate::domain::project::imports::ImportedName;
use crate::domain::project::jsdoc::Tags;
use crate::domain::project::modules::Symbol;
use crate::domain::project::occurrences::{Occurrence, Role, occurrences, other_counts};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, visits};

/// What the identifiers of a file say about the names it binds.
#[derive(Default)]
pub(super) struct Occurs {
    pub(super) uses: BTreeMap<String, NameUses>,
    pub(super) shadowed: BTreeSet<String>,
}

/// The names whose references are kept: all of those of `every`, and those of `namespaces` that
/// are followed by a member, the only ones a namespace import can report.
struct Wanted<'a> {
    every: BTreeSet<&'a str>,
    namespaces: BTreeSet<&'a str>,
}

impl<'a> Wanted<'a> {
    fn of(imports: &'a [ImportedName], tags: &'a BTreeMap<String, Tags>) -> Self {
        let named = imports.iter().filter(|import| import.member != DEFAULT && import.member != NAMESPACE_IMPORT);
        Self {
            every: named.map(|import| import.local.as_str()).chain(tags.keys().map(String::as_str)).collect(),
            namespaces: imports.iter().filter(|import| import.member == NAMESPACE_IMPORT).map(|import| import.local.as_str()).collect(),
        }
    }

    fn is_empty(&self) -> bool {
        self.every.is_empty() && self.namespaces.is_empty()
    }
}

pub(super) fn read(tree: &SyntaxNode, imports: &[ImportedName], tags: &BTreeMap<String, Tags>) -> Occurs {
    let wanted = Wanted::of(imports, tags);
    if imports.is_empty() && wanted.is_empty() {
        return Occurs::default();
    }
    let seen = occurrences(tree);
    let others = other_counts(&seen);
    Occurs { shadowed: shadowed(tree, imports, &others), uses: uses(&seen, &others, &wanted) }
}

/// The import locals that are written as something else than their binding. The name of
/// `import x = ..` is written as a declaration, those of an import list are not.
fn shadowed(tree: &SyntaxNode, imports: &[ImportedName], others: &BTreeMap<&str, usize>) -> BTreeSet<String> {
    let equals: BTreeSet<&str> = visits(tree, &|kind| kind == "importEqualsDeclaration")
        .iter()
        .filter_map(|visit| leaves(visit.node).get(1).copied().map(leaf_text))
        .collect();
    imports
        .iter()
        .filter(|import| others.get(import.local.as_str()).is_some_and(|count| *count > usize::from(equals.contains(import.local.as_str()))))
        .map(|import| import.local.clone())
        .collect()
}

fn uses(seen: &[Occurrence], others: &BTreeMap<&str, usize>, wanted: &Wanted<'_>) -> BTreeMap<String, NameUses> {
    let names = wanted.every.iter().chain(&wanted.namespaces);
    let mut found: BTreeMap<String, NameUses> = names
        .map(|name| ((*name).to_owned(), NameUses { others: others.get(name).copied().unwrap_or(0), references: Vec::new() }))
        .collect();
    for (index, occurrence) in seen.iter().enumerate() {
        if occurrence.role != Role::Reference || occurrence.after_dot {
            continue;
        }
        let Some(uses) = found.get_mut(&occurrence.name) else { continue };
        let member = member_after(seen, index).map(|member| Symbol { name: member.name.clone(), span: member.span });
        if member.is_some() || wanted.every.contains(occurrence.name.as_str()) {
            uses.references.push(NameReference { span: occurrence.span, member });
        }
    }
    found
}

/// The identifier written as `name.member` after the occurrence at `index`.
fn member_after(seen: &[Occurrence], index: usize) -> Option<&Occurrence> {
    let member = seen.get(index + 1)?;
    (member.after_dot && member.previous.as_deref() == Some(".") && seen[index].next.as_deref() == Some(".")).then_some(member)
}
