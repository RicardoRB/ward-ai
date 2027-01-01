//! The packages a workspace uses without importing them: the tool its config files configure, the
//! package a script runs, a package a used package requires as a peer, the vitest coverage provider
//! its config selects, and tslib when a tsconfig sets `importHelpers`. Each row names the knip
//! plugin it stands for. A package used this way is not reported as unused, so a fact this table
//! does not know produces no finding.
//!
//! shortcut: a tool that a config loads by a path rather than a name, such as the eslint and
//! prettier packages behind their config files, is not counted, so knip's findings for those tools
//! are silent here; upgrade by reading each config's imports as knip's plugin does.

use super::commands::packages_of;
use super::config_text::{QUOTED, add_angular, add_mdx, add_packages, add_stylesheet, add_tsconfig, add_tsconfig_types, all_matches, gate_commands};
use super::manifests::{Manifest, binary_providers, command_lines, directory_of, names};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::ProjectFiles;

/// A glob for every tsconfig variant, such as `tsconfig.app.json`, that a manifest read names.
pub const TSCONFIG_VARIANTS: &str = "tsconfig.*.json";

/// Config file names and the package each configures; knip's plugin of that tool reads them.
const CONFIG_PACKAGES: [(&str, &str); 46] = [
    // knip vitest plugin
    ("vitest.config.ts", "vitest"),
    ("vitest.config.mts", "vitest"),
    ("vitest.config.js", "vitest"),
    ("vitest.config.mjs", "vitest"),
    // knip vite plugin
    ("vite.config.ts", "vite"),
    ("vite.config.mts", "vite"),
    ("vite.config.js", "vite"),
    ("vite.config.mjs", "vite"),
    // knip jest plugin
    ("jest.config.ts", "jest"),
    ("jest.config.js", "jest"),
    ("jest.config.mjs", "jest"),
    ("jest.config.cjs", "jest"),
    // knip playwright plugin
    ("playwright.config.ts", "@playwright/test"),
    ("playwright.config.js", "@playwright/test"),
    ("playwright.config.mjs", "@playwright/test"),
    // knip eslint plugin
    ("eslint.config.js", "eslint"),
    ("eslint.config.mjs", "eslint"),
    ("eslint.config.cjs", "eslint"),
    ("eslint.config.ts", "eslint"),
    (".eslintrc.json", "eslint"),
    (".eslintrc.js", "eslint"),
    (".eslintrc.cjs", "eslint"),
    // knip prettier plugin
    (".prettierrc", "prettier"),
    (".prettierrc.json", "prettier"),
    ("prettier.config.js", "prettier"),
    ("prettier.config.mjs", "prettier"),
    // knip babel plugin
    ("babel.config.js", "@babel/core"),
    ("babel.config.json", "@babel/core"),
    (".babelrc", "@babel/core"),
    // knip postcss plugin
    ("postcss.config.js", "postcss"),
    ("postcss.config.mjs", "postcss"),
    ("postcss.config.cjs", "postcss"),
    // knip stryker plugin
    ("stryker.config.js", "@stryker-mutator/core"),
    ("stryker.config.mjs", "@stryker-mutator/core"),
    ("stryker.config.cjs", "@stryker-mutator/core"),
    ("stryker.config.ts", "@stryker-mutator/core"),
    // knip tailwind plugin
    ("tailwind.config.js", "tailwindcss"),
    ("tailwind.config.ts", "tailwindcss"),
    ("tailwind.config.mjs", "tailwindcss"),
    // knip dependency-cruiser plugin
    (".dependency-cruiser.js", "dependency-cruiser"),
    (".dependency-cruiser.cjs", "dependency-cruiser"),
    (".dependency-cruiser.mjs", "dependency-cruiser"),
    (".dependency-cruiser.json", "dependency-cruiser"),
    // knip typescript, angular and Ward's own gates: read below, configure no package by name
    (TSCONFIG, ""),
    (ANGULAR_CONFIG, ""),
    (WARD_CONFIG, ""),
];

/// The top-level `package.json` keys that configure a tool, and the package that reads each.
const CONFIG_KEYS: [(&str, &str); 8] = [
    ("lint-staged", "lint-staged"),
    ("prettier", "prettier"),
    ("jest", "jest"),
    ("eslintConfig", "eslint"),
    ("babel", "@babel/core"),
    ("stylelint", "stylelint"),
    ("ava", "ava"),
    ("nyc", "nyc"),
];

/// The vitest coverage provider named in a vitest config, and the package that implements it.
const VITEST_PROVIDERS: [(&str, &str); 2] = [
    ("v8", "@vitest/coverage-v8"),
    ("istanbul", "@vitest/coverage-istanbul"),
];

/// Stryker test runners named in a stryker config, by the runner name that selects them.
const STRYKER_RUNNERS: [&str; 6] = ["vitest", "jest", "mocha", "karma", "jasmine", "cucumber"];

/// Jest transforms and environments that a jest config names by their package.
const JEST_PACKAGES: [&str; 4] = [
    "ts-jest",
    "babel-jest",
    "jest-environment-jsdom",
    "@swc/jest",
];

