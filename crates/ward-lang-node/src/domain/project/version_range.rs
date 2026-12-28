//! The lowest version that a dependency range of a `package.json` accepts.

/// A major and minor version.
pub type Version = (u32, u32);

/// The lowest version `range` accepts, or none when the range does not say one: a tag, a
/// workspace or catalog reference, a URL, a path, or only an upper bound.
#[must_use]
pub fn lowest(range: &str) -> Option<Version> {
    range.split("||").map(lowest_of_set).collect::<Option<Vec<_>>>()?.into_iter().min()
}

/// The lowest version of the comparators of one set, which all hold: the highest lower bound.
fn lowest_of_set(set: &str) -> Option<Version> {
    let words: Vec<&str> = set.split_whitespace().collect();
    if let [low, "-", _] = words.as_slice() {
        return version(low);
    }
    let mut operator = "";
    let mut found = None;
    for word in words {
        let bare = word.trim_start_matches(['<', '>', '=', '^', '~']);
        if bare.is_empty() {
            operator = word;
            continue;
        }
        let own = if operator.is_empty() { &word[..word.len() - bare.len()] } else { operator };
        operator = "";
        if !own.starts_with('<') {
            found = found.max(Some(version(bare)?));
        }
    }
    found
}

/// The major and minor version of `text`, such as `v3.4.1-beta.1` or `3.x`.
fn version(text: &str) -> Option<Version> {
    let mut parts = text.trim_start_matches('v').split(['.', '-', '+']);
    let major = parts.next()?.parse().ok()?;
    let minor = match parts.next() {
        None | Some("x" | "X" | "*") => 0,
        Some(minor) => minor.parse().ok()?,
    };
    Some((major, minor))
}

#[cfg(test)]
mod tests {
    use super::lowest;

    #[test]
    fn the_lowest_accepted_version_is_read_from_a_range() {
        for (range, wanted) in [
            ("3.4.1", Some((3, 4))),
            ("^3.4.0", Some((3, 4))),
            ("~3.3", Some((3, 3))),
            ("^3", Some((3, 0))),
            ("4.x", Some((4, 0))),
            (">=3.4 <5", Some((3, 4))),
            (">= 3.4.0", Some((3, 4))),
            ("^3.3.0 || ^4.0.0", Some((3, 3))),
            ("3.4.0 - 4.0.0", Some((3, 4))),
            ("v4.0.0-beta.2", Some((4, 0))),
            ("latest", None),
            ("*", None),
            ("workspace:*", None),
            ("catalog:", None),
            ("npm:tailwindcss@3.4.0", None),
            ("<4", None),
            ("", None),
        ] {
            assert_eq!(lowest(range), wanted, "{range}");
        }
    }
}
