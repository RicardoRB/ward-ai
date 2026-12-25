//! The Python formatter of Ward style. Indentation follows the lexer's blocks, long lines break
//! only inside brackets, and every token, comment and backslash continuation is kept as written.
//!
//! It reads the tokens of the tree that [`crate::infrastructure::python::PythonFrontend`] shapes,
//! whose positions count characters.

mod blank_lines;
mod chunk;
mod chunker;
mod entries;
mod formatter;
mod frame;
mod java_text;
mod line;
mod spacing;
mod syntax;
mod tokens;

pub use formatter::PythonFormatter;
pub use syntax::PythonFormatSyntax;
