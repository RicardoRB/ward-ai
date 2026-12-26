//! The Maven project whose `pom.xml` is in a directory.

use super::jvm;
use crate::domain::paths;
use crate::domain::project::{BuildTool, Framework, Project};
use ward_native_gates::infrastructure::xml::{self, Element};
use std::fs;
use std::path::{Path, PathBuf};

const POM: &str = "pom.xml";

/// The POM as an element tree; none when it is missing or not well formed, or declares a DOCTYPE,
/// which 0.12.x refuses to parse.
fn pom(dir: &Path) -> Option<Element> {
    xml::parse(&fs::read_to_string(dir.join(POM)).ok()?).ok()
}

pub fn project_at(dir: &Path) -> Project {
    let languages = jvm::source_languages(dir);
    let group_ids: Vec<String> = pom(dir).map(|root| descendants(&root, "groupId", None)).unwrap_or_default();
    Project {
        framework: jvm::framework_of_group_ids(&group_ids),
        wrapper: dir.join("mvnw").is_file(),
        languages: languages.clone(),
        ..Project::new(dir.to_path_buf(), jvm::primary(&languages), BuildTool::Maven, Framework::None)
    }
}

/// The source folders of the module in `dir` as its POM, or else the one in `root`, declares them:
/// Maven's default for a folder that neither names or that a property gives.
pub fn source_folders(root: &Path, dir: &Path) -> [PathBuf; 2] {
    let declared = |at: &Path, name: &str| {
        let folder = pom(at)?.child("build")?.child(name)?.text.trim().to_owned();
        (!folder.is_empty() && !folder.contains('$')).then_some(folder)
    };
    [("sourceDirectory", "src/main/java"), ("testSourceDirectory", "src/test/java")]
        .map(|(name, default)| dir.join(declared(dir, name).or_else(|| declared(root, name)).unwrap_or_else(|| default.to_owned())))
}

/// The module directories the POM in `dir` lists in a `<modules>` element, profiles included.
pub fn modules(dir: &Path) -> Vec<PathBuf> {
    let Some(root) = pom(dir) else {
        return Vec::new();
    };
    descendants(&root, "module", Some("modules"))
        .into_iter()
        .map(|module| {
            let directory = module.strip_suffix("/pom.xml").unwrap_or(&module);
            paths::normalize(&dir.join(directory))
        })
        .collect()
}

/// The root and every module below it, recursively, that has a `pom.xml`.
pub fn declared_modules(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![root.to_path_buf()];
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for module in modules(&dir).into_iter().filter(|module| module.join(POM).is_file()) {
            if !found.contains(&module) {
                found.push(module.clone());
                pending.push(module);
            }
        }
    }
    found
}

/// The trimmed text of every element called `name` below `element`, optionally only those whose
/// parent is called `parent`.
fn descendants(element: &Element, name: &str, parent: Option<&str>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for child in &element.children {
        if child.name == name && parent.is_none_or(|expected| element.name == expected) {
            found.push(child.text.trim().to_owned());
        }
        found.extend(descendants(child, name, parent));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(label: &str, pom: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-maven-{label}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(POM), pom).unwrap();
        dir
    }

    #[test]
    fn a_malformed_pom_gives_no_group_ids_and_no_modules() {
        let broken = "<project><groupId>io.quarkus</groupId><modules><module>a</module></project>";
        let dir = dir_with("broken", broken);
        assert_eq!((project_at(&dir).framework, modules(&dir)), (Framework::None, Vec::new()));
        let doctype = dir_with("doctype", "<!DOCTYPE x><project><groupId>io.quarkus</groupId></project>");
        assert_eq!(project_at(&doctype).framework, Framework::None);
        let fine = dir_with("fine", "<project><!-- x --><groupId>io.quarkus</groupId><modules><module>a</module></modules></project>");
        assert_eq!((project_at(&fine).framework, modules(&fine)), (Framework::Quarkus, vec![fine.join("a")]));
        for path in [dir, doctype, fine] {
            fs::remove_dir_all(path).unwrap();
        }
    }
}
