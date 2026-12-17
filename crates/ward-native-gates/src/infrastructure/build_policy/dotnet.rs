//! Reads the NuGet package declarations of `.csproj`, `.fsproj` and `.vbproj` files and of
//! `Directory.Packages.props` and `Directory.Build.props`. The files are read lexically: a
//! `PackageReference` or `PackageVersion` with a literal version is a declaration, and a version
//! that uses an MSBuild property is marked undeterminable.

use super::paths;
use crate::domain::build_policy::{BuildEcosystem, BuildFileError, BuildModel, BuildModelReader, Declaration, DeclarationKind, Flag};
use regex::Regex;
use std::path::Path;

const SHARED: [&str; 2] = ["Directory.Packages.props", "Directory.Build.props"];
const PROJECT_SUFFIXES: [&str; 3] = [".csproj", ".fsproj", ".vbproj"];
const SOLUTION_SUFFIXES: [&str; 2] = [".sln", ".slnx"];
const LOCKFILE: &str = "packages.lock.json";
const ELEMENTS: [&str; 2] = ["PackageReference", "PackageVersion"];

pub struct DotnetBuildReader;

fn files(root: &Path, dir: &str, suffixes: &[&str]) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join(dir)) else { return Vec::new() };
    let mut found: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| suffixes.iter().any(|suffix| name.ends_with(suffix)))
        .collect();
    found.sort();
    found
}

/// The comments with every character but the line breaks blanked, so lines keep their numbers.
fn blank_comments(text: &str) -> String {
    let Ok(comment) = Regex::new(r"(?s)<!--.*?-->") else { return text.to_owned() };
    comment
        .replace_all(text, |found: &regex::Captures<'_>| found[0].chars().map(|c| if c == '\n' { '\n' } else { ' ' }).collect::<String>())
        .into_owned()
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let pattern = Regex::new(&format!(r#"\b{name}\s*=\s*(?:"([^"]*)"|'([^']*)')"#)).ok()?;
    let found = pattern.captures(tag)?;
    Some(found.get(1).or_else(|| found.get(2)).map_or("", |value| value.as_str()).trim().to_owned())
}

/// What Java's `String.valueOf` gives for an absent condition.
fn condition(tag: &str) -> String {
    attribute(tag, "Condition").unwrap_or_else(|| "null".to_owned())
}

/// The condition of the nearest `ItemGroup` before `index`.
fn group(text: &str, index: usize) -> String {
    let limit = (index + "<ItemGroup".len()).min(text.len());
    let Some(open) = text.get(..limit).and_then(|head| head.rfind("<ItemGroup")) else { return String::new() };
    match text[open..].find('>') {
        Some(close) => condition(&text[open..open + close]),
        None => String::new(),
    }
}

fn version(attributes: &str, body: Option<&str>) -> Option<String> {
    attribute(attributes, "Version").or_else(|| {
        let child = Regex::new(r"<Version>\s*([^<]*?)\s*</Version>").ok()?;
        child.captures(body?).map(|found| found[1].to_owned())
    })
}

fn flag(version: Option<&str>, locked: bool) -> Flag {
    if version.is_some_and(|text| text.contains("$(")) {
        Flag::Undeterminable
    } else if locked {
        Flag::Locked
    } else {
        Flag::None
    }
}

fn declarations(raw: &str, file: &str, locked: bool) -> Vec<Declaration> {
    let text = blank_comments(raw);
    let mut found = Vec::new();
    for element in ELEMENTS {
        let Ok(pattern) = Regex::new(&format!(r"(?s)<{element}\b([^>]*?)(?:/>|>(.*?)</{element}\s*>)")) else { continue };
        for matched in pattern.captures_iter(&text) {
            let attributes = matched.get(1).map_or("", |group| group.as_str());
            let Some(name) = attribute(attributes, "Include") else { continue };
            let start = matched.get(0).map_or(0, |whole| whole.start());
            let found_version = version(attributes, matched.get(2).map(|body| body.as_str()));
            found.push((
                start,
                Declaration {
                    ecosystem: BuildEcosystem::Dotnet,
                    kind: DeclarationKind::Dependency,
                    section: element.to_owned(),
                    identity: format!("{}\n{}\n{}", name.to_lowercase(), condition(attributes), group(&text, start)),
                    name,
                    flag: flag(found_version.as_deref(), locked),
                    version: found_version,
                    file: file.to_owned(),
                    line: paths::line_at(&text, start),
                },
            ));
        }
    }
    found.sort_by_key(|(start, _)| *start);
    found.into_iter().map(|(_, declaration)| declaration).collect()
}

/// The member directory of a project file the solution names, when it is below the root.
fn member(root: &Path, dir: &str, project: &str) -> Option<String> {
    let file = paths::normalize(&root.join(dir).join(project));
    let parent = file.parent()?;
    if !parent.starts_with(paths::normalize(root)) || !file.is_file() {
        return None;
    }
    let relative = parent.strip_prefix(paths::normalize(root)).ok()?.to_string_lossy().replace('\\', "/");
    (relative != dir).then_some(relative)
}

impl BuildModelReader for DotnetBuildReader {
    fn modules(&self, root: &Path, dir: &str) -> Result<Vec<String>, BuildFileError> {
        let Ok(path) = Regex::new(r#"["']([^"']+\.(?:cs|fs|vb)proj)["']"#) else { return Ok(Vec::new()) };
        let mut members: Vec<String> = Vec::new();
        for solution in files(root, dir, &SOLUTION_SUFFIXES) {
            let text = paths::read(&paths::file(root, dir, &solution), &paths::relative(dir, &solution))?;
            for found in path.captures_iter(&text) {
                if let Some(directory) = member(root, dir, &found[1].replace('\\', "/")).filter(|candidate| !members.contains(candidate)) {
                    members.push(directory);
                }
            }
        }
        Ok(members)
    }

    fn read(&self, root: &Path, dir: &str) -> Result<BuildModel, BuildFileError> {
        let locked = paths::file(root, dir, LOCKFILE).is_file();
        let mut names = files(root, dir, &PROJECT_SUFFIXES);
        names.extend(SHARED.iter().filter(|name| paths::file(root, dir, name).is_file()).map(|name| (*name).to_owned()));
        let mut found = Vec::new();
        for name in names {
            let shown = paths::relative(dir, &name);
            log::debug!("event=build-policy-read-dotnet file={shown}");
            found.extend(declarations(&paths::read(&paths::file(root, dir, &name), &shown)?, &shown, locked));
        }
        Ok(BuildModel { declarations: found, ..BuildModel::default() })
    }
}
