//! Kotlin frontend: a port of the `KotlinLexer.g4` lexer and a recursive-descent port of
//! `KotlinParser.g4` rebuild the tree that Ward 0.12.x made with ANTLR, so every rule sees the same
//! nodes, tokens (newlines included), comments and spans.
//!
//! tree-sitter-kotlin is not used: its 1.1.0 grammar, the one that loads with tree-sitter 0.27,
//! reports errors on 12 of the 19 Kotlin syntax fixtures (context parameters, multi-dollar strings,
//! `when` guards, explicit backing fields), and its tree has neither the newline tokens nor the
//! right-nested member accesses of the ANTLR tree.

mod atoms;
mod control;
mod declarations;
mod expressions;
pub(crate) mod format_parse;
mod frontend;
mod lexer;
mod literals;
mod members;
mod modifiers;
mod parser;
mod token;
mod types;

pub use frontend::KotlinFrontend;
