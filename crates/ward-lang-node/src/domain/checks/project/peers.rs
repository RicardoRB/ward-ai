//! Reports an optional peer dependency that a file of its package imports, as knip reports a
//! referenced optional peer dependency. The finding sits at the peer's key in `peerDependencies`.

use super::reported_at;
use crate::domain::project::manifest::{NodeManifest, Value};
use crate::domain::project::manifests::by_directory;
use crate::domain::project::usage::imports_by_directory;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

const PEER_DEPENDENCIES: &str = "peerDependencies";
const PEER_DEPENDENCIES_META: &str = "peerDependenciesMeta";
const OPTIONAL: &str = "optional";

/// The check; `{value}` of the message is the peer dependency name.
#[derive(Debug, Clone)]
pub struct OptionalPeerCheck {
    message: String,
}

impl OptionalPeerCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for OptionalPeerCheck {
    fn project(&self, _trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Vec::new()
    }

    fn project_with_files(
        &self,
        trees: &BTreeMap<String, SyntaxNode>,
        files: &ProjectFiles,
    ) -> Vec<ProjectMatch> {
        let manifests = by_directory(files);
        let imports = imports_by_directory(trees, &manifests);
        let none = BTreeSet::new();
        let mut found = Vec::new();
        for owner in manifests.values() {
            let used = imports.get(&owner.directory).unwrap_or(&none);
            let optional = optional_peers(&owner.manifest);
            found.extend(
                owner
                    .manifest
                    .entries(PEER_DEPENDENCIES)
                    .iter()
                    .filter(|peer| optional.contains(&peer.key) && used.contains(&peer.key))
                    .map(|p| reported_at(&owner.path, p.line, p.column, &self.message, &p.key)),
            );
        }
        found
    }
}

/// The peers that `peerDependenciesMeta` marks `"optional": true`.
fn optional_peers(manifest: &NodeManifest) -> BTreeSet<String> {
    manifest
        .entries(PEER_DEPENDENCIES_META)
        .iter()
        .filter(|meta| is_optional(&meta.value))
        .map(|meta| meta.key.clone())
        .collect()
}

fn is_optional(settings: &Value) -> bool {
    let Value::Object(members) = settings else {
        return false;
    };
    members
        .iter()
        .any(|setting| setting.key == OPTIONAL && setting.value == Value::Bool(true))
}
