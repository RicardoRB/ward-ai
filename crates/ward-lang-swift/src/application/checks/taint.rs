//! The taint specification files that the Swift rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/swift/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-swift/src/main/resources/taint/swift/sources.toml")),
        "taint/swift/ward-command-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-swift/src/main/resources/taint/swift/ward-command-injection.toml")),
        "taint/swift/ward-path-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-swift/src/main/resources/taint/swift/ward-path-injection.toml")),
        "taint/swift/ward-sql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-swift/src/main/resources/taint/swift/ward-sql-injection.toml")),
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
