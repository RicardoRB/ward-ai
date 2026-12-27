//! TypeScript and JavaScript frontends: tree-sitter-typescript and tree-sitter-javascript parse,
//! a shape pass rebuilds the tree that Ward 0.12.x made from `TypeScriptParser.g4` and
//! `JavaScriptParser.g4`, so every rule sees the same nodes, tokens, comments and spans.

mod builder;
mod calls;
mod classes;
mod expressions;
mod flow;
mod frontend;
mod functions;
mod jsx;
mod modules;
mod node;
mod repairs;
mod statements;
mod tagged_template;
mod templates;
mod types;

pub(crate) use repairs::repair_examples;
pub use frontend::{JavaScriptFrontend, TypeScriptFrontend};
