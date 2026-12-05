//! Git revisions through the `git` program: a tag is read with `git tag`, a file with `git cat-file`.

use crate::domain::api_compat::{RevisionFiles, RevisionReadError, RevisionSnapshot};
use crate::domain::process::{CommandOutput, CommandRunner};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(120);

/// Reads revisions of the repository that holds the project root.
pub struct GitRevisionFiles {
    runner: Rc<dyn CommandRunner>,
}

impl GitRevisionFiles {
    #[must_use]
    pub fn new(runner: Rc<dyn CommandRunner>) -> Self {
        Self { runner }
    }

    fn git(&self, root: &Path, arguments: &[&str]) -> CommandOutput {
        let mut command = vec!["git".to_owned()];
        command.extend(arguments.iter().map(|a| (*a).to_owned()));
        self.runner.run(&command, root, LIMIT)
    }

    fn succeeded(output: &CommandOutput) -> bool {
        output.execution_error.is_none() && output.exit_code == 0
    }

    fn commit(&self, root: &Path, arguments: &[&str]) -> Option<String> {
        let output = self.git(root, arguments);
        let text = output.stdout.trim();
        (Self::succeeded(&output) && !text.is_empty()).then(|| text.to_owned())
    }

    fn lines(&self, root: &Path, arguments: &[&str]) -> Vec<String> {
        let output = self.git(root, arguments);
        if !Self::succeeded(&output) {
            return Vec::new();
        }
        output
            .stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

impl RevisionFiles for GitRevisionFiles {
    fn resolve(&self, root: &Path, revision: &str) -> Option<String> {
        let target = format!("{revision}^{{commit}}");
        self.commit(root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &target])
    }

    fn tags_reachable_from(&self, root: &Path, commit: &str) -> Vec<String> {
        self.lines(root, &["tag", "--merged", commit])
    }

    fn tags_at(&self, root: &Path, commit: &str) -> Vec<String> {
        self.lines(root, &["tag", "--points-at", commit])
    }

    fn is_shallow(&self, root: &Path) -> bool {
        self.git(root, &["rev-parse", "--is-shallow-repository"]).stdout.trim() == "true"
    }

    fn open(&self, root: &Path, commit: &str) -> Box<dyn RevisionSnapshot> {
        let listing = self.git(root, &["ls-tree", "-r", "-z", commit, "--", "."]);
        let blobs = if Self::succeeded(&listing) { blobs(&listing.stdout) } else { BTreeMap::new() };
        log::debug!("event=revision-open files={}", blobs.len());
        Box::new(GitSnapshot { runner: Rc::clone(&self.runner), root: root.to_path_buf(), blobs })
    }
}

/// The blob ids by path of an `ls-tree -r -z` listing (`<mode> blob <id>\t<path>`).
fn blobs(listing: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for entry in listing.split('\0') {
        let Some((meta, path)) = entry.split_once('\t') else { continue };
        let fields: Vec<&str> = meta.split(' ').collect();
        if let [_, "blob", id] = fields.as_slice() {
            found.insert(path.to_owned(), (*id).to_owned());
        }
    }
    found
}

struct GitSnapshot {
    runner: Rc<dyn CommandRunner>,
    root: PathBuf,
    blobs: BTreeMap<String, String>,
}

impl RevisionSnapshot for GitSnapshot {
    fn read(&self, path: &str) -> Result<Option<String>, RevisionReadError> {
        let Some(id) = self.blobs.get(path) else { return Ok(None) };
        let command: Vec<String> = ["git", "cat-file", "blob", id].map(str::to_owned).to_vec();
        let output = self.runner.run(&command, &self.root, LIMIT);
        if output.execution_error.is_some() || output.exit_code != 0 {
            log::warn!("event=git-cat-file-failed");
            return Err(RevisionReadError(format!("Git could not read {path}")));
        }
        Ok(Some(output.stdout))
    }

    fn files(&self, directory: &str) -> Vec<String> {
        let prefix = if directory.is_empty() { String::new() } else { format!("{directory}/") };
        self.blobs
            .keys()
            .filter_map(|name| name.strip_prefix(&prefix))
            .map(str::to_owned)
            .collect()
    }
}
