//! What a file offers to the rest of the project.

use super::span::Span;
use std::collections::{BTreeMap, BTreeSet};

/// A named declaration.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Symbol {
    /// The name.
    pub name: String,
    /// Where it is declared.
    pub span: Span,
    /// What it is, empty when the language says nothing.
    pub kind: String,
    /// More about it, empty when there is nothing.
    pub detail: String,
}

/// An import or another reference to a file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reference {
    /// The text the language names the target with.
    pub specifier: String,
    /// Where the reference is.
    pub span: Span,
    /// Whether the import runs after the module has loaded: only the type checker needs it, or it sits
    /// in the body of a function. Such an import is how a cycle between modules is broken.
    pub deferred: bool,
}

/// The exports, imports and names of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSummary {
    /// The path of the file.
    pub path: String,
    /// What the file exports.
    pub exports: Vec<Symbol>,
    /// What the file imports.
    pub imports: Vec<Reference>,
    /// What the file declares.
    pub declared: Vec<Symbol>,
    /// The names the file reads.
    pub used_names: BTreeSet<String>,
    /// The names the file assigns.
    pub assigned_names: BTreeSet<String>,
    /// The types the file declares, with their namespace, when a resolver of value flows reads
    /// them ([`DependencyResolver::flow_edges`](crate::domain::port::DependencyResolver::flow_edges)).
    pub declared_types: BTreeSet<String>,
    /// The simple names of the types that the file's types derive from, for the same resolvers.
    pub base_types: BTreeSet<String>,
    /// The imports of the file that hold for every file of the project, for the same resolvers.
    pub global_imports: BTreeSet<String>,
    /// A digest of what the type facts of other files read of the file, empty when the language
    /// gives none.
    pub types_digest: String,
}

impl FileSummary {
    /// A summary that has no used or assigned names.
    #[must_use]
    pub fn declarations(
        path: impl Into<String>,
        exports: Vec<Symbol>,
        imports: Vec<Reference>,
        declared: Vec<Symbol>,
    ) -> Self {
        Self {
            path: path.into(),
            exports,
            imports,
            declared,
            used_names: BTreeSet::new(),
            assigned_names: BTreeSet::new(),
            declared_types: BTreeSet::new(),
            base_types: BTreeSet::new(),
            global_imports: BTreeSet::new(),
            types_digest: String::new(),
        }
    }

    /// The summary with the digest of what the type facts read of the file.
    #[must_use]
    pub fn with_types(mut self, digest: String) -> Self {
        self.types_digest = digest;
        self
    }
}

/// A dependency of one file on another.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DependencyEdge {
    /// The path of the importing file.
    pub from: String,
    /// The path of the imported file.
    pub to: String,
    /// The reference that makes the dependency.
    pub reference: Reference,
}

/// The type of each expression a type resolver answered, by span.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExpressionTypes {
    /// The display form of the type of each known expression.
    pub types: BTreeMap<Span, String>,
}
