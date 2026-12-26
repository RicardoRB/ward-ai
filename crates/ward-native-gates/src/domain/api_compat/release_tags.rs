//! Which Git tags are releases, and which release is the latest.

/// Most digits of one number of a tag; more could overflow a `u64` after parsing.
const MAX_NUMBER_DIGITS: usize = 9;

/// The numbers of a tag such as `v1.2.3` or `1.2`: at least two dot-separated numbers of one to
/// nine digits, after an optional `v`.
fn version(tag: &str) -> Option<Vec<u64>> {
    let numbers: Vec<&str> = tag.strip_prefix('v').unwrap_or(tag).split('.').collect();
    let valid = numbers.len() >= 2
        && numbers
            .iter()
            .all(|n| (1..=MAX_NUMBER_DIGITS).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()));
    if !valid {
        return None;
    }
    numbers.iter().map(|n| n.parse().ok()).collect()
}

fn order(first: &[u64], second: &[u64]) -> std::cmp::Ordering {
    (0..first.len().max(second.len()))
        .map(|at| {
            let left = first.get(at).copied().unwrap_or(0);
            let right = second.get(at).copied().unwrap_or(0);
            left.cmp(&right)
        })
        .find(|found| found.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// The highest release among `tags`; the first of equal ones.
#[must_use]
pub fn highest(tags: &[String]) -> Option<&str> {
    let mut best: Option<(&str, Vec<u64>)> = None;
    for tag in tags {
        let Some(found) = version(tag) else { continue };
        if best.as_ref().is_none_or(|(_, kept)| order(&found, kept).is_gt()) {
            best = Some((tag, found));
        }
    }
    best.map(|(tag, _)| tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn the_highest_release_wins_by_number_not_by_text() {
        assert_eq!(highest(&tags(&["v1.9.0", "v1.10.0", "v1.2"])), Some("v1.10.0"));
    }

    #[test]
    fn other_tags_are_not_releases_and_equal_releases_keep_the_first() {
        assert_eq!(highest(&tags(&["nightly", "v1", "1.0", "v1.0.0", "1.0.0-rc1"])), Some("1.0"));
        assert_eq!(highest(&tags(&["latest"])), None);
        assert_eq!(highest(&tags(&["v1234567890.1"])), None);
    }
}
