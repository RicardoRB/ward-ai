//! Where the code of a unit writes each name, as a token or as a `$name` of a string template; a
//! comment and the text of a string write none.

use std::collections::HashMap;
use crate::domain::checks::kotlin::syntax_rows::has_modifier;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{code_name, leaves, text, visits};
use crate::domain::checks::field_accesses::{PERSISTENCE_ANNOTATIONS, PERSISTENCE_PACKAGES};

/// The annotations whose compiler plugin reads every property of a class.
const READING_ANNOTATIONS: [&str; 2] = ["@Serializable", "@Parcelize"];

/// The offsets of each name in the code of a unit.
pub struct Mentions<'a> {
    root: &'a SyntaxNode,
    places: HashMap<&'a str, Vec<usize>>,
}

impl<'a> Mentions<'a> {
    /// The names of the tree under `root`.
    #[must_use]
    pub fn of(root: &'a SyntaxNode) -> Self {
        let mut found: HashMap<&str, Vec<usize>> = HashMap::new();
        for leaf in leaves(root) {
            if let Some(name) = code_name(leaf) {
                found.entry(name).or_default().push(leaf.span.start_offset());
            }
        }
        Self { root, places: found }
    }

    /// Whether code the compiler generates reads the property declared at `declaration`: `equals`,
    /// `hashCode` and `toString` read the constructor properties of a data or value class, and a
    /// serializer reads every property of its class. A persistence provider reads the properties of
    /// an entity; those of its companion and nested objects are not stored.
    #[must_use]
    pub fn generated_reads(&self, declaration: Span) -> bool {
        let Some(class) = visits(self.root, &|kind| kind == "classDeclaration")
            .into_iter()
            .map(|visit| visit.node)
            .filter(|class| holds(class, declaration))
            .min_by_key(|class| class.span.end_offset() - class.span.start_offset())
        else {
            return false;
        };
        let compared = ["data", "value"].iter().any(|word| has_modifier(class, word))
            && class.children.iter().any(|part| part.kind == "primaryConstructor" && holds(part, declaration));
        compared
            || READING_ANNOTATIONS.iter().any(|name| has_modifier(class, name))
            || persisted(self.root, class, declaration)
    }

    /// Whether the code writes `name` outside its declaration.
    #[must_use]
    pub fn elsewhere(&self, name: &str, declaration: Span) -> bool {
        self.places.get(name).is_some_and(|places| {
            places.iter().any(|&at| at < declaration.start_offset() || at >= declaration.end_offset())
        })
    }
}

/// Whether the written annotation is that of a persistence provider: written with its package or
/// imported from it.
fn of_a_provider(root: &SyntaxNode, written: &str) -> bool {
    let written = written.split('(').next().unwrap_or_default();
    let bare = written.rsplit([':', '@']).next().unwrap_or_default();
    let (package, name) = bare.rsplit_once('.').unwrap_or(("", bare));
    if !PERSISTENCE_ANNOTATIONS.contains(&name) {
        return false;
    }
    if !package.is_empty() {
        return PERSISTENCE_PACKAGES.contains(&package);
    }
    visits(root, &|kind| kind == "importHeader").into_iter().any(|import| {
        let written = text(import.node);
        let path = written.trim_start_matches("import").trim_end_matches([';', '\n', '\r']);
        PERSISTENCE_PACKAGES.iter().any(|package| path == format!("{package}.{name}") || path == format!("{package}.*"))
    })
}

fn persisted(root: &SyntaxNode, class: &SyntaxNode, declaration: Span) -> bool {
    let entity = class
        .children
        .iter()
        .filter(|child| child.kind == "modifierList")
        .flat_map(|list| visits(list, &|kind| kind == "annotation"))
        .any(|annotation| of_a_provider(root, &text(annotation.node)));
    entity
        && !visits(class, &|kind| kind == "companionObject" || kind == "objectDeclaration")
            .into_iter()
            .any(|object| holds(object.node, declaration))
}

fn holds(node: &SyntaxNode, at: Span) -> bool {
    node.span.start_offset() <= at.start_offset() && at.end_offset() <= node.span.end_offset()
}
