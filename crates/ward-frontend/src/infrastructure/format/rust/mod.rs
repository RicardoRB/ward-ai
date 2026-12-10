//! The Rust formatter: rustfmt's defaults for whitespace only. Four-space indents, braces on the
//! line of their item, spaces by token pair, a continued statement indented one level and blank
//! lines collapsed. It adds no trailing comma, breaks no long line and reorders no import;
//! `FormatSafety` checks the result before anything is written.
//!
//! It reads the tokens and comments of [`crate::infrastructure::rust::RustFrontend`]'s lexer and
//! the rule kinds of the tree it shapes from `RustParser.g4`.

mod boundaries;
mod builder;
mod formatter;
mod kinds;
mod parse;
mod roles;
mod spacing;
mod syntax;

pub use formatter::RustFormatter;
pub use syntax::RustFormatSyntax;
