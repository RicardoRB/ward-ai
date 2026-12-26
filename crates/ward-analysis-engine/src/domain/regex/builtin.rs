//! Patterns written in the source of a check. A pattern that does not compile matches nothing and
//! is logged once, so a mistake in one check never stops the analysis of a project. Each language
//! crate tests its patterns with [`literal_arguments`], so a broken one fails a test.
use super::{Captures, JavaRegex};
use regex::Regex;
use std::borrow::Cow;

fn log_invalid(reason: &str) {
    log::error!("event=builtin-pattern-invalid reason={reason}");
}

/// A built-in pattern with Java semantics, or nothing when the source does not compile.
#[derive(Debug, Clone)]
pub struct Builtin(Option<JavaRegex>);

impl Builtin {
    /// Compiles `source`.
    #[must_use]
    pub fn new(source: &str) -> Self {
        match JavaRegex::new(source) {
            Ok(regex) => Self(Some(regex)),
            Err(error) => {
                log_invalid(error.reason());
                Self(None)
            }
        }
    }

    /// Whether the pattern matches somewhere in `text`.
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(text))
    }

    /// Whether the pattern matches the whole of `text`.
    #[must_use]
    pub fn is_whole_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_whole_match(text))
    }

    /// The groups of the first match in `text`.
    #[must_use]
    pub fn captures(&self, text: &str) -> Option<Captures> {
        self.0.as_ref()?.captures(text)
    }

    /// The groups of every match in `text`.
    #[must_use]
    pub fn captures_all(&self, text: &str) -> Vec<Captures> {
        self.0.as_ref().map(|regex| regex.captures_all(text)).unwrap_or_default()
    }

    /// The groups of the match of the whole `text`.
    #[must_use]
    pub fn whole_captures(&self, text: &str) -> Option<Captures> {
        self.0.as_ref()?.whole_captures(text)
    }

    /// The character range of every match in `text`.
    #[must_use]
    pub fn find_all(&self, text: &str) -> Vec<(usize, usize)> {
        self.0.as_ref().map(|regex| regex.find_all(text)).unwrap_or_default()
    }
}

impl From<JavaRegex> for Builtin {
    fn from(regex: JavaRegex) -> Self {
        Self(Some(regex))
    }
}

/// A built-in pattern of the `regex` crate, or nothing when the source does not compile.
#[derive(Debug, Clone)]
pub struct StdBuiltin(Option<Regex>);

impl StdBuiltin {
    /// Compiles `source`.
    #[must_use]
    pub fn new(source: &str) -> Self {
        match Regex::new(source) {
            Ok(regex) => Self(Some(regex)),
            Err(error) => {
                log_invalid(&error.to_string());
                Self(None)
            }
        }
    }

    /// Whether the pattern compiled.
    #[must_use]
    pub fn compiled(&self) -> bool {
        self.0.is_some()
    }

    /// Whether the pattern matches somewhere in `text`.
    #[must_use]
    pub fn is_match(&self, text: &str) -> bool {
        self.0.as_ref().is_some_and(|regex| regex.is_match(text))
    }

    /// The first match in `text`.
    #[must_use]
    pub fn find<'t>(&self, text: &'t str) -> Option<regex::Match<'t>> {
        self.0.as_ref()?.find(text)
    }

    /// The groups of the first match in `text`.
    #[must_use]
    pub fn captures<'t>(&self, text: &'t str) -> Option<regex::Captures<'t>> {
        self.0.as_ref()?.captures(text)
    }

    /// The groups of every match in `text`.
    pub fn captures_iter<'t>(
        &self,
        text: &'t str,
    ) -> impl Iterator<Item = regex::Captures<'t>> {
        self.0.iter().flat_map(move |regex| regex.captures_iter(text))
    }

    /// How many times the pattern matches in `text`.
    #[must_use]
    pub fn count(&self, text: &str) -> usize {
        self.0.as_ref().map_or(0, |regex| regex.find_iter(text).count())
    }

    /// `text` with the first match replaced by `with`.
    #[must_use]
    pub fn replace<'t>(&self, text: &'t str, with: &str) -> Cow<'t, str> {
        self.0.as_ref().map_or(Cow::Borrowed(text), |regex| regex.replace(text, with))
    }

    /// `text` with every match replaced by `with`.
    #[must_use]
    pub fn replace_all<'t>(&self, text: &'t str, with: &str) -> Cow<'t, str> {
        self.0.as_ref().map_or(Cow::Borrowed(text), |regex| regex.replace_all(text, with))
    }
}

