//! Domain layer: no I/O, depends on nothing above it.
pub mod api;
pub mod checks;
pub mod dependency;
pub mod flow;
pub mod kotlin_scopes;
pub mod scopes;
pub mod test_code;
pub(crate) mod radix;
pub(crate) mod tree_shapes;
pub mod types;
