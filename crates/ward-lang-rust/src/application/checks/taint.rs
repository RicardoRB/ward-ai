//! The taint specification files that the Rust rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

/// The text of the bundled Rust taint specification at `path`, such as `taint/rust/sources.toml`.
#[must_use]
pub fn rust_taint_spec(path: &str) -> Option<String> {
    let text = match path {
        "taint/rust/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/sources.toml")),
        "taint/rust/ward-process-input.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-process-input.toml")),
        "taint/rust/ward-process-input-assumed.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-process-input-assumed.toml")),
        "taint/rust/ward-command-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-command-injection.toml")),
        "taint/rust/ward-redirect.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-redirect.toml")),
        "taint/rust/ward-regex-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-regex-injection.toml")),
        "taint/rust/ward-ssrf.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-ssrf.toml")),
        "taint/rust/ward-path-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-path-injection.toml")),
        "taint/rust/ward-sql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-sql-injection.toml")),
        "taint/rust/ward-ldap-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-ldap-injection.toml")),
        "taint/rust/ward-xpath-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-xpath-injection.toml")),
        "taint/rust/ward-environment-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-environment-injection.toml")),
        "taint/rust/ward-code-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-code-injection.toml")),
        "taint/rust/ward-expression-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-expression-injection.toml")),
        "taint/rust/ward-html-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-html-injection.toml")),
        "taint/rust/ward-log-forging.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-log-forging.toml")),
        "taint/rust/ward-nosql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-nosql-injection.toml")),
        "taint/rust/ward-xml-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-xml-injection.toml")),
        "taint/rust/ward-template-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-template-injection.toml")),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The specification files of the Rust rules, by path.
#[must_use]
pub fn rust_spec_source() -> SpecSource {
    Arc::new(rust_taint_spec)
}

/// The `taint` check over the specifications of the Rust rules.
#[must_use]
pub fn rust_taint_provider() -> TaintCheckProvider {
    TaintCheckProvider::new(rust_spec_source())
}
