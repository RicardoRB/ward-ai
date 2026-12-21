//! The machine facts `ward doctor` reads: executables on the path, project markers, the runtime JDK
//! a build tool reports, the selected Xcode and the latest Ward release, and the cache of the
//! automatic update check.

use crate::domain::calendar::{DAYS_FROM_ERA_START_TO_EPOCH, DAYS_PER_COMMON_YEAR, DAYS_PER_ERA, DAYS_PER_FIVE_MONTHS, DAY_FIELD, EPOCH_YEAR, HOUR_FIELD, LEAP_YEAR_CYCLE, MARCH, MINUTE_FIELD, MONTHS_PER_FIVE_MONTH_GROUP, MONTHS_PER_YEAR, MONTH_FIELD, MOST_DAYS_IN_A_MONTH, SECONDS_PER_DAY, SECONDS_PER_HOUR, SECONDS_PER_MINUTE, SECOND_FIELD, YEARS_PER_ERA, YEAR_FIELD};
use crate::infrastructure::best_effort::best_effort;
use crate::domain::doctor::{java_feature, CachedCheck, EnvironmentFacts, EnvironmentInspection, ReleaseLookup, RuntimeJdk, UpdateCheckCache, XcodeInspection};
use crate::domain::learning;
use crate::domain::process::CommandExecutor;
use crate::domain::project::{BuildTool, Project};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The executables whose presence on the path init and doctor ask about.
const PROBED: [&str; 25] = [
    "mvn", "gradle", "java", "javac", "node", "npm", "pnpm", "yarn", "bun", "git", "claude", "opencode", "brew", "pipx", "python", "python3", "uv", "poetry", "swift", "xcodebuild", "xcrun", "dotnet", "cargo", "cargo-llvm-cov", "cargo-mutants",
];
const MODULE_DEPTH: usize = 4;

pub struct SystemEnvironmentInspection {
    executor: Rc<dyn CommandExecutor>,
}

impl SystemEnvironmentInspection {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> SystemEnvironmentInspection {
        SystemEnvironmentInspection { executor }
    }

    fn git(&self, root: &Path, args: &[&str]) -> Option<String> {
        let command: Vec<String> = std::iter::once("git").chain(args.iter().copied()).map(str::to_owned).collect();
        let result = self.executor.execute(&command, root);
        result.succeeded().then(|| result.stdout.trim().to_owned())
    }
}

