//! The bundled csharp rule files, sorted by resource name.

/// The name and the text of each rule file.
pub const CSHARP_RULE_FILES: &[(&str, &str)] = &[
    ("rules/csharp/security-syntax.toml", include_str!("../../resources/rules/csharp/security-syntax.toml")),
    ("rules/csharp/security-taint.toml", include_str!("../../resources/rules/csharp/security-taint.toml")),
    ("rules/csharp/security.toml", include_str!("../../resources/rules/csharp/security.toml")),
    ("rules/csharp/sizes.toml", include_str!("../../resources/rules/csharp/sizes.toml")),
    ("rules/csharp/smells.toml", include_str!("../../resources/rules/csharp/smells.toml")),
    ("rules/dotnet-analyzers-types-library.toml", include_str!("../../resources/rules/dotnet-analyzers-types-library.toml")),
    ("rules/dotnet-analyzers-types-more.toml", include_str!("../../resources/rules/dotnet-analyzers-types-more.toml")),
    ("rules/dotnet-analyzers-types.toml", include_str!("../../resources/rules/dotnet-analyzers-types.toml")),
    ("rules/dotnet-analyzers.toml", include_str!("../../resources/rules/dotnet-analyzers.toml")),
    ("rules/dotnet-code-style.toml", include_str!("../../resources/rules/dotnet-code-style.toml")),
    ("rules/dotnet-style.toml", include_str!("../../resources/rules/dotnet-style.toml")),
    ("rules/duplication-csharp.toml", include_str!("../../resources/rules/duplication-csharp.toml")),
    ("rules/security-types.toml", include_str!("../../resources/rules/security-types.toml")),
    ("rules/stylecop-documentation.toml", include_str!("../../resources/rules/stylecop-documentation.toml")),
    ("rules/stylecop-maintainability.toml", include_str!("../../resources/rules/stylecop-maintainability.toml")),
    ("rules/stylecop-naming.toml", include_str!("../../resources/rules/stylecop-naming.toml")),
    ("rules/stylecop-ordering.toml", include_str!("../../resources/rules/stylecop-ordering.toml")),
    ("rules/stylecop-readability.toml", include_str!("../../resources/rules/stylecop-readability.toml")),
];
