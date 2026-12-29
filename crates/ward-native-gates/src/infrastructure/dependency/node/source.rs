//! Reads the inventory of a Node project from the lockfile of its package manager and the
//! `package.json` of its workspace members. The lockfile may sit in a workspace root above the
//! project, up to the repository root.

use super::lock::NodeLock;
use crate::infrastructure::dependency::lock_files::{relative as lock_relative, root_with};
use std::path::Path;
use super::member::NodeMember;
use super::resolution::{Located, NodeResolution};
use super::{bun, npm, pnpm, yarn_berry, yarn_classic};
use crate::domain::dependency::{DependencyInventory, DependencySource, InventoryError, ModuleDependencies};
use crate::domain::project::{BuildTool, Project};
use std::collections::HashMap;

const BUN_BINARY: &str = "bun.lockb";

#[derive(Default)]
pub struct NodeDependencySource;

fn lock_names(tool: BuildTool) -> &'static [&'static str] {
    match tool {
        BuildTool::Pnpm => &["pnpm-lock.yaml"],
        BuildTool::Yarn => &["yarn.lock"],
        BuildTool::Bun => &["bun.lock"],
        _ => &["npm-shrinkwrap.json", "package-lock.json"],
    }
}

impl DependencySource for NodeDependencySource {
    fn read(&self, project: &Project) -> Result<DependencyInventory, InventoryError> {
        let root = project.root.to_string_lossy().into_owned();
        let members = NodeMember::read_all(&project.root);
        let lock_root = root_with(project, lock_names(project.build_tool));
        let Some(lock_name) = lock_names(project.build_tool).iter().find(|name| lock_root.join(name).is_file()) else {
            return missing(project, &members, &lock_root);
        };
        let lock_path = lock_relative(&project.root, &lock_root.join(lock_name));
        let offset = lock_relative(&lock_root, &project.root);
        let lock = parse(&root, project, &lock_root.join(lock_name), &lock_path)?;
        let workspace: HashMap<String, NodeMember> = members.iter().filter(|member| !member.name.is_empty()).map(|member| (member.name.clone(), member.clone())).collect();
        let located = Located { root: &root, lock: &lock, lock_path: &lock_path, offset: &offset, workspace: &workspace, executable: project.build_tool.executable() };
        let modules: Result<Vec<ModuleDependencies>, InventoryError> = members.iter().map(|member| NodeResolution::new(&located).resolve(member)).collect();
        let inventory = DependencyInventory::new(modules?);
        log::debug!("event=dependency-source source={lock_path} modules={} entries={}", inventory.modules.len(), inventory.entry_count());
        Ok(inventory)
    }
}

fn parse(root: &str, project: &Project, file: &Path, name: &str) -> Result<NodeLock, InventoryError> {
    let text = std::fs::read_to_string(file).map_err(|_| InventoryError::new(root, name, "it cannot be read", "check the file's permissions"))?;
    let read = match project.build_tool {
        BuildTool::Pnpm => pnpm::read(&text),
        BuildTool::Yarn => yarn(&text),
        BuildTool::Bun => bun::read(&text),
        _ => npm::read(&text),
    };
    read.map_err(|reason| InventoryError::new(root, name, &reason, &format!("run `{} install` with a supported version", project.build_tool.executable())))
}

fn yarn(text: &str) -> Result<NodeLock, String> {
    if text.contains(yarn_classic::HEADER) {
        yarn_classic::read(text)
    } else if text.contains("__metadata:") {
        yarn_berry::read(text)
    } else {
        Err("it is neither a Yarn classic nor a Yarn Berry lockfile".to_owned())
    }
}

