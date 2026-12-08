//! Builders and fakes of the unit tests.

use super::dependency::{
    Dependency, DependencyInventory, DependencyRelation, DependencyScope, DependencySource, Ecosystem, InventoryError,
    ModuleDependencies, PackageId,
};
pub(crate) use super::license::FakeCatalog;
use super::license::{DeclaredLicense, LicenseLookup, LicenseMetadata, Reason};
use super::project::{BuildTool, Project};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

pub fn project() -> Project {
    Project::new(PathBuf::from("/work/demo"), BuildTool::Maven, false)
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

pub fn licenses(readers: FakeLicenses) -> HashMap<Ecosystem, Box<dyn LicenseMetadata>> {
    HashMap::from([(Ecosystem::Maven, Box::new(readers) as Box<dyn LicenseMetadata>)])
}
