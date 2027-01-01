//! What the tests of the index, which parse with the frontends and so sit with the adapters, see of
//! its private parts.
use super::load::{Loader, files};
use super::{Frontends, ProjectIndex};
use crate::domain::types::classes::JvmLibrary;
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext};

/// A file read by the index.
pub(crate) struct Read {
    /// What the file declares, as text.
    pub declares: String,
    /// Whether the file was parsed, so the index holds its tree.
    pub parsed: bool,
}

/// What the index reads of each file of `project`, by path.
pub(crate) fn entries(
    project: &ProjectContext,
    library: &Arc<dyn JvmLibrary>,
    java: &Arc<dyn LanguageFrontend>,
    kotlin: &Arc<dyn LanguageFrontend>,
    release: &str,
) -> BTreeMap<String, Read> {
    let loader = Loader::new(project, library, Frontends { java, kotlin }, release);
    let read = loader.read(project, &files(project));
    read.into_iter().map(|(path, source, entry)| (path, Read { declares: format!("{:?}", entry.classes), parsed: source.tree.lock().is_ok_and(|tree| tree.is_some()) })).collect()
}

/// The classes of the project as the other files see them, as text, by name.
pub(crate) fn classes(index: &ProjectIndex) -> BTreeMap<String, String> {
    index.classes.project_models()
}
