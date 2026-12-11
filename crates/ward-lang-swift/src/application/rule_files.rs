//! The bundled swift rule files, sorted by resource name.

/// The name and the text of each rule file.
pub const SWIFT_RULE_FILES: &[(&str, &str)] = &[
    ("rules/duplication-swift.toml", include_str!("../../resources/rules/duplication-swift.toml")),
    ("rules/swift-structural.toml", include_str!("../../resources/rules/swift-structural.toml")),
    ("rules/swift/batch-3.toml", include_str!("../../resources/rules/swift/batch-3.toml")),
    ("rules/swift/batch-4.toml", include_str!("../../resources/rules/swift/batch-4.toml")),
    ("rules/swift/checkstyle-more.toml", include_str!("../../resources/rules/swift/checkstyle-more.toml")),
    ("rules/swift/dead-code.toml", include_str!("../../resources/rules/swift/dead-code.toml")),
    ("rules/swift/declaration-order.toml", include_str!("../../resources/rules/swift/declaration-order.toml")),
    ("rules/swift/doc-style.toml", include_str!("../../resources/rules/swift/doc-style.toml")),
    ("rules/swift/idiomatic-2.toml", include_str!("../../resources/rules/swift/idiomatic-2.toml")),
    ("rules/swift/idiomatic.toml", include_str!("../../resources/rules/swift/idiomatic.toml")),
    ("rules/swift/lint.toml", include_str!("../../resources/rules/swift/lint.toml")),
    ("rules/swift/linter-style.toml", include_str!("../../resources/rules/swift/linter-style.toml")),
    ("rules/swift/modifier-order.toml", include_str!("../../resources/rules/swift/modifier-order.toml")),
    ("rules/swift/naming.toml", include_str!("../../resources/rules/swift/naming.toml")),
    ("rules/swift/part-3.toml", include_str!("../../resources/rules/swift/part-3.toml")),
    ("rules/swift/performance.toml", include_str!("../../resources/rules/swift/performance.toml")),
    ("rules/swift/scope-style.toml", include_str!("../../resources/rules/swift/scope-style.toml")),
    ("rules/swift/security-more.toml", include_str!("../../resources/rules/swift/security-more.toml")),
    ("rules/swift/security-taint.toml", include_str!("../../resources/rules/swift/security-taint.toml")),
    ("rules/swift/security.toml", include_str!("../../resources/rules/swift/security.toml")),
    ("rules/swift/style.toml", include_str!("../../resources/rules/swift/style.toml")),
    ("rules/swift/swiftlint-more.toml", include_str!("../../resources/rules/swift/swiftlint-more.toml")),
    ("rules/swift/tree-shapes-more.toml", include_str!("../../resources/rules/swift/tree-shapes-more.toml")),
    ("rules/swift/tree-shapes.toml", include_str!("../../resources/rules/swift/tree-shapes.toml")),
];
