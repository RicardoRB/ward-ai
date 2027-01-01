//! A project in its own directory that a test edits between runs of `ward check`.
use crate::copy_tree::copy_tree;
use crate::ward_run::{parse_report, run_check};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One edit of the project.
pub enum Edit {
    Write(&'static str, &'static str),
    /// Writes text above what the file holds, which moves every place in it.
    Prepend(&'static str, &'static str),
    Rename(&'static str, &'static str),
    Remove(&'static str),
}

/// A project in a fresh directory, removed when dropped.
pub struct Project(pub PathBuf);

impl Project {
    pub fn new(files: &[(&str, &str)]) -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-incremental-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let project = Project(dir);
        for (path, text) in files {
            project.write(path, text);
        }
        project
    }

    pub fn write(&self, path: &str, text: &str) {
        let target = self.0.join(path);
        fs::create_dir_all(target.parent().expect("parent")).expect("create");
        fs::write(target, text).expect("write");
    }

    pub fn apply(&self, edit: &Edit) {
        match edit {
            Edit::Write(path, text) => self.write(path, text),
            Edit::Prepend(path, text) => {
                let below = fs::read_to_string(self.0.join(path)).expect("read");
                self.write(path, &format!("{text}{below}"));
            }
            Edit::Rename(from, to) => fs::rename(self.0.join(from), self.0.join(to)).expect("rename"),
            Edit::Remove(path) => fs::remove_file(self.0.join(path)).expect("remove"),
        }
    }

    /// A copy without the cache.
    pub fn cold(&self) -> Project {
        let copy = Project::new(&[]);
        copy_tree(&self.0, &copy.0);
        copy
    }

    /// The findings of `ward check`, with the project directory replaced, and how many files it
    /// analysed.
    pub fn check(&self) -> (Vec<String>, usize) {
        let (findings, analysed, _) = self.run();
        (findings, analysed)
    }

    /// [`Self::check`], and what the run logged (`--verbose`).
    pub fn run(&self) -> (Vec<String>, usize, String) {
        let (stdout, stderr) = run_check(&self.0, &["--verbose"]);
        let stdout = stdout.replace(self.0.to_str().expect("path"), "<ROOT>");
        let report = parse_report(&stdout, &stderr);
        let findings = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).iter().map(ToString::to_string).collect();
        let analysed = stderr
            .lines()
            .find_map(|line| line.split("event=cache-run analyzed=").nth(1))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|count| count.parse().ok())
            .unwrap_or_else(|| panic!("no cache-run event: {stderr}"));
        (findings, analysed, stderr)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}
