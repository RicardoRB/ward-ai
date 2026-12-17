//! Resolves revisions with fixed Git argument vectors; never fetches or writes.

use crate::application::openapi::{RevisionFiles, RevisionReadError};
use crate::domain::process::{CommandExecutor, CommandResult};
use std::path::Path;
use std::rc::Rc;

pub struct GitRevisionFiles {
    executor: Rc<dyn CommandExecutor>,
}

impl GitRevisionFiles {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> GitRevisionFiles {
        GitRevisionFiles { executor }
    }

    fn run(&self, root: &Path, arguments: &[&str]) -> CommandResult {
        let mut command = vec!["git".to_owned()];
        command.extend(arguments.iter().map(|argument| (*argument).to_owned()));
        self.executor.execute(&command, root)
    }

    fn commit(&self, root: &Path, arguments: &[&str]) -> Option<String> {
        let result = self.run(root, arguments);
        let output = result.stdout.trim();
        (result.succeeded() && !output.is_empty()).then(|| output.to_owned())
    }
}

impl RevisionFiles for GitRevisionFiles {
    fn resolve(&self, root: &Path, revision: &str) -> Option<String> {
        let target = format!("{revision}^{{commit}}");
        self.commit(root, &["rev-parse", "--verify", "--quiet", "--end-of-options", &target])
    }

    fn merge_base(&self, root: &Path, first: &str, second: &str) -> Option<String> {
        self.commit(root, &["merge-base", "--end-of-options", first, second])
    }

    // `./` makes Git resolve the path from the project root, which may be below the repository root.
    fn exists(&self, root: &Path, commit: &str, path: &str) -> bool {
        self.run(root, &["cat-file", "-e", &format!("{commit}:./{path}")]).succeeded()
    }

    fn read(&self, root: &Path, commit: &str, path: &str) -> Result<Option<String>, RevisionReadError> {
        if !self.exists(root, commit, path) {
            return Ok(None);
        }
        let result = self.run(root, &["show", "--end-of-options", &format!("{commit}:./{path}")]);
        if result.succeeded() {
            Ok(Some(result.stdout))
        } else {
            log::warn!("git show failed for a file at revision {commit}");
            Err(RevisionReadError)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::process::ProcessCommandExecutor;

    fn git(root: &Path, arguments: &[&str]) {
        let status = ward_native_gates::infrastructure::process::git_command().args(arguments).current_dir(root).output().expect("git").status;
        assert!(status.success(), "git {arguments:?}");
    }

    #[test]
    fn reads_a_file_as_it_was_at_a_commit() {
        let root = std::env::temp_dir().join(format!("ward-openapi-git-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("directory");
        git(&root, &["init", "-q", "-b", "main"]);
        git(&root, &["config", "user.email", "t@example.com"]);
        git(&root, &["config", "user.name", "t"]);
        git(&root, &["config", "commit.gpgsign", "false"]);
        std::fs::write(root.join("api.yaml"), "v: 1\n").expect("file");
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "one"]);
        std::fs::write(root.join("api.yaml"), "v: 2\n").expect("file");
        git(&root, &["commit", "-q", "-am", "two"]);
        let revisions = GitRevisionFiles::new(Rc::new(ProcessCommandExecutor));
        let head = revisions.resolve(&root, "HEAD").expect("head");
        let first = revisions.resolve(&root, "HEAD~1").expect("parent");
        assert_eq!(revisions.read(&root, &first, "api.yaml"), Ok(Some("v: 1\n".to_owned())));
        assert_eq!(revisions.read(&root, &head, "api.yaml"), Ok(Some("v: 2\n".to_owned())));
        assert_eq!(revisions.read(&root, &head, "missing.yaml"), Ok(None));
        assert!(revisions.exists(&root, &first, "api.yaml"));
        assert_eq!(revisions.merge_base(&root, &first, "HEAD"), Some(first.clone()));
        assert_eq!(revisions.resolve(&root, "no-such-ref"), None);
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
