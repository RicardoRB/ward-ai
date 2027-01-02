//! The TypeScript and JavaScript formatters of Ward style: whitespace and line breaks only, never a
//! token. A statement keeps the line break the author wrote, a block or a semicolon starts a new
//! line, and a bracket list without a block breaks one item per line when it does not fit.
//!
//! They read the tokens and comments of the trees that
//! [`crate::infrastructure::typescript::TypeScriptFrontend`] and
//! [`crate::infrastructure::typescript::JavaScriptFrontend`] shape, with the token names of the
//! 0.12.x ANTLR lexers.

mod brackets;
mod collector;
mod doc_builder;
mod formatter;
mod parse;
mod spacing;
mod syntax;
mod text;
mod token;

pub use formatter::{JavaScriptFormatter, TypeScriptFormatter};
pub use syntax::{JavaScriptFormatSyntax, TypeScriptFormatSyntax};
