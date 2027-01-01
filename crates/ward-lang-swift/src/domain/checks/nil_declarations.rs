//! What a file declares, for `swift-redundant-nil-coalescing`: its scopes, the written types of
//! its values and functions, and the part of a scope where a name bound there can be read.
use super::nil_builder::build;
use super::nil_types::TypeNames;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// What the file says about the type of an expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Optionality {
    Single,
    Double,
    Unknown,
}

/// A region a name can be declared in.
pub(super) struct Scope {
    pub(super) parent: Option<usize>,
    /// The type this scope is the body of.
    pub(super) type_: Option<TypeScope>,
    /// Whether it is a function, which may run after the locals around it are declared.
    pub(super) function: bool,
}

/// The type a scope is the body of.
pub(super) struct TypeScope {
    /// The name as the declaration writes it.
    pub(super) name: String,
    /// The names of the types around it and its own, which tell it from another of the same name.
    pub(super) path: String,
}

/// The offsets a name bound by a statement or a local can be read between.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reach {
    pub(super) from: usize,
    pub(super) to: usize,
}

/// A declaration of a name: the scope it is in, its written type, if it has one, and its reach,
/// none when the whole scope reads it.
#[derive(Clone, Copy)]
pub(super) struct Binding<'a> {
    pub(super) scope: usize,
    pub(super) type_: Option<&'a SyntaxNode>,
    pub(super) reach: Option<Reach>,
}

/// An expression that may read a declaration.
#[derive(Debug, Clone, Copy)]
pub(super) struct Read {
    pub(super) scope: usize,
    pub(super) offset: usize,
}

/// The declarations of one file and the expressions that may read them.
pub(super) struct Declarations<'a> {
    pub(super) scopes: Vec<Scope>,
    pub(super) values: BTreeMap<String, Vec<Binding<'a>>>,
    pub(super) functions: BTreeMap<String, Vec<Binding<'a>>>,
    /// The paths of the types that have supertypes or an extension.
    pub(super) open_types: BTreeSet<String>,
    pub(super) expressions: Vec<(&'a SyntaxNode, usize)>,
    pub(super) types: TypeNames,
}

impl<'a> Declarations<'a> {
    pub(super) fn of(root: &'a SyntaxNode) -> Self {
        build(root)
    }

    /// Every `expression` node of the file with the scope it is in.
    pub(super) fn expressions(&self) -> &[(&'a SyntaxNode, usize)] {
        &self.expressions
    }
}
