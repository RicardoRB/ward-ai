//! The tool type a check gets from its command when `uses` is absent (`CommandTypeInference`).

/// The type of a command Ward does not recognise.
pub const COMMAND: &str = "command";

/// One row: the type a command gets when its predicate accepts the tokens.
struct Rule {
    gate_type: &'static str,
    matches: fn(&[String]) -> bool,
}

const MAVEN_AND_GRADLE: [&str; 4] = ["mvn", "mvnw", "gradle", "gradlew"];
const TEST_FILTERS: [&str; 2] = ["-Dtest", "--tests"];

const RULES: &[Rule] = &[
    Rule { gate_type: "coverage", matches: coverage },
    Rule { gate_type: "mutation", matches: |t| any_run(t, &[&["pitest:mutationCoverage"], &["pitest"]]) },
    Rule { gate_type: "stryker", matches: |t| run(t, &["stryker", "run"]) },
    Rule { gate_type: "tests", matches: unfiltered_build_test },
    Rule { gate_type: "compile", matches: |t| build_wrapper(t, &["compile"]) },
    Rule { gate_type: "tsc", matches: |t| run(t, &["tsc"]) },
    Rule { gate_type: "vue-tsc", matches: |t| run(t, &["vue-tsc"]) },
    Rule { gate_type: "svelte-check", matches: |t| run(t, &["svelte-check"]) },
    Rule { gate_type: "astro-check", matches: |t| run(t, &["astro", "check"]) },
    Rule { gate_type: "ngc", matches: |t| run(t, &["ngc"]) },
    Rule { gate_type: "vitest", matches: |t| run(t, &["vitest"]) },
    Rule { gate_type: "jest", matches: |t| run(t, &["jest"]) },
    Rule { gate_type: "bun-test", matches: |t| run(t, &["bun", "test"]) },
    Rule { gate_type: "mypy", matches: |t| run(t, &["mypy"]) },
    Rule { gate_type: "pytest", matches: |t| run(t, &["pytest"]) },
    Rule { gate_type: "mutmut", matches: |t| run(t, &["mutmut", "run"]) },
    Rule { gate_type: "django-check", matches: |t| run(t, &["manage.py", "check"]) },
    Rule { gate_type: "cargo-test", matches: |t| run(t, &["cargo", "test"]) },
    Rule { gate_type: "cargo-mutants", matches: |t| run(t, &["cargo", "mutants"]) },
    Rule { gate_type: "swift-build", matches: |t| run(t, &["swift", "build"]) },
    Rule { gate_type: "swift-test", matches: |t| run(t, &["swift", "test"]) },
    Rule { gate_type: "xcodebuild-test", matches: |t| run(t, &["xcodebuild", "test"]) },
    Rule { gate_type: "stryker-net", matches: |t| run(t, &["dotnet", "stryker"]) },
    Rule { gate_type: "dotnet-build", matches: |t| run(t, &["dotnet", "build"]) },
    Rule { gate_type: "dotnet-test", matches: |t| run(t, &["dotnet", "test"]) },
    Rule { gate_type: "android-lint", matches: |t| run(t, &["lintDebug"]) },
    Rule { gate_type: "android-unit-test", matches: |t| run(t, &["testDebugUnitTest"]) },
];

/// The one type the command implies, or `command` when none or several match. The executable's
/// file name counts, so `/usr/local/bin/pytest` is a pytest check.
pub fn infer(command: &[String]) -> String {
    let mut tokens = command.to_vec();
    if let Some(first) = tokens.first_mut() {
        *first = file_name(first).to_owned();
    }
    let mut types: Vec<&str> = Vec::new();
    for rule in RULES.iter().filter(|rule| (rule.matches)(&tokens)) {
        if !types.contains(&rule.gate_type) {
            types.push(rule.gate_type);
        }
    }
    match types.as_slice() {
        [only] => (*only).to_owned(),
        _ => COMMAND.to_owned(),
    }
}

fn file_name(executable: &str) -> &str {
    executable.rsplit('/').next().unwrap_or(executable)
}

fn coverage(tokens: &[String]) -> bool {
    any_run(
        tokens,
        &[&["jacoco:report"], &["jacocoTestReport"], &["coverage", "lcov"], &["cargo", "llvm-cov"]],
    )
}

