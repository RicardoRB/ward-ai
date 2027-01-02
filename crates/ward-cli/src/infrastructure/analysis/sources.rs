//! Reads the source files of the project working tree, skipping build output, hidden folders and
//! the files that Git ignores.

use crate::application::analysis::{is_script, SourceFiles, SourceUnits, TooLarge};
use crate::domain::oversize;
use crate::domain::config::WardError;
use crate::domain::process::CommandExecutor;
use crate::infrastructure::format::{git_ignored, skips_directory};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;
use regex::Regex;
use std::rc::Rc;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::check::is_generated_source;
use ward_frontend_node::infrastructure::vue::script_view;

pub struct FileSystemSourceUnits {
    executor: Rc<dyn CommandExecutor>,
}

impl FileSystemSourceUnits {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> FileSystemSourceUnits {
        FileSystemSourceUnits { executor }
    }
}

impl SourceUnits for FileSystemSourceUnits {
    fn read(&self, root: &Path, languages: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError> {
        Ok(self.read_files(root, languages)?.units)
    }

    fn read_files(&self, root: &Path, languages: &[AnalysisLanguage]) -> Result<SourceFiles, WardError> {
        let mut found = SourceFiles::default();
        if !languages.is_empty() {
            let ignored = git_ignored(self.executor.as_ref(), root);
            walk(root, root, languages, &ignored, &mut found)
                .map_err(|_| WardError::new(format!("Could not list the source files under {}.", root.display())))?;
        }
        found.units.sort_by(|left, right| left.path().cmp(right.path()));
        found.too_large.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(found)
    }

    fn is_source(&self, _root: &Path, path: &str, languages: &[AnalysisLanguage]) -> bool {
        let name = path.rsplit('/').next().unwrap_or(path);
        let source = language_at(name, path).is_some_and(|language| languages.contains(&language) && !jvm_resource(language, path));
        source || (name.to_lowercase().ends_with(".vue") && languages.iter().any(|language| is_script(*language)))
    }

    fn manifests(&self, root: &Path, names: &BTreeSet<String>) -> BTreeMap<String, String> {
        let mut texts = BTreeMap::new();
        if !names.is_empty() {
            let ignored = git_ignored(self.executor.as_ref(), root);
            // A folder that cannot be listed leaves out its files, as a file that is not text does.
            if let Err(error) = walk_manifests(root, root, names, &ignored, &mut texts) {
                log::debug!("event=manifest-walk-incomplete error={error}");
            }
        }
        texts
    }
}

/// Visits every file below `directory` that is not in an ignored or skipped folder, with its path,
/// its name and its path relative to `root`; a folder that cannot be listed ends the walk.
fn walk_files(root: &Path, directory: &Path, ignored: &BTreeSet<String>, visit: &mut dyn FnMut(&Path, &str, &str)) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if !path.is_dir() {
            visit(&path, &name, &relative);
        } else if !skips_directory(&name) && !ignored.contains(&format!("{relative}/")) {
            walk_files(root, &path, ignored, visit)?;
        }
    }
    Ok(())
}

fn walk_manifests(root: &Path, directory: &Path, names: &BTreeSet<String>, ignored: &BTreeSet<String>, texts: &mut BTreeMap<String, String>) -> io::Result<()> {
    walk_files(root, directory, ignored, &mut |path, name, relative| {
        if wanted(names, name) && !ignored.contains(relative) && let Ok(text) = fs::read_to_string(path) {
            texts.insert(relative.to_owned(), text);
        }
    })
}

/// Whether `name` is named exactly, or matches a pattern of `names` with one `*`, as `*.html` and
/// `tsconfig.*.json`.
fn wanted(names: &BTreeSet<String>, name: &str) -> bool {
    names.contains(name) || names.iter().any(|pattern| matches_pattern(pattern, name))
}

fn matches_pattern(pattern: &str, name: &str) -> bool {
    pattern
        .split_once('*')
        .and_then(|(prefix, suffix)| name.strip_prefix(prefix).map(|rest| rest.ends_with(suffix)))
        .unwrap_or(false)
}

fn walk(root: &Path, directory: &Path, languages: &[AnalysisLanguage], ignored: &BTreeSet<String>, found: &mut SourceFiles) -> io::Result<()> {
    walk_files(root, directory, ignored, &mut |path, name, relative| {
        if let Some(language) = language_at(name, relative).filter(|language| languages.contains(language) && !jvm_resource(*language, relative)) {
            add(path, relative, language, ignored, found);
        } else if name.to_lowercase().ends_with(".vue") && languages.iter().any(|language| is_script(*language)) {
            add_component(path, relative, languages, ignored, found);
        }
    })
}

