//! The taint specification files that the C# rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/csharp/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/sources.toml")),
        "taint/csharp/ward-command-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-command-injection.toml")),
        "taint/csharp/ward-path-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-path-injection.toml")),
        "taint/csharp/ward-sql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-sql-injection.toml")),
        "taint/csharp/ward-server-side-request-forgery.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-server-side-request-forgery.toml")),
        "taint/csharp/ward-ldap-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-ldap-injection.toml")),
        "taint/csharp/ward-xpath-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-xpath-injection.toml")),
        "taint/csharp/ward-header-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-header-injection.toml")),
        "taint/csharp/ward-log-forging.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-log-forging.toml")),
        "taint/csharp/ward-untrusted-redirect.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-untrusted-redirect.toml")),
        "taint/csharp/ward-nosql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-nosql-injection.toml")),
        "taint/csharp/ward-regex-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-regex-injection.toml")),
        "taint/csharp/ward-code-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-code-injection.toml")),
        "taint/csharp/ward-template-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-template-injection.toml")),
        "taint/csharp/ward-environment-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-environment-injection.toml")),
        "taint/csharp/ward-expression-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-expression-injection.toml")),
        "taint/csharp/ward-unsafe-reflection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-unsafe-reflection.toml")),
        "taint/csharp/ward-session-attribute-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-session-attribute-injection.toml")),
        "taint/csharp/ward-unsafe-framework-trust.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-unsafe-framework-trust.toml")),
        "taint/csharp/ward-html-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-html-injection.toml")),
        "taint/csharp/ward-xml-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-xml-injection.toml")),
        "taint/csharp/ward-xaml-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-xaml-injection.toml")),
        "taint/csharp/ward-dataset-read-xml.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-dataset-read-xml.toml")),
        "taint/csharp/ward-information-disclosure.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-csharp/resources/taint/csharp/ward-information-disclosure.toml")),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The specification files of the C# rules, by path.
#[must_use]
pub fn csharp_spec_source() -> SpecSource {
    Arc::new(bundled)
}

/// The `taint` check over the specifications of the C# rules.
#[must_use]
pub fn csharp_taint_provider() -> TaintCheckProvider {
    TaintCheckProvider::new(csharp_spec_source())
}
