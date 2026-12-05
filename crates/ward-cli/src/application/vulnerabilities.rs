//! The advisory databases behind the `vulnerabilities` gate, refreshed by `ward vulnerabilities
//! update` (the step CI runs before an offline check).

use crate::domain::project::Project;

/// What a refresh did to the database of one ecosystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseUpdate {
    /// The name OSV gives the ecosystem, such as `PyPI`.
    pub ecosystem: String,
    pub changed: bool,
    /// The `yyyy-MM-dd` of the data.
    pub data_date: String,
}

pub trait VulnerabilityDatabases {
    /// Refreshes the database of every ecosystem of `project`, each one even when another failed.
    ///
    /// # Errors
    /// Fails with the message of every ecosystem that could not be refreshed.
    fn update(&self, project: &Project) -> Result<Vec<DatabaseUpdate>, String>;
}
