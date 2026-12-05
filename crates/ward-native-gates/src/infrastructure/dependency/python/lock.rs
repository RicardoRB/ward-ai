//! What `uv.lock` and `poetry.lock` say, in one shape: the locked packages and, per project name,
//! how each declared package resolves.

use crate::domain::dependency::{Ecosystem, PackageId};
use crate::infrastructure::dependency::locked::Locked;
use std::collections::HashMap;

/// The locked packages a declared name stands for; `member` when the lockfile lists a workspace
/// member (the member is then not a package of its own, its scope passes to what it requires).
#[derive(Debug, Clone)]
pub struct Resolved {
    pub ids: Vec<PackageId>,
    pub member: bool,
}

#[derive(Debug)]
pub struct PythonLock {
    pub packages: HashMap<PackageId, Locked>,
    /// Per member name (`""` for poetry), declared package name to what it resolves to.
    pub directs: HashMap<String, HashMap<String, Resolved>>,
}

pub fn pypi(name: &str, version: &str) -> PackageId {
    PackageId::new(Ecosystem::PyPi, name, version)
}
