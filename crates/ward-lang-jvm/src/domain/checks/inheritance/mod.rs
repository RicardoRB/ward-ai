//! Checks of what a type inherits, overrides and overloads.
pub mod clone_return;
pub mod constructor_calls;
pub mod constructor_super;
pub(crate) mod fresh_results;
pub mod functional_interface;
pub mod inherited;
pub mod inherited_signature;
pub mod method_override;
pub mod overload_clash;
pub mod override_checks;
pub(crate) mod override_signature;
pub mod return_contracts;
pub mod super_calls;
pub mod symbol_members;
pub mod useless_override;
