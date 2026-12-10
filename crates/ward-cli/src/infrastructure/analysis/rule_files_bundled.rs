//! The rule files of every bundled module, embedded in the binary: the resource name and the text.
//! Each language crate owns its list, sorted by resource name; `every_list_holds_the_rule_files_of_its_folder`
//! checks that a list names exactly the rule files under its crate's `resources/rules`.

pub use ward_lang_android::application::ANDROID_RULE_FILES;
pub use ward_lang_csharp::application::CSHARP_RULE_FILES;
pub use ward_lang_jvm::application::JVM_RULE_FILES;
pub use ward_lang_node::application::NODE_RULE_FILES;
pub use ward_lang_openapi::application::OPENAPI_RULE_FILES;
pub use ward_lang_python::application::PYTHON_RULE_FILES;
pub use ward_lang_rust::application::RUST_RULE_FILES;
pub use ward_lang_swift::application::SWIFT_RULE_FILES;

/// The secret rules, which `ward-cli` packages itself.
pub const SECRET_RULE_FILES: &[(&str, &str)] = &[("rules/secrets/secrets.toml", include_str!("../../../../../crates/ward-cli/resources/rules/secrets/secrets.toml"))];
