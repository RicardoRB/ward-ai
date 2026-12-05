//! The Git facts init reads: a tracked OpenAPI spec and a reachable release tag.

use crate::domain::init::InitEnvironment;
use crate::domain::process::CommandExecutor;
use regex::Regex;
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
    fn openapi_spec(&self, root: &Path) -> Option<String> {
        let specs: Vec<String> = ["src/main/resources/", ""].iter().flat_map(|folder| ["yml", "yaml", "json"].map(|extension| format!("{folder}openapi.{extension}"))).collect();
        let arguments: Vec<String> = ["ls-files", "-z", "--"].iter().map(|argument| (*argument).to_owned()).chain(specs.iter().cloned()).collect();
        let tracked = self.git(root, &arguments)?;
        let tracked: Vec<&str> = tracked.split('\0').collect();
        specs.into_iter().find(|spec| tracked.contains(&spec.as_str()))
    }

    fn fastapi_app(&self, root: &Path) -> Option<String> {
        let assignment = Regex::new(r"(?m)^(\w+)\s*=\s*FastAPI\(").ok()?;
        ["main.py", "app.py", "app/main.py", "app/app.py"].iter().find_map(|file| {
            let text = std::fs::read_to_string(root.join(file)).ok()?;
            let attribute = assignment.captures(&text)?[1].to_owned();
            Some(format!("{}:{attribute}", file.trim_end_matches(".py").replace('/', ".")))
        })
    }

    fn has_release_tag(&self, root: &Path) -> bool {
        self.git(root, &["tag", "--merged", "HEAD"].map(str::to_owned)).is_some_and(|out| {
            let tags: Vec<String> = out.lines().map(|line| line.trim().to_owned()).collect();
            highest(&tags).is_some()
        })
    }
}
