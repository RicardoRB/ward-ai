//! The root component name of a JVM project: the `artifactId` of its POM, or the
//! `rootProject.name` of its Gradle settings.

use crate::domain::project::{BuildTool, Project, ProjectNameReader};
use crate::infrastructure::xml;
use std::fs;
use std::path::Path;

#[derive(Default)]
pub struct JvmProjectName;

impl ProjectNameReader for JvmProjectName {
    fn read(&self, project: &Project) -> Option<String> {
        match project.build_tool {
            BuildTool::Maven => maven(&project.root.join("pom.xml")),
            BuildTool::Gradle => gradle(&project.root),
            _ => None,
        }
    }
}

fn maven(pom: &Path) -> Option<String> {
    let root = xml::parse(&fs::read_to_string(pom).ok()?).ok()?;
    Some(root.child_text("artifactId").to_owned()).filter(|name| !name.is_empty())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(root: &Path, build_tool: BuildTool) -> Project {
        Project { root: PathBuf::from(root), build_tool, wrapper: false }
    }

    #[test]
    fn reads_the_artifact_id_and_the_gradle_root_name() {
        let root = std::env::temp_dir().join(format!("ward-name-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("pom.xml"), "<project><parent><artifactId>p</artifactId></parent><artifactId> app </artifactId></project>").unwrap();
        assert_eq!(JvmProjectName.read(&project(&root, BuildTool::Maven)).as_deref(), Some("app"));
        fs::write(root.join("pom.xml"), "<project><artifactId> </artifactId></project>").unwrap();
        assert_eq!(JvmProjectName.read(&project(&root, BuildTool::Maven)), None);
        assert_eq!(JvmProjectName.read(&project(&root, BuildTool::Gradle)), None);
        fs::write(root.join("settings.gradle"), "rootProject.name = 'lib'\n").unwrap();
        assert_eq!(JvmProjectName.read(&project(&root, BuildTool::Gradle)).as_deref(), Some("lib"));
        fs::write(root.join("settings.gradle"), "rootProject.name = \n rootProject.name=\"x\"").unwrap();
        assert_eq!(JvmProjectName.read(&project(&root, BuildTool::Gradle)).as_deref(), Some("x"));
        let _ = fs::remove_dir_all(&root);
    }
}
