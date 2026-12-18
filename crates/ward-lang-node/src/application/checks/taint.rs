//! The taint specification files that the TypeScript and JavaScript rules name, bundled into the
//! binary. Every file is written by Ward; none comes from a Semgrep rule.

use std::sync::Arc;
use ward_analysis_engine::application::rule::SpecSource;

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/node/command.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/command.toml")),
        "taint/node/path.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/path.toml")),
        "taint/node/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/sources.toml")),
        "taint/node/ward-argument-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-argument-injection.toml")),
        "taint/node/ward-xpath-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-xpath-injection.toml")),
        "taint/node/ward-ldap-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-ldap-injection.toml")),
        "taint/node/ward-expression-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-expression-injection.toml")),
        "taint/node/ward-unsafe-reflection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-unsafe-reflection.toml")),
        "taint/node/ward-header-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-header-injection.toml")),
        "taint/node/ward-log-forging.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-log-forging.toml")),
        "taint/node/ward-nosql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-nosql-injection.toml")),
        "taint/node/ward-regex-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-regex-injection.toml")),
        "taint/node/ward-script-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-script-injection.toml")),
        "taint/node/ward-server-side-request-forgery.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-server-side-request-forgery.toml")),
        "taint/node/ward-sql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-sql-injection.toml")),
        "taint/node/ward-template-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-template-injection.toml")),
        "taint/node/ward-untrusted-deserialization.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-untrusted-deserialization.toml")),
        "taint/node/ward-untrusted-redirect.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-untrusted-redirect.toml")),
        "taint/node/ward-markup-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-markup-injection.toml")),
        "taint/node/ward-log-sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-log-sources.toml")),
        "taint/node/ward-environment-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-environment-injection.toml")),
        "taint/node/ward-session-attribute-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-session-attribute-injection.toml")),
        "taint/node/ward-xml-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-xml-injection.toml")),
        "taint/node/ward-parameters.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-parameters.toml")),
        "taint/node/ward-sql-text.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-node/resources/taint/node/ward-sql-text.toml")),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The specification files of the TypeScript and JavaScript rules, by path.
#[must_use]
pub fn node_spec_source() -> SpecSource {
    Arc::new(bundled)
}
