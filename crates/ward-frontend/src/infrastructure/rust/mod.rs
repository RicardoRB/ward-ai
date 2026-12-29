//! Rust frontend: tree-sitter-rust parses, a shape pass rebuilds the tree that Ward 0.12.x made
//! from `RustParser.g4`, so every rule sees the same nodes, tokens, comments and spans.

mod builder;
mod declarations;
mod expressions;
mod frontend;
mod items;
mod lexer;
mod macros;
mod paths;
mod patterns;
mod readable;
mod recovery;
mod statements;
mod types;

pub(crate) use frontend::format_parse;
pub(crate) use recovery::repair_examples;
pub use frontend::RustFrontend;
