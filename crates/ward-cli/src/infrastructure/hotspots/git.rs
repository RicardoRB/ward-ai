//! The commit history through `git log`.

use crate::application::hotspots::ChangeHistory;
use crate::domain::hotspots::{Change, Commit};
use crate::domain::process::CommandExecutor;
use std::path::Path;
use std::rc::Rc;

/// Starts each commit in the output of `git log`.
const COMMIT_MARK: char = '\u{1}';

pub struct GitChangeHistory {
    executor: Rc<dyn CommandExecutor>,
}

impl GitChangeHistory {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> GitChangeHistory {
        GitChangeHistory { executor }
    }

    fn git(&self, directory: &Path, arguments: &[&str]) -> Result<String, String> {
        let command: Vec<String> = std::iter::once("git").chain(arguments.iter().copied()).map(str::to_owned).collect();
        let result = self.executor.execute(&command, directory);
        if let Some(reason) = &result.execution_error {
            return Err(format!("git could not run: {reason}"));
        }
        if result.exit_code != 0 {
            let reason = result.stderr.lines().next().unwrap_or("it failed").trim().to_owned();
            return Err(reason);
        }
        Ok(result.stdout)
    }
}

impl ChangeHistory for GitChangeHistory {
    fn commits(&self, directory: &Path, since: &str) -> Result<Vec<Commit>, String> {
        if self.git(directory, &["rev-parse", "--is-inside-work-tree"]).is_err() {
            return Err(format!("{} is not inside a Git repository, so there is no history to rank", directory.display()));
        }
        if self.git(directory, &["rev-parse", "--is-shallow-repository"])?.trim() == "true" {
            return Err("this is a shallow clone, whose history stops early: run `git fetch --unshallow` and try again".to_owned());
        }
        let since = format!("--since={since}");
        // `--relative` gives the paths of the directory and leaves out the rest of the repository.
        let arguments = ["-c", "core.quotePath=false", "log", &since, "--relative", "-M", "--name-status", "--format=%x01"];
        let log = self.git(directory, &arguments).map_err(|reason| format!("git log failed: {reason}"))?;
        let commits = parse(&log);
        log::debug!("event=history-read commits={}", commits.len());
        Ok(commits)
    }
}

/// The commits of `git log --name-status --format=%x01`.
fn parse(log: &str) -> Vec<Commit> {
    log.split(COMMIT_MARK).skip(1).map(|block| Commit { changes: block.lines().filter_map(change).collect() }).collect()
}

fn change(line: &str) -> Option<Change> {
    let mut fields = line.split('\t');
    let status = fields.next()?;
    let first = fields.next()?;
    match (status.chars().next()?, fields.next()) {
        ('R', Some(to)) => Some(Change::Renamed { from: first.to_owned(), to: to.to_owned() }),
        _ => Some(Change::Touched(first.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandResult;
    use std::time::Duration;

    struct Scripted(Vec<(&'static str, CommandResult)>);

    impl CommandExecutor for Scripted {
        fn execute(&self, command: &[String], _: &Path) -> CommandResult {
            let text = command.join(" ");
            self.0.iter().find(|(key, _)| text.contains(key)).map(|(_, result)| result.clone()).expect("scripted")
        }
    }

    fn ok(stdout: &str) -> CommandResult {
        CommandResult::finished(0, stdout, "", Duration::ZERO)
    }

    #[test]
    fn name_status_lines_become_changes_and_renames_keep_both_names() {
        let log = "\u{1}\n\nM\tsrc/a.rs\nR087\told.rs\tnew.rs\n\u{1}\n\nA\tb.rs\nD\tc.rs\n";
        let commits = parse(log);
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].changes, [Change::Touched("src/a.rs".to_owned()), Change::Renamed { from: "old.rs".to_owned(), to: "new.rs".to_owned() }]);
        assert_eq!(commits[1].changes, [Change::Touched("b.rs".to_owned()), Change::Touched("c.rs".to_owned())]);
    }

    #[test]
    fn a_folder_outside_a_repository_and_a_shallow_clone_are_refused() {
        let outside = Scripted(vec![("is-inside-work-tree", CommandResult::finished(128, "", "fatal: not a git repository", Duration::ZERO))]);
        let error = GitChangeHistory::new(Rc::new(outside)).commits(Path::new("x"), "1 years ago").unwrap_err();
        assert!(error.contains("not inside a Git repository"), "{error}");
        let shallow = Scripted(vec![("is-inside-work-tree", ok("true\n")), ("is-shallow-repository", ok("true\n"))]);
        let error = GitChangeHistory::new(Rc::new(shallow)).commits(Path::new("x"), "1 years ago").unwrap_err();
        assert!(error.contains("shallow clone"), "{error}");
    }
}
