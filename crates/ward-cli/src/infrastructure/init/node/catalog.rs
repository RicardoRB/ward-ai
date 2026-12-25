//! The dev dependencies init adds for the Node gates, with the Node and TypeScript versions each
//! supports, and the checks of those against the project's versions. A Node or TypeScript version
//! cannot be fixed by choosing another package version, so a finding has no approval path.

use crate::domain::init::{GateOption, PackageManifest};

const TYPESCRIPT: &str = "typescript";
const VITEST: &str = "vitest";
const VITE: &str = "vite";
const COVERAGE_V8: &str = "@vitest/coverage-v8";
const STRYKER_CORE: &str = "@stryker-mutator/core";
const ANGULAR_CORE: &str = "@angular/core";
const VITEST_VERSION: &str = "4.0.18";
const VITEST_NODE: &str = "^20.0.0 || ^22.0.0 || >=24.0.0";
const VITEST_5: &str = "5.1.2";
const VITEST_5_NODE: &str = "^22.12.0 || ^24.0.0 || >=26.0.0";
const STRYKER_VERSION: &str = "10.2.0";
const STRYKER_NODE: &str = ">=22.0.0";

/// One pinned package: its exact version and the Node and TypeScript versions it supports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    node: &'static str,
    typescript: Option<&'static str>,
}

fn package(name: &str, version: &str, node: &'static str, typescript: Option<&'static str>) -> Package {
    Package { name: name.to_owned(), version: version.to_owned(), node, typescript }
}

/// The catalog pin of `name`.
fn pin(name: &str) -> Option<Package> {
    Some(match name {
        "turbo" => package(name, "2.11.9", ">=18", None),
        VITEST | COVERAGE_V8 => package(name, VITEST_VERSION, VITEST_NODE, None),
        TYPESCRIPT => package(name, "6.0.3", ">=14.17", None),
        "vue-tsc" => package(name, "3.3.12", ">=22.12.0", Some(">=5.9.3")),
        "svelte-check" => package(name, "4.7.6", ">=18.0.0", Some("^5.0.0 || ^6.0.0")),
        "@astrojs/check" => package(name, "0.9.10", ">=22.12.0", Some("^5.0.0 || ^6.0.0")),
        STRYKER_CORE | "@stryker-mutator/vitest-runner" | "@stryker-mutator/jest-runner" => package(name, STRYKER_VERSION, STRYKER_NODE, None),
        _ => return None,
    })
}

/// The framework checkers' supported ranges: a declared checker outside one is incompatible.
const CHECKER_SUPPORTED: [(&str, &str); 3] = [("@astrojs/check", ">=0.9.10 <1.0.0"), ("svelte-check", ">=4.7.6 <5.0.0"), ("vue-tsc", ">=3.3.12 <4.0.0")];

/// The Vitest releases with the Vite range each declares; init pins the first that admits the
/// project's Vite. 4.1 is last, for a project that declares it: npm before 11.6 crashes on it.
const VITEST_RELEASES: [(&str, &str); 3] = [(VITEST_5, "^6.4.0 || ^7.0.0 || ^8.0.0"), (VITEST_VERSION, "^6.0.0 || ^7.0.0"), ("4.1.11", "^6.0.0 || ^7.0.0 || ^8.0.0")];

/// The verified Angular majors with the Node and TypeScript versions each supports.
const ANGULAR_RELEASES: [(&str, &str, &str); 2] = [("21", "^20.19.0 || ^22.12.0 || >=24.0.0", ">=5.9 <6.1"), ("22", "^22.22.3 || ^24.15.0 || >=26.0.0", ">=6.0 <6.1")];

fn gate_packages(gate: &str) -> &'static [&'static str] {
    match gate {
        "tsc" => &[TYPESCRIPT],
        VITEST => &[VITEST, COVERAGE_V8],
        "ng-test" => &[COVERAGE_V8],
        "stryker" => &[STRYKER_CORE],
        "vue-tsc" => &["vue-tsc", TYPESCRIPT],
        "svelte-check" => &["svelte-check", TYPESCRIPT],
        "astro-check" => &["@astrojs/check", TYPESCRIPT],
        _ => &[],
    }
}

