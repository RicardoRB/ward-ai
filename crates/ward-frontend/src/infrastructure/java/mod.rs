//! Java frontend: tree-sitter-java parses, a shape pass rebuilds the tree that Ward 0.12.x made
//! from `JavaParser.g4`, so every rule sees the same nodes, tokens, comments and spans.

mod annotations;
mod builder;
mod creators;
mod declarations;
mod expressions;
mod frontend;
mod members;
mod record_patterns;
mod record_types;
mod recovery;
pub(crate) mod node;
mod statements;
mod switch;
mod types;
mod varargs;
mod units;
mod variables;

pub use frontend::JavaFrontend;
pub(crate) use recovery::repair_examples;
