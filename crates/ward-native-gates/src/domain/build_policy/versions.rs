//! Whether a version text names exactly one release, per build ecosystem.

use super::model::{BuildEcosystem, DeclarationKind};
use crate::domain::patterns::compiled;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dynamism {
    None,
    Range,
    Always,
}

const NODE_TAGS: [&str; 5] = ["latest", "next", "*", "x", ""];
const NON_REGISTRY: [&str; 9] = ["git", "file:", "link:", "workspace:", "npm:", "http", "github:", "portal:", "patch:"];

fn matches(cell: &'static OnceLock<Option<Regex>>, source: &str, text: &str) -> bool {
    compiled(cell, source).is_some_and(|pattern| pattern.is_match(text))
}

pub fn dynamism(ecosystem: BuildEcosystem, kind: DeclarationKind, version: &str) -> Dynamism {
    let text = version.trim();
    match ecosystem {
        BuildEcosystem::Maven => maven(text),
        BuildEcosystem::Gradle => gradle(kind, text),
        BuildEcosystem::Node => node(text),
        BuildEcosystem::Cargo => cargo(text),
        BuildEcosystem::Dotnet => dotnet(text),
        BuildEcosystem::Python => python(text),
    }
}

/// An exact version: not blank, no property placeholder, not dynamic.
pub fn exact(ecosystem: BuildEcosystem, version: &str) -> bool {
    !version.contains("${") && !version.trim().is_empty() && dynamism(ecosystem, DeclarationKind::Plugin, version) == Dynamism::None
}

fn maven(text: &str) -> Dynamism {
    let dynamic = text.contains('[') || text.contains('(') || text.contains(',') || text == "LATEST" || text == "RELEASE" || text.ends_with("-SNAPSHOT");
    if dynamic { Dynamism::Always } else { Dynamism::None }
}

fn gradle(kind: DeclarationKind, text: &str) -> Dynamism {
    let dynamic = text.contains('+') || text.starts_with("latest.") || text.contains('[') || text.contains('(') || text.ends_with("-SNAPSHOT");
    match (dynamic, kind) {
        (false, _) => Dynamism::None,
        (true, DeclarationKind::Plugin) => Dynamism::Always,
        (true, _) => Dynamism::Range,
    }
}

fn node(text: &str) -> Dynamism {
    static EXACT: OnceLock<Option<Regex>> = OnceLock::new();
    static WILDCARD: OnceLock<Option<Regex>> = OnceLock::new();
    let lower = text.to_lowercase();
    if NODE_TAGS.contains(&lower.as_str()) {
        return Dynamism::Always;
    }
    if NON_REGISTRY.iter().any(|prefix| lower.starts_with(prefix)) || lower.contains('/') {
        return Dynamism::None;
    }
    if matches(&EXACT, r"^v?\d+(\.\d+){0,2}([-+][0-9A-Za-z.+-]+)?$", text) && !text.contains('x') {
        return Dynamism::None;
    }
    if matches(&WILDCARD, r"^[\d.]*[x*][.\d x*]*$", &lower) {
        return Dynamism::Always;
    }
    if lower.starts_with('>') && !lower.contains('<') { Dynamism::Always } else { Dynamism::Range }
}

fn cargo(text: &str) -> Dynamism {
    if text.contains('*') {
        Dynamism::Always
    } else if text.starts_with('=') && !text.contains(',') {
        Dynamism::None
    } else {
        Dynamism::Range
    }
}

fn dotnet(text: &str) -> Dynamism {
    if text.contains('*') {
        return Dynamism::Always;
    }
    let exact = text.starts_with('[') && text.ends_with(']') && !text.contains(',');
    let range = text.contains(',') || text.starts_with('(');
    if range && !exact { Dynamism::Range } else { Dynamism::None }
}

fn python(text: &str) -> Dynamism {
    static EXACT: OnceLock<Option<Regex>> = OnceLock::new();
    if matches(&EXACT, r"^===?\s*[^*,\s]+$", text) && !text.contains('*') { Dynamism::None } else { Dynamism::Range }
}

/// The runs of digits, as numbers (a run too wide for a number counts as the largest).
pub fn numbers(version: &str) -> Vec<u64> {
    let mut found = Vec::new();
    let mut digits = String::new();
    for character in version.chars().chain(std::iter::once(' ')) {
        if character.is_ascii_digit() {
            digits.push(character);
        } else if !digits.is_empty() {
            found.push(digits.parse().unwrap_or(u64::MAX));
            digits.clear();
        }
    }
    found
}

