//! The dependency inventory: packages of a project, per module, with scope and requirers.

use std::collections::BTreeSet;
use std::fmt;

/// Declaration order is the order of the 0.12.x enum, which sorts packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ecosystem {
    Maven,
    Npm,
    PyPi,
    SwiftUrl,
    CratesIo,
    NuGet,
}

impl Ecosystem {
    pub fn osv_name(self) -> &'static str {
        match self {
            Ecosystem::Maven => "Maven",
            Ecosystem::Npm => "npm",
            Ecosystem::PyPi => "PyPI",
            Ecosystem::SwiftUrl => "SwiftURL",
            Ecosystem::CratesIo => "crates.io",
            Ecosystem::NuGet => "NuGet",
        }
    }

    pub fn purl_type(self) -> &'static str {
        match self {
            Ecosystem::Maven => "maven",
            Ecosystem::Npm => "npm",
            Ecosystem::PyPi => "pypi",
            Ecosystem::SwiftUrl => "swift",
            Ecosystem::CratesIo => "cargo",
            Ecosystem::NuGet => "nuget",
        }
    }
}

/// RUNTIME is the widest scope: a package reached by two paths keeps the wider one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DependencyScope {
    Runtime,
    Provided,
    Test,
    Development,
}

impl DependencyScope {
    pub fn widest(first: DependencyScope, second: DependencyScope) -> DependencyScope {
        first.min(second)
    }

    /// The lower-case name that `scopes = [...]` and the inventory files use.
    pub fn name(self) -> &'static str {
        match self {
            DependencyScope::Runtime => "runtime",
            DependencyScope::Provided => "provided",
            DependencyScope::Test => "test",
            DependencyScope::Development => "development",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyRelation {
    Direct,
    Transitive,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageId {
    pub ecosystem: Ecosystem,
    pub name: String,
    pub version: String,
}

impl PackageId {
    /// A package needs a name and an exact version.
    pub fn new(ecosystem: Ecosystem, name: &str, version: &str) -> PackageId {
        assert!(!name.trim().is_empty() && !version.trim().is_empty(), "A package needs a name and an exact version");
        PackageId { ecosystem, name: name.to_owned(), version: version.to_owned() }
    }

    pub fn key(&self) -> String {
        format!("{}:{}", self.ecosystem.purl_type(), self.name)
    }

    pub fn purl(&self) -> String {
        format!("pkg:{}/{}@{}", self.ecosystem.purl_type(), self.purl_name(), encode(&self.version))
    }

    fn purl_name(&self) -> String {
        match self.ecosystem {
            Ecosystem::Maven => self.name.replace(':', "/"),
            Ecosystem::Npm => encode_segments(&self.name),
            _ => self.name.clone(),
        }
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.ecosystem.purl_type(), self.name, self.version)
    }
}

fn encode_segments(name: &str) -> String {
    match name.split_once('/') {
        None => encode(name),
        Some((scope, rest)) => format!("{}/{}", encode(scope), encode(rest)),
    }
}

/// Percent-encodes every byte but the unreserved characters, as the Package URL specification says.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestedVersion {
    pub requester: String,
    pub version: String,
    pub premanaged: String,
}

impl RequestedVersion {
    pub fn new(requester: &str, version: &str, premanaged: &str) -> RequestedVersion {
        RequestedVersion { requester: requester.to_owned(), version: version.to_owned(), premanaged: premanaged.to_owned() }
    }

    /// The version as the requester wrote it, before dependency management.
    pub fn written(&self) -> &str {
        if self.premanaged.is_empty() { &self.version } else { &self.premanaged }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub id: PackageId,
    pub relation: DependencyRelation,
    pub scope: DependencyScope,
    pub released: bool,
    pub source: String,
    pub declared_in: String,
    pub required_by: BTreeSet<PackageId>,
    pub requested: BTreeSet<RequestedVersion>,
    pub configurations: BTreeSet<String>,
    pub line: usize,
}

impl Dependency {
    pub fn direct(&self) -> bool {
        self.relation == DependencyRelation::Direct
    }

    pub fn purl(&self) -> String {
        self.id.purl()
    }
}

/// The packages of one module, sorted by package; a package occurs once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDependencies {
    pub module_path: String,
    pub dependencies: Vec<Dependency>,
}

impl ModuleDependencies {
    pub fn new(module_path: &str, mut dependencies: Vec<Dependency>) -> ModuleDependencies {
        dependencies.sort_by(|a, b| a.id.cmp(&b.id));
        assert!(dependencies.windows(2).all(|pair| pair[0].id != pair[1].id), "Duplicate dependency in module '{module_path}'");
        ModuleDependencies { module_path: module_path.to_owned(), dependencies }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyInventory {
    pub modules: Vec<ModuleDependencies>,
}

impl DependencyInventory {
    pub fn new(mut modules: Vec<ModuleDependencies>) -> DependencyInventory {
        modules.sort_by(|a, b| a.module_path.cmp(&b.module_path));
        DependencyInventory { modules }
    }

    pub fn distinct(&self) -> BTreeSet<PackageId> {
        self.modules.iter().flat_map(|module| module.dependencies.iter().map(|entry| entry.id.clone())).collect()
    }

    pub fn entry_count(&self) -> usize {
        self.modules.iter().map(|module| module.dependencies.len()).sum()
    }
}

/// An inventory that cannot be produced: never an empty result. The message names the project,
/// what failed, why and the fix, as the 0.12.x error does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryError {
    pub project: String,
    pub subject: String,
    pub reason: String,
    pub fix: String,
}

impl InventoryError {
    pub fn new(project: &str, subject: &str, reason: &str, fix: &str) -> InventoryError {
        InventoryError { project: project.to_owned(), subject: subject.to_owned(), reason: reason.to_owned(), fix: fix.to_owned() }
    }
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cannot read the dependencies of {}: {}: {}. Fix: {}", self.project, self.subject, self.reason, self.fix)
    }
}

impl std::error::Error for InventoryError {}

/// Reads the inventory of a project from its build tool or lockfiles.
pub trait DependencySource {
    fn read(&self, project: &super::project::Project) -> Result<DependencyInventory, InventoryError>;
}
