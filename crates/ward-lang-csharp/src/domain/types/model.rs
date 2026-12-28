//! What the project declares: types by name with the parts of each partial type, and the usings
//! that bring names into scope.

use super::expr::TypeExpr;
use std::collections::BTreeSet;
use std::sync::Arc;
use ward_analysis_api::domain::types::{ParameterModifier, TypeKind};

/// A `using` directive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Using {
    /// `using A.B;`
    Namespace(String),
    /// `using static A.B;`
    Static(String),
    /// `using Name = A.B;`
    Alias(String, Option<TypeExpr>),
}

/// A namespace the code is inside, with the usings written in its declaration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Level {
    pub namespace: String,
    pub usings: Vec<Using>,
}

/// What a member is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MemberKind {
    Method,
    Constructor,
    Field,
    Property,
}

/// The value of a `const` initializer, as far as its syntax says: names are looked up where it is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Const {
    Text(String),
    Bool(bool),
    Long(i64),
    /// The bits of the number.
    Double(u64),
    /// A name used on its own.
    Name(String),
    /// `A.B.C`: the names of a type and then of a constant.
    Path(Vec<String>),
    /// `+`, `-` or `*` of two constants.
    Op(char, Box<Const>, Box<Const>),
    Neg(Box<Const>),
}

/// A parameter of a method.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Param {
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub modifier: Option<ParameterModifier>,
    /// The `this` of the first parameter of an extension method.
    pub is_this: bool,
    /// Whether the parameter has a default value.
    pub optional: bool,
    /// The attribute names written on the parameter, without the `Attribute` suffix.
    pub attributes: Vec<String>,
}

/// Where a declaration comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Library {
    /// The project declares it.
    Project,
    /// The library table lists every member of it.
    Complete,
    /// The library table lists only the members the rules need.
    Partial,
}

/// A member a type declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Member {
    pub kind: MemberKind,
    pub name: String,
    pub mods: BTreeSet<String>,
    /// The type of a field or property, the return type of a method.
    pub ty: Option<TypeExpr>,
    pub params: Vec<Param>,
    pub type_params: Vec<String>,
    pub attributes: Vec<String>,
    /// Whether the method has no body.
    pub bodyless: bool,
    /// The value of a `const` field, when its initializer is one this reads.
    pub value: Option<Const>,
}

/// A user-defined conversion operator: the type of its parameter and the type it returns, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Conversion {
    pub explicit: bool,
    pub from: Option<TypeExpr>,
    pub to: Option<TypeExpr>,
}

/// One declaration of a type: a partial type has several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Part {
    pub file: String,
    pub levels: Arc<[Level]>,
    /// The keys of the types this one is nested in, outermost first.
    pub outer: Vec<String>,
    /// The type parameters in scope: those of the enclosing types and its own.
    pub type_params: Vec<String>,
    pub bases: Vec<Option<TypeExpr>>,
    pub members: Vec<Member>,
    pub attributes: Vec<String>,
    /// The names of the primary constructor parameters, which are in scope in every member.
    pub primary: Vec<String>,
    /// Whether the part declares an `implicit` or `explicit` conversion operator.
    pub converts: bool,
    /// The conversion operators the part declares.
    pub conversions: Vec<Conversion>,
    /// Whether the part declares `operator ==`.
    pub equates: bool,
}

/// A declared type, all its parts merged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Decl {
    /// The dotted name without the arity.
    pub name: String,
    pub arity: usize,
    pub kind: TypeKind,
    pub mods: BTreeSet<String>,
    pub parts: Vec<Part>,
    pub library: Library,
    /// The key of each base type that is declared in the project; none for one that is not.
    pub bases: Vec<Option<String>>,
}

impl Decl {
    pub fn is_value_type(&self) -> bool {
        matches!(self.kind, TypeKind::Struct | TypeKind::Enum)
    }

    pub fn has_unresolved_base(&self) -> bool {
        self.bases.iter().any(Option::is_none)
    }
}

/// The key of a type: its dotted name and its arity.
pub(super) fn key(name: &str, arity: usize) -> String {
    format!("{name}`{arity}")
}

/// `prefix.name`, or just `name` when the prefix is empty.
pub(super) fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") }
}
