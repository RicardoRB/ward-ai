//! The Git facts init reads: a tracked OpenAPI spec and a reachable release tag.

use crate::domain::init::InitEnvironment;
use crate::domain::process::CommandExecutor;
use std::path::Path;
use std::rc::Rc;
use ward_native_gates::domain::api_compat::highest;

pub struct GitInitEnvironment {
    executor: Rc<dyn CommandExecutor>,
}

impl GitInitEnvironment {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> GitInitEnvironment {
        GitInitEnvironment { executor }
    }

    fn git(&self, root: &Path, arguments: &[String]) -> Option<String> {
        let command: Vec<String> = std::iter::once("git".to_owned()).chain(arguments.iter().cloned()).collect();
        let result = self.executor.execute(&command, root);
        result.succeeded().then_some(result.stdout)
    }
}

impl InitEnvironment for GitInitEnvironment {
    fn tracked_openapi_spec(&self, root: &Path) -> bool {
        let mut arguments: Vec<String> = ["ls-files", "--"].map(str::to_owned).to_vec();
        arguments.extend(["", "src/main/resources/"].iter().flat_map(|folder| ["yml", "yaml", "json"].map(|extension| format!("{folder}openapi.{extension}"))));
        self.git(root, &arguments).is_some_and(|out| !out.trim().is_empty())
    }

    fn has_release_tag(&self, root: &Path) -> bool {
        self.git(root, &["tag", "--merged", "HEAD"].map(str::to_owned)).is_some_and(|out| {
            let tags: Vec<String> = out.lines().map(|line| line.trim().to_owned()).collect();
            highest(&tags).is_some()
        })
    }
}