fn stryker_runner(gate: &str) -> Option<&'static str> {
    match gate {
        VITEST => Some("@stryker-mutator/vitest-runner"),
        "jest" => Some("@stryker-mutator/jest-runner"),
        _ => None,
    }
}

/// The packages `gates` need that `manifest` does not declare, each once, in gate order; a
/// workspace root's task runner package comes first.
pub fn missing(gates: &[GateOption], manifest: &PackageManifest, runner_package: Option<&str>) -> Vec<Package> {
    let mut names: Vec<&str> = runner_package.into_iter().collect();
    let add = |name: &'static str, names: &mut Vec<&str>| {
        if !names.contains(&name) {
            names.push(name);
        }
    };
    gates.iter().flat_map(|gate| gate_packages(&gate.id)).for_each(|name| add(name, &mut names));
    if names.contains(&STRYKER_CORE) {
        gates.iter().filter_map(|gate| stryker_runner(&gate.id)).for_each(|name| add(name, &mut names));
    }
    names.into_iter().filter(|name| !manifest.declares(name)).filter_map(|name| pinned(name, manifest)).collect()
}

/// The catalog pin of `name`, with Vitest and its coverage following the project's Vitest or Vite.
fn pinned(name: &str, manifest: &PackageManifest) -> Option<Package> {
    let tool = pin(name)?;
    // Each coverage release requires its own Vitest version, so it follows the declared one.
    if let Some(declared) = manifest.dependencies.get(VITEST).filter(|_| name == COVERAGE_V8) {
        return Some(Package { version: declared.clone(), ..tool });
    }
    if name == VITEST || name == COVERAGE_V8 {
        let vite = manifest.dependencies.get(VITE).and_then(|declared| lower_bound(declared));
        let version = vite.and_then(|vite| vitest_for_vite(&vite)).map_or(VITEST_VERSION, |(version, _)| version);
        let node = if version == VITEST_5 { VITEST_5_NODE } else { tool.node };
        return Some(Package { version: version.to_owned(), node, ..tool });
    }
    Some(tool)
}

fn vitest_for_vite(vite: &str) -> Option<(&'static str, &'static str)> {
    VITEST_RELEASES.into_iter().find(|(_, range)| matches(range, vite))
}

/// The `INCOMPATIBLE` findings, as `(package, message)`, and the plan notes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Compatibility {
    pub findings: Vec<(String, String)>,
    pub notes: Vec<String>,
}

/// Checks `added`, the packages init would add, against the project's Node major and TypeScript,
/// and the project's declared checkers, Vitest, Vite and Angular.
pub fn check(node: u32, manifest: &PackageManifest, added: &[Package], gates: &[&str]) -> Compatibility {
    let mut result = Compatibility::default();
    for tool in added {
        match node_minimum(tool.node, node) {
            None => result.findings.push((tool.name.clone(), format!("{} {} supports Node {}; the project uses Node {node}.", tool.name, tool.version, tool.node))),
            Some(minimum) if minimum.starts_with(&format!("{node}.")) && !minimum.ends_with(".0.0") => result.notes.push(format!("{} needs Node {minimum} or later.", tool.name)),
            Some(_) => {}
        }
        if let Some(range) = tool.typescript {
            let declared = manifest.dependencies.get(TYPESCRIPT).map_or_else(|| added.iter().find(|candidate| candidate.name == TYPESCRIPT).map(|candidate| candidate.version.clone()), |declared| lower_bound(declared));
            if let Some(version) = declared.filter(|version| !matches(range, version)) {
                result.findings.push((tool.name.clone(), format!("{} {} supports TypeScript {range}; the project uses TypeScript {version}.", tool.name, tool.version)));
            }
        }
    }
    result.findings.extend(vitest_vite(manifest, gates));
    for (name, supported) in CHECKER_SUPPORTED {
        if let Some(declared) = manifest.dependencies.get(name).filter(|declared| lower_bound(declared).is_some_and(|version| !matches(supported, &version))) {
            result.findings.push((name.to_owned(), format!("{name} {declared} is outside the supported range {supported}.")));
        }
    }
    result.findings.extend(angular(node, manifest, added));
    let syncs = manifest.prepare.as_deref().is_some_and(|prepare| prepare.contains("svelte-kit sync"));
    if gates.contains(&"svelte-check") && manifest.declares("@sveltejs/kit") && !syncs {
        result.notes.push("svelte-check needs svelte-kit sync: add \"prepare\": \"svelte-kit sync || echo ''\" to package.json scripts.".to_owned());
    }
    for (tool, _) in &result.findings {
        log::info!("event=node-compatibility outcome=INCOMPATIBLE tool={tool}");
    }
    result
}