/// The string literals that follow `constructor(` in `source` (`Builtin::new(r"..")`), unescaped.
/// A language crate's test reads its own sources and compiles each one, so a pattern that never
/// compiles fails a test. An argument that is not a literal (`format!`, `concat!`) is skipped.
#[must_use]
pub fn literal_arguments(source: &str, constructor: &str) -> Vec<String> {
    let opener = format!("{constructor}(");
    source
        .match_indices(&opener)
        .filter_map(|(at, _)| literal_at(source[at + opener.len()..].trim_start()))
        .collect()
}

/// How many string literals follow one of `constructors` in `texts`, and those among them that the
/// `regex` crate rejects: a language crate's test reads its own sources and fails on a broken
/// pattern, or on finding none.
#[must_use]
pub fn built_in_pattern_report(texts: &[String], constructors: &[&str]) -> (usize, Vec<String>) {
    let patterns: Vec<String> = texts
        .iter()
        .flat_map(|text| constructors.iter().flat_map(move |constructor| literal_arguments(text, constructor)))
        .collect();
    let broken = patterns.iter().filter(|pattern| Regex::new(pattern).is_err()).cloned().collect();
    (patterns.len(), broken)
}

fn literal_at(text: &str) -> Option<String> {
    match text.strip_prefix('r') {
        Some(raw) => raw_literal(raw),
        None => escaped_literal(text.strip_prefix('"')?),
    }
}

fn raw_literal(text: &str) -> Option<String> {
    let hashes = text.chars().take_while(|c| *c == '#').count();
    let body = text[hashes..].strip_prefix('"')?;
    let closing = format!("\"{}", "#".repeat(hashes));
    Some(body[..body.find(&closing)?].to_owned())
}

fn escaped_literal(body: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = body.chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => out.push_str(&escape(&mut chars)?),
            other => out.push(other),
        }
    }
}

/// One escape of a normal literal; a line continuation drops the blanks of the next line.
fn escape(chars: &mut std::str::Chars<'_>) -> Option<String> {
    Some(match chars.next()? {
        'n' => "\n".into(),
        't' => "\t".into(),
        'r' => "\r".into(),
        '0' => "\0".into(),
        '\n' => {
            let rest = chars.as_str().trim_start();
            *chars = rest.chars();
            String::new()
        }
        other => other.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Builtin, StdBuiltin, built_in_pattern_report, literal_arguments};

    #[test]
    fn a_pattern_that_does_not_compile_matches_nothing() {
        assert!(!Builtin::new("(").is_match("("));
        let std = StdBuiltin::new("(");
        assert!(!std.compiled());
        assert_eq!(std.count("("), 0);
        assert_eq!(std.replace_all("(", "x"), "(");
    }

    #[test]
    fn a_pattern_finds_counts_and_replaces() {
        let std = StdBuiltin::new(r"(\d+)");
        assert_eq!(&std.captures("a12b").expect("a match")[1], "12");
        assert_eq!(std.captures_iter("1 22").count(), 2);
        assert_eq!(std.replace("1 2", "#"), "# 2");
        assert!(Builtin::new(r"\d+").is_whole_match("12"));
    }

    #[test]
    fn literal_arguments_reads_raw_and_escaped_literals_and_skips_the_rest() {
        let source = r####"
            Builtin::new(r"a\d");
            Builtin::new(r##"b"#"##);
            Builtin::new("c\\w\"");
            Builtin::new(&format!("x"));
            Builtin::new("d\
                          e");
        "####;
        assert_eq!(
            literal_arguments(source, "Builtin::new"),
            [r"a\d", "b\"#", "c\\w\"", "de"]
        );
    }

    #[test]
    fn the_report_counts_every_literal_after_any_constructor_and_lists_the_broken_ones() {
        let texts = vec![
            r#"Builtin::new(r"a+"); ascii("b("); other("c")"#.to_owned(),
            r#"ascii("d")"#.to_owned(),
        ];
        let (found, broken) = built_in_pattern_report(&texts, &["Builtin::new", "ascii"]);
        assert_eq!(found, 3);
        assert_eq!(broken, ["b("]);
        assert_eq!(built_in_pattern_report(&[], &["ascii"]), (0, vec![]));
    }
}
