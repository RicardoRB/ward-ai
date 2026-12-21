//! The license a Maven package declares in its POM, found in the local Maven repository, the
//! Gradle cache or the module's own POM, following the `<parent>` chain.

use crate::domain::dependency::Dependency;
use crate::domain::license::{DeclaredEntry, DeclaredLicense, LicenseLookup, LicenseMetadata, Reason};
use crate::domain::project::Project;
use crate::infrastructure::xml::{self, Element};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_PARENTS: usize = 10;
const POM_SUFFIX: &str = ".pom";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Coordinates {
    group: String,
    artifact: String,
    version: String,
}

impl std::fmt::Display for Coordinates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.group, self.artifact, self.version)
    }
}

struct PomDocument {
    project: Element,
}

impl PomDocument {
    fn parse(file: &Path) -> Option<PomDocument> {
        fs::read_to_string(file).ok().and_then(|content| xml::parse(&content).ok()).map(|project| PomDocument { project })
    }

    fn artifact_id(&self) -> &str {
        self.project.child_text("artifactId")
    }

    fn version(&self) -> String {
        let own = self.project.child_text("version");
        if own.is_empty() { self.parent().map(|parent| parent.version).unwrap_or_default() } else { own.to_owned() }
    }

    fn licenses(&self) -> Vec<DeclaredEntry> {
        self.project
            .children_named("licenses")
            .flat_map(|licenses| licenses.children_named("license"))
            .map(|license| DeclaredEntry::new(license.child_text("name"), license.child_text("url")))
            .filter(|entry| !entry.name.is_empty() || !entry.url.is_empty())
            .collect()
    }

    fn parent(&self) -> Option<Coordinates> {
        let parent = self.project.child("parent")?;
        let coordinates = Coordinates {
            group: parent.child_text("groupId").to_owned(),
            artifact: parent.child_text("artifactId").to_owned(),
            version: parent.child_text("version").to_owned(),
        };
        (!coordinates.group.is_empty() && !coordinates.artifact.is_empty() && !coordinates.version.is_empty()).then_some(coordinates)
    }
}

pub struct PomLicenseMetadata {
    maven_repository: PathBuf,
    gradle_cache: PathBuf,
}

impl PomLicenseMetadata {
    pub fn new(maven_repository: PathBuf, gradle_cache: PathBuf) -> PomLicenseMetadata {
        PomLicenseMetadata { maven_repository, gradle_cache }
    }

    fn inherit(&self, coordinates: &Coordinates, seen: &mut HashSet<Coordinates>, depth: usize, member: &Path) -> LicenseLookup {
        if depth > MAX_PARENTS || !seen.insert(coordinates.clone()) {
            return LicenseLookup::missing(Reason::NoLicenseDeclared, "the parent POM chain is too deep or cyclic");
        }
        let Some(pom) = self.find(coordinates, member) else {
            let detail = format!("POM of {coordinates} is in neither the local Maven repository nor the Gradle cache");
            return LicenseLookup::missing(Reason::NotInstalled, &detail);
        };
        let licenses = pom.licenses();
        if !licenses.is_empty() {
            return LicenseLookup::found(DeclaredLicense::new(licenses), "pom");
        }
        match pom.parent() {
            Some(parent) => self.inherit(&parent, seen, depth + 1, member),
            None => LicenseLookup::missing(Reason::NoLicenseDeclared, "the POM declares no license"),
        }
    }

    fn find(&self, coordinates: &Coordinates, member: &Path) -> Option<PomDocument> {
        let file = self
            .maven_repository
            .join(coordinates.group.replace('.', "/"))
            .join(&coordinates.artifact)
            .join(&coordinates.version)
            .join(format!("{}-{}{POM_SUFFIX}", coordinates.artifact, coordinates.version));
        let local = if file.is_file() { PomDocument::parse(&file) } else { None };
        local.or_else(|| self.gradle_pom(coordinates)).or_else(|| own_pom(coordinates, member))
    }

    /// The first POM, in path order, within two levels of the module directory of the cache.
    fn gradle_pom(&self, coordinates: &Coordinates) -> Option<PomDocument> {
        let directory = self.gradle_cache.join(&coordinates.group).join(&coordinates.artifact).join(&coordinates.version);
        let mut found = Vec::new();
        collect_poms(&directory, 2, &mut found);
        found.sort();
        found.first().and_then(|path| PomDocument::parse(path))
    }
}