impl EnvironmentInspection for SystemEnvironmentInspection {
    fn inspect(&self, root: &Path) -> EnvironmentFacts {
        let mut executables = BTreeSet::new();
        for directory in std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect::<Vec<_>>()).unwrap_or_default() {
            executables.extend(PROBED.iter().filter(|name| is_executable(&directory.join(name))).map(|name| (*name).to_owned()));
        }
        let flag = |value: bool| value.to_string();
        let mut values = BTreeMap::new();
        values.insert("mavenWrapperAvailable".to_owned(), flag(is_executable(&root.join("mvnw"))));
        values.insert("gradleWrapperAvailable".to_owned(), flag(is_executable(&root.join("gradlew"))));
        values.insert("configurationPresent".to_owned(), flag(root.join("ward.toml").is_file()));
        values.insert("openCodeCommandPresent".to_owned(), flag(root.join(".opencode/commands/ward-check.md").is_file()));
        values.insert("androidSdkHome".to_owned(), flag(sdk_directory("ANDROID_HOME")));
        values.insert("androidSdkRoot".to_owned(), flag(sdk_directory("ANDROID_SDK_ROOT")));
        values.insert("androidGradlePluginVersion".to_owned(), android_plugin_version(root).unwrap_or_default());
        values.insert("gradleVersion".to_owned(), gradle_wrapper_version(root).unwrap_or_default());
        values.insert("typescriptResolvable".to_owned(), flag(root.ancestors().any(|directory| directory.join("node_modules/typescript/package.json").is_file())));
        log::info!("event=environment-inspection status=complete available={}", executables.len());
        EnvironmentFacts { executables, values }
    }

    fn missing_hooks_path(&self, root: &Path) -> Option<String> {
        let folder = self.git(root, &["config", "--get", "core.hooksPath"]).filter(|value| !value.is_empty())?;
        let base = self.git(root, &["rev-parse", "--show-toplevel"]).map_or_else(|| root.to_path_buf(), PathBuf::from);
        (!base.join(&folder).is_dir()).then_some(folder)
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

/// Whether the variable names an existing directory; its value never leaves this function.
fn sdk_directory(name: &str) -> bool {
    std::env::var(name).is_ok_and(|value| !value.trim().is_empty() && Path::new(&value).is_dir())
}

fn first_group(pattern: &str, text: &str) -> Option<String> {
    Regex::new(pattern).ok()?.captures(text)?.get(1).map(|group| group.as_str().to_owned())
}

/// The Android Gradle Plugin version a build script applies, else the one the version catalog names.
fn android_plugin_version(root: &Path) -> Option<String> {
    let direct = "com\\.android\\.(?:application|library)[\"']\\s*\\)?\\s*version\\s*\\(?\\s*[\"']([0-9][^\"']*)[\"']";
    let mut scripts = directories_below(root, MODULE_DEPTH).into_iter().filter_map(|dir| ["build.gradle.kts", "build.gradle"].iter().map(|name| dir.join(name)).find(|file| file.is_file()));
    if let Some(version) = scripts.find_map(|script| first_group(direct, &fs::read_to_string(script).unwrap_or_default())) {
        return Some(version);
    }
    let catalog = fs::read_to_string(root.join("gradle/libs.versions.toml")).ok()?;
    let reference = first_group("com\\.android\\.(?:application|library)\"\\s*,\\s*version\\.ref\\s*=\\s*\"([^\"]+)\"", &catalog)?;
    first_group(&format!("(?m)^\\s*{}\\s*=\\s*\"([^\"]+)\"", regex::escape(&reference)), &catalog)
}

fn gradle_wrapper_version(root: &Path) -> Option<String> {
    let properties = fs::read_to_string(root.join("gradle/wrapper/gradle-wrapper.properties")).ok()?;
    first_group("gradle-([0-9][^/\\\\\\s]*?)-(?:bin|all)\\.zip", &properties)
}

/// The directories at most `depth` below `root`, `root` first, skipping hidden and build folders.
fn directories_below(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut found = vec![root.to_path_buf()];
    let mut level = vec![root.to_path_buf()];
    for _ in 0..depth {
        let mut next: Vec<PathBuf> = level
            .iter()
            .filter_map(|dir| fs::read_dir(dir).ok())
            .flat_map(|entries| entries.flatten())
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter(|entry| !skipped(&entry.file_name().to_string_lossy()))
            .map(|entry| entry.path())
            .collect();
        next.sort();
        found.extend(next.iter().cloned());
        level = next;
    }
    found
}

fn skipped(name: &str) -> bool {
    name.starts_with('.') || ["node_modules", "target", "build", "dist", "out", "Pods", "Carthage", "DerivedData"].contains(&name)
}

/// Asks Maven or Gradle, through the wrapper when there is one, which JDK runs the build.
pub struct ProcessRuntimeJdk {
    executor: Rc<dyn CommandExecutor>,
}

impl ProcessRuntimeJdk {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> ProcessRuntimeJdk {
        ProcessRuntimeJdk { executor }
    }
}

impl RuntimeJdk for ProcessRuntimeJdk {
    fn runtime_jdk(&self, project: &Project) -> Option<u32> {
        let (executable, pattern) = match project.build_tool {
            BuildTool::Maven => (if project.wrapper { "./mvnw" } else { "mvn" }, "Java version:\\s*([0-9][^\\s,]*)"),
            BuildTool::Gradle => (if project.wrapper { "./gradlew" } else { "gradle" }, "Launcher JVM:\\s+([0-9][^\\s]*)"),
            _ => return None,
        };
        let result = self.executor.execute(&[executable.to_owned(), "--version".to_owned()], &project.root);
        log::debug!("event=runtime-jdk executable={executable} succeeded={}", result.succeeded());
        if !result.succeeded() {
            return None;
        }
        java_feature(&first_group(pattern, &result.stdout)?)
    }
}

/// Reads the selected Xcode from `xcodebuild -version`, on macOS only.
pub struct ProcessXcodeInspection {
    executor: Rc<dyn CommandExecutor>,
}

impl ProcessXcodeInspection {
    pub fn new(executor: Rc<dyn CommandExecutor>) -> ProcessXcodeInspection {
        ProcessXcodeInspection { executor }
    }
}

impl XcodeInspection for ProcessXcodeInspection {
    fn mac_os(&self) -> bool {
        cfg!(target_os = "macos")
    }

    fn xcode_version(&self) -> Option<String> {
        if !self.mac_os() {
            return None;
        }
        let directory = std::env::current_dir().unwrap_or_default();
        let result = self.executor.execute(&["xcodebuild".to_owned(), "-version".to_owned()], &directory);
        log::debug!("event=xcode-version exit={}", result.exit_code);
        if !result.succeeded() {
            return None;
        }
        first_group("\\AXcode\\s+(\\d[^\\s]*)", result.stdout.trim())
    }
}

/// The tag GitHub redirects the latest-release page to, read with one `HEAD` request.
pub struct GithubReleaseLookup;

const LATEST: &str = "https://github.com/RicardoRB/ward-ai/releases/latest";
const TIMEOUT: Duration = Duration::from_secs(2);

impl ReleaseLookup for GithubReleaseLookup {
    fn latest(&self) -> Option<String> {
        let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).timeout_connect(Some(TIMEOUT)).timeout_global(Some(TIMEOUT)).build().into();
        let Ok(response) = agent.head(LATEST).call() else {
            log::debug!("event=update-lookup status=unknown reason=io-failure");
            return None;
        };
        let location = response.headers().get("Location").and_then(|value| value.to_str().ok()).filter(|_| response.status().is_redirection());
        let tag = location.and_then(|location| location.rsplit('/').next()).map(str::to_owned);
        if tag.is_none() {
            log::debug!("event=update-lookup status=unknown reason=unexpected-response");
        }
        tag
    }
}

