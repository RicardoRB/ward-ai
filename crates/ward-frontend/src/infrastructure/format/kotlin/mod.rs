//! The Kotlin formatter of Ward style: four-space indentation, eight-column continuation for
//! argument and parameter lists, braces on the same line, and whitespace only. It reads the tokens
//! and tree facts of the Kotlin frontend's parser, as the Java `KotlinFormatter` reads ANTLR's.

mod formatter;
mod layout;
mod syntax;
mod tokens;

pub use formatter::KotlinFormatter;
pub use syntax::KotlinFormatSyntax;