/// A file that cannot be read as text is left out, as the 0.12.x reader does. A file over the read
/// limit of its language is not read at all: its size on disk is enough to list it.
fn add(path: &Path, relative: &str, language: AnalysisLanguage, ignored: &BTreeSet<String>, found: &mut SourceFiles) {
    let limit = oversize::read_limit(is_script(language));
    if ignored.contains(relative) || !path.is_file() {
        return;
    }
    let bytes = fs::metadata(path).map_or(0, |metadata| metadata.len());
    if bytes > limit {
        log::debug!("event=source-skipped reason=too-large bytes={bytes} limit={limit}");
        found.too_large.push(TooLarge { path: relative.to_owned(), bytes });
        return;
    }
    let units = &mut found.units;
    match fs::read_to_string(path) {
        Ok(text) if is_generated_source(relative, &text) => {
            log::debug!("event=source-skipped reason=generated");
        }
        Ok(text) => match SourceUnit::new(relative, language, &text) {
            Ok(unit) => units.push(unit),
            Err(_) => log::debug!("event=source-skipped reason=invalid"),
        },
        Err(_) => log::debug!("event=source-skipped reason=unreadable"),
    }
}

/// A Vue single-file component is read as the TypeScript or JavaScript of its `<script>` blocks,
/// at their own lines and columns; the template and the styles are blanked. A component without a
/// script, or whose language is not asked for, is left out.
fn add_component(path: &Path, relative: &str, languages: &[AnalysisLanguage], ignored: &BTreeSet<String>, found: &mut SourceFiles) {
    if ignored.contains(relative) || !path.is_file() {
        return;
    }
    let Ok(text) = fs::read_to_string(path) else {
        log::debug!("event=source-skipped reason=unreadable");
        return;
    };
    let Some(view) = script_view(&text) else {
        log::debug!("event=source-skipped reason=no-script");
        return;
    };
    let language = if view.typescript { AnalysisLanguage::TypeScript } else { AnalysisLanguage::JavaScript };
    if !languages.contains(&language) || is_generated_source(relative, &view.text) {
        return;
    }
    log::debug!("event=component-read language={language:?}");
    match SourceUnit::new(relative, language, &view.text) {
        Ok(unit) => found.units.push(unit),
        Err(_) => log::debug!("event=source-skipped reason=invalid"),
    }
}

/// The folders of `src/<set>/resources`: `src`, the source set, `resources`.
const RESOURCE_PATH_FOLDERS: usize = 3;

/// Java or Kotlin under `src/<set>/resources` is data for the build, not a source file.
fn jvm_resource(language: AnalysisLanguage, relative: &str) -> bool {
    let folders: Vec<&str> = relative.split('/').collect();
    matches!(language, AnalysisLanguage::Java | AnalysisLanguage::Kotlin)
        && folders.windows(RESOURCE_PATH_FOLDERS).any(|window| window[0] == "src" && window[2] == "resources")
}

/// The manifest, and the XML files of the resource folders whose rules read them.
static ANDROID_FILE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(^|/)(AndroidManifest\.xml|res/(layout|menu|xml|values|drawable|navigation|color)(-[^/]+)?/[^/]+\.xml)$").ok());

/// The language of a file by its name, and by its path for Android XML.
fn language_at(file_name: &str, path: &str) -> Option<AnalysisLanguage> {
    if ANDROID_FILE.as_ref().is_some_and(|pattern| pattern.is_match(path)) {
        return Some(AnalysisLanguage::Android);
    }
    language_of(file_name)
}

