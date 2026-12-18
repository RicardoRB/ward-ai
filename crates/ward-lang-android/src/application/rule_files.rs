//! The bundled android rule files, sorted by resource name.

/// The name and the text of each rule file.
pub const ANDROID_RULE_FILES: &[(&str, &str)] = &[
    ("rules/android/manifest.toml", include_str!("../../resources/rules/android/manifest.toml")),
    ("rules/android/resources.toml", include_str!("../../resources/rules/android/resources.toml")),
    ("rules/android/security.toml", include_str!("../../resources/rules/android/security.toml")),
];
