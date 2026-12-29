//! The project as the type facts of TypeScript and JavaScript see it, for the dependency analysis
//! to follow what they read beyond the units of a run (#1399).

use super::node_dependencies::layout;
use super::node_types::{ProjectDeclarationFiles, project_files};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use ward_lang_node::domain::dependency::NodeProjectLayout;
use ward_lang_node::application::outside::ProjectSources;
use ward_lang_node::domain::types::files::DeclarationFiles;

/// The sources under a root, walked and read when first asked.
pub(super) struct WalkedSources {
    root: PathBuf,
    files: ProjectDeclarationFiles,
    walked: OnceLock<BTreeSet<String>>,
    layout: OnceLock<NodeProjectLayout>,
}

impl WalkedSources {
    pub(super) fn new(root: &Path) -> Self {
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf());
        Self { files: ProjectDeclarationFiles::new(root.clone()), root, walked: OnceLock::new(), layout: OnceLock::new() }
    }
}

impl ProjectSources for WalkedSources {
    fn source_files(&self) -> &BTreeSet<String> {
        self.walked.get_or_init(|| project_files(&self.root).0)
    }

    fn layout(&self) -> &NodeProjectLayout {
        self.layout.get_or_init(|| layout(&self.root, self.source_files().clone()))
    }

    fn files(&self) -> &dyn DeclarationFiles {
        &self.files
    }
}
