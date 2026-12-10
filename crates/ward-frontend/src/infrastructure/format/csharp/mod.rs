//! The C# formatter of Ward style. It changes only line breaks, indentation and spaces: every
//! token and comment is written as it was, and `FormatSafety` checks that before any write.
//!
//! It reads the tokens and comments of the tree that
//! [`crate::infrastructure::csharp::CSharpFrontend`] shapes, and the rule kinds that tree keeps
//! from `CSharpParser.g4`.

mod directives;
mod formatter;
mod layout;
mod parse;
mod roles;
mod spacing;

pub use formatter::{CSharpFormatSyntax, CSharpFormatter};
