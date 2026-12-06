//! The node kinds and field names of the syntax tree that [`super::xml::parse`] builds. The root
//! is the element of the document, or a document with no children when the text could not be read.
//! An element's children are its attributes first, then its child elements and text nodes in
//! source order.

/// An XML element; the `name` field is its name as written, such as `service`.
pub const ELEMENT: &str = "element";
/// An attribute; its span covers `name="value"`.
pub const ATTRIBUTE: &str = "attribute";
/// Text or CDATA between elements; blank text is not kept.
pub const TEXT: &str = "text";
/// The root of a text that could not be read.
pub const DOCUMENT: &str = "document";
/// The field with the name of an element or attribute, as written.
pub const NAME: &str = "name";
/// The field of an attribute with the name after its prefix, such as `exported`.
pub const LOCAL: &str = "local";
/// The field of an attribute with its prefix, such as `android`; empty without one.
pub const PREFIX: &str = "prefix";
/// The field with the decoded value of an attribute or text.
pub const VALUE: &str = "value";
