//! A JSON Schema validator over the nodes of a document that reports the errors the way ajv 8
//! does, the schemas of OpenAPI that ship with Ward, and the messages Spectral makes of the errors.

/// Runs keyword checks in order and stops at the first failure unless every error is wanted. It
/// returns from the enclosing function when a step fails and stopping is allowed.
macro_rules! chain {
    ($validator:expr, $($step:expr),+ $(,)?) => {{
        let mut valid = true;
        $(
            valid &= $step;
            if !valid && !$validator.all_errors {
                return false;
            }
        )+
            valid
    }};
}

mod array_keywords;
mod bundled;
mod combinators;
mod dependency_keywords;
mod document_messages;
mod error;
mod error_messages;
mod error_tree;
mod formats;
mod json_values;
mod keywords;
mod number_keywords;
mod object_keywords;
mod pointers;
mod property_keywords;
mod schema_messages;
mod types;
mod validator;
mod wording;

pub use bundled::{BundledResolver, BundledSchemas};
pub use document_messages::DocumentSchemaMessages;
pub use error::SchemaError;
pub use pointers::Pointers;
pub use schema_messages::{Message, SchemaMessages};
pub use validator::{
    Dialect, JsonSchemaValidator, NoReferences, RefResolver, Relax, UnresolvedReference,
};
