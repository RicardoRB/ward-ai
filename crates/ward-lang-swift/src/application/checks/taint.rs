//! The taint specification files that the Swift rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/swift/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/sources.toml")),
        "taint/swift/ward-command-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-command-injection.toml")),
        "taint/swift/ward-path-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-path-injection.toml")),
        "taint/swift/ward-sql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-sql-injection.toml")),
        "taint/swift/ward-environment-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-environment-injection.toml")),
        "taint/swift/ward-header-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-header-injection.toml")),
        "taint/swift/ward-log-forging.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-log-forging.toml")),
        "taint/swift/ward-regex-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-regex-injection.toml")),
        "taint/swift/ward-server-side-request-forgery.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-server-side-request-forgery.toml")),
        "taint/swift/ward-untrusted-redirect.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-untrusted-redirect.toml")),
        "taint/swift/ward-xpath-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-xpath-injection.toml")),
        "taint/swift/ward-html-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-html-injection.toml")),
        "taint/swift/ward-template-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-template-injection.toml")),
        "taint/swift/ward-xml-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-xml-injection.toml")),
        "taint/swift/ward-sql-text.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-swift/resources/taint/swift/ward-sql-text.toml")),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The specification files of the Swift rules, by path.
#[must_use]
pub fn swift_spec_source() -> SpecSource {
    Arc::new(bundled)
}

/// The `taint` check over the specifications of the Swift rules.
#[must_use]
pub fn swift_taint_provider() -> TaintCheckProvider {
    TaintCheckProvider::new(swift_spec_source())
}
