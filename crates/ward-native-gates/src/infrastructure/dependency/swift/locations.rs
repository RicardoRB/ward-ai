//! Package locations in one spelling: no scheme, user, `.git` suffix or trailing slash, lower case.

use ward_analysis_engine::domain::regex::StdBuiltin;
use std::sync::LazyLock;

static SCHEME: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"^[A-Za-z][A-Za-z0-9+.-]*://"));
static SCP_LIKE: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"^[^@/:]+@([^:/]+):(.*)$"));
static USER: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"^[^/@]*@"));
const GIT_SUFFIX: &str = ".git";

pub fn normalize(location: &str) -> String {
    let mut text = location.trim().to_owned();
    if !SCHEME.is_match(&text)
        && let Some(scp) = SCP_LIKE.captures(&text)
    {
        text = format!("{}/{}", &scp[1], &scp[2]);
    }
    let text = SCHEME.replace(&text, "").into_owned();
    let text = USER.replace(&text, "").to_lowercase();
    let text = text.trim_end_matches('/');
    let text = text.strip_suffix(GIT_SUFFIX).unwrap_or(text);
    text.trim_end_matches('/').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_patterns_compile() {
        assert!(SCHEME.compiled() && SCP_LIKE.compiled() && USER.compiled());
    }

    #[test]
    fn every_spelling_of_a_location_gives_one_name() {
        for spelling in ["https://github.com/Apple/swift-log.git", "git@github.com:apple/swift-log.git", "ssh://git@github.com/apple/swift-log/", "https://user@GitHub.com/apple/swift-log.git/", " github.com/apple/swift-log "] {
            assert_eq!(normalize(spelling), "github.com/apple/swift-log", "{spelling}");
        }
        assert_eq!(normalize("swift-log"), "swift-log");
    }
}
