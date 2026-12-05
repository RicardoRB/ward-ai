//! What a lockfile says about a package: its release flag and its requirements.

use crate::domain::dependency::PackageId;
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone)]
pub struct Locked {
    pub released: bool,
    pub requires: BTreeSet<PackageId>,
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
