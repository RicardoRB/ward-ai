//! Duplicate code: the tokens of a file, the sequences that repeat across files, and how much of
//! the code the copies cover.

mod detector;
mod options;
mod share;
mod tokens;

pub use detector::{Clone, Copy, detect, detect_files};
pub use options::DuplicateCodeOptions;
pub use share::DuplicatedShare;
pub use tokens::{FileTokens, Interner, Token, compact, tokens_of};
