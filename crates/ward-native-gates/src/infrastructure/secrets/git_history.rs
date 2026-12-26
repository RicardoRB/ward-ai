//! Reads the history with `git`, run as an argument vector. It first refuses a shallow clone, then
//! reads the commits in batches so that the output of one call stays bounded. A batch over the
//! limit is halved and retried; one commit over the limit is read file by file.

use super::patch_parser;
use crate::domain::process::{CommandOutput, CommandRunner};
use crate::domain::secrets::history::{GitHistory, HistoryPatch, HistoryUnavailable};
use std::path::Path;
use std::time::Duration;

/// Commits per `git log` call.
const BATCH: usize = 200;
/// The most bytes of patch text one batch may hold.
const BATCH_LIMIT: usize = 64 * 1024 * 1024;
const MARKER: &str = "\u{1}ward-commit ";
const SHORT_ID: usize = 8;
const LIMIT: Duration = Duration::from_secs(600);

type Sink<'a> = &'a mut dyn FnMut(Vec<HistoryPatch>);

pub struct GitCliHistory<'a> {
    runner: &'a dyn CommandRunner,
}

impl<'a> GitCliHistory<'a> {
    #[must_use]
    pub fn new(runner: &'a dyn CommandRunner) -> Self {
        Self { runner }
    }

    fn git(&self, root: &Path, arguments: &[String]) -> CommandOutput {
        let mut command = vec!["git".to_owned()];
        command.extend(arguments.iter().cloned());
        self.runner.run(&command, root, LIMIT)
    }

    fn require_full_history(&self, root: &Path) -> Result<(), HistoryUnavailable> {
        let result = self.git(root, &strings(&["rev-parse", "--is-shallow-repository"]));
        if result.execution_error.is_some() {
            return Err(unavailable("git could not be started to read the history"));
        }
        if result.exit_code != 0 {
            return Err(unavailable("the project is not in a Git work tree"));
        }
        if result.stdout.trim() == "true" {
            return Err(unavailable("the clone is shallow; fetch the full history (for example fetch-depth: 0) to scan it"));
        }
        Ok(())
    }

    fn log(&self, root: &Path, since: Option<&str>, skip: usize, count: usize) -> Result<String, HistoryUnavailable> {
        let mut command = strings(&["log", "--all", "-p", "-U0", "--no-color", "--no-ext-diff", "--no-textconv"]);
        command.extend([format!("--format={MARKER}%H"), format!("--max-count={count}"), format!("--skip={skip}")]);
        command.extend(since.map(|day| format!("--since={day}")));
        let result = self.git(root, &command);
        if result.execution_error.is_some() {
            return Err(unavailable("git could not be started to read the history"));
        }
        if result.exit_code != 0 {
            return Err(unavailable("git could not read the history"));
        }
        Ok(result.stdout)
    }

    /// Reads up to `count` commits from `skip`; a range over the limit is halved. Returns how many
    /// commits the call advanced by (`0` at the end of the history).
    fn range(&self, root: &Path, since: Option<&str>, at: (usize, usize), sink: Sink) -> Result<usize, HistoryUnavailable> {
        let (skip, count) = at;
        let output = self.log(root, since, skip, count)?;
        if output.len() > BATCH_LIMIT {
            return self.split_or_read_alone(root, since, at, sink);
        }
        let commits = patch_parser::commits(&output, MARKER);
        if commits == 0 {
            return Ok(0);
        }
        sink(patch_parser::parse(&output, MARKER, SHORT_ID));
        log::debug!("event=secrets-history commits={commits} skipped={skip}");
        Ok(count)
    }

    fn split_or_read_alone(&self, root: &Path, since: Option<&str>, at: (usize, usize), sink: Sink) -> Result<usize, HistoryUnavailable> {
        let (skip, count) = at;
        if count > 1 {
            log::debug!("event=secrets-history-split batch={count} retry={}", count / 2);
            return self.range(root, since, (skip, count / 2), sink);
        }
        self.read_large_commit(root, since, skip, sink);
        Ok(1)
    }

