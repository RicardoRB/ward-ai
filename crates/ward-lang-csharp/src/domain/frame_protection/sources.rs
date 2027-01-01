//! What the files of a closure are: pages, and sources that no summary was made of.

use super::project::{Closure, Projects};
use super::summary::Summary;
use super::tables::{PAGE_EXTENSIONS, WEB_WORDS};
use std::collections::BTreeMap;
use ward_analysis_engine::domain::check::is_generated_source;
use ward_analysis_engine::domain::rule::ProjectFiles;

/// Whether the closure has a file that is shown as a page.
pub fn has_page_file(projects: &Projects, closure: &Closure, files: &ProjectFiles) -> bool {
    files.existing_paths().into_iter().any(|path| {
        let extension = path.rsplit_once('.').map_or("", |(_, e)| e);
        PAGE_EXTENSIONS.iter().any(|page| extension.eq_ignore_ascii_case(page)) && projects.holds(closure, path)
    })
}

/// Whether each page file of the closure is a view, which only code renders.
pub fn pages_are_views(projects: &Projects, closure: &Closure, files: &ProjectFiles) -> bool {
    files.existing_paths().into_iter().all(|path| {
        let extension = path.rsplit_once('.').map_or("", |(_, e)| e);
        extension == "cshtml" || !PAGE_EXTENSIONS.iter().any(|page| extension.eq_ignore_ascii_case(page)) || !projects.holds(closure, path)
    })
}

/// Whether the closure has a source that no summary was made of and that may serve a page.
pub fn has_unread_source(projects: &Projects, closure: &Closure, files: &ProjectFiles, read: &BTreeMap<&str, Summary>) -> bool {
    files.existing_paths().into_iter().any(|path| path.ends_with(".cs") && !read.contains_key(path) && projects.holds(closure, path) && !is_harmless_generated(files, path))
}

/// Ward reads no generated source. One whose text is at hand and names nothing a page could come
/// from, as a migration or a table of resources, is no doubt.
fn is_harmless_generated(files: &ProjectFiles, path: &str) -> bool {
    files.text(path).is_some_and(|text| {
        let lower = text.to_ascii_lowercase();
        is_generated_source(path, text) && !WEB_WORDS.iter().any(|word| lower.contains(word))
    })
}
