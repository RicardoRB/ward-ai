//! What a lockfile says: every locked package with its release flag and requirements, and how a
//! member's declared name and range resolve to one of them.

use crate::domain::dependency::{Ecosystem, PackageId};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone)]
pub struct Locked {
    pub released: bool,
    pub requires: BTreeSet<PackageId>,
}

/// Resolves `(member path, name, range)` to the locked package; `None` when the lockfile has none.
pub type NodeDirects = Box<dyn Fn(&str, &str, &str) -> Option<PackageId>>;

pub struct NodeLock {
    pub packages: HashMap<PackageId, Locked>,
    pub directs: NodeDirects,
}

/// Merges the sightings of a package: released only when every sighting was, requirements joined.
#[derive(Default)]
pub struct Collector {
    released: HashMap<PackageId, bool>,
    requires: HashMap<PackageId, BTreeSet<PackageId>>,
}

impl Collector {
    pub fn add(&mut self, id: PackageId, released: bool, required: BTreeSet<PackageId>) {
        let flag = self.released.entry(id.clone()).or_insert(true);
        *flag = *flag && released;
        self.requires.entry(id).or_default().extend(required);
    }

    pub fn packages(self) -> HashMap<PackageId, Locked> {
        let mut requires = self.requires;
        self.released
            .into_iter()
            .map(|(id, released)| {
                let required = requires.remove(&id).unwrap_or_default();
                (id, Locked { released, requires: required })
            })
            .collect()
    }
}

pub fn npm_id(name: &str, version: &str) -> PackageId {
    PackageId::new(Ecosystem::Npm, name, version)
}

/// A resolved URL that points into a registry (`.../-/...tgz`), not a git or file source.
pub fn registry_tarball(resolved: &str) -> bool {
    resolved.starts_with("http") && resolved.contains("/-/")
}
