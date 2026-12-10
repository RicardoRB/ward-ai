//! The built-in gate types, one row per type in configuration order (`QualityGateDefinitions`).

/// `(id, display name)`: the id is the `uses` value, the display name the tool name in reports.
const ALL: &[(&str, &str)] = &[
    ("tests", "tests"),
    ("compile", "compile"),
    ("coverage", "coverage"),
    ("mutation", "mutation"),
    ("secrets", "secrets"),
    ("vulnerabilities", "vulnerabilities"),
    ("dependency-trust", "dependency-trust"),
    ("build-policy", "build-policy"),
    ("license", "license"),
    ("api-compat", "api-compat"),
    ("openapi-lint", "openapi-lint"),
    ("openapi-diff", "openapi-diff"),
    ("openapi-compat", "openapi-compat"),
    ("tsc", "TypeScript compiler"),
    ("vue-tsc", "vue-tsc"),
    ("svelte-check", "svelte-check"),
    ("astro-check", "astro check"),
    ("ngc", "Angular compiler"),
    ("ng-test", "ng test"),
    ("vitest", "Vitest"),
    ("jest", "Jest"),
    ("bun-test", "Bun test"),
    ("stryker", "Stryker"),
    ("mypy", "mypy"),
    ("pytest", "pytest"),
    ("mutmut", "mutmut"),
    ("django-check", "Django system checks"),
    ("cargo-clippy", "Clippy"),
    ("cargo-test", "Cargo tests"),
    ("cargo-mutants", "cargo-mutants"),
    ("swift-build", "Swift build"),
    ("swift-test", "Swift tests"),
    ("xcodebuild-test", "Xcode tests"),
    ("swift-coverage", "Swift coverage"),
    ("stryker-net", "Stryker.NET"),
    ("dotnet-build", ".NET build"),
    ("dotnet-test", ".NET tests"),
    ("android-lint", "Android Lint"),
    ("android-unit-test", "Android unit tests"),
    ("android-coverage", "Android coverage"),
    ("ward", "ward"),
    ("ward-format", "ward-format"),
];

/// The rows that follow the table above in the Java list.
const TAIL: &[(&str, &str)] = &[("crap", "crap"), ("command", "command")];

pub fn ids() -> Vec<&'static str> {
    ALL.iter().chain(TAIL.iter()).map(|(id, _)| *id).collect()
}

pub fn is_supported(id: &str) -> bool {
    ALL.iter().chain(TAIL.iter()).any(|(known, _)| *known == id)
}

/// The tool name a report shows for the gate `id`, or the id itself for a custom name.
pub fn display_name(id: &str) -> String {
    let lower = id.to_lowercase();
    ALL.iter()
        .chain(TAIL.iter())
        .find(|(known, _)| *known == lower)
        .map_or_else(|| id.to_owned(), |(_, display)| (*display).to_owned())
}

/// The gates whose findings name specific rules that learning can track.
const LEARNABLE: &[&str] = &["secrets", "tsc", "vue-tsc", "svelte-check", "astro-check", "ngc", "mypy", "ward"];

/// Whether learning can track the rules of the gate `id`; false for an unknown gate.
pub fn learnable(id: &str) -> bool {
    LEARNABLE.contains(&id)
}

/// When a gate runs: on every edit, before a push, only on staged diffs, or in CI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Fast,
    Local,
    Diff,
    Ci,
}

/// The phase of the gate `id`; `None` for an unknown gate.
pub fn phase(id: &str) -> Option<Phase> {
    if !is_supported(id) {
        return None;
    }
    Some(match id {
        "secrets" | "openapi-lint" | "ward-format" => Phase::Fast,
        "openapi-diff" => Phase::Diff,
        "mutation" | "vulnerabilities" | "api-compat" | "stryker" | "mutmut" | "cargo-mutants" | "stryker-net" => Phase::Ci,
        _ => Phase::Local,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_ids_show_their_tool_name_and_others_keep_their_name() {
        assert_eq!(display_name("cargo-clippy"), "Clippy");
        assert_eq!(display_name("TSC"), "TypeScript compiler");
        assert_eq!(display_name("my gate"), "my gate");
    }

    #[test]
    fn the_ids_are_listed_in_configuration_order_and_supported() {
        let ids = ids();
        assert_eq!(ids.len(), 44);
        assert_eq!((ids[0], ids[43]), ("tests", "command"));
        assert!(is_supported("ward-format") && is_supported("crap"));
        assert!(!is_supported("nope"));
    }

    #[test]
    fn learning_and_phases_follow_the_definitions() {
        assert!(learnable("ward") && learnable("mypy") && !learnable("pytest") && !learnable("nope"));
        assert_eq!(phase("secrets"), Some(Phase::Fast));
        assert_eq!(phase("openapi-diff"), Some(Phase::Diff));
        assert_eq!(phase("stryker"), Some(Phase::Ci));
        assert_eq!(phase("crap"), Some(Phase::Local));
        assert_eq!(phase("nope"), None);
    }
}
