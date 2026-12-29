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
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// The tag GitHub redirects the latest-release page to, read with `HEAD` requests. A transferred
/// repository first redirects to its new latest-release page, so redirects that stay on
/// `https://github.com/` are followed, a few of them and all within one time limit.
pub struct GithubReleaseLookup {
    start: String,
    origin: String,
    time_limit: Duration,
    proxy: Option<ureq::Proxy>,
}

const ORIGIN: &str = "https://github.com/";
const LATEST: &str = "https://github.com/RicardoRB/ward-ai/releases/latest";
const RELEASE_TAG: &str = "/releases/tag/";
const MOST_REDIRECTS: u32 = 3;
const TIMEOUT: Duration = Duration::from_secs(2);

/// What an accepted redirect says: the release itself, or where to ask next.
#[derive(Debug, PartialEq, Eq)]
enum Redirect {
    Release(String),
    Follow(String),
}

impl GithubReleaseLookup {
    /// Asks github.com, through the proxy of the environment when there is one.
    pub fn github() -> GithubReleaseLookup {
        GithubReleaseLookup { start: LATEST.to_owned(), origin: ORIGIN.to_owned(), time_limit: TIMEOUT, proxy: ureq::Proxy::try_from_env() }
    }

    /// The meaning of a redirect to `location`; none when it leaves the accepted origin.
    fn redirect(&self, location: &str) -> Option<Redirect> {
        let path = location.strip_prefix(&self.origin)?;
        let tag = path.rsplit_once(RELEASE_TAG).map(|(_, tag)| tag).filter(|tag| !tag.is_empty() && !tag.contains('/'));
        Some(tag.map_or_else(|| Redirect::Follow(location.to_owned()), |tag| Redirect::Release(tag.to_owned())))
    }

    /// Where `url` redirects to, waiting at most `time_left`.
    fn location(&self, url: &str, time_left: Duration) -> Option<String> {
        let agent: ureq::Agent = ureq::Agent::config_builder().proxy(self.proxy.clone()).max_redirects(0).http_status_as_error(false).timeout_connect(Some(time_left)).timeout_global(Some(time_left)).build().into();
        let response = match agent.head(url).call() {
            Ok(response) => response,
            Err(ureq::Error::Timeout(_)) => return unknown("timeout"),
            Err(_) => return unknown("io-failure"),
        };
        let location = response.headers().get("Location").and_then(|value| value.to_str().ok()).filter(|_| response.status().is_redirection());
        location.map(str::to_owned).or_else(|| unknown("unexpected-response"))
    }
}

/// Records why the latest release stays unknown.
fn unknown<T>(reason: &str) -> Option<T> {
    log::debug!("event=update-lookup status=unknown reason={reason}");
    None
}

