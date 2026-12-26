//! Hotspots: the files that are both complex and changed often. A file scores the number of
//! commits that changed it in the period times its total cyclomatic complexity.

use std::collections::{BTreeMap, BTreeSet};

/// The functions listed for each file.
pub const FUNCTIONS_SHOWN: usize = 3;
/// The period of `ward hotspots` without `--since`.
pub const DEFAULT_SINCE: &str = "1y";
/// The size of the list without `--top`.
pub const DEFAULT_TOP: usize = 10;

/// One path of a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Touched(String),
    Renamed { from: String, to: String },
}

/// The paths one commit changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Commit {
    pub changes: Vec<Change>,
}

/// A function and its cyclomatic complexity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionComplexity {
    pub line: u32,
    pub complexity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotspot {
    pub path: String,
    pub commits: u32,
    pub complexity: u32,
    pub score: u64,
    /// The most complex functions, the most complex first.
    pub functions: Vec<FunctionComplexity>,
}

/// The commits that changed each path, each under its current name: `commits` come newest first,
/// so a rename seen on the way back names the path of every older change of the file.
pub fn commit_counts(commits: &[Commit]) -> BTreeMap<String, u32> {
    let mut current: BTreeMap<String, String> = BTreeMap::new();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for commit in commits {
        let mut touched: BTreeSet<String> = BTreeSet::new();
        for change in &commit.changes {
            match change {
                Change::Touched(path) => touched.insert(current.get(path).unwrap_or(path).clone()),
                Change::Renamed { from, to } => {
                    let now = current.get(to).unwrap_or(to).clone();
                    current.insert(from.clone(), now.clone());
                    touched.insert(now)
                }
            };
        }
        for path in touched {
            *counts.entry(path).or_default() += 1;
        }
    }
    counts
}

/// The `top` files by score, the highest first. A file that `complexities` does not hold (not
/// analysed, generated, deleted) or that has no function is left out, and so is a vendored one.
pub fn rank(counts: &BTreeMap<String, u32>, complexities: &BTreeMap<String, Vec<FunctionComplexity>>, top: usize) -> Vec<Hotspot> {
    let mut found: Vec<Hotspot> = counts
        .iter()
        .filter(|(path, _)| !super::minified::vendored_path(path))
        .filter_map(|(path, commits)| {
            let functions = complexities.get(path)?;
            let complexity: u32 = functions.iter().map(|function| function.complexity).sum();
            let mut worst = functions.clone();
            worst.sort_by(|left, right| right.complexity.cmp(&left.complexity).then(left.line.cmp(&right.line)));
            worst.truncate(FUNCTIONS_SHOWN);
            Some(Hotspot { path: path.clone(), commits: *commits, complexity, score: u64::from(*commits) * u64::from(complexity), functions: worst })
        })
        .filter(|hotspot| hotspot.score > 0)
        .collect();
    found.sort_by(|left, right| right.score.cmp(&left.score).then(left.path.cmp(&right.path)));
    found.truncate(top);
    found
}

/// Digits of a year in a `YYYY-MM-DD` date.
const YEAR_DIGITS: usize = 4;
const MONTHS_PER_YEAR: u32 = 12;
const MOST_DAYS_IN_A_MONTH: u32 = 31;

