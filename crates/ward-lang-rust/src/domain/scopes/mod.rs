//! The lexical scopes of a Rust file. Every `let` starts a scope that lasts to the end of its
//! block, so a later `let` of the same name shadows the earlier one and an initializer reads the
//! earlier binding. Items of a block are visible in the whole block. A match arm, a closure, a
//! `for` loop and an `if let` or `while let` each have a scope of their own. An identifier pattern
//! that starts with an upper-case letter names a constant or a variant, as convention (and the
//! compiler's lint) require, so it is a reference and not a binding. Methods are not names in
//! scope, and a glob import makes the scope open. Names that a macro defines are not seen.

mod declarations;
mod macros;
mod patterns;
mod walk;

pub(crate) use macros::inside;

use std::collections::BTreeSet;
use std::sync::Arc;
use walk::Walk;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{BuiltinNames, ScopeAnalysis};
use ward_analysis_api::domain::scope::{ClassScopes, ScopeBuilder, UnitScopes};

/// The scopes of the file whose tree is `tree`, which need no builtin names.
#[must_use]
pub fn scopes_of(tree: &SyntaxNode) -> UnitScopes {
    let mut walk = Walk::new(ScopeBuilder::new(tree.span, ClassScopes::Visible));
    walk.visit(tree);
    walk.builder.build()
}

/// The scopes of Rust files, over the names of the Rust prelude.
#[derive(Clone)]
pub struct RustScopes {
    builtins: Arc<dyn BuiltinNames>,
}

impl RustScopes {
    /// The analysis over `builtins`.
    #[must_use]
    pub fn new(builtins: Arc<dyn BuiltinNames>) -> Self {
        Self { builtins }
    }
}

impl ScopeAnalysis for RustScopes {
    fn analyze(&self, _unit: &SourceUnit, tree: &SyntaxNode) -> Arc<UnitScopes> {
        Arc::new(scopes_of(tree))
    }

    fn builtins(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        self.builtins.of(environments)
    }
}
