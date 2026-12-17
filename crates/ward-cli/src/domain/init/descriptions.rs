//! What each gate does, in the words the setup wizard lists it with.

use crate::domain::project::Toolchain;

const TESTS_WITH_COVERAGE: &str = "Runs the project's tests with coverage.";

/// The wizard's description of gate `id` for a project of `toolchain`.
pub fn description(toolchain: Toolchain, id: &str) -> String {
    if id == "coverage" {
        return coverage(toolchain).to_owned();
    }
    if id == "ng-test" {
        return format!("{TESTS_WITH_COVERAGE} (the project's angular.json sets any coverage threshold.)");
    }
    shared(id).to_owned()
}

fn coverage(toolchain: Toolchain) -> &'static str {
    match toolchain {
        Toolchain::Jvm => "Enforces minimum test coverage.",
        Toolchain::Node => "Fails below the line and branch coverage minimums in ward.toml.",
        Toolchain::Dotnet => "Fails below the coverage minimums in ward.toml.",
        Toolchain::Rust => "Runs the tests under cargo-llvm-cov and checks the lcov report against the minimum.",
        _ => "Writes the lcov report that Ward checks against the minimums in ward.toml.",
    }
}

/// The description of every gate that reads the same for each toolchain.
const SHARED: &[(&str, &str)] = &[
    ("tests", "Runs the project's tests."),
    ("compile", "Checks that the project compiles."),
    ("mutation", "Measures test strength with mutation testing."),
    ("command", "Runs a custom command from ward.toml."),
    ("build-policy", "Checks pinned plugin versions, dynamic versions, the build tool version and duplicate dependency declarations in the build files, with Ward's native rules."),
    ("api-compat", "Compares the public API with the latest release tag, from sources."),
    ("android-lint", "Checks Android sources with Android Lint, debug variant."),
    ("android-unit-test", "Runs the debug unit tests."),
    ("android-coverage", "Fails below the line coverage minimum of the debug unit tests."),
    ("tsc", "Type-checks the project with the TypeScript compiler."),
    ("vue-tsc", "Type-checks Vue components and TypeScript with vue-tsc."),
    ("svelte-check", "Type-checks Svelte components and TypeScript with svelte-check."),
    ("astro-check", "Type-checks Astro components and TypeScript with astro check."),
    ("ngc", "Type-checks Angular components and their templates with ngc."),
    ("vitest", TESTS_WITH_COVERAGE),
    ("jest", TESTS_WITH_COVERAGE),
    ("bun-test", TESTS_WITH_COVERAGE),
    ("stryker", "Mutation-tests the project with Stryker (ci)."),
    ("mypy", "Type-checks the project with mypy, in strict mode when strict."),
    ("pytest", "Runs the tests under coverage, measuring branches when strict."),
    ("mutmut", "Runs mutation testing with mutmut; strict fails below a 60% mutation score."),
    ("django-check", "Runs Django's system checks, failing on warnings."),
    ("cargo-clippy", "Runs Clippy on every member crate and target; any warning fails."),
    ("cargo-test", "Runs the tests of every member crate."),
    ("cargo-mutants", "Runs mutation testing with cargo-mutants; strict fails below a 60% mutation score."),
    ("dotnet-build", "Builds the solution."),
    ("dotnet-test", "Runs the tests, writing a Cobertura coverage report."),
    ("stryker-net", "Mutation-tests the project with Stryker.NET; strict fails below a 60% mutation score."),
    ("swift-build", "Builds the package and its tests."),
    ("swift-test", "Runs the package's tests with code coverage."),
    ("swift-coverage", "Fails below the line coverage minimum of the test run."),
    ("xcodebuild-test", "Runs the Xcode scheme's tests with code coverage on the platform below."),
    ("secrets", "Detects committed secrets with Ward's native secret rules (no install needed)."),
    ("openapi-lint", "Lints the committed OpenAPI spec with Ward's own rules; nothing to install."),
    ("openapi-diff", "Reports breaking changes in uncommitted OpenAPI spec edits."),
    ("openapi-compat", "Reports breaking OpenAPI changes on the branch against origin/main."),
    ("crap", "Fails functions whose CRAP score (complexity and untested lines) is too high (opt-in)."),
    ("vulnerabilities", "Matches the resolved dependencies against OSV advisories (opt-in)."),
    ("license", "Checks the licenses of the resolved dependencies against a policy (native)."),
    ("dependency-trust", "Fails on npm and PyPI dependencies that do not exist or are too new (native)."),
];

fn shared(id: &str) -> &'static str {
    SHARED.iter().find(|(gate, _)| *gate == id).map_or("", |(_, text)| text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_reads_per_toolchain_and_every_other_gate_once() {
        assert_eq!(description(Toolchain::Jvm, "coverage"), "Enforces minimum test coverage.");
        assert_eq!(description(Toolchain::Python, "coverage"), "Writes the lcov report that Ward checks against the minimums in ward.toml.");
        assert_eq!(description(Toolchain::Node, "jest"), TESTS_WITH_COVERAGE);
        assert!(description(Toolchain::Node, "ng-test").ends_with("sets any coverage threshold.)"));
    }
}