/// The last automatic update lookup, in `$XDG_CACHE_HOME/ward/update-check`, or
/// `~/.cache/ward/update-check` when `XDG_CACHE_HOME` is unset, never inside a project. The file has
/// the `checkedAt=<instant>` and `latest=<x.y.z>` lines of 0.12.x.
pub struct FileUpdateCheckCache {
    file: PathBuf,
}

const CACHE_FILE: &str = "update-check";
const CHECKED_AT: &str = "checkedAt";
const LATEST_KEY: &str = "latest";

impl FileUpdateCheckCache {
    pub fn new(file: PathBuf) -> FileUpdateCheckCache {
        FileUpdateCheckCache { file }
    }

    /// The cache of the current user, from `$XDG_CACHE_HOME` and the home directory.
    pub fn for_user(xdg_cache_home: Option<String>, home: &Path) -> FileUpdateCheckCache {
        let base = xdg_cache_home.filter(|value| !value.trim().is_empty()).map_or_else(|| home.join(".cache"), PathBuf::from);
        FileUpdateCheckCache::new(base.join("ward").join(CACHE_FILE))
    }
}

impl UpdateCheckCache for FileUpdateCheckCache {
    fn read(&self) -> Option<CachedCheck> {
        let text = fs::read_to_string(&self.file).ok()?;
        let value = |key: &str| text.lines().filter_map(|line| line.strip_prefix(key)?.strip_prefix('=')).next_back();
        let check = value(CHECKED_AT).and_then(epoch_seconds).zip(value(LATEST_KEY)).map(|(checked_at, latest)| CachedCheck { checked_at, latest: latest.to_owned() });
        if check.is_none() {
            log::debug!("event=update-cache status=unreadable");
        }
        check
    }

    fn write(&self, check: &CachedCheck) {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let temporary = self.file.with_file_name(format!("{CACHE_FILE}.{}.{nanos}.tmp", std::process::id()));
        let text = format!("{CHECKED_AT}={}\n{LATEST_KEY}={}\n", learning::instant(check.checked_at, 0), check.latest);
        let stored = self.file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&temporary, text)).and_then(|()| fs::rename(&temporary, &self.file));
        if stored.is_err() {
            log::debug!("event=update-cache status=write-failed");
            // The cache is a convenience; a leftover temporary file is harmless.
            best_effort("temporary-file-removal-failed", fs::remove_file(&temporary));
        }
    }
}