/// The Vitest the `vitest` gate runs must support the project's Vite; only the pinned releases have
/// a recorded Vite range, so other minors are not checked.
fn vitest_vite(manifest: &PackageManifest, gates: &[&str]) -> Option<(String, String)> {
    if !gates.contains(&VITEST) {
        return None;
    }
    let vite = lower_bound(manifest.dependencies.get(VITE)?)?;
    match manifest.dependencies.get(VITEST) {
        Some(declared) => {
            let version = lower_bound(declared)?;
            let minor = |version: &str| version.rsplit_once('.').map_or(version.to_owned(), |(minor, _)| minor.to_owned());
            let (_, range) = VITEST_RELEASES.into_iter().find(|(release, _)| minor(release) == minor(&version))?;
            (!matches(range, &vite)).then(|| (VITEST.to_owned(), format!("vitest {declared} supports Vite {range}; the project uses Vite {vite}.")))
        }
        None => vitest_for_vite(&vite).is_none().then(|| (VITEST.to_owned(), format!("No pinned vitest supports Vite {vite}; the newest supports {}.", VITEST_RELEASES[0].1))),
    }
}

/// The Angular release, TypeScript and Node versions are checked as one set.
fn angular(node: u32, manifest: &PackageManifest, added: &[Package]) -> Vec<(String, String)> {
    let Some(declared) = manifest.dependencies.get(ANGULAR_CORE) else { return Vec::new() };
    let major = lower_bound(declared).map(|version| version.split('.').next().unwrap_or_default().to_owned());
    let Some((major, node_range, typescript_range)) = major.as_deref().and_then(|major| ANGULAR_RELEASES.into_iter().find(|(release, _, _)| *release == major)) else {
        let supported: Vec<&str> = ANGULAR_RELEASES.iter().map(|(release, _, _)| *release).collect();
        return vec![(ANGULAR_CORE.to_owned(), format!("{ANGULAR_CORE} {declared} is outside the supported Angular majors {}.", supported.join(", ")))];
    };
    let mut findings = Vec::new();
    let typescript = manifest.dependencies.get(TYPESCRIPT).cloned().or_else(|| added.iter().find(|tool| tool.name == TYPESCRIPT).map(|tool| tool.version.clone()));
    if let Some(version) = typescript.and_then(|typescript| lower_bound(&typescript)).filter(|version| !matches(typescript_range, version)) {
        findings.push((TYPESCRIPT.to_owned(), format!("Angular {major} supports TypeScript {typescript_range}; the project uses TypeScript {version}.")));
    }
    if node_minimum(node_range, node).is_none() {
        findings.push((ANGULAR_CORE.to_owned(), format!("Angular {major} supports Node {node_range}; the project uses Node {node}.")));
    }
    findings
}

/// The first `major[.minor[.patch]]` in `text`, missing parts as zero.
fn parse(text: &str) -> Option<[u32; 3]> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let mut parts = [0; 3];
    let mut rest = &text[start..];
    for (index, part) in parts.iter_mut().enumerate() {
        if index > 0 {
            match rest.strip_prefix('.').filter(|after| after.starts_with(|c: char| c.is_ascii_digit())) {
                Some(after) => rest = after,
                None => break,
            }
        }
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        rest = &rest[digits.len()..];
        *part = digits.parse().unwrap_or(u32::MAX);
    }
    Some(parts)
}

/// The lowest `major.minor.patch` a declared range names, such as `5.9.3` for `~5.9.3`.
pub fn lower_bound(declared: &str) -> Option<String> {
    parse(declared).map(|[major, minor, patch]| format!("{major}.{minor}.{patch}"))
}

