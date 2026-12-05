//! Formatting without a language: the document a formatter builds, the printer that lays it out,
//! the safety checks around a formatter, and the formatters by language.

mod document;
mod printer;
mod registry;
mod safety;

pub use document::Document;
pub use printer::{DocPrinter, EndOfLine, IndentStyle, PrintStyle};
pub use registry::{FormatterEntry, FormatterRegistry};
pub use safety::FormatSafety;
