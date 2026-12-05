//! The Java formatter of Ward style. It changes only line breaks, indentation and spaces: every
//! token and comment is written as it was, and `FormatSafety` checks that before any write.
//!
//! It reads the tokens and comments of the tree that [`crate::infrastructure::java::JavaFrontend`]
//! shapes, and the rule kinds that tree keeps from `JavaParser.g4`.

mod atoms;
mod breaks;
mod builder;
mod facts;
mod formatter;
mod frame;
mod parse;
mod separator;
mod spacing;
mod syntax;
mod words;

pub use formatter::JavaFormatter;
pub use syntax::JavaFormatSyntax;
