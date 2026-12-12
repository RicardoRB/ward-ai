//! The bundled rust rule files, sorted by resource name.

/// The name and the text of each rule file.
pub const RUST_RULE_FILES: &[(&str, &str)] = &[
    ("rules/rust/clippy-call-shapes.toml", include_str!("../../resources/rules/rust/clippy-call-shapes.toml")),
    ("rules/rust/clippy-control-flow.toml", include_str!("../../resources/rules/rust/clippy-control-flow.toml")),
    ("rules/rust/clippy-correctness.toml", include_str!("../../resources/rules/rust/clippy-correctness.toml")),
    ("rules/rust/clippy-expression-shapes.toml", include_str!("../../resources/rules/rust/clippy-expression-shapes.toml")),
    ("rules/rust/clippy-item-shapes.toml", include_str!("../../resources/rules/rust/clippy-item-shapes.toml")),
    ("rules/rust/clippy-iterator-chains.toml", include_str!("../../resources/rules/rust/clippy-iterator-chains.toml")),
    ("rules/rust/clippy-shapes-strict.toml", include_str!("../../resources/rules/rust/clippy-shapes-strict.toml")),
    ("rules/rust/clippy-shapes.toml", include_str!("../../resources/rules/rust/clippy-shapes.toml")),
    ("rules/rust/clippy-standard.toml", include_str!("../../resources/rules/rust/clippy-standard.toml")),
    ("rules/rust/clippy-strict.toml", include_str!("../../resources/rules/rust/clippy-strict.toml")),
    ("rules/rust/clippy-type-shapes.toml", include_str!("../../resources/rules/rust/clippy-type-shapes.toml")),
    ("rules/rust/rust-bugs.toml", include_str!("../../resources/rules/rust/rust-bugs.toml")),
    ("rules/rust/rust-comment-shapes.toml", include_str!("../../resources/rules/rust/rust-comment-shapes.toml")),
    ("rules/rust/rust-idioms-strict.toml", include_str!("../../resources/rules/rust/rust-idioms-strict.toml")),
    ("rules/rust/rust-idioms.toml", include_str!("../../resources/rules/rust/rust-idioms.toml")),
    ("rules/rust/rust-item-shapes.toml", include_str!("../../resources/rules/rust/rust-item-shapes.toml")),
    ("rules/rust/rust-language-shapes.toml", include_str!("../../resources/rules/rust/rust-language-shapes.toml")),
    ("rules/rust/rust-scope-lints.toml", include_str!("../../resources/rules/rust/rust-scope-lints.toml")),
    ("rules/rust/rust-shapes-calls.toml", include_str!("../../resources/rules/rust/rust-shapes-calls.toml")),
    ("rules/rust/rust-shapes-methods.toml", include_str!("../../resources/rules/rust/rust-shapes-methods.toml")),
    ("rules/rust/rust-shapes-more.toml", include_str!("../../resources/rules/rust/rust-shapes-more.toml")),
    ("rules/rust/rustc.toml", include_str!("../../resources/rules/rust/rustc.toml")),
    ("rules/rust/security.toml", include_str!("../../resources/rules/rust/security.toml")),
];
