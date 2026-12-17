//! The build policy rules. Each reads the model (and, for two, the dependency inventory) and
//! reports findings with the file and line of the declaration.

use super::model::{BuildEcosystem, BuildModel, Declaration, DeclarationKind, Flag};
use super::rule::{BuildPolicyFinding, BuildRule};
use super::versions::{self, Dynamism};
use crate::domain::dependency::{Dependency, DependencyInventory, Ecosystem, InventoryError, ModuleDependencies};
use crate::domain::vulnerability::for_ecosystem;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

/// The model, the lazily read inventory and the options of the rule.
pub struct BuildPolicyInput<'a> {
    pub model: &'a BuildModel,
    pub inventory: &'a dyn Fn() -> Result<DependencyInventory, InventoryError>,
    pub options: &'a HashMap<String, String>,
}

pub fn check(rule: BuildRule, input: &BuildPolicyInput<'_>) -> Result<Vec<BuildPolicyFinding>, InventoryError> {
    match rule {
        BuildRule::PluginVersionPinned => Ok(plugin_version_pinned(input.model)),
        BuildRule::NoDynamicVersion => Ok(no_dynamic_version(input.model)),
        BuildRule::MinimumBuildToolVersion => Ok(minimum_build_tool_version(input)),
        BuildRule::DuplicateDependencyDeclaration => Ok(duplicate_dependency_declaration(input.model)),
        BuildRule::DependencyConvergence => Ok((input.inventory)()?.modules.iter().flat_map(module_convergence).collect()),
        BuildRule::RequireUpperBound => Ok((input.inventory)()?.modules.iter().flat_map(module_upper_bounds).collect()),
        BuildRule::CargoCommonMetadata => Ok(cargo_common_metadata(input.model)),
        BuildRule::MultipleCrateVersions => Ok(multiple_crate_versions(input.model)),
        BuildRule::NegativeFeatureNames => Ok(feature_names(input.model, BuildRule::NegativeFeatureNames)),
        BuildRule::RedundantFeatureNames => Ok(feature_names(input.model, BuildRule::RedundantFeatureNames)),
        BuildRule::WildcardDependencies => Ok(wildcard_dependencies(input.model)),
    }
}

fn finding(rule: BuildRule, message: String, file: &str, line: usize) -> BuildPolicyFinding {
    BuildPolicyFinding { rule, message, file: file.to_owned(), line }
}

fn plugin_problem(plugin: &Declaration) -> Option<String> {
    if plugin.flag == Flag::Undeterminable {
        return Some("has a version that cannot be determined from the file.".to_owned());
    }
    if !plugin.versioned() {
        return Some(if plugin.flag == Flag::ExternalParent {
            "has no version here; it may be inherited from the external parent POM, which Ward does not read. Pin it in pluginManagement.".to_owned()
        } else {
            "has no version.".to_owned()
        });
    }
    let version = plugin.version_text();
    (!versions::exact(plugin.ecosystem, version)).then(|| format!("has the version {version}, which is not an exact version."))
}

fn plugin_version_pinned(model: &BuildModel) -> Vec<BuildPolicyFinding> {
    let plugins = model.declarations.iter().filter(|declaration| declaration.kind == DeclarationKind::Plugin && declaration.flag != Flag::Locked);
    plugins
        .filter_map(|plugin| plugin_problem(plugin).map(|problem| finding(BuildRule::PluginVersionPinned, format!("Plugin {} {problem}", plugin.name), &plugin.file, plugin.line)))
        .collect()
}

fn no_dynamic_version(model: &BuildModel) -> Vec<BuildPolicyFinding> {
    let mut findings = Vec::new();
    for declaration in model.declarations.iter().filter(|declaration| declaration.versioned() && declaration.flag != Flag::Undeterminable) {
        let dynamism = versions::dynamism(declaration.ecosystem, declaration.kind, declaration.version_text());
        let pinned = dynamism == Dynamism::Range && declaration.flag == Flag::Locked;
        if dynamism == Dynamism::None || pinned {
            continue;
        }
        let advice = if dynamism == Dynamism::Range { " or commit a lockfile." } else { "." };
        let message = format!("{} has the dynamic version {}; use an exact version{advice}", declaration.name, declaration.version_text());
        findings.push(finding(BuildRule::NoDynamicVersion, message, &declaration.file, declaration.line));
    }
    findings
}

fn minimum(input: &BuildPolicyInput<'_>, tool: &str) -> Option<String> {
    input.options.get(tool).cloned().or_else(|| (tool == "maven").then(|| "3.9".to_owned()))
}

