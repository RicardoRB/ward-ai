//! The node kinds and field names of the syntax tree that `parse` builds for YAML and JSON.

/// A mapping; its children are entries in file order.
pub const OBJECT: &str = "object";
/// One key and its value: the children are the key node and the value node.
pub const ENTRY: &str = "entry";
/// The key of an entry; always text, even when written as a number.
pub const KEY: &str = "key";
/// A sequence; its children are the items.
pub const ARRAY: &str = "array";
/// A text scalar.
pub const STRING: &str = "string";
/// A numeric scalar; the value is the text as written.
pub const NUMBER: &str = "number";
/// A boolean scalar.
pub const BOOLEAN: &str = "boolean";
/// A null scalar.
pub const NULL: &str = "null";
/// The root of a text that could not be read.
pub const DOCUMENT: &str = "document";
/// The field with the text of a scalar or key.
pub const VALUE: &str = "value";
/// The field of a key written without quotes that YAML reads as a number.
pub const NUMERIC: &str = "numeric";
/// The field of an expanded alias with the name of the anchor.
pub const ALIAS: &str = "alias";
/// The field of an expanded alias with the `line:column` of the anchored original.
pub const ORIGIN: &str = "origin";
