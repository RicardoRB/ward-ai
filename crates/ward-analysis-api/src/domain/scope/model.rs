//! The values of a scope analysis.

use crate::domain::ir::Span;
use std::collections::BTreeSet;

/// What a name is bound as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BindingKind {
    /// A variable.
    Variable,
    /// A parameter.
    Parameter,
    /// A function.
    Function,
    /// A class.
    Class,
    /// An import.
    Import,
    /// A type.
    Type,
    /// A constant.
    Constant,
    /// A name the language provides.
    Builtin,
}

impl BindingKind {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Variable => "variable",
            Self::Parameter => "parameter",
            Self::Function => "function",
            Self::Class => "class",
            Self::Import => "import",
            Self::Type => "type",
            Self::Constant => "constant",
            Self::Builtin => "builtin",
        }
    }
}

/// A fact about a binding. The order of the variants is the order the dump prints them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BindingFlag {
    /// Declared `global`.
    Global,
    /// Declared `nonlocal`.
    Nonlocal,
    /// Cannot be assigned again.
    Const,
    /// Block scoped.
    Lexical,
    /// Visible from the start of its scope.
    Hoisted,
    /// Exists only for the type checker.
    TypeOnly,
    /// Visible from other files.
    Exported,
    /// Bound by destructuring.
    Destructured,
    /// Bound by unpacking.
    Unpacked,
    /// A constructor parameter that is also a property.
    ParameterProperty,
}

impl BindingFlag {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Nonlocal => "nonlocal",
            Self::Const => "const",
            Self::Lexical => "lexical",
            Self::Hoisted => "hoisted",
            Self::TypeOnly => "type_only",
            Self::Exported => "exported",
            Self::Destructured => "destructured",
            Self::Unpacked => "unpacked",
            Self::ParameterProperty => "parameter_property",
        }
    }
}

/// Where an imported name comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportOrigin {
    /// The module named in the import.
    pub specifier: String,
    /// The member imported, empty for the whole module.
    pub member: String,
    /// Where the import is.
    pub site: Span,
}

/// A name bound in a scope.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Binding {
    /// The name.
    pub name: String,
    /// What it is bound as.
    pub kind: BindingKind,
    /// Where it is declared.
    pub declaration: Span,
    /// The offset from which the name can be read: the end of its own initializer for a property,
    /// the start of the declaration otherwise.
    pub visible_from: usize,
    /// What else is known about it.
    pub flags: BTreeSet<BindingFlag>,
    /// The id of the scope that holds it.
    pub scope: usize,
    /// Where it was imported from, for an import.
    pub origin: Option<ImportOrigin>,
}

impl Binding {
    /// Whether the binding has `flag`.
    #[must_use]
    pub fn has(&self, flag: BindingFlag) -> bool {
        self.flags.contains(&flag)
    }
}

/// The kind of a scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ScopeKind {
    /// The names the language provides.
    Builtin,
    /// A file.
    Module,
    /// A class body.
    Class,
    /// A function body.
    Function,
    /// A block.
    Block,
    /// A comprehension.
    Comprehension,
    /// A lambda.
    Lambda,
}

impl ScopeKind {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Module => "module",
            Self::Class => "class",
            Self::Function => "function",
            Self::Block => "block",
            Self::Comprehension => "comprehension",
            Self::Lambda => "lambda",
        }
    }
}

/// Whether a class body is visible from the functions inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassScopes {
    /// Nested functions see the class names.
    Visible,
    /// Only the class body sees its names.
    Skipped,
}

/// A region of names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// The index of the scope in its unit.
    pub id: usize,
    /// What the scope is.
    pub kind: ScopeKind,
    /// The enclosing scope, none for the builtin one.
    pub parent: Option<usize>,
    /// The region the scope covers.
    pub span: Span,
    /// The names bound here, in declaration order.
    pub bindings: Vec<Binding>,
    /// Whether names may come from outside the file, such as a star import.
    pub open: bool,
}

/// How a name is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReferenceAccess {
    /// Read.
    Read,
    /// Assigned.
    Write,
    /// Deleted.
    Delete,
}

impl ReferenceAccess {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Delete => "delete",
        }
    }
}

/// A use of a name and the binding it resolved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameReference {
    /// The name.
    pub name: String,
    /// Where it is used.
    pub span: Span,
    /// How it is used.
    pub access: ReferenceAccess,
    /// The id of the scope of the use.
    pub scope: usize,
    /// The binding, none when the name is unresolved.
    pub resolved: Option<Binding>,
    /// Whether the use comes before the declaration in the same body.
    pub before_declaration: bool,
}
