//! Reads the packages that a tsconfig or an Angular workspace config names, from its text: the
//! packages it extends, its language-service plugins and JSX import source, its Angular builders,
//! and the tslib that `importHelpers` uses. Each is knip's rule for the package it names.
//!
//! shortcut: a tsconfig that extends another is read only in its own folder, so an
//! `importHelpers` set in a parent folder's tsconfig is missed; upgrade by following `extends`.

use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::JavaRegex;

fn pattern(source: &str) -> JavaRegex {
    JavaRegex::new(source).expect("a valid config pattern")
}

static IMPORT_HELPERS: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("\"importHelpers\"\\s*:\\s*true"));
static EXTENDS: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("\"extends\"\\s*:\\s*(\\[[^\\]]*\\]|\"[^\"]*\")"));
static PLUGINS: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("\"plugins\"\\s*:\\s*\\[([^\\]]*)\\]"));
static PLUGIN_NAME: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("\"name\"\\s*:\\s*\"([^\"]+)\""));
static JSX_IMPORT_SOURCE: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("\"jsxImportSource\"\\s*:\\s*\"([^\"]+)\""));
/// The package of an Angular builder, as `"builder": "@angular/build:application"`.
static BUILDER: LazyLock<JavaRegex> = LazyLock::new(|| pattern("\"builder\"\\s*:\\s*\"([^\":]+):"));
/// A quoted value of a config.
pub(super) static QUOTED: LazyLock<JavaRegex> = LazyLock::new(|| pattern("[\"']([^\"'\\s]+)[\"']"));
/// A gate command string in `ward.toml`, as `command = "npx astro check"`.
static GATE_COMMAND: LazyLock<JavaRegex> =
    LazyLock::new(|| pattern("command\\s*=\\s*\"([^\"]*)\""));

const ASTRO: &str = "astro";
const CHECK: &str = "check";
const ASTRO_CHECK_PACKAGE: &str = "@astrojs/check";
const VITEST: &str = "vitest";
const COVERAGE_FLAG: &str = "--coverage";
/// Vitest's default coverage provider, which a coverage run uses unless it names another.
const VITEST_COVERAGE_PACKAGE: &str = "@vitest/coverage-v8";

/// Adds the packages a tsconfig names: typescript, tslib, extended and plugin packages.
pub fn add_tsconfig(text: &str, implied: &mut BTreeSet<String>) {
    implied.insert("typescript".to_owned());
    if IMPORT_HELPERS.is_match(text) {
        implied.insert("tslib".to_owned());
    }
    if let Some(value) = first_group(&EXTENDS, text) {
        add_packages(&all_matches(&QUOTED, &value), implied);
    }
    if let Some(list) = first_group(&PLUGINS, text) {
        add_packages(&all_matches(&PLUGIN_NAME, &list), implied);
    }
    if let Some(source) = first_group(&JSX_IMPORT_SOURCE, text) {
        add_packages(&[source], implied);
    }
}

/// Adds the package of each Angular builder a workspace config names.
pub fn add_angular(text: &str, implied: &mut BTreeSet<String>) {
    implied.extend(all_matches(&BUILDER, text).iter().map(|b| package_of(b)));
}

fn add_packages(specifiers: &[String], implied: &mut BTreeSet<String>) {
    implied.extend(
        specifiers
            .iter()
            .map(|specifier| package_of(specifier))
            .filter(|name| !name.is_empty()),
    );
}

/// The package a specifier names, or empty for a relative or absolute path.
fn package_of(specifier: &str) -> String {
    if specifier.starts_with(['.', '/']) {
        return String::new();
    }
    let parts: Vec<&str> = specifier.split('/').collect();
    if specifier.starts_with('@') && parts.len() >= 2 {
        return format!("{}/{}", parts[0], parts[1]);
    }
    parts[0].to_owned()
}

/// The first group of every match of `pattern` in `text`.
pub(super) fn all_matches(pattern: &JavaRegex, text: &str) -> Vec<String> {
    pattern
        .captures_all(text)
        .iter()
        .map(|found| found.text(1).to_owned())
        .collect()
}

fn first_group(pattern: &JavaRegex, text: &str) -> Option<String> {
    pattern.captures(text).map(|found| found.text(1).to_owned())
}

/// The command line of each gate in a `ward.toml`.
#[must_use]
pub fn gate_commands(text: &str) -> Vec<String> {
    all_matches(&GATE_COMMAND, text)
}

/// The packages a gate command implies beyond the binaries it runs: `astro check` runs the check
/// integration, and a vitest run with coverage uses the default coverage provider.
#[must_use]
pub fn implied_by(tokens: &[&str]) -> BTreeSet<String> {
    let mut packages = BTreeSet::new();
    if tokens.windows(2).any(|pair| pair == [ASTRO, CHECK]) {
        packages.insert(ASTRO_CHECK_PACKAGE.to_owned());
    }
    if tokens.contains(&VITEST) && tokens.contains(&COVERAGE_FLAG) {
        packages.insert(VITEST_COVERAGE_PACKAGE.to_owned());
    }
    packages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tsconfig_names_its_extended_plugin_and_helper_packages() {
        let text = r#"{"extends": ["@vue/tsconfig/base.json", "./local.json"], "compilerOptions": {"importHelpers": true, "jsxImportSource": "preact/compat", "plugins": [{"name": "next"}]}}"#;
        let mut implied = BTreeSet::new();
        add_tsconfig(text, &mut implied);
        let names: Vec<&str> = implied.iter().map(String::as_str).collect();
        assert_eq!(
            names,
            ["@vue/tsconfig", "next", "preact", "tslib", "typescript"]
        );
        let mut angular = BTreeSet::new();
        add_angular(r#"{"builder": "@angular/build:application"}"#, &mut angular);
        assert!(angular.contains("@angular/build"));
    }

    #[test]
    fn gate_commands_and_what_they_imply() {
        let text = "[checks.a]\ncommand = \"npx astro check\"\n[checks.b]\ncommand = \"npx vitest run --coverage\"\n";
        let commands = gate_commands(text);
        assert_eq!(commands, ["npx astro check", "npx vitest run --coverage"]);
        assert!(implied_by(&["npx", "astro", "check"]).contains(ASTRO_CHECK_PACKAGE));
        assert!(implied_by(&["vitest", "--coverage"]).contains(VITEST_COVERAGE_PACKAGE));
        assert!(implied_by(&["vitest"]).is_empty());
    }
}
