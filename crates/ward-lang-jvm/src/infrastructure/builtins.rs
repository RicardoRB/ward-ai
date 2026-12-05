//! The Kotlin builtin names, read from the list the Java module ships.

use std::collections::BTreeSet;
use ward_analysis_api::domain::port::BuiltinNames;

const NAMES: &str = include_str!(
    "../../../../ward-lang-jvm/src/main/resources/dev/ward/analysis/lang/jvm/builtins/kotlin.txt"
);

/// The names the Kotlin standard library imports by default, the same for every environment.
#[derive(Clone, Copy, Debug, Default)]
pub struct KotlinBuiltins;

impl BuiltinNames for KotlinBuiltins {
    fn of(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        NAMES
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_builtins() {
        let names = KotlinBuiltins.of(&BTreeSet::new());
        assert!(names.contains("println") && names.contains("listOf"));
    }
}