    /// Reads the commit at position `skip` of the history, file by file. A file still over the
    /// limit, or that git cannot read, is skipped with a warning that names the commit and the
    /// number of files, never their content.
    fn read_large_commit(&self, root: &Path, since: Option<&str>, skip: usize, sink: Sink) {
        let Some(commit) = self.commit_id(root, since, skip) else {
            log::warn!("event=secrets-history-skip skipped=commit reason=unreadable");
            return;
        };
        let short: String = commit.chars().take(SHORT_ID).collect();
        let Some(files) = self.files(root, &commit) else {
            log::warn!("event=secrets-history-skip commit={short} reason=unreadable");
            return;
        };
        let skipped = files.iter().filter(|file| !self.read_file(root, &commit, file, &mut *sink)).count();
        if skipped > 0 {
            log::warn!("event=secrets-history-skip commit={short} files={skipped} reason=over-limit");
        } else {
            log::debug!("event=secrets-history-split commit={short} read=per-file");
        }
    }

    fn commit_id(&self, root: &Path, since: Option<&str>, skip: usize) -> Option<String> {
        let mut command = strings(&["rev-list", "--all", "--max-count=1"]);
        command.push(format!("--skip={skip}"));
        command.extend(since.map(|day| format!("--since={day}")));
        let result = self.git(root, &command);
        let id = result.stdout.trim().to_owned();
        (result.exit_code == 0 && !id.is_empty()).then_some(id)
    }

    fn files(&self, root: &Path, commit: &str) -> Option<Vec<String>> {
        let mut command = strings(&["diff-tree", "--root", "-r", "--name-only", "-z", "--no-commit-id"]);
        command.push(commit.to_owned());
        let result = self.git(root, &command);
        (result.exit_code == 0).then(|| result.stdout.split('\0').filter(|name| !name.is_empty()).map(str::to_owned).collect())
    }

    fn read_file(&self, root: &Path, commit: &str, file: &str, sink: Sink) -> bool {
        let mut command = strings(&["diff-tree", "-p", "--root", "-U0", "--no-color", "--no-ext-diff", "--no-textconv"]);
        command.extend([format!("--format={MARKER}%H"), commit.to_owned(), "--".to_owned(), format!(":(literal){file}")]);
        let result = self.git(root, &command);
        if result.exit_code != 0 || result.stdout.len() > BATCH_LIMIT {
            return false;
        }
        sink(patch_parser::parse(&result.stdout, MARKER, SHORT_ID));
        true
    }
}

impl GitHistory for GitCliHistory<'_> {
    fn patches(&self, root: &Path, since: Option<&str>, sink: &mut dyn FnMut(Vec<HistoryPatch>)) -> Result<(), HistoryUnavailable> {
        self.require_full_history(root)?;
        let mut skip = 0;
        loop {
            let commits = self.range(root, since, (skip, BATCH), &mut *sink)?;
            if commits == 0 {
                return Ok(());
            }
            skip += commits;
        }
    }
}

fn strings(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

fn unavailable(message: &str) -> HistoryUnavailable {
    HistoryUnavailable(message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::process::ProcessRunner;

    fn git(root: &Path, arguments: &[&str]) {
        let mut command = vec!["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
        command.extend(arguments);
        let output = ProcessRunner.run(&strings(&command), root, Duration::from_secs(60));
        assert_eq!(output.exit_code, 0, "{}", output.stderr);
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-history-{name}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clean");
        }
        assert!(std::fs::create_dir_all(&dir).is_ok());
        dir
    }

    fn read_all(root: &Path, since: Option<&str>) -> Result<Vec<HistoryPatch>, HistoryUnavailable> {
        let mut all = Vec::new();
        GitCliHistory::new(&ProcessRunner).patches(root, since, &mut |batch| all.extend(batch))?;
        Ok(all)
    }

    #[test]
    fn every_commit_reports_its_added_lines_newest_first() {
        let dir = scratch("log");
        git(&dir, &["init", "-q"]);
        assert!(std::fs::write(dir.join("a.txt"), "one\ntwo\n").is_ok());
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-qm", "first"]);
        assert!(std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").is_ok());
        git(&dir, &["commit", "-qam", "second"]);
        let patches = read_all(&dir, None).expect("history reads");
        let shape: Vec<(String, u32, String)> = patches.iter().flat_map(|patch| patch.lines.iter().map(|line| (patch.path.clone(), line.number, line.text.clone()))).collect();
        assert_eq!(shape, [("a.txt".to_owned(), 3, "three".to_owned()), ("a.txt".to_owned(), 1, "one".to_owned()), ("a.txt".to_owned(), 2, "two".to_owned())]);
        assert_eq!(read_all(&dir, Some("2000-01-01")).expect("reads").len(), 2);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn a_directory_outside_a_work_tree_is_unavailable() {
        let dir = scratch("none");
        let error = read_all(&dir, None).expect_err("not a work tree");
        assert!(error.0.contains("not in a Git work tree") || error.0.contains("could not"));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
