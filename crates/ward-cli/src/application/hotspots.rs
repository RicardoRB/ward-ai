//! `ward hotspots`: reads the history and the complexity of the working tree through ports and
//! ranks the files.

use crate::domain::hotspots::{commit_counts, rank, since_argument, Commit, FunctionComplexity, Hotspot};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The commit history of a repository.
pub trait ChangeHistory {
    /// The commits since `since` (a value of Git's `--since`), newest first, with the paths of the
    /// directory.
    ///
    /// # Errors
    /// Fails with the reason when the directory has no usable history: not a Git repository, a
    /// shallow clone, no commit, or Git cannot run.
    fn commits(&self, directory: &Path, since: &str) -> Result<Vec<Commit>, String>;
}

/// The functions of the analysed source files of the working tree.
pub trait ProjectComplexity {
    /// The functions of each of `paths` that Ward analyses and that exists in the working tree;
    /// a path that is not analysed, generated, deleted or does not parse is absent.
    fn complexities(&self, directory: &Path, paths: &BTreeSet<String>) -> BTreeMap<String, Vec<FunctionComplexity>>;
}

/// The hotspots of a period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotReport {
    pub since: String,
    /// The commits of the period.
    pub commits: usize,
    pub hotspots: Vec<Hotspot>,
}

pub struct HotspotsService {
    history: Box<dyn ChangeHistory>,
    complexity: Box<dyn ProjectComplexity>,
}

impl HotspotsService {
    pub fn new(history: Box<dyn ChangeHistory>, complexity: Box<dyn ProjectComplexity>) -> HotspotsService {
        HotspotsService { history, complexity }
    }

    /// # Errors
    /// Fails with the reason when `since` is not a period or the directory has no usable history.
    pub fn report(&self, directory: &Path, since: &str, top: usize) -> Result<HotspotReport, String> {
        let argument = since_argument(since)?;
        let commits = self.history.commits(directory, &argument)?;
        let counts = commit_counts(&commits);
        let paths: BTreeSet<String> = counts.keys().cloned().collect();
        let complexities = self.complexity.complexities(directory, &paths);
        let hotspots = rank(&counts, &complexities, top);
        log::debug!("event=hotspots-ranked since={since} commits={} changed_files={} listed={}", commits.len(), paths.len(), hotspots.len());
        Ok(HotspotReport { since: since.to_owned(), commits: commits.len(), hotspots })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::hotspots::Change;

    struct Fake(Result<Vec<Commit>, String>);

    impl ChangeHistory for Fake {
        fn commits(&self, _: &Path, since: &str) -> Result<Vec<Commit>, String> {
            assert_eq!(since, "30 days ago");
            self.0.clone()
        }
    }

    struct Complexity;

    impl ProjectComplexity for Complexity {
        fn complexities(&self, _: &Path, paths: &BTreeSet<String>) -> BTreeMap<String, Vec<FunctionComplexity>> {
            paths.iter().filter(|path| path.ends_with(".rs")).map(|path| (path.clone(), vec![FunctionComplexity { line: 7, complexity: 3 }])).collect()
        }
    }

    fn commit(path: &str) -> Commit {
        Commit { changes: vec![Change::Touched(path.to_owned())] }
    }

    #[test]
    fn the_report_ranks_the_history_over_the_complexity_it_is_given() {
        let history = Fake(Ok(vec![commit("a.rs"), commit("a.rs"), commit("notes.md")]));
        let report = HotspotsService::new(Box::new(history), Box::new(Complexity)).report(Path::new("."), "30d", 5).expect("report");
        assert_eq!(report.commits, 3);
        assert_eq!(report.hotspots.len(), 1);
        assert_eq!((report.hotspots[0].path.as_str(), report.hotspots[0].score), ("a.rs", 6));
    }

    #[test]
    fn a_history_error_and_a_bad_period_are_returned() {
        let service = HotspotsService::new(Box::new(Fake(Err("not a Git repository".to_owned()))), Box::new(Complexity));
        assert_eq!(service.report(Path::new("."), "30d", 5), Err("not a Git repository".to_owned()));
        assert!(service.report(Path::new("."), "soon", 5).is_err());
    }
}