fn minimum_build_tool_version(input: &BuildPolicyInput<'_>) -> Vec<BuildPolicyFinding> {
    let mut findings = Vec::new();
    for tool in &input.model.tools {
        let Some(least) = minimum(input, &tool.tool) else { continue };
        if versions::compare(&tool.version, &least) == Ordering::Less {
            let message = format!("{} {} is declared, which is below the minimum {least}.", tool.tool, tool.version);
            findings.push(finding(BuildRule::MinimumBuildToolVersion, message, &tool.file, tool.line));
        }
    }
    findings
}

fn duplicate_message(repeat: &Declaration, earlier: &Declaration, same: bool) -> String {
    let tail = if same { "; it is repeated later.".to_owned() } else { format!("; the first declaration is at line {}.", earlier.line) };
    format!("{} is declared more than once in {}{tail}", repeat.name, repeat.section)
}

fn duplicate_dependency_declaration(model: &BuildModel) -> Vec<BuildPolicyFinding> {
    let checked = [BuildEcosystem::Maven, BuildEcosystem::Cargo, BuildEcosystem::Dotnet];
    let mut first: HashMap<String, &Declaration> = HashMap::new();
    let mut reported: HashSet<usize> = HashSet::new();
    let mut findings = Vec::new();
    let candidates = model.declarations.iter().filter(|declaration| checked.contains(&declaration.ecosystem) && declaration.kind == DeclarationKind::Dependency);
    for declaration in candidates {
        let key = format!("{}\n{}\n{}", declaration.file, declaration.section, declaration.identity);
        let Some(earlier) = first.get(&key).copied() else {
            first.insert(key, declaration);
            continue;
        };
        let at = std::ptr::from_ref(earlier) as usize;
        if declaration.ecosystem == BuildEcosystem::Cargo && reported.insert(at) {
            findings.push(finding(BuildRule::DuplicateDependencyDeclaration, duplicate_message(earlier, earlier, true), &earlier.file, earlier.line));
        }
        findings.push(finding(BuildRule::DuplicateDependencyDeclaration, duplicate_message(declaration, earlier, false), &declaration.file, declaration.line));
    }
    findings
}

const RUNTIME_SUFFIX: &str = "runtimeclasspath";

fn module_convergence(module: &ModuleDependencies) -> Vec<BuildPolicyFinding> {
    let mut groups: Vec<(String, Vec<&Dependency>)> = Vec::new();
    for dependency in &module.dependencies {
        let key = convergence_key(dependency);
        match groups.iter_mut().find(|(known, _)| *known == key) {
            Some((_, entries)) => entries.push(dependency),
            None => groups.push((key, vec![dependency])),
        }
    }
    groups.iter().filter_map(|(_, entries)| convergence(entries)).collect()
}

/// The group a dependency must converge within. Cargo builds semver-incompatible versions of one
/// crate as separate crates side by side, so only versions Cargo could unify into one must agree.
fn convergence_key(dependency: &Dependency) -> String {
    match dependency.id.ecosystem {
        Ecosystem::CratesIo => format!("{}@{}", dependency.id.key(), cargo_compatible_line(&dependency.id.version)),
        Ecosystem::Maven | Ecosystem::Npm | Ecosystem::PyPi | Ecosystem::SwiftUrl | Ecosystem::NuGet => dependency.id.key(),
    }
}

/// The leftmost non-zero part of a version and what precedes it (`2.1.4` → `2`, `0.14.5` → `0.14`,
/// `0.0.3` → `0.0.3`): the versions Cargo treats as compatible share it.
fn cargo_compatible_line(version: &str) -> String {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts: Vec<&str> = core.split('.').collect();
    let significant = parts.iter().position(|part| !part.trim_start_matches('0').is_empty()).map_or(parts.len(), |index| index + 1);
    parts[..significant.min(parts.len())].join(".")
}

fn convergence(entries: &[&Dependency]) -> Option<BuildPolicyFinding> {
    if entries.iter().any(|entry| !entry.configurations.is_empty()) {
        per_configuration(entries)
    } else {
        per_request(entries)
    }
}

fn per_configuration(entries: &[&Dependency]) -> Option<BuildPolicyFinding> {
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for entry in entries {
        let runtime: Vec<&str> = entry.configurations.iter().map(String::as_str).filter(|configuration| configuration.to_lowercase().ends_with(RUNTIME_SUFFIX)).collect();
        if !runtime.is_empty() {
            found.insert(entry.id.version.clone(), runtime.join(", "));
        }
    }
    let line = entries.iter().map(|entry| entry.line).filter(|line| *line > 0).min().unwrap_or(0);
    report(entries[0], &found, line)
}

