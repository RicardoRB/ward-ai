//! The C# builtin names, read from the list the Java module ships.

use std::collections::BTreeSet;
use ward_analysis_api::domain::port::BuiltinNames;

const NAMES: &str = include_str!(
    "../../../../ward-lang-csharp/src/main/resources/dev/ward/analysis/lang/csharp/builtins/csharp.txt"
);

/// The names C# code uses without a declaration, the same for every environment.
#[derive(Clone, Copy, Debug, Default)]
pub struct CSharpBuiltins;

impl BuiltinNames for CSharpBuiltins {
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
        let names = CSharpBuiltins.of(&BTreeSet::new());
        assert!(names.contains("args") && names.contains("Array"));
    }
}
