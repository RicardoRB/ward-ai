//! The modules of a Maven reactor: `groupId:artifactId` to the module path, and every POM read.

use crate::domain::dependency::InventoryError;
use crate::infrastructure::xml;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const POM: &str = "pom.xml";

#[derive(Debug, Default)]
pub struct MavenModules {
    /// Module paths by `groupId:artifactId`, in reactor order.
    pub paths: Vec<(String, String)>,
    pub poms: Vec<PathBuf>,
}

impl MavenModules {
    pub fn read(root: &Path) -> Result<MavenModules, InventoryError> {
        let mut modules = MavenModules::default();
        modules.visit(root, root, "", "")?;
        Ok(modules)
    }

    pub fn path_map(&self) -> BTreeMap<String, String> {
        self.paths.iter().cloned().collect()
    }

    fn visit(&mut self, root: &Path, dir: &Path, path: &str, inherited_group: &str) -> Result<(), InventoryError> {
        let pom = dir.join(POM);
        if !pom.is_file() || self.poms.contains(&pom) {
            return Ok(());
        }
        self.poms.push(pom.clone());
        let project = parse(root, &pom)?;
        let own = project.child_text("groupId");
        let parent_group = project.child("parent").map_or("", |parent| parent.child_text("groupId"));
        let group = [own, parent_group, inherited_group].into_iter().find(|name| !name.is_empty()).unwrap_or("");
        self.paths.push((format!("{group}:{}", project.child_text("artifactId")), path.to_owned()));
        let listed: Vec<String> =
            project.child("modules").map(|modules| modules.children_named("module").map(|m| m.text.trim().to_owned()).collect()).unwrap_or_default();
        for module in listed {
            let directory = module.strip_suffix("/pom.xml").unwrap_or(&module);
            self.visit(root, &normalize(&dir.join(directory)), &join(path, directory), group)?;
        }
        Ok(())
    }
}

fn parse(root: &Path, pom: &Path) -> Result<xml::Element, InventoryError> {
    let relative = pom.strip_prefix(root).unwrap_or(pom).to_string_lossy().replace('\\', "/");
    let unreadable = || InventoryError::new(&root.to_string_lossy(), &relative, "it is not a readable POM", "fix the POM so that Maven can read it");
    xml::parse(&std::fs::read_to_string(pom).map_err(|_| unreadable())?).map_err(|_| unreadable())
}

/// Resolves `.` and `..` without touching the file system, as `Path.normalize` does.
fn normalize(path: &Path) -> PathBuf {
    let mut parts: Vec<std::path::Component<'_>> = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if matches!(parts.last(), Some(std::path::Component::Normal(_))) => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.iter().collect()
}

fn join(first: &str, second: &str) -> String {
    if first.is_empty() { second.to_owned() } else { format!("{first}/{second}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn pom(group: &str, artifact: &str, modules: &[&str]) -> String {
        let listed: String = modules.iter().map(|m| format!("<module>{m}</module>")).collect();
        format!("<project><groupId>{group}</groupId><artifactId>{artifact}</artifactId><modules>{listed}</modules></project>")
    }

    #[test]
    fn reads_nested_modules_with_inherited_groups_and_pom_suffixes() {
        let dir = std::env::temp_dir().join(format!("ward-maven-modules-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::create_dir_all(dir.join("c")).unwrap();
        fs::write(dir.join("pom.xml"), pom("g", "root", &["a", "c/pom.xml", "missing"])).unwrap();
        fs::write(dir.join("a/pom.xml"), "<project><parent><groupId>pg</groupId></parent><artifactId>a</artifactId><modules><module>b</module><module>..</module></modules></project>").unwrap();
        fs::write(dir.join("a/b/pom.xml"), "<project><artifactId>b</artifactId></project>").unwrap();
        fs::write(dir.join("c/pom.xml"), pom("", "c", &[])).unwrap();
        let modules = MavenModules::read(&dir).unwrap();
        let paths: Vec<(&str, &str)> = modules.paths.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(paths, vec![("g:root", ""), ("pg:a", "a"), ("pg:b", "a/b"), ("g:c", "c")]);
        assert_eq!(modules.poms.len(), 4);
        fs::write(dir.join("c/pom.xml"), "<project>").unwrap();
        let error = MavenModules::read(&dir).unwrap_err();
        assert_eq!((error.subject.as_str(), error.reason.as_str()), ("c/pom.xml", "it is not a readable POM"));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    }
}
