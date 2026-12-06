//! The Java and Kotlin builtin names, read from the lists the Java module ships.

use std::collections::BTreeSet;
use ward_analysis_api::domain::port::BuiltinNames;

const NAMES: &str = include_str!(
    "../../../../ward-lang-jvm/src/main/resources/dev/ward/analysis/lang/jvm/builtins/kotlin.txt"
);

const JAVA_NAMES: &str = include_str!(
    "../../../../ward-lang-jvm/src/main/resources/dev/ward/analysis/lang/jvm/builtins/java.txt"
);

/// The names of a list, one per line, without blank lines and `#` comments.
fn names(list: &str) -> BTreeSet<String> {
    list.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_owned).collect()
}

/// The names of `java.lang` that a Java file uses without importing them, the same for every environment.
#[derive(Clone, Copy, Debug, Default)]
pub struct JavaBuiltins;

impl BuiltinNames for JavaBuiltins {
    fn of(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        names(JAVA_NAMES)
    }
}

/// The names the Kotlin standard library imports by default, the same for every environment.
#[derive(Clone, Copy, Debug, Default)]
pub struct KotlinBuiltins;

impl BuiltinNames for KotlinBuiltins {
    fn of(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        names(NAMES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_java_builtins() {
        assert!(JavaBuiltins.of(&BTreeSet::new()).contains("AssertionError"));
    }

    #[test]
    fn lists_the_builtins() {
        let names = KotlinBuiltins.of(&BTreeSet::new());
        assert!(names.contains("println") && names.contains("listOf"));
    }
}
