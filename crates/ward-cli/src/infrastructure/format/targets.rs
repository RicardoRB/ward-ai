//! Selects the files `ward format` may touch and resolves their `.editorconfig` settings.

use super::editorconfig::{self, EditorConfigFile, FILE_NAME};
use crate::domain::config::WardError;
use crate::domain::format::{FormatTarget, FormatTargets};
use crate::domain::process::CommandExecutor;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use ward_analysis_api::domain::format::FormatOption;
use ward_analysis_api::domain::ir::AnalysisLanguage;

const SKIPPED_DIRECTORIES: [&str; 5] = ["target", "build", "dist", "node_modules", "mutants"];
const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// The project files with their settings from `.editorconfig`.
pub struct EditorConfigFormatTargets {
    executor: Rc<dyn CommandExecutor>,
}

impl EditorConfigFormatTargets {
    #[must_use]
    pub fn new(executor: Rc<dyn CommandExecutor>) -> Self {
        Self { executor }
    }
}

impl FormatTargets for EditorConfigFormatTargets {
    fn select(&self, root: &Path, declared: &BTreeMap<AnalysisLanguage, Vec<FormatOption>>) -> Result<Vec<FormatTarget>, WardError> {
        let ignored = git_ignored(self.executor.as_ref(), root);
        let mut found = BTreeMap::new();
        walk(root, root, declared, &ignored, &mut found)
            .map_err(|_| WardError::new(format!("Could not list the source files under {}.", root.display())))?;
        let mut cache = BTreeMap::new();
        let mut targets = Vec::new();
        for (path, language) in found {
            let settings = resolve(root, &path, declared.get(&language).map_or(&[][..], Vec::as_slice), &mut cache)?;
            if settings.enabled {
                targets.push(FormatTarget { relative_path: path, language, settings });
            }
        }
        Ok(targets)
    }

    fn project_root(&self, start: &Path) -> PathBuf {
        let directory = crate::domain::paths::normalize(&std::path::absolute(start).unwrap_or_else(|_| start.to_path_buf()));
        nearest_with("ward.toml", &directory).or_else(|| nearest_with(".git", &directory)).unwrap_or(directory)
    }
}

fn nearest_with(name: &str, directory: &Path) -> Option<PathBuf> {
    directory.ancestors().find(|candidate| candidate.join(name).exists()).map(Path::to_path_buf)
}

/// The paths git ignores, as `git ls-files` lists them; none when git cannot say.
pub(crate) fn git_ignored(executor: &dyn CommandExecutor, root: &Path) -> BTreeSet<String> {
    let command = ["git", "ls-files", "-o", "-i", "--exclude-standard", "--directory", "-z"].map(str::to_owned);
    let result = executor.execute(&command, root);
    if result.execution_error.is_some() || result.exit_code != 0 {
        return BTreeSet::new();
    }
    result.stdout.split('\0').filter(|part| !part.is_empty()).map(str::to_owned).collect()
}

fn walk(
    root: &Path,
    directory: &Path,
    declared: &BTreeMap<AnalysisLanguage, Vec<FormatOption>>,
    ignored: &BTreeSet<String>,
    found: &mut BTreeMap<String, AnalysisLanguage>,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let relative = relative(root, &path);
        if path.is_dir() {
            if !skips_directory(&name) && !ignored.contains(&format!("{relative}/")) {
                walk(root, &path, declared, ignored, found)?;
            }
        } else if let Some(language) = language_of(&name)
            .filter(|language| declared.contains_key(language) && !ignored.contains(&relative) && path.is_file())
        {
            found.insert(relative, language);
        }
    }
    Ok(())
}