fn any_run(tokens: &[String], runs: &[&[&str]]) -> bool {
    runs.iter().any(|wanted| run(tokens, wanted))
}

/// Matches the patterns as one contiguous run of tokens; a leading `*` matches a suffix and a
/// trailing `*` a prefix.
fn run(tokens: &[String], patterns: &[&str]) -> bool {
    tokens.windows(patterns.len()).any(|window| {
        window.iter().zip(patterns).all(|(token, pattern)| token_matches(token, pattern))
    })
}

fn token_matches(token: &str, pattern: &str) -> bool {
    if let Some(suffix) = pattern.strip_prefix('*') {
        return token.ends_with(suffix);
    }
    match pattern.strip_suffix('*') {
        Some(prefix) => token.starts_with(prefix),
        None => token == pattern,
    }
}

fn build_wrapper(tokens: &[String], patterns: &[&str]) -> bool {
    tokens.first().is_some_and(|first| MAVEN_AND_GRADLE.contains(&file_name(first)))
        && run(tokens, patterns)
}

fn unfiltered_build_test(tokens: &[String]) -> bool {
    build_wrapper(tokens, &["test"])
        && !tokens.iter().any(|token| TEST_FILTERS.iter().any(|filter| token.starts_with(filter)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inferred(line: &str) -> String {
        infer(&line.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
    }

    #[test]
    fn known_commands_get_their_tool_type() {
        assert_eq!(inferred("pytest -q"), "pytest");
        assert_eq!(inferred("uv run mypy src"), "mypy");
        assert_eq!(inferred("cargo fmt --all"), "command");
        // A removed gate type: the command still runs, as a plain command.
        assert_eq!(inferred("cargo clippy --all"), "command");
        assert_eq!(inferred("cargo llvm-cov --branch"), "coverage");
        assert_eq!(inferred("./mvnw test"), "tests");
        assert_eq!(inferred("mvn compile"), "compile");
        assert_eq!(inferred("/usr/local/bin/pytest"), "pytest");
        assert_eq!(inferred("mvn pitest:mutationCoverage"), "mutation");
    }

    #[test]
    fn unknown_filtered_or_ambiguous_commands_are_plain_commands() {
        assert_eq!(inferred("echo hello"), "command");
        assert_eq!(inferred("mvn test -Dtest=A"), "command");
        assert_eq!(inferred("gradle test --tests A"), "command");
        assert_eq!(inferred("cargo test clippy"), "cargo-test");
        assert_eq!(inferred("pytest mypy"), "command");
        assert_eq!(inferred(""), "command");
    }

    #[test]
    fn wildcard_tokens_match_a_prefix_or_a_suffix() {
        assert!(token_matches("lintDebug", "lint*"));
        assert!(token_matches("a.json", "*.json"));
        assert!(!token_matches("a.txt", "*.json"));
    }
}

/// Every gate type is inferable from a command or written only with `uses`, and every inference
/// row names a gate type (`CommandTypeContractTest`).
#[cfg(test)]
mod contract_tests {
    use super::*;
    use crate::domain::gate_definitions;

    /// Types that init writes with `uses`, because no command shape identifies them.
    const USES_ONLY: [&str; 16] = ["ward", "secrets", "ward-format", "vulnerabilities", "dependency-trust", "crap", "build-policy", "ng-test", "api-compat", "license", "openapi-lint", "openapi-diff", "openapi-compat", "swift-coverage", "android-coverage", COMMAND];

    #[test]
    fn every_gate_type_is_inferable_or_uses_only() {
        for id in gate_definitions::ids() {
            let inferable = RULES.iter().any(|rule| rule.gate_type == id);
            assert!(inferable || USES_ONLY.contains(&id), "gate type {id} is neither inferable from a command nor listed as uses-only");
            assert!(!(inferable && USES_ONLY.contains(&id)), "gate type {id} is inferable and listed as uses-only");
        }
    }

    #[test]
    fn inference_rows_and_uses_only_types_name_only_gate_types() {
        for gate_type in RULES.iter().map(|rule| rule.gate_type).chain(USES_ONLY) {
            assert!(gate_definitions::is_supported(gate_type), "{gate_type} is not a gate type");
        }
    }
}
