//! Replays the regex dump of `RegexParityDumpTest` (Java) with `fancy-regex` and compares the
//! match positions (#1038).

use fancy_regex::Regex;
use serde::Deserialize;
use std::fmt::Write as _;

/// How many matches per text the Java side records.
const MAX_MATCHES: usize = 100;

/// One dumped text with the spans `java.util.regex` found, in code point indices.
#[derive(Deserialize)]
struct Text {
    t: String,
    find: Vec<[usize; 2]>,
    full: bool,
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
}

impl Report {
    /// True when every pattern compiled and every text matched like Java.
    pub fn is_clean(&self) -> bool {
        self.compile_errors.is_empty() && self.mismatches.is_empty()
    }
}

/// Replays `dump`, one JSON entry per line.
pub fn replay(dump: &str) -> Report {
    let mut report = Report::default();
    for line in dump.lines().filter(|line| !line.trim().is_empty()) {
        let entry: Entry = serde_json::from_str(line).expect("dump line is valid JSON");
        report.patterns += 1;
        match Regex::new(&entry.pattern) {
            Err(error) => report
                .compile_errors
                .push(format!("{} {}: {error}", entry.rule, entry.key)),
            Ok(regex) => {
                report.compiled += 1;
                report.texts += entry.texts.len();
                let anchored = Regex::new(&format!(r"\A(?:{})\z", entry.pattern)).ok();
                if let Some(problem) = first_difference(&regex, anchored.as_ref(), &entry.texts) {
                    let mut message = String::new();
                    let _ = write!(
                        message,
                        "{} {}: {}\n    {problem}",
                        entry.rule, entry.key, entry.pattern
                    );
                    report.mismatches.push(message);
                }
            }
        }
    }
    report
}

fn first_difference(regex: &Regex, anchored: Option<&Regex>, texts: &[Text]) -> Option<String> {
    for text in texts {
        let (spans, full) = rust_matches(regex, anchored, &text.t);
        let expected: Vec<(usize, usize)> = text.find.iter().map(|s| (s[0], s[1])).collect();
        if !same_spans(&spans, &expected) || full != text.full {
            let shown: String = text.t.chars().take(120).collect();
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
