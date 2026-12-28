//! The control-flow lowering of TypeScript and JavaScript bodies: statements, variable accesses,
//! flow sites and the guards that prove a value safe.

mod accesses;
mod branches;
mod content_types;
mod control;
mod control_flow;
mod declarations;
mod escaping;
mod facts;
mod guards;
mod imports;
mod listings;
mod lowering;
mod markup;
mod marks;
mod names;
mod never;
mod null_checks;
mod params;
mod program;
pub mod project;
mod references;
mod rewritten;
mod shapes;
mod sites;
mod syntax;
mod tokens;
mod types;
mod value_flow;
mod values;

pub use control_flow::NodeControlFlow;
pub(crate) use values::{NodeSafeValues, SafeMode, loopback_names, sink_value};

/// The children of a node written `left operator right`: an assignment, a member access, a logical or
/// arithmetic expression, a conversion.
pub(super) const BINARY_PARTS: usize = 3;

/// The children of a parenthesized expression: `(`, the expression and `)`.
pub(super) const PARENTHESIZED_PARTS: usize = 3;

/// The children of `new Type arguments`.
pub(super) const NEW_PARTS: usize = 3;

/// The children of an index access: the target, `[`, the index and `]`.
pub(super) const INDEXED_PARTS: usize = 4;

/// The children of a conditional expression: the test, `?`, the first value, `:` and the second value.
pub(super) const CONDITIONAL_PARTS: usize = 5;
