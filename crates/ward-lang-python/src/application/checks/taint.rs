//! The taint specification files that the Python rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/python/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/sources.toml")),
        "taint/python/ward-argument-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-argument-injection.toml")),
        "taint/python/ward-code-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-code-injection.toml")),
        "taint/python/ward-command-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-command-injection.toml")),
        "taint/python/ward-environment-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-environment-injection.toml")),
        "taint/python/ward-header-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-header-injection.toml")),
        "taint/python/ward-ldap-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-ldap-injection.toml")),
        "taint/python/ward-log-forging.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-log-forging.toml")),
        "taint/python/ward-nosql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-nosql-injection.toml")),
        "taint/python/ward-nosql-sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-nosql-sources.toml")),
        "taint/python/ward-regex-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-regex-injection.toml")),
        "taint/python/ward-unsafe-reflection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-unsafe-reflection.toml")),
        "taint/python/ward-expression-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-expression-injection.toml")),
        "taint/python/ward-html-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-html-injection.toml")),
        "taint/python/ward-session-attribute-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-session-attribute-injection.toml")),
        "taint/python/ward-xml-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-xml-injection.toml")),
        "taint/python/ward-xpath-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-xpath-injection.toml")),
        "taint/python/ward-parameters.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-parameters.toml")),
        "taint/python/ward-path-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-path-injection.toml")),
        "taint/python/ward-sql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-sql-injection.toml")),
        "taint/python/ward-template-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-template-injection.toml")),
        "taint/python/ward-untrusted-deserialization.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-untrusted-deserialization.toml")),
        "taint/python/ward-untrusted-redirect.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-untrusted-redirect.toml")),
        "taint/python/ward-untrusted-request-url.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-python/resources/taint/python/ward-untrusted-request-url.toml")),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The specification files of the Python rules, by path.
#[must_use]
pub fn python_spec_source() -> SpecSource {
    Arc::new(bundled)
}

/// The `taint` check over the specifications of the Python rules.
#[must_use]
pub fn python_taint_provider() -> TaintCheckProvider {
    TaintCheckProvider::new(python_spec_source())
}
