//! The names of the Rust prelude, read from the list the Java module ships.

use std::collections::BTreeSet;
use ward_analysis_api::domain::port::BuiltinNames;

const NAMES: &str = include_str!(
    "../../../../ward-lang-rust/src/main/resources/dev/ward/analysis/lang/rust/builtins/rust.txt"
);

/// The prelude names, the same for every environment.
#[derive(Clone, Copy, Debug, Default)]
pub struct RustBuiltins;

impl BuiltinNames for RustBuiltins {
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
    fn lists_the_prelude() {
        let names = RustBuiltins.of(&BTreeSet::new());
        assert!(names.contains("Vec") && names.contains("Clone"));
    }
}
