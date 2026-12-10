//! The six build policy rules. Each reads the model (and, for two, the dependency inventory) and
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
        let key = dependency.id.key();
        match groups.iter_mut().find(|(known, _)| *known == key) {
            Some((_, entries)) => entries.push(dependency),
            None => groups.push((key, vec![dependency])),
        }
    }
    groups.iter().filter_map(|(_, entries)| convergence(entries)).collect()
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
