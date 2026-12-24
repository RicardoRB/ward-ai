//! Finds the project of a directory from its build files, as 0.12.x does: the first marker of a
//! directory decides its project, a directory listed as a module belongs to the outermost build
//! that lists it, and a `ward.toml` with no manifest is a sources-only project.

use super::{cargo, dotnet, gradle, maven, node, python, swift, walk};
use crate::domain::paths;
use crate::domain::project::{BuildTool, Framework, Language, Project, ProjectInspection};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const WARD_TOML: &str = "ward.toml";
const GIT: &str = ".git";
const POM: &str = "pom.xml";

#[derive(Default)]
pub struct FileSystemProjectInspection;

impl ProjectInspection for FileSystemProjectInspection {
    fn detect(&self, start: &Path) -> Option<Project> {
        let absolute = std::path::absolute(start).ok()?;
        let from = paths::normalize(&absolute);
        let limit = search_limit(&from);
        let project = from
            .ancestors()
            .scan(false, |done, dir| {
                let reached = *done;
                *done = limit.as_deref() == Some(dir);
                (!reached).then_some(dir)
            })
            .find_map(detected_at)?;
        log::debug!("event=project-detection status=found");
        Some(in_repository(aggregator_of(project, limit.as_deref())))
    }
}

/// Records the nearest enclosing directory with a `.git` entry as the repository root.
pub(super) fn in_repository(project: Project) -> Project {
    match repository_root(&project.root) {
        Some(repository_root) => Project { repository_root, ..project },
        None => project,
    }
}

/// The directory of a `ward.toml` at the start, else the Git top-level above it.
fn search_limit(start: &Path) -> Option<PathBuf> {
    if start.join(WARD_TOML).is_file() {
        return Some(start.to_path_buf());
    }
    repository_root(start)
}

fn repository_root(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|dir| dir.join(GIT).exists()).map(Path::to_path_buf)
}

/// The project whose build file is in `dir`, if any.
pub(super) fn project_in(dir: &Path) -> Option<Project> {
    project_at(dir).map(in_repository)
}

fn detected_at(dir: &Path) -> Option<Project> {
    project_at(dir).or_else(|| sources_only(dir))
}

/// The project whose marker file is in `dir`: the first marker decides, then the listed names.
fn project_at(dir: &Path) -> Option<Project> {
    let marked = marker_project(dir).or_else(|| listed_project(dir))?;
    Some(own_language(dir, marked))
}

fn marker_project(dir: &Path) -> Option<Project> {
    let has = |file: &str| dir.join(file).is_file();
    if has(POM) {
        Some(maven::project_at(dir))
    } else if gradle::has_build(dir) {
        Some(gradle::project_at(dir))
    } else if has(node::TSCONFIG) || has(node::PACKAGE_JSON) {
        Some(node::project_at(dir))
    } else if python::has_build_file(dir) {
        python::project_at(dir)
    } else if has("go.mod") {
        Some(Project::new(dir.to_path_buf(), Language::Go, BuildTool::Go, Framework::None))
    } else if has(cargo::MANIFEST) {
        Some(cargo::project_at(dir))
    } else if gradle::has_settings(dir) {
        Some(gradle::project_at(dir))
    } else {
        None
    }
}

/// The Python requirements, Swift or .NET project that no fixed marker names, from the listing.
fn listed_project(dir: &Path) -> Option<Project> {
    // An unreadable directory holds no project.
    let names: Vec<String> = fs::read_dir(dir).ok()?.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    if names.iter().any(|name| name.starts_with("requirements") && name.ends_with(".txt")) {
        return python::project_at(dir);
    }
    swift::project_at(dir, &names).or_else(|| dotnet::project_at(dir, &names))
}

/// A Node project holding a Python build file that a Node workspace lists is the Python project of
/// that member.
fn own_language(dir: &Path, project: Project) -> Project {
    let node_project = matches!(project.language, Language::TypeScript | Language::JavaScript);
    if node_project && python::has_marker(dir) && listed_by_ancestor(dir) {
        return python::project_at(dir).unwrap_or(project);
    }
    project
}

fn listed_by_ancestor(dir: &Path) -> bool {
    for ancestor in dir.ancestors().skip(1) {
        if ancestor.join(node::PACKAGE_JSON).is_file() && node::lists_by_pattern(ancestor, dir) {
            return true;
        }
        if ancestor.join(GIT).exists() {
            return false;
        }
    }
    false
}

