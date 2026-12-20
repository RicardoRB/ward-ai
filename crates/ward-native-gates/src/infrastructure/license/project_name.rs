//! The root component name a build file gives its project: the `artifactId` of a POM, the
//! `rootProject.name` of Gradle settings, the `name` of `package.json`, `project.name` or
//! `tool.poetry.name` of `pyproject.toml`, `package.name` of `Cargo.toml`, the name of
//! `Package.swift`, or the first solution or project file of a .NET project.

use crate::domain::project::{BuildTool, Project, ProjectNameReader};
use crate::infrastructure::xml;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::fs;
use std::path::Path;

const DOTNET_EXTENSIONS: [&str; 3] = [".sln", ".slnx", ".csproj"];

#[derive(Default)]
pub struct BuildFileProjectName;

impl ProjectNameReader for BuildFileProjectName {
    fn read(&self, project: &Project) -> Option<String> {
        let root = project.root.as_path();
        match project.build_tool {
            BuildTool::Maven => maven(&root.join("pom.xml")),
            BuildTool::Gradle => gradle(root),
            BuildTool::Npm | BuildTool::Pnpm | BuildTool::Yarn | BuildTool::Bun => node(root),
            BuildTool::Uv | BuildTool::Poetry | BuildTool::Pip => python(root),
            BuildTool::Cargo => cargo(root),
            BuildTool::SwiftPm | BuildTool::Xcode => swift(root),
            BuildTool::Dotnet => dotnet(root),
        }
    }
}

fn filled(name: &str) -> Option<String> {
    (!name.trim().is_empty()).then(|| name.to_owned())
}

fn maven(pom: &Path) -> Option<String> {
    let root = xml::parse(&fs::read_to_string(pom).ok()?).ok()?;
    let name = root.child_text("artifactId");
    (!name.is_empty()).then(|| name.to_owned())
}

fn gradle(root: &Path) -> Option<String> {
    ["settings.gradle.kts", "settings.gradle"].iter().filter_map(|name| fs::read_to_string(root.join(name)).ok()).find_map(|settings| root_name(&settings))
}

/// The first `rootProject.name = "x"` (single or double quotes) of a settings file.
fn root_name(settings: &str) -> Option<String> {
    const KEY: &str = "rootProject.name";
    let mut rest = settings;
    while let Some(at) = rest.find(KEY) {
        rest = &rest[at + KEY.len()..];
        let value = rest.trim_start().strip_prefix('=').map(str::trim_start);
        let quoted = value.and_then(|text| text.strip_prefix(['"', '\'']));
        if let Some(name) = quoted.map(|text| text.chars().take_while(|c| *c != '"' && *c != '\'').collect::<String>()).filter(|name| !name.is_empty()) {
            return Some(name);
        }
    }
    None
}

fn node(root: &Path) -> Option<String> {
    let manifest: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join("package.json")).ok()?).ok()?;
    filled(manifest.get("name")?.as_str()?)
}

fn toml_text(root: &Path, file: &str, path: &[&str]) -> Option<String> {
    let table: toml::Table = fs::read_to_string(root.join(file)).ok()?.parse().ok()?;
    let mut value = table.get(*path.first()?)?;
    for key in &path[1..] {
        value = value.get(*key)?;
    }
    filled(value.as_str()?)
}

fn python(root: &Path) -> Option<String> {
    toml_text(root, "pyproject.toml", &["project", "name"]).or_else(|| toml_text(root, "pyproject.toml", &["tool", "poetry", "name"]))
}

/// A virtual workspace has no `package.name`.
fn cargo(root: &Path) -> Option<String> {
    toml_text(root, "Cargo.toml", &["package", "name"])
}

fn swift(root: &Path) -> Option<String> {
    let package = StdBuiltin::new(r#"Package\s*\(\s*name:\s*"([^"]+)""#);
    let text = fs::read_to_string(root.join("Package.swift")).ok()?;
    package.captures(&text).map(|found| found[1].to_owned())
}

fn dotnet(root: &Path) -> Option<String> {
    let mut names: Vec<String> = fs::read_dir(root).ok()?.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    DOTNET_EXTENSIONS.iter().find_map(|extension| names.iter().find_map(|name| name.strip_suffix(extension).map(str::to_owned)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(root: &Path, build_tool: BuildTool) -> Project {
        Project::new(PathBuf::from(root), build_tool, false)
    }

    fn temp(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ward-name-{label}-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn reads_the_artifact_id_and_the_gradle_root_name() {
        let root = temp("jvm");
        fs::write(root.join("pom.xml"), "<project><parent><artifactId>p</artifactId></parent><artifactId> app </artifactId></project>").unwrap();
        assert_eq!(BuildFileProjectName.read(&project(&root, BuildTool::Maven)).as_deref(), Some("app"));
        fs::write(root.join("pom.xml"), "<project><artifactId> </artifactId></project>").unwrap();
        assert_eq!(BuildFileProjectName.read(&project(&root, BuildTool::Maven)), None);
        assert_eq!(BuildFileProjectName.read(&project(&root, BuildTool::Gradle)), None);
        fs::write(root.join("settings.gradle"), "rootProject.name = 'lib'\n").unwrap();
        assert_eq!(BuildFileProjectName.read(&project(&root, BuildTool::Gradle)).as_deref(), Some("lib"));
        fs::write(root.join("settings.gradle"), "rootProject.name = \n rootProject.name=\"x\"").unwrap();
        assert_eq!(BuildFileProjectName.read(&project(&root, BuildTool::Gradle)).as_deref(), Some("x"));
        fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn reads_the_name_of_node_python_cargo_swift_and_dotnet_projects() {
        let root = temp("others");
        let name = |tool| BuildFileProjectName.read(&project(&root, tool));
        assert_eq!([name(BuildTool::Npm), name(BuildTool::Uv), name(BuildTool::Cargo), name(BuildTool::SwiftPm), name(BuildTool::Dotnet)], [None, None, None, None, None]);
        fs::write(root.join("package.json"), r#"{"name":"web"}"#).unwrap();
        fs::write(root.join("pyproject.toml"), "[tool.poetry]\nname = \"py\"\n").unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"crate\"\n").unwrap();
        fs::write(root.join("Package.swift"), "let package = Package(\n  name: \"Kit\",\n").unwrap();
        fs::write(root.join("B.csproj"), "").unwrap();
        fs::write(root.join("A.sln"), "").unwrap();
        assert_eq!([name(BuildTool::Pnpm), name(BuildTool::Poetry), name(BuildTool::Cargo), name(BuildTool::SwiftPm), name(BuildTool::Dotnet)].map(Option::unwrap), ["web", "py", "crate", "Kit", "A"]);
        fs::write(root.join("pyproject.toml"), "[project]\nname = \"pep\"\n").unwrap();
        assert_eq!(name(BuildTool::Pip).as_deref(), Some("pep"));
        assert_eq!(name(BuildTool::Xcode).as_deref(), Some("Kit"));
        fs::remove_dir_all(&root).expect("cleanup");
    }
}
