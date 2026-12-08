//! Reads the source files of the project working tree, skipping build output, hidden folders and
//! the files that Git ignores.

use crate::application::analysis::SourceUnits;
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
        let mut units = Vec::new();
        if !languages.is_empty() {
            let ignored = git_ignored(self.executor.as_ref(), root);
            walk(root, root, languages, &ignored, &mut units)
                .map_err(|_| WardError::new(format!("Could not list the source files under {}.", root.display())))?;
        }
        units.sort_by(|left, right| left.path().cmp(right.path()));
        Ok(units)
    }

    fn manifests(&self, root: &Path, names: &BTreeSet<String>) -> BTreeMap<String, String> {
        let mut texts = BTreeMap::new();
        if !names.is_empty() {
            let ignored = git_ignored(self.executor.as_ref(), root);
            // A folder that cannot be listed leaves out its files, as a file that is not text does.
            let _ = walk_manifests(root, root, names, &ignored, &mut texts);
        }
        texts
    }
}

fn walk_manifests(root: &Path, directory: &Path, names: &BTreeSet<String>, ignored: &BTreeSet<String>, texts: &mut BTreeMap<String, String>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if !skips_directory(&name) && !ignored.contains(&format!("{relative}/")) {
                walk_manifests(root, &path, names, ignored, texts)?;
            }
        } else if wanted(names, &name) && !ignored.contains(&relative) && let Ok(text) = fs::read_to_string(&path) {
            texts.insert(relative, text);
        }
    }
    Ok(())
}

/// Whether `name` is named exactly, or matches a `*suffix` pattern of `names`.
fn wanted(names: &BTreeSet<String>, name: &str) -> bool {
    names.contains(name) || names.iter().any(|pattern| pattern.strip_prefix('*').is_some_and(|suffix| name.ends_with(suffix)))
}

fn walk(root: &Path, directory: &Path, languages: &[AnalysisLanguage], ignored: &BTreeSet<String>, units: &mut Vec<SourceUnit>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if !skips_directory(&name) && !ignored.contains(&format!("{relative}/")) {
                walk(root, &path, languages, ignored, units)?;
            }
        } else if let Some(language) = language_at(&name, &relative).filter(|language| languages.contains(language) && !minified(&name) && !jvm_resource(*language, &relative)) {
            add(&path, &relative, language, ignored, units);
        }
    }
    Ok(())
}

/// A file that cannot be read as text is left out, as the 0.12.x reader does.
fn add(path: &Path, relative: &str, language: AnalysisLanguage, ignored: &BTreeSet<String>, units: &mut Vec<SourceUnit>) {
    if ignored.contains(relative) || !path.is_file() {
        return;
    }
    match fs::read_to_string(path) {
        Ok(text) if language == AnalysisLanguage::CSharp && generated_csharp(relative, &text) => {
            log::debug!("event=source-skipped reason=generated");
        }
        Ok(text) => match SourceUnit::new(relative, language, &text) {
            Ok(unit) => units.push(unit),
            Err(_) => log::debug!("event=source-skipped reason=invalid"),
        },
        Err(_) => log::debug!("event=source-skipped reason=unreadable"),
    }
}

/// Java or Kotlin under `src/<set>/resources` is data for the build, not a source file.
fn jvm_resource(language: AnalysisLanguage, relative: &str) -> bool {
    let folders: Vec<&str> = relative.split('/').collect();
    matches!(language, AnalysisLanguage::Java | AnalysisLanguage::Kotlin)
        && folders.windows(3).any(|window| window[0] == "src" && window[2] == "resources")
}

/// A minified script (`.min.js`, `.min.mjs`, `.min.cjs`) is a vendored library or build output,
/// never code the project edits.
fn minified(name: &str) -> bool {
    [".min.js", ".min.mjs", ".min.cjs"].iter().any(|suffix| name.ends_with(suffix))
}

/// A C# file that a tool generated, as the .NET analyzers tell it: named `*.Designer.cs`, `*.g.cs`
/// or `*.g.i.cs`, or with `<auto-generated` or `<autogenerated` in the comments, blank lines and
/// directives before its first line of code (0.12.x `GeneratedCSharp`; a leading byte order mark is
/// not code).
fn generated_csharp(path: &str, text: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if [".designer.cs", ".g.cs", ".g.i.cs"].iter().any(|suffix| name.ends_with(suffix)) {
        return true;
    }
    let mut block = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        let trivia = line.is_empty() || ["//", "/*", "#"].iter().any(|start| line.starts_with(start));
        if !block && !trivia {
            return false;
        }
        let lower = line.to_lowercase();
        if lower.contains("<auto-generated") || lower.contains("<autogenerated") {
            return true;
        }
        block = if block { !line.contains("*/") } else { line.starts_with("/*") && !line[2..].contains("*/") };
    }
    false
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

    struct NoGit;

    impl CommandExecutor for NoGit {
        fn execute(&self, _: &[String], _: &Path) -> CommandResult {
            CommandResult::could_not_start("git", "no git", std::time::Duration::ZERO)
        }
    }

    #[test]
    fn scripts_map_to_their_language_and_minified_ones_are_left_out() {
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
        assert!(minified("vendor.min.mjs") && !minified("min.js"));
    }

    #[test]
    fn a_csharp_file_is_generated_by_its_name_or_by_a_marker_before_its_first_code_line() {
        for path in ["Resources.Designer.cs", "a/LinqClasses.designer.cs", "View.g.cs", "View.g.i.cs"] {
            assert!(generated_csharp(path, "class A {}\n"), "{path}");
        }
        assert!(generated_csharp("A.cs", "// <auto-generated>\n//---\nnamespace App {}\n"));
        assert!(generated_csharp("B.cs", "\n/* <autogenerated /> */\nclass B {}\n"));
        assert!(generated_csharp("C.cs", "// <AUTO-GENERATED>\nclass C {}\n"));
        assert!(generated_csharp("D.cs", "\u{feff}#if !NET20\n#pragma warning disable 1591\n// <auto-generated>\nclass D {}\n"));
        assert!(generated_csharp("E.cs", "/*\n  <auto-generated>\n*/\nclass E {}\n"));
        assert!(!generated_csharp("Hand.cs", "// Copyright the authors\nclass Hand {}\n"));
        assert!(!generated_csharp("Late.cs", "using System;\n// <auto-generated>\nclass Late {}\n"));
        assert!(!generated_csharp("Design.cs", "class Design {}\n"));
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
}
