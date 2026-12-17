//! What the project says of its assembly attributes: which of the ones a rule asks for the build
//! or a source file writes, and the one file that carries the finding about the whole assembly.
//! A finding about an assembly has no line of its own, so it is reported at the first assembly
//! attribute of the project's `AssemblyInfo.cs`, or at the start of the first source file in path
//! order when the project has none.

use super::settings::{ProjectFlag, ProjectSettings, owner};
use crate::domain::syntax::{child, children, text};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The simple names of the assembly attributes a tree writes with `[assembly: ...]`, without `Attribute`.
/// The attributes under a conditional compilation directive count as written wherever the text names them,
/// since the tree holds only the branch the frontend chose.
pub(super) fn written(tree: &SyntaxNode, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    collect(tree, &mut found);
    if text.contains("#if") {
        found.extend(ASKED.iter().filter(|name| text.contains(**name)).map(|name| (*name).to_owned()));
    }
    found
}

/// The attributes the rule asks for.
const ASKED: [&str; 4] = ["CLSCompliant", "ComVisible", "AssemblyVersion", "NeutralResourcesLanguage"];

fn collect(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.kind == "global_attribute_section" && child(node, "global_attribute_target_specifier").is_some_and(|target| text(target) == "assembly:") {
        found.extend(children(node, "attribute_list").flat_map(|list| children(list, "attribute")).filter_map(|attribute| child(attribute, "attribute_name")).map(|name| simple(&text(name))));
    }
    node.children.iter().for_each(|c| collect(c, found));
}

/// `System.CLSCompliantAttribute` as `CLSCompliant`.
fn simple(written: &str) -> String {
    let last = written.rsplit('.').next().unwrap_or(written);
    last.strip_suffix("Attribute").filter(|rest| !rest.is_empty()).unwrap_or(last).to_owned()
}

/// A source file with the assembly attributes it writes.
pub(super) struct Source {
    pub path: String,
    pub attributes: Vec<String>,
}

/// The attributes each project lacks, by the path of the file that reports them. A project the
/// settings do not describe, and a project whose build may add any attribute, report nothing.
pub(super) fn gaps(sources: &[Source], settings: &[ProjectSettings]) -> BTreeMap<String, Vec<String>> {
    let mut by_project: BTreeMap<&str, (&ProjectSettings, Vec<&Source>)> = BTreeMap::new();
    for source in sources.iter().filter(|s| !generated_path(&s.path)) {
        if let Some(project) = owner(settings, &source.path) {
            by_project.entry(project.directory.as_str()).or_insert((project, Vec::new())).1.push(source);
        }
    }
    let mut found = BTreeMap::new();
    for (project, files) in by_project.into_values() {
        let missing = missing(project, &files);
        let report = files.iter().min_by_key(|s| (!is_assembly_info(&s.path), s.path.as_str()));
        if let (Some(report), false) = (report, missing.is_empty()) {
            found.insert(report.path.clone(), missing);
        }
    }
    found
}

fn generated_path(path: &str) -> bool {
    path.split('/').any(|part| part == "obj" || part == "bin")
}

fn is_assembly_info(path: &str) -> bool {
    path.rsplit('/').next().is_some_and(|name| name.eq_ignore_ascii_case("AssemblyInfo.cs"))
}

/// The attributes the project and its files do not write, and the build does not add.
fn missing(project: &ProjectSettings, files: &[&Source]) -> Vec<String> {
    if project.assembly_attributes.iter().any(|a| a == "*") {
        return Vec::new();
    }
    let has = |name: &str| files.iter().flat_map(|s| s.attributes.iter()).any(|a| a == name) || project.assembly_attributes.iter().any(|a| simple(a) == name);
    let generates = project.generate_assembly_info;
    let version = generates == Some(false) && !has("AssemblyVersion");
    let language = project.flags.has(ProjectFlag::HasResources) && !has("NeutralResourcesLanguage") && match generates {
        Some(true) => !project.flags.has(ProjectFlag::NeutralLanguage),
        other => other == Some(false),
    };
    [("CLSCompliant", !has("CLSCompliant")), ("ComVisible", !has("ComVisible")), ("AssemblyVersion", version), ("NeutralResourcesLanguage", language)]
        .into_iter()
        .filter(|(_, absent)| *absent)
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::ProjectFlags;

    fn project(generates: Option<bool>) -> ProjectSettings {
        ProjectSettings { generate_assembly_info: generates, ..ProjectSettings::default() }
    }

    fn source(path: &str, attributes: &[&str]) -> Source {
        Source { path: path.to_owned(), attributes: attributes.iter().map(|a| (*a).to_owned()).collect() }
    }

    #[test]
    fn the_report_goes_to_assembly_info_else_the_first_file() {
        let sources = [source("b.cs", &[]), source("Properties/AssemblyInfo.cs", &["ComVisible"]), source("a.cs", &[])];
        let found = gaps(&sources, &[project(Some(true))]);
        assert_eq!(found.keys().collect::<Vec<_>>(), ["Properties/AssemblyInfo.cs"]);
        assert_eq!(found["Properties/AssemblyInfo.cs"], ["CLSCompliant"]);
        let plain = gaps(&sources[..1], &[project(Some(true))]);
        assert_eq!(plain.keys().collect::<Vec<_>>(), ["b.cs"]);
    }

    #[test]
    fn what_the_build_generates_or_adds_is_not_missing_and_an_unknown_build_is_silent() {
        let all = ["CLSCompliant", "ComVisible", "AssemblyVersion", "NeutralResourcesLanguage"];
        let files = [source("a.cs", &all[..2])];
        assert!(gaps(&files, &[project(Some(false))]).values().next().is_some_and(|m| m == &["AssemblyVersion"]), "a classic project writes the version itself");
        assert!(gaps(&files, &[project(Some(true))]).is_empty());
        assert!(gaps(&files, &[project(None)]).is_empty());
        let resources = ProjectSettings { flags: ProjectFlags::default().with(ProjectFlag::HasResources, true), ..project(Some(true)) };
        assert_eq!(gaps(&files, std::slice::from_ref(&resources))["a.cs"], ["NeutralResourcesLanguage"]);
        let neutral = ProjectSettings { flags: resources.flags.with(ProjectFlag::NeutralLanguage, true), ..resources.clone() };
        assert!(gaps(&files, &[neutral]).is_empty());
        let added = ProjectSettings { assembly_attributes: vec!["System.Resources.NeutralResourcesLanguage".to_owned()], ..resources.clone() };
        assert!(gaps(&files, &[added]).is_empty());
        let computed = ProjectSettings { assembly_attributes: vec!["*".to_owned()], ..resources };
        assert!(gaps(&[source("a.cs", &[])], &[computed]).is_empty());
    }
}
