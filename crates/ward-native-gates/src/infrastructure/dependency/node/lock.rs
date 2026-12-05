//! What a lockfile says: every locked package with its release flag and requirements, and how a
//! member's declared name and range resolve to one of them.

use crate::domain::dependency::{Ecosystem, PackageId};
pub use crate::infrastructure::dependency::locked::{Collector, Locked};
use std::collections::HashMap;

/// Resolves `(member path, name, range)` to the locked package; `None` when the lockfile has none.
pub type NodeDirects = Box<dyn Fn(&str, &str, &str) -> Option<PackageId>>;

pub struct NodeLock {
    pub packages: HashMap<PackageId, Locked>,
    pub directs: NodeDirects,
}

pub fn npm_id(name: &str, version: &str) -> PackageId {
    PackageId::new(Ecosystem::Npm, name, version)
}

/// A resolved URL that points into a registry (`.../-/...tgz`), not a git or file source.
pub fn registry_tarball(resolved: &str) -> bool {
    resolved.starts_with("http") && resolved.contains("/-/")
}
