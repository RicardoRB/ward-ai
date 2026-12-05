//! The declarative checks that only Swift rules use. Each reads the `SwiftParser.g4` tree.
pub mod access;
pub mod accessors;
pub mod asynchrony;
pub mod comments;
pub mod conditions;
pub mod declarations;
pub mod expressions;
pub mod layout;
pub mod members;
pub mod scoped;
pub mod support;
pub mod trees;
pub mod types;
