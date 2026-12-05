//! Which source files a check looks at.
use crate::domain::regex::JavaRegex;
use std::sync::LazyLock;

/// Which files a check looks at: production code, test code, application code or all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sources {
    /// Every file.
    All,
    /// Files that are not test sources.
    Main,
    /// Test sources only.
    Test,
    /// Files that are neither test sources nor tool configuration such as `vitest.config.ts`.
    App,
}

const TEST_PATH: &str = r"(^|/)(test|tests|__tests__|spec|Tests)/|(Test|Tests|Spec)\.(java|kt|swift)$|(^|/)test_[^/]*\.py$|_test\.py$|\.(test|spec)\.[jt]sx?$|(^|/)(populate|seed)(_[^/]*)?\.py$";
const TOOL_CONFIG: &str = r"(^|/)[^/]+\.config\.[cm]?[jt]s$";

static TEST: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(TEST_PATH).ok());
static CONFIG: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(TOOL_CONFIG).ok());

fn found(regex: &LazyLock<Option<JavaRegex>>, path: &str) -> bool {
    regex.as_ref().is_some_and(|r| r.is_match(path))
}

impl Sources {
    /// The value of a rule's `sources` parameter.
    ///
    /// # Errors
    /// Fails when the value is not `all`, `main`, `test` or `app`.
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.to_ascii_lowercase().as_str() {
            "all" => Ok(Self::All),
            "main" => Ok(Self::Main),
            "test" => Ok(Self::Test),
            "app" => Ok(Self::App),
            _ => Err("sources must be all, main, test or app".to_owned()),
        }
    }

    /// Whether a file at `path` is looked at.
    #[must_use]
    pub fn admits(self, path: &str) -> bool {
        match self {
            Self::All => true,
            Self::Main => !found(&TEST, path),
            Self::Test => found(&TEST, path),
            Self::App => !found(&TEST, path) && !found(&CONFIG, path),
        }
    }
}