/// The outermost build, up to `limit` and the Git top-level, that lists the project as a module.
fn aggregator_of(project: Project, limit: Option<&Path>) -> Project {
    let mut result = project;
    let mut dir = result.root.clone();
    while let Some(parent) = dir.parent().map(Path::to_path_buf) {
        if limit == Some(dir.as_path()) || dir.join(GIT).exists() {
            break;
        }
        if is_module_of(&parent, &result.root) {
            result = project_at(&parent).unwrap_or(result);
        }
        dir = parent;
    }
    result
}

/// Whether `candidate` belongs to the build at `aggregator`: below its Gradle settings file, in its
/// Maven `<modules>`, matched by its Node workspace patterns, listed by a uv workspace, a Cargo
/// workspace or a .NET solution.
// shortcut: any Gradle build below a settings file is a module, so a custom projectDir outside the
// settings root is missed; read include() and projectDir if that layout shows up.
fn is_module_of(aggregator: &Path, candidate: &Path) -> bool {
    if aggregator == candidate || !candidate.starts_with(aggregator) {
        return false;
    }
    (gradle::has_settings(aggregator) && gradle::is_build(candidate))
        || maven::modules(aggregator).iter().any(|module| module == candidate)
        || node::is_member(aggregator, candidate)
        || python::is_member(aggregator, candidate)
        || cargo::is_member(aggregator, candidate)
        || dotnet::is_member(aggregator, candidate)
}

/// The project of a directory with `ward.toml` and no manifest: no build tool, and the languages of
/// the projects below it (Java when it has none).
fn sources_only(dir: &Path) -> Option<Project> {
    if !dir.join(WARD_TOML).is_file() {
        return None;
    }
    let nested = projects_below(dir);
    let languages: BTreeSet<Language> = nested.iter().flat_map(|project| project.languages.iter().copied()).collect();
    let primary = nested.first().map_or(Language::Java, |project| project.language);
    let project = Project::new(dir.to_path_buf(), primary, BuildTool::None, Framework::None);
    // A project that holds no other project counts as its primary language alone.
    Some(if languages.is_empty() { project } else { Project { languages: languages.into_iter().collect(), ..project } })
}

/// The projects at most four directories below `root`, without the modules of another project, by
/// root and language name.
pub(super) fn projects_below(root: &Path) -> Vec<Project> {
    scan(root).1
}