fn per_request(entries: &[&Dependency]) -> Option<BuildPolicyFinding> {
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for entry in entries {
        found.entry(entry.id.version.clone()).or_insert_with(|| entry.source.clone());
        for request in &entry.requested {
            let requester = if request.requester.is_empty() { "the module" } else { request.requester.as_str() };
            let slot = found.entry(request.version.clone()).or_insert_with(|| requester.to_owned());
            if requester < slot.as_str() {
                *slot = requester.to_owned();
            }
        }
    }
    report(entries[0], &found, 0)
}

fn report(first: &Dependency, found: &BTreeMap<String, String>, line: usize) -> Option<BuildPolicyFinding> {
    if found.len() < 2 {
        return None;
    }
    let listed: Vec<String> = found.iter().map(|(version, who)| format!("{version} ({who})")).collect();
    let message = format!("{} comes in {} versions: {}.", first.id.name, found.len(), listed.join(", "));
    Some(finding(BuildRule::DependencyConvergence, message, &first.source, line))
}

fn module_upper_bounds(module: &ModuleDependencies) -> Vec<BuildPolicyFinding> {
    let order = for_ecosystem(Ecosystem::Maven);
    let cmp = |left: &str, right: &str| order.compare(left, right).unwrap_or(Ordering::Equal);
    let mut findings = Vec::new();
    for dependency in module.dependencies.iter().filter(|dependency| dependency.id.ecosystem == Ecosystem::Maven) {
        let resolved = &dependency.id.version;
        let mut higher: Vec<_> = dependency.requested.iter().filter(|request| cmp(resolved, request.written()) == Ordering::Less).collect();
        if higher.is_empty() {
            continue;
        }
        higher.sort_by(|a, b| cmp(a.written(), b.written()).then_with(|| a.requester.cmp(&b.requester)));
        let asked: Vec<String> = higher.iter().map(|request| format!("{} ({})", request.written(), if request.requester.is_empty() { "the module" } else { &request.requester })).collect();
        let message = format!("{} resolves to {resolved} but a higher version is requested: {}.", dependency.id.name, asked.join(", "));
        findings.push(finding(BuildRule::RequireUpperBound, message, &dependency.source, 0));
    }
    findings
}

const COMMON_METADATA: [&str; 5] = ["description", "license or license-file", "repository", "keywords", "categories"];

fn missing_metadata(present: &[String]) -> Vec<&'static str> {
    let has = |key: &str| present.iter().any(|name| name == key);
    let set = |field: &str| if field == "license or license-file" { has("license") || has("license-file") } else { has(field) };
    COMMON_METADATA.into_iter().filter(|field| !set(field)).collect()
}

fn cargo_common_metadata(model: &BuildModel) -> Vec<BuildPolicyFinding> {
    let mut findings = Vec::new();
    for package in model.crates.iter().filter(|package| package.publishable) {
        let missing = missing_metadata(&package.present);
        if !missing.is_empty() {
            let message = format!("Crate {} is missing the package metadata {}.", package.name, missing.join(", "));
            findings.push(finding(BuildRule::CargoCommonMetadata, message, &package.file, package.line));
        }
    }
    findings
}

/// One finding for each crate name that `Cargo.lock` holds in more than one version, at the first entry of the crate.
/// The lockfile does not say which dependency kind pulled a version in, so a crate that only a build script or a test
/// needs twice is reported too.
fn multiple_crate_versions(model: &BuildModel) -> Vec<BuildPolicyFinding> {
    let mut groups: BTreeMap<&str, Vec<&super::model::Located>> = BTreeMap::new();
    for entry in &model.locked {
        groups.entry(entry.name.as_str()).or_default().push(entry);
    }
    let mut findings = Vec::new();
    for (name, entries) in groups.iter().filter(|(_, entries)| entries.len() > 1) {
        let mut versions: Vec<&str> = entries.iter().map(|entry| entry.detail.as_str()).collect();
        versions.sort_unstable();
        let first = entries[0];
        findings.push(finding(BuildRule::MultipleCrateVersions, format!("Crate {name} is locked in {} versions: {}.", versions.len(), versions.join(", ")), &first.file, first.line));
    }
    findings.sort_by(|left, right| (&left.file, left.line).cmp(&(&right.file, right.line)));
    findings
}