/// The value of Git's `--since` for `1y`, `6m`, `2w`, `90d` or a `YYYY-MM-DD` date.
///
/// Anything else is refused, because Git reads an unknown word as "now" and would count no commit.
/// A date gets the time `00:00:00`, because Git gives a bare date the current time of day and would
/// leave out the commits of that day made before it.
///
/// # Errors
/// Fails with the reason when `input` is neither a duration nor a date.
pub fn since_argument(input: &str) -> Result<String, String> {
    let refuse = || format!("--since '{input}' is neither a duration (1y, 6m, 2w, 90d) nor a date (YYYY-MM-DD)");
    if let Some((unit, digits)) = input.char_indices().last().map(|(at, unit)| (unit, &input[..at])) {
        let word = match unit {
            'd' => Some("days"),
            'w' => Some("weeks"),
            'm' => Some("months"),
            'y' => Some("years"),
            _ => None,
        };
        if let Some(word) = word {
            return match digits.parse::<u32>() {
                Ok(count) if count > 0 => Ok(format!("{count} {word} ago")),
                _ => Err(refuse()),
            };
        }
    }
    let parts: Vec<&str> = input.split('-').collect();
    let number = |text: &str, width: usize| if text.len() == width && text.bytes().all(|byte| byte.is_ascii_digit()) { text.parse::<u32>().ok() } else { None };
    match parts.as_slice() {
        [year, month, day] if number(year, YEAR_DIGITS).is_some() && number(month, 2).is_some_and(|m| (1..=MONTHS_PER_YEAR).contains(&m)) && number(day, 2).is_some_and(|d| (1..=MOST_DAYS_IN_A_MONTH).contains(&d)) => Ok(format!("{input} 00:00:00")),
        _ => Err(refuse()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touched(paths: &[&str]) -> Commit {
        Commit { changes: paths.iter().map(|path| Change::Touched((*path).to_owned())).collect() }
    }

    fn functions(values: &[(u32, u32)]) -> Vec<FunctionComplexity> {
        values.iter().map(|(line, complexity)| FunctionComplexity { line: *line, complexity: *complexity }).collect()
    }

    #[test]
    fn a_commit_counts_once_for_a_path_and_renames_follow_the_current_path() {
        let rename = Commit { changes: vec![Change::Renamed { from: "old.rs".to_owned(), to: "new.rs".to_owned() }] };
        // Newest first: new.rs, then the rename, then two changes of old.rs.
        let commits = [touched(&["new.rs", "new.rs"]), rename, touched(&["old.rs"]), touched(&["old.rs", "other.rs"])];
        let counts = commit_counts(&commits);
        assert_eq!(counts.get("new.rs"), Some(&4));
        assert_eq!(counts.get("old.rs"), None);
        assert_eq!(counts.get("other.rs"), Some(&1));
    }

    #[test]
    fn files_rank_by_commits_times_complexity_and_the_list_is_cut_at_top() {
        let counts = BTreeMap::from([("a.rs".to_owned(), 5), ("b.rs".to_owned(), 2), ("c.rs".to_owned(), 9)]);
        let complexities = BTreeMap::from([
            ("a.rs".to_owned(), functions(&[(1, 4), (10, 9), (20, 2), (30, 7), (40, 1)])),
            ("b.rs".to_owned(), functions(&[(3, 30)])),
            ("c.rs".to_owned(), functions(&[(1, 1)])),
        ]);
        let ranked = rank(&counts, &complexities, 2);
        assert_eq!(ranked.iter().map(|hotspot| (hotspot.path.as_str(), hotspot.score)).collect::<Vec<_>>(), [("a.rs", 115), ("b.rs", 60)]);
        assert_eq!(ranked[0].commits, 5);
        assert_eq!(ranked[0].complexity, 23);
        assert_eq!(ranked[0].functions, functions(&[(10, 9), (30, 7), (1, 4)]));
    }

    #[test]
    fn files_that_are_not_analysed_or_are_deleted_or_vendored_are_left_out() {
        let counts = BTreeMap::from([("README.md".to_owned(), 50), ("gone.rs".to_owned(), 50), ("vendor/lib.js".to_owned(), 50), ("real.rs".to_owned(), 1)]);
        let complexities = BTreeMap::from([("vendor/lib.js".to_owned(), functions(&[(1, 9)])), ("real.rs".to_owned(), functions(&[(1, 2)])), ("empty.rs".to_owned(), Vec::new())]);
        let ranked = rank(&counts, &complexities, 10);
        assert_eq!(ranked.iter().map(|hotspot| hotspot.path.as_str()).collect::<Vec<_>>(), ["real.rs"]);
    }

    #[test]
    fn since_takes_durations_and_dates_and_refuses_the_rest() {
        assert_eq!(since_argument("1y"), Ok("1 years ago".to_owned()));
        assert_eq!(since_argument("90d"), Ok("90 days ago".to_owned()));
        assert_eq!(since_argument("6m"), Ok("6 months ago".to_owned()));
        assert_eq!(since_argument("2w"), Ok("2 weeks ago".to_owned()));
        assert_eq!(since_argument("2026-01-31"), Ok("2026-01-31 00:00:00".to_owned()));
        for bad in ["", "0d", "d", "yesterday", "2026-13-01", "26-01-01", "--all", "1.5y"] {
            assert!(since_argument(bad).is_err(), "{bad}");
        }
    }
}