/// The candidate projects at most four directories below `root`, `root` included, and those that
/// are no module of another candidate, by root and language name.
pub(super) fn scan(root: &Path) -> (Vec<Project>, Vec<Project>) {
    let mut candidates: Vec<Project> = Vec::new();
    for dir in walk::directories_below(root, walk::MAX_SEARCH_DEPTH) {
        if let Some(project) = project_at(&dir) {
            let python_too = matches!(project.language, Language::TypeScript | Language::JavaScript) && python::has_marker(&dir);
            candidates.push(project);
            candidates.extend(python_too.then(|| python::project_at(&dir)).flatten());
        }
    }
    candidates.dedup();
    let roots: Vec<PathBuf> = candidates.iter().map(|project| project.root.clone()).collect();
    let mut kept: Vec<Project> = candidates.iter().filter(|project| !roots.iter().any(|other| is_module_of(other, &project.root))).cloned().collect();
    kept.sort_by(|left, right| left.root.cmp(&right.root).then(left.language.name().cmp(right.language.name())));
    (candidates, kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp(label: &str) -> PathBuf {
        let dir = fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("ward-cli-{label}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_directory_with_ward_toml_and_no_manifest_is_a_sources_only_project() {
        let dir = temp("sources");
        fs::write(dir.join("ward.toml"), "version = 2").unwrap();
        let project = FileSystemProjectInspection.detect(&dir).unwrap();
        assert_eq!((project.root, project.language, project.build_tool), (dir.clone(), Language::Java, BuildTool::None));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_gradle_root_with_only_a_settings_file_is_the_project_of_its_modules() {
        let dir = temp("settings-only");
        fs::create_dir_all(dir.join("app")).unwrap();
        fs::write(dir.join("settings.gradle.kts"), "include(\"app\")").unwrap();
        fs::write(dir.join("app/build.gradle.kts"), "plugins { application }").unwrap();
        for start in [dir.clone(), dir.join("app")] {
            let project = FileSystemProjectInspection.detect(&start).unwrap();
            assert_eq!((project.root, project.build_tool), (dir.clone(), BuildTool::Gradle));
        }
        fs::write(dir.join("package.json"), "{}").unwrap();
        assert_ne!(project_at(&dir).unwrap().build_tool, BuildTool::Gradle);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_python_build_file_makes_a_python_project_found_from_a_subdirectory() {
        let dir = temp("python");
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("src/pkg")).unwrap();
        fs::write(dir.join("pyproject.toml"), "[project]\nname = \"x\"\n").unwrap();
        let project = FileSystemProjectInspection.detect(&dir.join("src/pkg")).unwrap();
        assert_eq!((project.root, project.language, project.build_tool), (dir.clone(), Language::Python, BuildTool::Pip));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_search_stops_at_the_repository_root_and_at_a_ward_toml() {
        let outer = temp("outer");
        fs::write(outer.join("pyproject.toml"), "").unwrap();
        let repo = outer.join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        assert!(FileSystemProjectInspection.detect(&repo).is_none());
        let nested = repo.join("app");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("ward.toml"), "version = 2").unwrap();
        let project = FileSystemProjectInspection.detect(&nested).unwrap();
        assert_eq!(project.root, nested);
        fs::remove_dir_all(outer).unwrap();
    }

    #[test]
    fn a_missing_directory_has_no_project() {
        assert!(FileSystemProjectInspection.detect(Path::new("/nonexistent-ward-cli-dir")).is_none());
    }

    fn detect_in(label: &str, files: &[(&str, &str)], start: &str) -> Project {
        let dir = temp(label);
        fs::create_dir_all(dir.join(".git")).unwrap();
        for (name, text) in files {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let project = FileSystemProjectInspection.detect(&dir.join(start)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        Project { root: project.root.strip_prefix(&dir).unwrap().to_path_buf(), ..project }
    }

    #[test]
    fn maven_reads_the_framework_the_languages_and_the_wrapper() {
        let pom = "<project><!-- <groupId>io.quarkus</groupId> --><groupId>io.micronaut.core</groupId></project>";
        let project = detect_in("mvn", &[("pom.xml", pom), ("mvnw", ""), ("src/main/kotlin/A.kt", "")], ".");
        assert_eq!((project.build_tool, project.framework, project.language), (BuildTool::Maven, Framework::Micronaut, Language::Kotlin));
        assert!(project.wrapper);
        let both = detect_in("mvn2", &[("pom.xml", "<project/>"), ("src/main/java/A.java", ""), ("m/src/main/kotlin/K.kt", "")], ".");
        assert_eq!(both.languages, vec![Language::Java, Language::Kotlin]);
    }

    #[test]
    fn a_maven_module_belongs_to_the_aggregator_that_lists_it() {
        let files = [("pom.xml", "<project><modules><module>a/pom.xml</module></modules></project>"), ("a/pom.xml", "<project/>")];
        assert_eq!(detect_in("agg", &files, "a").root, PathBuf::new());
        let unlisted = [("pom.xml", "<project/>"), ("a/pom.xml", "<project/>")];
        assert_eq!(detect_in("agg2", &unlisted, "a").root, PathBuf::from("a"));
    }

    #[test]
    fn gradle_prefers_android_and_a_settings_file_makes_its_builds_modules() {
        let android = [("build.gradle", "id 'com.android.application'"), ("gradlew", "")];
        assert_eq!(detect_in("g1", &android, ".").framework, Framework::Android);
        let multi = [("settings.gradle", ""), ("build.gradle", ""), ("s/build.gradle.kts", "implementation(\"io.ktor:x\")")];
        assert_eq!(detect_in("g2", &multi, "s").root, PathBuf::new());
        assert_eq!(detect_in("g3", &[("build.gradle", "io.javalin")], ".").framework, Framework::Javalin);
    }

    #[test]
    fn node_reads_the_manager_version_framework_and_task_runner() {
        let manifest = r#"{"packageManager":"yarn@4","engines":{"node":">=18.2"},"dependencies":{"svelte":"1","express":"1"}}"#;
        let project = detect_in("n1", &[("package.json", manifest), ("turbo.json", "{}"), ("bun.lock", "")], ".");
        assert_eq!((project.build_tool, project.framework, project.language_version.as_str()), (BuildTool::Yarn, Framework::Svelte, "18"));
        assert_eq!((project.language, project.task_runner), (Language::JavaScript, crate::domain::project::TaskRunner::Turbo));
        let locked = detect_in("n2", &[("package.json", "{bad"), ("tsconfig.json", "{}"), ("bun.lockb", ""), (".nvmrc", "v20.1.2")], ".");
        assert_eq!((locked.build_tool, locked.language, locked.language_version.as_str()), (BuildTool::Bun, Language::TypeScript, "20"));
        assert_eq!(detect_in("n3", &[("package.json", "{}"), (".node-version", "lts/*")], ".").language_version, "24");
    }

    #[test]
    fn node_workspaces_list_members_by_pattern_and_make_a_typescript_root() {
        let files = [("package.json", r#"{"workspaces":{"packages":["apps/*","!apps/x"]}}"#), ("apps/web/package.json", "{}"), ("apps/web/tsconfig.json", "{}")];
        let member = detect_in("w1", &files, "apps/web");
        assert_eq!((member.root, member.language), (PathBuf::new(), Language::TypeScript));
        let pnpm = [("package.json", "{}"), ("pnpm-workspace.yaml", "packages:\n  - 'libs/*'\nother:\n  - x\n"), ("libs/a/package.json", "{}")];
        assert_eq!(detect_in("w2", &pnpm, "libs/a").root, PathBuf::new());
    }

    #[test]
    fn cargo_go_swift_and_dotnet_markers_make_their_projects() {
        let cargo = [("Cargo.toml", "[workspace]\nmembers = [\"c/*\"]\n"), ("c/a/Cargo.toml", "")];
        assert_eq!(detect_in("c1", &cargo, "c/a").build_tool, BuildTool::Cargo);
        assert_eq!(detect_in("c2", &[("go.mod", "")], ".").language, Language::Go);
        let swift = detect_in("s1", &[("Package.swift", "// swift-tools-version: 5.9"), ("Podfile", "")], ".");
        assert_eq!((swift.build_tool, swift.language_version.as_str(), swift.wrapper), (BuildTool::SwiftPm, "5.9", true));
        let xcode = detect_in("s2", &[("A.xcodeproj/project.pbxproj", "SWIFT_VERSION = 5.9; SWIFT_VERSION = 6.1;")], ".");
        assert_eq!((xcode.build_tool, xcode.language_version.as_str()), (BuildTool::Xcode, "6.1"));
        assert_eq!(detect_in("s3", &[("project.yml", "")], ".").build_tool, BuildTool::XcodeGen);
        assert_eq!(detect_in("s4", &[("Workspace.swift", "")], ".").build_tool, BuildTool::Tuist);
        let solution = [("A.sln", "Project(\"x\") = \"A\", \"src\\A\\A.csproj\", \"{1}\""), ("src/A/A.csproj", "")];
        let member = detect_in("d1", &solution, "src/A");
        assert_eq!((member.build_tool, member.root), (BuildTool::Dotnet, PathBuf::new()));
    }

    #[test]
    fn python_requirements_a_venv_and_uv_workspaces_are_projects_of_their_own() {
        assert_eq!(detect_in("p1", &[("requirements-dev.txt", "flask")], ".").framework, Framework::Flask);
        assert!(detect_in("p2", &[("setup.py", ""), (".venv/x", "")], ".").wrapper);
        let uv = [("pyproject.toml", "[tool.uv.workspace]\nmembers = [\"p/*\"]\n"), ("p/a/pyproject.toml", "")];
        assert_eq!(detect_in("p3", &uv, "p/a").root, PathBuf::new());
        let own = [("package.json", r#"{"workspaces":["svc"]}"#), ("svc/package.json", "{}"), ("svc/pyproject.toml", "")];
        assert_eq!(detect_in("p4", &own, "svc").language, Language::Python);
    }

    #[test]
    fn a_sources_only_root_takes_the_languages_of_the_projects_below_it() {
        let files = [("ward.toml", "version = 2"), ("a/package.json", "{}"), ("b/pom.xml", "<project/>")];
        let project = detect_in("so", &files, ".");
        assert_eq!((project.build_tool, project.languages), (BuildTool::None, vec![Language::Java, Language::JavaScript]));
    }
}