/// The seconds since the Unix epoch of an instant such as `2026-12-07T10:15:30.123Z`, the form
/// 0.12.x wrote; the fraction is dropped.
fn epoch_seconds(text: &str) -> Option<u64> {
    if !learning::is_instant(text) {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<u64>().ok();
    let (year, month, day) = (number(YEAR_FIELD)?, number(MONTH_FIELD)?, number(DAY_FIELD)?);
    if year < EPOCH_YEAR || !(1..=MONTHS_PER_YEAR).contains(&month) || !(1..=MOST_DAYS_IN_A_MONTH).contains(&day) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm), the inverse of `learning::instant`.
    let shifted_year = if month <= 2 { year - 1 } else { year };
    let (era, year_of_era) = (shifted_year / YEARS_PER_ERA, shifted_year % YEARS_PER_ERA);
    let day_of_year = (DAYS_PER_FIVE_MONTHS * ((month + MONTHS_PER_YEAR - MARCH) % MONTHS_PER_YEAR) + 2) / MONTHS_PER_FIVE_MONTH_GROUP + day - 1;
    let day_of_era = year_of_era * DAYS_PER_COMMON_YEAR + year_of_era / LEAP_YEAR_CYCLE - year_of_era / 100 + day_of_year;
    let days = (era * DAYS_PER_ERA + day_of_era).checked_sub(DAYS_FROM_ERA_START_TO_EPOCH)?;
    Some(days * SECONDS_PER_DAY + number(HOUR_FIELD)? * SECONDS_PER_HOUR + number(MINUTE_FIELD)? * SECONDS_PER_MINUTE + number(SECOND_FIELD)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::process::CommandResult;
    use crate::domain::project::{Framework, Language};

    #[test]
    fn the_update_cache_keeps_the_last_lookup_in_the_user_cache_directory() {
        let home = std::env::temp_dir().join(format!("ward-update-cache-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&home));
        let cache = FileUpdateCheckCache::for_user(None, &home);
        assert_eq!(cache.read(), None);
        let check = CachedCheck { checked_at: 1_765_101_330, latest: "0.13.1".to_owned() };
        cache.write(&check);
        let file = home.join(".cache/ward/update-check");
        assert_eq!(fs::read_to_string(&file).unwrap(), "checkedAt=2025-12-07T09:55:30Z\nlatest=0.13.1\n");
        assert_eq!(cache.read(), Some(check));
        assert_eq!(FileUpdateCheckCache::for_user(Some(home.join("xdg").display().to_string()), &home).file, home.join("xdg/ward/update-check"));
        fs::write(&file, "checkedAt=2025-12-07T09:55:30.123456Z\nlatest=0.13.1\n").unwrap();
        assert_eq!(cache.read().map(|check| check.checked_at), Some(1_765_101_330));
        fs::write(&file, "checkedAt=yesterday\nlatest=0.13.1\n").unwrap();
        assert_eq!(cache.read(), None);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&home));
    }

    #[test]
    fn reads_the_android_plugin_and_gradle_versions() {
        let root = std::env::temp_dir().join(format!("ward-doctor-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("app")).unwrap();
        fs::create_dir_all(root.join("gradle/wrapper")).unwrap();
        fs::write(root.join("gradle/wrapper/gradle-wrapper.properties"), "distributionUrl=https\\://services.gradle.org/distributions/gradle-8.10.2-bin.zip\n").unwrap();
        fs::write(root.join("gradle/libs.versions.toml"), "[versions]\nagp = \"8.9.1\"\n[plugins]\nandroid = { id = \"com.android.application\", version.ref = \"agp\" }\n").unwrap();
        assert_eq!((gradle_wrapper_version(&root), android_plugin_version(&root)), (Some("8.10.2".to_owned()), Some("8.9.1".to_owned())));
        fs::write(root.join("app/build.gradle.kts"), "plugins { id(\"com.android.library\") version \"8.7.0\" }\n").unwrap();
        assert_eq!(android_plugin_version(&root), Some("8.7.0".to_owned()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    struct VersionOutput(i32, &'static str);

    impl CommandExecutor for VersionOutput {
        fn execute(&self, _command: &[String], _working_directory: &std::path::Path) -> CommandResult {
            CommandResult::finished(self.0, self.1, "", std::time::Duration::ZERO)
        }
    }

    fn runtime_jdk(tool: BuildTool, wrapper: bool, exit: i32, output: &'static str) -> Option<u32> {
        let project = Project { wrapper, ..Project::new(std::path::PathBuf::from("/p"), Language::Java, tool, Framework::None) };
        ProcessRuntimeJdk::new(Rc::new(VersionOutput(exit, output))).runtime_jdk(&project)
    }

    #[test]
    fn the_runtime_jdk_comes_from_the_version_output_of_maven_or_gradle() {
        assert_eq!(runtime_jdk(BuildTool::Maven, true, 0, "Apache Maven 3.9\nJava version: 21.0.4, vendor: X\n"), Some(21));
        assert_eq!(runtime_jdk(BuildTool::Gradle, false, 0, "Launcher JVM:  17.0.2 (Eclipse)\n"), Some(17));
        assert_eq!(runtime_jdk(BuildTool::Maven, false, 1, "Java version: 21"), None);
        assert_eq!(runtime_jdk(BuildTool::Npm, false, 0, "Java version: 21"), None);
    }
}
