//! The Swift builtin names, read from the list the Java module ships.

use std::collections::BTreeSet;
use ward_analysis_api::domain::port::BuiltinNames;

const NAMES: &str = include_str!("../../../../ward-lang-swift/src/main/resources/dev/ward/analysis/lang/swift/builtins/swift.txt");

/// The builtins of the standard library, the same for every environment.
#[derive(Clone, Copy, Debug, Default)]
pub struct SwiftBuiltins;

impl BuiltinNames for SwiftBuiltins {
    fn of(&self, _environments: &BTreeSet<String>) -> BTreeSet<String> {
        NAMES.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_builtins() {
        let names = SwiftBuiltins.of(&BTreeSet::new());
        assert!(names.contains("Int") && names.contains("Array"));
    }
}
