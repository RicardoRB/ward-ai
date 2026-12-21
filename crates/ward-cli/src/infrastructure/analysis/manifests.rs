//! Reads the manifest files of a project, such as `package.json`, from the working tree. It walks
//! the folders that source reads walk, so `node_modules` and hidden folders are never walked; the
//! manifests of the packages installed directly under `node_modules` are read on their own.

use crate::application::analysis::ProjectManifests;
use crate::domain::config::WardError;
use crate::domain::process::CommandExecutor;
use crate::infrastructure::format::{git_ignored, skips_directory};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;
use std::rc::Rc;
use ward_analysis_engine::domain::rule::{ProjectFiles, is_wanted, leads_to_wanted};

const NODE_MODULES: &str = "node_modules";
const MANIFEST: &str = "package.json";

/// The manifests of the working tree, without the files that Git ignores.
pub struct FileSystemManifests {
    executor: Rc<dyn CommandExecutor>,
}

impl FileSystemManifests {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> FileSystemManifests {
        FileSystemManifests { executor }
    }
}

impl ProjectManifests for FileSystemManifests {
    fn read(&self, root: &Path, names: &BTreeSet<String>) -> Result<ProjectFiles, WardError> {
        if names.is_empty() {
            return Ok(ProjectFiles::empty());
        }
        let ignored = git_ignored(self.executor.as_ref(), root);
        let mut found = Found {
            names,
            ignored: &ignored,
            texts: BTreeMap::new(),
            existing: BTreeSet::new(),
        };
        walk(root, root, &mut found).map_err(|error| match error {
            WalkError::Io => unlisted(root),
            WalkError::Ward(error) => error,
        })?;
        add_installed(root, &mut found.texts)?;
        log::debug!(
            "event=manifests-read manifests={} files={}",
            found.texts.len(),
            found.existing.len()
        );
        Ok(ProjectFiles::with_existing(found.texts, found.existing))
    }
}

/// What the walk collects: the texts of the wanted files, and the path of every file.
struct Found<'a> {
    names: &'a BTreeSet<String>,
    ignored: &'a BTreeSet<String>,
    texts: BTreeMap<String, String>,
    existing: BTreeSet<String>,
}

fn walk(root: &Path, directory: &Path, found: &mut Found<'_>) -> Result<(), WalkError> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if kind.is_dir() {
            if !skips_directory(&name) || leads_to_wanted(found.names, &relative(root, &path)) {
                walk(root, &path, found)?;
            }
        } else if kind.is_file() {
            visit(&path, &relative(root, &path), &name, found)?;
        }
    }
    Ok(())
}

/// Records that the file exists, and reads it when its name is wanted and Git does not ignore it.
fn visit(path: &Path, relative: &str, name: &str, found: &mut Found<'_>) -> Result<(), WalkError> {
    found.existing.insert(relative.to_owned());
    if !is_wanted(found.names, relative) || covers(found.ignored, relative) {
        return Ok(());
    }
    if let Some(text) = read(path, relative, found.names.contains(name))? {
        found.texts.insert(relative.to_owned(), text);
    }
    Ok(())
}

/// An exact manifest name must be text; a glob match that is not text is skipped.
fn read(path: &Path, relative: &str, exact: bool) -> Result<Option<String>, WalkError> {
    match fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(Some(text)),
            Err(_) if exact => Err(WalkError::Ward(WardError::new(format!(
                "Could not read {relative}: it is not valid UTF-8 text."
            )))),
            Err(_) => {
                log::warn!(
                    "ward: skipped a manifest that is not valid UTF-8 text, so it is not analysed."
                );
                Ok(None)
            }
        },
        Err(_) => Err(WalkError::Ward(unreadable(relative))),
    }
}

/// Adds the `package.json` of each package installed directly under `node_modules`, and of each
/// scoped package, and nothing else under it. Git ignores `node_modules`, so these are not filtered.
fn add_installed(root: &Path, texts: &mut BTreeMap<String, String>) -> Result<(), WardError> {
    let modules = root.join(NODE_MODULES);
    if !modules.is_dir() {
        return Ok(());
    }
    let listing = || {
        WardError::new(format!(
            "Could not list the installed packages under {}.",
            modules.display()
        ))
    };
    for entry in fs::read_dir(&modules).map_err(|_| listing())? {
        let path = entry.map_err(|_| listing())?.path();
        let scoped = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('@'));
        if scoped {
            add_scoped(root, &path, texts).map_err(|_| listing())?;
        } else {
            add_manifest(root, &path, texts);
        }
    }
    Ok(())
}

fn add_scoped(root: &Path, scope: &Path, texts: &mut BTreeMap<String, String>) -> io::Result<()> {
    if !scope.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(scope)? {
        add_manifest(root, &entry?.path(), texts);
    }
    Ok(())
}

