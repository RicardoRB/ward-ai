//! What a Java cell expects from `ward init`: the gates it configures, the omissions it explains
//! and the gates the seeded violations must fail.

use std::collections::BTreeSet;

/// The gates every preset offers; a gate init leaves out must be explained with a JDK.
pub const STANDARD: [&str; 4] = ["compile", "tests", "coverage", "ward-format"];
/// The gates the strict preset adds.
pub const STRICT_EXTRAS: [&str; 2] = ["build-policy", "mutation"];
/// Gates the combined Java violations do not target: the compile error and the untested class have
/// their own runs, and the clean check proves that `mutation` measures.
pub const JAVA_NOT_SEEDED: [&str; 3] = ["compile", "coverage", "mutation"];

/// The names of the `[checks.<name>]` tables of a `ward.toml`, in file order.
pub fn configured_gates(ward_toml: &str) -> Vec<String> {
    let mut gates = Vec::new();
    for line in ward_toml.lines() {
        let Some(rest) = line.trim().strip_prefix("[checks.") else { continue };
        let name = rest.trim_end_matches(']');
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !gates.iter().any(|g| g == name) {
            gates.push(name.to_owned());
        }
    }
    gates
}

/// The JDK major that `ward doctor` says runs the build (`JDK 25 runs the build`).
pub fn doctor_jdk(output: &str) -> Option<String> {
    let rest = output.split("JDK ").skip(1).find(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        !digits.is_empty() && part[digits.len()..].starts_with(" runs the build")
    })?;
    Some(rest.chars().take_while(char::is_ascii_digit).collect())
}

/// Whether `line` says `<gate> omitted: ... needs JDK <n>+`.
fn explains(line: &str, gate: &str) -> bool {
    let Some((_, reason)) = line.split_once(&format!("{gate} omitted: ")) else { return false };
    reason.split("needs JDK ").skip(1).any(|after| {
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && after[digits..].starts_with('+')
    })
}

/// The preset gates that init left out of `ward.toml` without naming the JDK they need.
pub fn unexplained_omissions(preset: &str, configured: &[String], output: &str) -> Vec<String> {
    let mut expected: Vec<&str> = STANDARD.to_vec();
    if preset == "strict" {
        expected.extend(STRICT_EXTRAS);
    }
    expected
        .into_iter()
        .filter(|gate| !configured.iter().any(|c| c == gate))
        .filter(|gate| !output.lines().any(|line| explains(line, gate)))
        .map(str::to_owned)
        .collect()
}

/// The gates the seeded Java violations must fail: every configured gate that they target, or
/// only the `ward` gate for a named fixture, whose violations are Kotlin rules.
pub fn java_seeded_gates(configured: &[String], fixture: &str) -> BTreeSet<String> {
    if !fixture.is_empty() {
        return BTreeSet::from(["ward".to_owned()]);
    }
    configured.iter().filter(|gate| !JAVA_NOT_SEEDED.contains(&gate.as_str())).cloned().collect()
}

/// The first JDKs whose cells also copy the sources that need Java 17 and Java 21.
const JAVA_17: u32 = 17;
const JAVA_21: u32 = 21;

/// The fixture folders a Java cell copies, in order, relative to `testdata/fixtures/java-matrix`:
/// the Java 8 sources, each newer syntax layer the JDK supports and the build files; a named
/// fixture brings its own sources and build files over the shared ones.
pub fn java_fixture_folders(jdk: u32, build: &str, fixture: &str) -> Vec<String> {
    let mut folders = Vec::new();
    if fixture.is_empty() {
        folders.push("sources/base".to_owned());
        if jdk >= JAVA_17 {
            folders.push("sources/java17".to_owned());
        }
        if jdk >= JAVA_21 {
            folders.push("sources/java21".to_owned());
        }
    } else {
        folders.push(format!("{fixture}/sources"));
    }
    folders.push(build.to_owned());
    if !fixture.is_empty() {
        folders.push(format!("{fixture}/{build}"));
    }
    folders
}

/// The seeded compile error folder under `violations/` for a fixture.
pub fn java_compile_error(fixture: &str) -> String {
    if fixture.is_empty() { "compile-error".to_owned() } else { format!("{fixture}-compile-error") }
}

/// The seeded untested class folder under `violations/` for a fixture.
pub fn java_coverage_violation(fixture: &str) -> String {
    if fixture.is_empty() { "coverage".to_owned() } else { format!("{fixture}-coverage") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn configured_gates_are_the_check_tables_once_each() {
        let toml = "version = 2\n\n[checks.compile]\nuses = \"x\"\n[checks.ward-format]\n[checks.ward]\n[checks.ward.layers]\n[checks.compile]\n";
        assert_eq!(configured_gates(toml), ["compile", "ward-format", "ward"]);
    }

    #[test]
    fn the_doctor_line_names_the_jdk_that_runs_the_build() {
        assert_eq!(doctor_jdk("ok\nJDK 17 runs the build\n").as_deref(), Some("17"));
        assert_eq!(doctor_jdk("JDK is missing"), None);
    }

    #[test]
    fn an_omitted_gate_must_name_the_jdk_it_needs() {
        let configured = strings(&["compile", "tests", "ward-format"]);
        let output = "coverage omitted: JaCoCo needs JDK 11+\n";
        assert_eq!(unexplained_omissions("standard", &configured, output), Vec::<String>::new());
        assert_eq!(unexplained_omissions("standard", &configured, "coverage omitted: unknown"), ["coverage"]);
        assert_eq!(unexplained_omissions("strict", &configured, output), ["build-policy", "mutation"]);
    }

    #[test]
    fn named_fixtures_seed_only_the_ward_gate() {
        let configured = strings(&["compile", "tests", "ward", "mutation", "build-policy"]);
        assert_eq!(java_seeded_gates(&configured, "kotlin-basic"), BTreeSet::from(["ward".to_owned()]));
        assert_eq!(java_seeded_gates(&configured, ""), BTreeSet::from(["tests".to_owned(), "ward".to_owned(), "build-policy".to_owned()]));
    }

    #[test]
    fn newer_syntax_layers_follow_the_jdk() {
        assert_eq!(java_fixture_folders(8, "maven", ""), ["sources/base", "maven"]);
        assert_eq!(java_fixture_folders(17, "maven", ""), ["sources/base", "sources/java17", "maven"]);
        assert_eq!(java_fixture_folders(25, "gradle-kotlin", ""), ["sources/base", "sources/java17", "sources/java21", "gradle-kotlin"]);
        assert_eq!(java_fixture_folders(21, "maven", "kotlin-basic"), ["kotlin-basic/sources", "maven", "kotlin-basic/maven"]);
    }

    #[test]
    fn the_violation_folders_follow_the_fixture() {
        assert_eq!((java_compile_error("").as_str(), java_coverage_violation("").as_str()), ("compile-error", "coverage"));
        assert_eq!(java_compile_error("kotlin-basic"), "kotlin-basic-compile-error");
        assert_eq!(java_coverage_violation("kotlin-basic"), "kotlin-basic-coverage");
    }
}
