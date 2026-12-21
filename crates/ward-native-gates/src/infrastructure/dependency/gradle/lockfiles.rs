//! `gradle.lockfile` and the legacy `gradle/dependency-locks/*.lockfile` of one project.

use crate::domain::dependency::{DependencyScope, InventoryError};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static LOCK_LINE: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"^([^:=\s]+):([^:=\s]+):([^=\s]+)(?:=(.*))?$"));
/// The capture group of `LOCK_LINE` that holds the configurations after the `=`.
const CONFIGURATIONS_GROUP: usize = 4;
const LOCKFILE: &str = "gradle.lockfile";
const LEGACY: &str = "gradle/dependency-locks";

pub fn exists(dir: &Path) -> bool {
    dir.join(LOCKFILE).is_file() || !legacy(dir).is_empty()
}

/// The lockfile name relative to the root, as the inventory reports it.
pub fn source(dir: &Path, module: &str) -> String {
    let name = if dir.join(LOCKFILE).is_file() { LOCKFILE } else { LEGACY };
    if module.is_empty() { name.to_owned() } else { format!("{module}/{name}") }
}

/// Coordinate `group:name:version` to the configurations that lock it.
pub fn read(project: &str, dir: &Path) -> Result<BTreeMap<String, BTreeSet<String>>, InventoryError> {
    let unreadable = || InventoryError::new(project, LOCKFILE, "it cannot be read", "check its permissions");
    let mut locked = BTreeMap::new();
    let single = dir.join(LOCKFILE);
    if single.is_file() {
        for line in std::fs::read_to_string(&single).map_err(|_| unreadable())?.lines() {
            entry(project, &mut locked, line, "")?;
        }
    }
    for file in legacy(dir) {
        let name = file.file_name().map(|name| name.to_string_lossy().replace(".lockfile", "")).unwrap_or_default();
        for line in std::fs::read_to_string(&file).map_err(|_| unreadable())?.lines() {
            entry(project, &mut locked, line, &name)?;
        }
    }
    Ok(locked)
}

/// The line of `gradle.lockfile` that locks a coordinate; 0 when there is none.
pub fn line(dir: &Path, coordinate: &str) -> usize {
    let Ok(text) = std::fs::read_to_string(dir.join(LOCKFILE)) else { return 0 };
    text.lines().position(|line| line.trim() == coordinate || line.trim().starts_with(&format!("{coordinate}="))).map_or(0, |index| index + 1)
}

fn legacy(dir: &Path) -> Vec<PathBuf> {
    let Ok(listed) = std::fs::read_dir(dir.join(LEGACY)) else { return Vec::new() };
    let mut files: Vec<PathBuf> = listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.to_string_lossy().ends_with(".lockfile")).collect();
    files.sort_by_key(|file| file.to_string_lossy().into_owned());
    files
}

fn entry(project: &str, locked: &mut BTreeMap<String, BTreeSet<String>>, line: &str, configuration: &str) -> Result<(), InventoryError> {
    let text = line.trim();
    if text.is_empty() || text.starts_with('#') || text.starts_with("empty=") {
        return Ok(());
    }
    let Some(found) = LOCK_LINE.captures(text) else {
        return Err(InventoryError::new(project, LOCKFILE, "a line is not group:name:version=configurations", "run `gradle dependencies --write-locks`"));
    };
    let configurations = locked.entry(format!("{}:{}:{}", &found[1], &found[2], &found[3])).or_default();
    if !configuration.is_empty() {
        configurations.insert(configuration.to_owned());
    } else if let Some(list) = found.get(CONFIGURATIONS_GROUP) {
        configurations.extend(list.as_str().split(',').map(str::to_owned));
    }
    Ok(())
}

pub fn scope(configurations: &BTreeSet<String>) -> DependencyScope {
    configurations.iter().map(|name| scope_of(&name.to_lowercase())).reduce(DependencyScope::widest).unwrap_or(DependencyScope::Runtime)
}

fn scope_of(name: &str) -> DependencyScope {
    if name.contains("annotationprocessor") || name.starts_with("kapt") || name.starts_with("ksp") {
        DependencyScope::Development
    } else if name.contains("test") {
        DependencyScope::Test
    } else if name.ends_with("compileclasspath") || name.starts_with("compileonly") {
        DependencyScope::Provided
    } else {
        DependencyScope::Runtime
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_patterns_compile() {
        assert!(LOCK_LINE.compiled());
    }
    use std::fs;

    fn project(files: &[(&str, &str)]) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-gradle-lock-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        for (name, content) in files {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), content).unwrap();
        }
        root
    }

    #[test]
    fn the_single_lockfile_gives_coordinates_configurations_and_lines() {
        let root = project(&[(LOCKFILE, "# comment\ng:a:1.0=compileClasspath,runtimeClasspath\n\ng:b:2=testRuntimeClasspath\nempty=annotationProcessor\n")]);
        let locked = read("p", &root).unwrap();
        let (a, b, missing) = (line(&root, "g:a:1.0"), line(&root, "g:b:2"), line(&root, "g:zzz:1"));
        assert!(exists(&root));
        assert_eq!(source(&root, "m"), "m/gradle.lockfile");
        let _ = fs::remove_dir_all(&root);
        assert_eq!(locked["g:a:1.0"].len(), 2);
        assert_eq!((a, b, missing), (2, 4, 0));
    }

    #[test]
    fn legacy_lockfiles_name_the_configuration_by_their_file() {
        let root = project(&[("gradle/dependency-locks/compileClasspath.lockfile", "g:a:1\n"), ("gradle/dependency-locks/notes.txt", "x")]);
        let locked = read("p", &root).unwrap();
        assert_eq!((exists(&root), line(&root, "g:a:1"), source(&root, "").as_str()), (true, 0, "gradle/dependency-locks"));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(locked["g:a:1"].iter().collect::<Vec<_>>(), ["compileClasspath"]);
        assert!(!exists(Path::new("/nonexistent-ward")));
    }

    #[test]
    fn a_line_that_is_not_a_coordinate_is_an_error() {
        let root = project(&[(LOCKFILE, "not a coordinate\n")]);
        let error = read("p", &root).unwrap_err();
        let _ = fs::remove_dir_all(&root);
        assert_eq!((error.subject.as_str(), error.reason.as_str()), (LOCKFILE, "a line is not group:name:version=configurations"));
    }

    #[test]
    fn the_widest_scope_of_the_configurations_wins() {
        let scope_of_all = |names: &[&str]| scope(&names.iter().map(|name| (*name).to_owned()).collect());
        assert_eq!(scope_of_all(&["testCompileClasspath", "runtimeClasspath"]), DependencyScope::Runtime);
        assert_eq!(scope_of_all(&["compileClasspath", "testRuntimeClasspath"]), DependencyScope::Provided);
        assert_eq!(scope_of_all(&["annotationProcessor", "kaptTest"]), DependencyScope::Development);
        assert_eq!(scope_of_all(&["compileOnly"]), DependencyScope::Provided);
        assert_eq!(scope_of_all(&[]), DependencyScope::Runtime);
    }
}
