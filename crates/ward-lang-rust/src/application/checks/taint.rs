//! The taint specification files that the Rust rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

/// The text of the bundled Rust taint specification at `path`, such as `taint/rust/sources.toml`.
#[must_use]
pub fn rust_taint_spec(path: &str) -> Option<String> {
    let text = match path {
        "taint/rust/sources.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/sources.toml")),
        "taint/rust/ward-process-input.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-process-input.toml")),
        "taint/rust/ward-request-headers.toml" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/ward-lang-rust/resources/taint/rust/ward-request-headers.toml")),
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

#[cfg(test)]
mod tests {
    use super::rust_taint_spec;
    use crate::application::rule_files::RUST_RULE_FILES;

    /// Every `specs = [...]` path of every `check = "taint"` body of the bundled Rust rule files.
    fn named_specs() -> Vec<String> {
        let mut paths = Vec::new();
        for (name, text) in RUST_RULE_FILES {
            let file: toml::Table = text.parse().unwrap_or_else(|error| panic!("{name}: {error}"));
            let rules = file.get("rules").and_then(toml::Value::as_array).cloned().unwrap_or_default();
            for rule in rules {
                let Some(body) = rule.get("body").and_then(toml::Value::as_str) else { continue };
                let body: toml::Table = body.parse().unwrap_or_else(|error| panic!("{name}: {error}"));
                if body.get("check").and_then(toml::Value::as_str) != Some("taint") {
                    continue;
                }
                let specs = body.get("specs").and_then(toml::Value::as_array).expect("a taint body names its specs");
                paths.extend(specs.iter().filter_map(toml::Value::as_str).map(str::to_owned));
            }
        }
        paths.sort();
        paths.dedup();
        paths
    }

    #[test]
    fn every_specification_a_taint_rule_names_is_bundled_and_valid_toml() {
        let paths = named_specs();
        assert!(paths.len() > 10, "{paths:?}");
        for path in &paths {
            let text = rust_taint_spec(path).unwrap_or_else(|| panic!("{path} is not bundled"));
            assert!(text.parse::<toml::Table>().is_ok(), "{path} is not valid TOML");
        }
    }

    #[test]
    fn a_path_that_is_not_bundled_has_no_specification() {
        assert_eq!(rust_taint_spec("taint/rust/missing.toml"), None);
    }
}
