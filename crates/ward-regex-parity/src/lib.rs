//! Replays the regex dump of `RegexParityDumpTest` (Java) with `fancy-regex` and compares the
//! match positions (#1038).
#![forbid(unsafe_code)]

pub use ward_analysis_engine::domain::regex::java_compat;

use fancy_regex::Regex;
use serde::Deserialize;

/// How many matches per text the Java side records.
/// How many characters of a text a difference shows.
const EXCERPT_CHARS: usize = 120;
const MAX_MATCHES: usize = 100;

/// How many text sets the dump holds.
const SETS: usize = 5;

/// One dumped text with the spans `java.util.regex` found, in code point indices.
#[derive(Deserialize)]
struct Text {
    t: String,
    find: Vec<[usize; 2]>,
    full: bool,
    /// 0 fixture text, 1 newline appended, 2 non-ASCII letter, 3 non-ASCII digit, 4 `\r` inserted.
    #[serde(default)]
    set: usize,
}

/// One dumped pattern with every text it sees on its rule's fixtures.
#[derive(Deserialize)]
struct Entry {
    rule: String,
    key: String,
    pattern: String,
    texts: Vec<Text>,
}

/// Counts and problems of one replay.
#[derive(Debug, Default)]
pub struct Report {
    pub patterns: usize,
    pub compiled: usize,
    pub texts: usize,
    /// Patterns fancy-regex cannot compile: `rule key: error`.
    pub compile_errors: Vec<String>,
    /// Patterns that match differently: `rule key: pattern` and the first differing text.
    pub mismatches: Vec<String>,
    /// Patterns with a mismatch, per text set (see the `set` field of the dump).
    pub mismatches_by_set: [usize; SETS],
}

impl Report {
    /// True when every pattern compiled and every text matched like Java.
    pub fn is_clean(&self) -> bool {
        self.compile_errors.is_empty() && self.mismatches.is_empty()
    }
}

/// Replays `dump`, one JSON entry per line.
///
/// # Errors
///
/// Returns the parse error of the first line that is not a dump entry.
pub fn replay(dump: &str) -> Result<Report, serde_json::Error> {
    let mut report = Report::default();
    for line in dump.lines().filter(|line| !line.trim().is_empty()) {
        let entry: Entry = serde_json::from_str(line)?;
        report.patterns += 1;
        let pattern = java_compat(&entry.pattern);
        match Regex::new(&pattern) {
            Err(error) => report
                .compile_errors
                .push(format!("{} {}: {error}", entry.rule, entry.key)),
            Ok(regex) => {
                report.compiled += 1;
                report.texts += entry.texts.len();
                let anchored = Regex::new(&format!(r"\A(?:{pattern})\z")).ok();
                for set in 0..SETS {
                    let texts: Vec<&Text> = entry.texts.iter().filter(|t| t.set == set).collect();
                    if let Some(problem) = first_difference(&regex, anchored.as_ref(), &texts) {
                        report.mismatches_by_set[set] += 1;
                        report.mismatches.push(format!(
                            "[set {set}] {} {}: {}\n    {problem}",
                            entry.rule, entry.key, entry.pattern
                        ));
                    }
                }
            }
        }
    }
    Ok(report)
}

fn first_difference(regex: &Regex, anchored: Option<&Regex>, texts: &[&Text]) -> Option<String> {
    for text in texts {
        let (spans, full) = rust_matches(regex, anchored, &text.t);
        let expected: Vec<(usize, usize)> = text.find.iter().map(|s| (s[0], s[1])).collect();
        if !same_spans(&spans, &expected) || full != text.full {
            let shown: String = text.t.chars().take(EXCERPT_CHARS).collect();
            return Some(format!(
                "text {shown:?}: java {expected:?} full={} rust {spans:?} full={full}",
                text.full
            ));
        }
    }
    None
}

/// Spans in code point indices and whether the whole text matches (the `anchored` form), like
/// `Matcher#matches`.
fn rust_matches(
    regex: &Regex,
    anchored: Option<&Regex>,
    text: &str,
) -> (Vec<(usize, usize)>, bool) {
    let char_at = |byte: usize| text[..byte].chars().count();
    let mut spans = Vec::new();
    for found in regex.find_iter(text) {
        match found {
            Ok(m) if spans.len() < MAX_MATCHES => {
                spans.push((char_at(m.start()), char_at(m.end())))
            }
            _ => break,
        }
    }
    let full = anchored.is_some_and(|re| re.is_match(text).unwrap_or(false));
    (spans, full)
}

/// Equal first match and equal non-empty matches. The empty match that Java reports right after a
/// match is not compared: the engine only ever tests for a match or reads non-empty ones.
fn same_spans(rust: &[(usize, usize)], java: &[(usize, usize)]) -> bool {
    let non_empty = |spans: &[(usize, usize)]| {
        spans
            .iter()
            .filter(|(s, e)| s != e)
            .copied()
            .collect::<Vec<_>>()
    };
    rust.first() == java.first() && non_empty(rust) == non_empty(java)
}
