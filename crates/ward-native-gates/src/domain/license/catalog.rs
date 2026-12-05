//! The SPDX data the normalizer and the notice read, behind ports so tests can fake them.

use std::collections::BTreeSet;

pub trait LicenseCatalog {
    /// The canonical SPDX id of `id` (case-insensitive), when it is one.
    fn id(&self, id: &str) -> Option<String>;
    /// The SPDX id that a license name or URL stands for.
    fn alias(&self, name_or_url: &str) -> Option<String>;
    /// The SPDX id of a Python trove classifier.
    fn classifier(&self, classifier: &str) -> Option<String>;
}

pub trait LicenseTexts {
    fn text(&self, id: &str) -> Option<String>;
    fn ids(&self) -> BTreeSet<String>;
}
