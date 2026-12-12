//! The reviewed suppressions a project already carries from the tools Ward replaces (#974).
//!
//! Only a suppression that names its rule and covers one line is reviewed: `eslint-disable-next-line
//! <rule>[, <rule>] [-- reason]` and `eslint-disable-line <rule>[, <rule>] [-- reason]`, as a `//` or
//! a one-line `/* */` comment. A bare `eslint-disable-next-line` or `eslint-disable-line` with no
//! rule, and every `eslint-disable` or `eslint-enable` block comment (a whole file or a region), is
//! not honored: it hides every rule over any number of lines without a decision about one finding.
//! A rule of ESLint is honored for the Ward rule that mirrors it.

/// The comment of a Python file that marks a line as reviewed for one code of its checker.
pub const NOQA: &str = "noqa";
/// The comment that suppressed a finding of the next line.
pub const NEXT_LINE: &str = "eslint-disable-next-line";
/// The comment that suppressed a finding of its own line.
pub const SAME_LINE: &str = "eslint-disable-line";

/// One rule that a comment suppresses on one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSuppression {
    /// The line the comment covers, 1-based.
    pub line: usize,
    /// The rule id as written: an ESLint id such as `no-eval` or `@typescript-eslint/no-explicit-any`, or the code of a `noqa`.
    pub rule: String,
    /// What follows `--` in the comment, when it says something.
    pub reason: Option<String>,
    /// `eslint-disable-next-line`, `eslint-disable-line` or `noqa`.
    pub directive: &'static str,
}

/// The ESLint rules whose Ward rule has another name, as `testdata/catalog` pairs them: the id of
/// ESLint, then the last segment of the id of the Ward rule. A test reads the catalog and fails when
/// a row of it is neither here nor named like its ESLint rule.
const RENAMED: [(&str, &str); 29] = [
    ("array-type", "array-type-style"),
    ("camelcase", "naming"),
    ("curly", "need-braces"),
    ("default-case", "missing-switch-default"),
    ("default-case-last", "default-comes-last"),
    ("default-case-last", "use-default-switch-clause-last"),
    ("max-depth", "nesting-depth"),
    ("max-len", "line-length"),
    ("max-lines", "file-length"),
    ("max-lines-per-function", "function-length"),
    ("max-params", "parameter-count"),
    ("max-statements", "executable-statement-count"),
    ("member-ordering", "declaration-order"),
    ("no-cond-assign", "inner-assignment"),
    ("no-empty", "empty-block"),
    ("no-fallthrough", "fall-through"),
    ("no-inline-comments", "trailing-comment"),
    ("no-invalid-void-type", "no-confusing-void-type"),
    ("no-lone-blocks", "avoid-nested-blocks"),
    ("no-magic-numbers", "magic-number"),
    ("no-param-reassign", "parameter-assignment"),
    ("no-restricted-imports", "illegal-import"),
    ("no-shadow", "hidden-field"),
    ("no-ternary", "avoid-inline-conditionals"),
    ("no-unused-vars", "unused-local-variable"),
    ("no-useless-assignment", "unused-assignment"),
    ("no-warning-comments", "todo-comment"),
    ("prefer-find", "use-array-find"),
    ("sort-imports", "custom-import-order"),
];

fn last_segment(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

/// Whether the ESLint rule `eslint` is the one the Ward rule `ward` mirrors. A plugin prefix
/// (`@typescript-eslint/`) is ignored on both sides.
#[must_use]
pub fn eslint_mirrors(eslint: &str, ward: &str) -> bool {
    let (eslint, ward) = (last_segment(eslint), last_segment(ward));
    eslint == ward || RENAMED.iter().any(|(from, to)| *from == eslint && *to == ward)
}

/// The suppressions of ESLint that the comments of a JavaScript or TypeScript text hold.
#[must_use]
pub fn eslint_suppressions(text: &str) -> Vec<ProjectSuppression> {
    text.lines().enumerate().flat_map(|(index, line)| line_suppressions(index + 1, line)).collect()
}

impl ProjectSuppression {
    /// Whether the comment is for the Ward rule `ward`. A `noqa` of F401 is for `unused-import`.
    #[must_use]
    pub fn covers(&self, ward: &str) -> bool {
        if self.directive == NOQA {
            return self.rule == "F401" && last_segment(ward) == "unused-import";
        }
        eslint_mirrors(&self.rule, ward)
    }
}

/// The `noqa` comments of a Python text that cover F401: a bare `# noqa` or one listing F401. A
/// comment covers every line of its statement, as a statement stays open while its brackets do.
#[must_use]
pub fn noqa_suppressions(text: &str) -> Vec<ProjectSuppression> {
    let mut found = Vec::new();
    let (mut depth, mut start, mut marked) = (0_i64, 1, false);
    for (index, line) in text.lines().enumerate() {
        let (code, comment) = line.split_once('#').map_or((line, ""), |(code, comment)| (code, comment));
        marked |= covers_f401(comment);
        depth += code.matches(['(', '[', '{']).count() as i64 - code.matches([')', ']', '}']).count() as i64;
        if depth <= 0 {
            depth = 0;
            if marked {
                found.extend((start..=index + 1).map(|line| ProjectSuppression { line, rule: "F401".to_owned(), reason: None, directive: NOQA }));
            }
            (start, marked) = (index + 2, false);
        }
    }
    found
}

fn covers_f401(comment: &str) -> bool {
    let comment = comment.trim().to_ascii_lowercase();
    comment.strip_prefix(NOQA).is_some_and(|rest| rest.is_empty() || rest.starts_with(':') && rest.contains("f401"))
}

fn line_suppressions(line_number: usize, line: &str) -> Vec<ProjectSuppression> {
    let mut found = Vec::new();
    for (start, opener) in line.match_indices("//").chain(line.match_indices("/*")) {
        let body = line[start + opener.len()..].trim_start();
        let body = if opener == "/*" { body.split("*/").next().unwrap_or(body) } else { body };
        for (directive, covers) in [(NEXT_LINE, line_number + 1), (SAME_LINE, line_number)] {
            if let Some(rest) = body.strip_prefix(directive).filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace)) {
                found.extend(named(rest, covers, directive));
            }
        }
    }
    found
}

