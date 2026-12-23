//! What the `dependency-trust` gate asks the package registries.

pub mod declaration;

use super::dependency::Ecosystem;
use super::vulnerability::instant::Instant;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A registry could not be asked: no network, a timeout, or an answer that is not understood. The
/// message names the registry and never a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryUnavailable(pub String);

/// The public registry of each ecosystem. The scan asks about several packages at the same time.
pub trait PackageRegistries: Sync {
    /// Why the registry cannot answer for `name`, such as a Git host whose tag dates Ward does not read.
    fn unsupported(&self, ecosystem: Ecosystem, name: &str) -> Option<&'static str>;

    /// When each of `versions` was published, without those the registry gives no date for; `None`
    /// when the registry does not know `name`.
    fn releases(&self, ecosystem: Ecosystem, name: &str, versions: &BTreeSet<String>) -> Result<Option<BTreeMap<String, Instant>>, RegistryUnavailable>;
}

/// The text of the manifests that declare packages.
pub trait ManifestTexts {
    fn read(&self, root: &Path, file: &str) -> Option<String>;
}
