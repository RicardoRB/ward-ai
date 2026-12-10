//! Scopes, the bindings they hold and the references that resolve to them.

mod builder;
mod dump;
mod model;
mod resolver;
mod unit;

pub use builder::ScopeBuilder;
pub use dump::dump;
pub use model::{
    Binding, BindingFlag, BindingKind, ClassScopes, ImportOrigin, NameReference, ReferenceAccess,
    Scope, ScopeKind,
};
pub use unit::{BUILTIN_ID, MODULE_ID, UnitScopes};