/// One suppression per rule the comment names; none when it names no rule.
fn named(rest: &str, line: usize, directive: &'static str) -> Vec<ProjectSuppression> {
    let (rules, reason) = rest.split_once(" -- ").map_or((rest, None), |(rules, reason)| (rules, Some(reason.trim())));
    let reason = reason.filter(|reason| !reason.is_empty()).map(str::to_owned);
    rules
        .split(',')
        .map(str::trim)
        .filter(|rule| !rule.is_empty() && !rule.contains(char::is_whitespace))
        .map(|rule| ProjectSuppression { line, rule: rule.to_owned(), reason: reason.clone(), directive })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Vec<(usize, &'static str, String, Option<String>)> {
        eslint_suppressions(text).into_iter().map(|s| (s.line, s.directive, s.rule, s.reason)).collect()
    }

    #[test]
    fn the_next_line_comment_covers_the_following_line_with_its_reason() {
        let text = "// eslint-disable-next-line no-eval -- reviewed: constant input\nconst a = eval(\"1\");\n";
        assert_eq!(one(text), [(2, NEXT_LINE, "no-eval".to_owned(), Some("reviewed: constant input".to_owned()))]);
    }

    #[test]
    fn the_same_line_comment_covers_its_own_line_and_block_comments_count() {
        assert_eq!(one("run(); // eslint-disable-line no-eval\n"), [(1, SAME_LINE, "no-eval".to_owned(), None)]);
        assert_eq!(one("/* eslint-disable-next-line no-eval */\nx;\n"), [(2, NEXT_LINE, "no-eval".to_owned(), None)]);
    }

    #[test]
    fn several_rules_are_one_suppression_each() {
        let rules: Vec<String> = one("// eslint-disable-next-line no-eval, @typescript-eslint/no-explicit-any -- why\n").into_iter().map(|s| s.2).collect();
        assert_eq!(rules, ["no-eval", "@typescript-eslint/no-explicit-any"]);
    }

    #[test]
    fn a_comment_without_a_rule_or_for_a_whole_region_is_not_reviewed() {
        for text in [
            "// eslint-disable-next-line\nx;\n",
            "// eslint-disable-line -- because\n",
            "/* eslint-disable */\nx;\n",
            "/* eslint-disable no-eval */\nx;\n",
            "// eslint-enable no-eval\n",
            "// eslint-disable-next-lines no-eval\n",
            "const url = \"http://example.com/eslint-disable-line\";\n",
        ] {
            assert_eq!(one(text), [], "{text}");
        }
    }

    #[test]
    fn a_noqa_for_f401_covers_every_line_of_its_statement() {
        let text = "import a  # noqa\nfrom b import (  # NOQA:E501,F401\n    c,\n)\nimport d  # noqa: E501\nimport e  # noqa because\n";
        let lines: Vec<usize> = noqa_suppressions(text).iter().map(|s| s.line).collect();
        assert_eq!(lines, [1, 2, 3, 4]);
        assert!(noqa_suppressions("import a\n")[..].is_empty());
    }

    #[test]
    fn a_noqa_is_for_the_unused_import_rule_only() {
        let noqa = &noqa_suppressions("import a  # noqa\n")[0];
        assert!(noqa.covers("ward:python/unused-import"));
        assert!(!noqa.covers("ward:python/unused-local-variable"));
    }

    #[test]
    fn an_eslint_rule_mirrors_the_ward_rule_of_its_name_or_its_listed_alias() {
        assert!(eslint_mirrors("no-eval", "ward:javascript/no-eval"));
        assert!(eslint_mirrors("@typescript-eslint/no-explicit-any", "ward:typescript/no-explicit-any"));
        assert!(eslint_mirrors("max-params", "ward:typescript/parameter-count"));
        assert!(!eslint_mirrors("no-eval", "ward:javascript/no-implied-eval"));
        assert!(!eslint_mirrors("max-params", "ward:typescript/function-length"));
    }
}
