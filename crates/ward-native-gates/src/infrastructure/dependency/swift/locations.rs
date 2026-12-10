//! Package locations in one spelling: no scheme, user, `.git` suffix or trailing slash, lower case.

use regex::Regex;
use std::sync::LazyLock;

static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9+.-]*://").expect("scheme pattern"));
static SCP_LIKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^@/:]+@([^:/]+):(.*)$").expect("scp pattern"));
static USER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^/@]*@").expect("user pattern"));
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
    fn every_spelling_of_a_location_gives_one_name() {
        for spelling in ["https://github.com/Apple/swift-log.git", "git@github.com:apple/swift-log.git", "ssh://git@github.com/apple/swift-log/", "https://user@GitHub.com/apple/swift-log.git/", " github.com/apple/swift-log "] {
            assert_eq!(normalize(spelling), "github.com/apple/swift-log", "{spelling}");
        }
        assert_eq!(normalize("swift-log"), "swift-log");
    }
}
