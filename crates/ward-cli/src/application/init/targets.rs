//! The projects one init run configures: the `--project` directories, else the supported project
//! containing the start directory, else the supported projects discovered below it.

use crate::domain::project::{DiscoveredProject, Project};
use std::path::Path;

/// The resolved projects, or every candidate when `choice_required`.
#[derive(Debug)]
pub struct Targets {
    pub projects: Vec<DiscoveredProject>,
    /// Whether the projects come from discovery below the start directory.
    pub discovered: bool,
    /// Whether discovery found several candidates to choose from.
    pub choice_required: bool,
}

/// Why no project resolved.
#[derive(Debug, PartialEq, Eq)]
pub enum Unresolved {
    /// Nothing supported was found; `containing` is the unsupported project around the start, if any.
    NotFound { containing: Option<Box<Project>> },
    Message(String),
}

/// How to find projects: the project containing a directory, and every project of its repository.
pub struct Finder<'a> {
    pub detect: &'a dyn Fn(&Path) -> Option<Project>,
    pub discover: &'a dyn Fn(&Path) -> Vec<DiscoveredProject>,
    pub supported: &'a dyn Fn(&Project) -> bool,
    /// The projects of another language a containing project brings along (Turborepo members).
    pub members: &'a dyn Fn(&Project) -> Vec<Project>,
}

/// Resolves the projects for `base` (absolute and normalized).
pub fn resolve(finder: &Finder, base: &Path, explicit: &[String]) -> Result<Targets, Unresolved> {
    if !explicit.is_empty() {
        log::info!("event=init-targets source=explicit count={}", explicit.len());
        let projects = explicit.iter().map(|name| named(finder, base, name)).collect::<Result<_, _>>()?;
        return Ok(Targets { projects, discovered: false, choice_required: false });
    }
    let containing = (finder.detect)(base);
    if let Some(project) = containing.clone().filter(|project| (finder.supported)(project)) {
        let own: Vec<DiscoveredProject> = (finder.members)(&project).into_iter().filter(|member| (finder.supported)(member)).map(|member| DiscoveredProject { project: member, module_count: 0 }).collect();
        log::info!("event=init-targets source=containing count={}", 1 + own.len());
        let projects = std::iter::once(DiscoveredProject { project, module_count: 0 }).chain(own).collect();
        return Ok(Targets { projects, discovered: false, choice_required: false });
    }
    let discovered: Vec<DiscoveredProject> = (finder.discover)(base).into_iter().filter(|found| (finder.supported)(&found.project) && found.project.root.starts_with(base)).collect();
    log::info!("event=init-targets source=discovered count={}", discovered.len());
    if discovered.is_empty() {
        return Err(Unresolved::NotFound { containing: containing.map(Box::new) });
    }
    let choice_required = discovered.len() > 1;
    Ok(Targets { projects: discovered, discovered: true, choice_required })
}

fn named(finder: &Finder, base: &Path, name: &str) -> Result<DiscoveredProject, Unresolved> {
    let dir = crate::domain::paths::normalize(&base.join(name));
    let Some(project) = (finder.detect)(&dir).filter(|project| (finder.supported)(project)) else {
        return Err(Unresolved::Message(format!("'{name}' is not inside a Maven, Gradle, TypeScript or JavaScript project.")));
    };
    if project.root != dir {
        let root = display(base, &project.root);
        return Err(Unresolved::Message(format!("'{name}' is inside the project '{root}'; use --project {root}.")));
    }
    Ok(DiscoveredProject { project, module_count: 0 })
}

/// `root` relative to `base` when inside it, so messages stay short.
pub fn display(base: &Path, root: &Path) -> String {
    if root == base {
        return ".".to_owned();
    }
    root.strip_prefix(base).map_or_else(|_| root.display().to_string(), |relative| relative.display().to_string().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::PathBuf;

    fn project(root: &str) -> Project {
        Project::new(PathBuf::from(root), Language::Python, BuildTool::Uv, Framework::None)
    }

    #[test]
    fn the_containing_project_wins_and_discovery_keeps_what_is_below_the_start() {
        let none = |_: &Path| None;
        let contained = |_: &Path| Some(project("/r"));
        let found = |_: &Path| vec![DiscoveredProject { project: project("/r/a"), module_count: 0 }, DiscoveredProject { project: project("/elsewhere"), module_count: 0 }];
        let all = |_: &Project| true;
        let alone = |_: &Project| Vec::new();
        let member = |_: &Project| vec![project("/r/api")];
        let containing = resolve(&Finder { detect: &contained, discover: &found, supported: &all, members: &alone }, Path::new("/r"), &[]).expect("containing");
        assert_eq!((containing.projects[0].project.root.as_path(), containing.discovered), (Path::new("/r"), false));
        let with_member = resolve(&Finder { detect: &contained, discover: &found, supported: &all, members: &member }, Path::new("/r"), &[]).expect("member");
        assert_eq!(with_member.projects.iter().map(|found| found.project.root.clone()).collect::<Vec<_>>(), [PathBuf::from("/r"), PathBuf::from("/r/api")]);
        let discovered = resolve(&Finder { detect: &none, discover: &found, supported: &all, members: &alone }, Path::new("/r"), &[]).expect("discovered");
        assert_eq!((discovered.projects.len(), discovered.discovered, discovered.choice_required), (1, true, false));
        let nothing = |_: &Project| false;
        assert_eq!(resolve(&Finder { detect: &contained, discover: &found, supported: &nothing, members: &member }, Path::new("/r"), &[]).err(), Some(Unresolved::NotFound { containing: Some(Box::new(project("/r"))) }));
        assert_eq!(display(Path::new("/r"), Path::new("/r")), ".");
        assert_eq!(display(Path::new("/r"), Path::new("/x")), "/x");
    }
}