/// Whether `version`, a full `major.minor.patch`, satisfies `range`.
fn matches(range: &str, version: &str) -> bool {
    minimum(range, version, false).is_some()
}

/// The lower bound of the first alternative a Node major satisfies, comparing majors only.
fn node_minimum(range: &str, major: u32) -> Option<String> {
    minimum(range, &major.to_string(), true)
}

/// The parts compared: the major alone, or major, minor and patch.
const MAJOR_PARTS: usize = 1;
const VERSION_PARTS: usize = 3;

/// The npm range subset the catalog uses: `||` alternatives of `^`, `>=`, `<` or exact comparators.
fn minimum(range: &str, version: &str, major_only: bool) -> Option<String> {
    let actual = parse(version).unwrap_or_default();
    let parts = if major_only { MAJOR_PARTS } else { VERSION_PARTS };
    let compare = |bound: &str| actual[..parts].cmp(&parse(bound).unwrap_or_default()[..parts]);
    let satisfies = |comparator: &str| {
        if let Some(bound) = comparator.strip_prefix(">=") {
            compare(bound).is_ge()
        } else if let Some(bound) = comparator.strip_prefix('<') {
            compare(bound).is_lt()
        } else if let Some(bound) = comparator.strip_prefix('^') {
            parse(bound).unwrap_or_default()[0] == actual[0] && compare(bound).is_ge()
        } else {
            compare(comparator).is_eq()
        }
    };
    range.split("||").map(str::trim).find(|alternative| alternative.split_whitespace().all(satisfies)).map(|alternative| lower_bound(alternative).unwrap_or_else(|| "0.0.0".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(entries: &[(&str, &str)]) -> PackageManifest {
        PackageManifest { dependencies: entries.iter().map(|(name, version)| ((*name).to_owned(), (*version).to_owned())).collect(), ..PackageManifest::default() }
    }

    #[test]
    fn ranges_follow_the_npm_subset_of_the_catalog() {
        assert_eq!(lower_bound("~5.9"), Some("5.9.0".to_owned()));
        assert!(matches("^6.0.0 || ^7.0.0", "7.1.0") && !matches("^6.0.0 || ^7.0.0", "8.0.0"));
        assert_eq!(node_minimum(VITEST_NODE, 22), Some("22.0.0".to_owned()));
        assert_eq!(node_minimum(STRYKER_NODE, 20), None);
    }

    #[test]
    fn vitest_follows_the_vite_and_old_node_is_incompatible() {
        let gates = [GateOption::native("vitest", ""), GateOption::native("stryker", "")];
        let vite8 = manifest(&[("vite", "^8.0.1")]);
        let added = missing(&gates, &vite8, None);
        assert_eq!(added.iter().map(|tool| format!("{} {}", tool.name, tool.version)).collect::<Vec<_>>(), ["vitest 5.1.2", "@vitest/coverage-v8 5.1.2", "@stryker-mutator/core 10.2.0", "@stryker-mutator/vitest-runner 10.2.0"]);
        let result = check(20, &vite8, &added, &["vitest", "stryker"]);
        assert_eq!(result.findings[0].1, "vitest 5.1.2 supports Node ^22.12.0 || ^24.0.0 || >=26.0.0; the project uses Node 20.");
        assert_eq!(check(22, &vite8, &added, &["vitest"]).notes[0], "vitest needs Node 22.12.0 or later.");
        assert_eq!(missing(&gates[..1], &manifest(&[("vite", "^6.0.0")]), None)[0].version, VITEST_VERSION);
        assert_eq!(check(24, &manifest(&[("vite", "^9.0.0")]), &[], &["vitest"]).findings, [("vitest".to_owned(), "No pinned vitest supports Vite 9.0.0; the newest supports ^6.4.0 || ^7.0.0 || ^8.0.0.".to_owned())]);
        assert_eq!(check(24, &manifest(&[("@angular/core", "^20.0.0")]), &[], &[]).findings[0].1, "@angular/core ^20.0.0 is outside the supported Angular majors 21, 22.");
    }
}

/// Every Node gate init offers has its pinned packages, packages that must match do, and declared
/// packages are not added again (`NodePackageCatalogTest`, `NodeCheckerPackageCatalogTest`).
#[cfg(test)]
mod contract_tests {
    use super::*;
    use crate::application::init::node::{NodeTools, BUN_TEST, JEST, NG_TEST};
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::PathBuf;

    /// Gates whose tool init does not add: the project's own runner or Angular's, Bun's built-in
    /// runner, and the coverage check that reads their report.
    const NO_PACKAGE: [&str; 4] = [JEST, BUN_TEST, "ngc", "coverage"];

    fn manifest(entries: &[(&str, &str)]) -> PackageManifest {
        PackageManifest { dependencies: entries.iter().map(|(name, version)| ((*name).to_owned(), (*version).to_owned())).collect(), ..PackageManifest::default() }
    }

    /// The gates init offers every Node variant: each language, package manager, framework and
    /// test runner.
    fn offered() -> Vec<String> {
        let mut ids = Vec::new();
        for language in [Language::TypeScript, Language::JavaScript] {
            for build_tool in [BuildTool::Npm, BuildTool::Pnpm, BuildTool::Yarn, BuildTool::Bun] {
                for framework in [Framework::None, Framework::Vue, Framework::Svelte, Framework::Astro, Framework::Angular, Framework::Next] {
                    for test_gate in [crate::application::init::node::VITEST, JEST, BUN_TEST, NG_TEST] {
                        let project = Project::new(PathBuf::from("/p"), language, build_tool, framework);
                        let tools = NodeTools { project: &project, preset: None, available: true, test_gate, own_test_config: false, check_syncs_svelte_kit: false };
                        ids.extend(tools.gates().into_iter().map(|gate| gate.id));
                    }
                }
            }
        }
        ids.sort();
        ids.dedup();
        ids
    }

    #[test]
    fn every_offered_node_gate_has_its_packages_in_the_catalog() {
        let offered = offered();
        assert!(offered.len() > NO_PACKAGE.len(), "{offered:?}");
        for gate in &offered {
            let packages = gate_packages(gate);
            assert!(!packages.is_empty() || NO_PACKAGE.contains(&gate.as_str()), "gate {gate} has no packages and is not listed as needing none");
            for name in packages.iter().copied().chain(stryker_runner(gate)) {
                assert!(pin(name).is_some(), "package {name} of gate {gate} has no pin");
            }
        }
    }

    #[test]
    fn vitest_matches_its_coverage_provider() {
        assert_eq!(pin(COVERAGE_V8).map(|tool| tool.version), pin(VITEST).map(|tool| tool.version));
        for (version, _) in VITEST_RELEASES {
            let declared = manifest(&[(VITEST, version)]);
            let added = missing(&[GateOption::native("ng-test", "")], &declared, None);
            assert_eq!(added.iter().map(|tool| (tool.name.as_str(), tool.version.as_str())).collect::<Vec<_>>(), [(COVERAGE_V8, version)]);
        }
    }

    #[test]
    fn declared_packages_are_not_added_again() {
        let declared = manifest(&[(VITEST, "^4.0.0"), (COVERAGE_V8, "^4.0.0"), (TYPESCRIPT, "~5.9.3")]);
        assert_eq!(missing(&[GateOption::native("vitest", ""), GateOption::native("tsc", "")], &declared, None), []);
        let stryker = missing(&[GateOption::native("stryker", "")], &declared, None);
        assert_eq!(stryker.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>(), [STRYKER_CORE]);
    }

    #[test]
    fn framework_checker_pins_are_inside_their_supported_ranges() {
        for (name, range) in CHECKER_SUPPORTED {
            let pinned = pin(name).unwrap_or_else(|| panic!("{name} has no pin"));
            assert!(matches(range, &pinned.version), "{name} {} is outside {range}", pinned.version);
        }
    }

    #[test]
    fn framework_gates_add_their_checker_and_typescript_when_missing() {
        let added = missing(&[GateOption::native("vue-tsc", "")], &manifest(&[("vue", "3.5.0")]), None);
        assert_eq!(added.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>(), ["vue-tsc", TYPESCRIPT]);
    }
}