fn collect_poms(directory: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && depth > 1 {
            collect_poms(&path, depth - 1, found);
        } else if path.is_file() && path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(POM_SUFFIX)) {
            found.push(path);
        }
    }
}

fn own_pom(coordinates: &Coordinates, member: &Path) -> Option<PomDocument> {
    let file = member.join("pom.xml");
    if !file.is_file() {
        return None;
    }
    PomDocument::parse(&file).filter(|pom| pom.artifact_id() == coordinates.artifact && pom.version() == coordinates.version)
}

impl LicenseMetadata for PomLicenseMetadata {
    fn lookup(&self, project: &Project, module_path: &str, dependency: &Dependency) -> LicenseLookup {
        let (group, artifact) = dependency.id.name.split_once(':').unwrap_or(("", &dependency.id.name));
        let start = Coordinates { group: group.to_owned(), artifact: artifact.to_owned(), version: dependency.id.version.clone() };
        self.inherit(&start, &mut HashSet::new(), 0, &project.root.join(module_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyRelation, DependencyScope, Ecosystem, PackageId};
    use crate::domain::project::BuildTool;
    use std::collections::BTreeSet;

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn dependency(name: &str, version: &str) -> Dependency {
        Dependency {
            id: PackageId::new(Ecosystem::Maven, name, version),
            relation: DependencyRelation::Direct,
            scope: DependencyScope::Runtime,
            released: true,
            source: "pom.xml".to_owned(),
            declared_in: String::new(),
            required_by: BTreeSet::new(),
            requested: BTreeSet::new(),
            configurations: BTreeSet::new(),
            line: 0,
        }
    }

    fn lookup(root: &Path, name: &str, version: &str) -> LicenseLookup {
        let reader = PomLicenseMetadata::new(root.join("m2"), root.join("gradle"));
        let project = Project::new(root.join("project"), BuildTool::Maven, false);
        reader.lookup(&project, "", &dependency(name, version))
    }

    #[test]
    fn follows_the_parent_chain_and_reads_the_gradle_cache_and_the_own_pom() {
        let root = std::env::temp_dir().join(format!("ward-pom-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        write(&root.join("m2/g/a/1/a-1.pom"), "<project><parent><groupId>g</groupId><artifactId>p</artifactId><version>1</version></parent></project>");
        write(&root.join("m2/g/p/1/p-1.pom"), "<project xmlns=\"http://maven.apache.org/POM/4.0.0\"><licenses><license><name> MIT </name><url>u</url></license><license/></licenses></project>");
        let found = lookup(&root, "g:a", "1");
        assert_eq!(found.license.unwrap().entries, vec![DeclaredEntry::new("MIT", "u")]);
        write(&root.join("gradle/g/b/1/hash/b-1.pom"), "<project><licenses><license><name>ISC</name></license></licenses></project>");
        assert_eq!(lookup(&root, "g:b", "1").license.unwrap().describe(), "ISC");
        write(&root.join("project/pom.xml"), "<project><parent><groupId>g</groupId><artifactId>x</artifactId><version>9</version></parent><artifactId>own</artifactId><licenses><license><name>Zlib</name></license></licenses></project>");
        assert_eq!(lookup(&root, "g:own", "9").license.unwrap().describe(), "Zlib");
        fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn says_why_no_license_was_found() {
        let root = std::env::temp_dir().join(format!("ward-pom-missing-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        let missing = lookup(&root, "g:none", "1");
        assert_eq!(missing.reason, Some(Reason::NotInstalled));
        assert_eq!(missing.detail, "POM of g:none:1 is in neither the local Maven repository nor the Gradle cache");
        write(&root.join("m2/g/bare/1/bare-1.pom"), "<project/>");
        assert_eq!(lookup(&root, "g:bare", "1").detail, "the POM declares no license");
        write(&root.join("m2/g/loop/1/loop-1.pom"), "<project><parent><groupId>g</groupId><artifactId>loop</artifactId><version>1</version></parent></project>");
        assert_eq!(lookup(&root, "g:loop", "1").detail, "the parent POM chain is too deep or cyclic");
        fs::remove_dir_all(&root).expect("cleanup");
    }
}
