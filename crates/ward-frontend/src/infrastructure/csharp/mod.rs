//! C# frontend: the directives are evaluated as the C# lexer does, tree-sitter-c-sharp parses the
//! rest, and a shape pass rebuilds the tree that Ward 0.12.x made from `CSharpParser.g4`, so every
//! rule sees the same nodes, tokens, comments and spans.

mod builder;
mod casts;
mod expressions;
mod frontend;
mod lexer;
mod members;
mod names;
mod newer;
mod recovery;
mod node;
mod patterns;
mod preprocess;
mod primary;
mod query;
mod rotate;
mod splice;
mod statements;
mod strings;
mod types;
mod units;

pub use frontend::CSharpFrontend;
pub use preprocess::{Directive, DirectiveKind, directives, evaluate};
pub(crate) use recovery::repair_examples;
