//! The lint rules over a loaded OpenAPI document, by their Ward name (the kebab-case of the
//! Spectral rule id).
use crate::domain::document::OpenApiDocument;
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::Span;

mod description;
mod doc_equality;
mod document_schema;
mod enum_rules;
mod example_checks;
mod fields;
mod findings;
mod info;
mod javascript;
mod json_text;
mod markdown;
mod media_example;
mod nodes;
mod operation;
mod owasp_open_object;
mod owasp_parameter;
mod owasp_response;
mod owasp_schema;
mod owasp_scheme;
mod owasp_security;
mod owasp_server;
mod path;
mod path_params;
mod placement;
mod refs;
mod schema_example;
mod schema_problems;
mod security;
mod server;
mod server_variable;
mod tag;
mod unused_component;
mod url_syntax;

/// A violation of an OpenAPI rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OpenApiFinding {
    /// The project-relative path of the file the node is in, which may be a referenced file.
    pub file: String,
    /// Where the finding points: the value of the node it is about.
    pub span: Span,
    /// What is wrong.
    pub message: String,
}

/// One lint rule over a loaded OpenAPI document: the violations in it, each at the node it is
/// about.
pub type OpenApiRule = fn(&OpenApiDocument) -> Vec<OpenApiFinding>;

/// A rule under its Ward name.
pub type Row = (&'static str, OpenApiRule);

/// The rules of each module, which are the groups of checks: the name of the module and its table.
#[must_use]
pub fn groups() -> [(&'static str, &'static [Row]); 24] {
    [
        ("description", description::RULES),
        ("document_schema", document_schema::RULES),
        ("enum_rules", enum_rules::RULES),
        ("info", info::RULES),
        ("markdown", markdown::RULES),
        ("media_example", media_example::RULES),
        ("operation", operation::RULES),
        ("owasp_open_object", owasp_open_object::RULES),
        ("owasp_parameter", owasp_parameter::RULES),
        ("owasp_response", owasp_response::RULES),
        ("owasp_schema", owasp_schema::RULES),
        ("owasp_scheme", owasp_scheme::RULES),
        ("owasp_security", owasp_security::RULES),
        ("owasp_server", owasp_server::RULES),
        ("path", path::RULES),
        ("path_params", path_params::RULES),
        ("placement", placement::RULES),
        ("refs", refs::RULES),
        ("schema_example", schema_example::RULES),
        ("security", security::RULES),
        ("server", server::RULES),
        ("server_variable", server_variable::RULES),
        ("tag", tag::RULES),
        ("unused_component", unused_component::RULES),
    ]
}

/// Every implemented rule by name, in alphabetical order of the names.
#[must_use]
pub fn all() -> BTreeMap<&'static str, OpenApiRule> {
    groups().into_iter().flat_map(|(_, rules)| rules.iter().copied()).collect()
}