fn missing(project: &Project, members: &[NodeMember], lock_root: &Path) -> Result<DependencyInventory, InventoryError> {
    if members.iter().any(NodeMember::declares_packages) {
        let bun = project.build_tool == BuildTool::Bun;
        let binary = if bun && lock_root.join(BUN_BINARY).is_file() { format!("; {BUN_BINARY} is binary and cannot be read") } else { String::new() };
        let fix = if bun { "run `bun install --save-text-lockfile`".to_owned() } else { format!("run `{} install`", project.build_tool.executable()) };
        let subject = lock_names(project.build_tool).last().copied().unwrap_or("package-lock.json");
        return Err(InventoryError::new(&project.root.to_string_lossy(), subject, &format!("the project declares dependencies and has no lockfile{binary}"), &fix));
    }
    log::debug!("event=dependency-source source=none reason=no-dependencies");
    Ok(DependencyInventory::new(members.iter().map(|member| ModuleDependencies::new(&member.path, Vec::new())).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn yarn_reason(lock: &str) -> String {
        let (project, root) = project(&[MANIFEST, ("yarn.lock", lock)], BuildTool::Yarn);
        let error = NodeDependencySource.read(&project).unwrap_err();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        format!("{}|{}", error.subject, error.reason)
    }

    fn project(files: &[(&str, &str)], tool: BuildTool) -> (Project, std::path::PathBuf) {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-node-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(&root).unwrap();
        for (name, content) in files {
            fs::write(root.join(name), content).unwrap();
        }
        (Project::new(root.clone(), tool, false), root)
    }

    fn reason(files: &[(&str, &str)]) -> String {
        let (project, root) = project(files, BuildTool::Npm);
        let error = NodeDependencySource.read(&project).unwrap_err();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        format!("{}|{}", error.subject, error.reason)
    }

    const MANIFEST: (&str, &str) = ("package.json", r#"{"dependencies":{"a":"1.0.0"},"peerDependencies":{"p":"1"}}"#);

    #[test]
    fn a_project_with_dependencies_needs_a_lockfile() {
        assert_eq!(reason(&[MANIFEST]), "package-lock.json|the project declares dependencies and has no lockfile");
    }

    #[test]
    fn a_project_without_dependencies_has_an_empty_module() {
        let (project, root) = project(&[("package.json", r#"{"peerDependencies":{"p":"1"}}"#)], BuildTool::Npm);
        let inventory = NodeDependencySource.read(&project).unwrap();
        assert_eq!((inventory.modules.len(), inventory.entry_count()), (1, 0));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    #[test]
    fn a_broken_lockfile_names_the_problem() {
        assert_eq!(reason(&[MANIFEST, ("package-lock.json", "{")]), "package-lock.json|it is not valid JSON");
        assert_eq!(reason(&[MANIFEST, ("package-lock.json", "[]")]), "package-lock.json|it is not a JSON object");
        assert_eq!(reason(&[MANIFEST, ("package-lock.json", r#"{"lockfileVersion":4}"#)]), "package-lock.json|unsupported lockfileVersion 4");
        assert_eq!(reason(&[MANIFEST, ("package-lock.json", r"{}")]), "package-lock.json|unsupported lockfileVersion null");
        assert_eq!(reason(&[MANIFEST, ("package-lock.json", r#"{"lockfileVersion":"x"}"#)]), "package-lock.json|unsupported lockfileVersion x");
        assert_eq!(reason(&[MANIFEST, ("package-lock.json", r#"{"lockfileVersion":3}"#)]), "package-lock.json|it has no packages section");
    }

    #[test]
    fn a_declared_package_missing_from_the_lockfile_is_an_error_but_a_peer_is_not() {
        let lock = r#"{"lockfileVersion":3,"packages":{"":{},"node_modules/other":{"version":"1.0.0"}}}"#;
        assert_eq!(reason(&[MANIFEST, ("package-lock.json", lock)]), "package-lock.json|the lockfile has no entry for a declared in package.json");
    }

    #[test]
    fn a_missing_lockfile_names_the_file_and_the_fix_of_the_package_manager() {
        let (pnpm, root) = project(&[MANIFEST], BuildTool::Pnpm);
        let error = NodeDependencySource.read(&pnpm).unwrap_err();
        assert_eq!((error.subject.as_str(), error.fix.as_str()), ("pnpm-lock.yaml", "run `pnpm install`"));
        let (bun, bun_root) = project(&[MANIFEST, ("bun.lockb", "binary")], BuildTool::Bun);
        let error = NodeDependencySource.read(&bun).unwrap_err();
        assert_eq!((error.reason.as_str(), error.fix.as_str()), ("the project declares dependencies and has no lockfile; bun.lockb is binary and cannot be read", "run `bun install --save-text-lockfile`"));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&bun_root));
    }

    #[test]
    fn a_yarn_lockfile_must_say_which_yarn_wrote_it() {
        assert_eq!(yarn_reason("something else"), "yarn.lock|it is neither a Yarn classic nor a Yarn Berry lockfile");
        assert_eq!(yarn_reason("# yarn lockfile v1\nx:\n"), "yarn.lock|line 2 is not a package descriptor");
    }

    #[test]
    fn a_broken_lockfile_of_each_package_manager_is_named() {
        for (tool, file, reason) in [(BuildTool::Pnpm, "pnpm-lock.yaml", "line 1 has a shape"), (BuildTool::Bun, "bun.lock", "it is not valid JSON")] {
            let (project, root) = project(&[MANIFEST, (file, "{")], tool);
            let error = NodeDependencySource.read(&project).unwrap_err();
            ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
            assert_eq!((error.subject.as_str(), error.reason.starts_with(reason)), (file, true), "{file}: {}", error.reason);
        }
    }

    #[test]
    fn nested_and_linked_packages_resolve_like_node_does() {
        let lock = r#"{"lockfileVersion":3,"packages":{
            "":{},
            "node_modules/a":{"version":"1.0.0","resolved":"https://r.example/a/-/a-1.0.0.tgz","dependencies":{"b":"2"},"optionalDependencies":{"gone":"1"}},
            "node_modules/a/node_modules/b":{"version":"2.0.0","resolved":"git+https://x/b.git"},
            "node_modules/b":{"version":"1.5.0"},
            "node_modules/linked":{"resolved":"../linked","link":true},
            "node_modules/@s/n":{"name":"@s/n","version":"3.0.0"}}}"#;
        let (project, root) = project(&[("package.json", r#"{"dependencies":{"a":"1","@s/n":"3"},"devDependencies":{"b":"1.5.0"}}"#), ("package-lock.json", lock)], BuildTool::Npm);
        let inventory = NodeDependencySource.read(&project).unwrap();
        let entries: Vec<String> = inventory.modules[0].dependencies.iter().map(|d| format!("{} {} {} {}", d.id.name, d.id.version, d.released, d.direct())).collect();
        assert_eq!(entries, vec!["@s/n 3.0.0 true true", "a 1.0.0 true true", "b 1.5.0 true true", "b 2.0.0 false false"]);
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    #[test]
    fn a_lockfile_in_a_workspace_root_above_the_project_is_read_up_to_the_repository_root() {
        let repo = std::env::temp_dir().join(format!("ward-nodewalk-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&repo));
        fs::create_dir_all(repo.join("web")).unwrap();
        fs::write(repo.join("web/package.json"), MANIFEST.1).unwrap();
        fs::write(repo.join("package-lock.json"), "{").unwrap();
        let mut project = Project::new(repo.join("web"), BuildTool::Npm, false);
        assert!(NodeDependencySource.read(&project).unwrap_err().reason.contains("no lockfile"));
        project.repository_root = repo.clone();
        let error = NodeDependencySource.read(&project).unwrap_err();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&repo));
        assert_eq!((error.subject.as_str(), error.reason.as_str()), ("../package-lock.json", "it is not valid JSON"));
    }
}
