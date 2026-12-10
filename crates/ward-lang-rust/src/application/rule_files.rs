//! The bundled rust rule files, sorted by resource name.

/// The name and the text of each rule file.
pub const RUST_RULE_FILES: &[(&str, &str)] = &[
    ("rules/rust/clippy-standard.toml", include_str!("../../resources/rules/rust/clippy-standard.toml")),
    ("rules/rust/clippy-strict.toml", include_str!("../../resources/rules/rust/clippy-strict.toml")),
    ("rules/rust/rustc.toml", include_str!("../../resources/rules/rust/rustc.toml")),
    ("rules/rust/security.toml", include_str!("../../resources/rules/rust/security.toml")),
];
