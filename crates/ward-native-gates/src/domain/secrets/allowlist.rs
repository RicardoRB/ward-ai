//! An allowlist: paths, regexes and stopwords that make a path or a finding acceptable.

use ward_analysis_engine::domain::regex::JavaRegex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Secret,
    Match,
    Line,
}

/// What a regex of an allowlist is tried on.
pub struct Candidate<'a> {
    pub path: &'a str,
    pub secret: &'a str,
    pub matched: &'a str,
    pub line: &'a str,
}

#[derive(Debug, Clone)]
pub struct Allowlist {
    paths: Vec<JavaRegex>,
    regexes: Vec<JavaRegex>,
    stopwords: Vec<String>,
    target: Target,
    all: bool,
}

impl Allowlist {
    /// `stopwords` are lowered here; `all` means every held condition must be true.
    pub fn new(paths: Vec<JavaRegex>, regexes: Vec<JavaRegex>, stopwords: &[String], target: Target, all: bool) -> Allowlist {
        let stopwords = stopwords.iter().map(|word| word.to_lowercase()).collect();
        Allowlist { paths, regexes, stopwords, target, all }
    }

    fn path_matches(&self, path: &str) -> bool {
        !self.paths.is_empty() && !path.is_empty() && self.paths.iter().any(|pattern| pattern.is_match(path))
    }

    /// Whether the whole file is skipped.
    pub fn skips_file(&self, path: &str) -> bool {
        self.path_matches(path) && (!self.all || (self.regexes.is_empty() && self.stopwords.is_empty()))
    }

    fn subject<'a>(&self, candidate: &Candidate<'a>) -> &'a str {
        match self.target {
            Target::Match => candidate.matched,
            Target::Line => candidate.line,
            Target::Secret => candidate.secret,
        }
    }

    /// Whether the candidate finding is allowed.
    pub fn allows(&self, candidate: &Candidate<'_>) -> bool {
        let mut held = Vec::new();
        if !self.paths.is_empty() {
            held.push(self.path_matches(candidate.path));
        }
        if !self.regexes.is_empty() {
            let subject = self.subject(candidate);
            held.push(self.regexes.iter().any(|pattern| pattern.is_match(subject)));
        }
        if !self.stopwords.is_empty() {
            let lower = candidate.secret.to_lowercase();
            held.push(self.stopwords.iter().any(|word| lower.contains(word.as_str())));
        }
        match (held.is_empty(), self.all) {
            (true, _) => false,
            (false, true) => held.iter().all(|answer| *answer),
            (false, false) => held.iter().any(|answer| *answer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn re(text: &str) -> JavaRegex {
        JavaRegex::new(text).expect("test pattern compiles")
    }

    fn candidate<'a>(path: &'a str, secret: &'a str) -> Candidate<'a> {
        Candidate { path, secret, matched: "key=SECRET1", line: "key=SECRET1 # x" }
    }

    #[test]
    fn any_condition_allows_and_all_needs_every_one() {
        let any = Allowlist::new(vec![re("docs/")], vec![re("^SECRET")], &["fake".to_owned()], Target::Secret, false);
        assert!(any.allows(&candidate("docs/a", "other")));
        assert!(any.allows(&candidate("src/a", "SECRET1")));
        assert!(any.allows(&candidate("src/a", "a FAKE one")));
        assert!(!any.allows(&candidate("src/a", "plain")));
        let all = Allowlist::new(vec![re("docs/")], vec![re("^SECRET")], &[], Target::Secret, true);
        assert!(all.allows(&candidate("docs/a", "SECRET1")));
        assert!(!all.allows(&candidate("src/a", "SECRET1")));
        assert!(!all.skips_file("docs/a") && any.skips_file("docs/a"));
    }

    #[test]
    fn the_target_picks_the_text_and_an_empty_list_allows_nothing() {
        let list = |target| Allowlist::new(Vec::new(), vec![re("# x$")], &[], target, false);
        assert!(list(Target::Line).allows(&candidate("a", "s")));
        assert!(!list(Target::Match).allows(&candidate("a", "s")));
        assert!(!list(Target::Secret).allows(&candidate("a", "s")));
        assert!(list(Target::Match).allows(&Candidate { matched: "# x", ..candidate("a", "s") }));
        assert!(!Allowlist::new(Vec::new(), Vec::new(), &[], Target::Secret, false).allows(&candidate("a", "s")));
        assert!(!any_path("").skips_file(""));
    }

    fn any_path(path: &str) -> Allowlist {
        Allowlist::new(vec![re(path)], Vec::new(), &[], Target::Secret, false)
    }
}