pub(crate) fn skips_directory(name: &str) -> bool {
    name.starts_with('.') || SKIPPED_DIRECTORIES.contains(&name)
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// The languages of a file by its extension, as `FileSystemSourceUnits.language` of 0.12.x lists them.
fn language_of(file_name: &str) -> Option<AnalysisLanguage> {
    let (_, extension) = file_name.rsplit_once('.')?;
    match extension.to_lowercase().as_str() {
        "py" => Some(AnalysisLanguage::Python),
        "java" => Some(AnalysisLanguage::Java),
        "kt" => Some(AnalysisLanguage::Kotlin),
        "swift" => Some(AnalysisLanguage::Swift),
        "cs" => Some(AnalysisLanguage::CSharp),
        "rs" => Some(AnalysisLanguage::Rust),
        "ts" | "tsx" => Some(AnalysisLanguage::TypeScript),
        "js" | "jsx" | "mjs" | "cjs" => Some(AnalysisLanguage::JavaScript),
        _ => None,
    }
}

type Cache = BTreeMap<String, Option<Rc<EditorConfigFile>>>;

fn resolve(
    root: &Path,
    relative_path: &str,
    declared: &[FormatOption],
    cache: &mut Cache,
) -> Result<crate::domain::format::FormatSettings, WardError> {
    let mut closest_first: Vec<Rc<EditorConfigFile>> = Vec::new();
    for directory in directories_upward(relative_path) {
        if let Some(file) = read(root, &directory, cache)? {
            let is_root = file.root;
            closest_first.push(file);
            if is_root {
                break;
            }
        }
    }
    let farthest_first: Vec<&EditorConfigFile> = closest_first.iter().rev().map(Rc::as_ref).collect();
    editorconfig::resolve(relative_path, declared, &farthest_first)
}

fn directories_upward(relative_path: &str) -> Vec<String> {
    let mut directories = Vec::new();
    let mut directory = parent_of(relative_path);
    directories.push(directory.clone());
    while !directory.is_empty() {
        directory = parent_of(&directory);
        directories.push(directory.clone());
    }
    directories
}

fn parent_of(path: &str) -> String {
    path.rfind('/').map_or_else(String::new, |slash| path[..slash].to_owned())
}

fn read(root: &Path, directory: &str, cache: &mut Cache) -> Result<Option<Rc<EditorConfigFile>>, WardError> {
    if let Some(cached) = cache.get(directory) {
        return Ok(cached.clone());
    }
    let parsed = parse_file(root, directory)?.map(Rc::new);
    cache.insert(directory.to_owned(), parsed.clone());
    Ok(parsed)
}

fn parse_file(root: &Path, directory: &str) -> Result<Option<EditorConfigFile>, WardError> {
    let path = root.join(directory).join(FILE_NAME);
    if !path.is_file() {
        return Ok(None);
    }
    let shown = if directory.is_empty() { FILE_NAME.to_owned() } else { format!("{directory}/{FILE_NAME}") };
    let text = std::fs::read_to_string(&path).map_err(|_| WardError::new(format!("Could not read {shown} as UTF-8.")))?;
    editorconfig::parse(directory, text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(&text)).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandResult;
    use std::fs;
    use std::time::Duration;

    struct Git(CommandResult);

    impl CommandExecutor for Git {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            self.0.clone()
        }
    }

    fn directory(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-targets-{name}-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn declared() -> BTreeMap<AnalysisLanguage, Vec<FormatOption>> {
        use ward_analysis_api::domain::format::SourceFormatter;
        let mut map = BTreeMap::new();
        map.insert(AnalysisLanguage::Python, ward_frontend::infrastructure::format::python::PythonFormatter.options());
        map
    }

    fn targets(git: CommandResult) -> EditorConfigFormatTargets {
        EditorConfigFormatTargets::new(Rc::new(Git(git)))
    }

    fn ok(stdout: &str) -> CommandResult {
        CommandResult::finished(0, stdout, "", Duration::ZERO)
    }

    #[test]
    fn python_files_are_selected_sorted_without_skipped_ignored_or_other_files() {
        let dir = directory("select");
        for path in ["b.py", "a/z.py", "a/y.PY", "x.txt", "node_modules/m.py", ".hidden/h.py", "target/t.py", "gen/g.py", "ign.py"] {
            write(&dir, path, "x = 1\n");
        }
        let found = targets(ok("ign.py\0gen/\0")).select(&dir, &declared()).unwrap();
        let paths: Vec<&str> = found.iter().map(|t| t.relative_path.as_str()).collect();
        assert_eq!(paths, ["a/y.PY", "a/z.py", "b.py"]);
        let none = targets(CommandResult::could_not_start("git", "x", Duration::ZERO)).select(&dir, &declared()).unwrap();
        assert!(none.iter().any(|t| t.relative_path == "ign.py"));
        let failed = targets(CommandResult::finished(128, "", "", Duration::ZERO)).select(&dir, &declared()).unwrap();
        assert!(failed.iter().any(|t| t.relative_path == "gen/g.py"));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn csharp_files_are_selected_when_the_csharp_formatter_is_declared() {
        use ward_analysis_api::domain::format::SourceFormatter;
        let dir = directory("csharp");
        write(&dir, "A.cs", "class A {}\n");
        write(&dir, "b.py", "x = 1\n");
        let mut languages = declared();
        languages.insert(AnalysisLanguage::CSharp, ward_frontend::infrastructure::format::csharp::CSharpFormatter.options());
        let found = targets(ok("")).select(&dir, &languages).unwrap();
        let paths: Vec<&str> = found.iter().map(|t| t.relative_path.as_str()).collect();
        assert_eq!(paths, ["A.cs", "b.py"]);
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn ward_format_false_and_a_languages_that_has_no_formatter_leave_files_out() {
        let dir = directory("off");
        write(&dir, "a.py", "x = 1\n");
        write(&dir, "skip/b.py", "x = 1\n");
        write(&dir, "c.java", "class C {}\n");
        write(&dir, ".editorconfig", "root = true\n[skip/*.py]\nward_format = false\n");
        let found = targets(ok("")).select(&dir, &declared()).unwrap();
        assert_eq!(found.iter().map(|t| t.relative_path.as_str()).collect::<Vec<_>>(), ["a.py"]);
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn closer_files_win_and_root_stops_the_search() {
        let dir = directory("nearest");
        write(&dir, ".editorconfig", "[*.py]\nindent_size = 8\nmax_line_length = 50\n");
        write(&dir, "a/.editorconfig", "root = true\n[*.py]\nindent_size = 2\n");
        write(&dir, "a/b.py", "x = 1\n");
        write(&dir, "c.py", "x = 1\n");
        let found = targets(ok("")).select(&dir, &declared()).unwrap();
        let options = |name: &str| found.iter().find(|t| t.relative_path == name).unwrap().settings.options.clone();
        assert_eq!(options("a/b.py").get("indent-width").unwrap(), "2");
        assert_eq!(options("a/b.py").get("line-width").unwrap(), "100");
        assert_eq!(options("c.py").get("indent-width").unwrap(), "8");
        assert_eq!(options("c.py").get("line-width").unwrap(), "50");
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn a_wrong_value_names_the_file_section_and_key() {
        let dir = directory("wrong");
        write(&dir, "a.py", "x = 1\n");
        write(&dir, ".editorconfig", "\u{FEFF}[*]\nindent_style = dots\n");
        let error = targets(ok("")).select(&dir, &declared()).unwrap_err().0;
        assert_eq!(error, "Invalid formatting option in .editorconfig, section [*], key indent_style: supported values are space, tab.");
        write(&dir, ".editorconfig", "[*]\nward_nope = 1\n");
        let error = targets(ok("")).select(&dir, &declared()).unwrap_err().0;
        assert_eq!(error, "Invalid formatting option in .editorconfig, section [*], key ward_nope: unknown Ward option.");
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn an_unreadable_editorconfig_is_an_error() {
        let dir = directory("binary");
        write(&dir, "a.py", "x = 1\n");
        fs::write(dir.join(".editorconfig"), b"\xFF\xFE").unwrap();
        let error = targets(ok("")).select(&dir, &declared()).unwrap_err().0;
        assert_eq!(error, "Could not read .editorconfig as UTF-8.");
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }

    #[test]
    fn the_project_root_is_the_nearest_ward_toml_then_git_then_the_directory() {
        let dir = directory("root");
        fs::create_dir_all(dir.join("p/sub/deep")).unwrap();
        fs::create_dir_all(dir.join("p/.git")).unwrap();
        let t = targets(ok(""));
        assert_eq!(t.project_root(&dir.join("p/sub/deep")), dir.join("p"));
        write(&dir, "p/sub/ward.toml", "");
        assert_eq!(t.project_root(&dir.join("p/sub/deep")), dir.join("p/sub"));
        assert_eq!(t.project_root(&dir), dir);
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
    }
}