const VITEST_CONFIG: &str = "vitest.config.";
const STRYKER_CONFIG: &str = "stryker.config.";
const JEST_CONFIG: &str = "jest.config.";
const POSTCSS_CONFIG: &str = "postcss.config.";
const TSCONFIG: &str = "tsconfig.json";
const ANGULAR_CONFIG: &str = "angular.json";
const WARD_CONFIG: &str = "ward.toml";
const TSCONFIG_PREFIX: &str = "tsconfig.";
const JSON_SUFFIX: &str = ".json";
const PEER_DEPENDENCIES: &str = "peerDependencies";

/// The config file names this table reads, so a project carries them whatever their language:
/// init writes a `.mjs` vitest config even for a TypeScript project.
#[must_use]
pub fn config_file_names() -> BTreeSet<String> {
    CONFIG_PACKAGES
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .chain([TSCONFIG_VARIANTS.to_owned()])
        .collect()
}

/// Whether a file name is one of the config files, a tsconfig variant included.
#[must_use]
pub fn is_config_file(name: &str) -> bool {
    CONFIG_PACKAGES.iter().any(|(own, _)| *own == name)
        || name == TSCONFIG_VARIANTS
        || is_tsconfig_variant(name)
}

fn is_tsconfig_variant(name: &str) -> bool {
    name.starts_with(TSCONFIG_PREFIX) && name.ends_with(JSON_SUFFIX)
}

/// The packages that a workspace uses without an import, given the project's files and the
/// packages installed under `node_modules` (empty when none are installed).
#[must_use]
pub fn implied(
    owner: &Manifest,
    files: &ProjectFiles,
    installed: &BTreeMap<String, Manifest>,
) -> BTreeSet<String> {
    let mut implied = BTreeSet::new();
    configs(owner, files, &mut implied);
    documents(owner, files, &mut implied);
    for (key, package) in CONFIG_KEYS {
        if owner.manifest.member(key).is_some() {
            implied.insert(package.to_owned());
        }
    }
    let providers = binary_providers(installed);
    for line in command_lines(&owner.manifest) {
        implied.extend(packages_of(&line, &providers));
    }
    gate_commands_of(&owner.directory, files, &providers, &mut implied);
    implied
}

/// The tool each config file in the workspace's directory configures, read from its text, and the
/// types the tsconfigs below it load: the root workspace shares its dependencies with every
/// workspace, a nested one reads the tsconfigs that belong to it.
fn configs(owner: &Manifest, files: &ProjectFiles, implied: &mut BTreeSet<String>) {
    for path in files.paths() {
        let name = path.rsplit('/').next().unwrap_or(path);
        if !is_config_file(name) {
            continue;
        }
        let text = files.text(path).unwrap_or_default();
        if directory_of(path) == owner.directory {
            add_config(name, text, implied);
        } else if is_tsconfig(name) && (owner.directory.is_empty() || belongs_to(owner, path, files)) {
            add_tsconfig_types(text, implied);
        }
    }
}

/// Whether a file name is `tsconfig.json` or a variant of it.
pub(crate) fn is_tsconfig(name: &str) -> bool {
    name == TSCONFIG || is_tsconfig_variant(name)
}

/// The packages the stylesheets and MDX documents of the workspace load: `@import "tailwindcss"`
/// in a `.css` file, an `import` line of a `.mdx` file. A file counts for the nearest workspace.
fn documents(owner: &Manifest, files: &ProjectFiles, implied: &mut BTreeSet<String>) {
    for path in files.paths() {
        let read: Option<fn(&str, &mut BTreeSet<String>)> = if path.ends_with(".css") {
            Some(add_stylesheet)
        } else if path.ends_with(".mdx") {
            Some(add_mdx)
        } else {
            None
        };
        if let Some(add) = read.filter(|_| belongs_to(owner, path, files)) {
            add(files.text(path).unwrap_or_default(), implied);
        }
    }
}

/// Whether the workspace of `owner` is the nearest one above `path`.
fn belongs_to(owner: &Manifest, path: &str, files: &ProjectFiles) -> bool {
    let mut directory = directory_of(path);
    while directory != owner.directory {
        if directory.is_empty() || files.text(&format!("{directory}/package.json")).is_some() {
            return false;
        }
        directory = directory_of(directory);
    }
    true
}

/// The words of the CI workflows, composite actions, Git hooks and shell scripts of the project: a
/// package they run by name is used.
#[must_use]
pub fn command_file_words(files: &ProjectFiles) -> BTreeSet<&str> {
    files
        .paths()
        .filter(|path| {
            let yaml = path.ends_with(".yml") || path.ends_with(".yaml");
            path.starts_with(".husky/")
                || path.ends_with(".sh")
                || (yaml && (path.starts_with(".github/workflows/") || path.starts_with(".github/actions/")))
        })
        .flat_map(|path| files.text(path).unwrap_or_default().split_whitespace())
        .collect()
}

