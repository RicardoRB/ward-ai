//! The taint specification files that the Java rules name, bundled into the binary.

use std::sync::Arc;
use ward_analysis_engine::application::rule::{SpecSource, TaintCheckProvider};

fn bundled(path: &str) -> Option<String> {
    let text = match path {
        "taint/java/command.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/command.toml"
        )),
        "taint/java/path.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/path.toml"
        )),
        "taint/java/sources.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/sources.toml"
        )),
        "taint/java/sql.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/sql.toml"
        )),
        "taint/java/ward-cross-site-scripting.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-cross-site-scripting.toml"
        )),
        "taint/java/ward-environment-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-environment-injection.toml"
        )),
        "taint/java/ward-expression-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-expression-injection.toml"
        )),
        "taint/java/ward-hard-coded-crypto-key.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-hard-coded-crypto-key.toml"
        )),
        "taint/java/ward-hard-coded-password.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-hard-coded-password.toml"
        )),
        "taint/java/ward-header-splitting.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-header-splitting.toml"
        )),
        "taint/java/ward-jndi-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-jndi-injection.toml"
        )),
        "taint/java/ward-ldap-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-ldap-injection.toml"
        )),
        "taint/java/ward-log-forging.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-log-forging.toml"
        )),
        "taint/java/ward-nosql-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-nosql-injection.toml"
        )),
        "taint/java/ward-regex-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-regex-injection.toml"
        )),
        "taint/java/ward-script-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-script-injection.toml"
        )),
        "taint/java/ward-server-side-request-forgery.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-server-side-request-forgery.toml"
        )),
        "taint/java/ward-session-attribute-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-session-attribute-injection.toml"
        )),
        "taint/java/ward-template-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-template-injection.toml"
        )),
        "taint/java/ward-unsafe-reflection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-unsafe-reflection.toml"
        )),
        "taint/java/ward-untrusted-deserialization.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-untrusted-deserialization.toml"
        )),
        "taint/java/ward-untrusted-redirect.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-untrusted-redirect.toml"
        )),
        "taint/java/ward-xpath-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-xpath-injection.toml"
        )),
        "taint/java/ward-xml-injection.toml" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ward-lang-jvm/resources/taint/java/ward-xml-injection.toml"
        )),
        _ => return None,
    };
    Some(text.to_owned())
}

/// The specification files of the Java rules, by path.
#[must_use]
pub fn java_spec_source() -> SpecSource {
    Arc::new(bundled)
}

/// The `taint` check over the specifications of the Java rules.
#[must_use]
pub fn java_taint_provider() -> TaintCheckProvider {
    TaintCheckProvider::new(java_spec_source())
}
