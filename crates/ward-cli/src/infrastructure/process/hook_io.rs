//! The process adapters of the agent hooks: the standard input they read and the Git status that
//! tells whether a turn changed a project.

use crate::application::agent::{Console, ProjectChanges};
use crate::domain::process::CommandExecutor;
use std::io::{BufRead, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The standard input of the process.
#[derive(Default)]
pub struct ProcessConsole;

impl Console for ProcessConsole {
    fn read_line(&self) -> Option<String> {
        let mut line = String::new();
        match std::io::stdin().lock().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim_end_matches(['\n', '\r']).to_owned()),
        }
    }

    fn read_payload(&self, limit: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        let wanted = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
        if std::io::stdin().lock().take(wanted).read_to_end(&mut bytes).is_err() {
            log::info!("event=hook-payload-ignored reason=unreadable");
            return Vec::new();
        }
        bytes
    }

    fn interactive(&self) -> bool {
        std::io::stdin().is_terminal()
    }
}

/// Asks `git status` about one directory only, so other projects' changes do not count.
pub struct GitProjectChanges {
    executor: Rc<dyn CommandExecutor>,
}

impl GitProjectChanges {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> GitProjectChanges {
        GitProjectChanges { executor }
    }
}

impl ProjectChanges for GitProjectChanges {
    fn changed_below(&self, directory: &Path) -> bool {
        // The "." pathspec limits the status to the directory Git runs in.
        let command: Vec<String> = ["git", "status", "--porcelain", "--", "."].map(str::to_owned).to_vec();
        let status = self.executor.execute(&command, directory);
        !status.succeeded() || !status.stdout.trim().is_empty()
    }

    fn changed_files(&self, directory: &Path) -> Vec<PathBuf> {
        // `--short`, unlike `--porcelain`, prints the paths relative to the directory Git runs in.
        let command: Vec<String> = ["git", "-c", "core.quotePath=false", "status", "--short", "--untracked-files=all", "--", "."].map(str::to_owned).to_vec();
        let status = self.executor.execute(&command, directory);
        if !status.succeeded() {
            return Vec::new();
        }
        status.stdout.lines().filter_map(changed_path).collect()
    }
}

/// The two status columns and the space before the path of a `git status --short` line.
const STATUS_PREFIX_LEN: usize = 3;

/// The path of one `git status --short` line: the new name of a rename, without quotes.
fn changed_path(line: &str) -> Option<PathBuf> {
    let path = line.get(STATUS_PREFIX_LEN..)?;
    let path = path.rsplit(" -> ").next().unwrap_or(path).trim_matches('"');
    (!path.is_empty()).then(|| PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_status_line_gives_its_path_and_the_new_name_of_a_rename() {
        assert_eq!(changed_path(" M src/a.js"), Some(PathBuf::from("src/a.js")));
        assert_eq!(changed_path("?? dist/app.js"), Some(PathBuf::from("dist/app.js")));
        assert_eq!(changed_path("R  old.js -> new.js"), Some(PathBuf::from("new.js")));
        assert_eq!(changed_path("A  \"a b.js\""), Some(PathBuf::from("a b.js")));
        assert_eq!(changed_path("??"), None);
    }
}
