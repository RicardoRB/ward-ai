//! The Python builtin names, read from the list the Java module ships.

use std::collections::BTreeSet;
use ward_analysis_api::domain::port::BuiltinNames;

const NAMES: &str = include_str!(
    "../../../../ward-lang-python/src/main/resources/dev/ward/analysis/lang/python/builtins/python.txt"
);

/// The builtins of the interpreter, the same for every environment.
#[derive(Clone, Copy, Debug, Default)]
pub struct PythonBuiltins;

impl BuiltinNames for PythonBuiltins {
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
        let names = PythonBuiltins.of(&BTreeSet::new());
        assert!(names.contains("len") && names.contains("ValueError"));
    }
}
