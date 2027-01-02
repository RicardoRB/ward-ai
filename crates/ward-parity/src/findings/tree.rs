//! The tree both binaries analyse: the `testdata/` and `crates/` of the source, plus a copy of each
//! fixture that only reports at a particular path (a `filename.txt`, a `project/` folder, an Android
//! resource), at that path. Without the copy those rules have no finding to lose.

use crate::run::copy_tree;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Build outputs and caches a working copy holds, which are no sources.
const SKIPPED: [&str; 5] = ["target", ".ward", "node_modules", ".git", ".gradle"];
/// Where the placed copies stand in the tree.
pub const PLACED: &str = "testdata/placed";

/// Copies the sources of `source` to `tree` and places the fixtures.
pub fn prepare(source: &Path, tree: &Path) -> Result<(), String> {
    for top in ["testdata", "crates"] {
        let from = source.join(top);
        if !from.is_dir() {
            return Err(format!("{} has no {top}/ to analyse", source.display()));
        }
        copy_tree(&from, &tree.join(top), &SKIPPED).map_err(|e| format!("{top}: {e}"))?;
    }
    place(tree).map_err(|error| format!("placing fixtures: {error}"))
}

fn sorted(directory: &Path) -> io::Result<Vec<PathBuf>> {
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths = fs::read_dir(directory)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<io::Result<Vec<_>>>()?;
    paths.sort();
    Ok(paths)
}

fn name(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}

fn place(tree: &Path) -> io::Result<()> {
    for language in sorted(&tree.join("testdata/rules"))? {
        for rule in sorted(&language)? {
            let target = tree.join(PLACED).join(name(&language)).join(name(&rule));
            place_rule(&rule, &target)?;
        }
    }
    Ok(())
}

/// A fixture file of a rule folder that holds code, as opposed to its expectations and options.
fn is_case(path: &Path) -> bool {
    let file = name(path);
    let case = file.starts_with("violating") || file.starts_with("passing");
    case && path.is_file() && !file.ends_with(".txt") && !file.ends_with(".toml")
}

fn stem(path: &Path) -> &str {
    path.file_stem().and_then(|n| n.to_str()).unwrap_or_default()
}

/// The path the case `case` of the folder `rule` must stand at, when it matters.
pub(super) fn wanted(rule: &Path, case: &Path, android: bool) -> Option<PathBuf> {
    let stem = stem(case);
    let (kind, variant) = stem.split_once('-').unwrap_or((stem, ""));
    let suffix = if variant.is_empty() { String::new() } else { format!("-{variant}") };
    let named = [
        format!("filename-{kind}{suffix}.txt"),
        format!("filename{suffix}.txt"),
        format!("path-{kind}{suffix}.txt"),
        format!("path{suffix}.txt"),
        "filename.txt".to_owned(),
        "path.txt".to_owned(),
    ];
    let listed = named.iter().find_map(|file| fs::read_to_string(rule.join(file)).ok());
    match listed {
        Some(text) => relative(text.trim()),
        None if android => android_path(case),
        None if rule.join("project").is_dir() => case.file_name().map(PathBuf::from),
        None => None,
    }
}

/// A listed path that stays below the folder it is joined to.
fn relative(text: &str) -> Option<PathBuf> {
    let path = PathBuf::from(text);
    let inside = path.components().all(|c| matches!(c, Component::Normal(_)));
    (inside && !text.is_empty()).then_some(path)
}

/// Where Android reads a file of this content.
fn android_path(case: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(case).ok()?;
    let path = if text.contains("<manifest") {
        "AndroidManifest.xml"
    } else if text.contains("<network-security-config") {
        "res/xml/network_security_config.xml"
    } else if text.contains("<menu") {
        "res/menu/menu.xml"
    } else if text.contains("<resources") {
        "res/values/strings.xml"
    } else {
        "res/layout/main.xml"
    };
    Some(PathBuf::from(path))
}

/// Places each case of one rule folder under its own directory, next to the project files.
fn place_rule(rule: &Path, target: &Path) -> io::Result<()> {
    let android = rule.parent().is_some_and(|parent| name(parent) == "android");
    for case in sorted(rule)?.iter().filter(|path| is_case(path)) {
        let Some(path) = wanted(rule, case, android) else {
            continue;
        };
        let root = target.join(stem(case));
        let project = rule.join("project");
        if project.is_dir() {
            copy_tree(&project, &root, &SKIPPED)?;
        }
        let file = root.join(path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(case, file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Scratch;

    fn write(root: &Path, file: &str, text: &str) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_fixture_with_a_filename_or_a_project_is_also_placed_there() {
        let source = Scratch::new("source").unwrap();
        let tree = Scratch::new("tree").unwrap();
        write(source.path(), "crates/a.rs", "");
        write(source.path(), "crates/target/b.rs", "");
        write(source.path(), "testdata/rules/rust/named/violating.rs", "x");
        write(source.path(), "testdata/rules/rust/named/filename.txt", "src/lib.rs\n");
        write(source.path(), "testdata/rules/typescript/p/violating.ts", "x");
        write(source.path(), "testdata/rules/typescript/p/project/package.json", "{}");
        write(source.path(), "testdata/rules/android/backup/violating.xml", "<manifest/>");
        write(source.path(), "testdata/rules/java/plain/violating.java", "x");
        write(source.path(), "testdata/rules/java/escape/violating.java", "x");
        write(source.path(), "testdata/rules/java/escape/filename.txt", "../../out.java");
        prepare(source.path(), tree.path()).unwrap();
        let placed = tree.path().join(PLACED);
        assert!(placed.join("rust/named/violating/src/lib.rs").is_file());
        assert!(placed.join("typescript/p/violating/package.json").is_file());
        assert!(placed.join("typescript/p/violating/violating.ts").is_file());
        assert!(placed.join("android/backup/violating/AndroidManifest.xml").is_file());
        assert!(!placed.join("java").exists());
        assert!(!tree.path().join("crates/target").exists());
    }

    #[test]
    fn a_source_without_sources_is_an_error() {
        let source = Scratch::new("empty").unwrap();
        let tree = Scratch::new("empty-tree").unwrap();
        assert!(prepare(source.path(), tree.path()).unwrap_err().contains("testdata"));
    }
}