const NEGATIVE_PREFIXES: [&str; 4] = ["no-", "no_", "not-", "not_"];
const REDUNDANT_PREFIXES: [&str; 4] = ["use-", "use_", "with-", "with_"];
const REDUNDANT_SUFFIXES: [&str; 2] = ["-support", "_support"];

fn feature_problem(rule: BuildRule, name: &str) -> Option<String> {
    let negative = NEGATIVE_PREFIXES.into_iter().find(|prefix| name.starts_with(prefix));
    let prefix = REDUNDANT_PREFIXES.into_iter().find(|prefix| name.starts_with(prefix));
    let suffix = REDUNDANT_SUFFIXES.into_iter().find(|suffix| name.ends_with(suffix));
    match rule {
        BuildRule::NegativeFeatureNames => negative.map(|prefix| format!("Feature {name} has the negative prefix {prefix}; features add behavior, so name the thing it adds.")),
        _ => prefix
            .map(|prefix| format!("Feature {name} has the redundant prefix {prefix}; drop it."))
            .or_else(|| suffix.map(|suffix| format!("Feature {name} has the redundant suffix {suffix}; drop it."))),
    }
}

fn feature_names(model: &BuildModel, rule: BuildRule) -> Vec<BuildPolicyFinding> {
    model.features.iter().filter_map(|feature| feature_problem(rule, &feature.name).map(|message| finding(rule, message, &feature.file, feature.line))).collect()
}

fn wildcard_dependencies(model: &BuildModel) -> Vec<BuildPolicyFinding> {
    let message = |name: &str| format!("Dependency {name} accepts any version (*); name the versions it needs.");
    model.wildcards.iter().map(|dependency| finding(BuildRule::WildcardDependencies, message(&dependency.name), &dependency.file, dependency.line)).collect()
}

#[cfg(test)]
mod convergence_tests {
    use super::*;
    use crate::domain::dependency::{DependencyRelation, DependencyScope, PackageId};
    use std::collections::BTreeSet;

    fn locked(ecosystem: Ecosystem, name: &str, version: &str) -> Dependency {
        Dependency {
            id: PackageId::new(ecosystem, name, version),
            relation: DependencyRelation::Transitive,
            scope: DependencyScope::Runtime,
            released: true,
            source: "Cargo.lock".to_owned(),
            declared_in: String::new(),
            required_by: BTreeSet::new(),
            requested: BTreeSet::new(),
            configurations: BTreeSet::new(),
            line: 0,
        }
    }

    fn findings(dependencies: Vec<Dependency>) -> Vec<String> {
        module_convergence(&ModuleDependencies::new("", dependencies)).into_iter().map(|finding| finding.message).collect()
    }

    #[test]
    fn cargo_versions_that_cargo_could_unify_must_converge() {
        let found = findings(vec![locked(Ecosystem::CratesIo, "syn", "2.0.1"), locked(Ecosystem::CratesIo, "syn", "2.0.119")]);
        assert_eq!(found.len(), 1);
        let found = findings(vec![locked(Ecosystem::CratesIo, "hashbrown", "0.15.1"), locked(Ecosystem::CratesIo, "hashbrown", "0.15.5")]);
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn semver_incompatible_cargo_versions_are_separate_crates() {
        let found = findings(vec![
            locked(Ecosystem::CratesIo, "syn", "2.0.119"),
            locked(Ecosystem::CratesIo, "syn", "3.0.10"),
            locked(Ecosystem::CratesIo, "hashbrown", "0.14.5"),
            locked(Ecosystem::CratesIo, "hashbrown", "0.15.5"),
            locked(Ecosystem::CratesIo, "tiny", "0.0.1"),
            locked(Ecosystem::CratesIo, "tiny", "0.0.2"),
        ]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn other_ecosystems_still_converge_on_the_name() {
        let found = findings(vec![locked(Ecosystem::Npm, "left-pad", "1.0.0"), locked(Ecosystem::Npm, "left-pad", "2.0.0")]);
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn the_compatible_line_is_the_leftmost_non_zero_part() {
        assert_eq!(cargo_compatible_line("2.1.4"), "2");
        assert_eq!(cargo_compatible_line("0.14.5"), "0.14");
        assert_eq!(cargo_compatible_line("0.0.3"), "0.0.3");
        assert_eq!(cargo_compatible_line("1.0.0-rc.1"), "1");
        assert_eq!(cargo_compatible_line("0.0.0"), "0.0.0");
    }
}