impl ReleaseLookup for GithubReleaseLookup {
    fn latest(&self) -> Option<String> {
        let started = Instant::now();
        let mut url = self.start.clone();
        for _ in 0..=MOST_REDIRECTS {
            let Some(time_left) = self.time_limit.checked_sub(started.elapsed()).filter(|left| !left.is_zero()) else {
                return unknown("timeout");
            };
            let location = self.location(&url, time_left)?;
            match self.redirect(&location) {
                Some(Redirect::Release(tag)) => return Some(tag),
                Some(Redirect::Follow(next)) => url = next,
                None => return unknown("refused-redirect"),
            }
        }
        unknown("too-many-redirects")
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
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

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

    /// A local server that answers its n-th request, after `delay`, with a redirect to
    /// `location(base, n)`, or with a plain `200` when that is none. Returns its base address and
    /// the number of requests it received.
    fn serve(delay: Duration, location: impl Fn(&str, usize) -> Option<String> + Send + 'static) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let requests = Arc::new(AtomicUsize::new(0));
        let (address, received) = (base.clone(), Arc::clone(&requests));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap() > 0 && !line.ends_with("\r\n\r\n") {}
                let answer = location(&address, received.fetch_add(1, Ordering::SeqCst));
                std::thread::sleep(delay);
                let head = answer.map_or_else(|| "200 OK".to_owned(), |to| format!("302 Found\r\nLocation: {to}"));
                // The client may have given up already.
                best_effort("test-response-failed", stream.write_all(format!("HTTP/1.1 {head}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()));
            }
        });
        (base, requests)
    }

    fn local(base: &str, time_limit: Duration) -> GithubReleaseLookup {
        GithubReleaseLookup { start: format!("{base}old/ward/releases/latest"), origin: base.to_owned(), time_limit, proxy: None }
    }

    const PLENTY: Duration = Duration::from_secs(30);

    #[test]
    fn the_update_check_follows_the_redirect_of_a_transferred_repository() {
        let (base, requests) = serve(Duration::ZERO, |base, request| Some(format!("{base}{}", if request == 0 { "new/ward/releases/latest" } else { "new/ward/releases/tag/v0.14.1" })));
        assert_eq!(local(&base, PLENTY).latest().as_deref(), Some("v0.14.1"));
        assert_eq!(requests.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_direct_redirect_to_the_tag_gives_the_tag() {
        let (base, requests) = serve(Duration::ZERO, |base, _| Some(format!("{base}old/ward/releases/tag/v0.14.1")));
        assert_eq!((local(&base, PLENTY).latest().as_deref(), requests.load(Ordering::SeqCst)), (Some("v0.14.1"), 1));
    }

    #[test]
    fn a_redirect_to_another_host_is_not_followed() {
        let (elsewhere, received) = serve(Duration::ZERO, |base, _| Some(format!("{base}x/releases/tag/v9.9.9")));
        for path in ["x/releases/latest", "x/releases/tag/v9.9.9"] {
            let location = format!("{elsewhere}{path}");
            let (base, _) = serve(Duration::ZERO, move |_, _| Some(location.clone()));
            assert_eq!(local(&base, PLENTY).latest(), None, "{path}");
        }
        assert_eq!(received.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn only_https_github_com_is_accepted() {
        let github = GithubReleaseLookup::github();
        assert_eq!(github.redirect("https://github.com/o/r/releases/tag/v1.2.3"), Some(Redirect::Release("v1.2.3".to_owned())));
        assert_eq!(github.redirect("https://github.com/o/r/releases/latest"), Some(Redirect::Follow("https://github.com/o/r/releases/latest".to_owned())));
        for refused in ["http://github.com/o/r/releases/tag/v1.2.3", "https://github.com.evil/o/r/releases/tag/v1.2.3", "https://github.com@evil/o/r/releases/tag/v1.2.3", "//github.com/o/r/releases/tag/v1.2.3", "/o/r/releases/tag/v1.2.3", "https://evil/https://github.com/o/r/releases/tag/v1.2.3"] {
            assert_eq!(github.redirect(refused), None, "{refused}");
        }
    }

    #[test]
    fn a_redirect_loop_stops_at_the_limit() {
        let (base, requests) = serve(Duration::ZERO, |base, _| Some(format!("{base}old/ward/releases/latest")));
        assert_eq!(local(&base, PLENTY).latest(), None);
        assert_eq!(requests.load(Ordering::SeqCst), 1 + MOST_REDIRECTS as usize);
    }

    #[test]
    fn one_time_limit_covers_all_requests_together() {
        let (delay, limit) = (Duration::from_millis(1000), Duration::from_millis(1500));
        let (base, _) = serve(delay, |base, request| Some(format!("{base}{}", if request < 2 { "new/ward/releases/latest" } else { "new/ward/releases/tag/v0.14.1" })));
        let started = Instant::now();
        assert_eq!(local(&base, limit).latest(), None);
        let elapsed = started.elapsed();
        assert!(elapsed >= delay && elapsed < delay * 3, "{elapsed:?}");
    }

    #[test]
    fn a_response_that_is_no_redirect_gives_no_release() {
        let (base, _) = serve(Duration::ZERO, |_, _| None);
        assert_eq!(local(&base, PLENTY).latest(), None);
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
