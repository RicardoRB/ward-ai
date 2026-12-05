//! The Swift formatter of Ward style: braces on the line of their statement, one switch case per
//! line at the switch's indent, long bracket lists broken one item per line, and operators, commas
//! and keywords spaced by token pair. Only whitespace changes; `FormatSafety` checks the result
//! before anything is written.
//!
//! The layout reads only the tokens of [`crate::infrastructure::swift::lexer`].

mod builder;
mod formatter;
mod gaps;
mod source;
mod syntax;
mod tokens;

pub use formatter::SwiftFormatter;
pub use syntax::SwiftFormatSyntax;
