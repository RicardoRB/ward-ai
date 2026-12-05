//! Matches the file names a report holds with the source files of the project.

use super::hits::{FileLines, Kind, LineHits};
use crate::domain::path::normalize_slashes;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct CoverageMatching {
    pub lines: BTreeMap<String, FileLines>,
    pub named_by: BTreeMap<String, BTreeSet<PathBuf>>,
}

impl CoverageMatching {
    /// Each entry of each report, matched to one of `sources` (root-relative paths).
    pub fn of(root: &Path, reports: &[LineHits], sources: &BTreeSet<String>) -> CoverageMatching {
        let mut matching = CoverageMatching::default();
        for report in reports {
            let directory = report_directory(root, &report.report);
            for entry in &report.entries {
                let found = match entry.kind {
                    Kind::Path => by_path(root, &entry.name, &directory, sources),
                    Kind::PackageFile => by_package(&entry.name, &directory, sources),
                };
                if let Some(source) = found {
                    let merged = matching.lines.get(&source).map_or_else(|| entry.lines.clone(), |known| known.merge(&entry.lines));
                    matching.lines.insert(source.clone(), merged);
                    matching.named_by.entry(source).or_default().insert(report.report.clone());
                }
            }
        }
        matching
    }
}

fn report_directory(root: &Path, report: &Path) -> Vec<String> {
    let parent = normalize_slashes(report.parent().unwrap_or(Path::new("")));
    let base = normalize_slashes(root);
    let inside = parent.strip_prefix(&base).map(|rest| rest.trim_start_matches('/').to_owned());
    inside.map_or_else(Vec::new, |rest| rest.split('/').filter(|part| !part.is_empty()).map(str::to_owned).collect())
}

fn known(relative: &str, sources: &BTreeSet<String>) -> Option<String> {
    let unified = relative.replace('\\', "/");
    sources.contains(&unified).then_some(unified)
}

fn by_path(root: &Path, name: &str, directory: &[String], sources: &BTreeSet<String>) -> Option<String> {
    if Path::new(name).is_absolute() {
        let normal = normalize_slashes(Path::new(name));
        let base = format!("{}/", normalize_slashes(root).trim_end_matches('/'));
        return normal.strip_prefix(&base).and_then(|relative| known(relative, sources));
    }
    let joined = |prefix: &str| normalize_slashes(&Path::new(prefix).join(name));
    known(&joined(""), sources).or_else(|| (1..=directory.len()).rev().find_map(|depth| known(&joined(&directory[..depth].join("/")), sources)))
}

fn by_package(name: &str, directory: &[String], sources: &BTreeSet<String>) -> Option<String> {
    let mut best: Option<(&String, usize)> = None;
    for source in sources.iter().filter(|source| *source == name || source.ends_with(&format!("/{name}"))) {
        let shared = shared(directory, source);
        if best.is_none_or(|(_, most)| shared > most) {
            best = Some((source, shared));
        }
    }
    best.map(|(source, _)| source.clone())
}

fn shared(directory: &[String], source: &str) -> usize {
    let segments: Vec<&str> = source.split('/').collect();
    directory.iter().zip(&segments[..segments.len().saturating_sub(1)]).take_while(|(left, right)| left.as_str() == **right).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::hits::Entry;

    fn hits(report: &str, entries: &[(Kind, &str)]) -> LineHits {
        let entries = entries.iter().map(|(kind, name)| Entry { kind: *kind, name: (*name).to_owned(), lines: FileLines::default() }).collect();
        LineHits { report: PathBuf::from(report), entries, records_branches: false }
    }

    fn sources(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    #[test]
    fn a_path_matches_directly_through_the_report_folder_or_as_an_absolute_path() {
        let known = sources(&["src/a.py", "app/src/b.py"]);
        let reports = [hits("/p/app/coverage.lcov", &[(Kind::Path, "src/a.py"), (Kind::Path, "src/b.py"), (Kind::Path, "/p/app/src/b.py"), (Kind::Path, "/other/c.py"), (Kind::Path, "none.py")])];
        let matching = CoverageMatching::of(Path::new("/p"), &reports, &known);
        assert_eq!(matching.lines.keys().collect::<Vec<_>>(), ["app/src/b.py", "src/a.py"]);
        assert_eq!(matching.named_by["src/a.py"].len(), 1);
    }

    #[test]
    fn a_package_file_prefers_the_source_that_shares_most_of_the_report_folder() {
        let known = sources(&["x/src/Foo.java", "y/src/Foo.java"]);
        let reports = [hits("/p/y/target/jacoco.xml", &[(Kind::PackageFile, "src/Foo.java"), (Kind::PackageFile, "Nope.java")])];
        let matching = CoverageMatching::of(Path::new("/p"), &reports, &known);
        assert_eq!(matching.lines.keys().collect::<Vec<_>>(), ["y/src/Foo.java"]);
    }
}
