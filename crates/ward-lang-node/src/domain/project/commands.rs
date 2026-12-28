//! The packages that a command line uses: the package that installs each command a script or gate
//! runs, the known binaries of packages that may not be installed, and what a gate command implies.
//! Scripts and gate commands are read the same way.

use super::config_text::implied_by;
use std::collections::{BTreeMap, BTreeSet};

/// Commands that a package installs, for a script run when `node_modules` is not installed.
const KNOWN_BINARIES: [(&str, &str); 5] = [
    ("tsc", "typescript"),
    ("tsgo", "@typescript/native-preview"),
    ("playwright", "@playwright/test"),
    ("babel", "@babel/cli"),
    ("stryker", "@stryker-mutator/core"),
];

/// The words of a command line. A word ends at a space, a quote, the `=` of `--reporter=pkg` and
/// at the shell operators, so a command inside a quoted argument or a value after `=` is a word of
/// its own.
pub fn words_of(line: &str) -> impl Iterator<Item = &str> {
    let separates = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '\\' | '`' | '=' | ';' | '&' | '|' | '(' | ')' | ',');
    line.split(separates).filter(|word| !word.is_empty())
}

/// The packages a command line names: each token that is an installed command's package or a known
/// binary, and the packages a gate command implies.
#[must_use]
pub fn packages_of(command: &str, providers: &BTreeMap<String, String>) -> BTreeSet<String> {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let mut packages = implied_by(&tokens);
    packages.extend(tokens.iter().filter_map(|token| provider(token, providers)));
    packages
}

fn provider(token: &str, providers: &BTreeMap<String, String>) -> Option<String> {
    providers.get(token).cloned().or_else(|| {
        KNOWN_BINARIES
            .iter()
            .find(|(command, _)| *command == token)
            .map(|(_, package)| (*package).to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_installed_command_wins_over_a_known_binary() {
        let providers = BTreeMap::from([("tsc".to_owned(), "my-tsc".to_owned())]);
        let found = packages_of("tsc -p . && playwright test", &providers);
        let names: Vec<&str> = found.iter().map(String::as_str).collect();
        assert_eq!(names, ["@playwright/test", "my-tsc"]);
    }
}
