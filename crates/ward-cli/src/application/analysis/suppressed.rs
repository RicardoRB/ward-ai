//! Splits the findings of the `ward` gate into those the project suppressed itself and the rest
//! (#974). Only the comments of ESLint of JavaScript and TypeScript files and the `noqa` of Python files are read; see
//! `domain::project_suppression` for what counts as a reviewed one.

use crate::domain::project_suppression::{eslint_suppressions, noqa_suppressions, ProjectSuppression};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};

/// A finding with the comment that suppressed it.
pub type Suppressed = (AnalysisFinding, ProjectSuppression);

/// The findings that no comment of the project suppresses, then those it does.
pub fn split(findings: Vec<AnalysisFinding>, units: &[SourceUnit]) -> (Vec<AnalysisFinding>, Vec<Suppressed>) {
    let mut comments: BTreeMap<&str, Vec<ProjectSuppression>> = BTreeMap::new();
    for unit in units {
        let read = match unit.language() {
            AnalysisLanguage::JavaScript | AnalysisLanguage::TypeScript if unit.text().contains("eslint-disable") => eslint_suppressions(unit.text()),
            AnalysisLanguage::Python if unit.text().to_ascii_lowercase().contains("noqa") => noqa_suppressions(unit.text()),
            _ => continue,
        };
        comments.insert(unit.path(), read);
    }
    if comments.values().all(Vec::is_empty) {
        return (findings, Vec::new());
    }
    let (mut kept, mut suppressed) = (Vec::new(), Vec::new());
    for finding in findings {
        match covering(&finding, &comments) {
            Some(comment) => suppressed.push((finding, comment)),
            None => kept.push(finding),
        }
    }
    log::info!("event=project-suppressions honored={} kept={}", suppressed.len(), kept.len());
    (kept, suppressed)
}

fn covering(finding: &AnalysisFinding, comments: &BTreeMap<&str, Vec<ProjectSuppression>>) -> Option<ProjectSuppression> {
    let (file, line) = (finding.file()?, finding.line()?);
    comments.get(file)?.iter().find(|comment| comment.line == line && comment.covers(finding.rule_id())).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisSeverity, FindingDetail};

    fn finding(rule: &str, file: &str, line: usize) -> AnalysisFinding {
        let detail = FindingDetail { rule_id: rule.to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
        AnalysisFinding::new(detail, Some(file.to_owned()), Some((line, 1))).expect("finding")
    }

    fn script(path: &str, text: &str) -> SourceUnit {
        SourceUnit::new(path, AnalysisLanguage::JavaScript, text).expect("unit")
    }

    #[test]
    fn a_comment_suppresses_only_the_finding_of_its_rule_on_its_line() {
        let text = "// eslint-disable-next-line no-eval -- reviewed\nconst a = eval(1);\nconst b = eval(2);\n";
        let findings = vec![finding("ward:javascript/no-eval", "a.js", 2), finding("ward:javascript/no-eval", "a.js", 3), finding("ward:javascript/no-implied-eval", "a.js", 2), finding("ward:javascript/no-eval", "b.js", 2)];
        let (kept, suppressed) = split(findings, &[script("a.js", text), script("b.js", "const c = eval(3);\n")]);
        assert_eq!(kept.iter().map(|f| (f.rule_id(), f.file(), f.line())).collect::<Vec<_>>(), [("ward:javascript/no-eval", Some("a.js"), Some(3)), ("ward:javascript/no-implied-eval", Some("a.js"), Some(2)), ("ward:javascript/no-eval", Some("b.js"), Some(2))]);
        assert_eq!(suppressed.len(), 1);
        assert_eq!(suppressed[0].1.reason.as_deref(), Some("reviewed"));
    }

    #[test]
    fn a_bare_or_whole_file_disable_suppresses_nothing() {
        let text = "/* eslint-disable */\n// eslint-disable-next-line\nconst a = eval(1);\n";
        let (kept, suppressed) = split(vec![finding("ward:javascript/no-eval", "a.js", 3)], &[script("a.js", text)]);
        assert_eq!((kept.len(), suppressed.len()), (1, 0));
    }

    #[test]
    fn the_comments_of_other_languages_are_not_read() {
        let python = SourceUnit::new("a.py", AnalysisLanguage::Python, "# eslint-disable-line no-eval\nx = 1\n").expect("unit");
        let (kept, suppressed) = split(vec![finding("ward:python/no-eval", "a.py", 1)], &[python]);
        assert_eq!((kept.len(), suppressed.len()), (1, 0));
    }

    #[test]
    fn a_noqa_suppresses_the_unused_import_of_its_statement_and_no_other_rule() {
        let text = "from b import (  # noqa: F401\n    c,\n)\nimport d\n";
        let python = SourceUnit::new("a.py", AnalysisLanguage::Python, text).expect("unit");
        let findings = vec![finding("ward:python/unused-import", "a.py", 2), finding("ward:python/unused-import", "a.py", 4), finding("ward:python/unused-local-variable", "a.py", 2)];
        let (kept, suppressed) = split(findings, &[python]);
        assert_eq!(kept.iter().map(|f| (f.rule_id(), f.line())).collect::<Vec<_>>(), [("ward:python/unused-import", Some(4)), ("ward:python/unused-local-variable", Some(2))]);
        assert_eq!((suppressed.len(), suppressed[0].1.directive), (1, "noqa"));
    }
}
