//! What one file itself writes about its expressions, from the syntax tree and its scopes and with
//! no type facts: the annotations of names, parameters and fields, the values of variables that are
//! never written again, casts, literals, the declarations of the functions and methods of the file,
//! its enums, and the standard globals it does not declare itself. Everything that is not sure is
//! unknown.

mod aliases;
mod bound;
mod calls;
mod class_methods;
mod declared;
mod functions;
mod index;
pub(crate) mod syntax;
pub(crate) mod types;
mod values;

pub use functions::{Signature, WrittenParameter};
pub(crate) use functions::type_parameter_names;

use index::Index;
use values::Trail;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::{Binding, BindingKind};
use ward_analysis_engine::domain::check::{ScopeView, first_leaf};

/// What one file writes. Build it once for a file, and only when a rule needs it.
pub struct Written<'u> {
    index: Index<'u>,
}

impl<'u> Written<'u> {
    /// What the file of `root` writes. Without scopes no name is known.
    #[must_use]
    pub fn new(root: &'u SyntaxNode, view: Option<&'u ScopeView>) -> Self {
        Self { index: Index::new(root, view) }
    }

    /// The compact text of the type the file writes for `expression`, below `ancestors`, with the
    /// aliases of the file expanded; none when the file does not say.
    #[must_use]
    pub fn type_of(&self, expression: &SyntaxNode, ancestors: &[&SyntaxNode]) -> Option<String> {
        self.value_type(expression, ancestors, &mut Trail::default())
    }

    /// What the name that `expression` starts with resolves to, none for a name the file does not
    /// declare and for a global.
    #[must_use]
    pub fn binding(&self, expression: &SyntaxNode) -> Option<&'u Binding> {
        let leaf = first_leaf(expression)?;
        self.index
            .references
            .get(&leaf.span.start_offset())
            .copied()
            .filter(|binding| binding.kind != BindingKind::Builtin)
    }

    /// The members of the enum `name`, when the file declares exactly one of that name.
    #[must_use]
    pub fn enum_members(&self, name: &str) -> Option<Vec<String>> {
        match self.index.enums.get(name)?.as_slice() {
            [only] => Some(index::members_of(only)),
            _ => None,
        }
    }

    /// Whether the file binds `name` itself, as a value or a type, so it is not the global.
    #[must_use]
    pub fn declares_name(&self, name: &str) -> bool {
        self.index.declares_name(name)
    }

    /// Whether the file declares a class or an interface named `name`.
    #[must_use]
    pub fn is_declared_type(&self, name: &str) -> bool {
        self.index.classes.contains(name)
    }
}
