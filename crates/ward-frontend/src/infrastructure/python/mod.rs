//! Python frontend: tree-sitter-python parses, a shape pass rebuilds the tree that Ward 0.12.x
//! made from `Python3Parser.g4`, so every rule sees the same nodes, tokens and spans.

mod builder;
mod defaults;
mod expressions;
mod frontend;
mod layout;
mod patterns;
mod statements;
mod tree;

pub use frontend::PythonFrontend;
