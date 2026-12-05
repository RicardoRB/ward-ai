//! The taint specification files that the C# rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/csharp/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-csharp/src/main/resources/taint/csharp/sources.toml")),
        "taint/csharp/ward-command-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-csharp/src/main/resources/taint/csharp/ward-command-injection.toml")),
        "taint/csharp/ward-path-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-csharp/src/main/resources/taint/csharp/ward-path-injection.toml")),
        "taint/csharp/ward-sql-injection.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ward-lang-csharp/src/main/resources/taint/csharp/ward-sql-injection.toml")),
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
