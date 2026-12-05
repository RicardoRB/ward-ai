//! The document model: nodes with positions, the loader that follows `$ref`s, and the standard
//! places of an OpenAPI document.

mod doc_node;
mod open_api_document;
mod loader;
mod parts;
mod reference;

pub use doc_node::{DocNode, Entry, Kind, NodeData, parse_doc_node};
pub use open_api_document::{OpenApiDocument, REF, View};
pub use loader::{LoadError, LoadResult, from_trees, load};
pub use parts::{Operation, OpenApiParts, operation_headers, operation_parameters, operation_request_body, operation_responses};