/// Reads an installed manifest; one that is not text is skipped.
fn add_manifest(root: &Path, directory: &Path, texts: &mut BTreeMap<String, String>) {
    let manifest = directory.join(MANIFEST);
    if !manifest.is_file() {
        return;
    }
    match fs::read_to_string(&manifest) {
        Ok(text) => {
            texts.insert(relative(root, &manifest), text);
        }
        Err(_) => log::warn!(
            "ward: skipped an installed package manifest that could not be read as text."
        ),
    }
}

/// Whether Git ignores `path` itself or one of the folders above it.
fn covers(ignored: &BTreeSet<String>, path: &str) -> bool {
    ignored.contains(path)
        || path
            .match_indices('/')
            .any(|(slash, _)| ignored.contains(&path[..=slash]))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn unlisted(root: &Path) -> WardError {
    WardError::new(format!(
        "Could not read the manifest files under {}.",
        root.display()
    ))
}

fn unreadable(relative: &str) -> WardError {
    WardError::new(format!("Could not read {relative}."))
}

/// A walk that failed: a folder that cannot be listed, or a wanted file that cannot be read.
enum WalkError {
    Io,
    Ward(WardError),
}

impl From<io::Error> for WalkError {
    fn from(_: io::Error) -> Self {
        WalkError::Io
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::{CommandExecutor, CommandResult};
    use std::path::PathBuf;
    use std::time::Duration;

    struct NoGit;

    impl CommandExecutor for NoGit {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            CommandResult::finished(128, "", "not a repository", Duration::ZERO)
        }
    }

    fn project(files: &[(&str, &[u8])]) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ward-manifests-{}-{}",
            std::process::id(),
            files.len()
        ));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        for (path, text) in files {
            let file = root.join(path);
            fs::create_dir_all(file.parent().expect("parent")).expect("folder");
            fs::write(file, text).expect("file");
        }
        root
    }

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn reads_the_wanted_files_and_lists_every_other_file() {
        let root = project(&[
            ("package.json", b"{}"),
            ("packages/a/package.json", b"{\"name\":\"a\"}"),
            ("packages/a/tsconfig.app.json", b"{}"),
            ("src/style.css", b"body {}"),
            ("node_modules/eslint/package.json", b"{\"bin\":\"x\"}"),
            ("node_modules/@scope/tool/package.json", b"{}"),
            ("node_modules/eslint/lib/package.json", b"{}"),
            (".hidden/package.json", b"{}"),
            ("dist/package.json", b"{}"),
        ]);
        let files = FileSystemManifests::new(Rc::new(NoGit))
            .read(&root, &names(&["package.json", "tsconfig.*.json"]))
            .expect("read");
        let read: Vec<&str> = files.paths().collect();
        assert_eq!(
            read,
            [
                "node_modules/@scope/tool/package.json",
                "node_modules/eslint/package.json",
                "package.json",
                "packages/a/package.json",
                "packages/a/tsconfig.app.json"
            ]
        );
        assert!(files.contains("src/style.css"));
        assert!(!files.contains("dist/package.json") && !files.contains(".hidden/package.json"));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn a_path_pattern_enters_the_hidden_folder_it_names_and_no_other() {
        let root = project(&[
            (".github/workflows/ci.yml", b"run: a"),
            (".github/workflows/deep/x.yml", b"run: b"),
            (".husky/pre-commit", b"c"),
            (".vscode/settings.json", b"{}"),
        ]);
        let files = FileSystemManifests::new(Rc::new(NoGit))
            .read(&root, &names(&[".github/workflows/*.yml", ".husky/*"]))
            .expect("read");
        let read: Vec<&str> = files.paths().collect();
        assert_eq!(read, [".github/workflows/ci.yml", ".husky/pre-commit"]);
        assert!(!files.contains(".vscode/settings.json"));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn no_names_read_nothing_and_an_exact_manifest_must_be_text() {
        let root = project(&[("package.json", &[0xff, 0xfe]), ("a/b.json", &[0xff])]);
        let manifests = FileSystemManifests::new(Rc::new(NoGit));
        assert_eq!(
            manifests.read(&root, &BTreeSet::new()).expect("read"),
            ProjectFiles::empty()
        );
        let error = manifests
            .read(&root, &names(&["package.json"]))
            .expect_err("not text");
        assert!(
            error.0.contains("package.json: it is not valid UTF-8 text"),
            "{}",
            error.0
        );
        let skipped = manifests
            .read(&root, &names(&["*.json"]))
            .expect("a glob match that is not text is skipped");
        assert_eq!(skipped.paths().count(), 0);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(root));
    }

    #[test]
    fn git_ignored_files_and_folders_are_not_read() {
        let ignored = names(&["gen/", "out.json"]);
        assert!(covers(&ignored, "gen/a/package.json"));
        assert!(covers(&ignored, "out.json"));
        assert!(!covers(&ignored, "src/gen.json"));
    }
}