/// Adds the package a config file names, and the packages its quoted values name.
fn add_config(name: &str, text: &str, implied: &mut BTreeSet<String>) {
    if is_tsconfig(name) {
        add_tsconfig(text, implied);
    }
    if name == ANGULAR_CONFIG {
        add_angular(text, implied);
    }
    if let Some((_, package)) = CONFIG_PACKAGES.iter().find(|(own, _)| *own == name)
        && !package.is_empty()
    {
        implied.insert((*package).to_owned());
    }
    for literal in all_matches(&QUOTED, text) {
        add_literal(name, &literal, implied);
    }
}

/// The package that a config's quoted value names: a vitest coverage provider, a stryker runner or
/// a jest package.
fn add_literal(name: &str, literal: &str, implied: &mut BTreeSet<String>) {
    if name.starts_with(VITEST_CONFIG) {
        if let Some((_, package)) = VITEST_PROVIDERS.iter().find(|(own, _)| *own == literal) {
            implied.insert((*package).to_owned());
        }
    } else if name.starts_with(STRYKER_CONFIG) && STRYKER_RUNNERS.contains(&literal) {
        implied.insert(format!("@stryker-mutator/{literal}-runner"));
    } else if name.starts_with(JEST_CONFIG) && JEST_PACKAGES.contains(&literal) {
        implied.insert(literal.to_owned());
    } else if name.starts_with(POSTCSS_CONFIG) {
        add_packages(&[literal.to_owned()], implied);
    }
}

/// The packages that the root `ward.toml` gate commands run. Ward configured them itself, so knip
/// cannot see them, but the packages are used all the same. Only the root config covers the
/// workspace at the root, so other folders read none.
fn gate_commands_of(
    directory: &str,
    files: &ProjectFiles,
    providers: &BTreeMap<String, String>,
    implied: &mut BTreeSet<String>,
) {
    if !directory.is_empty() {
        return;
    }
    if let Some(text) = files.text(WARD_CONFIG) {
        for command in gate_commands(text) {
            implied.extend(packages_of(&command, providers));
        }
    }
}

/// The peer requirements of the packages in `used`, when those packages are installed, and the
/// peers of those peers: a peer that is installed is used as far as it names peers in turn.
#[must_use]
pub fn peers_of(
    used: &BTreeSet<String>,
    installed: &BTreeMap<String, Manifest>,
) -> BTreeSet<String> {
    let mut peers = BTreeSet::new();
    let mut pending: Vec<String> = used.iter().cloned().collect();
    let mut visited = used.clone();
    while let Some(name) = pending.pop() {
        let Some(package) = installed.get(&name) else {
            continue;
        };
        for peer in names(&package.manifest, &[PEER_DEPENDENCIES]) {
            peers.insert(peer.clone());
            if visited.insert(peer.clone()) {
                pending.push(peer);
            }
        }
    }
    peers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::manifest::NodeManifest;

    fn manifest(path: &str, text: &str) -> Manifest {
        Manifest {
            path: path.to_owned(),
            directory: directory_of(path).to_owned(),
            manifest: NodeManifest::parse(text).expect("manifest"),
        }
    }

    #[test]
    fn configs_scripts_and_gates_imply_packages() {
        let texts = [
            (
                "vitest.config.mjs",
                "export default { coverage: { provider: 'v8' } }",
            ),
            (
                "stryker.config.mjs",
                "export default { testRunner: \"vitest\" }",
            ),
            (
                "tsconfig.app.json",
                "{\"compilerOptions\": {\"importHelpers\": true}}",
            ),
            ("ward.toml", "[checks.a]\ncommand = \"npx astro check\"\n"),
            ("sub/jest.config.js", "'ts-jest'"),
        ];
        let files = ProjectFiles::new(
            texts
                .iter()
                .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
                .collect(),
        );
        let owner = manifest("package.json", "{\"scripts\": {\"build\": \"tsc\"}}");
        let found = implied(&owner, &files, &BTreeMap::new());
        let names: Vec<&str> = found.iter().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "@astrojs/check",
                "@stryker-mutator/core",
                "@stryker-mutator/vitest-runner",
                "@vitest/coverage-v8",
                "tslib",
                "typescript",
                "vitest",
            ]
        );
    }

    #[test]
    fn peers_of_installed_packages_are_used_in_turn() {
        let installed = BTreeMap::from([
            (
                "a".to_owned(),
                manifest(
                    "node_modules/a/package.json",
                    "{\"peerDependencies\": {\"b\": \"1\"}}",
                ),
            ),
            (
                "b".to_owned(),
                manifest(
                    "node_modules/b/package.json",
                    "{\"peerDependencies\": {\"c\": \"1\"}}",
                ),
            ),
        ]);
        let used = BTreeSet::from(["a".to_owned()]);
        let peers: Vec<String> = peers_of(&used, &installed).into_iter().collect();
        assert_eq!(peers, ["b", "c"]);
        assert!(config_file_names().contains(TSCONFIG_VARIANTS));
        assert!(is_config_file("tsconfig.build.json") && !is_config_file("other.json"));
    }
}