/// Compares the numbers of two versions; a missing one counts as zero.
pub fn compare(left: &str, right: &str) -> std::cmp::Ordering {
    let (a, b) = (numbers(left), numbers(right));
    (0..a.len().max(b.len()))
        .map(|at| a.get(at).unwrap_or(&0).cmp(b.get(at).unwrap_or(&0)))
        .find(|order| order.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use BuildEcosystem::*;
    use DeclarationKind::{Dependency, Plugin};

    fn of(ecosystem: BuildEcosystem, kind: DeclarationKind, version: &str) -> Dynamism {
        dynamism(ecosystem, kind, version)
    }

    #[test]
    fn maven_ranges_keywords_and_snapshots_are_dynamic() {
        for text in ["[1.0,2.0)", "(1,)", "1,2", "LATEST", "RELEASE", "1.0-SNAPSHOT"] {
            assert_eq!(of(Maven, Plugin, text), Dynamism::Always, "{text}");
        }
        assert_eq!(of(Maven, Plugin, " 3.9.1 "), Dynamism::None);
    }

    #[test]
    fn gradle_plugins_are_always_dynamic_but_dependencies_only_ranges() {
        assert_eq!(of(Gradle, Plugin, "1.+"), Dynamism::Always);
        assert_eq!(of(Gradle, Dependency, "latest.release"), Dynamism::Range);
        assert_eq!(of(Gradle, Dependency, "[1,2)"), Dynamism::Range);
        assert_eq!(of(Gradle, Dependency, "1.2.3"), Dynamism::None);
    }

    #[test]
    fn node_tags_wildcards_and_ranges_are_told_apart_from_exact_and_non_registry_versions() {
        for (text, expected) in [
            ("latest", Dynamism::Always),
            ("", Dynamism::Always),
            ("*", Dynamism::Always),
            ("1.x", Dynamism::Always),
            ("1.2.3", Dynamism::None),
            ("v1.2", Dynamism::None),
            ("1.2.3-rc.1+b", Dynamism::None),
            ("file:../a", Dynamism::None),
            ("workspace:*", Dynamism::None),
            ("user/repo", Dynamism::None),
            ("^1.2.3", Dynamism::Range),
            ("~1.2", Dynamism::Range),
            (">=1 <3", Dynamism::Range),
            (">=1", Dynamism::Always),
        ] {
            assert_eq!(of(Node, Dependency, text), expected, "{text}");
        }
    }

    #[test]
    fn cargo_dotnet_and_python_requirements() {
        assert_eq!(of(Cargo, Dependency, "*"), Dynamism::Always);
        assert_eq!(of(Cargo, Dependency, "=1.2.3"), Dynamism::None);
        assert_eq!(of(Cargo, Dependency, "1.2"), Dynamism::Range);
        assert_eq!(of(Cargo, Dependency, "=1.0, <2"), Dynamism::Range);
        assert_eq!(of(Dotnet, Dependency, "1.*"), Dynamism::Always);
        assert_eq!(of(Dotnet, Dependency, "[1.2.3]"), Dynamism::None);
        assert_eq!(of(Dotnet, Dependency, "[1,2)"), Dynamism::Range);
        assert_eq!(of(Dotnet, Dependency, "(1,)"), Dynamism::Range);
        assert_eq!(of(Dotnet, Dependency, "1.2.3"), Dynamism::None);
        assert_eq!(of(Python, Dependency, "==1.2.3"), Dynamism::None);
        assert_eq!(of(Python, Dependency, "===1.2"), Dynamism::None);
        assert_eq!(of(Python, Dependency, "==1.*"), Dynamism::Range);
        assert_eq!(of(Python, Dependency, ">=1"), Dynamism::Range);
    }

    #[test]
    fn exact_refuses_placeholders_and_blanks_and_numbers_compare_by_value() {
        assert!(exact(Maven, "1.0"));
        assert!(!exact(Maven, "${v}"));
        assert!(!exact(Maven, "  "));
        assert!(!exact(Node, "^1"));
        assert_eq!(compare("3.9", "3.10"), std::cmp::Ordering::Less);
        assert_eq!(compare("3.9", "3.9.0"), std::cmp::Ordering::Equal);
        assert_eq!(compare("4", "3.99"), std::cmp::Ordering::Greater);
        assert_eq!(numbers("v1.22-rc3"), [1, 22, 3]);
        assert_eq!(numbers("99999999999999999999999"), [u64::MAX]);
    }
}
