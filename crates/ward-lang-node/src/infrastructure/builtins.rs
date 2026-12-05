//! The globals of JavaScript and TypeScript, read from the lists the Java module ships: one file
//! per environment. The base environments always apply; the requested ones add to them, or
//! `browser` and `node` do when none is requested.

use std::collections::BTreeSet;
use ward_analysis_api::domain::port::BuiltinNames;

const ENVIRONMENTS: [(&str, &str); 4] = [
    (
        "es2024",
        include_str!(
            "../../../../ward-lang-node/src/main/resources/dev/ward/analysis/lang/node/builtins/es2024.txt"
        ),
    ),
    (
        "browser",
        include_str!(
            "../../../../ward-lang-node/src/main/resources/dev/ward/analysis/lang/node/builtins/browser.txt"
        ),
    ),
    (
        "node",
        include_str!(
            "../../../../ward-lang-node/src/main/resources/dev/ward/analysis/lang/node/builtins/node.txt"
        ),
    ),
    (
        "typescript",
        include_str!(
            "../../../../ward-lang-node/src/main/resources/dev/ward/analysis/lang/node/builtins/typescript.txt"
        ),
    ),
];
const DEFAULTS: [&str; 2] = ["browser", "node"];

/// The globals of one of the two languages.
#[derive(Clone, Copy, Debug)]
pub struct NodeBuiltins {
    base: &'static [&'static str],
}

impl NodeBuiltins {
    /// The globals of JavaScript: ECMAScript, plus `browser` and `node` by default.
    #[must_use]
    pub const fn javascript() -> Self {
        Self { base: &["es2024"] }
    }

    /// The globals of TypeScript: those of JavaScript, plus the predefined types and utilities.
    #[must_use]
    pub const fn typescript() -> Self {
        Self {
            base: &["es2024", "typescript"],
        }
    }
}

fn environment(name: &str) -> impl Iterator<Item = String> {
    ENVIRONMENTS
        .iter()
        .filter(move |(own, _)| *own == name)
        .flat_map(|(_, names)| names.lines())
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
}

impl BuiltinNames for NodeBuiltins {
    fn of(&self, environments: &BTreeSet<String>) -> BTreeSet<String> {
        let requested: Vec<&str> = if environments.is_empty() {
            DEFAULTS.to_vec()
        } else {
            environments.iter().map(String::as_str).collect()
        };
        self.base
            .iter()
            .copied()
            .chain(requested)
            .flat_map(environment)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typescript_adds_its_types_to_the_javascript_globals() {
        let none = BTreeSet::new();
        let javascript = NodeBuiltins::javascript().of(&none);
        assert!(javascript.contains("Array") && javascript.contains("window"));
        assert!(javascript.contains("process"));
        let typescript = NodeBuiltins::typescript().of(&none);
        assert!(typescript.contains("ArrayBufferLike") && !javascript.contains("ArrayBufferLike"));
        let node_only = NodeBuiltins::javascript().of(&BTreeSet::from(["node".to_owned()]));
        assert!(!node_only.contains("window"));
    }
}
