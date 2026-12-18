//! The taint specification files that only the Kotlin rules name, bundled into the binary; the
//! Kotlin rules read the Java ones too, through `taint::java_spec_source`.

use std::sync::Arc;
use ward_analysis_engine::application::rule::SpecSource;

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/kotlin/sanitizers.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/kotlin/sanitizers.toml"
        )),
        "taint/kotlin/sources.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/kotlin/sources.toml"
        )),
        "taint/kotlin/ward-ktor-client.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/kotlin/ward-ktor-client.toml"
        )),
        "taint/kotlin/ward-nosql-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/kotlin/ward-nosql-injection.toml"
        )),
        "taint/kotlin/ward-template-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/kotlin/ward-template-injection.toml"
        )),
        "taint/kotlin/ward-xml-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/kotlin/ward-xml-injection.toml"
        )),
        "taint/kotlin/ward-ktor-redirect.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/kotlin/ward-ktor-redirect.toml"
        )),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The specification files only the Kotlin rules name, by path.
#[must_use]
pub fn kotlin_spec_source() -> SpecSource {
    Arc::new(bundled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_the_kotlin_files_only() {
        let source = kotlin_spec_source();
        assert!(source("taint/kotlin/sources.toml").is_some());
        assert!(source("taint/java/sql.toml").is_none());
    }
}
