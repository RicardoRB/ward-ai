//! Builders and fakes of the unit tests.

use super::dependency::{
    Dependency, DependencyInventory, DependencyRelation, DependencyScope, DependencySource, Ecosystem, InventoryError,
    ModuleDependencies, PackageId,
};
use super::license::{DeclaredLicense, LicenseCatalog, LicenseLookup, LicenseMetadata, Reason};
use super::project::{BuildTool, Project};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

pub fn project() -> Project {
    Project { root: PathBuf::from("/work/demo"), build_tool: BuildTool::Maven, wrapper: false }
}

pub fn dependency(ecosystem: Ecosystem, name: &str, version: &str, scope: DependencyScope, direct: bool) -> Dependency {
    Dependency {
        id: PackageId::new(ecosystem, name, version),
        relation: if direct { DependencyRelation::Direct } else { DependencyRelation::Transitive },
        scope,
        released: true,
        source: "pom.xml".to_owned(),
        declared_in: if direct { "app/pom.xml".to_owned() } else { String::new() },
        required_by: BTreeSet::new(),
        requested: BTreeSet::new(),
        configurations: BTreeSet::new(),
        line: 0,
    }
}

/// A source that returns one inventory, or fails.
pub struct FakeSource(pub Result<DependencyInventory, InventoryError>);

impl FakeSource {
    pub fn of(dependencies: Vec<Dependency>) -> FakeSource {
        FakeSource(Ok(DependencyInventory::new(vec![ModuleDependencies::new("", dependencies)])))
    }
}

impl DependencySource for FakeSource {
    fn read(&self, _: &Project) -> Result<DependencyInventory, InventoryError> {
        self.0.clone()
    }
}

/// Reads the license of a package from a table by package name; a name that is not in it is
/// reported as not installed.
pub struct FakeLicenses(pub HashMap<String, LicenseLookup>);

impl FakeLicenses {
    pub fn with(entries: &[(&str, &str)]) -> FakeLicenses {
        FakeLicenses(entries.iter().map(|(name, license)| ((*name).to_owned(), LicenseLookup::found(DeclaredLicense::of(license), "fake"))).collect())
    }
}

impl LicenseMetadata for FakeLicenses {
    fn lookup(&self, _: &Project, _: &str, dependency: &Dependency) -> LicenseLookup {
        self.0.get(&dependency.id.name).cloned().unwrap_or_else(|| LicenseLookup::missing(Reason::NotInstalled, "nothing installed"))
    }
}

/// A catalog of three licenses, an alias and a deprecated id.
pub struct FakeCatalog;

impl LicenseCatalog for FakeCatalog {
    fn id(&self, id: &str) -> Option<String> {
        ["Apache-2.0", "MIT", "GPL-3.0-only", "GPL-2.0-only", "Classpath-exception-2.0"]
            .iter()
            .find(|known| known.eq_ignore_ascii_case(id.trim()))
            .map(|known| (*known).to_owned())
            .or_else(|| id.eq_ignore_ascii_case("GPL-2.0").then(|| "GPL-2.0-only".to_owned()))
    }

    fn alias(&self, name_or_url: &str) -> Option<String> {
        match name_or_url.to_lowercase().as_str() {
            "the apache software license, version 2.0" | "https://www.apache.org/licenses/license-2.0" => Some("Apache-2.0".to_owned()),
            _ => None,
        }
    }

    fn classifier(&self, _: &str) -> Option<String> {
        None
    }
}

pub fn licenses(readers: FakeLicenses) -> HashMap<Ecosystem, Box<dyn LicenseMetadata>> {
    HashMap::from([(Ecosystem::Maven, Box::new(readers) as Box<dyn LicenseMetadata>)])
}
