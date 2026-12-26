//! The Gradle project whose build script is in a directory.

use super::jvm;
use crate::domain::project::{BuildTool, Framework, Project};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const BUILD_FILES: [&str; 2] = ["build.gradle", "build.gradle.kts"];
const BUILD_SRC: &str = "buildSrc";
const SETTINGS: [&str; 2] = ["settings.gradle", "settings.gradle.kts"];

fn android() -> &'static StdBuiltin {
    static ANDROID: OnceLock<StdBuiltin> = OnceLock::new();
    ANDROID.get_or_init(|| StdBuiltin::new(r"com\.android\.(application|library)|alias\s*\([^)]*android[.-](application|library)"))
}

pub fn project_at(dir: &Path) -> Project {
    let languages = jvm::source_languages(dir);
    Project {
        framework: framework(dir),
        wrapper: is_executable(&dir.join("gradlew")),
        languages: languages.clone(),
        ..Project::new(dir.to_path_buf(), jvm::primary(&languages), BuildTool::Gradle, Framework::None)
    }
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// A framework is detected when a build script mentions its group; the Android Gradle Plugin in the
/// root or in a module wins over the groups.
fn framework(dir: &Path) -> Framework {
    let script: String = BUILD_FILES.iter().map(|file| fs::read_to_string(dir.join(file)).unwrap_or_default()).collect();
    if android().is_match(&script) || !android_modules(dir).is_empty() {
        Framework::Android
    } else {
        jvm::framework_of_script(&script)
    }
}

/// The modules below `root` whose own build script applies the Android Gradle Plugin; buildSrc and
/// nested settings builds are left out.
pub(super) fn android_modules(root: &Path) -> Vec<PathBuf> {
    super::walk::directories_below(root, super::walk::MAX_SEARCH_DEPTH)
        .into_iter()
        .filter(|dir| dir != root && !nested(root, dir))
        .filter(|dir| android().is_match(&script_text(dir)))
        .collect()
}

/// The build script of `dir`, the Kotlin DSL first.
pub fn script_file(dir: &Path) -> Option<PathBuf> {
    ["build.gradle.kts", "build.gradle"].iter().map(|file| dir.join(file)).find(|path| path.is_file())
}

/// The settings file of `dir`, the Kotlin DSL first.
pub fn settings_file(dir: &Path) -> Option<PathBuf> {
    SETTINGS.iter().rev().map(|file| dir.join(file)).find(|path| path.is_file())
}

pub(super) fn script_text(dir: &Path) -> String {
    script_file(dir).and_then(|path| fs::read_to_string(path).ok()).unwrap_or_default()
}

pub(super) fn applies_android(script: &str) -> bool {
    android().is_match(script)
}

pub(super) fn nested(root: &Path, dir: &Path) -> bool {
    dir.ancestors()
        .take_while(|current| *current != root)
        .any(|current| current.file_name().is_some_and(|name| name == BUILD_SRC) || SETTINGS.iter().any(|file| current.join(file).is_file()))
}

/// The root and every module below it with its own build script, without buildSrc and nested builds.
pub fn declared_modules(root: &Path) -> Vec<PathBuf> {
    let below = super::walk::directories_below(root, super::walk::MAX_SEARCH_DEPTH).into_iter().filter(|dir| dir != root && !nested(root, dir) && has_build(dir));
    std::iter::once(root.to_path_buf()).chain(below).collect()
}

/// Whether `dir` is the root or a module of a build. The root of a multi-module build may hold only
/// its settings file.
pub fn is_build(dir: &Path) -> bool {
    has_build(dir) || has_settings(dir)
}

/// Whether a build script is in `dir`.
pub fn has_build(dir: &Path) -> bool {
    BUILD_FILES.iter().any(|file| dir.join(file).is_file())
}

/// Whether a Gradle settings file is in `dir`.
pub fn has_settings(dir: &Path) -> bool {
    SETTINGS.iter().any(|file| dir.join(file).is_file())
}
