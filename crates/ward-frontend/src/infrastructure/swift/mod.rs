//! The Swift frontend: the lexer of `SwiftLexer.g4` and the parser of `SwiftParser.g4`.
mod frontend;
mod grammar;
pub(crate) mod lexer;
mod lookahead;
mod parser;

pub(crate) use frontend::format_view;
pub use frontend::SwiftFrontend;