/// Python, Java, Kotlin, Swift, C#, Rust, TypeScript and JavaScript have a frontend in the Rust
/// build so far; each caller picks its languages.
fn language_of(file_name: &str) -> Option<AnalysisLanguage> {
    let (_, extension) = file_name.rsplit_once('.')?;
    match extension.to_lowercase().as_str() {
        "py" => Some(AnalysisLanguage::Python),
        "java" => Some(AnalysisLanguage::Java),
        "kt" => Some(AnalysisLanguage::Kotlin),
        "swift" => Some(AnalysisLanguage::Swift),
        "cs" => Some(AnalysisLanguage::CSharp),
        "rs" => Some(AnalysisLanguage::Rust),
        "ts" | "tsx" | "mts" | "cts" => Some(AnalysisLanguage::TypeScript),
        "js" | "jsx" | "mjs" | "cjs" => Some(AnalysisLanguage::JavaScript),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandResult;

    #[test]
    fn a_path_is_a_source_by_its_name_whether_or_not_the_file_is_there() {
        let sources = FileSystemSourceUnits::new(Rc::new(NoGit));
        let languages = [AnalysisLanguage::Python, AnalysisLanguage::TypeScript];
        let is_source = |path: &str| sources.is_source(Path::new("/nowhere"), path, &languages);
        assert!(["a.py", "src/b.ts", "types/c.d.ts", "App.vue"].into_iter().all(is_source));
        assert!(!["README.md", "logo.png", "pom.xml", "A.java"].into_iter().any(is_source));
    }

    struct NoGit;

    impl CommandExecutor for NoGit {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            CommandResult::could_not_start("git", "no git", std::time::Duration::ZERO)
        }
    }

    #[test]
    fn scripts_map_to_their_language() {
        assert_eq!(language_of("a.tsx"), Some(AnalysisLanguage::TypeScript));
        assert_eq!(language_of("a.cjs"), Some(AnalysisLanguage::JavaScript));
        assert_eq!(language_of("a.mts"), Some(AnalysisLanguage::TypeScript));
        assert_eq!(language_of("a.cts"), Some(AnalysisLanguage::TypeScript));
        assert_eq!(language_of("a.md"), None);
        for path in ["AndroidManifest.xml", "app/src/main/AndroidManifest.xml", "app/res/layout-land/main.xml", "res/values/strings.xml"] {
            assert_eq!(language_at("x.xml", path), Some(AnalysisLanguage::Android), "{path}");
        }
        assert_eq!(language_at("pom.xml", "pom.xml"), None);
        assert_eq!(language_at("a.xml", "res/raw/a.xml"), None);
        assert!(jvm_resource(AnalysisLanguage::Java, "src/test/resources/x/A.java"));
        assert!(jvm_resource(AnalysisLanguage::Kotlin, "m/src/main/resources/A.kt"));
        assert!(!jvm_resource(AnalysisLanguage::Java, "src/test/java/A.java"));
        assert!(!jvm_resource(AnalysisLanguage::Python, "src/test/resources/a.py"));
    }

    #[test]
    fn a_component_is_read_as_the_script_of_its_language_at_its_own_lines() {
        let root = std::env::temp_dir().join(format!("ward-components-{}", std::process::id()));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/Typed.vue"), "<template>\n  <p>hi</p>\n</template>\n<script setup lang=\"ts\">\nconst a: number = 1;\n</script>\n").unwrap();
        fs::write(root.join("src/Plain.vue"), "<script>\nexport default {};\n</script>\n").unwrap();
        fs::write(root.join("src/Static.vue"), "<template><p>hi</p></template>\n").unwrap();
        let reader = FileSystemSourceUnits::new(Rc::new(NoGit));
        let both = reader.read_files(&root, &[AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]).unwrap();
        let by_path: Vec<(&str, AnalysisLanguage)> = both.units.iter().map(|unit| (unit.path(), unit.language())).collect();
        assert_eq!(by_path, [("src/Plain.vue", AnalysisLanguage::JavaScript), ("src/Typed.vue", AnalysisLanguage::TypeScript)]);
        let typed = both.units.iter().find(|unit| unit.path() == "src/Typed.vue").unwrap();
        assert_eq!(typed.text().lines().nth(4), Some("const a: number = 1;"));
        assert!(!typed.text().contains("<p>"));
        let only_python = reader.read_files(&root, &[AnalysisLanguage::Python]).unwrap();
        assert!(only_python.units.is_empty());
        let only_js = reader.read_files(&root, &[AnalysisLanguage::JavaScript]).unwrap();
        assert_eq!(only_js.units.len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_file_over_the_limit_is_listed_with_its_size_and_never_read() {
        let root = std::env::temp_dir().join(format!("ward-oversized-{}", std::process::id()));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/small.py"), "x = 1\n").unwrap();
        let limit = usize::try_from(oversize::MAX_FILE_BYTES).unwrap();
        fs::write(root.join("src/Big.java"), "class Big {}\n".repeat(limit / 12)).unwrap();
        // Not UTF-8: reading it as text would drop it silently, so only its size can list it.
        fs::write(root.join("src/blob.rs"), vec![0xff_u8; limit + 1]).unwrap();
        // A script over the limit is still read, to be recognised as minified.
        fs::write(root.join("src/bundle.js"), "var a = 1;\n".repeat(limit / 10)).unwrap();
        let languages = [AnalysisLanguage::Python, AnalysisLanguage::Java, AnalysisLanguage::Rust, AnalysisLanguage::JavaScript];
        let found = FileSystemSourceUnits::new(Rc::new(NoGit)).read_files(&root, &languages).unwrap();
        assert_eq!(found.units.iter().map(|unit| unit.path()).collect::<Vec<_>>(), ["src/bundle.js", "src/small.py"]);
        let too_large: Vec<(&str, bool)> = found.too_large.iter().map(|file| (file.path.as_str(), file.bytes > oversize::MAX_FILE_BYTES)).collect();
        assert_eq!(too_large, [("src/Big.java", true), ("src/blob.rs", true)]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manifests_are_the_files_whose_names_are_selected_outside_skipped_folders() {
        let root = std::env::temp_dir().join(format!("ward-manifests-{}", std::process::id()));
        for file in ["page.html", "app/mail.txt", "app/code.py", "node_modules/x/skip.html", ".hidden/skip.html"] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file).unwrap();
        }
        let names: BTreeSet<String> = ["*.html", "*.txt"].map(str::to_owned).into();
        let found = FileSystemSourceUnits::new(Rc::new(NoGit)).manifests(&root, &names);
        assert_eq!(found.keys().map(String::as_str).collect::<Vec<_>>(), ["app/mail.txt", "page.html"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_pattern_with_a_star_in_the_middle_selects_the_variants_of_a_config() {
        let names: BTreeSet<String> = ["tsconfig.*.json", "*.html"].map(str::to_owned).into();
        for name in ["tsconfig.app.json", "tsconfig.bun.json", "page.html"] {
            assert!(wanted(&names, name), "{name}");
        }
        for name in ["tsconfig.json", "jsconfig.app.json", "tsconfig.app.yaml"] {
            assert!(!wanted(&names, name), "{name}");
        }
    }

    /// Git reports these paths as ignored.
    struct IgnoringGit;

    impl CommandExecutor for IgnoringGit {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            CommandResult::finished(0, "gen/\0ignored.py\0docs/data.txt\0", "", std::time::Duration::ZERO)
        }
    }

    fn write_tree(prefix: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("{prefix}-{}", std::process::id()));
        for (file, text) in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        root
    }

    fn unit_paths(found: &SourceFiles) -> Vec<&str> {
        found.units.iter().map(|unit| unit.path()).collect()
    }

    #[test]
    fn only_the_requested_languages_outside_ignored_paths_and_jvm_resources_are_read() {
        let script = "<script lang=\"ts\">const a: number = 1;</script>\n";
        let root = write_tree(
            "ward-requested",
            &[("kept.py", "x = 1\n"), ("gen/inner.py", "x = 1\n"), ("ignored.py", "x = 1\n"), ("src/App.java", "class App {}\n"), ("src/main/resources/Res.java", "class Res {}\n"), ("docs/page.md", script)],
        );
        let reader = FileSystemSourceUnits::new(Rc::new(IgnoringGit));
        let all = reader.read_files(&root, &[AnalysisLanguage::Python, AnalysisLanguage::Java, AnalysisLanguage::TypeScript]).unwrap();
        assert_eq!(unit_paths(&all), ["kept.py", "src/App.java"]);
        let java = reader.read_files(&root, &[AnalysisLanguage::Java]).unwrap();
        assert_eq!(unit_paths(&java), ["src/App.java"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn manifests_leave_out_ignored_files_and_folders() {
        let root = write_tree("ward-ignored-manifests", &[("docs/keep.txt", "keep"), ("docs/data.txt", "ignored file"), ("gen/x.txt", "ignored folder")]);
        let names: BTreeSet<String> = ["*.txt".to_owned()].into();
        let found = FileSystemSourceUnits::new(Rc::new(IgnoringGit)).manifests(&root, &names);
        assert_eq!(found.keys().map(String::as_str).collect::<Vec<_>>(), ["docs/keep.txt"]);
        fs::remove_dir_all(root).unwrap();
    }
}
